//! W4-d16 — the kite items' use-path (`ItemID.Sets.IsAKite`,
//! `ID/ItemID.cs:155` — the SAME 24 ids as `PlaceTileOnAltUse` `:157` and
//! `HasAProjectileThatHasAUsabilityCheck` `:175`): the LMB launch
//! (`ItemCheck_Shoot`'s generic tail `Player.cs:50047` — the kite kinds
//! carry no per-item arm), the RMB channel arm (`ItemCheck_OwnerOnlyCode`
//! `:43949-43953` — `altFunctionUse == 2 && holdStyle != 0` →
//! `StartChanneling()`, the PARAMETERLESS overload `:53616-53620` — no
//! cancel key), the channel release (`ItemCheck`'s flag5 `:43202-43205`
//! reads `controlUseTile` for kites, NOT `controlUseItem`), the holdStyle
//! hack (`ItemCheck_HackHoldStyles` `:53521-53538`) and the use refusals
//! (`ItemCheck_CheckCanUse_Inner`'s pulley gate `:52719-52722` +
//! `CheckUsability` `Projectile.cs:54387-54393` via
//! `ItemCheck_CheckUsabilityOfProjectiles` `:52954-52957` — a live kite
//! refuses EVERY new use, LMB and RMB alike). The RMB anchor placement
//! rides the generic tile route (`PlaceThing_Tiles` `:40107` — the kite
//! rows are `createTile = 723`, `Item.DefaultToKite` `Item.cs:40051-40059`).
//!
//! Skips (ANALYSIS "W4-d16 kite residuals"): the per-slot `holdStyle`
//! mutation has no port item-instance field — the scan derives the flag
//! per tick from the pool (the fishing-bobber hack's shape, `:53507-53519`)
//! and applies the hack's `ChangeDir` flip toward the last live same-shoot
//! kite (`:53535`); `TryInterruptingItemUsage` (`Player.cs:24338-24422`) +
//! `Projectile.Interrupt` (`:22304-22314`) have NO caller in the
//! decompiled tree (census — the hotbar-switch kill rides the AI's
//! held-shoot mismatch gate instead). W4-d16 residual 8 LANDED the afk
//! auto-kite: the `afkCounter`/`afkCounterForKiting` fields
//! (`Player.cs:972/978`, `AFKTimeNeededForAutoKiting` `:980`), the
//! standing-still counter (`:25678-25695`),
//! the `selectedKite` scan (`RefreshAutoKitingFromItemTypeAndSlot`
//! `:12926-12932`) and the `PickItemSelectionOverride` afk arm
//! (`:17522-17530` — the 3600-tick gate, the holdStyle-0 use-button
//! force). CODE-ONLY MODE: the witnesses are WRITTEN NOT RUN.

use glam::Vec2;

use crate::app::App;
use crate::item::ItemSlot;
use crate::projectile_ai_kites::KITE_KINDS;
use crate::registry;

/// `ItemID.Sets.IsAKite` (`ID/ItemID.cs:155`): the 24 kite item ids —
/// 4367-4371, 4379, 4610-4613, 4648-4651, 4669-4671, 4674-4677, 4681,
/// 4683-4684 (the `DefaultToKite` case ladder `Item.cs:31488-32627`).
pub(super) const KITE_ITEMS: [u16; 24] = [
    4367, 4368, 4369, 4370, 4371, 4379, 4610, 4611, 4612, 4613, 4648, 4649,
    4650, 4651, 4669, 4670, 4671, 4674, 4675, 4676, 4677, 4681, 4683, 4684,
];

pub(super) fn is_kite(kind: u16) -> bool {
    KITE_ITEMS.contains(&kind)
}

/// `ItemCheck_HackHoldStyles`' kite half (`Player.cs:53521-53538`):
/// holdStyle 1 while a same-shoot projectile of this owner is live and
/// the use timers are zero (`!ItemTimeIsZero || itemAnimation != 0`
/// returns early with holdStyle 0); each live match also calls
/// `ChangeDir` toward its center (`:53535`, `(!(kite.Center.X - Center.X
/// < 0f)) ? 1 : -1`, the last matching slot wins). Keys on the item TYPE
/// only (`:53521`), no stack. The port derives the flag per tick (the
/// module-doc skip — no item-instance field).
pub(super) fn kite_hold_out(app: &mut App, held: ItemSlot) -> bool {
    if !is_kite(held.kind) {
        return false;
    }
    if app.item_time > 0.0 || app.swing > 0.0 {
        return false;
    }
    let Some(shoot) = registry::projectile(held.kind) else {
        return false;
    };
    let local = app.local_id as u8;
    let player_cx = app.player.as_ref().map_or(0.0, |p| p.center().0);
    let mut dir = None;
    for p in app.projectiles.slots() {
        if p.active && p.owner == local && p.kind == shoot {
            let (kite_cx, _) = p.center();
            // `:53535` — `ChangeDir((!(Center.X - Center.X < 0f)) ? 1 : -1)`.
            dir = Some(if kite_cx - player_cx < 0.0 { -1 } else { 1 });
        }
    }
    let Some(dir) = dir else {
        return false;
    };
    if let Some(p) = app.player.as_mut() {
        p.change_dir(&app.world, dir);
    }
    true
}

/// `ItemCheck_CheckCanUse_Inner`'s kite refusals: the pulley gate
/// (`Player.cs:52719-52722`) and `CheckUsability`
/// (`Projectile.cs:54387-54393` — aiStyle 160 sets `currentlyUsable =
/// false` for ANY live same-owner kite; the
/// `HasAProjectileThatHasAUsabilityCheck` set is the same 24 ids).
pub(super) fn kite_use_refused(app: &App, held: ItemSlot) -> bool {
    if !is_kite(held.kind) {
        return false;
    }
    if app.player.as_ref().is_some_and(|p| p.pulley) {
        return true;
    }
    app.projectiles.slots().iter().any(|p| {
        p.active
            && p.owner == app.local_id as u8
            // `Projectile.cs:54387-54393`: `CheckUsability` clears usability
            // for ANY `aiStyle == 160` same-owner projectile (the C# has no
            // kind set). `KITE_KINDS` is the exact current 24-kind aiStyle-160
            // set, kept as the fallback for rows the port's data table may not
            // carry yet.
            && (crate::projectile::proj_data(p.kind).is_some_and(|d| d.ai_style == 160)
                || KITE_KINDS.contains(&p.kind))
    })
}

/// The kite channel release (`ItemCheck`'s flag5, `Player.cs:43197-43217`
/// with the `:43202-43205` kite override — `flag5 = controlUseTile`):
/// while the held item is a kite, the latch holds on the RIGHT button,
/// not the left; the `:43206-43209` pending-inventory-actions veto and the
/// `:43210-43213` buffered switch force flag5 false for kites too. Keys on
/// the item TYPE only (`:43202`), no stack. Runs at the hoisted tick-head
/// clear (the i23 seam) — the generic `!mine_down` clear would drop a held
/// RMB channel.
pub(super) fn kite_channel_release(app: &App, held: ItemSlot) -> bool {
    is_kite(held.kind)
        && (!app.place_down
            || app.mouse_interface_now()
            || app.map.as_ref().is_some_and(|m| m.open)
            || app.minimap_hover.is_some()
            // `:43206-43209` — `Main.LocalPlayerHasPendingInventoryActions`
            // forces flag5 false (the hoisted clear's model, editing.rs):
            // an armed fake cursor only, not a held mouseItem (A01-0002).
            || crate::app::clicks::local_player_has_pending_inventory_actions(app)
            // `:43210-43213` — the buffered switch forces flag5 false for
            // EVERY item, kites included.
            || app.selection.has_buffered_change())
}

/// The RMB channel arm (`ItemCheck_OwnerOnlyCode` `Player.cs:43949-43953`:
/// `altFunctionUse == 2 && IsAKite && holdStyle != 0` → `StartChanneling()`
/// — the parameterless overload, NO cancel key). The port's alt-2 stand-in
/// is the right-button press edge (the M4-PROJ-8 targeting convention);
/// the alt-use flag preconditions are still enforced: `!controlUseItem`
/// (LMB up), `releaseUseItem`, not slot 58 and no pending inventory
/// actions (`ItemCheck_ManageRightClickFeatures` `:31822`), and
/// `!selectedItemState.HasBufferedChange` (`:43143`). Returns whether the
/// channel armed.
pub(super) fn kite_channel_arm(app: &mut App, held: ItemSlot, hold_out: bool) -> bool {
    if !is_kite(held.kind) || held.count == 0 || !hold_out {
        return false;
    }
    if !app.place_down
        || app.mouse_interface_now()
        || app.mine_down
        || !app.mine_released
        || app.selected == 58
        // `:31822` — `LocalPlayerHasPendingInventoryActions`: an armed fake
        // cursor only, not a held mouseItem (A01-0002).
        || crate::app::clicks::local_player_has_pending_inventory_actions(app)
        || app.selection.has_buffered_change()
    {
        return false;
    }
    let Some(p) = app.player.as_mut() else {
        return false;
    };
    // `StartChanneling()` (`:53616-53620`): channel = true, the cancel
    // key DEFAULTS (no expected type/index — a tracked-shot death never
    // drops this channel; only the release/CC/switch does). The live
    // kite that made holdStyle 1 true also trips `CheckUsability` on any
    // NEW use — the arm itself is not a use start (the C# block runs
    // inside `ItemCheck_OwnerOnlyCode` regardless of flag2).
    p.channel = true;
    p.channel_item = held.kind;
    p.channel_prefix = held.prefix;
    p.channel_proj_expected = 0;
    p.channel_index_expected = 0;
    p.channel_shoot = 0;
    true
}

/// `Player.AFKTimeNeededForAutoKiting` (`Player.cs:980`): 3600 ticks = one minute.
pub(crate) const AFK_TIME_NEEDED_FOR_AUTO_KITING: i32 = 3600;

/// `Player.IsConsideredStandingStill` (`Player.cs:3310-3319`): both
/// velocity components under 0.05 in magnitude.
#[cfg(test)]
pub(crate) fn is_considered_standing_still(vx: f32, vy: f32) -> bool {
    vx.abs() < 0.05 && vy.abs() < 0.05
}

/// `Player.Update`'s afk-counter tail (`Player.cs:25678-25695`): the ONE
/// production tick lives in `Player::update_with_grapple_pooled` (after the
/// controls land and `ResetEffects`); this helper is kept for the unit rigs
/// that drive the counter against a bare `App`. The standing-still + idle-animation (or held-kite) +
/// no-control gate bumps BOTH counters, else both zero; the local
/// player's carried mouse item zeroes the kiting counter (`:25688-25691`),
/// and petting/sitting/sleeping zero it too (`:25692-25695`). `item_animation` is
/// the tick count (the `ticks_of` convention); `control_torch` the
/// LeftShift smart-select key. Runs at the `update_player` seam AFTER the
/// `:25397` selection update and BEFORE the movement block — the
/// standing-still read is the PREVIOUS tick's velocity, exactly the C#
/// order (the seam comment, `world_sim/player.rs`).
#[cfg(test)]
pub(crate) fn afk_counter_tick(
    app: &mut App,
    item_animation: i32,
    control_torch: bool,
) {
    let Some(p) = app.player.as_mut() else {
        return;
    };
    let held = app.inventory[app.selected];
    let held_is_kite = is_kite(held.kind);
    let still = is_considered_standing_still(p.vx, p.vy)
        && (item_animation == 0 || held_is_kite)
        && !p.control_up
        && !p.control_down
        && !p.control_left
        && !p.control_right
        && !p.control_jump
        && !control_torch;
    if still {
        p.afk_counter += 1;
        p.afk_counter_for_kiting += 1;
    } else {
        p.afk_counter = 0;
        p.afk_counter_for_kiting = 0;
    }
    // `:25688-25691` — the local player's carried mouse item.
    if app.mouse_item.count > 0 {
        p.afk_counter_for_kiting = 0;
    }
    // `:25692-25695` — petting / sitting / sleeping.
    if p.petting.is_petting || p.sitting || p.sleeping {
        p.afk_counter_for_kiting = 0;
    }
}

/// `Player.UpdateEquips`' kite scan (`Player.cs:12981` + `:12983-12988`
/// → `RefreshAutoKitingFromItemTypeAndSlot` `:12926-12932`): the FIRST
/// kite slot wins — the held item first, then the 0..57 inventory walk
/// (the port's 50-grid; coins/ammo 50..57 are never kites). The C#
/// `ResetEffects` clears `selectedKite = -1` (`:18533`) ahead of the
/// scan; the port's reset lives in the `Player::update` ResetEffects
/// block, so this only pins. `selected_kite <= -1` keeps the first pin.
#[cfg(test)]
pub(crate) fn refresh_selected_kite(app: &mut App) {
    let Some(p) = app.player.as_mut() else {
        return;
    };
    let held = app.inventory[app.selected];
    if p.selected_kite <= -1 && is_kite(held.kind) {
        p.selected_kite = app.selected as i32;
    }
    for (j, slot) in app.inventory.iter().enumerate() {
        if p.selected_kite > -1 {
            break;
        }
        if is_kite(slot.kind) {
            p.selected_kite = j as i32;
        }
    }
}

/// `PickItemSelectionOverride`'s afk auto-kite arm (`Player.cs:17522-17530`,
/// W4-d16 residual 8): past the 3600-tick gate with a pinned kite slot,
/// no `noItems` lock, no operated entity (`isOperatingAnotherEntity`,
/// `Player.cs:25756`: `ownedProjectileCounts[1020] > 0 ||
/// ownedProjectileCounts[1105] > 0` — Jim's Drone / Remote Control Car;
/// `spectating` has no port field — the single-player default passes), the override
/// selects the kite slot and — while no kite is out (`holdStyle == 0`,
/// the pool-derived `kite_hold_out`) — forces `controlUseItem =
/// releaseUseItem = true` (the port's `mine_down` + the released-edge
/// pair, the `OnSelectionChanged` convention). Returns the override slot.
/// The C# runs the mouse-item arm (`:17513-17516`, slot 58 — unported)
/// and `SmartSelectLookup` (`:17518`) FIRST; the caller keeps that order.
pub(crate) fn afk_auto_kite_override(app: &mut App) -> Option<usize> {
    let gate = {
        let Some(p) = app.player.as_ref() else {
            return None;
        };
        p.afk_counter_for_kiting >= AFK_TIME_NEEDED_FOR_AUTO_KITING
            && p.selected_kite >= 0
            && !p.no_items
            // `:17522` — `!isOperatingAnotherEntity` (`:25756`).
            && p.owned_projectile_counts[1020] == 0
            && p.owned_projectile_counts[1105] == 0
    };
    if !gate {
        return None;
    }
    let slot = app.player.as_ref().unwrap().selected_kite as usize;
    let held = app.inventory.get(slot).copied()?;
    // `:17525-17528` — the use-button force only while holdStyle 0.
    if !kite_hold_out(app, held) {
        app.mine_down = true;
        app.mine_released = true;
        app.mine_prev_down = false;
    }
    Some(slot)
}

/// W4-d16 residual 9 — the kite-anchor placement hook
/// (`TileObjectData.CallPostPlacementPlayerHook`,
/// `TileObjectData.cs:5270-5284` → `TEKiteAnchor.Hook_AfterPlacement`,
/// `TEKiteAnchor.cs:41-44` → `TELeashedEntityAnchorWithItem.
/// PlaceFromPlayerPlacementHook`, `TELeashedEntityAnchorWithItem.cs:49-67`
/// → `TELeashedEntityAnchor.PlaceFromPlayerPlacementHook`,
/// `TELeashedEntityAnchor.cs:19-28` → `TileEntity.Place`,
/// `DataStructures/TileEntity.cs:99-108`). The 723 row's
/// `hook_post_place_my_player` carries the callback name with
/// `hook: None` (the generated registry's documented-callback form,
/// `tileobject.rs` module doc); this is the runtime body the app's
/// `place_tile` seam calls after a successful `TileObject.Place`.
///
/// The single-player path (`Main.netMode != 1`): `TileEntity.Place`
/// creates the anchor entity at the cell (the port's
/// `TileEntities::place` — the `ValidTile` kind-723 check +
/// the position-free gate), then `InsertItem(num2)` stores the kite
/// item (`:64`, `TELeashedEntityAnchorWithItem.cs:32-36`). `item_type`
/// is the C# `num2 = heldItem.type` capture (`:53`) — the held kind
/// BEFORE the consumption, threaded from the `place_tile` seam (the
/// slot may be air by the time the hook runs). The hook's own stack
/// consumption (`:54-57`, `!consumable && --stack <= 0 → TurnToAir`)
/// is the C#'s ONLY decrement for the TileObject route
/// (`TileObject.Place` itself never touches the stack); the port's
/// `place_item_and_consume` generic decrement is the stand-in for it
/// (one drain per successful place, the same net effect), so this hook
/// does NOT consume again. The `RespawnLeashedEntity` half (`:35` →
/// `CreateLeashedEntity` → `LeashedKite.NewInstance().SetDefaults
/// (item.shoot)`) is M7-TE-2 — the entity + the stored item stand, the
/// leashed-kite visual unported. Returns whether the entity placed.
pub(crate) fn kite_anchor_place_hook(app: &mut App, tx: i32, ty: i32, item_type: u16) -> bool {
    if item_type == 0 || !is_kite(item_type) {
        return false;
    }
    // `TileEntity.Place` → `TEKiteAnchor.IsTileValidForEntity`
    // (`TEKiteAnchor.cs:21-29`: the cell active + kind 723) + the
    // position-free gate (`TileEntitiesManager.CheckValidTile`).
    // The `place` gate without the self-borrow: the duplicate position and the
    // tile-validity checks run first, then the unchecked insert (same gates as
    // `TileEntities::place`, which needs `&World` while borrowing itself).
    let te_kind = tr_core::tile_entities::TeKind::KiteAnchor;
    if app.world.tile_entities.get_at(tx as i16, ty as i16).is_some() {
        return false;
    }
    if !te_kind.is_tile_valid(&app.world, tx, ty) {
        return false;
    }
    let id = app.world.tile_entities.place_unchecked(te_kind, tx as i16, ty as i16);
    // `InsertItem(num2)` (`:64`): the anchor stores the kite item type
    // (the `TeData::Anchor` payload is the itemType int).
    if let Some(entity) = app.world.tile_entities.by_id_mut(id) {
        entity.data = tr_core::tile_entities::TeData::Anchor(item_type as i32);
    }
    true
}

/// The LMB launch (`ItemCheck_Shoot`'s generic tail `Player.cs:50047` —
/// the kite kinds carry no per-item arm; the spawn point is
/// `RotatedRelativePoint(MountedCenter)` `:47693`, the facing flip
/// `Dot(UnitX.RotatedBy(fullRotation), normalize(MouseWorld - pointPosition))`
/// → `ChangeDir(±1)` `:47700-47722`, the aim normalized to `shootSpeed`
/// `:47787-47798` with the zero/NaN fallback along the ALREADY-flipped
/// `direction` `:47789-47794`, damage `GetWeaponDamage` (the rows are −1 —
/// the kite is a marker, not a shot), knockback `GetWeaponKnockback`).
/// The happy-windy-day achievement (`:50068-50071`,
/// `AchievementsHelper.cs:319-321` → FLY_A_KITE_ON_A_WINDY_DAY "Use")
/// fires on the spawn tick. Returns whether the launch fired.
pub(super) fn kite_launch(app: &mut App, held: ItemSlot, world_pos: Vec2) -> bool {
    let Some(def) = registry::get(held.kind) else {
        return false;
    };
    let Some(proj) = registry::projectile(held.kind) else {
        return false;
    };
    if kite_use_refused(app, held) {
        return false;
    }
    let fx = crate::prefix::prefixed_stats(held.kind, held.prefix);
    let (dmg, spd, kb) = fx.map_or(
        (def.damage, def.shoot_speed, def.knock_back),
        |s| (s.damage, s.shoot_speed, s.knock_back),
    );
    // c2777 — `ItemCheck_Shoot`'s shared launch frame: the aim dot sets the
    // facing FIRST (`Player.cs:47700-47722`; `dot > 0` → 1 else −1, so a
    // zero/NaN dot lands on −1), then a zero/NaN aim fires along that
    // flipped `direction` at `speed` (`:47789-47794`). No kite item is the
    // type-3611 exclusion (`KITE_ITEMS` has no 3611), so the flip is
    // unconditional here.
    let Some((frame, _)) = crate::bow_launch::launch_frame(app, world_pos, spd, None) else {
        return false;
    };
    let (raw, kb) = {
        let Some(p) = app.player.as_ref() else {
            return false;
        };
        (
            dmg as f32 * p.weapon_damage_multiplier(def.class),
            p.weapon_knockback(def, kb),
        )
    };
    let spawn = frame.spawn;
    let shot = frame.vel;
    // c2778 — `Player.cs:50003-50006`: `if (projToShoot == 826) ai12 =
    // Main.rand.Next(3);` → `Projectile.ai[1]`, which `AI_160_Kites`'s
    // `case 826: frame = (int)ai[1]` (`Projectile.cs:49522-49523`) reads.
    // The draw rides the `UpdatePlayers` stream (`ItemCheck` under the
    // `Main.cs:18034` swap) before the spawn; every other kite keeps 0.
    let ai1 = if proj == 826 {
        app.rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .next_range(0, 3) as f32
    } else {
        0.0
    };
    let windy = app.wind.happy_windy_day;
    // `Projectile.NewProjectile` (`Projectile.cs:10943-10944`): `position =
    // (X - width*0.5, Y - height*0.5)`. The pool's spawn seam takes the
    // top-left, so recentre the kite's mounted-centre hitbox here (C5-6; the
    // sentry/minion arms already do this at their own spawn sites).
    let (half_w, half_h) = crate::projectile::proj_data(proj)
        .map_or((0.0, 0.0), |d| (d.w * 0.5, d.h * 0.5));
    let slot = app.projectiles.spawn_with_data_ai_owned(
        proj, app.local_id as u8, spawn.x - half_w, spawn.y - half_h, shot.x, shot.y,
        raw as i32, kb, 0.0, ai1,
    );
    if slot.is_some() && windy {
        // `Player.cs:50068-50070` -> `AchievementsHelper.HandleSpecialEvent(17)`
        // -> `GetCondition("FLY_A_KITE_ON_A_WINDY_DAY", "Use").Complete()`.
        // `notify_custom("Use")` broadcast the key to NINE rows (B1); target
        // the single kite achievement instead.
        let _ = app
            .achievements
            .complete_condition("FLY_A_KITE_ON_A_WINDY_DAY", "Use");
    }
    slot.is_some()
}

#[cfg(test)]
mod w4_d16_kite_use_tests {
    //! W4-d16 — the kite use-path witnesses. WRITTEN NOT RUN (code-only
    //! mode). The 24-id census vs the item rows, the holdStyle hack, the
    //! use refusals (pulley + live-kite CheckUsability), the LMB launch
    //! (one spawn, the achievement gate), the RMB channel arm + the
    //! flag5 release override.
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::World;

    fn kite_app(kind: u16) -> App {
        let mut w = World::new("t".into(), 64, 800);
        w.compute_column_surface();
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        app.local_id = 0;
        let mut pl = crate::player::Player::spawn(&app.world);
        pl.x = 30.0 * 16.0;
        pl.y = 250.0 * 16.0;
        app.player = Some(pl);
        app.camera = Vec2::new(30.0 * 16.0 + 8.0, 250.0 * 16.0 + 8.0);
        app.mouse_pos = Vec2::new(640.0, 360.0); // the 1280x720 centre
        app.inventory[app.selected] = ItemSlot { kind, name: "", count: 1, prefix: 0 };
        app.mine_down = false;
        app
    }

    /// The 24-id census (`ID/ItemID.cs:155`): every id has an item row
    /// whose shoot is a DefaultToKite kind, createTile 723, useStyle 1,
    /// useTime/useAnimation 15, shootSpeed 8, channel FALSE (the kite's
    /// channel is the parameterless `StartChanneling()` arm, not the
    /// item flag — `Item.DefaultToKite` `Item.cs:40051-40059` →
    /// `DefaultToThrownWeapon(projId, 15, 8f)` `:40669-40680`).
    #[test]
    fn w4_d16_kite_the_item_rows_match_default_to_kite() {
        assert_eq!(KITE_ITEMS.len(), KITE_KINDS.len());
        for (i, &item) in KITE_ITEMS.iter().enumerate() {
            let d = registry::get(item).unwrap_or_else(|| panic!("item {item}"));
            assert_eq!(d.projectile, Some(KITE_KINDS[i]), "item {item}");
            assert_eq!(d.tile, Some(723), "the anchor tile");
            assert_eq!(d.use_style, 1);
            assert_eq!((d.use_time, d.use_animation), (15, 15));
            assert_eq!(d.shoot_speed, 8.0);
            assert!(!d.channel, "the item flag stays false");
            assert!(!d.consumable && !d.auto_reuse);
            assert_eq!((d.width, d.height), (20, 28));
        }
        // The three sets are the SAME 24 ids (census: IsAKite `:155`,
        // PlaceTileOnAltUse `:157`, HasAProjectileThatHasAUsabilityCheck `:175`).
        assert!(is_kite(4367) && is_kite(4684) && !is_kite(4682));
    }

    /// The holdStyle hack (`Player.cs:53521-53538`): holdStyle 1 only
    /// while a same-shoot projectile lives AND the use timers are zero;
    /// keys on the item TYPE only (no stack, `:53521`); the `:53535`
    /// `ChangeDir` turns toward the live kite.
    #[test]
    fn w4_d16_kite_the_hold_style_hack() {
        let mut app = kite_app(4367); // shoot 766
        let held = app.inventory[app.selected];
        assert!(!kite_hold_out(&mut app, held), "no kite out");
        app.projectiles.spawn_with_data_ai_owned(766, 0, 500.0, 4000.0, 0.0, 0.0, -1, 0.0, 0.0, 0.0);
        assert!(kite_hold_out(&mut app, held), "the live kite holds");
        app.swing = 0.2;
        assert!(!kite_hold_out(&mut app, held), "the animation gate");
        app.swing = 0.0;
        app.item_time = 0.1;
        assert!(!kite_hold_out(&mut app, held), "the itemTime gate");
        app.item_time = 0.0;
        // c24990/c24991 — the `:53535` ChangeDir toward the live kite (no
        // vertical-dominance gate): a kite to the left flips facing to -1.
        app.player.as_mut().unwrap().facing = 1;
        let left_x = app.player.as_ref().unwrap().center().0 - 40.0;
        app.projectiles.spawn_with_data_ai_owned(766, 0, left_x, 4000.0, 0.0, 0.0, -1, 0.0, 0.0, 0.0);
        assert!(kite_hold_out(&mut app, held));
        assert_eq!(app.player.as_ref().unwrap().facing, -1, "the hack turns toward the kite");
        // c24992 — a 0-stack kite slot is still a kite (type-only check).
        app.inventory[app.selected].count = 0;
        let empty_kite = app.inventory[app.selected];
        assert!(kite_hold_out(&mut app, empty_kite), "the type keys the gate, not the stack");
    }

    /// The use refusals: the pulley (`Player.cs:52719-52722`) and any
    /// live same-owner kite (`CheckUsability` `Projectile.cs:54387-54393`).
    #[test]
    fn w4_d16_kite_the_use_refusals() {
        let mut app = kite_app(4367);
        let held = app.inventory[app.selected];
        assert!(!kite_use_refused(&app, held));
        app.player.as_mut().unwrap().pulley = true;
        assert!(kite_use_refused(&app, held), "the pulley refuses");
        app.player.as_mut().unwrap().pulley = false;
        // A FOREIGN owner's kite does not refuse (the owner gate).
        app.projectiles.spawn_with_data_ai_owned(766, 1, 500.0, 4000.0, 0.0, 0.0, -1, 0.0, 0.0, 0.0);
        assert!(!kite_use_refused(&app, held));
        app.projectiles.spawn_with_data_ai_owned(767, 0, 500.0, 4000.0, 0.0, 0.0, -1, 0.0, 0.0, 0.0);
        assert!(kite_use_refused(&app, held), "ANY own kite refuses (not just the held shoot)");
        // c24992 — a 0-stack kite slot still keys on the item type.
        let mut empty_kite = held;
        empty_kite.count = 0;
        assert!(kite_use_refused(&app, empty_kite), "the type keys the gate, not the stack");
    }

    /// The LMB launch: one press spawns ONE kite at the mounted centre,
    /// the aim scaled to shootSpeed 8; the refused second press spawns
    /// nothing. The windy-day achievement fires on the spawn tick.
    #[test]
    fn w4_d16_kite_the_lmb_launch() {
        let mut app = kite_app(4367);
        // The cursor 80 px right + 20 px above the player's mounted
        // centre (the aim is computed from the SPAWN point, not the
        // camera — `Player.cs:47277-47278`).
        let (mcx, mcy) = app.player.as_ref().unwrap().mounted_center();
        app.mouse_pos = Vec2::new(
            640.0 + (mcx + 80.0 - app.camera.x),
            360.0 + (mcy - 20.0 - app.camera.y),
        );
        let held = app.inventory[app.selected];
        let world_pos = Vec2::new(mcx + 80.0, mcy - 20.0);
        assert!(kite_launch(&mut app, held, world_pos), "the launch fires");
        let live: Vec<_> = app.projectiles.slots().iter().filter(|p| p.active && p.kind == 766).collect();
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].owner, 0);
        let want = Vec2::new(80.0, -20.0).normalize() * 8.0;
        assert!((live[0].vel - want).length() < 1e-3, "the aim × 8");
        // The second launch refuses (CheckUsability).
        assert!(!kite_launch(&mut app, held, world_pos), "the live kite refuses");
        // The windy-day achievement (`Player.cs:50068-50071`).
        let mut app2 = kite_app(4367);
        app2.wind.happy_windy_day = true;
        let held2 = app2.inventory[app2.selected];
        let wp2 = app2.camera + Vec2::new(80.0, -20.0);
        assert!(kite_launch(&mut app2, held2, wp2));
        assert!(
            app2.achievements.take_completed_events().contains(&"FLY_A_KITE_ON_A_WINDY_DAY"),
            "the windy-day kite achievement"
        );
        // The calm day fires nothing.
        let mut app3 = kite_app(4367);
        let held3 = app3.inventory[app3.selected];
        let wp3 = app3.camera + Vec2::new(80.0, -20.0);
        assert!(kite_launch(&mut app3, held3, wp3));
        assert!(app3.achievements.take_completed_events().is_empty());
    }

    /// The RMB channel arm (`Player.cs:43949-43953`): a live kite +
    /// holdStyle 1 + the right button arms the PARAMETERLESS channel
    /// (no cancel key); the release override reads `controlUseTile`.
    #[test]
    fn w4_d16_kite_the_rmb_channel_and_release() {
        let mut app = kite_app(4367);
        let held = app.inventory[app.selected];
        app.projectiles.spawn_with_data_ai_owned(766, 0, 500.0, 4000.0, 0.0, 0.0, -1, 0.0, 0.0, 0.0);
        assert!(kite_hold_out(&mut app, held));
        app.place_down = true;
        app.mine_released = true;
        assert!(kite_channel_arm(&mut app, held, true), "the arm fires");
        let p = app.player.as_ref().unwrap();
        assert!(p.channel);
        assert_eq!(p.channel_item, 4367);
        assert_eq!(p.channel_proj_expected, 0, "the parameterless overload — no cancel key");
        assert_eq!(p.channel_index_expected, 0);
        // c24997/c24998/c24999 — the alt-use flag preconditions
        // (`Player.cs:31822`, `:43143`): LMB held, pending inventory
        // actions, the fake-cursor claim and a buffered switch refuse.
        app.player.as_mut().unwrap().channel = false;
        app.mine_down = true;
        assert!(!kite_channel_arm(&mut app, held, true), "LMB held");
        app.mine_down = false;
        app.mine_released = false;
        assert!(!kite_channel_arm(&mut app, held, true), "no releaseUseItem");
        app.mine_released = true;
        // A held mouseItem is not a pending inventory action (A01-0002).
        app.mouse_item = ItemSlot { kind: 1, name: "", count: 1, prefix: 0 };
        assert!(kite_channel_arm(&mut app, held, true), "a held mouseItem is not pending");
        app.mouse_item = crate::item::EMPTY_SLOT;
        app.player.as_mut().unwrap().channel = false;
        app.fake_cursor.add(99, 1, 0);
        assert!(!kite_channel_arm(&mut app, held, true), "the fake cursor pending");
        app.fake_cursor.reset();
        app.selection.buffered = 1;
        assert!(!kite_channel_arm(&mut app, held, true), "the buffered change");
        app.selection.buffered = -1;
        // The LMB release does NOT drop the kite channel (flag5 reads
        // controlUseTile); the RMB release does.
        app.mine_down = false;
        assert!(!kite_channel_release(&app, held), "the LMB is not flag5 for kites");
        app.place_down = false;
        assert!(kite_channel_release(&app, held), "the RMB release drops it");
        // The buffered switch drops it too (`:43210-43213`).
        app.place_down = true;
        app.selection.buffered = 1;
        assert!(kite_channel_release(&app, held), "the buffered switch");
        app.selection.buffered = -1;
        // c24995/c24996 — pending inventory actions drop it too
        // (`:43206-43209`).
        assert!(!kite_channel_release(&app, held));
        app.mouse_item = ItemSlot { kind: 1, name: "", count: 1, prefix: 0 };
        assert!(
            !kite_channel_release(&app, held),
            "a held mouseItem does not drop the channel (A01-0002)"
        );
        app.mouse_item = crate::item::EMPTY_SLOT;
        app.fake_cursor.add(99, 1, 0);
        assert!(kite_channel_release(&app, held), "the fake cursor pending");
        app.fake_cursor.reset();
    }

    /// The dispatch wiring: one editing tick with the LMB press edge
    /// launches the kite and starts the swing; the held follow-up ticks
    /// spawn nothing (the refusal + the swing gate).
    #[test]
    fn w4_d16_kite_the_editing_tick_launches_once() {
        let mut app = kite_app(4367);
        app.mouse_pos = Vec2::new(640.0 + 80.0, 360.0);
        app.mine_down = true;
        app.mine_prev_down = false;
        app.mine_released = true;
        let screen = Vec2::new(1280.0, 720.0);
        super::super::update_editing(&mut app, 1.0 / 60.0, screen);
        let count = |a: &App| a.projectiles.slots().iter().filter(|p| p.active && p.kind == 766).count();
        assert_eq!(count(&app), 1, "the press launches one");
        assert!(app.swing > 0.0, "the useStyle-1 swing starts");
        for _ in 0..20 {
            super::super::update_editing(&mut app, 1.0 / 60.0, screen);
        }
        assert_eq!(count(&app), 1, "the held button never re-launches");
    }

    /// c25006 — the anchor placement route (`use_tile_item`) refuses while a
    /// live kite is out (`CheckUsability` `Projectile.cs:54387-54393` via
    /// `Player.cs:52954-52957`): no 723 entity / anchor is created.
    #[test]
    fn c25006_a_live_kite_refuses_the_anchor_placement() {
        let mut app = kite_app(4367);
        app.projectiles.spawn_with_data_ai_owned(766, 0, 500.0, 4000.0, 0.0, 0.0, -1, 0.0, 0.0, 0.0);
        let held = app.inventory[app.selected];
        assert!(kite_use_refused(&app, held), "the live kite trips CheckUsability");
        let i = app.world.index(10, 10);
        app.world.tiles[i] = tr_core::tile::Tile { kind: 723, ..Default::default() };
        app.world.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        assert!(
            !super::super::use_tile_item(&mut app, 10, 10),
            "the live kite refuses the anchor placement"
        );
        assert!(app.world.tile_entities.get_at(10, 10).is_none(), "no anchor entity");
    }

    /// Residual 8 — the afk-counter gate (`Player.cs:25678-25695`): the
    /// standing-still + idle + no-control tick bumps both counters; any
    /// control, motion or (non-kite) swing zeroes them; a held KITE keeps
    /// counting through its swing (`IsAKite[HeldItem]`); the carried
    /// mouse item and sitting/sleeping zero the kiting counter only.
    #[test]
    fn w4_d16_kite_the_afk_counter_gate() {
        let mut app = kite_app(4367);
        {
            let p = app.player.as_mut().unwrap();
            p.vx = 0.0;
            p.vy = 0.0;
        }
        afk_counter_tick(&mut app, 0, false);
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.afk_counter, p.afk_counter_for_kiting), (1, 1));
        // The motion refusal (`IsConsideredStandingStill`, `:3310-3319`).
        app.player.as_mut().unwrap().vx = 0.05;
        afk_counter_tick(&mut app, 0, false);
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.afk_counter, p.afk_counter_for_kiting), (0, 0), "0.05 is NOT < 0.05");
        app.player.as_mut().unwrap().vx = 0.0;
        // The control refusals (`:25678`'s !control chain).
        app.player.as_mut().unwrap().control_jump = true;
        afk_counter_tick(&mut app, 0, false);
        assert_eq!(app.player.as_ref().unwrap().afk_counter, 0);
        app.player.as_mut().unwrap().control_jump = false;
        afk_counter_tick(&mut app, 0, true);
        assert_eq!(app.player.as_ref().unwrap().afk_counter, 0, "controlTorch refuses");
        // The swing refusal — EXCEPT the held kite (`IsAKite[HeldItem]`).
        afk_counter_tick(&mut app, 5, false);
        assert_eq!(app.player.as_ref().unwrap().afk_counter, 1, "the held kite counts through the swing");
        app.inventory[app.selected] = ItemSlot { kind: 1, name: "", count: 1, prefix: 0 };
        afk_counter_tick(&mut app, 5, false);
        assert_eq!(app.player.as_ref().unwrap().afk_counter, 0, "the pickaxe swing refuses");
        app.inventory[app.selected] = ItemSlot { kind: 4367, name: "", count: 1, prefix: 0 };
        // The mouse-item zero (`:25688-25691`) — kiting only.
        afk_counter_tick(&mut app, 0, false);
        app.mouse_item = ItemSlot { kind: 1, name: "", count: 1, prefix: 0 };
        afk_counter_tick(&mut app, 0, false);
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.afk_counter, p.afk_counter_for_kiting), (2, 0));
        app.mouse_item = crate::item::EMPTY_SLOT;
        // The sitting zero (`:25692-25695`).
        app.player.as_mut().unwrap().sitting = true;
        afk_counter_tick(&mut app, 0, false);
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.afk_counter, p.afk_counter_for_kiting), (3, 0));
        // The petting zero (`:25692-25695`) — `afkCounter` still increments.
        app.player.as_mut().unwrap().sitting = false;
        app.player.as_mut().unwrap().petting.is_petting = true;
        afk_counter_tick(&mut app, 0, false);
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.afk_counter, p.afk_counter_for_kiting), (4, 0));
    }

    /// Residual 8 — the selectedKite scan (`RefreshAutoKitingFromItemTypeAndSlot`
    /// `Player.cs:12926-12932`): the held item wins first (`:12981`), then
    /// the lowest inventory slot (`:12988`); the −1 clear is ResetEffects'
    /// (`:18533`, the Player::update block).
    #[test]
    fn w4_d16_kite_the_selected_kite_scan() {
        let mut app = kite_app(4367);
        app.player.as_mut().unwrap().selected_kite = -1;
        refresh_selected_kite(&mut app);
        assert_eq!(app.player.as_ref().unwrap().selected_kite, app.selected as i32, "the held kite");
        // The held pickaxe: the scan finds the inventory kite.
        let mut app2 = kite_app(1);
        app2.inventory[7] = ItemSlot { kind: 4379, name: "", count: 1, prefix: 0 };
        app2.inventory[3] = ItemSlot { kind: 4367, name: "", count: 1, prefix: 0 };
        app2.player.as_mut().unwrap().selected_kite = -1;
        refresh_selected_kite(&mut app2);
        assert_eq!(app2.player.as_ref().unwrap().selected_kite, 3, "the FIRST kite slot");
        // No kite anywhere: stays −1.
        let mut app3 = kite_app(1);
        app3.player.as_mut().unwrap().selected_kite = -1;
        refresh_selected_kite(&mut app3);
        assert_eq!(app3.player.as_ref().unwrap().selected_kite, -1);
    }

    /// Residual 8 — the afk auto-kite override (`PickItemSelectionOverride`
    /// `Player.cs:17522-17530`): the 3600 gate + the pinned slot select;
    /// holdStyle 0 forces the use button (the press-edge pair), a live
    /// kite (holdStyle 1) keeps the button untouched; the noItems lock
    /// refuses.
    #[test]
    fn w4_d16_kite_the_afk_auto_kite_override() {
        let mut app = kite_app(4367);
        {
            let p = app.player.as_mut().unwrap();
            p.selected_kite = app.selected as i32;
            p.afk_counter_for_kiting = AFK_TIME_NEEDED_FOR_AUTO_KITING - 1;
        }
        assert_eq!(afk_auto_kite_override(&mut app), None, "one tick short");
        app.player.as_mut().unwrap().afk_counter_for_kiting = AFK_TIME_NEEDED_FOR_AUTO_KITING;
        app.mine_down = false;
        assert_eq!(afk_auto_kite_override(&mut app), Some(app.selected), "the gate fires");
        assert!(app.mine_down && app.mine_released && !app.mine_prev_down, "the use-button force");
        // A live kite (holdStyle 1): the override selects but never forces.
        app.projectiles.spawn_with_data_ai_owned(766, 0, 500.0, 4000.0, 0.0, 0.0, -1, 0.0, 0.0, 0.0);
        app.mine_down = false;
        app.mine_released = false;
        assert_eq!(afk_auto_kite_override(&mut app), Some(app.selected));
        assert!(!app.mine_down, "holdStyle 1 keeps the button");
        // The noItems refusal.
        app.player.as_mut().unwrap().no_items = true;
        assert_eq!(afk_auto_kite_override(&mut app), None);
        app.player.as_mut().unwrap().no_items = false;
        // The isOperatingAnotherEntity refusal (`:17522` / `:25756`): a live
        // Jim's Drone (1020) or Remote Control Car (1105) blocks the override.
        app.player.as_mut().unwrap().owned_projectile_counts[1020] = 1;
        assert_eq!(afk_auto_kite_override(&mut app), None, "the drone blocks");
        app.player.as_mut().unwrap().owned_projectile_counts[1020] = 0;
        app.player.as_mut().unwrap().owned_projectile_counts[1105] = 1;
        assert_eq!(afk_auto_kite_override(&mut app), None, "the rc car blocks");
        app.player.as_mut().unwrap().owned_projectile_counts[1105] = 0;
        // The unpinned slot refuses.
        app.player.as_mut().unwrap().selected_kite = -1;
        assert_eq!(afk_auto_kite_override(&mut app), None);
    }

    /// Residual 9 — the 723 anchor row census (`TileObjectData.cs:4489-4518`):
    /// the 1x1 Style1x1 base, the bottom solid anchor + the four alternates
    /// (top/left/right/wall), the `TEKiteAnchor.Hook_AfterPlacement`
    /// post-place callback, frame_important. The generated registry row
    /// (`tileobject/registry.rs` D_723) matches.
    #[test]
    fn w4_d16_kite_the_anchor_tile_row() {
        let def = tr_core::tileobject::def_for_tile(723).expect("the 723 row");
        assert_eq!((def.width, def.height), (1, 1));
        assert_eq!(def.origin, tr_core::tileobject::Point16::new(0, 0));
        assert!(def.uses_custom_can_place, "the TileObject route");
        assert!(def.frame_important);
        assert_eq!(def.alternates.len(), 4, "the top/left/right/wall alternates");
        assert_eq!(
            def.hook_post_place_my_player.callback,
            "TEKiteAnchor.Hook_AfterPlacement"
        );
        assert_eq!(def.hook_post_place_my_player.bad_return, -1);
        assert!(def.hook_post_place_my_player.processed_coordinates);
        // The bottom anchor (43 = SolidTile|SolidWithTop|SolidSide|AlternateTile).
        assert_eq!(def.anchor_bottom.ty, 43);
        // The kite items all place 723 (`Item.DefaultToKite`, `Item.cs:40051`).
        for &item in KITE_ITEMS.iter() {
            assert_eq!(registry::get(item).unwrap().tile, Some(723), "item {item}");
        }
    }

    /// Residual 9 — the anchor place hook (`TELeashedEntityAnchorWithItem.
    /// PlaceFromPlayerPlacementHook` → `TileEntity.Place` + `InsertItem`):
    /// a placed 723 cell gains a KiteAnchor entity storing the held kite
    /// item; the position-free gate refuses a second entity on the cell.
    #[test]
    fn w4_d16_kite_the_anchor_place_hook() {
        let mut app = kite_app(4367);
        // A 723 anchor cell at (10, 10) — active, kind 723.
        let i = app.world.index(10, 10);
        app.world.tiles[i] = tr_core::tile::Tile { kind: 723, ..Default::default() };
        app.world.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        assert!(kite_anchor_place_hook(&mut app, 10, 10, 4367), "the hook places");
        let te = app.world.tile_entities.get_at(10, 10).expect("the entity");
        assert_eq!(te.kind, tr_core::tile_entities::TeKind::KiteAnchor);
        assert_eq!(te.data, tr_core::tile_entities::TeData::Anchor(4367), "the stored kite");
        // The position-free gate refuses a duplicate.
        assert!(!kite_anchor_place_hook(&mut app, 10, 10, 4367), "the cell is taken");
        // A non-kite item refuses.
        assert!(!kite_anchor_place_hook(&mut app, 11, 10, 1));
        // The ValidTile gate: a non-723 cell refuses.
        let j = app.world.index(12, 10);
        app.world.tiles[j] = tr_core::tile::Tile { kind: 1, ..Default::default() };
        app.world.tiles[j].flags |= tr_core::tile::FLAG_ACTIVE;
        assert!(!kite_anchor_place_hook(&mut app, 12, 10, 4367), "the kind gate");
    }

    /// Residual 9 — the anchor kill chain (`WorldGen.cs:64320-64323` +
    /// `:64504`): breaking the 723 cell removes the entity and drops
    /// the stored kite item through `object_drops`; an empty anchor
    /// (itemType 0) drops nothing; the type mismatch leaves a foreign
    /// entity untouched.
    #[test]
    fn w4_d16_kite_the_anchor_kill_chain() {
        let mut w = World::new("t".into(), 40, 40);
        let i = w.index(10, 10);
        w.tiles[i] = tr_core::tile::Tile { kind: 723, ..Default::default() };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let id = w.tile_entities.place_unchecked(tr_core::tile_entities::TeKind::KiteAnchor, 10, 10);
        w.tile_entities.by_id_mut(id).unwrap().data =
            tr_core::tile_entities::TeData::Anchor(4367);
        let mut rng = tr_core::UnifiedRandom::new(0);
        let kill = tr_core::edit::kill_tile(&mut w, 10, 10, false, &mut rng).expect("the break");
        assert!(w.tile_entities.get_at(10, 10).is_none(), "the entity removed");
        assert_eq!(kill.object_drops.len(), 1, "the stored-item drop");
        assert_eq!(kill.object_drops[0].item, Some(4367));
        assert_eq!((kill.object_drops[0].x, kill.object_drops[0].y), (10, 10));
        // The empty anchor drops nothing but still removes the entity.
        let j = w.index(11, 10);
        w.tiles[j] = tr_core::tile::Tile { kind: 723, ..Default::default() };
        w.tiles[j].flags |= tr_core::tile::FLAG_ACTIVE;
        w.tile_entities.place_unchecked(tr_core::tile_entities::TeKind::KiteAnchor, 11, 10);
        let kill2 = tr_core::edit::kill_tile(&mut w, 11, 10, false, &mut rng).expect("the break");
        assert!(w.tile_entities.get_at(11, 10).is_none());
        assert!(kill2.object_drops.is_empty(), "itemType 0 drops nothing");
        // A plain 723 cell with no entity breaks cleanly (no drop).
        let k = w.index(12, 10);
        w.tiles[k] = tr_core::tile::Tile { kind: 723, ..Default::default() };
        w.tiles[k].flags |= tr_core::tile::FLAG_ACTIVE;
        let kill3 = tr_core::edit::kill_tile(&mut w, 12, 10, false, &mut rng).expect("the break");
        assert!(kill3.object_drops.is_empty());
    }

    /// Residual 8 — the fully-reeled kite kill zeroes both afk counters
    /// (`Projectile.cs:49463-49468`): the auto-kite re-arms only after
    /// another afk minute.
    #[test]
    fn w4_d16_kite_the_reeled_kill_zeroes_the_afk_counters() {
        let w = World::new("t".into(), 300, 200);
        let mut pl = crate::player::Player::spawn(&w);
        pl.afk_counter = 500;
        pl.afk_counter_for_kiting = AFK_TIME_NEEDED_FOR_AUTO_KITING;
        let mut p = crate::projectile::Projectile::default();
        p.active = true;
        p.kind = 766;
        p.owner = 0;
        p.w = 4.0;
        p.h = 4.0;
        p.tile_collide = true;
        p.ai[0] = 4.0; // the fully-reeled string
        p.local_ai[2] = 4.0;
        let (pcx, pcy) = pl.center();
        // Beyond the 4-px string: the reel snap fires, num10 == num kills.
        p.pos = Vec2::new(pcx - 2.0, pcy - 100.0 - 2.0);
        let ctx = crate::projectile_ai_kites::KiteContext {
            selected_shoot: 766, item_animation: 0, control_use_item: false,
        };
        struct NoRng;
        impl tr_core::loot::DropRng for NoRng {
            fn next_range(&mut self, min: i32, _max: i32) -> i32 { min }
            fn next_float(&mut self) -> f32 { 0.0 }
        }
        crate::projectile_ai_kites::kite_step(
            &mut p, &w, Some(&mut pl), &ctx, (0.0, 0.0, 0.0, 0.0),
            &mut NoRng, 0, 3, 3,
        );
        assert!(!p.active, "the fully-reeled kill");
        assert_eq!((pl.afk_counter, pl.afk_counter_for_kiting), (0, 0), "the afk resets");
    }

    /// C5-5 + c2777 (`Player.cs:47700-47722`, `:47789-47794`): the aim dot
    /// runs BEFORE the fallback — a zero aim (`dot == 0`) takes the
    /// `else` arm `ChangeDir(-1)`, so the player faces −1 and the shot runs
    /// along the FLIPPED facing at shootSpeed 8.
    #[test]
    fn c5_5_a_zero_aim_fires_along_the_flipped_facing() {
        let mut app = kite_app(4367);
        assert_eq!(app.player.as_ref().unwrap().facing, 1, "the rig starts facing right");
        let (mcx, mcy) = app.player.as_ref().unwrap().mounted_center();
        let spawn = app
            .player
            .as_ref()
            .unwrap()
            .rotated_relative_point(Vec2::new(mcx, mcy), 0);
        let held = app.inventory[app.selected];
        assert!(kite_launch(&mut app, held, spawn), "the zero aim still fires");
        assert_eq!(
            app.player.as_ref().unwrap().facing,
            -1,
            "dot 0 takes the ChangeDir(-1) arm (Player.cs:47714-47721)"
        );
        let live: Vec<_> = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| p.active && p.kind == 766)
            .collect();
        assert_eq!(live.len(), 1);
        assert!(
            (live[0].vel - Vec2::new(-8.0, 0.0)).length() < 1e-3,
            "the shot runs along the flipped facing at shootSpeed 8"
        );
    }

    /// c2777 — the aim dot flips the facing both ways (`ChangeDir(±1)`,
    /// `Player.cs:47714-47721`): aiming right from a left-facing player
    /// sets +1; aiming left from a right-facing player sets −1.
    #[test]
    fn c2777_the_aim_dot_flips_the_facing_before_the_shot() {
        let mut app = kite_app(4367);
        app.player.as_mut().unwrap().facing = -1;
        let (mcx, mcy) = app.player.as_ref().unwrap().mounted_center();
        let spawn = app
            .player
            .as_ref()
            .unwrap()
            .rotated_relative_point(Vec2::new(mcx, mcy), 0);
        let held = app.inventory[app.selected];
        assert!(kite_launch(&mut app, held, spawn + Vec2::new(80.0, 0.0)));
        assert_eq!(app.player.as_ref().unwrap().facing, 1, "aim right → direction 1");
        let mut app2 = kite_app(4367);
        assert_eq!(app2.player.as_ref().unwrap().facing, 1);
        let (mcx2, mcy2) = app2.player.as_ref().unwrap().mounted_center();
        let spawn2 = app2
            .player
            .as_ref()
            .unwrap()
            .rotated_relative_point(Vec2::new(mcx2, mcy2), 0);
        let held2 = app2.inventory[app2.selected];
        assert!(kite_launch(&mut app2, held2, spawn2 + Vec2::new(-80.0, 0.0)));
        assert_eq!(app2.player.as_ref().unwrap().facing, -1, "aim left → direction -1");
    }

    /// c2778 (`Player.cs:50003-50006`): `if (projToShoot == 826) ai12 =
    /// Main.rand.Next(3);` → `Projectile.ai[1]`, read by `AI_160_Kites`'s
    /// `case 826: frame = (int)ai[1]` (`Projectile.cs:49522-49523`). The
    /// Kite Pigron (item 4613 → 826) spends ONE `UpdatePlayers` draw; the
    /// other kites leave `ai[1] = 0` and draw nothing.
    #[test]
    fn c2778_the_pigron_kite_draws_ai1() {
        let mut app = kite_app(4613);
        let (mcx, mcy) = app.player.as_ref().unwrap().mounted_center();
        let spawn = app
            .player
            .as_ref()
            .unwrap()
            .rotated_relative_point(Vec2::new(mcx, mcy), 0);
        let held = app.inventory[app.selected];
        let before = app
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .peek();
        assert!(kite_launch(&mut app, held, spawn + Vec2::new(80.0, 0.0)));
        assert_ne!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            before,
            "the Next(3) draw advanced the UpdatePlayers stream"
        );
        let live = app
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && p.kind == 826)
            .expect("the 826 kite");
        assert!(
            (0.0..=2.0).contains(&live.ai[1]) && live.ai[1] == live.ai[1].floor(),
            "ai[1] is the integer Next(3) frame pick, got {}",
            live.ai[1]
        );
        let mut app2 = kite_app(4367);
        let (mcx2, mcy2) = app2.player.as_ref().unwrap().mounted_center();
        let spawn2 = app2
            .player
            .as_ref()
            .unwrap()
            .rotated_relative_point(Vec2::new(mcx2, mcy2), 0);
        let held2 = app2.inventory[app2.selected];
        assert!(kite_launch(&mut app2, held2, spawn2 + Vec2::new(80.0, 0.0)));
        let live2 = app2
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && p.kind == 766)
            .expect("the 766 kite");
        assert_eq!(live2.ai[1], 0.0, "no draw for the other kites");
    }

    /// C5-6 (`Projectile.cs:10876-10877`): `NewProjectile` recentres by half
    /// the hitbox; the pool's spawn seam takes the top-left, so the kite must
    /// be offset by `-w/2, -h/2`.
    #[test]
    fn c5_6_the_kite_spawn_is_recentred_by_half_its_hitbox() {
        let mut app = kite_app(4367);
        let (mcx, mcy) = app.player.as_ref().unwrap().mounted_center();
        let spawn = app
            .player
            .as_ref()
            .unwrap()
            .rotated_relative_point(Vec2::new(mcx, mcy), 0);
        let world_pos = spawn + Vec2::new(80.0, -20.0);
        let held = app.inventory[app.selected];
        assert!(kite_launch(&mut app, held, world_pos));
        let live = app
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && p.kind == 766)
            .expect("the launched kite");
        let d = crate::projectile::proj_data(766).expect("the kite projectile row");
        let want = spawn - Vec2::new(d.w * 0.5, d.h * 0.5);
        assert!(
            (live.pos - want).length() < 1e-3,
            "the spawn is the centre minus half the hitbox"
        );
    }
}
