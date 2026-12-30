//! The bucket / sponge liquid family (W4-g45 doc-sweep) —
//! `Player.ItemCheck_UseBuckets` (`Player.cs:46795-46981`), called from
//! `ItemCheck_OwnerOnlyCode` (`Player.cs:43987`) every tick the item-use tick
//! runs. The twelve kinds: Empty Bucket 205, Water Bucket 206, Lava Bucket
//! 207, Honey Bucket 1128, Bottomless Bucket 3031, Super Absorbant Sponge
//! 3032, Bottomless Lava Bucket 4820, Lava Absorbant Sponge 4872, Bottomless
//! Honey Bucket 5302, Honey Absorbant Sponge 5303, Ultra Absorbant Sponge
//! 5304, Bottomless Shimmer Bucket 5364 (`ID/ItemID.cs:2093-2097/:3939/
//! :7745-7747/:11323/:11427/:12287-12291/:12411`).
//!
//! The action is NOT a use-start arm: the generic use-start
//! (`Player.cs:43143` → `ItemCheck_StartActualUse`) swings the item, and the
//! bucket action fires mid-swing whenever `ItemTimeIsZero && itemAnimation > 0
//! && controlUseItem` (`:46806`) and the cursor is in the Simple reach rect
//! (`:46797`). A refusal leaves `itemTime` at zero, so the action retries every
//! tick while held; a success re-arms `ApplyItemTime` (`useTime`). All twelve
//! kinds are `autoReuse` (`Item.cs:3958-3985/:13878-13885/:28072-28084`), so
//! the swing restarts the moment it ends and the cadence is continuous.
//!
//! The pickup arm converts the Empty Bucket into the filled bucket it drew
//! (honey → 1128, lava → 207, else water → 206; shimmer is refused for 205),
//! the sponges draw without consuming, and the placement arm pours a full 255
//! cell and hands back an Empty Bucket (the bottomless kinds keep their
//! stack). The item hand-back rides `PutItemInInventoryFromItemUsage`
//! (`Player.cs:42544-42563`). The five `PlaySound(19, position)` splashes
//! (`:46851/:46912/:46932/:46952/:46970`, the S1-E-21f deferred bucket family)
//! land here on the `UpdatePlayers` stream through `Audio::play_splash_sound`.
//!
//! W4-g46 SEAL carry: the g45 doc-sweep module (`fa96cf32a`) taken verbatim
//! onto the RE-FOLD union — the `add_water(&mut World)` / `wake_around`
//! signatures it calls are the union's g45b-guarded forms (research/69
//! ADDENDUM A1/A4; research/252 step 5).
//!
//! Documented deviation (AUDIT 3 c2763; recorded in `docs/ANALYSIS.md`
//! "Deliberate stand-ins (the bucket port)"): the C# `ItemCheck_UseBuckets`
//! (`Player.cs:46795-46808`) has no stack guard. After the last bucket
//! empties (`sItem.stack--` → 0, `Player.cs:46833`/`:46838`/`:46847`/
//! `:46918`/`:46938`/`:46958`) and `PutItemInInventoryFromItemUsage(205)`
//! (`:42544-42563`) lands the Empty Bucket in another partial 205 stack,
//! the selected slot keeps the used kind with `stack == 0` (still `IsAir`,
//! `Item.cs:379-388`), so `ItemTimeIsZero && itemAnimation > 0 &&
//! controlUseItem` (`:46806`) re-enters the action mid-swing and
//! `sItem.stack--` can drive the stack negative. The port's `count` is a
//! `u32` and the ghost slot would re-pour/re-pick on every `itemTime`
//! expiry of the same swing, so the port refuses the action once the count
//! reaches zero (a one-action-per-stack floor; see `use_buckets`) and
//! clears the emptied slot at the swing end (`:43234-43238` `TurnToAir`).

use tr_core::tile::LiquidKind;
use tr_core::{edit, tiledata as td};

use crate::app::App;
use crate::item::ItemSlot;
use crate::registry;

use super::super::items::{
    spawn_inventory_overflow_drop, spawn_item_drop_centre, spawn_item_drop_centre_prefix,
};

/// `Tile.liquidType()` (`Tile.cs:235-238`) as the port's kind code.
fn lq_code(k: LiquidKind) -> u8 {
    match k {
        LiquidKind::Water => 0,
        LiquidKind::Lava => 1,
        LiquidKind::Honey => 2,
        LiquidKind::Shimmer => 3,
    }
}

/// The kind for a `liquidType(int)` write (`Tile.cs:216-233`).
fn lq_kind(c: u8) -> LiquidKind {
    match c {
        1 => LiquidKind::Lava,
        2 => LiquidKind::Honey,
        3 => LiquidKind::Shimmer,
        _ => LiquidKind::Water,
    }
}

/// The four sponge kinds — the pickup arm's `num2 <= 100` box-sum exemption
/// (`Player.cs:46824/:46829`: `sItem.type != 3032 && != 4872 && != 5303 &&
/// != 5304`). They draw a single cell without the 100-unit neighbourhood min.
fn is_sponge(kind: u16) -> bool {
    matches!(kind, 3032 | 4872 | 5303 | 5304)
}

/// Whether the held kind is one of the twelve bucket/sponge kinds
/// (`Player.cs:46797`'s type gate).
fn is_bucket(kind: u16) -> bool {
    matches!(
        kind,
        205 | 206 | 207 | 1128 | 3031 | 3032 | 4820 | 4872 | 5302 | 5303 | 5304 | 5364
    )
}

/// The live held item — `Player.inventory[selectedItem]` (`HeldItem`,
/// `Player.cs:3840`). While the cursor stack owns the live slot
/// (`PickItemSelectionOverride` sets `selectedItem = 58`, `:17511-17517`;
/// `inventory[58] = Main.mouseItem.Clone()`, `:5125`), the port's override is
/// `SelectionState::cursor_selected` + `app.mouse_item`.
fn held_item(app: &App) -> ItemSlot {
    if app.selection.cursor_selected {
        app.mouse_item
    } else {
        app.inventory[app.selected]
    }
}

/// Mutable live held slot for `sItem.stack--` (`Player.cs:46833`/`:46838`/
/// `:46847`/`:46918`/`:46938`/`:46958`) and the `TurnToAir` cleanup.
fn held_item_mut(app: &mut App) -> &mut ItemSlot {
    if app.selection.cursor_selected {
        &mut app.mouse_item
    } else {
        &mut app.inventory[app.selected]
    }
}

/// `Player.ItemCheck_UseBuckets` (`Player.cs:46795-46981`). Returns `true`
/// when the held item is a bucket/sponge (the caller consumes the tick — the
/// C# bucket has `damage = -1`, no pick/axe/hammer and no `createTile`, so it
/// never mines, melees or places; the bug-net precedent). The swing start is
/// the generic autoReuse use-start, NOT reach-gated; the liquid action is.
pub(crate) fn use_buckets(app: &mut App, tx: i32, ty: i32) -> bool {
    let held = held_item(app);
    if !is_bucket(held.kind) {
        return false;
    }
    if held.count == 0 {
        // `Player.cs:43234-43238` — `itemAnimation == 0 && item.IsAir &&
        // type != 0` → `TurnToAir`: the emptied bucket clears at the swing
        // end (the port keeps the kind through the swing, like the C#).
        //
        // DOCUMENTED DEVIATION (AUDIT 3 c2763): `ItemCheck_UseBuckets`
        // (`Player.cs:46795-46808`) carries NO stack guard. Once a pour or
        // pickup empty the last bucket (`sItem.stack--` → 0, `:46833`/
        // `:46838`/`:46847`/`:46918`/`:46938`/`:46958`) and
        // `PutItemInInventoryFromItemUsage(205)` (`:42544-42563`) stores the
        // Empty Bucket in another partial 205 stack, the selected slot stays
        // on the used kind with `stack == 0` (still `IsAir`, `Item.cs:379-388`)
        // and `!ItemTimeIsZero || itemAnimation <= 0 || !controlUseItem`
        // (`:46806`) lets the next `itemTime` expiry re-enter the action
        // mid-swing (`sItem.stack--` can then go to -1). The port's `count`
        // is a `u32` and the ghost slot would re-pour/re-pick per `itemTime`
        // inside one swing, so the port refuses the zero-count action
        // mid-swing (a one-action-per-stack floor, the safe stand-in) and
        // clears the emptied slot to `EMPTY_SLOT` at the swing end, the
        // `TurnToAir` tick (`Player.cs:43234-43238`).
        if app.swing <= 0.0 {
            *held_item_mut(app) = crate::item::EMPTY_SLOT;
            return false;
        }
        return true;
    }
    // The generic use-start (`Player.cs:43143` gate →
    // `ItemCheck_StartActualUse` `:52381-52404` → `ApplyItemAnimation`): all
    // twelve kinds are autoReuse, so the swing restarts the moment it ends
    // (the frame-head auto-reuse block forces `mine_released`). The start
    // gate carries NO `attackCD` term (c24907): `StartActualUse` zeroes
    // `attackCD` (`:52402`) and `Player.Update` resets it at
    // `itemAnimation == 0` (`:24892-24895`), so an extra `attack_cd` gate
    // delayed the auto-reuse by one tick (15 vs 14 tick cycle). The same
    // gate vetoes a buffered selection change (`:43143`
    // `HasBufferedChange`) and pending inventory actions (`:52704-52707`: an
    // armed fake cursor only, not a held mouseItem — A01-0002).
    // `start_use_timers` is the port's
    // ApplyItemAnimation + reuse-lock + UseSound seam (buckets carry no
    // UseSound, so the start is silent). `item_time` is left alone — the C#
    // cadence is purely itemTime-driven across swing boundaries.
    if app.mine_down
        && !app.mouse_interface_now()
        && app.swing <= 0.0
        && app.reuse_delay <= 0.0
        && !crate::app::clicks::local_player_has_pending_inventory_actions(app)
        && !app.selection.has_buffered_change()
    {
        super::start_use_timers(app, held);
    }
    // `:46797` — the Simple reach rect with the item's tileBoost
    // (`TileReachCheckSettings.cs:81-85`, multiplier 1 / limit 20) AND the
    // `noBuilding` term: the DD2 arena building block (`DD2Event.Ongoing` →
    // `FindArenaHitbox` → `ShouldBlockBuilding(Center)` → `noBuilding = true;
    // AddBuff(199, 3)`, `Player.cs:26147-26155`) refuses the bucket exactly
    // like a miss, BEFORE the icon latch. It is NOT the frozen/webbed CC gate.
    let boost = registry::get(held.kind).map_or(0, |d| d.tile_boost);
    let in_reach = app.player.as_ref().is_some_and(|p| {
        !p.no_building
            && super::tile_in_reach_rect(
                p,
                tx,
                ty,
                p.tile_range_x() as i32,
                p.tile_range_y() as i32,
                boost,
            )
    });
    if !in_reach {
        return true;
    }
    // `Player.cs:46324-46328`: a bucket in reach arms the cursor icon (and
    // its `Main.ItemIconCacheUpdate` linger) BEFORE the ItemTimeIsZero gate,
    // so the icon shows on hover, not only on the swing. The
    // `Main.GamepadDisableCursorItemIcon` gate has no port state.
    if let Some(p) = app.player.as_mut() {
        p.cursor_item_icon_enabled = true;
    }
    app.cursor_item_icon_enabled = true;
    app.item_icon_cache_update(held.kind);
    // `:46329` — `!ItemTimeIsZero || itemAnimation <= 0 || !controlUseItem`.
    // The integer tick read is the port's volley convention (no raw float
    // compare against a sub-tick residue).
    if super::ticks_of(app.item_time) > 0
        || app.swing <= 0.0
        || !app.mine_down
        || app.mouse_interface_now()
    {
        return true;
    }
    bucket_action(app, tx, ty, held);
    true
}

/// One fired bucket action — the pickup (`:46333-46424`) or placement
/// (`:46425-46503`) branch. Refusals return without re-arming `itemTime`, so
/// the action retries next tick while held.
fn bucket_action(app: &mut App, tx: i32, ty: i32, held: ItemSlot) {
    let kind = held.kind;
    let Some(target) = app.world.tile(tx, ty).copied() else {
        return;
    };
    let tk = target.liquid_kind();
    // `:46333` — the pickup-branch selector.
    let pickup = (kind == 205 && tk != LiquidKind::Shimmer)
        || (kind == 3032 && (lq_code(tk) == 0 || tk == LiquidKind::Shimmer))
        || (kind == 4872 && tk == LiquidKind::Lava)
        || (kind == 5303 && tk == LiquidKind::Honey)
        || kind == 5304;
    if pickup {
        bucket_pickup(app, tx, ty, held, target, tk);
    } else {
        bucket_place(app, tx, ty, held, target);
    }
}

/// The pickup arm (`Player.cs:46333-46424`): the 3×3 same-type box sum, the
/// 100-unit minimum (sponges exempt), the Empty-Bucket conversion, the target
/// wipe + the partial-cell top-up loop.
fn bucket_pickup(
    app: &mut App,
    tx: i32,
    ty: i32,
    held: ItemSlot,
    target: tr_core::tile::Tile,
    tk: LiquidKind,
) {
    let kind = held.kind;
    let num = lq_code(tk);
    // `:46337-46346` — the 3×3 box sum of the SAME liquid type. The C# reads
    // `Main.tile[i, j]` unguarded; the port probes (an out-of-world cell
    // contributes nothing — the reach rect can poke past the edge).
    let mut box_sum = 0u32;
    for i in (tx - 1)..=(tx + 1) {
        for j in (ty - 1)..=(ty + 1) {
            if let Some(t) = app.world.tile(i, j) {
                if lq_code(t.liquid_kind()) == num {
                    box_sum += u32::from(t.liquid);
                }
            }
        }
    }
    // `:46347` — the target must hold liquid, and a non-sponge needs the box
    // over 100.
    if target.liquid == 0 || (box_sum <= 100 && !is_sponge(kind)) {
        return;
    }
    let liquid_type = num; // `:46351`
    // `:46352-46373` — the Empty Bucket converts to the filled bucket it
    // drew; the sponges consume nothing.
    if !is_sponge(kind) {
        if tk == LiquidKind::Honey {
            consume_one(app);
            put_item_from_usage(app, 1128);
        } else if tk == LiquidKind::Lava {
            consume_one(app);
            put_item_from_usage(app, 207);
        } else {
            if tk == LiquidKind::Shimmer {
                return; // `:46366-46369` — 205 never draws shimmer.
            }
            consume_one(app);
            put_item_from_usage(app, 206);
        }
    }
    // `:46374` — the splash (Style defaults to 1), then `:46375` ApplyItemTime.
    play_splash(app);
    app.item_time = super::held_use_time_ticks(held) as f32 * super::ONE_TICK_SECS;
    let mut num3 = i32::from(target.liquid);
    // `Player.cs:46854-46856` — `liquid = 0; lava(false); honey(false)`.
    // `Tile.lava(false)` clears `bTileHeader & 0x20` and `Tile.honey(false)`
    // clears `0x40` (`Tile.cs:345-382`), so the 2-bit kind field
    // `(bTileHeader & 0x60) >> 5` (`Tile.cs:235-238`) reads 0 — water — after
    // the wipe, including a shimmer cell (`0x60` sets both bits). The port's
    // separate bits (`tile.rs:15-17`) must all be cleared: `clear_liquid_kind`
    // leaves the water default.
    if let Some(t) = app.world.tile_mut(tx, ty) {
        t.liquid = 0;
        t.clear_liquid_kind();
    }
    app.world.mark_chunk(tx, ty);
    // `:46380` SquareTileFrame(resetFrame: false) + `:46387` AddWater (SP).
    // A05-0059 / `Player.cs:46858-46865`: netMode == 1 sends the cell through
    // `NetMessage.sendWater` (48 LiquidUpdate), else `Liquid.AddWater`.
    frame_and_wake(app, tx, ty, false);
    if app.is_client() {
        app.send_water(tx, ty);
    } else {
        app.liquids.add_water(&mut app.world, app.rngs.stream(crate::app::RngKey::UpdatePlayers), tx, ty);
    }
    // `:46389-46392` — a full target needs no top-up.
    if num3 >= 255 {
        return;
    }
    // `:46393-46423` — drain the same-type neighbours into the captured
    // amount, capping each transfer at `255 - num3`. The loop runs even once
    // num3 hits 255 (a zero transfer still re-frames + re-wakes the cell).
    for k in (tx - 1)..=(tx + 1) {
        for l in (ty - 1)..=(ty + 1) {
            if k == tx && l == ty {
                continue;
            }
            let Some(nb) = app.world.tile(k, l).copied() else {
                continue;
            };
            if nb.liquid > 0 && lq_code(nb.liquid_kind()) == num {
                let mut num4 = i32::from(nb.liquid);
                if num4 + num3 > 255 {
                    num4 = 255 - num3;
                }
                num3 += num4;
                if let Some(t) = app.world.tile_mut(k, l) {
                    t.liquid -= num4 as u8;
                    t.set_liquid_kind(lq_kind(liquid_type));
                    if t.liquid == 0 {
                        // `:46884-46888` — the drained cell's
                        // `lava(false); honey(false)` pair resets the 2-bit
                        // kind field to 0 (water), the shimmer `0x60` included
                        // (`Tile.cs:345-382`); clear the port's three bits.
                        t.clear_liquid_kind();
                    }
                }
                app.world.mark_chunk(k, l);
                frame_and_wake(app, k, l, false);
                // A05-0059 / `Player.cs:46890-46897`.
                if app.is_client() {
                    app.send_water(k, l);
                } else {
                    app.liquids.add_water(&mut app.world, app.rngs.stream(crate::app::RngKey::UpdatePlayers), k, l);
                }
            }
        }
    }
}

/// The placement arm (`Player.cs:46425-46503`): pour a full 255 cell of the
/// bucket's type, hand back an Empty Bucket (the bottomless kinds keep their
/// stack), re-frame. The SP path wakes the liquid through SquareTileFrame's
/// own `TileFrame` AddWater (`WorldGen.cs:82853-82856`) — the C# placement
/// arms call only `NetMessage.sendWater` (MP), never AddWater directly.
fn bucket_place(app: &mut App, tx: i32, ty: i32, held: ItemSlot, target: tr_core::tile::Tile) {
    let kind = held.kind;
    // `:46427` — a >=200 cell or a non-top solid (the grate 546 exempt)
    // refuses the pour.
    let solid = target.active()
        && !target.inactive()
        && td::TILE_SOLID.has(target.kind)
        && !td::TILE_SOLID_TOP.has(target.kind)
        && target.kind != 546;
    if target.liquid >= 200 || solid {
        return;
    }
    // The per-kind type + bottomless flag + hand-back (`:46431-46502`).
    let (pour, bottomless, give) = match kind {
        207 => (LiquidKind::Lava, false, Some(205u16)),
        4820 => (LiquidKind::Lava, true, None),
        206 => (LiquidKind::Water, false, Some(205)),
        3031 => (LiquidKind::Water, true, None),
        1128 => (LiquidKind::Honey, false, Some(205)),
        5302 => (LiquidKind::Honey, true, None),
        5364 => (LiquidKind::Shimmer, true, None),
        _ => return,
    };
    // `:46433/:46453/:46473/:46491` — pour only into an empty cell or one
    // already holding this type.
    if target.liquid != 0 && lq_code(target.liquid_kind()) != lq_code(pour) {
        return;
    }
    play_splash(app);
    if let Some(t) = app.world.tile_mut(tx, ty) {
        t.set_liquid_kind(pour);
        t.liquid = 255;
    }
    app.world.mark_chunk(tx, ty);
    // `:46438/:46458/:46478/:46496` — SquareTileFrame (default resetFrame).
    frame_and_wake(app, tx, ty, true);
    // `:46439-46443/:46459-46463/:46479-46483` — the non-bottomless kinds
    // burn one and hand back an Empty Bucket; 5364 consumes nothing.
    if !bottomless {
        consume_one(app);
        if let Some(g) = give {
            put_item_from_usage(app, g);
        }
    }
    // `:46444/:46464/:46484/:46497` — ApplyItemTime.
    app.item_time = super::held_use_time_ticks(held) as f32 * super::ONE_TICK_SECS;
    // A05-0059 / `Player.cs:46922-46925` (also :46942-46945/:46962-46965/
    // :46975-46978): netMode == 1 sends the poured cell to the host; the
    // `TileFrame` AddWater hook above is already `!client`.
    if app.is_client() {
        app.send_water(tx, ty);
    }
}

/// `sItem.stack--` (`Player.cs:46356/:46361/:46370/:46441/:46461/:46481`).
/// The kind is kept (the C# `TurnToAir` runs only at `itemAnimation == 0`,
/// `:42824-42828`); a zero count reads as air to the hand-back's selected-slot
/// arm, exactly like `Item.IsAir` (`Item.cs:385-395`).
fn consume_one(app: &mut App) {
    let slot = held_item_mut(app);
    slot.count = slot.count.saturating_sub(1);
}

/// `Player.PutItemInInventoryFromItemUsage` (`Player.cs:42141-42160`): the
/// first partial same-type stack over the 58 slots (inventory 50 + coins 4 +
/// ammo 4) takes one; else the selected slot if it IsAir; else `GetOrDropItem`
/// (`ItemCreatedFromItemUsage`, `GetItemSettings.cs:61` = default — no void
/// vault, sound on) with the overflow spawned at the player's centre.
fn put_item_from_usage(app: &mut App, kind: u16) {
    let max = registry::max_stack(kind);
    // `:42143-42151` — the partial-stack scan (type + stack only, no prefix:
    // the buckets are not prefixable).
    for slot in app
        .inventory
        .iter_mut()
        .chain(app.equip.coins.iter_mut())
        .chain(app.equip.ammo.iter_mut())
    {
        if slot.kind == kind && slot.count > 0 && slot.count < max {
            slot.count += 1;
            return;
        }
    }
    // `:42155-42158` — the selected slot if it IsAir. `selectedItem` is 58
    // while the cursor stack owns the live slot (`:5125`, `:43738-43741`), so
    // the write lands on `Main.mouseItem` / `app.mouse_item` then.
    if held_item(app).is_air() {
        *held_item_mut(app) = ItemSlot {
            kind,
            name: registry::name(kind),
            count: 1,
            prefix: 0,
        };
        return;
    }
    // `:42157-42159` — GetOrDropItem: the GetItem deposit walk (the chime per
    // accepted slot, `Player.cs:39491/:39559`), the overflow a world drop at
    // `base.Center` (`GetOrDropItem` `:7193-7200`). No void vault (the
    // ItemCreatedFromItemUsage settings carry CanGoIntoVoidVault = false).
    let center = app
        .player
        .as_ref()
        .map(|p| p.center())
        .unwrap_or((app.camera.x, app.camera.y));
    let remaining = {
        // The disjoint-field split the update_items pickup caller uses: the
        // closure borrows only audio/rngs/achievements/favorite_slots, never
        // the inventory/ammo slices passed by &mut.
        let App {
            inventory,
            equip,
            audio,
            rngs,
            achievements,
            favorite_slots,
            ..
        } = app;
        crate::item::deposit_pickup(
            inventory,
            &mut equip.ammo,
            kind,
            0,
            1,
            |i| favorite_slots.contains(&i),
            &mut |_, _, _| {
                audio.play_pickup_sound(false, rngs.stream(crate::app::RngKey::UpdatePlayers));
                let _ = achievements.notify(crate::achievements::CondKind::ItemPickup(kind));
            },
        )
    };
    if remaining > 0 {
        // `GetOrDropItem` (`Player.cs:7180-7186`): `Item.RequestNewItem(...,
        // Center, ..., NewItemOwnership.ReserveForLocalPlayer)` — the box
        // centres on `base.Center` (`Item.cs:41841-41844`/`:41928`) with
        // `enemyGrabDelayTime = DefaultGrabDelay` (`:41944-41952`); the bucket
        // is non-prefixable, so the carried prefix 0 draws nothing.
        spawn_inventory_overflow_drop(
            &mut app.items,
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            kind,
            remaining,
            glam::Vec2::new(center.0, center.1),
            0,
        );
    }
}

/// The five bucket splashes (`Player.cs:46374/:46435/:46455/:46475/:46493`):
/// `SoundEngine.PlaySound(19, (int)position.X, (int)position.Y)` — Style
/// defaults to 1, the position is the player's top-left truncated to int.
/// The case-19 playing guard + the one pitch draw ride `play_splash_sound`
/// on the `UpdatePlayers` stream (the S1-E-21f seam).
fn play_splash(app: &mut App) {
    let pos = app
        .player
        .as_ref()
        .map(|p| (p.x as i32 as f32, p.y as i32 as f32));
    if let Some((x, y)) = pos {
        app.audio.play_splash_sound(
            1,
            x,
            y,
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
        );
    }
}

/// `WorldGen.SquareTileFrame` (`WorldGen.cs:81694-81705`) with the per-cell
/// liquid wake interleaved at the C# point (AUDIT 4 c24912-c24916): each of
/// the nine `TileFrame` visits (`WorldGen.cs:81696-81704`) runs
/// `if (tile.liquid > 0 && Main.netMode != 1 && !generatingWorld) Liquid.AddWater(i, j);`
/// (`WorldGen.cs:82853-82856`) AFTER the inactive-cell cleanup and BEFORE
/// that cell's active-tile framing, so the `Liquid.AddWater` submerged-object
/// kill (`Liquid.cs:1210` inline `WorldGen.KillTile`) is visible to the rest
/// of that visit and to the later cells (column-major, `SQUARE_FRAME_ORDER`
/// inside `tr-core`'s `square_tile_frame_ordered`). `reset_frame` selects the
/// `SquareTileFrame` flag: `false` for the pickup arm
/// (`Player.cs:46857`/`:46889`), `true` (default) for the pour arms
/// (`:46915`/`:46935`/`:46955`/`:46973`). The support-check drops spawn at
/// the C# `Item.NewItem` rect CENTRE (`ObjectDrop::spawn_center_px`,
/// `Item.cs:41841-41844`) on the `UpdatePlayers` stream (the ItemCheck
/// caller).
fn frame_and_wake(app: &mut App, x: i32, y: i32, reset_frame: bool) {
    let drops = {
        let client = app.is_client();
        let App {
            world,
            liquids,
            rngs,
            ..
        } = app;
        let rng = rngs.stream(crate::app::RngKey::UpdatePlayers);
        edit::square_tile_frame_with_hook(
            world,
            x,
            y,
            rng,
            reset_frame,
            &mut |w, r, cx, cy| {
                // `WorldGen.cs:82853-82856` — the C# `TileFrame` liquid wake
                // (`LiquidSystem::add_water` keeps its own liquid/solid/border
                // guards, `liquid.rs:683-701`).
                if !client && w.tile(cx, cy).is_some_and(|t| t.liquid > 0) {
                    liquids.add_water(w, r, cx, cy);
                }
            },
        )
    };
    for drop in drops {
        let id = drop
            .item
            .map(|item| item as u16)
            .or_else(|| registry::object_drop(drop.tile_kind, drop.style));
        if let Some(id) = id {
            let (px, py) = drop.spawn_center_px();
            let centre = glam::Vec2::new(px, py);
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            match drop.prefix {
                Some(prefix) => spawn_item_drop_centre_prefix(
                    &mut app.items,
                    rng,
                    id,
                    1,
                    centre,
                    prefix.clamp(0, i32::from(u16::MAX)) as u16,
                ),
                None => spawn_item_drop_centre(&mut app.items, rng, id, 1, centre),
            }
        }
    }
    app.world_key = None;
}

#[cfg(test)]
mod tests {
    use super::super::tests::{object_world, slot};
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::tile::FLAG_ACTIVE;

    /// The 40×40 `object_world` fixture (stone floor at y = 20) with the
    /// liquid engine rebuilt for its grid.
    fn test_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.liquids = tr_core::liquid::LiquidSystem::new(&app.world);
        app.rngs.reset(app.world.seed as i32);
        app
    }

    /// c2763 — documented deviation: a zero-count ghost bucket (the emptied
    /// slot C# keeps mid-swing when `PutItemInInventoryFromItemUsage(205)`
    /// lands in another partial 205 stack) refuses the action while the swing
    /// is live (`Player.cs:46795-46808` has no stack guard, but the port's
    /// `count` is `u32` and stops at the one-action-per-stack floor), then
    /// clears to `EMPTY_SLOT` at the animation-zero tick
    /// (`Player.cs:43234-43238` `TurnToAir`).
    #[test]
    fn c2763_emptied_bucket_refuses_mid_swing_and_clears_at_swing_end() {
        let mut app = test_app();
        app.inventory[app.selected] = slot(206, 0); // ghost Water Bucket
        app.swing = 10.0 * super::super::ONE_TICK_SECS;
        app.mine_down = true;
        app.item_time = 0.0;
        assert!(
            super::use_buckets(&mut app, 20, 19),
            "the bucket kind still consumes the use tick"
        );
        assert_eq!(
            app.world.tile(20, 19).unwrap().liquid,
            0,
            "the zero-stack slot never pours mid-swing"
        );
        assert_eq!(app.inventory[app.selected].kind, 206, "kind kept through the swing");
        assert_eq!(app.inventory[app.selected].count, 0, "count stays 0 (u32, no -1)");
        app.swing = 0.0;
        assert!(!super::use_buckets(&mut app, 20, 19));
        assert_eq!(
            app.inventory[app.selected],
            crate::item::EMPTY_SLOT,
            "the emptied slot clears at the swing end (`TurnToAir`)"
        );
    }

    /// c2764 — the pickup wipe matches `Tile.lava(false)` + `Tile.honey(false)`
    /// (`Tile.cs:345-382`): the 2-bit `bTileHeader & 0x60` kind field
    /// (`Tile.cs:235-238`) goes to 0 (water) even for a shimmer cell
    /// (`0x60`). The old LAVA|HONEY-only mask left the port's separate
    /// `FLAG_LIQUID_SHIMMER` bit stale on the dry target and on the emptied
    /// neighbour (`Player.cs:46854-46856`, `:46884-46888`).
    #[test]
    fn c2764_pickup_wipe_clears_shimmer_kind_to_water() {
        let mut app = test_app();
        {
            let t = app.world.tile_mut(20, 19).unwrap();
            t.liquid = 120;
            t.set_liquid_kind(LiquidKind::Shimmer);
        }
        {
            let t = app.world.tile_mut(19, 19).unwrap();
            t.liquid = 20;
            t.set_liquid_kind(LiquidKind::Shimmer);
        }
        let held = slot(3032, 1); // Super Absorbant Sponge (draws shimmer)
        let target = *app.world.tile(20, 19).unwrap();
        let tk = target.liquid_kind();
        super::bucket_pickup(&mut app, 20, 19, held, target, tk);
        let t = *app.world.tile(20, 19).unwrap();
        assert_eq!(t.liquid, 0, "the target cell drained");
        assert_eq!(
            t.liquid_kind(),
            LiquidKind::Water,
            "lava(false)+honey(false) resets the kind to 0 (water)"
        );
        let nb = *app.world.tile(19, 19).unwrap();
        assert_eq!(nb.liquid, 0, "the 20-unit same-type neighbour drained");
        assert_eq!(
            nb.liquid_kind(),
            LiquidKind::Water,
            "emptied neighbour kind resets to water too (`:46884-46888`)"
        );
    }

    /// c2765 — `SquareTileFrame` visits `TileFrame` column-major
    /// (`WorldGen.cs:81696-81704`) and each visit calls `Liquid.AddWater` for
    /// a liquid cell (`WorldGen.cs:82853-82856`). The wake order is observed
    /// through `AddWater`'s submerged-object kill (`Liquid.cs:1195-1215`),
    /// which records one edit per water-death object: the torch 4 at (-1, 0)
    /// must be queued before the cobweb 51 at (0, -1) — the row-major
    /// `wake_around` order visits (0, -1) first.
    #[test]
    fn c2765_wake_queues_square_frame_cells_column_major() {
        let mut app = test_app();
        {
            // Torch 4 supported by the stone floor at (19, 20); survives the
            // framing pass, dies to `AddWater`'s water-death check.
            let t = app.world.tile_mut(19, 19).unwrap();
            t.kind = 4;
            t.flags |= FLAG_ACTIVE;
            t.liquid = 255;
            t.set_liquid_kind(LiquidKind::Water);
        }
        {
            // Cobweb 51: no frame-important def, survives framing, water
            // death (`Main.tileWaterDeath[51]`).
            let t = app.world.tile_mut(20, 18).unwrap();
            t.kind = 51;
            t.flags |= FLAG_ACTIVE;
            t.liquid = 255;
            t.set_liquid_kind(LiquidKind::Water);
        }
        let held = slot(206, 1); // Water Bucket
        let target = *app.world.tile(20, 19).unwrap();
        super::bucket_place(&mut app, 20, 19, held, target);
        let kills: Vec<u16> = app
            .liquids
            .drain_edit_kills()
            .iter()
            .map(|k| k.kind)
            .collect();
        assert_eq!(
            kills,
            vec![4, 51],
            "AddWater ran column-major: (-1,0) torch before (0,-1) cobweb"
        );
    }

    /// c24908 — `ItemCheck_UseBuckets` (`Player.cs:46797`) refuses on
    /// `noBuilding` (the DD2 arena block, `Player.cs:26147-26155`): the
    /// bucket kind still consumes the use tick, but no liquid moves and the
    /// full bucket stays. With the flag clear the same cell pours.
    #[test]
    fn c24908_the_dd2_no_building_flag_refuses_the_bucket_action() {
        let mut app = test_app();
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 20.0 * tr_core::TILE_PX - p.width * 0.5;
        p.y = 19.0 * tr_core::TILE_PX - p.height;
        p.no_building = true;
        app.player = Some(p);
        app.inventory[app.selected] = slot(206, 1); // Water Bucket
        app.swing = 10.0 * super::super::ONE_TICK_SECS;
        app.mine_down = true;
        app.item_time = 0.0;
        assert!(
            super::use_buckets(&mut app, 20, 19),
            "the bucket kind still consumes the use tick"
        );
        assert_eq!(
            app.world.tile(20, 19).unwrap().liquid,
            0,
            "noBuilding refuses the pour (`Player.cs:46797`)"
        );
        assert_eq!(
            app.inventory[app.selected].kind, 206,
            "the full Water Bucket is kept"
        );
        // Clear the flag (a tick outside the DD2 arena): the same cell pours.
        if let Some(p) = app.player.as_mut() {
            p.no_building = false;
        }
        assert!(super::use_buckets(&mut app, 20, 19));
        assert_eq!(
            app.world.tile(20, 19).unwrap().liquid,
            255,
            "the pour lands without the block"
        );
        assert_eq!(
            app.inventory[app.selected].kind, 205,
            "the pour hands back an Empty Bucket"
        );
    }

    /// A05-0059 — `Player.cs:46858-46865`/`:46890-46897` (pickup) and
    /// `:46922-46925` (also `:46942-46945`/`:46962-46965`/`:46975-46978`,
    /// place): on a client (`netMode == 1`) the bucket family hands each
    /// touched cell to `NetMessage.sendWater` (48 LiquidUpdate) instead of
    /// running the local `Liquid.AddWater`; SP/host keeps `Liquid.AddWater`.
    /// Source-scan: the client role needs a live socket, so the split is
    /// pinned structurally (and the helper's wire body with it).
    #[test]
    fn a05_0059_bucket_water_uses_send_water_on_client_only() {
        let src = include_str!("buckets.rs").replace("\r\n", "\n");
        let code = src
            .split("#[cfg(test)]")
            .next()
            .expect("non-test module body");
        let pickup = code
            .split("fn bucket_pickup(")
            .nth(1)
            .and_then(|s| s.split("fn bucket_place(").next())
            .expect("bucket_pickup body");
        assert_eq!(
            pickup
                .matches("if app.is_client() {\n        app.send_water(tx, ty);")
                .count(),
            1,
            "pickup target cell (`:46858-46865`): client arm sends water"
        );
        assert_eq!(
            pickup
                .matches("if app.is_client() {\n                    app.send_water(k, l);")
                .count(),
            1,
            "pickup neighbour cell (`:46890-46897`): client arm sends water"
        );
        assert_eq!(
            pickup.matches("if app.is_client() {").count(),
            2,
            "exactly the two wake sites split client/host"
        );
        assert_eq!(
            pickup.matches("app.liquids.add_water(").count(),
            2,
            "Liquid.AddWater runs only on the non-client arm"
        );
        let place = code
            .split("fn bucket_place(")
            .nth(1)
            .and_then(|s| s.split("/// `sItem.stack--`").next())
            .expect("bucket_place body");
        let item_time = place.find("app.item_time = super::held_use_time_ticks(held)");
        let send = place.find("if app.is_client() {\n        app.send_water(tx, ty);\n    }");
        assert!(
            matches!((item_time, send), (Some(t), Some(s)) if s > t),
            "place arms (`:46922-46925`): the netMode == 1 send follows ApplyItemTime"
        );
        // The helper sends `48 LiquidUpdate` with the tile's own liquid byte
        // and kind (`NetMessage.cs:996-1004`, `:2929-2932`).
        let netglue = include_str!("../../app/netglue.rs").replace("\r\n", "\n");
        let helper = netglue
            .split("pub(crate) fn send_water(&self, x: i32, y: i32)")
            .nth(1)
            .and_then(|s| s.split("pub(crate) fn request_replace_tile(").next())
            .expect("App::send_water helper");
        assert!(
            helper.contains("client.send(&C2s::LiquidUpdate("),
            "NetMessage.sendWater client arm sends 48 LiquidUpdate"
        );
        assert!(
            helper.contains("liquid: t.liquid,") && helper.contains("liquid_type,"),
            "the 48 body is read back off the tile (liquid + liquidType)"
        );
    }

    /// C0130 — `ItemCheck_UseBuckets(sItem)` gets `inventory[selectedItem]`
    /// (`Player.cs:43987`/`:46797`), and while the cursor stack owns the live
    /// slot (`PickItemSelectionOverride` -> `selectedItem = 58`,
    /// `:17511-17517`; `inventory[58] = Main.mouseItem.Clone()`, `:5125`) the
    /// held item is `Main.mouseItem`, not the underlying hotbar slot.
    /// A Water Bucket on the cursor pours, consumes the cursor stack and (once
    /// emptied) hands the Empty Bucket back to the cursor
    /// (`PutItemInInventoryFromItemUsage` `:42155-42158` -> `:43738-43741`),
    /// leaving the hotbar item untouched.
    #[test]
    fn a5_c0130_bucket_on_cursor_pours_and_consumes_cursor() {
        let mut app = test_app();
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 20.0 * tr_core::TILE_PX - p.width * 0.5;
        p.y = 19.0 * tr_core::TILE_PX - p.height;
        app.player = Some(p);
        app.inventory[app.selected] = slot(3, 5); // Stone Block in the hotbar
        app.mouse_item = slot(206, 1); // Water Bucket on the cursor
        app.selection.cursor_selected = true;
        app.swing = 10.0 * super::super::ONE_TICK_SECS;
        app.mine_down = true;
        app.item_time = 0.0;
        assert!(super::use_buckets(&mut app, 20, 19));
        assert_eq!(
            app.world.tile(20, 19).unwrap().liquid,
            255,
            "the cursor bucket pours, not the hotbar stone"
        );
        assert_eq!(
            app.mouse_item.kind, 205,
            "the Empty Bucket hand-back lands on the cursor (`:43738-43741`)"
        );
        assert_eq!(app.mouse_item.count, 1);
        assert_eq!(app.inventory[app.selected].kind, 3, "hotbar item untouched");
        assert_eq!(app.inventory[app.selected].count, 5);

        // Stacked cursor bucket: `consume_one` decrements the cursor stack;
        // the Empty Bucket hand-back goes through `GetOrDropItem` (the cursor
        // slot is not air), never touching the hotbar item.
        let mut app = test_app();
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 20.0 * tr_core::TILE_PX - p.width * 0.5;
        p.y = 19.0 * tr_core::TILE_PX - p.height;
        app.player = Some(p);
        app.inventory[app.selected] = slot(3, 5);
        app.mouse_item = slot(206, 2);
        app.selection.cursor_selected = true;
        app.swing = 10.0 * super::super::ONE_TICK_SECS;
        app.mine_down = true;
        app.item_time = 0.0;
        assert!(super::use_buckets(&mut app, 20, 19));
        assert_eq!(app.world.tile(20, 19).unwrap().liquid, 255);
        assert_eq!(app.mouse_item.kind, 206);
        assert_eq!(
            app.mouse_item.count, 1,
            "one bucket drawn from the cursor stack"
        );
        assert_eq!(app.inventory[app.selected].kind, 3, "hotbar item untouched");
        assert_eq!(app.inventory[app.selected].count, 5);
        assert!(
            app.inventory.iter().any(|s| s.kind == 205 && s.count == 1),
            "the Empty Bucket hand-back lands in the inventory (`:42157-42159`)"
        );
    }

    /// C0130 — the other half of the cursor override: a non-bucket item on
    /// the cursor (`inventory[58]` = `Main.mouseItem`) hides the bucket in the
    /// hotbar, so `ItemCheck_UseBuckets` refuses without pouring.
    #[test]
    fn a5_c0130_cursor_non_bucket_hides_hotbar_bucket() {
        let mut app = test_app();
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 20.0 * tr_core::TILE_PX - p.width * 0.5;
        p.y = 19.0 * tr_core::TILE_PX - p.height;
        app.player = Some(p);
        app.inventory[app.selected] = slot(206, 1); // Water Bucket in the hotbar
        app.mouse_item = slot(3, 1); // Stone Block on the cursor
        app.selection.cursor_selected = true;
        app.swing = 10.0 * super::super::ONE_TICK_SECS;
        app.mine_down = true;
        app.item_time = 0.0;
        assert!(
            !super::use_buckets(&mut app, 20, 19),
            "the held item is the cursor Stone Block, not the hotbar bucket"
        );
        assert_eq!(
            app.world.tile(20, 19).unwrap().liquid,
            0,
            "no pour when the cursor item is not a bucket"
        );
        assert_eq!(app.inventory[app.selected].kind, 206);
        assert_eq!(app.inventory[app.selected].count, 1, "hotbar bucket untouched");
        assert_eq!(app.mouse_item.kind, 3);
        assert_eq!(app.mouse_item.count, 1);
    }

    /// C0130 — a Super Absorbant Sponge on the cursor is the live held item
    /// (`Player.cs:5125`/`:46797`): it draws the shimmer cell and is not
    /// consumed, while the hotbar item stays put.
    #[test]
    fn a5_c0130_cursor_sponge_picks_up_without_consuming() {
        let mut app = test_app();
        {
            let t = app.world.tile_mut(20, 19).unwrap();
            t.liquid = 120;
            t.set_liquid_kind(LiquidKind::Shimmer);
        }
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 20.0 * tr_core::TILE_PX - p.width * 0.5;
        p.y = 19.0 * tr_core::TILE_PX - p.height;
        app.player = Some(p);
        app.inventory[app.selected] = slot(3, 5); // Stone Block in the hotbar
        app.mouse_item = slot(3032, 1); // Super Absorbant Sponge on the cursor
        app.selection.cursor_selected = true;
        app.swing = 10.0 * super::super::ONE_TICK_SECS;
        app.mine_down = true;
        app.item_time = 0.0;
        assert!(super::use_buckets(&mut app, 20, 19));
        assert_eq!(
            app.world.tile(20, 19).unwrap().liquid,
            0,
            "the cursor sponge draws the shimmer cell"
        );
        assert_eq!(app.mouse_item.kind, 3032);
        assert_eq!(app.mouse_item.count, 1, "sponges draw without consuming");
        assert_eq!(app.inventory[app.selected].kind, 3, "hotbar item untouched");
        assert_eq!(app.inventory[app.selected].count, 5);
    }

    /// C0130 + c2763 — the emptied-slot cleanup (`TurnToAir`,
    /// `Player.cs:43234-43238`) clears the live held slot: with the cursor
    /// stack owning it, the zero-count ghost is cleared on `app.mouse_item`
    /// and the underlying hotbar item survives.
    #[test]
    fn a5_c0130_zero_count_cursor_bucket_clears_cursor_at_swing_end() {
        let mut app = test_app();
        app.inventory[app.selected] = slot(3, 5); // Stone Block in the hotbar
        app.mouse_item = slot(206, 0); // ghost Water Bucket on the cursor
        app.selection.cursor_selected = true;
        app.swing = 10.0 * super::super::ONE_TICK_SECS;
        app.mine_down = true;
        app.item_time = 0.0;
        assert!(
            super::use_buckets(&mut app, 20, 19),
            "the cursor bucket kind still consumes the use tick"
        );
        assert_eq!(
            app.world.tile(20, 19).unwrap().liquid,
            0,
            "the zero-stack cursor bucket never pours mid-swing"
        );
        assert_eq!(app.mouse_item.kind, 206, "cursor keeps the kind through the swing");
        assert_eq!(app.mouse_item.count, 0);
        app.swing = 0.0;
        assert!(!super::use_buckets(&mut app, 20, 19));
        assert_eq!(
            app.mouse_item,
            crate::item::EMPTY_SLOT,
            "the emptied cursor slot clears at the swing end (`TurnToAir`)"
        );
        assert_eq!(
            app.inventory[app.selected].kind, 3,
            "the underlying hotbar slot is untouched"
        );
        assert_eq!(app.inventory[app.selected].count, 5);
    }
}
