//! The death pipeline — `Player.KillMe`'s drop half (`Player.cs:39242`):
//! `DropItems(gemsOnly)` (`:55025`), `DropCoins` (`:54984`) and
//! `DropTombstone` (`:39489`).
//!
//! Softcore/journey death (`difficulty == 0 || == 3`) drops only the large
//! gems the player carries and half the carried coins (per coin stack);
//! mediumcore/hardcore drop the whole carry (the starter tools re-granted) and
//! with it the aggregate purse mirror, which is swept to 0.
//! Every death spawns the falling tombstone projectile that places a
//! tombstone tile on landing.

use glam::Vec2;
use tr_core::UnifiedRandom;

use crate::app::{App, NamedRngs, RngKey};
use crate::regen::DotDeath;

/// The `Main.rand` stream a `KillMe` body draws from. The local update-driven
/// death runs inside `using (SwapRandom("UpdatePlayers"))` (`Main.cs:18034`);
/// the wire `118`→`KillMe` runs from `Netplay.UpdateInMainThread`
/// (`Main.cs:17170`) outside every swap, i.e. the bare `Main.rand`
/// (`NamedRngs::global`). Threaded through the drop/tombstone helpers so one
/// C# stream is not split across two (c0594, `MessageBuffer.cs:3990-4001`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum DeathRng {
    UpdatePlayers,
    Global,
}

impl DeathRng {
    /// The matching named stream — takes only the registry so callers can
    /// borrow sibling `App` fields (audio, inventory) at the same time.
    fn rngs(self, rngs: &mut NamedRngs) -> &mut UnifiedRandom {
        match self {
            DeathRng::UpdatePlayers => rngs.stream(RngKey::UpdatePlayers),
            DeathRng::Global => rngs.global(),
        }
    }
}

/// `Player.TryDroppingSingleItem` (`Player.cs:55087-55103`): one death drop
/// through `Item.NewItem(velocity: new Vector2(Main.rand.Next(-20, 21) *
/// 0.2f, Main.rand.Next(-20, 1) * 0.2f), X: (int)position.X, Y:
/// (int)position.Y, Width: width, Height: height, ...)` — the X/Y overload
/// (`Item.cs:41841-41844`) centres the spawn at `(X + Width/2, Y +
/// Height/2)`, i.e. the player centre with the position truncated first.
/// The EXPLICIT velocity skips `Item.NewItem`'s scatter draws
/// (`Item.cs:41930-41943`). After the two velocity draws the `NewItem` head
/// remaps seasonal heart 58 / star 184 (`Item.cs:41860-41906`) and
/// `item.Prefix(prefix)` (`:41922` → `:498-613`) keeps a valid carried prefix
/// with no draw but re-rolls an ineffective one on the same stream (`:522-568`).
/// The two velocity draws, the seasonal remap and any prefix re-roll run on
/// the caller's `KillMe` stream
/// (`DeathRng`: `UpdatePlayers` for the local `Player.Update` path,
/// `Main.cs:18034`, and `global` for the wire `118`→`KillMe` path,
/// `Main.cs:17170`). No ownership argument → `NewItemOwnership.None`, no grab
/// delay in SP.
fn try_drop_single_item(
    app: &mut App,
    kind: u16,
    count: u32,
    prefix: u16,
    x: f32,
    y: f32,
    stream: DeathRng,
) {
    let (width, height) = app.player.as_ref().map_or(
        (crate::player::WIDTH, crate::player::HEIGHT),
        |p| (p.width, p.height),
    );
    try_drop_single_item_sized(app, kind, count, prefix, x, y, width, height, stream);
}

/// [`try_drop_single_item`] with an explicit hitbox size — the host's remote
/// `118`→`KillMe` drops ([`remote_drop_items`]) have no live `App::player` for
/// the peer (`MessageBuffer.cs:3993-4005` runs `Main.player[whoAmI].KillMe`).
fn try_drop_single_item_sized(
    app: &mut App,
    kind: u16,
    count: u32,
    prefix: u16,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    stream: DeathRng,
) {
    // `Player.cs:55094`: `stack > 0 && Main.netMode != 1`. A multiplayer
    // CLIENT spawns no item and draws neither velocity roll; the caller still
    // subtracts the stack / airs the slot (`:55098-55102`).
    if count == 0 || crate::bug_net::app_net_mode(app) == 1 {
        return;
    }
    let rng = stream.rngs(&mut app.rngs);
    let vx = rng.next_range(-20, 21) as f32 * 0.2;
    let vy = rng.next_range(-20, 1) as f32 * 0.2;
    // `Item.NewItem` head (`Item.cs:41860-41906`): Heart 58 / Star 184 remap
    // in seasonal worlds (tenth-anniversary draws `Next(3)`, both seasons
    // `Next(2)`, a single season is a draw-free deterministic remap).
    let tenth = app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let kind = crate::world_sim::items::seasonal_pickup_kind(
        kind,
        tenth,
        app.world.halloween,
        app.world.xmas,
        rng,
    );
    // `Item.cs:41922` → `Item.Prefix(prefix)` (`:498-613`): a valid carried
    // positive prefix is kept draw-free; an ineffective one
    // (`TryGetPrefixStatMultipliersForItem` false, `:1058-1073`) re-rolls on
    // this stream (`RollAPrefix` after the `Next(4)` gate, `:538-568`).
    let prefix = crate::prefix::roll_prefix(kind, prefix as i32, rng);
    // `(int)position` truncation, then the live `width / 2`, `height / 2`
    // integer centre (`Item.cs:41843`, `Player.cs:55096`; `DropItems` runs
    // BEFORE `mount.Dismount`, `:39242` vs `:39288`).
    let cx = (x as i32 + width as i32 / 2) as f32;
    let cy = (y as i32 + height as i32 / 2) as f32;
    app.items.push(crate::item::ItemDrop::new(
        kind,
        count,
        prefix,
        cx - crate::item::SIZE * 0.5,
        cy - crate::item::SIZE * 0.5,
        vx,
        vy,
        0.0,
    ));
}

/// `Player.DropItems(gemsOnly)` (`Player.cs:55025-55085`): softcore/journey
/// death (`difficulty == 0 || == 3`, `KillMe` `:39242`) drops only the large
/// gems from the inventory (`ItemID` 1522-1527 = LargeAmethyst..LargeDiamond,
/// 3643 = LargeAmber, `:55035`). Mediumcore (1) / hardcore (2) drop the whole
/// carry: the starter tools (3507 Copper Shortsword, 3506 Copper Axe, 3509
/// Copper Pickaxe) `TurnToAir` instead (`:55045-55048`), everything else in
/// the inventory, then armor, dye, miscEquips, miscDyes drops
/// (`:55042-55073`); the loadout sweep (`:55074-55078`,
/// `EquipmentLoadout.TryDroppingItems` `EquipmentLoadout.cs:82-92`) drops every
/// stored set's armor then dye (W4-g55 loadout-rest), and the starter re-grant
/// into slots 0/1/2 (`:55079-55084`, `Prefix(-1)` = the natural spawn roll)
/// closes the pass. Both branches walk the full `inventory[59]`
/// (`Player.cs:1560`): grid 0..49, coin rows 50..53, ammo rows 54..57 and the
/// cursor mirror 58, in slot-index order (c0595). The whole-carry branch also
/// drops aggregate-purse value with no coin stack behind it (`App::sell_item`)
/// as coin stacks before sweeping `App.coins` to 0 (c0596).
fn drop_items(app: &mut App, x: f32, y: f32, gems_only: bool, stream: DeathRng) {
    // `:55027` — the trash airs first.
    app.equip.trash = crate::item::EMPTY_SLOT;
    const GEMS: [u16; 7] = [1522, 1523, 1524, 1525, 1526, 1527, 3643];
    // The slot snapshot: the C# iterates `this.inventory` by reference and
    // `TryDroppingSingleItem` mutates each slot in place; the port's spawn
    // helper takes the whole `&mut App`, so the walk reads a copy first
    // (the drop ORDER is the slot order either way).
    let inventory = app.inventory;
    if gems_only {
        // `:55030-55041`: the inventory walk in slot order, gems only. The
        // C# array is the full `inventory[59]` (`Player.cs:1560`) — grid
        // 0..49, the coin rows 50..53, the ammo rows 54..57 and the cursor
        // mirror 58, each cell in index order (a gem sitting in a coin/ammo
        // row or held on the cursor at the death moment drops).
        for (i, slot) in inventory.iter().enumerate() {
            if slot.count > 0 && GEMS.contains(&slot.kind) {
                try_drop_single_item(app, slot.kind, slot.count, slot.prefix, x, y, stream);
                app.inventory[i] = crate::item::EMPTY_SLOT;
                // `TurnToAir` → `SetDefaults(0)` clears `Item.favorited`
                // (`Item.cs:42076-42081, 41237`) — the port's favourites are
                // slot indices (`App.favorite_slots`).
                app.favorite_slots.retain(|&s| s != i);
            }
        }
        // The coin rows 50..53 (`EquipSlots::coins`).
        let coins = app.equip.coins;
        for (i, slot) in coins.iter().enumerate() {
            if slot.count > 0 && GEMS.contains(&slot.kind) {
                try_drop_single_item(app, slot.kind, slot.count, slot.prefix, x, y, stream);
                app.equip.coins[i] = crate::item::EMPTY_SLOT;
                let idx = crate::inv::coin_slot_index(i);
                app.favorite_slots.retain(|&s| s != idx);
            }
        }
        // The ammo rows 54..57 (`EquipSlots::ammo`).
        let ammo = app.equip.ammo;
        for (i, slot) in ammo.iter().enumerate() {
            if slot.count > 0 && GEMS.contains(&slot.kind) {
                try_drop_single_item(app, slot.kind, slot.count, slot.prefix, x, y, stream);
                app.equip.ammo[i] = crate::item::EMPTY_SLOT;
                let idx = crate::inv::ammo_slot_index(i);
                app.favorite_slots.retain(|&s| s != idx);
            }
        }
        // `inventory[58]` — the cursor mirror.
        if app.mouse_item.count > 0 && GEMS.contains(&app.mouse_item.kind) {
            let it = app.mouse_item;
            try_drop_single_item(app, it.kind, it.count, it.prefix, x, y, stream);
            app.mouse_item = crate::item::EMPTY_SLOT;
            app.mouse_favorited = false;
        }
        return;
    }
    // `:55042-55053`: the full inventory walk — the starter tools vanish,
    // every other stack drops (`TryDroppingSingleItem` subtracts the whole
    // stack and `TurnToAir`s the slot, `:55098-55102`).
    // The value of the coin stacks this walk drops (`Utils.CoinsCount`,
    // `Utils.cs:1054-1079`), for the unbacked purse residual at the tail.
    let mut stacked_coins = 0u64;
    for (i, slot) in inventory.iter().enumerate() {
        if slot.count == 0 {
            continue;
        }
        if crate::registry::is_coin(slot.kind) {
            stacked_coins += crate::registry::coin_value(slot.kind) * slot.count as u64;
        }
        if !matches!(slot.kind, 3507 | 3506 | 3509) {
            try_drop_single_item(app, slot.kind, slot.count, slot.prefix, x, y, stream);
        }
        app.inventory[i] = crate::item::EMPTY_SLOT;
    }
    // The C# inventory walk covers `this.inventory[59]` (`Player.cs:1560`):
    // grid 0..49, then the coin rows 50..53, the ammo rows 54..57 and the
    // cursor mirror 58. The port splits them (`EquipSlots::coins`/`ammo`,
    // `App.mouse_item`) — each row drops in the same slot order, before the
    // armor arrays. The coin ROWS drop their stacks like every other slot
    // here, so the 1:1 coin storage is emptied; any aggregate `App.coins`
    // value with no stack behind it drops as coin stacks at the tail and the
    // purse mirror is swept to 0 so the spendable total cannot outlive the
    // dropped stacks (the C# has no separate purse — all money rides these
    // slots, `Utils.CoinsCount` `Utils.cs:1054-1079`).
    let coins = app.equip.coins;
    for (i, slot) in coins.iter().enumerate() {
        if slot.count > 0 {
            if crate::registry::is_coin(slot.kind) {
                stacked_coins += crate::registry::coin_value(slot.kind) * slot.count as u64;
            }
            // `:55045-55048` — the starter tools TurnToAir in every one of
            // the 59 cells, the coin/ammo rows included.
            if !matches!(slot.kind, 3507 | 3506 | 3509) {
                try_drop_single_item(app, slot.kind, slot.count, slot.prefix, x, y, stream);
            }
            app.equip.coins[i] = crate::item::EMPTY_SLOT;
        }
    }
    let ammo = app.equip.ammo;
    for (i, slot) in ammo.iter().enumerate() {
        if slot.count > 0 {
            if crate::registry::is_coin(slot.kind) {
                stacked_coins += crate::registry::coin_value(slot.kind) * slot.count as u64;
            }
            if !matches!(slot.kind, 3507 | 3506 | 3509) {
                try_drop_single_item(app, slot.kind, slot.count, slot.prefix, x, y, stream);
            }
            app.equip.ammo[i] = crate::item::EMPTY_SLOT;
        }
    }
    // `inventory[58]` — the cursor mirror (`:5125` writes it every check).
    // `TryDroppingSingleItem` airs the slot, so the later `KillMe` return
    // (`:39318-39325`) sees air and the cursor ends empty.
    if app.mouse_item.count > 0 {
        let it = app.mouse_item;
        if crate::registry::is_coin(it.kind) {
            stacked_coins += crate::registry::coin_value(it.kind) * it.count as u64;
        }
        if !matches!(it.kind, 3507 | 3506 | 3509) {
            try_drop_single_item(app, it.kind, it.count, it.prefix, x, y, stream);
        }
        app.mouse_item = crate::item::EMPTY_SLOT;
        app.mouse_favorited = false;
    }
    // `:55054-55073`: armor → dye → miscEquips → miscDyes, each array in
    // slot order (the port's `EquipSlots` split; the arrays differ in
    // length, so each walks on its own).
    let armor = app.equip.armor;
    for (i, slot) in armor.iter().enumerate() {
        if slot.count > 0 {
            try_drop_single_item(app, slot.kind, slot.count, slot.prefix, x, y, stream);
            app.equip.armor[i] = crate::item::EMPTY_SLOT;
        }
    }
    let dye = app.equip.dye;
    for (i, slot) in dye.iter().enumerate() {
        if slot.count > 0 {
            try_drop_single_item(app, slot.kind, slot.count, slot.prefix, x, y, stream);
            app.equip.dye[i] = crate::item::EMPTY_SLOT;
        }
    }
    let misc_equips = app.equip.misc_equips;
    for (i, slot) in misc_equips.iter().enumerate() {
        if slot.count > 0 {
            try_drop_single_item(app, slot.kind, slot.count, slot.prefix, x, y, stream);
            app.equip.misc_equips[i] = crate::item::EMPTY_SLOT;
        }
    }
    let misc_dyes = app.equip.misc_dyes;
    for (i, slot) in misc_dyes.iter().enumerate() {
        if slot.count > 0 {
            try_drop_single_item(app, slot.kind, slot.count, slot.prefix, x, y, stream);
            app.equip.misc_dyes[i] = crate::item::EMPTY_SLOT;
        }
    }
    // `:55074-55078`: the loadout sweep — each stored set's Armor[20] then
    // Dye[10] drops through `EquipmentLoadout.TryDroppingItems`
    // (`EquipmentLoadout.cs:82-92`, the same `TryDroppingSingleItem` walk).
    // The C# iterates `this.Loadouts` in set order 0/1/2; the live set is NOT
    // in `Loadouts` (it rides `App.equip`, dropped above). The share word
    // clears with the items — `TurnToAir`'s `SetDefaults(0)` resets
    // `favorited` (`Item.cs:41237`). The snapshot-then-write-back shape keeps
    // the drop ORDER (set 0 armor→dye, set 1, set 2) while `try_drop_single_item`
    // borrows the whole App.
    let loadouts = app.player.as_ref().map(|p| p.loadouts);
    if let Some(mut loadouts) = loadouts {
        for loadout in loadouts.iter_mut() {
            for slot in loadout.armor.iter_mut().chain(loadout.dye.iter_mut()) {
                if slot.count > 0 {
                    try_drop_single_item(app, slot.kind, slot.count, slot.prefix, x, y, stream);
                    *slot = crate::item::EMPTY_SLOT;
                }
            }
            loadout.favorited = 0;
        }
        if let Some(p) = app.player.as_mut() {
            p.loadouts = loadouts;
        }
    }
    // `:55079-55084`: the starter tools return — shortsword, pickaxe, axe
    // into slots 0/1/2, each `SetDefaults(kind)` + `Prefix(-1)` — the NATURAL
    // spawn roll (1/4 no prefix, the reduced set 1/3 none, `Item.cs:538-553`).
    // The tools sit in `PrefixLegacy.ItemSets.SwordsHammersAxesPicks`
    // (3506/3507/3509), so they DO roll — the draws ride the same caller
    // stream (`stream`; `Item.Prefix` reads `Main.rand`, `Item.cs:522`),
    // in slot order 3507 → 3509 → 3506.
    for (i, kind) in [(0usize, 3507u16), (1, 3509), (2, 3506)] {
        let prefix = crate::prefix::roll_prefix(kind, -1, stream.rngs(&mut app.rngs));
        app.inventory[i] = crate::item::ItemSlot {
            kind,
            name: crate::registry::name(kind),
            count: 1,
            prefix,
        };
    }
    // `TurnToAir` → `SetDefaults(0)` clears every aired item's `favorited`
    // (`Item.cs:42076-42081, 41237`), and the starter `SetDefaults`
    // (`:55079-55084`) is unstarred too. The port keeps favourites outside the
    // slot: `App.favorite_slots` (the 59-cell walk's favoriteable indices
    // 0..INV_SLOTS; the cursor 58 is not favoritable) and
    // `App.equip_share_flags` (live armor[0..20] bits 0..19 + dye[0..10] bits
    // 20..29, all aired above) — both reset here.
    app.favorite_slots.clear();
    app.equip_share_flags = 0;
    // Every coin stack of the 59-slot walk is now on the ground. The
    // aggregate purse mirror is the C# wallet (`Utils.CoinsCount`,
    // `Utils.cs:1054-1079`; the C# has no separate purse), but the sell lane
    // credits `App.coins` without filling a row (`App::sell_item`), so any
    // value with no stack behind it (`app.coins - stacked_coins`) is dropped
    // as coin stacks too: the whole carry drops on mediumcore/hardcore, so
    // the residual drops whole. Then the purse is swept to 0 — leaving it
    // would let the player spend coins that were dropped (and re-collect
    // them, the duplication `Player.cs:55042-55053` cannot produce — the C#
    // coin stacks ARE the wallet). `lostCoins` already books the pre-drop
    // total in `KillMe`.
    let residual = app.coins.saturating_sub(stacked_coins);
    drop_coin_value_stacks(app, residual, x, y, stream);
    app.coins = 0;
}

/// `Player.DropCoins` (`Player.cs:54984-55023`): per coin stack, the kept
/// count is `int num2 = item.stack / 2`, `/ 4` in expert (`Main.expertMode`),
/// and `0` in master (`Main.masterMode` overrides the quarter — the whole
/// stack drops, `:54998-55001`); `int num3 = item.stack - num2` (the
/// ceiling) drops with the stack's denomination. The division is PER STACK,
/// not over an aggregate (`:54993`), and the dropped `num3` keeps the stack's
/// denomination. The return value is the dropped value (`num += num3 *
/// denomination`), which `KillMe` books as `lostCoins` (`:39306-39317`). The
/// port's coin mirror is the aggregate purse (`App.coins`); the residual
/// purse value with no stack behind it (the sell lane credits the purse and
/// fills no row) is halved the same way and split greedily into
/// platinum/gold/silver/copper drops.
/// `Main.ValueToCoins` (`Main.cs:56720-56765`): the copper total → the
/// "1 platinum 2 gold 50 silver 10 copper" string from the localized
/// `Currency.*` names (`.ToLower()` like the C#), the zero denominations
/// skipped, the trailing space stripped — and an empty purse returns ""
/// (the C# prints no copper at 0).
pub fn value_to_coins(value: u64) -> String {
    let mut num = value;
    let mut platinum = 0u64;
    let mut gold = 0u64;
    let mut silver = 0u64;
    while num >= 1_000_000 {
        num -= 1_000_000;
        platinum += 1;
    }
    while num >= 10_000 {
        num -= 10_000;
        gold += 1;
    }
    while num >= 100 {
        num -= 100;
        silver += 1;
    }
    let copper = num;
    let mut text = String::new();
    if platinum > 0 {
        text += &format!(
            "{} {} ",
            platinum,
            crate::lang::text("Currency.Platinum").to_lowercase()
        );
    }
    if gold > 0 {
        text += &format!(
            "{} {} ",
            gold,
            crate::lang::text("Currency.Gold").to_lowercase()
        );
    }
    if silver > 0 {
        text += &format!(
            "{} {} ",
            silver,
            crate::lang::text("Currency.Silver").to_lowercase()
        );
    }
    if copper > 0 {
        text += &format!(
            "{} {} ",
            copper,
            crate::lang::text("Currency.Copper").to_lowercase()
        );
    }
    text.trim_end().to_string()
}

/// One coin stack's `DropCoins` arm (`Player.cs:54989-55022`): keep
/// `stack / 2` (classic), `stack / 4` (expert), `0` (master — overrides the
/// expert quarter, `:54998-55001`), drop the remainder as the SAME
/// denomination, and return `(kept, dropped_value)`.
fn drop_coin_half(
    app: &mut App,
    x: f32,
    y: f32,
    kind: u16,
    count: u32,
    prefix: u16,
    expert: bool,
    master: bool,
    stream: DeathRng,
) -> (u32, u64) {
    let mut kept = if expert { count / 4 } else { count / 2 };
    if master {
        kept = 0;
    }
    let num3 = count - kept;
    let mut value = 0u64;
    if num3 > 0 {
        value = crate::registry::coin_value(kind) * num3 as u64;
        // `TryDroppingSingleItem(item, num3)` (`Player.cs:55019` → `:55092`):
        // the same denomination, the two-draw velocity pair as every death
        // drop.
        try_drop_single_item(app, kind, num3, prefix, x, y, stream);
    }
    (kept, value)
}

/// Drops a copper value as coin stacks through the greedy
/// platinum/gold/silver/copper split (74/73/72/71 → 1e6/1e4/100/1), each
/// stack capped at the item's real max stack (`registry::max_stack`: 999
/// platinum, 100 the lower coins) and split across as many stacks as needed
/// — never one oversized stack, and the count stays inside `u32` (the cap is
/// ≤ 999). The 1-copper tier absorbs the exact remainder, so no truncating
/// `cast` tail is needed.
///
/// The port-only fold for coin VALUE that rides the aggregate `App.coins`
/// purse with no inventory stack behind it (the sell lane credits the purse,
/// `App::sell_item`); in the C# the coin stacks ARE the wallet
/// (`Utils.CoinsCount`, `Utils.cs:1054-1079`). Used by the softcore
/// half-drop residual in [`drop_coins_on`] and the mediumcore/hardcore
/// whole-carry residual in [`drop_items`].
fn drop_coin_value_stacks(app: &mut App, total_value: u64, x: f32, y: f32, stream: DeathRng) {
    let mut rest = total_value;
    for (coin_item, denom) in [(74u16, 1_000_000u64), (73, 10_000), (72, 100), (71, 1)] {
        let mut total = rest / denom;
        rest -= total * denom;
        let cap = crate::registry::max_stack(coin_item) as u64;
        while total > 0 && cap > 0 {
            let count = total.min(cap);
            total -= count;
            try_drop_single_item(app, coin_item, count as u32, 0, x, y, stream);
        }
    }
}

/// `Player.DropCoins` on the local `UpdatePlayers` stream (the public entry
/// the local tests/callers use). [`drop_coins_on`] is the `KillMe` body's
/// stream-threaded form.
pub fn drop_coins(app: &mut App, x: f32, y: f32) -> u64 {
    drop_coins_on(app, x, y, DeathRng::UpdatePlayers)
}

/// [`drop_coins`] on the caller's `KillMe` stream: `UpdatePlayers` for the
/// local death path, `Global` for the wire `118`→`KillMe` path (c0594).
fn drop_coins_on(app: &mut App, x: f32, y: f32, stream: DeathRng) -> u64 {
    // `:54988-55022`: the walk is `this.inventory`'s index order (grid
    // 0..49, coin rows 50..53, ammo rows 54..57, cursor 58); every coin
    // stack keeps its own floor and drops the remainder. W4-c46: the expert
    // `/4` arm reads the WORLD difficulty (`Main.expertMode` — `Main.cs:2899`,
    // `App::expert_mode`); c0597 adds the master `0` arm from `App::master_mode`
    // (`Main.masterMode`).
    // Mediumcore/hardcore keep the whole carry (the purse is swept with the
    // dropped rows in `drop_items`); `KillMe` `:39306-39317` runs `DropCoins`
    // for difficulty 0/3 only.
    let expert = app.expert_mode();
    let master = app.master_mode();
    let mut dropped = 0u64;
    let mut stack_before = 0u64;
    let mut stack_after = 0u64;
    // Grid 0..49 (a coin stack can sit here after a chest/looting move).
    for i in 0..app.inventory.len() {
        let slot = app.inventory[i];
        if slot.count == 0 || !crate::registry::is_coin(slot.kind) {
            continue;
        }
        stack_before += crate::registry::coin_value(slot.kind) * slot.count as u64;
        let (kept, value) =
            drop_coin_half(app, x, y, slot.kind, slot.count, slot.prefix, expert, master, stream);
        dropped += value;
        stack_after += crate::registry::coin_value(slot.kind) * kept as u64;
        if kept == 0 {
            app.inventory[i] = crate::item::EMPTY_SLOT;
            // `TurnToAir` → `SetDefaults(0)` clears `Item.favorited`
            // (`Item.cs:42076-42081, 41237`) — prune the slot's star.
            app.favorite_slots.retain(|&s| s != i);
        } else {
            app.inventory[i].count = kept;
        }
    }
    // The coin rows 50..53.
    for i in 0..crate::inv::COINS {
        let slot = app.equip.coins[i];
        if slot.count == 0 || !crate::registry::is_coin(slot.kind) {
            continue;
        }
        stack_before += crate::registry::coin_value(slot.kind) * slot.count as u64;
        let (kept, value) =
            drop_coin_half(app, x, y, slot.kind, slot.count, slot.prefix, expert, master, stream);
        dropped += value;
        stack_after += crate::registry::coin_value(slot.kind) * kept as u64;
        if kept == 0 {
            app.equip.coins[i] = crate::item::EMPTY_SLOT;
            let idx = crate::inv::coin_slot_index(i);
            app.favorite_slots.retain(|&s| s != idx);
        } else {
            app.equip.coins[i].count = kept;
        }
    }
    // The ammo rows 54..57 (`App.equip.ammo`): the C# `foreach (Item item in
    // inventory)` walks all 59 cells, so a coin stack parked in an ammo row
    // (Coin Gun ammo) is halved like any other cell.
    for i in 0..crate::inv::AMMO {
        let slot = app.equip.ammo[i];
        if slot.count == 0 || !crate::registry::is_coin(slot.kind) {
            continue;
        }
        stack_before += crate::registry::coin_value(slot.kind) * slot.count as u64;
        let (kept, value) =
            drop_coin_half(app, x, y, slot.kind, slot.count, slot.prefix, expert, master, stream);
        dropped += value;
        stack_after += crate::registry::coin_value(slot.kind) * kept as u64;
        if kept == 0 {
            app.equip.ammo[i] = crate::item::EMPTY_SLOT;
            let idx = crate::inv::ammo_slot_index(i);
            app.favorite_slots.retain(|&s| s != idx);
        } else {
            app.equip.ammo[i].count = kept;
        }
    }
    // `inventory[58]` — the cursor mirror (the 59-slot array's last cell).
    if app.mouse_item.count > 0 && crate::registry::is_coin(app.mouse_item.kind) {
        let slot = app.mouse_item;
        stack_before += crate::registry::coin_value(slot.kind) * slot.count as u64;
        let (kept, value) =
            drop_coin_half(app, x, y, slot.kind, slot.count, slot.prefix, expert, master, stream);
        dropped += value;
        stack_after += crate::registry::coin_value(slot.kind) * kept as u64;
        if kept == 0 {
            app.mouse_item = crate::item::EMPTY_SLOT;
            app.mouse_favorited = false;
        } else {
            app.mouse_item.count = kept;
        }
    }
    // The aggregate purse covers coin VALUE the stack scan never sees: the
    // sell lane credits `App.coins` and fills no row (`App::sell_item`). That
    // residual is halved the same way and dropped as coin stacks — in the C#
    // the sale coins would already have been `inventory` stacks, so this is
    // the port's recorded purse fold. The stack value the walk just halved is
    // not re-halved: the purse is re-derived as surviving stacks + kept
    // residual.
    let residual = app.coins.saturating_sub(stack_before);
    let kept_residual = if master {
        0
    } else if expert {
        residual / 4
    } else {
        residual / 2
    };
    let dropped_residual = residual - kept_residual;
    drop_coin_value_stacks(app, dropped_residual, x, y, stream);
    dropped += dropped_residual;
    app.coins = stack_after + kept_residual;
    dropped
}

/// The falling tombstone projectile (`Projectile` ids 43/201-205/527-531,
/// `ProjectileID.Tombstone`/`GraveMarker`/.../`RichGraveStone5`). It falls
/// with the scattered X velocity and, on landing, places a Tombstones tile
/// (tile 85, style = the projectile's index) and records the epitaph.
pub struct TombFall {
    pub pos: Vec2,
    pub vel: Vec2,
    /// The vanilla projectile id — also the tile-85 style index.
    pub kind: u16,
    pub text: String,
    pub alive: bool,
}

/// `Player.DropTombstone`'s projectile roll (`Player.cs:39489-39506`):
/// coinsOwned > 100000 -> a rich grave (`Next(5) + 527`), else `Next(6)`:
/// 0 -> the plain Tombstone (43), else a grave marker (`200 + roll`).
/// The X velocity: `Next(-35, 36) * 0.1` until the magnitude clears 2.
pub fn roll_tombstone(rng: &mut tr_core::UnifiedRandom, coins_owned: u64) -> TombFall {
    // `Player.DropTombstone` (`Player.cs:39489-39506`): `Next(-35, 36)`,
    // the |vx| >= 2 retry with `Next(-30, 31)`, `Next(6)` and the rich
    // grave's `Next(5) + 527` — integer draws on the caller's stream.
    let mut vx = rng.next_range(-35, 36) as f32 * 0.1;
    // `Player.cs:39494`: `num < 2f && num > -2f` — an exact ±2.0 sum exits
    // the loop without another draw.
    while vx > -2.0 && vx < 2.0 {
        vx += rng.next_range(-30, 31) as f32 * 0.1;
    }
    let roll = rng.next_max(6);
    let kind = if coins_owned > 100_000 {
        rng.next_max(5) as u16 + 527
    } else if roll != 0 {
        200 + roll as u16
    } else {
        43
    };
    TombFall {
        pos: Vec2::ZERO,
        vel: Vec2::new(vx, 0.0),
        kind,
        text: String::new(),
        alive: true,
    }
}

/// Host-side `Player.KillMe` drops for a REMOTE peer (`MessageBuffer.cs:3993-4005`:
/// `Main.player[whoAmI].KillMe` under `netMode == 2`): the server copy's
/// `DropItems(difficulty == 0 || == 3)` (`Player.cs:55025-55085`) over the
/// peer's synced `PlayerNet.inventory` (the `PlayerItemSlotID` slot ids the
/// `5 PlayerInventory` rows carry: 0..=58 inventory/coins/ammo/cursor,
/// 59..=78 armour, 79..=88 dye, 89..=93 misc, 94..=98 misc-dye, 900..=989
/// loadouts). The server copy is never mutated here — the owning client's own
/// `KillMe` (`netMode == 1`) mutates and re-syncs its slots. Draws on the bare
/// `Main.rand` (`Global`) like the `118`→`KillMe` path. Returns `coinsOwned`
/// (`:39228` `Utils.CoinsCount(inventory)`) for `DropTombstone`.
pub fn remote_drop_items(
    app: &mut App,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    inventory: &std::collections::HashMap<i16, crate::net::NetItem>,
    difficulty: i32,
) -> u64 {
    const GEMS: [u16; 7] = [1522, 1523, 1524, 1525, 1526, 1527, 3643];
    let stream = DeathRng::Global;
    let slot_item = |slot: i16| -> Option<(u16, u32, u16)> {
        let it = inventory.get(&slot)?;
        if it.stack <= 0 || it.kind <= 0 {
            return None;
        }
        Some((it.kind as u16, it.stack as u32, it.prefix as u16))
    };
    // `:39228` — `Utils.CoinsCount(inventory)` walks the 59 inventory cells.
    let mut coins_owned = 0u64;
    for slot in 0..=58i16 {
        if let Some((kind, count, _)) = slot_item(slot) {
            if crate::registry::is_coin(kind) {
                coins_owned += crate::registry::coin_value(kind) * count as u64;
            }
        }
    }
    if difficulty == 0 || difficulty == 3 {
        // `:55030-55041` — gems-only, the 59-cell walk in slot order.
        for slot in 0..=58i16 {
            if let Some((kind, count, prefix)) = slot_item(slot) {
                if GEMS.contains(&kind) {
                    try_drop_single_item_sized(
                        app, kind, count, prefix, x, y, width, height, stream,
                    );
                }
            }
        }
        return coins_owned;
    }
    // `:55042-55053` — mediumcore/hardcore: the whole carry; starter tools
    // (3507/3506/3509) `TurnToAir` in every one of the 59 cells.
    for slot in 0..=58i16 {
        if let Some((kind, count, prefix)) = slot_item(slot) {
            if !matches!(kind, 3507 | 3506 | 3509) {
                try_drop_single_item_sized(app, kind, count, prefix, x, y, width, height, stream);
            }
        }
    }
    // `:55054-55073` — armor -> dye -> miscEquips -> miscDyes, slot order.
    for slot in 59..=98i16 {
        if let Some((kind, count, prefix)) = slot_item(slot) {
            try_drop_single_item_sized(app, kind, count, prefix, x, y, width, height, stream);
        }
    }
    // `:55074-55078` — loadout sweep: each stored set's Armor[20] then Dye[10]
    // (`EquipmentLoadout.TryDroppingItems`, `EquipmentLoadout.cs:82-92`).
    for li in 0..3i16 {
        let armor_base = 900 + li * 30;
        let dye_base = 920 + li * 30;
        for i in 0..20i16 {
            if let Some((kind, count, prefix)) = slot_item(armor_base + i) {
                try_drop_single_item_sized(app, kind, count, prefix, x, y, width, height, stream);
            }
        }
        for j in 0..10i16 {
            if let Some((kind, count, prefix)) = slot_item(dye_base + j) {
                try_drop_single_item_sized(app, kind, count, prefix, x, y, width, height, stream);
            }
        }
    }
    // `:55079-55084` — the starter re-grant's `Prefix(-1)` natural rolls still
    // draw on the server stream (3507 -> 3509 -> 3506); the peer's own copy
    // receives the re-granted tools from its client.
    for kind in [3507u16, 3509, 3506] {
        let _ = crate::prefix::roll_prefix(kind, -1, stream.rngs(&mut app.rngs));
    }
    coins_owned
}

/// Host-side `Player.DropCoins` for a remote peer (`Player.cs:54984-55023`,
/// called from `KillMe` `:39306-39317` only for difficulty 0/3). `pvp` books
/// `lostCoins = 0` and draws no RNG. Coins come from the peer's
/// `PlayerNet.inventory` given the `5 PlayerInventory` coin-row ids 50..=53
/// (and any coin stack parked in the 59 cells); the kept half stays in the
/// server copy, the dropped half spawns via `TryDroppingSingleItem`.
pub fn remote_drop_coins(
    app: &mut App,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    inventory: &std::collections::HashMap<i16, crate::net::NetItem>,
    difficulty: i32,
    pvp: bool,
) -> u64 {
    if difficulty != 0 && difficulty != 3 {
        return 0;
    }
    if pvp {
        return 0; // `:39308-39311`
    }
    let stream = DeathRng::Global;
    let expert = app.expert_mode();
    let master = app.master_mode();
    let mut dropped = 0u64;
    for slot in 0..=58i16 {
        let Some(it) = inventory.get(&slot) else {
            continue;
        };
        if it.stack <= 0 || it.kind <= 0 {
            continue;
        }
        let kind = it.kind as u16;
        if !crate::registry::is_coin(kind) {
            continue;
        }
        let count = it.stack as u32;
        let mut kept = if expert { count / 4 } else { count / 2 };
        if master {
            kept = 0;
        }
        let num3 = count - kept;
        if num3 > 0 {
            dropped += crate::registry::coin_value(kind) * num3 as u64;
            try_drop_single_item_sized(
                app,
                kind,
                num3,
                it.prefix as u16,
                x,
                y,
                width,
                height,
                stream,
            );
        }
    }
    dropped
}

/// Host-side `Player.DropTombstone` for a remote peer (`Player.cs:39489-39526`,
/// `KillMe` `:39326`): the whole body is `if (Main.netMode != 1)`, so the host
/// rolls scatter/kind/launch and spawns the aiStyle-17 gravestone with
/// `owner = Main.myPlayer` (`app.local_id`) and `ai[0] = whoAmI`
/// (`subject_slot`, the dead peer's index — the `ByProjectile` attribution key).
pub fn remote_drop_tombstone(
    app: &mut App,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    coins_owned: u64,
    death_text: &str,
    hit_direction: i32,
    subject_slot: u8,
) {
    if crate::bug_net::app_net_mode(app) == 1 {
        return;
    }
    let stream = DeathRng::Global;
    let tomb = {
        let rng = stream.rngs(&mut app.rngs);
        roll_tombstone(rng, coins_owned)
    };
    let get_good = app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    let (vx, vy, damage, kb) = {
        let rng = stream.rngs(&mut app.rngs);
        let launch_x = rng.next_range(10, 30) as f32 * 0.1 * hit_direction as f32;
        let launch_y = rng.next_range(-40, -20) as f32 * 0.1;
        let vx = tomb.vel.x + launch_x;
        if get_good {
            (vx * 1.5, launch_y * 1.5, 70, 10.0)
        } else {
            (vx, launch_y, 0, 0.0)
        }
    };
    let owner = app.local_id as u8;
    let cx = x + (width / 2.0).floor();
    let cy = y + (height / 2.0).floor();
    if let Some(slot) = app.projectiles.spawn_with_data_ai_owned(
        tomb.kind,
        owner,
        cx - 12.0,
        cy - 12.0,
        vx,
        vy,
        damage,
        kb,
        subject_slot as f32,
        0.0,
    ) {
        let p = &mut app.projectiles.slots_mut()[slot];
        p.friendly = get_good;
        p.hostile = get_good;
        p.misc_text = format!("{}\n{}", death_text, tombstone_date());
    }
}

/// `Main.surviveHardcoreDeath` (`Main.cs:2837-2847`): a world with BOTH the
/// Don't Starve (the constant) and the 10th Anniversary (celebrationmk10)
/// flags survives hardcore death unless it is also For The Worthy. Every
/// other world permadeaths. (The two flags co-occur via the advanced seed
/// toggles or a combined seed; the zenith/getfixedboi world carries both
/// plus FTW, so it permadeaths.)
pub fn survive_hardcore_death(seeds: tr_core::seeds::SeedFlags) -> bool {
    use tr_core::seeds::SeedFlags as S;
    if seeds.contains(S::DONT_STARVE) && seeds.contains(S::TENTH_ANNIVERSARY) {
        return !seeds.contains(S::FOR_THE_WORTHY);
    }
    false
}

/// `Player.HardcoreDeathPenalty` (`Player.cs:39154-39166`): on a surviving
/// world the life pool drops 60 (clamped at 0) and, while it stays positive,
/// progression 35 (EXTRA_LIFE) fires and the player respawns normally. At 0
/// — or on any non-surviving world — `KillMeForGood` permadeaths. Returns
/// `(notify_35, permadeath)`.
pub fn hardcore_death_penalty(app: &mut App) -> (bool, bool) {
    let survive = survive_hardcore_death(app.world.seeds);
    if survive {
        let p = app.player.as_mut().expect("the death path owns a player");
        // `:39158` — `statLifeMax = Math.Max(statLifeMax - 60, 0)`.
        // `life_max_base` is the persistent `statLifeMax` (serialized by
        // saveglue / reloaded by hydrate_from_file); `max_hp` is its live
        // mirror (`statLifeMax2`), as in `Player::hardcore_death_penalty`
        // (`player.rs:8289-8303`). Both must drop or the penalty is lost on
        // save/reload.
        p.life_max_base = (p.life_max_base - 60).max(0);
        p.max_hp = (p.max_hp - 60).max(0);
        if p.life_max_base > 0 && p.max_hp > 0 {
            // `:39161` — the EXTRA_LIFE notify; the caller fires it over the
            // progression seam (the host wire included).
            return (true, false);
        }
    }
    // `:39165` — KillMeForGood.
    kill_me_for_good(app);
    (false, true)
}

/// `Player.KillMeForGood` (`Player.cs:39168-39184`): the character file and
/// its `.bak` delete (`Main.ActivePlayerFileData.ServerSideCharacter` is
/// false in the port's single-player / host sessions, so the C# `!ServerSideCharacter`
/// gate always opens — `player_file::kill_player_files` documents it), then the
/// active player data resets. The C# deletes only `Main.playerPathName` and
/// `+".bak"` (`:39174-39181`) — NOT the map sidecar folder — so the port uses
/// the same two-file helper, not the `Main.ErasePlayer` list-delete superset.
/// The port resolves the file the same way the vanilla
/// does — `Main.ActivePlayerFileData.Path`, the parked `App::play_player`
/// (a created character's suffixed `Zealot2.plr` included); a session
/// stand-in with no parked file falls back to the unsuffixed name path
/// (`save_created_character`'s base-name arm) — and drops the session draft,
/// the `new PlayerFileData()` stand-in. The ghost flag itself is set by
/// `UpdateDead`'s hardcore gate (`Player.cs:17146-17155`) on the timer expiry.
pub fn kill_me_for_good(app: &mut App) {
    // The headless test apps carry no bound character file — the erase is
    // the live-session half only (the `flow_app` rigs must never touch the
    // real Players dir). In test builds the erase is opt-in through
    // `TR_TEST_PLR_ERASE`, set by the scratch-pinned hardcore witness.
    let erase = cfg!(not(test)) || std::env::var_os("TR_TEST_PLR_ERASE").is_some();
    if erase {
        let name = app
            .session_draft
            .as_ref()
            .map(|d| d.name.clone())
            .unwrap_or_else(|| app.player_name.clone());
        // `Main.ActivePlayerFileData.Path` first (`:39174`); only a session
        // with no bound file re-resolves the base-name path. A fresh
        // `GetPlayerPathFromName` walk must not run here: it would land on
        // a *free* number (`Zealot2`) and delete the wrong character.
        let path = app
            .play_player
            .clone()
            .or_else(|| tr_core::save::player_path_for_name(&name));
        if let Some(path) = path {
            // `FileUtilities.Exists` + `Delete` (`:39174-39181`): ONLY the
            // `.plr` then `<path>.bak` — `player_file::kill_player_files` is
            // the C#-exact pair (`Main.cs:3067`'s `playerPathName`).
            crate::player_file::kill_player_files(&path);
        }
    }
    // `:39182` — `Main.ActivePlayerFileData = new PlayerFileData()`: the
    // session draft (the port's active-player stand-in) resets, and with it
    // the bound `.plr` path (`App::play_player`, the erased character's file).
    app.session_draft = None;
    app.play_player = None;
    app.loaded_player_path = None;
}

/// `Lang.cs:1043-1165` `CreateDeathMessage`'s `other` switch — the
/// `PlayerDeathReason.ByOther(N)` → `DeathText.<base>` row family and its
/// variant count, per DoT attribution. The `Main.rand.Next(n) + 1` variant
/// roll the C# rides is passed in (`death_message`).
pub fn death_text_key(death: DotDeath) -> (&'static str, u32) {
    match death {
        DotDeath::Drowned => ("DeathText.Drowned", 7),
        DotDeath::Suffocation => ("DeathText.Suffocated", 2),
        DotDeath::Burned => ("DeathText.Burned", 4),
        DotDeath::Poison => ("DeathText.Poisoned", 1),
        DotDeath::Electrified => ("DeathText.Electrocuted", 4),
        DotDeath::Tongued => ("DeathText.WasLicked", 2),
        DotDeath::VampireSunlight => ("DeathText.VampireBurningInDaylight", 6),
        DotDeath::ChlorophyteSpore => ("DeathText.Spored", 1),
        // a08-r01-4 — the starving lane's `ByOther(18)` (`Lang.cs:1142`:
        // `"DeathText.Starved_" + (Main.rand.Next(3) + 1)`).
        DotDeath::Starved => ("DeathText.Starved", 3),
        // W4-g89f — the rod's chaos-state death (`Lang.cs:1126-1134`):
        // ByOther(13) Teleport_1, ByOther(14/15) the gendered rows
        // (`Male ? 14 : 15` — Player.cs:45998; ce21109).
        DotDeath::Teleport => ("DeathText.Teleport_1", 1),
        DotDeath::TeleportGendered => ("DeathText.Teleport_2_Male", 1),
        DotDeath::TeleportGenderedFemale => ("DeathText.Teleport_2_Female", 1),
    }
}

/// `PlayerDeathReason.ByOther(N)` a DoT death is killed with (A10-0002): the
/// same `N` as `death_text_key`'s `Lang.cs:1126-1162` switch — the C# DoT kill
/// sites `KillMe(PlayerDeathReason.ByOther(n), 10.0, 0)` (`Player.cs:19429-19488`,
/// `:22492`/`:22496`, `:23439`, `:24249`/`:24282`) and the rod's chaos-state
/// `ByOther(13/14/15)` (`:45995-45998`). The client's `118 SendPlayerDeath`
/// carries this reason so the host's `GetDeathText` and relay match.
fn dot_reason_index(death: DotDeath) -> i16 {
    match death {
        DotDeath::Drowned => 1,
        DotDeath::Suffocation => 7,
        DotDeath::Burned => 8,
        DotDeath::Poison => 9,
        DotDeath::Electrified => 10,
        DotDeath::Tongued => 12,
        DotDeath::VampireSunlight => 22,
        DotDeath::ChlorophyteSpore => 23,
        DotDeath::Starved => 18,
        DotDeath::Teleport => 13,
        DotDeath::TeleportGendered => 14,
        DotDeath::TeleportGenderedFemale => 15,
    }
}

/// `PlayerDeathReason.GetDeathText`: the `DeathText.{base}_{variant}` row
/// formatted with the dead player's name (the key rows carry `{0}`).
/// `variant` is the C# `Main.rand.Next(variants) + 1` result — the caller
/// draws it from its own named stream (`Lang.cs:1043-1165`).
pub fn death_message(death: DotDeath, variant: i32, player_name: &str) -> String {
    let (base, variants) = death_text_key(death);
    // The single-variant rows (`DeathText.Poisoned`, `Slain`, `Spored`) carry
    // no `_N` suffix; the families append the drawn index.
    let key = if variants <= 1 {
        base.to_string()
    } else {
        format!("{base}_{variant}")
    };
    crate::lang::text_args(&key, &[player_name.to_string()])
}

/// `DeathText.Slain` — the non-attributed death row (`Lang.cs:1043`'s
/// `case 4`), formatted with the player name.
pub fn slain_message(player_name: &str) -> String {
    crate::lang::text_args("DeathText.Slain", &[player_name.to_string()])
}

/// The deferred text source for [`death_pipeline`]: either the local DoT
/// attribution or the wire `PlayerDeathReason` family.
#[derive(Clone, Copy)]
enum PendingDeath<'a> {
    Dot(DotDeath),
    Reason(&'a crate::net::PlayerDeathReason),
    /// A local `Hurt`'s reason (latched from `Player.death_reason`): same text
    /// family as the wire reason, but the local `UpdatePlayers` stream.
    LocalReason(&'a crate::net::PlayerDeathReason),
}

/// The `PlayerDeathReason.GetDeathText` inputs resolved BEFORE the call's RNG
/// borrow (`PlayerDeathReason.cs:129-136` → `Lang.CreateDeathMessage`,
/// `Lang.cs:1043-1165`): the C# reads the names first, then rolls the generic
/// row and any variant.
struct DeathReasonNames {
    custom: Option<String>,
    world: String,
    player: Option<String>,
    npc: Option<String>,
    other: i16,
    /// A09-0093: the keyed `NetworkText` parts `PlayerDeathReason.GetDeathText`
    /// broadcasts (`Lang.CreateDeathMessage`, `Lang.cs:1043-1164`).
    npc_wire: Option<crate::chat::WireText>,
    projectile_key: Option<String>,
    item_key: String,
}

/// Resolves the wire reason's name lookups against the local maxima
/// (`Lang.CreateDeathMessage`'s `GetGivenOrTypeNetName` / player name /
/// projectile / item rows) without drawing from any RNG.
fn resolve_reason_names(app: &App, reason: &crate::net::PlayerDeathReason) -> DeathReasonNames {
    let player = if (0..255).contains(&reason.source_player_index) {
        let idx = reason.source_player_index as u32;
        Some(if idx == app.local_id {
            app.player_name.clone()
        } else {
            app.remote_players
                .get(&idx)
                .map(|p| p.name.clone())
                .unwrap_or_default()
        })
    } else {
        None
    };
    let npc_ent = if reason.source_npc_index >= 0 {
        let slot = reason.source_npc_index as u32;
        app.net_npcs
            .get(&slot)
            .or_else(|| app.npcs.get(slot as usize))
    } else {
        None
    };
    // `Lang.cs:1055` reads `NPC.GetGivenOrTypeNetName` — the given
    // name alone, NOT `FullName`'s `Game.NPCTitle` ("{0} the {1}").
    let npc = npc_ent.map(crate::npc_names::given_or_type_name);
    let npc_wire = npc_ent.map(|n| {
        if n.given_name.is_empty() {
            crate::chat::WireText::key(
                &crate::lang::npc_name_key(n.kind.net_id()).unwrap_or_default(),
                Vec::new(),
            )
        } else {
            crate::chat::WireText::literal(n.given_name.clone())
        }
    });
    // `Lang.cs:1049-1052` sets the by-projectile text whenever the index is
    // valid; the type is NOT gated on non-zero. `ProjectileName.None`
    // (type 0) is the empty string, so the branch still wins over `other`.
    let projectile_key = if reason.source_projectile_local_index >= 0 {
        Some(crate::lang::projectile_name_key(
            reason.source_projectile_type as i32,
        ))
    } else {
        None
    };
    let item_key = crate::lang::item_name_key(reason.source_item_type as i32);
    DeathReasonNames {
        custom: reason.source_custom_reason.clone(),
        world: app.world.name.clone(),
        player,
        npc,
        other: reason.source_other_index,
        npc_wire,
        projectile_key,
        item_key,
    }
}

/// `Lang.CreateDeathMessage` (`Lang.cs:1043-1165`): the generic
/// `DeathTextGeneric` row always draws first, then the by-player / by-NPC /
/// by-projectile family, else the `other` switch (whose multi-variant rows
/// draw `Next(n) + 1`). `rng` is the caller's bare `Main.rand` stream: the
/// net `118`→`KillMe` path runs from `Netplay.UpdateInMainThread`
/// (`Main.cs:17170`) outside every `SwapRandom`, i.e. the `global` stream.
fn reason_death_text_wire(
    ctx: &DeathReasonNames,
    dead_name: &str,
    rng: &mut UnifiedRandom,
) -> crate::chat::WireText {
    use crate::chat::WireText;
    if let Some(custom) = &ctx.custom {
        return WireText::literal(custom.clone());
    }
    let generic_size = crate::lang::category_size("DeathTextGeneric");
    let generic = if generic_size == 0 {
        WireText::key("DeathText.Slain", vec![WireText::literal(dead_name)])
    } else {
        let idx = rng.next_max(generic_size as i32) as usize;
        // `Lang.cs:1070`: `NetworkText.FromKey(RandomFromCategory(...).Key,
        // deadPlayerName, Main.worldName)` — one-pass substitution, so an
        // argument containing `{1}` is not re-expanded (the old chained
        // `str::replace` re-scanned the inserted name). A09-0093: the keyed
        // wire keeps the picked row's key so each client localizes it.
        let row_key = crate::lang::random_from_category_key("DeathTextGeneric", idx);
        WireText::key(
            &row_key,
            vec![
                WireText::literal(dead_name),
                WireText::literal(ctx.world.clone()),
            ],
        )
    };
    if let Some(player) = &ctx.player {
        // `Lang.cs:1073`: the weapon is the projectile name when present,
        // otherwise the player's held item name.
        let weapon = match (&ctx.projectile_key, ctx.item_key.is_empty()) {
            (Some(k), _) => WireText::key(k, Vec::new()),
            (None, false) => WireText::key(&ctx.item_key, Vec::new()),
            (None, true) => WireText::key("", Vec::new()),
        };
        return WireText::key(
            "DeathSource.Player",
            vec![generic, WireText::literal(player.clone()), weapon],
        );
    }
    if ctx.npc.is_some() {
        if let Some(npc_wire) = &ctx.npc_wire {
            return WireText::key("DeathSource.NPC", vec![generic, npc_wire.clone()]);
        }
    }
    if let Some(projectile_key) = &ctx.projectile_key {
        return WireText::key(
            "DeathSource.Projectile",
            vec![generic, WireText::key(projectile_key, Vec::new())],
        );
    }
    let name = WireText::literal(dead_name);
    let mut variant = |n: i32| rng.next_max(n) + 1;
    let key: Option<String> = match ctx.other {
        0 => Some(format!("DeathText.Fell_{}", variant(9))),
        1 => Some(format!("DeathText.Drowned_{}", variant(7))),
        2 => Some(format!("DeathText.Lava_{}", variant(5))),
        3 => return WireText::key("DeathText.Default", vec![generic]),
        4 => Some("DeathText.Slain".to_string()),
        5 => Some(format!("DeathText.Petrified_{}", variant(4))),
        6 => Some("DeathText.Stabbed".to_string()),
        7 => Some(format!("DeathText.Suffocated_{}", variant(2))),
        8 => Some(format!("DeathText.Burned_{}", variant(4))),
        9 => Some("DeathText.Poisoned".to_string()),
        10 => Some(format!("DeathText.Electrocuted_{}", variant(4))),
        11 => Some("DeathText.TriedToEscape".to_string()),
        12 => Some(format!("DeathText.WasLicked_{}", variant(2))),
        13 => Some("DeathText.Teleport_1".to_string()),
        14 => Some("DeathText.Teleport_2_Male".to_string()),
        15 => Some("DeathText.Teleport_2_Female".to_string()),
        16 => Some("DeathText.Inferno".to_string()),
        17 => Some("DeathText.DiedInTheDark".to_string()),
        18 => Some(format!("DeathText.Starved_{}", variant(3))),
        19 => Some(format!("DeathText.Space_{}", variant(5))),
        20 => Some("DeathText.TeamTank".to_string()),
        21 => Some(format!("DeathText.Underground_{}", variant(5))),
        22 => Some(format!("DeathText.VampireBurningInDaylight_{}", variant(6))),
        23 => Some("DeathText.Spored".to_string()),
        255 => Some("DeathText.Slain".to_string()),
        _ => None,
    };
    match key {
        Some(k) => {
            let mut subs = vec![name];
            if matches!(ctx.other, 19 | 21 | 22) {
                subs.push(WireText::literal(ctx.world.clone()));
            }
            WireText::key(&k, subs)
        }
        None => WireText::literal(""),
    }
}

/// The net-death entry point: `KillMe`'s drops run first, then the wire
/// reason's text (`PlayerDeathReason.GetDeathText`, `Player.cs:39300`). The
/// net path is driven from `Netplay.UpdateInMainThread` (`Main.cs:17170`),
/// OUTSIDE every `SwapRandom`, so the whole KillMe body draws on the bare
/// `Main.rand` (the `global` stream), not `UpdatePlayers` (c0594).
pub fn on_player_death_reason(
    app: &mut App,
    x: f32,
    y: f32,
    reason: &crate::net::PlayerDeathReason,
) -> String {
    death_pipeline(app, x, y, None, Some(PendingDeath::Reason(reason)), false).0
}

/// PvP-aware net-death entry: `KillMe(reason, dmg, hitDir, pvp)`
/// (`Player.cs:39186`). `pvp` gates `DropCoins` (`:39308-39315`): a PvP death
/// books `lostCoins = 0` and draws no DropCoins RNG.
pub fn on_player_death_reason_pvp(
    app: &mut App,
    x: f32,
    y: f32,
    reason: &crate::net::PlayerDeathReason,
    pvp: bool,
) -> String {
    death_pipeline(app, x, y, None, Some(PendingDeath::Reason(reason)), pvp).0
}

/// A09-0093: [`on_player_death_reason_pvp`] with the keyed `NetworkText` the
/// C# `KillMe` broadcasts (`PlayerDeathReason.GetDeathText`, `Player.cs:39300`
/// → `ChatHelper.BroadcastChatMessage(networkText, ...)`). The resolved line
/// and the wire share the same single RNG pass.
pub fn on_player_death_reason_pvp_wire(
    app: &mut App,
    x: f32,
    y: f32,
    reason: &crate::net::PlayerDeathReason,
    pvp: bool,
) -> (String, Option<crate::chat::WireText>) {
    death_pipeline(app, x, y, None, Some(PendingDeath::Reason(reason)), pvp)
}

/// `KillMe`'s `GetDeathText` (`Player.cs:39300`) for a non-local player slot
/// (the host's/receiver's copy of a peer): the line names `name` (the slot's
/// own `Main.player[i].name`), resolves the wire reason's source names and
/// draws its generic/variant rows on the bare `Main.rand` (`global`) stream
/// like the net `118`→`KillMe` path. Only the text: the host's `KillMe`
/// server copy runs [`remote_drop_items`]/[`remote_drop_coins`]/
/// [`remote_drop_tombstone`] around this call in `apply_player_death` (c5145);
/// returns the resolved line for the broadcast.
pub fn death_text_for_peer(
    app: &mut App,
    name: &str,
    reason: &crate::net::PlayerDeathReason,
) -> String {
    death_text_wire_for_peer(app, name, reason).resolve()
}

/// A09-0093: [`death_text_for_peer`] as the keyed `NetworkText`
/// (`PlayerDeathReason.GetDeathText` → `ChatHelper.BroadcastChatMessage`): the
/// wire carries the keys so each client resolves the death line in its own
/// culture. The caller resolves it with [`crate::chat::WireText::resolve`] for
/// the local display/tombstone.
pub fn death_text_wire_for_peer(
    app: &mut App,
    name: &str,
    reason: &crate::net::PlayerDeathReason,
) -> crate::chat::WireText {
    let ctx = resolve_reason_names(app, reason);
    let wire = {
        let rng = DeathRng::Global.rngs(&mut app.rngs);
        reason_death_text_wire(&ctx, name, rng)
    };
    // C0236 (AUDIT-5) — `Player.KillMe` `:39318-39325`: on a client the
    // peer copy's cursor return (`inventory[58]` non-air → `GetItem(
    // ReturnItemFromSlot)`) still runs after `GetDeathText`/`DropCoins`, and
    // every accepted fill site draws the pickup-sound pitch on `Main.rand`.
    if crate::bug_net::app_net_mode(app) == 1 {
        replay_client_cursor_return_draws(app, name);
    }
    wire
}

/// C0236 (AUDIT-5) — the client-side `KillMe` cursor-return RNG tail
/// (`Player.cs:39318-39325` → `Player.GetItem(item, GetItemSettings
/// .ReturnItemFromSlot)`): only the large-gem drop is filtered on softcore/
/// journey (`difficulty == 0 || == 3`), so only there can `inventory[58]`
/// survive `DropItems(true)` on a client; mediumcore/hardcore aired every slot
/// in the 59-cell walk (`:55042-55053`). `TryDroppingSingleItem` emits no
/// spawn and no draw under `netMode == 1` (`:55094`), but `GetItem`'s fill
/// still plays `SoundID.Grab`/coin chime per accepted site (`:39881`/`:39949`).
fn replay_client_cursor_return_draws(app: &mut App, name: &str) {
    // Copy the peer proxy state out before borrowing `app.audio`/`app.rngs`.
    let (difficulty, cursor, slots) = {
        let Some(peer) = app
            .remote_players
            .values()
            .find(|p| p.name.as_str() == name)
        else {
            return;
        };
        let cursor = peer.inventory.get(&58).map(|it| {
            (it.kind, it.stack, it.prefix as u16, it.favorited)
        });
        let slots: Vec<(i16, i16, i16, u16, bool)> = peer
            .inventory
            .iter()
            .map(|(&slot, it)| (slot, it.kind, it.stack, it.prefix as u16, it.favorited))
            .collect();
        (peer.difficulty, cursor, slots)
    };
    if difficulty != 0 && difficulty != 3 {
        return;
    }
    let Some((kind, stack, prefix, favorited)) = cursor else {
        return;
    };
    if kind <= 0 || stack <= 0 {
        return;
    }
    let kind = kind as u16;
    if matches!(kind, 1522..=1527 | 3643) {
        return;
    }
    let mut inv = [crate::item::EMPTY_SLOT; crate::item::INV];
    let mut coins = [crate::item::EMPTY_SLOT; crate::inv::COINS];
    let mut ammo = [crate::item::EMPTY_SLOT; crate::inv::AMMO];
    for (slot, k, st, pr, _fav) in slots {
        if k <= 0 || st <= 0 {
            continue;
        }
        let s = crate::item::ItemSlot {
            kind: k as u16,
            name: crate::registry::name(k as u16),
            count: st as u32,
            prefix: pr,
        };
        if (0..crate::item::INV as i16).contains(&slot) {
            inv[slot as usize] = s;
        } else if (50..54).contains(&slot) {
            coins[(slot - 50) as usize] = s;
        } else if (54..58).contains(&slot) {
            ammo[(slot - 54) as usize] = s;
        }
    }
    let audio = &mut app.audio;
    let rngs = &mut app.rngs;
    let _ = crate::item::fill_pickup_with_sound(
        &mut inv,
        &mut coins,
        &mut ammo,
        kind,
        prefix,
        stack as u32,
        favorited,
        |_| false,
        None,
        |is_coin| {
            audio.play_pickup_sound(is_coin, DeathRng::Global.rngs(rngs));
        },
    );
}

/// The death entry point for a caller that has already resolved the message
/// (the literal-text tests and settled callers): the drops at the death spot
/// plus the falling tombstone. `death_text` is the fully-resolved message (the
/// C# NetworkText already carries the player name inside — `"{0} was
/// slain..."`), so no name is prepended here.
///
/// `(x, y)` is the death spot's TOP-LEFT (`base.position`): `KillMe`'s
/// `DropItems`/`DropCoins` spawn at `(int)position + Width/2, Height/2`
/// (`Player.cs:55096` → `Item.cs:41843`). The npcs-pass caller hands the
/// pre-death position, not the centre.
pub fn on_player_death(app: &mut App, x: f32, y: f32, death_text: &str) {
    death_pipeline(app, x, y, Some(death_text.to_string()), None, false);
}

/// The C#-ordered death entry point for a caller that has NOT resolved the
/// message yet: `KillMe` runs `DropItems` (`Player.cs:39242`) BEFORE
/// `GetDeathText`'s `Main.rand.Next(n) + 1` variant roll (`:39300`). Resolving
/// the text first would move that draw ahead of the drops' two-draw velocity
/// pairs on the shared `UpdatePlayers` stream. `pending` is the
/// `Player.dot_death` attribution; the resolved message is returned for the
/// caller's chat broadcast.
pub fn on_player_death_attributed(
    app: &mut App,
    x: f32,
    y: f32,
    pending: Option<DotDeath>,
) -> String {
    death_pipeline(app, x, y, None, pending.map(PendingDeath::Dot), false).0
}

/// The local `KillMe` entry with both the DoT attribution and the killing
/// `Hurt`'s latched `PlayerDeathReason` (the C# `KillMe(damageSource, ..)`
/// reason, `Player.cs:39186`). A present reason wins and resolves the same
/// `PlayerDeathReason.GetDeathText` family as the wire path, on the local
/// `UpdatePlayers` stream.
pub fn on_player_death_local(
    app: &mut App,
    x: f32,
    y: f32,
    pending: Option<DotDeath>,
    reason: Option<&crate::net::PlayerDeathReason>,
    pvp: bool,
) -> String {
    let pending = match (reason, pending) {
        (Some(r), _) => Some(PendingDeath::LocalReason(r)),
        (None, Some(d)) => Some(PendingDeath::Dot(d)),
        (None, None) => None,
    };
    death_pipeline(app, x, y, None, pending, pvp).0
}

/// `KillMe`'s post-DropItems particle block: the six head/body/leg velocity
/// rolls (`Player.cs:39275-39280`) then `KillMe_DustExplosion` (`:39287` →
/// `:39409-39439`). The six draws land in the player's `head/body/leg`
/// velocity fields (`ragdoll`, integrated per dead tick). The 100-dust burst
/// runs `Dust.NewDust` over the player's box at `2*hitDirection, -2` with
/// the stoned/frost/bone/default type ladder (1/135/26/5).
fn killme_velocity_and_dust(app: &mut App, x: f32, y: f32, stream: DeathRng) {
    // `:39275-39280`: headVelocity.Y, bodyVelocity.Y, legVelocity.Y, then
    // headVelocity.X, bodyVelocity.X, legVelocity.X (the six ragdoll kicks,
    // `Player.cs:1588-1592`). The kick lives on the live player so the dead
    // tick's `UpdateDead` integration (`:17130-17141`) can drift the body.
    let hit_dir = app.player.as_ref().map_or(0, |p| p.death_hit_dir);
    let (head_vy, body_vy, leg_vy, head_vx, body_vx, leg_vx) = {
        let rng = stream.rngs(&mut app.rngs);
        let head_vy = rng.next_range(-40, -10) as f32 * 0.1;
        let body_vy = rng.next_range(-40, -10) as f32 * 0.1;
        let leg_vy = rng.next_range(-40, -10) as f32 * 0.1;
        let kick = (2 * hit_dir) as f32;
        let head_vx = rng.next_range(-20, 21) as f32 * 0.1 + kick;
        let body_vx = rng.next_range(-20, 21) as f32 * 0.1 + kick;
        let leg_vx = rng.next_range(-20, 21) as f32 * 0.1 + kick;
        (head_vy, body_vy, leg_vy, head_vx, body_vx, leg_vx)
    };
    if let Some(p) = app.player.as_mut() {
        p.head_velocity = [head_vx, head_vy];
        p.body_velocity = [body_vx, body_vy];
        p.leg_velocity = [leg_vx, leg_vy];
        // `:39281-39286`: `if (stoned) { head/body/legPosition = Vector2.Zero; }`.
        if p.stoned {
            p.head_position = [0.0; 2];
            p.body_position = [0.0; 2];
            p.leg_position = [0.0; 2];
        }
    }
    let (w, h, stoned, frost, bone, hit_dir) = app.player.as_ref().map_or(
        (
            crate::player::WIDTH as i32,
            crate::player::HEIGHT as i32,
            false,
            false,
            false,
            0,
        ),
        |p| {
            (
                p.width as i32,
                p.height as i32,
                p.stoned,
                p.frost_armor,
                p.bone_armor,
                p.death_hit_dir,
            )
        },
    );
    // `KillMe_DustExplosion` (`:39409-39439`): 100 iterations of the
    // stoned → frost → bone → default ladder; every branch is one
    // `Dust.NewDust(position, width, height, type, 2*hitDirection, -2f)`
    // (the default arm's `velocity *= 1; scale *= 1; fadeIn *= 0` change
    // no draw and `new_dust` already seeds `fade_in = 0`).
    // `KillMe_DustExplosion` `:39422-39432` — the frost (135) and bone (26)
    // arms also write `Main.dust[num].shader =
    // GameShaders.Armor.GetSecondaryShader(ArmorSetDye(), this)`. `Dust.shader`
    // is a documented dropped field (`tr-core/src/particles.rs:125-127`, no
    // draw-shader chain), so the burst renders without the armor dye (c5144).
    let dust_type = if stoned {
        1
    } else if frost {
        135
    } else if bone {
        26
    } else {
        5
    };
    // A10-0015 / `Dust.cs:94-97`: on the host (`Main.netMode == 2`) every
    // `Dust.NewDust` returns 6000 before any draw — `KillMe_DustExplosion`
    // spawns nothing and consumes no RNG there (the six velocity rolls above
    // still run on both modes, `Player.cs:39275-39280`).
    if crate::bug_net::app_net_mode(app) == 2 {
        return;
    }
    let speed_x = 2.0 * hit_dir as f32;
    let ctx = app.spawn_ctx();
    for _ in 0..100 {
        let rng = stream.rngs(&mut app.rngs);
        app.dust.new_dust(
            rng,
            &ctx,
            &app.world,
            Vec2::new(x, y),
            w,
            h,
            dust_type,
            speed_x,
            -2.0,
            0,
            tr_core::particles::Color::default(),
            1.0,
        );
    }
}

/// The dead peer's synced state for `KillMe`'s post-`DropItems` block on a
/// non-local slot (`apply_player_death` remote arm, `MessageBuffer.cs:4001` →
/// `Player.KillMe` `Player.cs:39248-39288`).
#[derive(Clone, Debug)]
pub struct RemoteKillTail {
    pub x: f32,
    pub y: f32,
    pub width: i32,
    pub height: i32,
    pub vx: f32,
    pub vy: f32,
    pub facing: i32,
    pub grav_dir: f32,
    pub stoned: bool,
    pub frost: bool,
    pub bone: bool,
    pub hit_dir: i32,
    /// `Some(type)` while the peer's `mount.Active` (`13` flags_b bit 7) names
    /// a valid mount row; `None` = dismounted (nothing for `mount.Dismount`).
    pub mount_type: Option<u16>,
    pub name: String,
}

/// `mount.Dismount`'s `DoSpawnDust(mountedPlayer, isDismounting: true)`
/// (`Mount.cs:6240-6243` → `:6448-6644`) for a remote peer on a CLIENT
/// (`netMode == 1`; the `netMode == 2` head at `:6450-6453` returns on the
/// host without a draw). The box `r` is `Player::queue_spawn_dust`'s
/// (`Mount.cs:6516-6536`) computed from the peer's pre-dismount box.
#[allow(clippy::too_many_arguments)]
fn remote_dismount_dust(
    app: &mut App,
    kind: i32,
    pos: Vec2,
    width: i32,
    height: i32,
    vel: Vec2,
    facing: i32,
    grav_dir: f32,
    player_name: &str,
    stream: DeathRng,
) {
    let Some(row) = crate::mount::mount_data(kind) else {
        return;
    };
    let center = Vec2::new(pos.x + width as f32 * 0.5, pos.y + height as f32 * 0.5);
    let mut r_top_left = Vec2::new(pos.x as i32 as f32 - 20.0, pos.y as i32 as f32);
    let mut r_w = width + 40;
    let mut r_h = height;
    if kind == 56 || kind == 61 {
        // `:6517-6529` — `isDismounting`: the Bottom-anchored DefaultSize
        // (20×42), inflated (10, 10).
        let bottom = Vec2::new(pos.x + width as f32 * 0.5, pos.y + height as f32);
        r_top_left = Vec2::new(
            bottom.x as i32 as f32 - (crate::player::WIDTH as i32 / 2) as f32,
            bottom.y as i32 as f32 - crate::player::HEIGHT as i32 as f32,
        );
        r_w = crate::player::WIDTH as i32;
        r_h = crate::player::HEIGHT as i32;
        r_top_left -= Vec2::new(10.0, 10.0);
        r_w += 20;
        r_h += 20;
    }
    if kind > 0 && crate::mount::is_roller_skates(kind) {
        // `:6530-6536` — the roller skates' bottom strip.
        let num3 = width / 2;
        r_top_left = Vec2::new(
            center.x as i32 as f32 - num3 as f32 - 10.0,
            (pos.y + height as f32) as i32 as f32 - 10.0,
        );
        r_w = (num3 + 20).max(1);
        r_h = 10;
    }
    let ctx = app.spawn_ctx();
    let rng = stream.rngs(&mut app.rngs);
    if kind == 52 {
        crate::mount_dust::wolf_spawn_dust(
            pos, width, height, vel, rng, &mut app.dust, &ctx, &app.world,
        );
    } else if matches!(kind, 62..=65) {
        crate::mount_dust::chillet_spawn_dust(
            pos, width, height, vel, rng, &mut app.dust, &ctx, &app.world,
        );
    } else {
        crate::mount_dust::generic_spawn_dust(
            kind,
            row.spawn_dust,
            row.spawn_dust_no_gravity,
            crate::mount::is_cart(kind),
            true,
            pos,
            facing,
            r_top_left,
            r_w,
            r_h,
            vel,
            grav_dir,
            player_name,
            center,
            &mut app.gore,
            rng,
            &mut app.dust,
            &ctx,
            &app.world,
        );
    }
}

/// The inline post-writes of `KillMe`'s tenth-anniversary confetti
/// (`Player.cs:39250-39273`) on a host (`Main.netMode == 2`): `Dust.NewDust`
/// (`Dust.cs:94-97`) and `Gore.NewGore` (`Gore.cs:1362-1365`) return the
/// sentinel slots 6000/600 before any internal draw, but the 85×8 + 40×8
/// inline `Main.rand` post-rolls on those slots still run (zero spawns).
fn death_confetti_inline_rolls(rng: &mut UnifiedRandom) {
    for _ in 0..85 {
        let _ = rng.next_range(139, 143);
        for _ in 0..6 {
            let _ = rng.next_range(-50, 51);
        }
        let _ = rng.next_range(-30, 31);
    }
    for _ in 0..40 {
        let _ = rng.next_range(276, 283);
        for _ in 0..4 {
            let _ = rng.next_range(-50, 51);
        }
        let _ = rng.next_range(-20, 21);
        for _ in 0..2 {
            let _ = rng.next_range(-50, 51);
        }
    }
}

/// `Player.KillMe`'s post-`DropItems` block for a REMOTE peer slot
/// (`Player.cs:39248-39288`, the `118`→`KillMe` apply):
/// 1. tenth-anniversary confetti (`:39248-39274`) — on the client the 85
///    dusts + 40 gores spawn (`death_confetti_gores`, internal draws); on the
///    host (`Main.netMode == 2`) `Dust.NewDust` / `Gore.NewGore` return the
///    sentinels 6000/600 without an internal draw, but the inline post-writes
///    on `Main.dust[6000]` / `Main.gore[600]` still roll their 7 `Next` each
///    (8 × 125 = 1000 draws, zero spawns);
/// 2. the six head/body/leg velocity rolls (`:39275-39280`) — both modes;
/// 3. `KillMe_DustExplosion` (`:39287` → `:39409-39439`) — client 100
///    `Dust.NewDust` over the peer box, host nothing (`Dust.cs:94-97`);
/// 4. `mount.Dismount` (`:39288` → `Mount.cs:6214-6267`) — client
///    `DoSpawnDust(isDismounting: true)`, host nothing (`Mount.cs:6450-6453`),
///    then the 20×42 bottom-centre resize on BOTH modes.
/// Returns the peer's post-dismount `(x, y, width, height)` for the
/// `DropCoins`/`DropTombstone` that follow. All draws ride the bare
/// `Main.rand` (`global`) stream like the rest of the wire `KillMe`.
pub fn kill_me_remote_tail(
    app: &mut App,
    s: &RemoteKillTail,
    net_client: bool,
) -> (f32, f32, i32, i32) {
    let stream = DeathRng::Global;
    // C0236 (AUDIT-5) — `Player.KillMe` `:39242` → `DropItems(false)`
    // (`Player.cs:55079-55084`): on a client the `netMode == 1` gate only
    // suppresses the item spawn in `TryDroppingSingleItem` (`:55094`); the
    // starter re-grant's three `Prefix(-1)` natural rolls still draw on
    // `Main.rand` for a mediumcore/hardcore peer. They sit before the noise/
    // velocity/confetti draws below, matching the C# `DropItems` position.
    if net_client {
        let difficulty = app
            .remote_players
            .values()
            .find(|p| p.name.as_str() == s.name.as_str())
            .map(|p| p.difficulty);
        if matches!(difficulty, Some(d) if d != 0 && d != 3) {
            for kind in [3507u16, 3509, 3506] {
                let _ = crate::prefix::roll_prefix(kind, -1, stream.rngs(&mut app.rngs));
            }
        }
    }
    // `:39248-39274` — `if (Main.tenthAnniversaryWorld)`.
    if app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY)
    {
        if net_client {
            let state = crate::player_gore_d::DeathConfettiState {
                x: s.x,
                y: s.y,
                width: s.width,
                height: s.height,
            };
            let ctx = app.spawn_ctx();
            let rng = stream.rngs(&mut app.rngs);
            crate::player_gore_d::death_confetti_gores(
                &state,
                &mut app.gore,
                &mut app.dust,
                &ctx,
                rng,
                &app.world,
            );
        } else {
            // `Dust.NewDust` (`Dust.cs:94-97`) / `Gore.NewGore`
            // (`Gore.cs:1362-1365`) early-return on `Main.netMode == 2`
            // without an internal draw; the 85×8 + 40×8 inline post-rolls
            // still execute on the sentinel slots.
            death_confetti_inline_rolls(stream.rngs(&mut app.rngs));
        }
    }
    // `:39275-39280` — head/body/leg Y then X (6 draws, both modes). The peer
    // copy is not simulated, so the rolls only advance the stream.
    {
        let rng = stream.rngs(&mut app.rngs);
        for _ in 0..3 {
            let _ = rng.next_range(-40, -10);
        }
        for _ in 0..3 {
            let _ = rng.next_range(-20, 21);
        }
    }
    // `:39287` → `KillMe_DustExplosion` (`:39409-39439`). Host (`netMode 2`):
    // every `Dust.NewDust` returns 6000 before any draw (`Dust.cs:94-97`).
    if net_client {
        let dust_type = if s.stoned {
            1
        } else if s.frost {
            135
        } else if s.bone {
            26
        } else {
            5
        };
        let speed_x = 2.0 * s.hit_dir as f32;
        let ctx = app.spawn_ctx();
        for _ in 0..100 {
            let rng = stream.rngs(&mut app.rngs);
            app.dust.new_dust(
                rng,
                &ctx,
                &app.world,
                Vec2::new(s.x, s.y),
                s.width,
                s.height,
                dust_type,
                speed_x,
                -2.0,
                0,
                tr_core::particles::Color::default(),
                1.0,
            );
        }
    }
    // `:39288` → `mount.Dismount(this)` (`Mount.cs:6214-6267`).
    let (mut x, mut y, mut w, mut h) = (s.x, s.y, s.width, s.height);
    if let Some(mount) = s.mount_type {
        let kind = mount as i32;
        if net_client {
            remote_dismount_dust(
                app,
                kind,
                Vec2::new(s.x, s.y),
                s.width,
                s.height,
                Vec2::new(s.vx, s.vy),
                s.facing,
                s.grav_dir,
                &s.name,
                stream,
            );
        }
        // `Mount.cs:6249-6266` — the 20×42 restore from the bottom centre.
        match crate::collision::try_changing_size_from_bottom_center(
            &app.world,
            [x as i32 as f32, y as i32 as f32],
            [w as f32, h as f32],
            [crate::player::WIDTH, crate::player::HEIGHT],
        ) {
            Some([nx, ny]) => {
                x = nx;
                y = ny;
            }
            None => {
                y = y + h as f32 - crate::player::HEIGHT;
            }
        }
        w = crate::player::WIDTH as i32;
        h = crate::player::HEIGHT as i32;
    }
    (x, y, w, h)
}

/// `KillMe`'s in-order body (`Player.cs:39186-39341`): the coin count and the
/// `lostCoins` booking before `DropItems` (`:39229-39233`), the drops
/// (`:39242`), the hardcore penalty (`:39243-39246`), the death text
/// (`:39300`), `DropCoins` (`:39306-39317`), the cursor return
/// (`:39318-39325`) and the tombstone (`:39326`).
fn death_pipeline(
    app: &mut App,
    mut x: f32,
    mut y: f32,
    premade: Option<String>,
    pending: Option<PendingDeath<'_>>,
    pvp: bool,
) -> (String, Option<crate::chat::WireText>) {
    // W4-c36 — `KillMe`'s achievement head (`Player.cs:39201-39208`): a trap
    // debuff source fires WATCH_YOUR_STEP ("Hit"), and a death inside the
    // rigged-chest window fires DIE_TO_DEAD_MANS_CHEST ("Do"). Both run
    // BEFORE the drops (the C# order — the hooks precede `DropItems`).
    let (trap, deadmans) = app
        .player
        .as_ref()
        .map_or((false, false), |p| (p.trap_debuff_source, p.deadmans_chest_death_frames > 0));
    if trap {
        let _ = app.achievements.complete_condition("WATCH_YOUR_STEP", "Hit");
    }
    if deadmans {
        let _ = app.achievements.complete_condition("DIE_TO_DEAD_MANS_CHEST", "Do");
    }
    // `KillMe` `:39228`: `coinsOwned = Utils.CoinsCount(inventory)` — read
    // BEFORE any drop. The C# total is the 59-slot coin-stack sum
    // (`Utils.cs:1054-1079`): every coin stack in the grid, coin rows, ammo
    // rows and cursor mirror is counted, and the port's unbacked purse residual
    // (`app.coins - stacked`, the sell lane) is folded in as the drop walk's
    // tail does (`max`), so a consistent purse (stacked value) books the
    // C# value and a purse mirror behind the stacks cannot under-book it.
    let mut stacked_owned = 0u64;
    for slot in app
        .inventory
        .iter()
        .chain(app.equip.coins.iter())
        .chain(app.equip.ammo.iter())
        .chain(std::iter::once(&app.mouse_item))
    {
        if slot.count > 0 && crate::registry::is_coin(slot.kind) {
            stacked_owned += crate::registry::coin_value(slot.kind) * slot.count as u64;
        }
    }
    let coins_owned = stacked_owned.max(app.coins);
    // `:39229-39233` books `lostCoins = coinsOwned` for
    // EVERY difficulty first; `:39306-39317` overwrites with `DropCoins()`'s
    // dropped value for difficulty 0/3 only. The rich-grave gate (`:39326`)
    // and the death screen's "Dropped coins" line (`Main.cs:46502`) read the
    // pre-drop total.
    app.lost_coins = coins_owned;
    app.lost_coin_string = value_to_coins(app.lost_coins);
    // `:39242` — `DropItems(difficulty == 0 || difficulty == 3)`: softcore/
    // journey gems-only, mediumcore/hardcore the whole carry (the purse is
    // swept with the dropped coin rows). The difficulty rides the session
    // draft (`App::active_player_difficulty`,
    // `Main.ActivePlayerFileData.Player.difficulty`'s stand-in).
    let difficulty = app.active_player_difficulty();
    let gems_only = difficulty == 0 || difficulty == 3;
    // `MessageBuffer.cs:3990-4001`: the `118`→`KillMe` runs from
    // `Netplay.UpdateInMainThread` (`Main.cs:17170`) outside every
    // `SwapRandom` (`Main.cs:18012-18086`), so the WHOLE KillMe body — drops,
    // `DropCoins`, the cursor chime, the tombstone roll/launch and the death
    // text — draws on the bare `Main.rand` (`global`). The local dot-death
    // path runs under `SwapRandom("UpdatePlayers")` (`Main.cs:18034`). c0594.
    let stream = match pending {
        Some(PendingDeath::Reason(_)) => DeathRng::Global,
        _ => DeathRng::UpdatePlayers,
    };
    drop_items(app, x, y, gems_only, stream);
    // W4-f30 — `:39243-39246`: `Main.myPlayer == whoAmI && difficulty == 2`
    // → HardcoreDeathPenalty, AFTER `DropItems` and BEFORE `GetDeathText`.
    // The surviving world's EXTRA_LIFE notify (35) fires here; the
    // permadeath's ghost is set by `UpdateDead`'s gate on the timer expiry.
    if difficulty == 2 {
        let (notify35, _permadeath) = hardcore_death_penalty(app);
        if notify35 {
            let _ = app.notify_progression_net(35);
        }
    }
    // `:39247` PlayDeathSound draws no RNG on the default case (the port's
    // death cue plays in the player pass, `world_sim/player.rs:3174`).
    // `:39275-39287` — the six head/body/leg velocity rolls then the
    // `KillMe_DustExplosion` burst, AFTER `DropItems`/hardcore and BEFORE
    // `GetDeathText` (`:39300`), `DropCoins` (`:39314`) and
    // `DropTombstone` (`:39326`) (c0599).
    // `:39248-39274` — `if (Main.tenthAnniversaryWorld)`: the 85 dusts + 40
    // gores draw AFTER `DropItems`/`PlayDeathSound` and BEFORE the velocity
    // rolls, on the same KillMe stream (c5175).
    if app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY)
    {
        if crate::bug_net::app_net_mode(app) == 2 {
            // A10-0015 / `Dust.cs:94-97`, `Gore.cs:1362-1365`: on the host
            // `Dust.NewDust` / `Gore.NewGore` return the 6000/600 sentinels
            // without an internal draw or spawn; only the inline post-rolls
            // on those slots run (85×8 + 40×8 = 1000 draws, zero spawns).
            death_confetti_inline_rolls(stream.rngs(&mut app.rngs));
        } else {
            let confetti = app.player.as_ref().map(|p| {
                crate::player_gore_d::DeathConfettiState {
                    x: p.x,
                    y: p.y,
                    width: p.width as i32,
                    height: p.height as i32,
                }
            });
            if let Some(state) = confetti {
                let ctx = app.spawn_ctx();
                crate::player_gore_d::death_confetti_gores(
                    &state,
                    &mut app.gore,
                    &mut app.dust,
                    &ctx,
                    stream.rngs(&mut app.rngs),
                    &app.world,
                );
            }
        }
    }
    killme_velocity_and_dust(app, x, y, stream);
    // `Player.cs:39288` — `mount.Dismount(this)` runs right AFTER
    // `KillMe_DustExplosion` and BEFORE `GetDeathText`/`DropCoins`/
    // `DropTombstone`. The dismount's `DoSpawnDust` draws on the SAME KillMe
    // stream synchronously (only the request(s) this dismount queued, not
    // earlier tick requests); the restored 20x42 hitbox and position feed
    // DropCoins and the tombstone. `start_death`'s later dismount is then a
    // no-op because the mount is already inactive.
    let dust_mark = app.player.as_ref().map_or(0, |p| p.pending_mount_dust_len());
    let dismounted = match app.player.as_mut() {
        Some(p) => p.dismount(&app.world, false),
        None => false,
    };
    if dismounted {
        let reqs = app
            .player
            .as_mut()
            .map_or_else(Vec::new, |p| p.take_mount_dust_since(dust_mark));
        if !reqs.is_empty() {
            let ctx = app.spawn_ctx();
            let pname = app.player_name.clone();
            if let Some(p) = app.player.as_ref() {
                crate::mount_dust::drain_mount_dust(
                    reqs,
                    &pname,
                    p,
                    &mut app.gore,
                    stream.rngs(&mut app.rngs),
                    &mut app.dust,
                    &ctx,
                    &app.world,
                    app.disco,
                );
            }
        }
        if let Some(p) = app.player.as_ref() {
            x = p.x;
            y = p.y;
        }
    }
    // `:39300` — `GetDeathText`: the variant roll happens AFTER the drops
    // (`DropItems`, `PlayDeathSound`, the anniversary dust, ...) and on the
    // SAME `stream` (`global` for the net `118`→`KillMe` path, `UpdatePlayers`
    // for the local dot-death path). A pre-resolved text (the literal-text
    // tests) draws nothing. The wire-reason names are resolved before the RNG
    // borrow; only the generic/variant picks draw.
    let reason_names = match pending {
        Some(PendingDeath::Reason(reason)) | Some(PendingDeath::LocalReason(reason)) => {
            Some(resolve_reason_names(app, reason))
        }
        _ => None,
    };
    let mut death_wire: Option<crate::chat::WireText> = None;
    let death_text = match premade {
        Some(text) => text,
        None => {
            let name = app.player_name.clone();
            let rng = stream.rngs(&mut app.rngs);
            match reason_names {
                Some(ctx) => {
                    let wire = reason_death_text_wire(&ctx, &name, rng);
                    let text = wire.resolve();
                    death_wire = Some(wire); // A09-0093: keyed broadcast form
                    text
                }
                None => {
                    // `Lang.cs:1070` — `RandomFromCategory("DeathTextGeneric")`
                    // is drawn UNCONDITIONALLY before the family switch
                    // (`:1083-1162`), even for the single-variant rows and the
                    // `ByOther(4)` Slain arm. The DoT row helper below only
                    // rolls the variant (`Lang.cs:1085-1157`), so the generic
                    // draw lands here (c0599).
                    let generic_size = crate::lang::category_size("DeathTextGeneric");
                    if generic_size > 0 {
                        let _ = rng.next_max(generic_size as i32);
                    }
                    let dot = match pending {
                        Some(PendingDeath::Dot(dot)) => Some(dot),
                        _ => None,
                    };
                    crate::world_sim::npcs::dot_death_text(dot, &name, rng)
                }
            }
        }
    };
    app.death_text = death_text.clone();
    // A10-0002 / `Player.cs:39302-39305`: `if (Main.netMode == 1 && whoAmI ==
    // Main.myPlayer) NetMessage.SendPlayerDeath(whoAmI, damageSource, (int)dmg,
    // hitDirection, pvp);` — the client's own `KillMe` reports the death to the
    // host, which runs `KillMe` on its copy of the peer and relays `118`
    // (`MessageBuffer.cs:3990-4005`). Queued into the client player outbox; the
    // 60 Hz drain sends `C2s::PlayerDeathV2`. The reason is the killing `Hurt`
    // latch (`death_reason`), the DoT attribution's `ByOther(n)`, or the Slain
    // row (4) when the caller supplied a pre-made line only; `(int)dmg` is the
    // lethal `Hurt`'s integer damage (`death_damage`), or the C# DoT constants
    // 10 / 1 (chaos-state teleport, `:46002`).
    if crate::bug_net::app_net_mode(app) == 1 {
        // `Player.cs:38724-38732` -> `:39302-39305`: the C# `Hurt` sends the
        // `13`/`16` tail (the PRE-subtraction life) and `117` synchronously
        // BEFORE `statLife -=`, and only the lethal branch then sends `118`.
        // The port defers the hurt tail to the 60 Hz player cadence while the
        // death pipeline can queue `Death` first (npcs-pass order); that put
        // `118` on the wire ahead of its own `16`/`117`, and the host's `16`
        // then revived the dead peer copy (`dead = statLife <= 0`,
        // `MessageBuffer.cs:1111`; the peer-`117` arm keeps `dead` untouched).
        // Flush the pending hurt tail into the outbox first so the wire order
        // is the C# one: `13`/`16` -> `117` -> `118`.
        if let Some(hurt) = app.player.as_mut().and_then(|p| p.take_hurt_net()) {
            use crate::app::net_player_sync::{hurt_sends, PlayerSend};
            let mut tail = Vec::new();
            hurt_sends(
                1,
                false,
                !hurt.knockback_13,
                if hurt.knockback_13 { 1 } else { 0 },
                hurt.hp,
                hurt.max_hp,
                &mut tail,
            );
            tail.push(PlayerSend::HurtV2 {
                reason: hurt.reason,
                damage: hurt.damage as i16,
                hit_direction: hurt.hit_direction as i16,
                crit: hurt.crit,
                pvp: hurt.pvp,
                dodgeable: hurt.dodgeable,
                cooldown_counter: hurt.cooldown_counter,
            });
            app.net_player_outbox.extend(tail);
        }
        let death_damage = app.player.as_ref().map_or(0, |p| p.death_damage);
        let (reason, damage) = match pending {
            Some(PendingDeath::Reason(r)) | Some(PendingDeath::LocalReason(r)) => {
                (r.clone(), death_damage)
            }
            Some(PendingDeath::Dot(dot)) => {
                let dmg = if matches!(
                    dot,
                    DotDeath::Teleport
                        | DotDeath::TeleportGendered
                        | DotDeath::TeleportGenderedFemale
                ) {
                    1
                } else {
                    10
                };
                (crate::net::PlayerDeathReason::by_other(dot_reason_index(dot)), dmg)
            }
            None => (crate::net::PlayerDeathReason::by_other(4), death_damage),
        };
        let hit_direction = app.player.as_ref().map_or(0, |p| p.death_hit_dir);
        app.net_player_outbox
            .push(crate::app::net_player_sync::PlayerSend::Death {
                reason,
                damage: damage.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                hit_direction: hit_direction.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                pvp,
            });
    }
    // `:39306-39317` — `DropCoins` for difficulty 0/3; a PvP death
    // (`if (pvp) lostCoins = 0L;` `:39308-39311`) keeps the coins and draws no
    // DropCoins RNG. Mediumcore/hardcore keep the `coinsOwned` booking above
    // (their purse is swept with the rows).
    if gems_only {
        if pvp {
            app.lost_coins = 0;
        } else {
            app.lost_coins = drop_coins_on(app, x, y, stream);
        }
        app.lost_coin_string = value_to_coins(app.lost_coins);
    }
    // `KillMe` `:39318-39325` — the cursor return: `inventory[58]` goes back
    // through `GetItem(ReturnItemFromSlot)` and `Main.mouseItem` reads the
    // REMAINDER (the plain `GetItem`, NOT `GetOrDropItem` — the overflow
    // stays on the cursor, no world spawn). The gems-only walk did NOT drop
    // a non-gem cursor stack (the `:55035` filter), so it returns here; the
    // mediumcore walk already dropped + aired it (`inventory[58]` is part of
    // the 59-slot walk), so this is a no-op there. The return's inventory
    // fill plays the `IsACoin ? 38 : 7` chime at EVERY accepted fill site
    // (`GetItem_FillIntoOccupiedSlot` `Player.cs:39881`, a partial merge
    // included, and `GetItem_FillEmptyInventorySlot` `:39949`;
    // `ReturnItemFromSlot` is NOT NoSound, `GetItemSettings.cs:17`), each
    // drawing its pitch on the `KillMe` stream (`stream`, c0594).
    if app.mouse_item.count > 0 {
        let it = app.mouse_item;
        // A10-0016 / `Player.cs:5125`, `:39764-39783`: `inventory[58] =
        // Main.mouseItem.Clone()` keeps `favorited`; a favorited cursor item
        // fills the FIRST empty slot forward (`:39766-39772`) and the fill
        // copies the whole `newItem` (`GetItem_FillEmptyInventorySlot`,
        // `:39941-39951`), favorite star included. `fill_pickup_with_sound`
        // both picks the forward scan and records the destination in
        // `favorite_slots` when `incoming_favorited` is set.
        let mouse_favorited = app.mouse_favorited;
        let favorite_slots = app.favorite_slots.clone();
        let audio = &mut app.audio;
        let rngs = &mut app.rngs;
        let pending = crate::item::fill_pickup_with_sound(
            &mut app.inventory,
            &mut app.equip.coins,
            &mut app.equip.ammo,
            it.kind,
            it.prefix,
            it.count,
            mouse_favorited,
            |i| favorite_slots.contains(&i),
            Some(&mut app.favorite_slots),
            |is_coin| {
                audio.play_pickup_sound(is_coin, stream.rngs(rngs));
            },
        );
        // The remainder stays on the cursor (`Main.mouseItem = inventory[58]`).
        app.mouse_item.count = pending;
        if pending == 0 {
            app.mouse_item = crate::item::EMPTY_SLOT;
            app.mouse_favorited = false;
        }
    }
    // `Player.DropTombstone` (`Player.cs:39489-39526`): the WHOLE body is
    // inside `if (Main.netMode != 1)` — a multiplayer client rolls neither the
    // scatter/kind nor the launch draws and spawns no tombstone; the host's
    // `KillMe` owns it (`MessageBuffer.cs:4001`, netMode 2).
    if crate::bug_net::app_net_mode(app) != 1 {
    let tomb = {
        let rng = stream.rngs(&mut app.rngs);
        roll_tombstone(rng, coins_owned)
    };
    // W4-f30 — `Player.DropTombstone` (`Player.cs:39489-39526`): the REAL
    // aiStyle-17 gravestone projectile. The scatter vx + the kind already
    // rolled above (`roll_tombstone`, the same `Next(-35,36)` retry / `Next(6)`
    // / rich `Next(5)+527` draws); the launch adds `Next(10,30)*0.1*hitDirection`
    // to vx and `Next(-40,-20)*0.1` to vy (FTW ×1.5 both), the damage 70 /
    // knockback 10 on FTW else 0/0, and `ai[0] = whoAmI` (the dead player's
    // index — the `ByProjectile` death-attribution key, `Projectile.cs:14637`).
    // The `friendly && hostile` pair is FTW-only (`Projectile.cs:1295-1299`);
    // a classic stone is inert. The landing places the real tile 85 through
    // the aiStyle-17 arm (`projectile_ai_tombstone::tombstone_step`) — there
    // is no separate non-tile grave object.
    let get_good = app.world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    // `Player.KillMe`'s `hitDirection` (`Player.cs:39186`, -> `DropTombstone`
    // `:39516`): the sign latched by the killing blow in `hurt_inner`
    // (`Player.cs:45186`'s pattern: the player centre vs the impact X); 0 for
    // a self/fall death (the C# passes 0 there, e.g. `:25551`). The old hard
    // `+1` mirrored every gravestone right.
    let hit_direction = app.player.as_ref().map_or(0, |p| p.death_hit_dir);
    let (vx, vy, damage, kb) = {
        let rng = stream.rngs(&mut app.rngs);
        let launch_x = rng.next_range(10, 30) as f32 * 0.1 * hit_direction as f32;
        let launch_y = rng.next_range(-40, -20) as f32 * 0.1;
        let vx = tomb.vel.x + launch_x;
        if get_good {
            (vx * 1.5, launch_y * 1.5, 70, 10.0)
        } else {
            (vx, launch_y, 0, 0.0)
        }
    };
    let kind = tomb.kind;
    let owner = app.local_id as u8;
    // `NewProjectile`'s X/Y overload centres the box on the player centre
    // (`Player.cs:39516`'s `position.X + width/2, position.Y + height/2`):
    // the LIVE player width/height (`(float)(width / 2)`, integer division),
    // falling back to the base box only when there is no player.
    let (pw, ph) = app.player.as_ref().map_or(
        (crate::player::WIDTH, crate::player::HEIGHT),
        |p| (p.width, p.height),
    );
    let cx = x + (pw / 2.0).floor();
    let cy = y + (ph / 2.0).floor();
    if let Some(slot) = app.projectiles.spawn_with_data_ai_owned(
        kind, owner, cx - 12.0, cy - 12.0, vx, vy, damage, kb, owner as f32, 0.0,
    ) {
        let p = &mut app.projectiles.slots_mut()[slot];
        // `:1295-1299` — the FTW gravestone hits both NPCs and players.
        p.friendly = get_good;
        p.hostile = get_good;
        // `:39523-39524` — the epitaph: the death text + the date line.
        p.misc_text = format!("{}\n{}", death_text, tombstone_date());
    }
    }
    // `Player.cs:39327-39336` — the LOCAL player's `KillMe` tail:
    // `WorldGen.saveToonWhilePlaying()` (the `.plr` + the explored `.map`,
    // `WorldGen.cs:6809-6817` -> `Player.cs:55419-55424`). The C# wraps it in
    // try/catch; the port's save calls log their own errors.
    app.save_toon();
    (death_text, death_wire)
}

/// `Player.DropTombstone`'s date line (`Player.cs:39517-39522`):
/// `string text = DateTime.Now.ToString("D");` — the active culture's long
/// date — overridden to `"MMMM d, yyy"` only when the English culture is
/// active (`GameCulture.FromCultureName(English).IsActive`). `DateTime.Now`
/// is LOCAL — the season module's `GetLocalTime` seam
/// (`season::now_year_month_day`) is the same clock; its non-Windows target
/// is the documented UTC stand-in (ANALYSIS "World metadata stand-ins"),
/// which can be one calendar day off near local midnight.
fn tombstone_date() -> String {
    let (year, month, day) = tr_core::season::now_year_month_day();
    tombstone_date_for(year, month, day, crate::lang::active_culture())
}

/// Civil date -> weekday index, 0 = Sunday (Hinnant's `days_from_civil`;
/// 1970-01-01 was a Thursday).
fn long_date_weekday(year: i64, month: u32, day: u32) -> usize {
    let y = if month <= 2 { year - 1 } else { year };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    (days + 4).rem_euclid(7) as usize
}

/// `tombstone_date` over an explicit date/culture: the English
/// `"MMMM d, yyy"` arm, else the .NET Framework 4.x NLS `LongDatePattern`
/// (`"D"`) of each shipped `GameCulture` (the game sets
/// `Thread.CurrentThread.CurrentCulture` to it, `LanguageManager.cs:97`).
fn tombstone_date_for(
    year: i64,
    month: u32,
    day: u32,
    culture: tr_core::localization::GameCulture,
) -> String {
    use tr_core::localization::GameCulture as C;
    let i = (month.saturating_sub(1) as usize).min(11);
    let w = long_date_weekday(year, month, day);
    match culture {
        // English keeps the explicit `"MMMM d, yyy"` override.
        C::English => {
            const M: [&str; 12] = [
                "January", "February", "March", "April", "May", "June",
                "July", "August", "September", "October", "November", "December",
            ];
            format!("{} {}, {}", M[i], day, year)
        }
        // de-DE `dddd, d. MMMM yyyy`.
        C::German => {
            const M: [&str; 12] = [
                "Januar", "Februar", "März", "April", "Mai", "Juni",
                "Juli", "August", "September", "Oktober", "November", "Dezember",
            ];
            const D: [&str; 7] = [
                "Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag",
                "Freitag", "Samstag",
            ];
            format!("{}, {}. {} {}", D[w], day, M[i], year)
        }
        // it-IT `dddd d MMMM yyyy`.
        C::Italian => {
            const M: [&str; 12] = [
                "gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno",
                "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre",
            ];
            const D: [&str; 7] = [
                "domenica", "lunedì", "martedì", "mercoledì", "giovedì",
                "venerdì", "sabato",
            ];
            format!("{} {} {} {}", D[w], day, M[i], year)
        }
        // fr-FR `dddd d MMMM yyyy`.
        C::French => {
            const M: [&str; 12] = [
                "janvier", "février", "mars", "avril", "mai", "juin",
                "juillet", "août", "septembre", "octobre", "novembre", "décembre",
            ];
            const D: [&str; 7] = [
                "dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi",
                "samedi",
            ];
            format!("{} {} {} {}", D[w], day, M[i], year)
        }
        // es-ES `dddd, d' de 'MMMM' de 'yyyy`.
        C::Spanish => {
            const M: [&str; 12] = [
                "enero", "febrero", "marzo", "abril", "mayo", "junio",
                "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre",
            ];
            const D: [&str; 7] = [
                "domingo", "lunes", "martes", "miércoles", "jueves", "viernes",
                "sábado",
            ];
            format!("{}, {} de {} de {}", D[w], day, M[i], year)
        }
        // ru-RU `d MMMM yyyy 'г.'`.
        C::Russian => {
            const M: [&str; 12] = [
                "января", "февраля", "марта", "апреля", "мая", "июня",
                "июля", "августа", "сентября", "октября", "ноября", "декабря",
            ];
            format!("{} {} {} г.", day, M[i], year)
        }
        // zh-Hans `yyyy'年'M'月'd'日'`.
        C::Chinese => format!("{year}年{month}月{day}日"),
        // pt-BR `dddd, d' de 'MMMM' de 'yyyy`.
        C::Portuguese => {
            const M: [&str; 12] = [
                "janeiro", "fevereiro", "março", "abril", "maio", "junho",
                "julho", "agosto", "setembro", "outubro", "novembro", "dezembro",
            ];
            const D: [&str; 7] = [
                "domingo", "segunda-feira", "terça-feira", "quarta-feira",
                "quinta-feira", "sexta-feira", "sábado",
            ];
            format!("{}, {} de {} de {}", D[w], day, M[i], year)
        }
        // pl-PL `dddd, d MMMM yyyy`.
        C::Polish => {
            const M: [&str; 12] = [
                "stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca",
                "lipca", "sierpnia", "września", "października", "listopada",
                "grudnia",
            ];
            const D: [&str; 7] = [
                "niedziela", "poniedziałek", "wtorek", "środa", "czwartek",
                "piątek", "sobota",
            ];
            format!("{}, {} {} {}", D[w], day, M[i], year)
        }
        // ja-JP `yyyy'年'M'月'd'日'`.
        C::Japanese => format!("{year}年{month}月{day}日"),
        // ko-KR `yyyy'년' M'월' d'일' dddd`.
        C::Korean => {
            const D: [&str; 7] = [
                "일요일", "월요일", "화요일", "수요일", "목요일", "금요일", "토요일",
            ];
            format!("{year}년 {month}월 {day}일 {}", D[w])
        }
        // zh-Hant `yyyy'年'M'月'd'日'`.
        C::ChineseTraditional => format!("{year}年{month}月{day}日"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::UnifiedRandom;

    #[test]
    fn death_text_key_matches_the_by_other_table() {
        // DW-1.2/DW-1.3 — Lang.cs:1085-1162: the ByOther(N) switch both drain
        // lanes feed (`Player.cs:19419-19442,19463-19491`); the variant counts
        // are the `Main.rand.Next(n) + 1` families.
        assert_eq!(death_text_key(DotDeath::Drowned), ("DeathText.Drowned", 7)); // 1
        assert_eq!(death_text_key(DotDeath::Suffocation), ("DeathText.Suffocated", 2)); // 7
        assert_eq!(death_text_key(DotDeath::Burned), ("DeathText.Burned", 4)); // 8
        assert_eq!(death_text_key(DotDeath::Poison), ("DeathText.Poisoned", 1)); // 9
        assert_eq!(death_text_key(DotDeath::Electrified), ("DeathText.Electrocuted", 4)); // 10
        assert_eq!(death_text_key(DotDeath::Tongued), ("DeathText.WasLicked", 2)); // 12
        assert_eq!(
            death_text_key(DotDeath::VampireSunlight),
            ("DeathText.VampireBurningInDaylight", 6)
        ); // 22
        assert_eq!(death_text_key(DotDeath::ChlorophyteSpore), ("DeathText.Spored", 1)); // 23
    }

    /// A10-0002 / `Player.cs:19429-19488`, `:22492`/`:22496`, `:23439`,
    /// `:24249`/`:24282`, `:45995-45998`: the `PlayerDeathReason.ByOther(N)` a
    /// DoT death sends in the client's `118 SendPlayerDeath` matches the
    /// `death_text_key` row family (same `Lang.cs:1126-1162` switch).
    #[test]
    fn a10_0002_dot_reason_index_matches_the_by_other_table() {
        for (death, by_other) in [
            (DotDeath::Drowned, 1),
            (DotDeath::Suffocation, 7),
            (DotDeath::Burned, 8),
            (DotDeath::Poison, 9),
            (DotDeath::Electrified, 10),
            (DotDeath::Tongued, 12),
            (DotDeath::VampireSunlight, 22),
            (DotDeath::ChlorophyteSpore, 23),
            (DotDeath::Starved, 18),
            (DotDeath::Teleport, 13),
            (DotDeath::TeleportGendered, 14),
            (DotDeath::TeleportGenderedFemale, 15),
        ] {
            assert_eq!(dot_reason_index(death), by_other);
        }
    }

    #[test]
    fn death_message_picks_the_variant_and_formats_the_name() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // The C# variant index — `Next(2) + 1` → 1 or 2.
        assert_eq!(death_message(DotDeath::Suffocation, 1, "Bob"), "Bob couldn't breathe.");
        assert_eq!(death_message(DotDeath::Suffocation, 2, "Bob"), "Bob was buried alive.");
        // A single-variant family ignores the index.
        assert_eq!(
            death_message(DotDeath::Poison, 1, "Bob"),
            "Bob couldn't find the antidote."
        );
        assert_eq!(slain_message("Bob"), "Bob was slain...");
    }

    #[test]
    fn tombstone_roll_keeps_the_vanilla_id_set() {
        // Player.cs:39489-39506: normal deaths roll Next(6) -> 0 is the plain
        // Tombstone (43), 1..5 are the grave markers (201-205); rich deaths
        // (coins > 100000) roll Next(5) + 527 (the rich gravestones).
        for seed in 1..200i32 {
            let t = roll_tombstone(&mut UnifiedRandom::new(seed), 50);
            assert!(
                t.kind == 43 || (201..=205).contains(&t.kind),
                "normal roll produced kind {}",
                t.kind
            );
        }
        for seed in 1..200i32 {
            let t = roll_tombstone(&mut UnifiedRandom::new(seed), 200_000);
            assert!(
                (527..=531).contains(&t.kind),
                "rich roll produced kind {}",
                t.kind
            );
        }
    }

    #[test]
    fn tombstone_x_scatter_clears_two_pixels() {
        // Player.cs:39494: `num < 2f && num > -2f` — the loop exits when the
        // magnitude reaches the dead zone's EDGES, so an exact -2.0 / +2.0 sum
        // is a valid landing (no extra draw).
        for seed in 1..100i32 {
            let t = roll_tombstone(&mut UnifiedRandom::new(seed), 50);
            assert!(
                t.vel.x <= -2.0 || t.vel.x >= 2.0,
                "vx {}",
                t.vel.x
            );
        }
    }

    #[test]
    fn drop_coins_halving_math_is_the_greedy_split() {
        // Drives the real split (`drop_coin_value_stacks`/`drop_coins`) with
        // the registry caps (`max_stack`: copper/silver/gold 100, platinum
        // 9999): 250 copper -> 2 silver + 50 copper.
        let mut app = flow_app(None, vec![], vec![]);
        drop_coin_value_stacks(&mut app, 250, 100.0, 100.0, DeathRng::UpdatePlayers);
        let drops: Vec<(u16, u32)> = app.items.iter().map(|d| (d.kind, d.count)).collect();
        assert_eq!(drops, vec![(72, 2), (71, 50)]);

        // 500 copper on the purse: classic `DropCoins` keeps 250 and drops
        // the other 250 as 2 silver + 50 copper.
        let mut app = flow_app(None, vec![], vec![]);
        app.coins = 500;
        let dropped = drop_coins(&mut app, 100.0, 100.0);
        assert_eq!(dropped, 250);
        assert_eq!(app.coins, 250);
        let drops: Vec<(u16, u32)> = app.items.iter().map(|d| (d.kind, d.count)).collect();
        assert_eq!(drops, vec![(72, 2), (71, 50)]);

        // 10,000 platinum coins overflow the real 9999 max stack into two
        // stacks (9999 + 1).
        let mut app = flow_app(None, vec![], vec![]);
        drop_coin_value_stacks(&mut app, 10_000_000_000, 100.0, 100.0, DeathRng::UpdatePlayers);
        let drops: Vec<(u16, u32)> = app.items.iter().map(|d| (d.kind, d.count)).collect();
        assert_eq!(drops, vec![(74, 9999), (74, 1)]);
    }

    /// A05 c0746 — `DropCoins` → `TryDroppingSingleItem` → `TurnToAir` clears
    /// `Item.favorited` (`Player.cs:55019,55101`, `Item.cs:42076-42081`); a
    /// fully dropped coin stack must prune its positional star for grid, coin
    /// and ammo cells (a 1-coin stack keeps 0 in classic).
    #[test]
    fn a5_c0746_drop_coins_clears_favorite_on_emptied_slots() {
        let mut app = flow_app(None, vec![], vec![]);
        app.coins = 0;
        let coin = crate::item::ItemSlot {
            kind: 71,
            name: crate::registry::name(71),
            count: 1,
            prefix: 0,
        };
        app.inventory[5] = coin;
        app.equip.coins[2] = coin;
        app.equip.ammo[1] = coin;
        let coin_fav = crate::inv::coin_slot_index(2);
        let ammo_fav = crate::inv::ammo_slot_index(1);
        app.favorite_slots = vec![5, coin_fav, ammo_fav, 7];
        let dropped = drop_coins(&mut app, 100.0, 100.0);
        assert_eq!(dropped, 3, "all three single coins drop");
        assert_eq!(app.inventory[5].kind, 0);
        assert_eq!(app.equip.coins[2].kind, 0);
        assert_eq!(app.equip.ammo[1].kind, 0);
        assert_eq!(app.favorite_slots, vec![7], "only the unrelated star survives");
    }

    #[test]
    fn c5170_tombstone_date_uses_the_active_culture_long_date() {
        use tr_core::localization::GameCulture as C;
        assert_eq!(
            tombstone_date_for(2026, 12, 23, C::English),
            "December 23, 2026"
        );
        assert_eq!(
            tombstone_date_for(2026, 12, 23, C::German),
            "Mittwoch, 23. Dezember 2026"
        );
        assert_eq!(
            tombstone_date_for(2026, 12, 23, C::Russian),
            "23 декабря 2026 г."
        );
        assert_eq!(
            tombstone_date_for(2026, 12, 23, C::Japanese),
            "2026年12月23日"
        );
    }

    /// W4-c46 — `DropCoins`' expert arm (`Player.cs:54993-54997`): the kept
    /// quarter means three quarters drop; the classic half still halves. The
    /// arm reads the WORLD difficulty (`Main.expertMode` — `Main.cs:2899`),
    /// not the per-player `buffs.expert_mode` mirror.
    #[test]
    fn w4_c46_the_expert_death_drops_three_quarters() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player_name = "Tester".into();
        app.world.game_mode = 1; // Expert (`world_difficulty` 2.0)
        app.coins = 10_000;
        let mut p = crate::player::Player::spawn(&app.world);
        p.buffs.expert_mode = false; // stale mirror — the world flag decides
        app.player = Some(p);
        let dropped = drop_coins(&mut app, 100.0, 100.0);
        assert_eq!(dropped, 7_500, "expert keeps stack/4 (:54996)");
        assert_eq!(app.coins, 2_500, "no residual kept on the classic-free purse");
        // Classic: the half stays even with a stale expert buff mirror.
        let mut classic = flow_app(None, vec![], vec![]);
        classic.coins = 10_000;
        let mut p = crate::player::Player::spawn(&classic.world);
        p.buffs.expert_mode = true;
        classic.player = Some(p);
        let dropped = drop_coins(&mut classic, 100.0, 100.0);
        assert_eq!(dropped, 5_000, "classic world drops half (:54993)");
        assert_eq!(classic.coins, 5_000);
    }

    /// c0597 — `DropCoins`' master arm (`Player.cs:54998-55001`):
    /// `if (Main.masterMode) num2 = 0;` — master overrides the expert quarter
    /// and keeps NOTHING: every coin drops, both from the stack rows and from
    /// the residual purse mirror.
    #[test]
    fn c0597_master_death_drops_every_coin() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player_name = "Tester".into();
        app.world.game_mode = 2; // Master (`world_difficulty` 3.0)
        app.coins = 10_000;
        app.equip.coins[0] = crate::item::ItemSlot {
            kind: 72,
            name: crate::registry::name(72),
            count: 3,
            prefix: 0,
        };
        let mut p = crate::player::Player::spawn(&app.world);
        p.buffs.expert_mode = true; // master implies expert (`Main.expertMode`)
        app.player = Some(p);
        assert!(app.master_mode());
        let dropped = drop_coins(&mut app, 100.0, 100.0);
        // The 10_000 purse (3 silver in a coin row + 9_700 residual): ALL of
        // it drops — master keeps 0 (`Player.cs:54998-55001`).
        assert_eq!(dropped, 10_000);
        assert_eq!(app.coins, 0, "no kept residual in master");
        assert_eq!(app.equip.coins[0].count, 0, "the silver stack dropped whole");
    }

    /// c0595 — `DropItems(gemsOnly: true)` walks the FULL 59-slot
    /// `inventory` (`Player.cs:55030-55041`: `foreach (Item item in
    /// inventory)`): grid 0..49, coin rows 50..53, ammo rows 54..57 and the
    /// cursor mirror 58, in index order. A gem parked in a coin or ammo row
    /// drops on softcore death, while a non-gem stack there stays.
    #[test]
    fn c0595_gems_only_walk_covers_the_coin_and_ammo_rows() {
        let mut app = flow_app(None, vec![], vec![]);
        app.coins = 0;
        app.inventory[1] = crate::item::ItemSlot {
            kind: 1524, name: crate::registry::name(1524), count: 1, prefix: 0,
        };
        app.equip.coins[2] = crate::item::ItemSlot {
            kind: 1522, name: crate::registry::name(1522), count: 3, prefix: 0,
        };
        app.equip.ammo[1] = crate::item::ItemSlot {
            kind: 3643, name: crate::registry::name(3643), count: 2, prefix: 0,
        };
        app.equip.ammo[2] = crate::item::ItemSlot {
            kind: 40, name: crate::registry::name(40), count: 25, prefix: 0,
        };
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        // Grid gem, coin-row gem, ammo-row gem — in slot-index order.
        let k1524 = app.items.iter().position(|d| d.kind == 1524).expect("grid gem dropped");
        let k1522 = app.items.iter().position(|d| d.kind == 1522).expect("coin-row gem dropped");
        let k3643 = app.items.iter().position(|d| d.kind == 3643).expect("ammo-row gem dropped");
        assert!(k1524 < k1522 && k1522 < k3643, "inventory 1 → 52 → 55 order");
        assert_eq!(app.inventory[1].count, 0, "grid gem aired");
        assert_eq!(app.equip.coins[2].count, 0, "coin-row gem aired");
        assert_eq!(app.equip.ammo[1].count, 0, "ammo-row gem aired");
        assert_eq!(app.equip.ammo[2].count, 25, "the non-gem arrow stack stayed");
        assert!(!app.items.iter().any(|d| d.kind == 40), "no non-gem drop");
    }

    /// c0595 — `DropCoins` walks the FULL 59-slot `inventory`
    /// (`Player.cs:54989`: `foreach (Item item in inventory)`), ammo rows
    /// 54..57 included: a coin stack parked in an ammo row is halved like
    /// any other cell (5 copper → 2 kept, 3 dropped).
    #[test]
    fn c0595_drop_coins_halves_a_coin_stack_in_the_ammo_rows() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player_name = "Tester".into();
        app.equip.ammo[3] = crate::item::ItemSlot {
            kind: 71, name: crate::registry::name(71), count: 5, prefix: 0,
        };
        app.coins = 5; // the purse mirrors the single stack: no residual
        let dropped = drop_coins(&mut app, 100.0, 100.0);
        assert_eq!(dropped, 3, "5 / 2 kept → 3 dropped (`Player.cs:54993`)");
        assert_eq!(app.equip.ammo[3].count, 2, "the kept half stays in the row");
        assert_eq!(app.coins, 2, "purse = surviving stack value, no residual");
        assert_eq!(app.items.len(), 1);
        assert_eq!(app.items[0].kind, 71);
        assert_eq!(app.items[0].count, 3);
    }

    /// c0596 — mediumcore/hardcore death drops the WHOLE carry
    /// (`DropItems(gemsOnly: false)`, `Player.cs:55042-55084`). The C# has no
    /// separate purse — all money rides the coin stacks (`Utils.CoinsCount`,
    /// `Utils.cs:1054-1079`) — so coin value in the aggregate `App.coins`
    /// mirror with no stack behind it (the sell lane credits the purse,
    /// `App::sell_item`) must drop as coin stacks too before the purse is
    /// swept to 0: 250 copper → 2 silver + 50 copper stacks.
    #[test]
    fn c0596_mediumcore_drops_the_unbacked_purse_residual_as_coin_stacks() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player_name = "Tester".into();
        let mut draft = crate::ui::char_creation::NewPlayerDraft::new();
        draft.difficulty = 1; // mediumcore — the whole-carry walk
        app.session_draft = Some(draft);
        app.coins = 250; // aggregate purse only; no coin stack in any slot
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        let stacks: Vec<(u16, u32)> = app
            .items
            .iter()
            .filter(|d| (71..=74).contains(&d.kind))
            .map(|d| (d.kind, d.count))
            .collect();
        assert_eq!(stacks, vec![(72, 2), (71, 50)], "250 copper → 2 silver + 50 copper");
        assert_eq!(app.coins, 0, "the purse is swept after the residual drops");
        assert_eq!(app.lost_coins, 250, "lostCoins books the pre-drop total");
    }
}
#[cfg(test)]
mod revenge_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::UnifiedRandom;

    /// The twin of `KillMe`'s post-DropItems draws (c0599): the six
    /// head/body/leg velocity rolls (`Player.cs:39275-39280`) then the
    /// 100 `KillMe_DustExplosion` `Dust.NewDust` calls (`:39409-39439`,
    /// default type 5: the six default-block draws each).
    fn killme_post_drop_draws(rng: &mut UnifiedRandom) {
        for _ in 0..3 {
            rng.next_range(-40, -10);
        }
        for _ in 0..3 {
            rng.next_range(-20, 21);
        }
        for _ in 0..100 {
            rng.next_max(crate::player::WIDTH as i32 - 4);
            rng.next_max(crate::player::HEIGHT as i32 - 4);
            rng.next_range(-20, 21);
            rng.next_range(-20, 21);
            rng.next_max(3);
            rng.next_range(-20, 21);
        }
    }

    /// The twin of `DropTombstone`'s roll + launch draws (`Player.cs:39489-
    /// 39526`: the |vx| >= 2 retry loop, Next(6), then the launch pair).
    fn tombstone_roll_launch_draws(rng: &mut UnifiedRandom) {
        let mut tvx = rng.next_range(-35, 36) as f32 * 0.1;
        while tvx > -2.0 && tvx < 2.0 {
            tvx += rng.next_range(-30, 31) as f32 * 0.1;
        }
        rng.next_max(6);
        rng.next_range(10, 30);
        rng.next_range(-40, -20);
    }

    /// The twin of `KillMe`'s tenth-anniversary confetti draws
    /// (`Player.cs:39248-39274`, c5175): 85 type-`Next(139,143)` dusts (the
    /// 6 `Dust.NewDust` default-block draws then 6 velocity kicks + scale)
    /// then 40 type-`Next(276,283)` gores (the 2 `Gore.NewGore` default-block
    /// draws then 4 velocity kicks + scale + 2 velocity kicks).
    fn death_confetti_draws(rng: &mut UnifiedRandom) {
        for _ in 0..85 {
            rng.next_range(139, 143);
            rng.next_max(crate::player::WIDTH as i32 - 4);
            rng.next_max(crate::player::HEIGHT as i32 - 4);
            rng.next_range(-20, 21);
            rng.next_range(-20, 21);
            rng.next_max(3);
            rng.next_range(-20, 21);
            for _ in 0..6 {
                rng.next_range(-50, 51);
            }
            rng.next_range(-30, 31);
        }
        for _ in 0..40 {
            rng.next_range(276, 283);
            rng.next_range(10, 31);
            rng.next_range(-20, 21);
            for _ in 0..4 {
                rng.next_range(-50, 51);
            }
            rng.next_range(-20, 21);
            for _ in 0..2 {
                rng.next_range(-50, 51);
            }
        }
    }

    /// c5175 — `KillMe`'s tenth-anniversary confetti (`Player.cs:39248-
    /// 39274`): on a `tenthAnniversaryWorld` the 85 dusts + 40 gores draw
    /// AFTER `DropItems`/`PlayDeathSound` and BEFORE the head/body/leg
    /// velocity rolls, `KillMe_DustExplosion`, `GetDeathText`, `DropCoins`
    /// and `DropTombstone`.
    #[test]
    fn c5175_anniversary_confetti_precedes_the_velocity_and_tombstone_draws() {
        use tr_core::seeds::SeedFlags as S;
        let mut app = flow_app(None, vec![], vec![]);
        app.world.seeds = S::from(S::DONT_STARVE | S::TENTH_ANNIVERSARY);
        app.player_name = "Tester".into();
        app.coins = 0;
        let mut p = crate::player::Player::spawn(&app.world);
        // Inside the 8x8 `flow_app` stub world: `Gore.NewGore` deactivates a
        // gore spawned outside `InWorld` (`Gore.cs:1531-1534`), so a spot past
        // tile row 7 would silence the 40-gore count.
        p.x = 100.0;
        p.y = 100.0;
        app.player = Some(p);
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(777);
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        let mut expect = UnifiedRandom::new(777);
        death_confetti_draws(&mut expect);
        killme_post_drop_draws(&mut expect);
        tombstone_roll_launch_draws(&mut expect);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "the anniversary confetti draws precede the velocity/dust and tombstone draws"
        );
        assert_eq!(
            app.gore.slots().iter().filter(|g| g.active).count(),
            40,
            "the 40 anniversary gores spawned"
        );
    }

    /// A10-0015 / `Dust.cs:94-97`, `Gore.cs:1362-1365`: on the host
    /// (`Main.netMode == 2`) the local `KillMe`'s `KillMe_DustExplosion`
    /// (`Player.cs:39409-39439`) draws no RNG and spawns no dust; in a
    /// tenth-anniversary world the 85 dusts + 40 gores spawn nothing and only
    /// the 85×8 + 40×8 inline post-rolls remain (before the six velocity
    /// rolls and the tombstone).
    #[test]
    fn a10_0015_host_death_skips_dust_and_gore_and_keeps_inline_confetti_rolls() {
        use tr_core::seeds::SeedFlags as S;
        let host = |seeds: S| {
            let mut app = flow_app(None, vec![], vec![]);
            app.net_dispatch_mode = Some(2); // `Main.netMode == 2`
            app.world.seeds = seeds;
            app.player_name = "Tester".into();
            app.coins = 0;
            let mut p = crate::player::Player::spawn(&app.world);
            p.x = 100.0;
            p.y = 100.0;
            app.player = Some(p);
            *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(777);
            app
        };
        let velocity_draws = |rng: &mut UnifiedRandom| {
            for _ in 0..3 {
                rng.next_range(-40, -10);
            }
            for _ in 0..3 {
                rng.next_range(-20, 21);
            }
        };
        // Plain world: six velocity rolls + tombstone, zero dust.
        let mut app = host(S::from(0));
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        let mut expect = UnifiedRandom::new(777);
        velocity_draws(&mut expect);
        tombstone_roll_launch_draws(&mut expect);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "host KillMe_DustExplosion draws no RNG (Dust.cs:94-97)"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            0,
            "host KillMe_DustExplosion spawns no dust"
        );
        // Tenth-anniversary world: 1000 inline confetti rolls, no spawns.
        let mut app = host(S::from(S::DONT_STARVE | S::TENTH_ANNIVERSARY));
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        let mut expect = UnifiedRandom::new(777);
        death_confetti_inline_rolls(&mut expect);
        velocity_draws(&mut expect);
        tombstone_roll_launch_draws(&mut expect);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "host confetti keeps only the 1000 inline post-rolls + 6 velocity + tombstone"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            0,
            "host confetti dusts spawn nothing"
        );
        assert_eq!(
            app.gore.slots().iter().filter(|g| g.active).count(),
            0,
            "host confetti gores spawn nothing"
        );
    }

    /// A10-0016 / `Player.cs:5125`, `:39764-39783`: `inventory[58] =
    /// Main.mouseItem.Clone()` keeps `favorited`; a favorited cursor stack
    /// returns into the FIRST empty slot forward (scan 0..49) and keeps its
    /// favorite star (`favorite_slots`), while a plain stack still takes the
    /// last empty slot (reverse scan) unstarred.
    #[test]
    fn a10_0016_favorited_cursor_returns_to_first_empty_slot_and_keeps_favorite() {
        let filled = |only: &[usize]| {
            let mut app = flow_app(None, vec![], vec![]);
            for i in 0..crate::item::INV {
                if !only.contains(&i) {
                    app.inventory[i] = crate::item::ItemSlot {
                        kind: 2,
                        name: crate::registry::name(2),
                        count: 1,
                        prefix: 0,
                    };
                }
            }
            app.coins = 0;
            app
        };
        // Favorited cursor: forward scan -> slot 11, star restored.
        let mut app = filled(&[11, 30]);
        app.mouse_item = crate::item::ItemSlot {
            kind: 3, name: crate::registry::name(3), count: 9, prefix: 0,
        };
        app.mouse_favorited = true;
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        assert_eq!(app.inventory[11].kind, 3, "favorited cursor -> first empty slot forward");
        assert_eq!(app.inventory[11].count, 9);
        assert_eq!(app.inventory[30].kind, 0, "the last empty slot stays empty");
        assert!(app.favorite_slots.contains(&11), "the favorite star is kept");
        assert!(!app.favorite_slots.contains(&30));
        assert!(!app.mouse_favorited);
        assert_eq!(app.mouse_item.count, 0);
        // Plain cursor: reverse scan -> slot 30, no favorite star.
        let mut app = filled(&[11, 30]);
        app.mouse_item = crate::item::ItemSlot {
            kind: 3, name: crate::registry::name(3), count: 9, prefix: 0,
        };
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        assert_eq!(app.inventory[30].kind, 3, "plain cursor -> last empty slot (reverse)");
        assert_eq!(app.inventory[11].kind, 0);
        assert!(app.favorite_slots.is_empty(), "an unstarred return stays unstarred");
    }

    #[test]
    fn value_to_coins_skips_the_zero_denominations() {
        // `Main.ValueToCoins` (`Main.cs:56720-56765`): the greedy split, the
        // zero tiers skipped, the trailing space stripped, and the empty
        // purse returns "" (the C# prints no copper at 0).
        assert_eq!(value_to_coins(0), "");
        assert_eq!(value_to_coins(10), format!("10 {}", crate::lang::text("Currency.Copper").to_lowercase()));
        assert_eq!(value_to_coins(150), format!("1 {} 50 {}", crate::lang::text("Currency.Silver").to_lowercase(), crate::lang::text("Currency.Copper").to_lowercase()));
        assert_eq!(value_to_coins(10_050), format!("1 {} 50 {}", crate::lang::text("Currency.Gold").to_lowercase(), crate::lang::text("Currency.Copper").to_lowercase()));
        assert_eq!(value_to_coins(1_010_050), format!("1 {} 1 {} 50 {}", crate::lang::text("Currency.Platinum").to_lowercase(), crate::lang::text("Currency.Gold").to_lowercase(), crate::lang::text("Currency.Copper").to_lowercase()));
        assert_eq!(value_to_coins(2_000_000), format!("2 {}", crate::lang::text("Currency.Platinum").to_lowercase()));
    }

    /// W4-c36 — `KillMe`'s achievement head (`Player.cs:39201-39208`): the
    /// trap-debuff death fires WATCH_YOUR_STEP, the rigged-chest window
    /// fires DIE_TO_DEAD_MANS_CHEST; a plain death fires neither.
    #[test]
    fn w4_c36_the_death_hooks_fire_the_trap_and_rigged_rows() {
        let done = |app: &crate::app::App, name: &str| {
            app.achievements.list.iter().any(|a| a.name == name && a.completed)
        };
        let mut app = flow_app(None, vec![], vec![]);
        let mut p = crate::player::Player::spawn(&app.world);
        p.trap_debuff_source = true;
        p.deadmans_chest_death_frames = 600;
        app.player = Some(p);
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        assert!(done(&app, "WATCH_YOUR_STEP"));
        assert!(done(&app, "DIE_TO_DEAD_MANS_CHEST"));
        // A plain death fires neither.
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        assert!(!done(&app, "WATCH_YOUR_STEP"));
        assert!(!done(&app, "DIE_TO_DEAD_MANS_CHEST"));
    }

    #[test]
    fn the_death_sets_the_lost_coins_state() {
        // `KillMe`'s softcore arm (`Player.cs:39306-39317`): lostCoins =
        // DropCoins() (half the purse), lostCoinString = ValueToCoins, the
        // death text rides the broadcast.
        let mut app = flow_app(None, vec![], vec![]);
        app.player_name = "Tester".into();
        app.coins = 10_050; // 1 gold 50 silver 50 copper → drops 5025
        let before = app.coins;
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        assert!(app.lost_coins > 0 && app.lost_coins < before);
        assert_eq!(app.lost_coins, before - app.coins, "the purse halves");
        assert_eq!(
            app.lost_coin_string,
            value_to_coins(app.lost_coins),
            "the string mirrors the total"
        );
        assert_eq!(app.death_text, "Tester was slain...");
        // The coin items landed on the ground (the drop pass).
        assert!(app
            .items
            .iter()
            .any(|it| (71..=74).contains(&it.kind)), "the coin stacks dropped");
    }

    #[test]
    fn the_zero_purse_leaves_the_state_clean() {
        // `DropCoins`'s 0-gate: no drop, the lost state 0, the death screen
        // skips the coins line.
        let mut app = flow_app(None, vec![], vec![]);
        app.player_name = "Tester".into();
        app.coins = 0;
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        assert_eq!(app.lost_coins, 0);
        assert_eq!(app.lost_coin_string, "");
        assert_eq!(app.death_text, "Tester was slain...");
    }

    /// S1-P-i51 — `TryDroppingSingleItem`'s RNG witness (`Player.cs:55096`):
    /// exactly TWO integer draws per death drop — `Next(-20, 21)` then
    /// `Next(-20, 1)`, each `* 0.2f` — on the `UpdatePlayers` stream, in
    /// slot order; the explicit velocity skips `Item.NewItem`'s scatter
    /// (`Item.cs:41930-41943`) and the carried prefix rolls nothing.
    #[test]
    fn the_death_drops_draw_two_integers_per_stack_in_slot_order() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory[3] = crate::item::ItemSlot {
            kind: 1522, name: crate::registry::name(1522), count: 2, prefix: 0,
        };
        app.inventory[7] = crate::item::ItemSlot {
            kind: 1524, name: crate::registry::name(1524), count: 1, prefix: 0,
        };
        app.coins = 0;
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(777);
        // The twin: two gem drops (slot order 3 then 7), two draws each,
        // then the tombstone roll (`roll_tombstone`'s own draws).
        let mut twin = UnifiedRandom::new(777);
        let vx0 = twin.next_range(-20, 21) as f32 * 0.2;
        let vy0 = twin.next_range(-20, 1) as f32 * 0.2;
        let vx1 = twin.next_range(-20, 21) as f32 * 0.2;
        let vy1 = twin.next_range(-20, 1) as f32 * 0.2;
        on_player_death(&mut app, 100.0, 200.0, "Tester was slain...");
        // The two gem drops carry the twin velocities, in slot order.
        let gems: Vec<&crate::item::ItemDrop> = app
            .items
            .iter()
            .filter(|d| d.kind == 1522 || d.kind == 1524)
            .collect();
        assert_eq!(gems.len(), 2);
        assert_eq!(gems[0].kind, 1522, "slot 3 drops first");
        assert_eq!(gems[0].vel.x, vx0);
        assert_eq!(gems[0].vel.y, vy0);
        assert_eq!(gems[1].kind, 1524);
        assert_eq!(gems[1].vel.x, vx1);
        assert_eq!(gems[1].vel.y, vy1);
        // The centre: `(int)position + Width/2, Height/2` (`Item.cs:41843`),
        // the box top-left at centre - SIZE/2.
        let cx = 100.0f32 as i32 as f32 + crate::player::WIDTH * 0.5;
        let cy = 200.0f32 as i32 as f32 + crate::player::HEIGHT * 0.5;
        assert_eq!(gems[0].pos.x, cx - crate::item::SIZE * 0.5);
        assert_eq!(gems[0].pos.y, cy - crate::item::SIZE * 0.5);
        // The stream: the four gem draws then the tombstone roll's draws
        // (`roll_tombstone` — the |vx|>=2 retry loop, Next(6), the rich
        // gate's Next(5) when coinsOwned > 100000; here 0 coins) then the
        // W4-d2 launch draws (`DropTombstone` `:39516` — Next(10,30) X,
        // Next(-40,-20) Y; the classic world, no ×1.5).
        let mut expect = UnifiedRandom::new(777);
        for _ in 0..2 {
            expect.next_range(-20, 21);
            expect.next_range(-20, 1);
        }
        killme_post_drop_draws(&mut expect);
        let mut tvx = expect.next_range(-35, 36) as f32 * 0.1;
        while tvx > -2.0 && tvx < 2.0 {
            tvx += expect.next_range(-30, 31) as f32 * 0.1;
        }
        expect.next_max(6);
        // W4-f30 — the DropTombstone launch draws (`Player.cs:39516`):
        // Next(10,30) then Next(-40,-20), after the scatter/kind roll.
        expect.next_range(10, 30);
        expect.next_range(-40, -20);
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "two draws per gem drop, the six velocity + 100-dust burst, then the tombstone roll + launch"
        );
    }

    /// c0594 — `MessageBuffer.cs:3990-4001`: the `118`→`KillMe` body runs
    /// from `Netplay.UpdateInMainThread` (`Main.cs:17170`) OUTSIDE every
    /// `SwapRandom` (`Main.cs:18012-18086`), so every draw of the pipeline
    /// (drops, `DropCoins`, the cursor chime, tombstone roll + launch) rides
    /// the bare `Main.rand` = the `global` stream; `UpdatePlayers` is
    /// untouched. A custom reason keeps the death-text draws out of the twin.
    #[test]
    fn the_net_killme_path_draws_only_the_global_stream() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory[3] = crate::item::ItemSlot {
            kind: 1522,
            name: crate::registry::name(1522),
            count: 2,
            prefix: 0,
        };
        app.coins = 0;
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(111);
        *app.rngs.global() = UnifiedRandom::new(222);
        // The gem's two drop draws, then the six velocity rolls + the 100
        // KillMe_DustExplosion dusts, then the tombstone roll + launch pair,
        // all on the same bare-Main.rand stream (`global`).
        let mut expect = UnifiedRandom::new(222);
        expect.next_range(-20, 21);
        expect.next_range(-20, 1);
        killme_post_drop_draws(&mut expect);
        let mut tvx = expect.next_range(-35, 36) as f32 * 0.1;
        while tvx > -2.0 && tvx < 2.0 {
            tvx += expect.next_range(-30, 31) as f32 * 0.1;
        }
        expect.next_max(6);
        expect.next_range(10, 30);
        expect.next_range(-40, -20);
        let reason = crate::net::PlayerDeathReason {
            source_custom_reason: Some("Custom".into()),
            ..Default::default()
        };
        let text = on_player_death_reason(&mut app, 100.0, 100.0, &reason);
        assert_eq!(text, "Custom");
        assert_eq!(app.items.len(), 1);
        assert_eq!(app.items[0].kind, 1522);
        assert_eq!(
            *app.rngs.global(),
            expect,
            "the net KillMe draws ride the bare Main.rand (`global`)"
        );
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            UnifiedRandom::new(111),
            "the UpdatePlayers stream is untouched on the wire path"
        );
    }

    /// c0599 — the DoT/unattributed death text path draws the unconditional
    /// `Language.RandomFromCategory("DeathTextGeneric")` roll (`Lang.cs:1070`)
    /// BEFORE the variant selection, and that roll lands AFTER the six
    /// velocity rolls + the 100-dust explosion (c0599 order).
    #[test]
    fn c0599_dot_death_draws_the_generic_text_roll_before_the_variant() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let new_app = || {
            let mut app = flow_app(None, vec![], vec![]);
            app.player_name = "Tester".into();
            app.coins = 0;
            app.player = Some(crate::player::Player::spawn(&app.world));
            app
        };
        let generic_size = crate::lang::category_size("DeathTextGeneric") as i32;
        assert!(generic_size > 0, "the en-US DeathTextGeneric table loads");
        // Burned (variants 4): generic Next(size), then variant Next(4) + 1.
        let mut app = new_app();
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(333);
        let mut expect = UnifiedRandom::new(333);
        killme_post_drop_draws(&mut expect);
        expect.next_max(generic_size);
        let variant = expect.next_max(4) + 1;
        tombstone_roll_launch_draws(&mut expect);
        let text = on_player_death_attributed(
            &mut app,
            100.0,
            100.0,
            Some(DotDeath::Burned),
        );
        assert_eq!(text, death_message(DotDeath::Burned, variant, "Tester"));
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "velocity+dust, generic roll, variant roll, tombstone roll+launch"
        );
        // Unattributed: the generic roll still fires; no variant draw.
        let mut app = new_app();
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(444);
        let mut expect = UnifiedRandom::new(444);
        killme_post_drop_draws(&mut expect);
        expect.next_max(generic_size);
        tombstone_roll_launch_draws(&mut expect);
        let text = on_player_death_attributed(&mut app, 100.0, 100.0, None);
        assert_eq!(text, slain_message("Tester"));
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "the generic roll is unconditional before the Slain row"
        );
    }

    /// c0599 — `KillMe_DustExplosion`'s frost-armor branch (`Player.cs:
    /// 39422-39427`) spawns type 135 (`Dust.cs:221-226` adds the extra
    /// `Next(-10, 6)` velocity draw per dust).
    #[test]
    fn c0599_frost_armor_dust_explosion_uses_type_135_draws() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player_name = "Tester".into();
        app.coins = 0;
        let mut p = crate::player::Player::spawn(&app.world);
        p.frost_armor = true;
        app.player = Some(p);
        *app.rngs.stream(RngKey::UpdatePlayers) = UnifiedRandom::new(55);
        let mut expect = UnifiedRandom::new(55);
        for _ in 0..3 {
            expect.next_range(-40, -10);
        }
        for _ in 0..3 {
            expect.next_range(-20, 21);
        }
        for _ in 0..100 {
            expect.next_max(crate::player::WIDTH as i32 - 4);
            expect.next_max(crate::player::HEIGHT as i32 - 4);
            expect.next_range(-20, 21);
            expect.next_range(-20, 21);
            expect.next_max(3);
            expect.next_range(-20, 21);
            expect.next_range(-10, 6); // type 135 per-type tweak
        }
        tombstone_roll_launch_draws(&mut expect);
        let _ = on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "type-135 frost-armor dust burst"
        );
    }

    /// S1-P-i51 — mediumcore (`difficulty == 1`) drops the WHOLE carry
    /// (`DropItems(gemsOnly: false)`, `Player.cs:55042-55084`): the starter
    /// tools vanish without dropping, everything else drops, the equipment
    /// arrays follow, and the starter tools return into slots 0/1/2. The
    /// purse is swept with the carry (`DropItems` walks the coin rows);
    /// `lostCoins` books the pre-drop total (`KillMe` `:39231`).
    #[test]
    fn mediumcore_death_drops_the_whole_carry_and_regrants_the_tools() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut draft = crate::ui::char_creation::NewPlayerDraft::new();
        draft.difficulty = 1; // mediumcore
        app.session_draft = Some(draft);
        // The carry: a starter tool (airs, no drop), a gem, a block stack,
        // and an armor piece + a dye.
        app.inventory[0] = crate::item::ItemSlot {
            kind: 3507, name: crate::registry::name(3507), count: 1, prefix: 0,
        };
        app.inventory[5] = crate::item::ItemSlot {
            kind: 1522, name: crate::registry::name(1522), count: 3, prefix: 0,
        };
        app.inventory[9] = crate::item::ItemSlot {
            kind: 2, name: crate::registry::name(2), count: 50, prefix: 0,
        };
        app.equip.armor[0] = crate::item::ItemSlot {
            kind: 92, name: crate::registry::name(92), count: 1, prefix: 0,
        };
        app.equip.dye[0] = crate::item::ItemSlot {
            kind: 1013, name: crate::registry::name(1013), count: 1, prefix: 0,
        };
        // The 59-slot walk also covers the coin/ammo rows and the cursor
        // mirror (`Player.cs:1560`): a silver row stack, an arrow row stack
        // and a cursor stone stack all drop.
        app.equip.coins[0] = crate::item::ItemSlot {
            kind: 72, name: crate::registry::name(72), count: 30, prefix: 0,
        };
        app.equip.ammo[0] = crate::item::ItemSlot {
            kind: 40, name: crate::registry::name(40), count: 25, prefix: 0,
        };
        app.mouse_item = crate::item::ItemSlot {
            kind: 3, name: crate::registry::name(3), count: 7, prefix: 0,
        };
        app.coins = 3000; // the purse mirrors the 30-silver stack (30 × 100)
        // The starter re-grant twin: `Prefix(-1)` rolls on the SAME stream
        // after the drop draws, in slot order 3507 → 3509 → 3506.
        let mut expect = app.rngs.stream(RngKey::UpdatePlayers).clone();
        // The drops: gem(3), block(9), silver row, arrow row, cursor stone,
        // armor(0), dye(0) — 7 stacks × two draws.
        for _ in 0..7 {
            expect.next_range(-20, 21);
            expect.next_range(-20, 1);
        }
        let p0 = crate::prefix::roll_prefix(3507, -1, &mut expect);
        let p1 = crate::prefix::roll_prefix(3509, -1, &mut expect);
        let p2 = crate::prefix::roll_prefix(3506, -1, &mut expect);
        // `Player.cs:39275-39439`: the six velocity rolls and the 100-dust
        // `KillMe_DustExplosion` burst run AFTER DropItems (so after the
        // starter re-grant's Prefix rolls) and BEFORE the tombstone.
        killme_post_drop_draws(&mut expect);
        // Then the tombstone roll (3000 copper — no rich gate) + the
        // W4-d2 launch draws (`:39516`).
        let mut tvx = expect.next_range(-35, 36) as f32 * 0.1;
        while tvx > -2.0 && tvx < 2.0 {
            tvx += expect.next_range(-30, 31) as f32 * 0.1;
        }
        expect.next_max(6);
        // W4-f30 — the DropTombstone launch draws (`Player.cs:39516`).
        expect.next_range(10, 30);
        expect.next_range(-40, -20);
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        // The drops: gem + block + armor + dye + silver + arrows + cursor
        // stone (the starter tool did NOT drop), no PURSE coin drop.
        let kinds: Vec<u16> = app.items.iter().map(|d| d.kind).collect();
        assert!(kinds.contains(&1522), "the gem dropped");
        assert!(kinds.contains(&2), "the block stack dropped");
        assert!(kinds.contains(&92), "the armor dropped");
        assert!(kinds.contains(&1013), "the dye dropped");
        assert!(kinds.contains(&72), "the coin ROW stack dropped (:1560's 59-slot walk)");
        assert!(kinds.contains(&40), "the ammo row stack dropped");
        assert!(kinds.contains(&3), "the cursor stack dropped");
        assert!(!kinds.contains(&3507), "the starter tool vanished, not dropped");
        // The whole carry is swept (`Player.cs:55042-55053` walks every
        // inventory slot, coin rows included), so the aggregate purse mirror
        // ends at 0; `lostCoins` still books the PRE-drop total (`:39231`),
        // which is `Utils.CoinsCount(inventory)` (`:39228`) = 30 silver × 100.
        assert_eq!(app.coins, 0, "mediumcore sweeps the purse with the carry");
        assert_eq!(app.lost_coins, 3000, "CoinsCount: 30 silver = 3000 copper");
        // The starter re-grant: shortsword/pickaxe/axe into 0/1/2 with the
        // NATURAL `Prefix(-1)` rolls (`:55079-55084` — the tools sit in the
        // swords/axes/picks set, they DO roll).
        assert_eq!(app.inventory[0].kind, 3507);
        assert_eq!(app.inventory[1].kind, 3509);
        assert_eq!(app.inventory[2].kind, 3506);
        assert_eq!(app.inventory[0].prefix, p0, "3507's natural roll");
        assert_eq!(app.inventory[1].prefix, p1, "3509's natural roll");
        assert_eq!(app.inventory[2].prefix, p2, "3506's natural roll");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "the drop draws, the three Prefix(-1) rolls, then the tombstone"
        );
        // The dropped slots aired out (rows + cursor included).
        assert_eq!(app.inventory[5].count, 0);
        assert_eq!(app.inventory[9].count, 0);
        assert_eq!(app.equip.armor[0].count, 0);
        assert_eq!(app.equip.dye[0].count, 0);
        assert_eq!(app.equip.coins[0].count, 0);
        assert_eq!(app.equip.ammo[0].count, 0);
        assert_eq!(app.mouse_item.count, 0, "the cursor aired (the walk dropped it)");
    }

    /// S1-P-i51 — softcore (`difficulty == 0`) drops ONLY the gems
    /// (`DropItems(gemsOnly: true)`, `Player.cs:55030-55041`): a non-gem
    /// stack stays in the inventory, the equipment stays equipped.
    #[test]
    fn softcore_death_drops_only_the_gems() {
        let mut app = flow_app(None, vec![], vec![]);
        // difficulty defaults to 0 (softcore) — no session draft needed.
        app.inventory[5] = crate::item::ItemSlot {
            kind: 1522, name: crate::registry::name(1522), count: 3, prefix: 0,
        };
        app.inventory[9] = crate::item::ItemSlot {
            kind: 2, name: crate::registry::name(2), count: 50, prefix: 0,
        };
        app.equip.armor[0] = crate::item::ItemSlot {
            kind: 92, name: crate::registry::name(92), count: 1, prefix: 0,
        };
        app.coins = 0;
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        let kinds: Vec<u16> = app.items.iter().map(|d| d.kind).collect();
        assert!(kinds.contains(&1522), "the gem dropped");
        assert!(!kinds.contains(&2), "the block stack stayed");
        assert!(!kinds.contains(&92), "the armor stayed equipped");
        assert_eq!(app.inventory[9].count, 50);
        assert_eq!(app.equip.armor[0].count, 1);
        // No starter re-grant on the gems-only path.
        assert_eq!(app.inventory[0].count, 0);
    }

    /// S1-P-i51 — the softcore cursor return (`KillMe` `:39318-39325`): a
    /// NON-gem cursor stack survives the gems-only walk and returns through
    /// `GetItem(ReturnItemFromSlot)` — the plain `GetItem`, NOT
    /// `GetOrDropItem`: it fits the inventory, the cursor airs, the fill
    /// plays the Grab chime (ONE `Next(-10, 11)` pitch draw) and NO world
    /// spawn runs. A GEM on the cursor drops in the walk itself (the 59-slot
    /// array's `inventory[58]`).
    #[test]
    fn softcore_death_returns_the_non_gem_cursor_and_drops_a_gem_cursor() {
        let mut app = flow_app(None, vec![], vec![]);
        app.mouse_item = crate::item::ItemSlot {
            kind: 3, name: crate::registry::name(3), count: 9, prefix: 0,
        };
        app.coins = 0;
        let mut expect = app.rngs.stream(RngKey::UpdatePlayers).clone();
        // KillMe order: the velocity+dust block, then the cursor return's
        // Grab chime, then the tombstone roll.
        killme_post_drop_draws(&mut expect);
        let _ = expect.next_range(-10, 11); // the return fill's Grab chime
        // Then the tombstone roll (0 coins) + the W4-d2 launch draws.
        let mut tvx = expect.next_range(-35, 36) as f32 * 0.1;
        while tvx > -2.0 && tvx < 2.0 {
            tvx += expect.next_range(-30, 31) as f32 * 0.1;
        }
        expect.next_max(6);
        // W4-f30 — the DropTombstone launch draws (`Player.cs:39516`).
        expect.next_range(10, 30);
        expect.next_range(-40, -20);
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        assert!(app.items.is_empty(), "the cursor RETURNED, no world drop");
        assert_eq!(app.mouse_item.count, 0, "the cursor aired out");
        assert!(app.inventory.iter().any(|s| s.kind == 3 && s.count == 9));
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "the Grab chime then the tombstone roll — no spawn scatter"
        );
        // The gem cursor: the gems-only walk drops it (two draws), the
        // return then sees air.
        let mut app = flow_app(None, vec![], vec![]);
        app.mouse_item = crate::item::ItemSlot {
            kind: 1522, name: crate::registry::name(1522), count: 2, prefix: 0,
        };
        app.coins = 0;
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        assert_eq!(app.items.len(), 1);
        assert_eq!(app.items[0].kind, 1522, "the gem cursor dropped in the walk");
        assert_eq!(app.items[0].count, 2);
        assert_eq!(app.mouse_item.count, 0);
        assert!(!app.inventory.iter().any(|s| s.kind == 1522));
    }

    /// W4-c46 final — `KillMe` `:39243-39245` → `HardcoreDeathPenalty` →
    /// `KillMeForGood` (`Player.cs:39154-39184`): the hardcore death deletes
    /// the session character's `.plr` AND `<path>.bak` (the string-concat
    /// backup, `:39178`), while a softcore death touches neither. The
    /// `USERPROFILE` pin routes `save::default_player_path` into the scratch.
    #[test]
    fn w4_c46_the_hardcore_death_deletes_the_plr_and_its_bak() {
        let dir = crate::test_world_helpers::test_scratch("c46-hardcore-delete");
        // RAII guard: owns the env lock and restores both process-global vars
        // on Drop, so an assertion panic between here and the end cannot leak
        // `USERPROFILE` / `TR_TEST_PLR_ERASE` into later tests.
        struct EnvGuard<G> {
            _lock: G,
            userprofile: Option<std::ffi::OsString>,
            plr_erase: Option<std::ffi::OsString>,
        }
        impl<G> Drop for EnvGuard<G> {
            fn drop(&mut self) {
                // SAFETY: the env lock is still held; single-threaded restore
                // of the values captured before the test overwrote them.
                unsafe {
                    match self.userprofile.take() {
                        Some(v) => std::env::set_var("USERPROFILE", v),
                        None => std::env::remove_var("USERPROFILE"),
                    }
                    match self.plr_erase.take() {
                        Some(v) => std::env::set_var("TR_TEST_PLR_ERASE", v),
                        None => std::env::remove_var("TR_TEST_PLR_ERASE"),
                    }
                }
            }
        }
        let env_lock = crate::app::tr_hooks::ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _env = EnvGuard {
            _lock: env_lock,
            userprofile: std::env::var_os("USERPROFILE"),
            plr_erase: std::env::var_os("TR_TEST_PLR_ERASE"),
        };
        // SAFETY: the env lock is held for the whole test scope.
        unsafe {
            std::env::set_var("USERPROFILE", dir.to_str().unwrap());
            // Opt the erase half in (test builds default it off to protect the
            // real Players dir); the USERPROFILE pin routes it into the scratch.
            std::env::set_var("TR_TEST_PLR_ERASE", "1");
        }
        // The seeded path resolves through the pin (Players/ under the
        // Terrustaria root, `save.rs:172-200`).
        let resolved = tr_core::save::default_player_path("Doomed").unwrap();
        let resolved_bak = crate::player_file::backup_path(&resolved);
        assert!(resolved_bak.ends_with("Doomed.plr.bak"), "concat, not extension swap");
        std::fs::create_dir_all(resolved.parent().unwrap()).unwrap();
        std::fs::write(&resolved, b"character bytes").unwrap();
        std::fs::write(&resolved_bak, b"backup bytes").unwrap();
        let mut app = flow_app(None, vec![], vec![]);
        app.session_draft = Some(crate::ui::char_creation::NewPlayerDraft {
            name: "Doomed".into(),
            difficulty: 2,
            ..Default::default()
        });
        app.player = Some(crate::player::Player::spawn(&app.world));
        on_player_death(&mut app, 100.0, 100.0, "Doomed was slain...");
        assert!(!resolved.exists(), "KillMeForGood deleted the .plr (:39176)");
        assert!(!resolved_bak.exists(), "and the .bak (:39180)");
        // `:39182` — `Main.ActivePlayerFileData = new PlayerFileData()`: the
        // session draft resets, so the stand-in reads the fresh 0 difficulty
        // (`App::active_player_difficulty`). The ghost itself is latched by
        // the live Player's own `difficulty` (set at spawn), not the draft.
        assert_eq!(app.active_player_difficulty(), 0);
        // Softcore: the same files stay. The fixtures must be VALID `.plr`
        // bytes, not arbitrary blobs: the death pipeline's
        // `WorldGen.saveToonWhilePlaying()` (`:39331` -> `save_toon`) reads
        // the existing file to carry its fields, and a corrupt read runs the
        // C#-faithful `LoadPlayer` recovery (`player_file.rs:613-681`, the
        // `.bak` promoted over the `.plr`, `Player.cs:56600-56604`) - which
        // would consume the `.bak` and make the "kept" assertion measure the
        // load-recovery instead of the delete gate.
        let valid = crate::player_file::PlayerFileWrite {
            name: "Doomed".into(),
            ..Default::default()
        };
        crate::player_file::write_player_file(&resolved, &valid).unwrap();
        crate::player_file::write_player_file(&resolved_bak, &valid).unwrap();
        let mut soft = flow_app(None, vec![], vec![]);
        soft.session_draft = Some(crate::ui::char_creation::NewPlayerDraft {
            name: "Doomed".into(),
            difficulty: 0,
            ..Default::default()
        });
        soft.player = Some(crate::player::Player::spawn(&soft.world));
        on_player_death(&mut soft, 100.0, 100.0, "Doomed was slain...");
        assert!(resolved.exists() && resolved_bak.exists(), "softcore keeps the files");
        // A disk-less session stand-in: nothing resolves on disk, no crash.
        let mut ghost = flow_app(None, vec![], vec![]);
        ghost.player_name = "NoSuchCharacter".into();
        ghost.session_draft = Some(crate::ui::char_creation::NewPlayerDraft {
            name: "NoSuchCharacter".into(),
            difficulty: 2,
            ..Default::default()
        });
        ghost.player = Some(crate::player::Player::spawn(&ghost.world));
        on_player_death(&mut ghost, 100.0, 100.0, "gone...");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// W4-g55 loadout-rest — the mediumcore loadout sweep
    /// (`Player.cs:55074-55078`, `EquipmentLoadout.TryDroppingItems`
    /// `EquipmentLoadout.cs:82-92`): every stored set's Armor then Dye drops
    /// in set order 0/1/2, the slots air out and the share word clears
    /// (`TurnToAir`'s `SetDefaults(0)` resets `favorited`, `Item.cs:41237`).
    /// The live set (App.equip) is NOT in Loadouts — it dropped in the
    /// earlier armor/dye walk. The drop draws ride the same UpdatePlayers
    /// stream, two per stack, BEFORE the starter re-grant's Prefix rolls.
    #[test]
    fn w4_g55_mediumcore_death_sweeps_the_stored_loadouts() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut draft = crate::ui::char_creation::NewPlayerDraft::new();
        draft.difficulty = 1; // mediumcore — the whole-carry walk
        app.session_draft = Some(draft);
        app.player = Some(crate::player::Player::spawn(&app.world));
        // Loadout 0 stores an Iron Helmet (armor 0) + Red Dye (dye 0), shared
        // head; loadout 2 stores an Ancient Iron Helmet (armor 1). Loadout 1
        // stays empty. The live set is air (nothing extra drops above).
        let p = app.player.as_mut().unwrap();
        p.loadouts[0].armor[0] = crate::item::ItemSlot {
            kind: 90, name: crate::registry::name(90), count: 1, prefix: 0,
        };
        p.loadouts[0].dye[0] = crate::item::ItemSlot {
            kind: 1007, name: crate::registry::name(1007), count: 1, prefix: 0,
        };
        p.loadouts[0].set_shared(0, true);
        p.loadouts[2].armor[1] = crate::item::ItemSlot {
            kind: 954, name: crate::registry::name(954), count: 1, prefix: 0,
        };
        app.coins = 0;
        // The drop draws: set 0 armor(90) + dye(1007), set 2 armor(954) —
        // 3 stacks × two draws, then the three Prefix(-1) re-grant rolls,
        // then the tombstone roll (0 coins — no rich gate).
        let mut expect = app.rngs.stream(RngKey::UpdatePlayers).clone();
        for _ in 0..3 {
            expect.next_range(-20, 21);
            expect.next_range(-20, 1);
        }
        let _ = crate::prefix::roll_prefix(3507, -1, &mut expect);
        let _ = crate::prefix::roll_prefix(3509, -1, &mut expect);
        let _ = crate::prefix::roll_prefix(3506, -1, &mut expect);
        // The KillMe velocity+dust block sits between the re-grant and the
        // tombstone (`Player.cs:39275-39439`).
        killme_post_drop_draws(&mut expect);
        let mut tvx = expect.next_range(-35, 36) as f32 * 0.1;
        while tvx > -2.0 && tvx < 2.0 {
            tvx += expect.next_range(-30, 31) as f32 * 0.1;
        }
        expect.next_max(6);
        // W4-f30 — `DropTombstone`'s launch draws (`Player.cs:39516`):
        // `Next(10, 30)` then `Next(-40, -20)`, after the scatter/kind roll.
        expect.next_range(10, 30);
        expect.next_range(-40, -20);
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        // The three stored items dropped in set order: 90, 1007, 954.
        let kinds: Vec<u16> = app.items.iter().map(|d| d.kind).collect();
        assert_eq!(kinds, vec![90, 1007, 954], "set 0 armor→dye, then set 2 armor");
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.loadouts[0].armor[0].count, 0, "the stored head aired");
        assert_eq!(p.loadouts[0].dye[0].count, 0, "the stored dye aired");
        assert_eq!(p.loadouts[2].armor[1].count, 0, "set 2's head aired");
        assert_eq!(p.loadouts[0].favorited, 0, "the share word cleared with the items");
        assert_eq!(
            *app.rngs.stream(RngKey::UpdatePlayers),
            expect,
            "the loadout drop draws ride the same stream before the re-grant"
        );
    }

    /// W4-f30 — `Main.surviveHardcoreDeath` (`Main.cs:2837-2847`): only the
    /// constant world (Don't Starve + 10th Anniversary) survives, and For The
    /// Worthy cancels even that.
    #[test]
    fn the_survive_hardcore_death_seed_predicate() {
        use tr_core::seeds::SeedFlags as S;
        assert!(!survive_hardcore_death(S::none()), "a classic world permadeaths");
        assert!(!survive_hardcore_death(S::from(S::DONT_STARVE)), "DST alone permadeaths");
        assert!(
            survive_hardcore_death(S::from(S::DONT_STARVE | S::TENTH_ANNIVERSARY)),
            "the constant world survives"
        );
        assert!(
            !survive_hardcore_death(S::from(S::DONT_STARVE | S::TENTH_ANNIVERSARY | S::FOR_THE_WORTHY)),
            "FTW cancels the survival"
        );
    }

    /// W4-f30 — `Player.HardcoreDeathPenalty` (`Player.cs:39154-39166`): on a
    /// surviving world the life pool drops 60 and EXTRA_LIFE (35) fires while
    /// it stays positive; at 0 the permadeath arm runs. A non-surviving world
    /// permadeaths outright (no life reduction, no notify).
    #[test]
    fn the_hardcore_penalty_drops_sixty_and_fires_35() {
        use tr_core::seeds::SeedFlags as S;
        let rig = |seeds: S, max_hp: i32| {
            let mut app = flow_app(None, vec![], vec![]);
            app.world.seeds = seeds;
            let mut p = crate::player::Player::spawn(&app.world);
            p.max_hp = max_hp;
            p.life_max_base = max_hp;
            app.player = Some(p);
            app
        };
        // The surviving world: 200 → 140, notify 35, no permadeath.
        let mut app = rig(S::from(S::DONT_STARVE | S::TENTH_ANNIVERSARY), 200);
        let (notify, perma) = hardcore_death_penalty(&mut app);
        assert!(notify && !perma);
        assert_eq!(app.player.as_ref().unwrap().max_hp, 140);
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 140, "statLifeMax -= 60 persists");
        // 60 → 0: the permadeath arm (no notify).
        let mut app = rig(S::from(S::DONT_STARVE | S::TENTH_ANNIVERSARY), 60);
        let (notify, perma) = hardcore_death_penalty(&mut app);
        assert!(!notify && perma);
        assert_eq!(app.player.as_ref().unwrap().max_hp, 0);
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 0);
        // A classic world: permadeath outright, the life pool untouched.
        let mut app = rig(S::none(), 400);
        let (notify, perma) = hardcore_death_penalty(&mut app);
        assert!(!notify && perma);
        assert_eq!(app.player.as_ref().unwrap().max_hp, 400, "no reduction on permadeath");
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 400);
    }

    /// W4-f30 — `KillMe`'s hardcore arm (`Player.cs:39243-39246`): a
    /// difficulty-2 death on a surviving world drops the life pool and fires
    /// EXTRA_LIFE through the progression seam; the row completes.
    #[test]
    fn the_hardcore_death_fires_extra_life() {
        use tr_core::seeds::SeedFlags as S;
        let rig = |difficulty: u8| {
            let mut app = flow_app(None, vec![], vec![]);
            let mut draft = crate::ui::char_creation::NewPlayerDraft::new();
            draft.difficulty = difficulty;
            app.session_draft = Some(draft);
            app.world.seeds = S::from(S::DONT_STARVE | S::TENTH_ANNIVERSARY);
            let mut p = crate::player::Player::spawn(&app.world);
            p.max_hp = 200;
            p.life_max_base = 200;
            app.player = Some(p);
            app.coins = 0;
            app
        };
        let mut app = rig(2); // hardcore
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        assert_eq!(app.player.as_ref().unwrap().max_hp, 140, "the −60 landed");
        assert_eq!(app.player.as_ref().unwrap().life_max_base, 140, "the persisted statLifeMax drops too");
        let row = app.achievements.list.iter().find(|a| a.name == "EXTRA_LIFE").unwrap();
        assert!(row.completed, "EXTRA_LIFE (35) fired");
        // A softcore death never fires it.
        let mut soft = rig(0);
        on_player_death(&mut soft, 100.0, 100.0, "Tester was slain...");
        let row = soft.achievements.list.iter().find(|a| a.name == "EXTRA_LIFE").unwrap();
        assert!(!row.completed, "softcore never fires 35");
    }

    /// W4-f30 — `Player.DropTombstone` (`Player.cs:39489-39526`) end to end:
    /// the death spawns the aiStyle-17 projectile and, on landing, the pass
    /// writes the REAL tombstone tile — tile 85 at the `TileObjectData`
    /// anchor (2×2 `Style2x2`, origin (0,1), `TileObjectData.cs:3943-3948`),
    /// not a free sprite. The tall grass in the landing cells is cut by
    /// `TileObject.Place` (`TileObject.cs:79-93`), the epitaph lands through
    /// `Sign.TextSign`, and the projectile is killed (`:25623`).
    #[test]
    fn f30_the_death_grave_lands_as_a_real_tile() {
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = tr_core::World::new("t".into(), 200, 200);
        for x in 0..w.width {
            for y in 120..w.height {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: if y == 120 { 2 } else { 1 },
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        // Tall grass (tileCut 3, `Main.cs:8063`) in every landing cell.
        for x in 0..w.width {
            let i = w.index(x, 119);
            w.tiles[i] = Tile { kind: 3, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        app.world = w;
        app.local_id = 0;
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 320.0;
        p.y = 120.0 * 16.0 - crate::player::HEIGHT;
        app.player = Some(p);
        app.coins = 0;
        let death_y = 120.0 * 16.0 - crate::player::HEIGHT;
        on_player_death(&mut app, 320.0, death_y, "Tester was slain...");
        // The aiStyle-17 stone falls; the world-sim pass runs the placement.
        for _ in 0..900 {
            crate::world_sim::projectiles::update_projectiles(&mut app, 1.0 / 60.0);
        }
        let tomb = |k: u16| k == 43 || (201..=205).contains(&k) || (527..=531).contains(&k);
        assert!(
            !app.projectiles.slots().iter().any(|p| p.active && tomb(p.kind)),
            "the landing places the tile and kills the projectile (`:25623`)"
        );
        let mut cells = Vec::new();
        for x in 0..app.world.width {
            for y in 0..app.world.height {
                if app.world.tile(x, y).is_some_and(|t| t.active() && t.kind == 85) {
                    cells.push((x, y));
                }
            }
        }
        assert_eq!(cells.len(), 4, "tile 85 is the 2×2 TileObjectData object");
        let bottom_y = cells.iter().map(|c| c.1).max().unwrap();
        let bottom: Vec<i32> = cells.iter().filter(|c| c.1 == bottom_y).map(|c| c.0).collect();
        assert_eq!(bottom.len(), 2, "the 2-wide bottom row");
        for &x in &bottom {
            assert!(
                app.world
                    .tile(x, bottom_y + 1)
                    .is_some_and(|t| t.active() && tr_core::tiledata::TILE_SOLID.has(t.kind)),
                "the grave is anchored on the solid ground (origin (0,1)), not floating"
            );
        }
        // The epitaph goes through `Sign.ReadSign`/`TextSign`
        // (`:25617-25620`) with the projectile's `miscText`.
        assert!(
            app.world
                .signs
                .iter()
                .flatten()
                .any(|s| s.text.starts_with("Tester was slain...\n")),
            "the epitaph landed on the tombstone's sign record"
        );
    }

    /// W4-f30 — `Player.DropTombstone` (`Player.cs:39489-39526`): the death
    /// spawns the real aiStyle-17 gravestone projectile. A classic world's
    /// stone is inert (friendly/hostile false, damage 0); a For The Worthy
    /// world's stone is friendly + hostile with damage 70 / knockback 10.
    /// The epitaph carries the death text + the date line.
    #[test]
    fn f30_the_death_spawns_the_gravestone_projectile() {
        use tr_core::seeds::SeedFlags as S;
        let rig = |seeds: S| {
            let mut app = flow_app(None, vec![], vec![]);
            app.world.seeds = seeds;
            app.player = Some(crate::player::Player::spawn(&app.world));
            app.coins = 0;
            app
        };
        // The classic world: the stone is inert.
        let mut app = rig(S::none());
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        let stone = app
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && (p.kind == 43 || (201..=205).contains(&p.kind) || (527..=531).contains(&p.kind)))
            .expect("the gravestone spawned");
        assert!(!stone.friendly && !stone.hostile, "the classic stone is inert");
        assert_eq!(stone.damage, 0);
        assert!(stone.misc_text.starts_with("Tester was slain...\n"), "the epitaph");
        // The FTW world: friendly + hostile, damage 70 / knockback 10.
        let mut ftw = rig(S::from(S::FOR_THE_WORTHY));
        on_player_death(&mut ftw, 100.0, 100.0, "Tester was slain...");
        let stone = ftw
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && (p.kind == 43 || (201..=205).contains(&p.kind) || (527..=531).contains(&p.kind)))
            .expect("the gravestone spawned");
        assert!(stone.friendly && stone.hostile, "the FTW stone hits both lanes");
        assert_eq!(stone.damage, 70);
        assert_eq!(stone.knock_back, 10.0);
        // `ai[0]` carries the dead player's index (the ByProjectile key).
        assert_eq!(stone.ai[0], ftw.local_id as f32);
    }

    /// c5124/c5127/c5128/c5129/c5131/c5133 witnesses — the `Item.NewItem`
    /// path of a death drop: live width/height centre, seasonal heart remap,
    /// `Prefix(prefix)`, and the starter-tool TurnToAir in the cursor cell.
    #[test]
    fn c5133_cursor_starter_tool_turn_to_air_and_drop_spawn_rules() {
        use crate::ui::char_creation::NewPlayerDraft;
        let mediumcore = || {
            let mut app = flow_app(None, vec![], vec![]);
            let mut draft = NewPlayerDraft::new();
            draft.difficulty = 1; // whole-carry walk
            app.session_draft = Some(draft);
            app.coins = 0;
            app
        };
        // Starter tool on the cursor: TurnToAir, no drop, then re-granted in 0.
        let mut app = mediumcore();
        app.mouse_item = crate::item::ItemSlot {
            kind: 3507,
            name: crate::registry::name(3507),
            count: 1,
            prefix: 0,
        };
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        assert!(app.items.is_empty(), "starter tool on the cursor is not dropped");
        assert_eq!(app.mouse_item.count, 0, "the cursor slot aired");
        assert_eq!(app.inventory[0].kind, 3507, "re-granted in slot 0");
        // Live hitbox centre (`Player.width/height`, `Item.cs:41843`) and a
        // non-prefixable kind (`Item.Prefix` returns before any roll → 0).
        let mut app = mediumcore();
        let mut p = crate::player::Player::spawn(&app.world);
        p.width = 14.0;
        p.height = 14.0;
        app.player = Some(p);
        app.inventory[6] = crate::item::ItemSlot {
            kind: 2,
            name: crate::registry::name(2),
            count: 5,
            prefix: 37,
        };
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        let dirt = app.items.iter().find(|d| d.kind == 2).expect("dirt dropped");
        assert_eq!(dirt.pos.x, 107.0 - crate::item::SIZE * 0.5, "live width/2 centre");
        assert_eq!(dirt.pos.y, 107.0 - crate::item::SIZE * 0.5, "live height/2 centre");
        assert_eq!(dirt.prefix, 0);
        // Seasonal remap: `Item.NewItem` remaps Heart 58 in a Halloween world.
        let mut app = mediumcore();
        app.world.halloween = true;
        app.world.xmas = false;
        app.inventory[4] = crate::item::ItemSlot {
            kind: 58,
            name: crate::registry::name(58),
            count: 1,
            prefix: 0,
        };
        on_player_death(&mut app, 100.0, 100.0, "Tester was slain...");
        assert_eq!(app.items[0].kind, 1734, "Halloween heart remaps to 1734");
    }

    /// c5145 — the host's remote `118`→`KillMe` drops
    /// (`MessageBuffer.cs:3993-4005`): `DropItems`/`DropCoins`/`DropTombstone`
    /// read the peer's `PlayerNet.inventory` slots (`PlayerItemSlotID` ids).
    #[test]
    fn c5145_host_remote_death_drops_from_peer_inventory() {
        use crate::net::NetItem;
        let item = |kind: i16, stack: i16| NetItem {
            kind,
            stack,
            prefix: 0,
            favorited: false,
            blocked: false,
        };
        // Softcore (difficulty 0): gems-only; half the coin stack drops.
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        let mut inv = std::collections::HashMap::new();
        inv.insert(1, item(1524, 1)); // Large Diamond — a gem
        inv.insert(2, item(2, 5)); // dirt — kept on softcore
        inv.insert(50, item(71, 10)); // copper coin row
        let coins_owned = remote_drop_items(&mut app, 100.0, 100.0, 20.0, 42.0, &inv, 0);
        assert_eq!(coins_owned, 10, "Utils.CoinsCount reads the peer slots");
        let dropped = remote_drop_coins(&mut app, 100.0, 100.0, 20.0, 42.0, &inv, 0, false);
        assert_eq!(dropped, 5, "classic keeps half of the 10 copper");
        let drops: Vec<(u16, u32)> = app.items.iter().map(|d| (d.kind, d.count)).collect();
        assert_eq!(drops, vec![(1524, 1), (71, 5)], "gem then the halved coin");
        // PvP books 0 and draws/spawns no coin drop (`:39308-39311`).
        assert_eq!(
            remote_drop_coins(&mut app, 100.0, 100.0, 20.0, 42.0, &inv, 0, true),
            0
        );
        assert_eq!(app.items.len(), 2);
        // Mediumcore (difficulty 1): whole carry incl. armour; starter tools
        // are TurnToAir (no drop).
        let mut app = flow_app(None, vec![], vec![]);
        let mut inv = std::collections::HashMap::new();
        inv.insert(3, item(3507, 1)); // Copper Shortsword — starter tool
        inv.insert(4, item(2, 5));
        inv.insert(59, item(1, 1)); // armour slot (`ARMOR_0`)
        remote_drop_items(&mut app, 100.0, 100.0, 20.0, 42.0, &inv, 1);
        let kinds: Vec<u16> = app.items.iter().map(|d| d.kind).collect();
        assert!(kinds.contains(&2) && kinds.contains(&1), "dirt + armor drop");
        assert!(!kinds.contains(&3507), "starter tool is not dropped");
        // The host tombstone spawns for the remote subject: `ai[0]` = the dead
        // peer's slot (`whoAmI`), epitaph = death text + date.
        remote_drop_tombstone(&mut app, 100.0, 100.0, 20.0, 42.0, 0, "peer was slain...", 0, 3);
        let stone = app
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && (p.kind == 43 || (201..=205).contains(&p.kind)))
            .expect("remote gravestone spawned");
        assert_eq!(stone.ai[0], 3.0);
        assert!(stone.misc_text.starts_with("peer was slain...\n"));
    }

    /// C0236 (AUDIT-5): on an observing client a remote mediumcore/hardcore
    /// `118` still runs `DropItems(false)`'s starter `Prefix(-1)` rolls
    /// (`Player.cs:55079-55084`) on the global stream before the KillMe tail;
    /// `TryDroppingSingleItem` suppresses only the spawn (`:55094`).
    #[test]
    fn a5_c0236_client_remote_killme_replays_starter_prefix_rolls() {
        let mut app = flow_app(None, vec![], vec![]);
        app.net_dispatch_mode = Some(1); // Main.netMode == 1
        app.remote_players.insert(
            7,
            crate::net::PlayerNet {
                id: 7,
                name: "peer".into(),
                x: 100.0,
                y: 100.0,
                difficulty: 1,
                ..Default::default()
            },
        );
        app.world.seeds = tr_core::seeds::SeedFlags::from(0);
        let tail = RemoteKillTail {
            x: 100.0,
            y: 100.0,
            width: 20,
            height: 42,
            vx: 0.0,
            vy: 0.0,
            facing: 1,
            grav_dir: 1.0,
            stoned: false,
            frost: false,
            bone: false,
            hit_dir: 0,
            mount_type: None,
            name: "peer".into(),
        };
        *app.rngs.global() = UnifiedRandom::new(777);
        kill_me_remote_tail(&mut app, &tail, true);
        let mut expect = UnifiedRandom::new(777);
        for kind in [3507u16, 3509, 3506] {
            let _ = crate::prefix::roll_prefix(kind, -1, &mut expect);
        }
        killme_post_drop_draws(&mut expect);
        assert_eq!(
            *app.rngs.global(),
            expect,
            "starter Prefix(-1) rolls precede velocity/dust on the client"
        );
        assert!(app.items.is_empty(), "the client still spawns no drops");
    }

    /// C0236 (AUDIT-5): on a softcore/journey peer's client death, a surviving
    /// cursor stack (`inventory[58]` non-gem) still runs `GetItem(
    /// ReturnItemFromSlot)` after `GetDeathText` (`Player.cs:39318-39325`) and
    /// draws the pickup-sound pitch on the global stream per accepted fill.
    #[test]
    fn a5_c0236_client_remote_killme_replays_cursor_return_rng() {
        use crate::net::NetItem;
        let mut app = flow_app(None, vec![], vec![]);
        app.net_dispatch_mode = Some(1); // Main.netMode == 1
        let mut inv = std::collections::HashMap::new();
        inv.insert(
            58i16,
            NetItem {
                kind: 2,
                stack: 1,
                prefix: 0,
                favorited: false,
                blocked: false,
            },
        );
        app.remote_players.insert(
            7,
            crate::net::PlayerNet {
                id: 7,
                name: "peer".into(),
                x: 100.0,
                y: 100.0,
                difficulty: 0,
                inventory: inv,
                ..Default::default()
            },
        );
        app.world.seeds = tr_core::seeds::SeedFlags::from(0);
        *app.rngs.global() = UnifiedRandom::new(888);
        let reason = crate::net::PlayerDeathReason {
            source_custom_reason: Some("Custom".into()),
            ..Default::default()
        };
        let _ = death_text_wire_for_peer(&mut app, "peer", &reason);
        let mut expect = UnifiedRandom::new(888);
        // Custom literal draws no variant; the peer's empty carry gives one
        // empty-slot fill → one Grab pitch draw (`Player.cs:39949` -> `:725`).
        let _ = crate::sound::legacy_family_pitch(crate::sound::Family::Grab, &mut |lo, hi| {
            expect.next_range(lo, hi)
        });
        assert_eq!(
            *app.rngs.global(),
            expect,
            "cursor return pickup chime drew on the global stream"
        );
    }
}

