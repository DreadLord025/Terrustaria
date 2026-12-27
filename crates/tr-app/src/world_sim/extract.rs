//! The Extractinator interaction — the app half of `Player.PlaceThing_ItemInExtractinator`
//! (`Player.cs:42064-42097`) and `ExtractinatorUse`/`DropItemFromExtractinator`
//! (`:42472-42479`/`:42481-42489`).
//!
//! Vanilla runs this inside `PlaceThing` (the held-item swing, `:39970-39988`),
//! not on a click event: it re-fires on every action tick (`ItemTimeIsZero &&
//! itemAnimation > 0 && controlUseItem`, `:42068`), exactly like the tile/wall
//! placement gate (`PlaceThing_Tiles` `:40107`). The caller therefore routes it
//! through the same `starting || inside_swing` cadence the place route uses
//! (`editing.rs`), one extraction per `useTime` — and the tile-kind dispatch
//! itself is the core's `interact_at` arm (`Interaction::Extractinator`), which
//! answers "this tile is an extractinator" the way the C# chain tests the kind
//! literals.

use crate::app::App;
use crate::registry;
use crate::world_sim::items;
use glam::Vec2;
use tr_core::extract;
use tr_core::tileobject::{self, Interaction};

/// One extraction attempt at `(tx, ty)` with the cursor at `world_pos`.
///
/// Returns the ACTION time (itemTime) in seconds when the action fired
/// (`Player.ApplyItemTime`, `Player.cs:4409-4418` — `SetItemTime` writes
/// itemTime/itemTimeMax only, `:4394-4401`, scaled ×0.33 on the chlorophyte
/// extractinator `:42073-42076`), or `None` when this tick extracts nothing
/// (the caller then falls through to the place route unchanged). The SWING is
/// the use start's `ApplyItemAnimation` (useAnimation 15), not this value —
/// except when the roll arm spends the LAST unit of the stack: the generic
/// consumable tail then sets `itemTime = itemAnimation` (`:43732-43735`), so
/// this value is the current animation instead.
pub(crate) fn use_extractinator(app: &mut App, tx: i32, ty: i32, world_pos: Vec2) -> Option<f32> {
    let held = app.inventory[app.selected];
    if held.count == 0 {
        return None;
    }
    // The rest of the `Player.cs:42068` gate: `ItemTimeIsZero &&
    // itemAnimation > 0 && controlUseItem`. `controlUseItem` is the LEFT
    // button (`mine_down`), so the RMB `place_down` state never gates the
    // extraction (A05-0147: holding LMB+RMB still extracts in C#); a bare
    // RMB press has `mine_down == false` and is refused by `!app.mine_down`
    // alone. `ItemTimeIsZero` is the action timer at zero — an autoReuse item's
    // end-of-swing tick zeroes only the animation (`ItemCheck_AutoReuseLogic`,
    // `:53549-53563`) while `item_time` is still running, and C# refuses the
    // extraction until the timer expires. `itemAnimation > 0` is the caller's
    // `starting || inside_swing` gate (the use-start tick re-arms the swing
    // via `start_use_timers`).
    if app.item_time > 0.0 || !app.mine_down {
        return None;
    }
    // The tile gate: `Main.tile[myX, myY].active()` + the kind test
    // (`Player.cs:42068`) — through the core dispatch, so the registry owns
    // which tiles are extractinators (`TileObjectData.cs:4043`/`4046`).
    let Some(tile) = app.world.tile(tx, ty).copied() else {
        return None;
    };
    if !tile.active()
        || tileobject::def_for_tile(tile.kind).is_none_or(|d| d.interaction != Interaction::Extractinator)
    {
        return None;
    }
    // The reach gate (`Player.cs:42068`): `IsInTileInteractionRange(tx, ty,
    // TileReachCheckSettings.Simple, item.tileBoost + blockRange)` — the
    // Simple rectangle off the grown `Player.tileRangeX/Y`, `+TB` on BOTH
    // axes (`TileReachCheckSettings.cs:53-62`), where `TB` is the held item's
    // `tileBoost` plus the player's `blockRange` (the builder buff 107 /
    // Gizmo Pack 407, `Player.cs:10233-10238`/`:15525-15528`).
    if !in_simple_reach(app, tx, ty, registry::get(held.kind).map_or(0, |d| d.tile_boost)) {
        return None;
    }
    // `Player.DropItemFromExtractinator` (`Player.cs:42481-42489`):
    // `Vector2 center = Main.ReverseGravitySupport(Main.MouseScreen) +
    // Main.screenPosition; if (Main.SmartCursorIsUsed ||
    // PlayerInput.UsingGamepad) center = Center;` The port's `world_pos` is
    // the mouse world point; the input layer has no gamepad
    // (`PlayerInput.UsingGamepad == false`), so the smart-cursor state is the
    // live arm (`smart_cursor::enabled` = `Main.SmartCursorIsUsed`, also the
    // gate the editing target re-point reads). `Item.NewItem(..., center, ...)`
    // sets `worldItem.Center = center` (`Item.cs:41928`), so the drop is
    // CENTRED on `center` — not top-left anchored at cursor + (9, 8) like the
    // old `spawn_item_drop_px` (top-left `+1 px`) call.
    let drop_center = if super::smart_cursor::enabled(app) {
        app.player.as_ref().map_or(world_pos, |p| {
            let (cx, cy) = p.center();
            Vec2::new(cx, cy)
        })
    } else {
        world_pos
    };
    let is_chlorophyte = tile.kind == 642;
    // The trader arm first (`Player.cs:42077-42089`, `:42099-42107`): tile 642
    // only, the first matching 1-for-1 option of `ItemTrader`
    // (`ItemTrader.cs:65-80`).
    if is_chlorophyte {
        if let Some((giving, taking)) = extract::chlorophyte_trade(held.kind, held.count) {
            // `Player.cs:42080`: `SoundEngine.PlaySound(7)` — ONE cue,
            // UNPOSITIONED (the int overload's x/y default -1), BEFORE
            // `ApplyItemTime` (`:42081`). Case 7's single
            // `Next(-10, 11) * 0.01` pitch draw (`LegacySoundPlayer.cs:725`)
            // rides `UpdatePlayers` (the `PlaceThing` caller under the
            // `Main.cs:18034` swap) and the Grab voice is Stop/re-created.
            // `play_grab_sound` is the complete case-7 call: the retired
            // `play_pickup_sound(false)` double-emitted and drew the pitch
            // a second time (B1/F1).
            app.audio.play_grab_sound(
                -1.0,
                -1.0,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            );
            let mut secs = apply_item_time_secs(app, true);
            // `context.SkipItemConsumption = true` (`:42082`) + the trader's
            // own decrement (`:42083-42087`) — the standard consumable path is
            // skipped so it cannot double-spend. `item.TurnToAir()`
            // (`:42086`) resets the WHOLE slot (`SetDefaults(0)`), not just
            // the kind.
            let slot = &mut app.inventory[app.selected];
            slot.count = slot.count.saturating_sub(taking);
            if slot.count == 0 {
                *slot = crate::item::EMPTY_SLOT;
            }
            // `Item.NewItem` on the player-interaction stream: the
            // extractinator runs inside `Player.PlaceThing` ← `Player.ItemCheck`
            // under the `UpdatePlayers` swap (`Player.cs:44027`, `:43000`,
            // `Main.cs:18034`).
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            // A05-0065: `DropItemFromExtractinator` spawns with
            // `ReserveForLocalPlayer` (`Player.cs:42488`), which arms
            // `enemyGrabDelayTime = DefaultGrabDelay` (`Item.cs:41949-41952`).
            items::spawn_item_drop_centre_reserved(&mut app.items, rng, giving, 1, drop_center);
            let _ = &mut secs;
            return Some(secs);
        }
    }
    // The roll arm (`Player.cs:42090-42096`).
    let mode = extract::extractinator_mode(held.kind);
    if mode < 0 {
        return None;
    }
    // The roll arm (`Player.cs:42090-42096`): the C# order is
    // `ApplyItemTime(item, num)` (`:42092`) → `SoundEngine.PlaySound(7)`
    // (`:42093`) → `ExtractinatorUse(...)` (`:42095`) — the UNPOSITIONED
    // int-overload Grab (the x/y default -1, `SoundEngine.cs:102`), NOT a
    // tile-positioned cue.
    // W4-d79: the case-7 `Next(-10, 11) * 0.01` pitch draw
    // (`LegacySoundPlayer.cs:725`) rides the `UpdatePlayers` stream BEFORE
    // the roll chain (both run under the `Main.cs:18034` swap), and the
    // Grab voice is Stop()ed + re-created (`:718-722`, the single-voice
    // pool). `apply_item_time_secs` is a pure read — its C# position ahead
    // of the sound is observationally the same.
    app.audio.play_grab_sound(
        -1.0,
        -1.0,
        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
    );
    // The roll spends the `UpdatePlayers` stream (`PlaceThing_ItemInExtractinator`
    // runs in `Player.ItemCheck` under the `UpdatePlayers` swap —
    // `Player.cs:44027`/`:42064`, `Main.cs:18034`), so the stream order is the
    // C# `Main.rand` order (`ExtractinatorHelper.cs:5-525` — the chain order is
    // the roll order).
    let (item_type, stack) = extract::roll_extractinator_drop(
        mode,
        tile.kind,
        app.world.hard_mode,
        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
    );
    // `ExtractinatorUse`'s `itemType > 0` gate (`Player.cs:42475`).
    if item_type <= 0 {
        return None;
    }
    let secs = apply_item_time_secs(app, is_chlorophyte);
    // `Player.cs:42093`: the ONE `SoundEngine.PlaySound(7)` of the roll arm
    // was already emitted above (UNPOSITIONED, BEFORE `ExtractinatorUse`)
    // by `play_grab_sound`, which carries the single case-7
    // `Next(-10, 11)` pitch draw. The retired `play_pickup_sound(false)`
    // here double-emitted and drew the pitch twice (B1/F1) — the
    // `UpdatePlayers` stream and the audible cue must match the C#.
    // The held stack decrements one per action (the C#'s generic consumable
    // path, `Player.cs:43691-43736`): the silt/slush/fossil inputs are
    // consumable in vanilla, and the port's `itemdata` matches it for all of
    // them including the fossil pair (3347/3348: `Item.cs:25788-25805`,
    // `itemdata.rs` 3347 consumable/createTile 404, 3348 consumable/createWall 311);
    // the arm's own decrement matches the C#, which never checks weapon-ness here.
    let slot = &mut app.inventory[app.selected];
    slot.count = slot.count.saturating_sub(1);
    let emptied = slot.count == 0;
    if emptied {
        // The generic consumable decrement ends in `SetDefaults(0)`
        // (`TurnToAir`-style reset): the whole slot clears, not just the kind.
        *slot = crate::item::EMPTY_SLOT;
    }
    // `Player.cs:43728-43735`: the roll arm does NOT set `SkipItemConsumption`,
    // so the generic consumable tail runs after `PlaceThing`; spending the
    // LAST unit replaces `itemTime` with the current `itemAnimation`
    // (`if (item.stack <= 0) itemTime = itemAnimation;`), not the
    // `ApplyItemTime` value computed above. That animation is the live
    // `app.swing` mid-swing, or the use start's `ApplyItemAnimation` value
    // after the same-tick decrement (`:43194`/`:43224`) on the `starting`
    // tick, where `app.swing` is still 0 at this point.
    let secs = if emptied {
        if app.swing > 0.0 {
            app.swing
        } else {
            (super::editing::apply_item_animation_secs(app, held)
                - super::editing::ONE_TICK_SECS)
                .max(0.0)
        }
    } else {
        secs
    };
    // `DropItemFromExtractinator` (`Player.cs:42481-42489`): the drop spawns
    // CENTRED on `drop_center` — the cursor world point, or `Player.Center`
    // while smart cursor is in use (`:42484-42487`, the branch above). The
    // velocity/prefix draws come after the roll, like `Item.NewItem`, all on
    // the same `UpdatePlayers` stream (`spawn_item_drop_centre_reserved` draws
    // them in the same order as the old `spawn_item_drop_px`; only the position
    // differs: `centre − SIZE/2`, no `+1 px`). A05-0065:
    // `ReserveForLocalPlayer` (`:42488`) arms `enemyGrabDelayTime = 100`
    // (`Item.cs:41949-41952`).
    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
    items::spawn_item_drop_centre_reserved(
        &mut app.items,
        rng,
        item_type as u16,
        stack.max(1) as u32,
        drop_center,
    );
    Some(secs)
}

/// `Player.ApplyItemTime(Item, float)` (`Player.cs:4409-4418`): `val =
/// (int)(useTime * multiplier)`, floored at 1 when `useTime > 0`
/// (`:4413-4416`), then `SetItemTime` writes itemTime/itemTimeMax only
/// (`:4394-4401`) — the swing is never touched. `is_chlorophyte` is the ×0.33
/// multiplier of `:42073-42076` (10 → 3 frames for the standard 10-frame
/// inputs).
fn apply_item_time_secs(app: &App, is_chlorophyte: bool) -> f32 {
    let held = app.inventory[app.selected];
    let use_time = registry::get(held.kind).map_or(0, |d| d.use_time);
    let multiplier = if is_chlorophyte { 0.33f32 } else { 1.0 };
    let frames = if use_time > 0 {
        ((use_time as f32) * multiplier) as i32
    } else {
        0
    };
    let frames = if use_time > 0 { frames.max(1) } else { frames };
    frames as f32 / 60.0
}

/// `Player.IsInTileInteractionRange` over `TileReachCheckSettings.Simple`
/// (`Player.cs:32320-32324`, `DataStructures/TileReachCheckSettings.cs:53-62`):
/// the rect off the grown `Player.tileRangeX/Y` (defaults 5/3), `+TB` on both
/// axes, `TileReachLimit = 20`, `Collision.InTileBounds` inclusive — the same
/// helper the place route uses (`editing.rs`). `item_tile_boost` is the held
/// item's `tileBoost`; the player's `block_range` is added here (`:42068`).
fn in_simple_reach(app: &App, tx: i32, ty: i32, item_tile_boost: i32) -> bool {
    let (range_x, range_y) = super::editing::mining_tile_range(app);
    let Some(p) = app.player.as_ref() else {
        return false;
    };
    let tb = item_tile_boost + p.block_range;
    super::editing::tile_in_reach_rect(p, tx, ty, range_x, range_y, tb)
}

/// `Main.rand` scatter helper kept local to the tests.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::player::Player;
    use tr_core::TILE_PX;
    use tr_core::edit;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    /// A world with a stone floor at y = 20 and a placed 3x3 extractinator at
    /// origin (9, 17) (tile 219 or 642 by `kind`), the player standing beside
    /// it with a silt stack in hand. Returns the app and the object origin.
    fn extract_world(kind: u16) -> (crate::app::App, i32, i32) {
        let mut w = tr_core::World::new("x".into(), 40, 40);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        for x in 0..40 {
            let i = w.index(x, 20);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        w.compute_chunks();
        let def = tileobject::def_for_tile(kind).unwrap();
        let inst = tileobject::can_place(
            &w,
            10,
            19,
            def,
            0,
            1,
            None,
            &mut tr_core::unified_random::UnifiedRandom::new(0),
            None,
        )
        .unwrap();
        assert!(tileobject::place(
            &mut w,
            &inst,
            &mut tr_core::unified_random::UnifiedRandom::new(0)
        ));
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 9.0 * TILE_PX;
        player.y = 17.0 * TILE_PX;
        app.player = Some(player);
        app.camera = Vec2::new(9.0 * TILE_PX, 17.0 * TILE_PX);
        app.mouse_pos = Vec2::new(640.0, 360.0); // screen centre == the camera
        // `controlUseItem` is the LEFT button (`mine_down`): the extractinator
        // gate is `Player.cs:42068`.
        app.mine_down = true;
        // Silt block (424) in the selected slot.
        app.inventory[app.selected] = crate::item::ItemSlot {
            kind: 424,
            name: "Silt Block",
            count: 5,
            prefix: 0,
        };
        (app, 9, 17)
    }

    #[test]
    fn silt_at_219_extracts_and_consumes_one() {
        let (mut app, tx, ty) = extract_world(219);
        let pos = Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX);
        let before = app.items.len();
        let secs = use_extractinator(&mut app, tx, ty, pos).expect("silt extracts");
        // Silt's useTime is 10 frames (`Item.cs:5484-5492`) — the returned
        // ACTION time, no multiplier on tile 219.
        assert!((secs - 10.0 / 60.0).abs() < 1e-6);
        assert_eq!(app.inventory[app.selected].count, 4, "one silt consumed");
        assert_eq!(app.items.len(), before + 1, "one drop spawned");
        // The drop is one of mode 0's possible outputs — the coin table is the
        // first branch of the chain (`ExtractinatorHelper.cs:88`), so most
        // seeds land on a coin, but the branch is the app's seeded stream.
        let drop = app.items.last().unwrap();
        assert_eq!(
            drop.center(),
            pos,
            "c2784: the drop is centred on the cursor world point (`Item.cs:41928`)"
        );
        assert!(
            matches!(
                drop.kind,
                71..=74 | 177..=182 | 999 | 11..=14 | 699..=702 | 1242
            ),
            "mode-0 output {}",
            drop.kind
        );
    }

    #[test]
    fn chlorophyte_slows_the_action_to_a_third() {
        let (mut app, tx, ty) = extract_world(642);
        let pos = Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX);
        app.inventory[app.selected].kind = 4354; // Lava Moss — mode 3.
        let secs = use_extractinator(&mut app, tx, ty, pos).expect("moss extracts");
        // `ApplyItemTime(item, 0.33)` on a 10-frame item → 3 frames
        // (`Player.cs:4409-4418`).
        assert!((secs - 3.0 / 60.0).abs() < 1e-6);
    }

    #[test]
    fn moss_trades_one_for_one_on_642() {
        let (mut app, tx, ty) = extract_world(642);
        let pos = Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX);
        app.inventory[app.selected].kind = 12; // Copper Ore → Tin Ore.
        app.inventory[app.selected].count = 3;
        let secs = use_extractinator(&mut app, tx, ty, pos).expect("trader fires");
        let drop = app.items.last().unwrap();
        assert_eq!(drop.kind, 699);
        assert_eq!(
            drop.center(),
            pos,
            "c2784: the trader drop is centred on the cursor world point (`Item.cs:41928`)"
        );
        assert_eq!(app.inventory[app.selected].count, 2);
        assert!((secs - 3.0 / 60.0).abs() < 1e-6);
    }

    /// c2785: `Player.cs:42483-42487` — `if (Main.SmartCursorIsUsed ||
    /// PlayerInput.UsingGamepad) center = Center;` — the drop centres on
    /// `Player.Center` when the smart cursor is enabled, not on the cursor.
    #[test]
    fn c2785_smart_cursor_drops_at_the_player_centre() {
        let (mut app, tx, ty) = extract_world(219);
        app.smart_cursor_used = true;
        let (pcx, pcy) = app.player.as_ref().unwrap().center();
        // The cursor world point is deliberately away from the player.
        let pos = Vec2::new(tx as f32 * TILE_PX + 40.0, ty as f32 * TILE_PX + 40.0);
        assert!(app.player.as_ref().unwrap().center() != (pos.x, pos.y));
        let drop_kind_before = app.items.len();
        use_extractinator(&mut app, tx, ty, pos).expect("silt extracts");
        assert_eq!(app.items.len(), drop_kind_before + 1, "one drop spawned");
        assert_eq!(
            app.items.last().unwrap().center(),
            Vec2::new(pcx, pcy),
            "smart cursor centres the drop on Player.Center (`:42484-42486`)"
        );
    }

    #[test]
    fn moss_rolls_on_219_not_trades() {
        let (mut app, tx, ty) = extract_world(219);
        let pos = Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX);
        // The trader table is 642-only (`TryGettingItemTraderFromBlock`,
        // `Player.cs:42099-42107`): copper ore is not an extractinator input at
        // all, so nothing fires on 219.
        app.inventory[app.selected].kind = 12; // Copper Ore — trader-only input.
        app.inventory[app.selected].count = 3;
        assert!(use_extractinator(&mut app, tx, ty, pos).is_none());
        assert_eq!(app.inventory[app.selected].count, 3);
        assert!(app.items.is_empty());
    }

    #[test]
    fn non_extractable_item_falls_through() {
        let (mut app, tx, ty) = extract_world(219);
        let pos = Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX);
        app.inventory[app.selected].kind = 2; // Dirt Block.
        assert!(use_extractinator(&mut app, tx, ty, pos).is_none());
        assert_eq!(app.inventory[app.selected].count, 5);
    }

    #[test]
    fn out_of_reach_extracts_nothing() {
        let (mut app, _, _) = extract_world(219);
        if let Some(p) = app.player.as_mut() {
            p.x = 1.0 * TILE_PX;
            p.y = 1.0 * TILE_PX;
        }
        let pos = Vec2::new(9.0 * TILE_PX, 17.0 * TILE_PX);
        assert!(use_extractinator(&mut app, 9, 17, pos).is_none());
        assert_eq!(app.inventory[app.selected].count, 5);
        assert!(app.items.is_empty());
    }

    #[test]
    fn fossil_extraction_consumes_one_and_empties_the_slot() {
        // Fossil (3347) is a consumable extractinator input (`Item.cs:25788-25796`);
        // each extraction consumes one and the last unit turns the slot to air.
        let (mut app, tx, ty) = extract_world(219);
        let pos = Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX);
        app.inventory[app.selected].kind = 3347;
        app.inventory[app.selected].count = 2;
        assert!(use_extractinator(&mut app, tx, ty, pos).is_some());
        assert_eq!(app.inventory[app.selected].count, 1);
        // The last silt slot airs out at zero.
        app.inventory[app.selected].count = 1;
        assert!(use_extractinator(&mut app, tx, ty, pos).is_some());
        assert_eq!(app.inventory[app.selected].kind, 0);
    }

    #[test]
    fn dispatch_via_interact_at_answers_extractinator() {
        let (app, tx, ty) = extract_world(642);
        let blocked = |_: i32, _: i32| false;
        let mut world = app.world;
        assert!(matches!(
            edit::interact_at(&mut world, tx, ty, 1, &blocked, &mut tr_core::UnifiedRandom::new(0)),
            edit::TileInteraction::Extractinator
        ));
    }

    #[test]
    fn two_runs_roll_identically() {
        // Determinism: the same seed + the same inputs roll the same output.
        let (mut a, tx, ty) = extract_world(219);
        let (mut b, _, _) = extract_world(219);
        let pos = Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX);
        use_extractinator(&mut a, tx, ty, pos);
        use_extractinator(&mut b, tx, ty, pos);
        assert_eq!(a.items.last().unwrap().kind, b.items.last().unwrap().kind);
        assert_eq!(a.items.last().unwrap().count, b.items.last().unwrap().count);
    }

    /// DW-4.3: the extractinator rides the `UpdatePlayers` stream — its C#
    /// home is `PlaceThing_ItemInExtractinator` inside `Player.PlaceThing` ←
    /// `Player.ItemCheck` (`Player.cs:44027`, `:43864`) under the
    /// `UpdatePlayers` swap (`Main.cs:18034`). One extraction's stream end
    /// state equals the direct replay (the Grab pitch, then the roll chain,
    /// then the spawn's prefix + velocity pair), and the other stage streams
    /// stay pristine.
    #[test]
    fn test_dw_4_3_extract_rides_the_update_players_stream() {
        let (mut a, tx, ty) = extract_world(219);
        *a.rngs
            .stream(crate::app::RngKey::UpdatePlayers) = tr_core::UnifiedRandom::new(4242);
        // The isolation reference for the other stage streams: each named
        // stream is seeded on first use with `_sessionRngSeed ^
        // key.GetHashCode()` (`Main.cs:3416-3427`, the seed at `:1396`) — a
        // PER-KEY seed, not the world seed and never a plain
        // `UnifiedRandom::new(0)`. So the pristine state is the stream's own
        // start: snapshot each one before the single extraction (the same
        // pattern as the altar-smash DW-1.1 pin in `world_sim/editing.rs`).
        let keys = [
            crate::app::RngKey::UpdateItems,
            crate::app::RngKey::UpdateNpcs,
            crate::app::RngKey::UpdateProjectiles,
            crate::app::RngKey::UpdateWorldGen,
        ];
        let pristine: Vec<tr_core::UnifiedRandom> =
            keys.iter().map(|&key| a.rngs.stream(key).clone()).collect();
        let pos = Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX);
        use_extractinator(&mut a, tx, ty, pos);
        assert!(!a.items.is_empty(), "the extraction spawned its drop");

        // The twin: the case-7 Grab pitch draw FIRST (the C# order is
        // `ApplyItemTime` → `PlaySound(7)` → `ExtractinatorUse`,
        // `Player.cs:42090-42096`; W4-d79 re-pin), then the roll chain, then
        // the spawn's prefix + velocity pair — the exact order
        // `use_extractinator` runs.
        let (mut twin, _, _) = extract_world(219);
        let held = twin.inventory[twin.selected].kind;
        let tile = twin.world.tile(tx, ty).unwrap();
        let mode = tr_core::extract::extractinator_mode(held);
        let mut rng = tr_core::UnifiedRandom::new(4242);
        let _pitch = rng.next_range(-10, 11); // the Grab chime (`LegacySoundPlayer.cs:725`)
        let (it, stack) =
            tr_core::extract::roll_extractinator_drop(mode, tile.kind, twin.world.hard_mode, &mut rng);
        let mut twin_items = Vec::new();
        items::spawn_item_drop_centre(&mut twin_items, &mut rng, it as u16, stack.max(1) as u32, pos);
        assert_eq!(
            a.items.last().unwrap().kind,
            twin_items.last().unwrap().kind,
            "the same roll"
        );
        assert_eq!(
            a.items.last().unwrap().vel,
            twin_items.last().unwrap().vel,
            "the same velocity pair"
        );
        assert_eq!(
            a.rngs.stream(crate::app::RngKey::UpdatePlayers).clone(),
            rng,
            "the stream ended exactly where the replay does"
        );
        // The isolation: the other stage streams never moved.
        for (key, before) in keys.into_iter().zip(pristine) {
            assert_eq!(
                *a.rngs.stream(key),
                before,
                "{} stayed pristine",
                key.name()
            );
        }
    }

    /// c25082 — the `Player.cs:42068` gate tail: `ItemTimeIsZero &&
    /// controlUseItem` (LMB only). A running `item_time` (the autoReuse
    /// end-of-swing tick zeroes only the animation) or the RMB `place_down`
    /// path must not extract.
    #[test]
    fn c25082_extract_needs_item_time_zero_and_left_button() {
        let (mut app, tx, ty) = extract_world(219);
        let pos = Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX);
        app.item_time = 5.0 / 60.0;
        assert!(
            use_extractinator(&mut app, tx, ty, pos).is_none(),
            "ItemTimeIsZero false refuses"
        );
        assert_eq!(app.inventory[app.selected].count, 5);
        assert!(app.items.is_empty());
        app.item_time = 0.0;
        app.mine_down = false;
        app.place_down = true;
        assert!(
            use_extractinator(&mut app, tx, ty, pos).is_none(),
            "RMB place_down is not controlUseItem"
        );
        assert_eq!(app.inventory[app.selected].count, 5);
        assert!(app.items.is_empty());
        app.place_down = false;
        app.mine_down = true;
        assert!(use_extractinator(&mut app, tx, ty, pos).is_some());
        assert_eq!(app.inventory[app.selected].count, 4);
    }

    /// c25084/c25085 — an emptied slot resets the WHOLE slot (`TurnToAir` /
    /// `SetDefaults(0)`), and c25088 — the roll arm's LAST unit sets
    /// `itemTime = itemAnimation` (`Player.cs:43728-43735`), not the
    /// `ApplyItemTime` value.
    #[test]
    fn c25088_last_roll_unit_sets_item_time_to_the_animation_and_empties_the_slot() {
        // extract_world places the object at origin (9, 17).
        let pos = Vec2::new(9.0 * TILE_PX, 17.0 * TILE_PX);
        // Mid-swing: `itemAnimation` is the live `app.swing`.
        let (mut app, tx, ty) = extract_world(219);
        app.inventory[app.selected].count = 1;
        app.inventory[app.selected].prefix = 3;
        app.swing = 7.0 / 60.0;
        app.swing_max = 15.0 / 60.0;
        let secs = use_extractinator(&mut app, tx, ty, pos).expect("last silt extracts");
        assert!(
            (secs - 7.0 / 60.0).abs() < 1e-6,
            "itemTime = itemAnimation (swing 7), not useTime (10): {secs}"
        );
        assert_eq!(app.inventory[app.selected], crate::item::EMPTY_SLOT);
        assert_eq!(app.inventory[app.selected].name, "");
        assert_eq!(app.inventory[app.selected].prefix, 0);
        // The use-start tick: `app.swing` is still 0 here; the start's
        // `ApplyItemAnimation` (useAnimation 15) minus the same-tick decrement
        // is 14 frames.
        let (mut app, tx, ty) = extract_world(219);
        app.inventory[app.selected].count = 1;
        let secs = use_extractinator(&mut app, tx, ty, pos).expect("last silt extracts");
        assert!((secs - 14.0 / 60.0).abs() < 1e-6, "animation 15 - 1: {secs}");
        assert_eq!(app.inventory[app.selected], crate::item::EMPTY_SLOT);
        // The trade arm (`item.TurnToAir()`, `Player.cs:42084-42087`) keeps
        // `SkipItemConsumption`: useTime × 0.33, whole slot reset.
        let (mut app, tx, ty) = extract_world(642);
        app.inventory[app.selected] = crate::item::ItemSlot {
            kind: 12,
            name: "Copper Ore",
            count: 1,
            prefix: 0,
        };
        app.swing = 7.0 / 60.0;
        let secs = use_extractinator(&mut app, tx, ty, pos).expect("trader fires");
        assert!((secs - 3.0 / 60.0).abs() < 1e-6, "trade keeps ApplyItemTime: {secs}");
        assert_eq!(app.inventory[app.selected], crate::item::EMPTY_SLOT);
        assert_eq!(app.inventory[app.selected].name, "");
        assert_eq!(app.inventory[app.selected].prefix, 0);
    }

    /// A05-0065 — `Player.DropItemFromExtractinator` spawns with
    /// `NewItemOwnership.ReserveForLocalPlayer` (`Player.cs:42488`), which arms
    /// `enemyGrabDelayTime = WorldItem.DefaultGrabDelay` (100) in
    /// `Item.cs:41949-41952` for both the trader and the roll arm.
    #[test]
    fn a05_0065_extract_drop_arms_enemy_grab_delay() {
        let pos = Vec2::new(9.0 * TILE_PX, 17.0 * TILE_PX);
        let (mut app, tx, ty) = extract_world(219);
        assert!(use_extractinator(&mut app, tx, ty, pos).is_some());
        let drop = app.items.last().expect("roll drop");
        assert_eq!(
            drop.enemy_grab_delay_time,
            crate::item::DEFAULT_GRAB_DELAY,
            "roll arm arms enemyGrabDelayTime = 100"
        );
        let (mut app, tx, ty) = extract_world(642);
        app.inventory[app.selected] = crate::item::ItemSlot {
            kind: 12,
            name: "Copper Ore",
            count: 3,
            prefix: 0,
        };
        assert!(use_extractinator(&mut app, tx, ty, pos).is_some());
        let drop = app.items.last().expect("trader drop");
        assert_eq!(
            drop.enemy_grab_delay_time,
            crate::item::DEFAULT_GRAB_DELAY,
            "trader arm arms enemyGrabDelayTime = 100"
        );
    }

    /// A05-0147 — `Player.cs:42068` gates only `controlUseItem` (LMB,
    /// `mine_down`); the RMB `place_down` flag is not part of it, so holding
    /// both buttons still extracts while a bare RMB press stays refused.
    #[test]
    fn a05_0147_extract_still_fires_with_both_mouse_buttons() {
        let (mut app, tx, ty) = extract_world(219);
        let pos = Vec2::new(tx as f32 * TILE_PX, ty as f32 * TILE_PX);
        app.mine_down = true;
        app.place_down = true;
        assert!(
            use_extractinator(&mut app, tx, ty, pos).is_some(),
            "LMB+RMB held: controlUseItem is true, C# extracts"
        );
        assert_eq!(app.inventory[app.selected].count, 4);
        app.mine_down = false;
        assert!(
            use_extractinator(&mut app, tx, ty, pos).is_none(),
            "bare RMB (place_down) is not controlUseItem"
        );
        assert_eq!(app.inventory[app.selected].count, 4);
    }
}
