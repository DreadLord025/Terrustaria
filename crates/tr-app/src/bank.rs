//! The player-bounded banks — `Player.bank/bank2/bank3/bank4`
//! (`Player.cs:1580-1591`, `Chest.CreateBank(-2..-5)`, 40 slots each). The
//! banks are plain `Chest` objects in vanilla (`bankChest = true`,
//! `Chest.cs:191-199`), never in `Main.chest`, always unlocked
//! (`IsLockedOrInUse` → false, `Chest.cs:178-189`). The port keeps them as
//! slot arrays on the `Player`, resolved from `Player.chest`'s
//! -2..-5 index space (`Player.cs:33492-33502`).

use crate::item::{ItemSlot, EMPTY_SLOT};

/// `Chest.CreateBank`'s `maxItems = 40` (`Chest.cs:196`).
pub(crate) const BANK_SLOTS: usize = 40;

/// `Player.chest`'s bank index space (`Player.cs:33492-33502`): the port's
/// `Player.chest` carries the same -1 (closed) / -2..-5 (banks) values.
pub(crate) const CHEST_CLOSED: i32 = -1;

/// One bank's slot array (`Chest.item[]`'s port).
pub(crate) type BankStore = [ItemSlot; BANK_SLOTS];

/// The bank's slots for the open `chest` index; `None` for -1 and the world
/// indices (the world chests are M3-CHEST-UI's).
pub(crate) fn bank_for_chest(chest: i32) -> Option<usize> {
    match chest {
        -5..=-2 => Some((-chest - 2) as usize),
        _ => None,
    }
}

/// `Player.CanVoidVaultAccept` (`Player.cs:39425-39436`): the quest items
/// (`item.questItem`, the generated table carries the flag) and kind 3822
/// (`ItemID.DD2EnergyCrystal`) refuse.
pub(crate) fn can_void_vault_accept(kind: u16) -> bool {
    if crate::registry::get(kind).is_some_and(|d| d.quest_item) {
        return false;
    }
    kind != 3822
}

/// `Player.GetItem_VoidVault` (`Player.cs:39402-39423`): fill the occupied
/// stackable slots first, then the empty ones; returns whether the whole
/// stack fit. The merge rule is `Item.CanStack` (same kind AND same prefix —
/// the port's `slot_for_pickup` shape, applied to the vault's 40 slots).
/// Every accepted slot chimes `IsACoin ? 38 : 7` BEFORE the fill
/// (`GetItem_FillIntoOccupiedSlot_VoidBag` `:39444`,
/// `GetItem_FillEmptyInventorySlot_VoidBag` `:39534`) — one case-7/38 draw
/// per slot, in slot order (S1-P-i43, the Lead's faithful-cue decision;
/// the callers pass their emission stream — the click handlers the bare
/// `Main.rand` stand-in, the GrabItems pickup the `UpdatePlayers` stream).
/// `is_coin` is the LOOTED item's `IsACoin` (the C# reads `newItem`, not the
/// slot). The empty fill's `DoCoins(i)` (`GetItem_FillEmptyInventorySlot_
/// VoidBag`, `Player.cs:39932-39935`) reads `this.inventory[i]` — the PLAYER
/// inventory slot at the same index `i`, not the vault array; `carry` is that
/// player carry view (`carry_slots_mut`, C# index order), so the quirk is
/// reproduced on the player's slot `i`.
pub(crate) fn void_vault_take(
    vault: &mut BankStore,
    kind: u16,
    prefix: u16,
    count: u32,
    max_stack: u32,
    is_coin: bool,
    carry: Option<&mut [&mut ItemSlot]>,
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
    favorites: Option<&mut Vec<usize>>,
) -> u32 {
    void_vault_take_checked(
        vault, kind, prefix, count, max_stack, is_coin, carry, audio, rng, favorites, None,
    )
    .1
}

/// [`void_vault_take`] that reports each accepted slot's portion through
/// `on_fill(moved)` — one `ItemPickupToVoidContainer` popup per vault slot
/// (`GetItem_FillIntoOccupiedSlot_VoidBag` `Player.cs:39842`/`:39854`,
/// `GetItem_FillEmptyInventorySlot_VoidBag` `:39930`; A08-0243).
#[allow(clippy::too_many_arguments)]
pub(crate) fn void_vault_take_each(
    vault: &mut BankStore,
    kind: u16,
    prefix: u16,
    count: u32,
    max_stack: u32,
    is_coin: bool,
    carry: Option<&mut [&mut ItemSlot]>,
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
    favorites: Option<&mut Vec<usize>>,
    on_fill: &mut dyn FnMut(u32),
) -> u32 {
    void_vault_take_checked(
        vault, kind, prefix, count, max_stack, is_coin, carry, audio, rng, favorites, Some(on_fill),
    )
    .1
}

/// [`void_vault_take`] with the accept flag separate from the moved count
/// (`GetItem_VoidVault`'s bool, `Player.cs:39791-39812`): `(true, count)`
/// when a vault slot accepted the whole remainder (including a zero-count
/// phantom merged into a matching partial slot or parked in an empty slot),
/// `(false, moved)` when the vault refused (full / no matching slot), so a
/// refused phantom stays in the container instead of being cleared.
#[allow(clippy::too_many_arguments)]
fn void_vault_take_checked(
    vault: &mut BankStore,
    kind: u16,
    prefix: u16,
    count: u32,
    max_stack: u32,
    is_coin: bool,
    mut carry: Option<&mut [&mut ItemSlot]>,
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
    mut favorites: Option<&mut Vec<usize>>,
    mut on_fill: Option<&mut dyn FnMut(u32)>,
) -> (bool, u32) {
    let mut left = count;
    // The occupied stackable slots first (`GetItem_FillIntoOccupiedSlot_VoidBag`,
    // `Player.cs:39828-39860`). The gate is the TYPE (`inv[i].type > 0`,
    // `:39830`) and `stack < maxStack`, not the count — a zero-count phantom
    // (`type > 0, stack == 0`) is occupied, passes `stack < maxStack`, merges
    // 0 and returns true (`:39836-39846`) with its chime.
    for slot in vault.iter_mut() {
        if slot.kind > 0
            && slot.kind == kind
            && slot.prefix == prefix
            && slot.count < max_stack
        {
            audio.play_pickup_sound(is_coin, rng); // `:39834`
            let add = left.min(max_stack - slot.count);
            slot.count += add;
            left -= add;
            // Each accepted occupied slot gets its own popup with the moved
            // portion (`:39842` whole fit, `:39854` partial; A08-0243).
            if let Some(cb) = on_fill.as_deref_mut() {
                cb(add);
            }
            if left == 0 {
                // Whole fit (`:39836-39846` returns true); the empty pass
                // never runs.
                return (true, count);
            }
        }
    }
    // Then the empty slots (`GetItem_FillEmptyInventorySlot_VoidBag`,
    // `Player.cs:39916-39939`): the gate is `inv[i].type != 0` returns false
    // (`:39918`) — kind, not count, so a phantom of another kind is NOT
    // overwritten. One empty slot takes the WHOLE remainder
    // (`inv[i] = returnItem`, `:39926`) and returns — never a capped
    // multi-slot split (S1-P-i43 fix: the old port spread the surplus across
    // empty slots with one chime total).
    for (j, slot) in vault.iter_mut().enumerate() {
        if slot.kind == 0 {
            audio.play_pickup_sound(is_coin, rng); // `:39534`
            *slot = ItemSlot {
                kind,
                name: crate::registry::name(kind),
                count: left,
                prefix,
            };
            // The empty slot's popup is sized `newItem.stack` = the remaining
            // stack (`:39930`; A08-0243).
            if let Some(cb) = on_fill.as_deref_mut() {
                cb(left);
            }
            // `GetItem_FillEmptyInventorySlot_VoidBag` (`Player.cs:39932-39935`):
            // `if (!settings.NoCoinMerge) DoCoins(i);` — `DoCoins` reads
            // `this.inventory[i]`, the PLAYER's slot at the vault index
            // (a vanilla quirk; the occupied fill has no DoCoins).
            if let Some(slots) = carry.as_deref_mut() {
                crate::item::do_coins_fav(slots, j, favorites.as_mut().map(|f| &mut **f));
            }
            return (true, count);
        }
    }
    if left == 0 {
        // A zero-count phantom that matched no occupied slot and found no
        // empty slot: the vault refuses (`return false`, `:39811`).
        return (false, 0);
    }
    (false, count - left)
}

// --- The transfer buttons (`UI/ChestUI.cs`, M3-STORE-2) ---------------------

/// The coin types (`ItemID.CopperCoin..PlatinumCoin`).
const COIN_TYPES: [u16; 4] = [71, 72, 73, 74];

/// `Item.CanStack` (`Item.cs:49865-49871`): two slots stack only when the
/// type AND the prefix match — the merge gate shared by every transfer
/// (the world-chest paths call it from `chest.rs`/`clicks.rs` too).
pub(crate) fn can_stack(a: &ItemSlot, b: &ItemSlot) -> bool {
    a.kind == b.kind && a.prefix == b.prefix
}

/// `ChestUI.LootAll` (:393-473): the container drains into the player. The
/// coins route into the coin rows (`Player.GetItem`'s isACoin arm,
/// `Player.cs:39330` — the occupied coin slots first, then the empty);
/// everything else rides the pickup stack (hotbar first, then the rows).
/// The overflow STAYS in the container (`GetItem` returns the un-moved
/// remainder) — unless `vault` is `Some`, the world-chest variant's
/// `CanGoIntoVoidVault` delta (`LootAllFromChest`, `GetItemSettings.cs:55-56`;
/// banks ride the default `LootAllFromBank`, :55, and pass `None`): the
/// overflow then fills the void vault as `GetItem`'s per-item last resort
/// (`Player.cs:39395-39398`) via the landed `void_vault_take`.
#[cfg(test)]
pub(crate) fn loot_all(
    container: &mut [ItemSlot],
    inventory: &mut [ItemSlot; crate::item::INV],
    coins: &mut [ItemSlot; 4],
    ammo: &mut [ItemSlot; 4],
    vault: Option<&mut BankStore>,
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
) {
    loot_all_with_favorites(
        container,
        inventory,
        coins,
        ammo,
        vault,
        &|_: usize| false,
        audio,
        rng,
        &mut Vec::new(),
    );
}

/// The container drain with the favorite gate: `is_favorite` reads the
/// player's positional favorite set in the C# `Player.inventory` index space,
/// so `GetItem_FillIntoOccupiedSlot` (`Player.cs:39875-39878`) → the
/// destination-slot `CanItemSlotAcceptPickup` (`:39609-39624`: `theSlot.
/// favorited && theSlot.OnlyNeedOneInInventory()` returns false, `:39615-
/// 39618`) refuses a favorited one-per-inventory partial stack. The plain
/// [`loot_all`] wrapper passes no favorites (`|_| false`) and remains for the
/// tests; the production LootAll handlers pass the player's favorite
/// predicate to [`loot_all_with_favorites`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn loot_all_with_favorites(
    container: &mut [ItemSlot],
    inventory: &mut [ItemSlot; crate::item::INV],
    coins: &mut [ItemSlot; 4],
    ammo: &mut [ItemSlot; 4],
    mut vault: Option<&mut BankStore>,
    is_favorite: &dyn Fn(usize) -> bool,
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
    // `App.favorite_slots` (C# inventory index order): `do_coins_fav` drops
    // every slot `DoCoins` converts or airs (c5778, `Item.cs:41237`).
    favorites: &mut Vec<usize>,
) {
    // `Player.GetItem`'s fill helpers, shared by every pass below. The
    // occupied merge (`GetItem_FillIntoOccupiedSlot`, `Player.cs:39485-39524`)
    // returns whether the WHOLE remainder fit (the C# `return true` at
    // `:39507`); a partial fill leaves the surplus in `item` and the walk
    // continues. The chime is `IsACoin ? 38 : 7` (`:39491`), one case-7/38
    // draw per accepted slot (S1-P-i43 — the Lead's faithful-cue decision).
    // `favorited` is the DESTINATION slot's flag: `CanItemSlotAcceptPickup`
    // refuses a favorited `OnlyNeedOneInInventory` slot (`:39615-39618`).
    fn merge_into(
        s: &mut ItemSlot,
        item: &mut ItemSlot,
        is_coin: bool,
        favorited: bool,
        audio: &mut crate::audio::Audio,
        rng: &mut tr_core::UnifiedRandom,
    ) -> bool {
        let max = crate::registry::max_stack(item.kind);
        // `Player.cs:39877` gates on the DESTINATION's `type > 0` (not its
        // count): a zero-count phantom destination merges by type+prefix.
        if s.kind > 0
            && s.count < max
            && !(favorited && only_need_one_in_inventory(s.kind))
            && can_stack(s, item)
        {
            audio.play_pickup_sound(is_coin, rng); // `:39491`
            if item.count + s.count <= max {
                s.count += item.count;
                // `:39507`'s `return true` — GetItem answers a fresh `new
                // Item()`, i.e. the remainder is gone; the port marks it by
                // clearing the slot (kind 0 = "consumed", distinct from a
                // zero-count phantom that is still an item).
                *item = EMPTY_SLOT;
                return true;
            }
            let num = max - s.count;
            item.count -= num;
            s.count = max;
        }
        false
    }
    // The empty fill (`GetItem_FillEmptyInventorySlot`, `:39551-39578`): one
    // empty slot takes the whole remainder, chime `:39559`.
    fn fill_empty(
        s: &mut ItemSlot,
        item: &mut ItemSlot,
        is_coin: bool,
        audio: &mut crate::audio::Audio,
        rng: &mut tr_core::UnifiedRandom,
    ) -> bool {
        // `GetItem_FillEmptyInventorySlot` gates on the DESTINATION's `type !=
        // 0` (`:39943`), not on a stack — a zero-count phantom destination is
        // occupied, and a zero-count phantom source is still an item.
        if s.kind == 0 && item.kind > 0 {
            audio.play_pickup_sound(is_coin, rng); // `:39559`
            *s = *item;
            *item = EMPTY_SLOT;
            true
        } else {
            false
        }
    }
    for slot in container.iter_mut() {
        // `ChestUI.cs:398` — the C# walks every `type > 0` slot, with no
        // stack gate: a zero-count phantom (`type > 0, stack == 0`, which a
        // loaded `.plr`/chest can hold) rides `GetItem` like any other item
        // (S1 audit a09-CH10-2).
        if slot.kind == 0 {
            continue;
        }
        let mut item = std::mem::replace(slot, EMPTY_SLOT);
        let is_coin = COIN_TYPES.contains(&item.kind);
        // `Player.GetItem` (`Player.cs:39330-39400`), the C# pass order:
        // the FillAmmo pre-pass (`:39345-39352`), the occupied walk
        // (`:39353-39364`, coins start at pInv 50 via `num2 = -4`), the
        // hotbar-first usable empty arm (`:39365-39374`), the reverse empty
        // walk (`:39387-39394`, coins scan pInv 53..0), then the void vault
        // (`:39395-39398`). S1-P-i43: the coin arm rides the SAME GetItem
        // shape as `quick_transfer_from_slot`.
        // The FillAmmo pre-pass (`:39264-39327`): ammo kinds merge into the
        // occupied ammo rows first (`FitsAmmoSlot`, `Item.cs:1369-1376` —
        // the canonical `item::fits_ammo_slot` seam, the notAmmo family
        // 27/71-74/169/370/408/1246/353 only fits 353), then an empty row
        // claims the remainder (`CanFillEmptyAmmoSlot`, `:39305-39325`).
        if crate::item::fits_ammo_slot(item.kind) {
            // `FillAmmo`'s occupied arm (`Player.cs:39653-39693`): the gate
            // is `inventory[i].type <= 0 || stack >= maxStack || !CanStack`
            // (`:39657`) — a zero-count phantom source still merges by type
            // (sound, adds 0, consumed). No favorite guard (`false`).
            for a in ammo.iter_mut() {
                if item.kind == 0 {
                    break;
                }
                if merge_into(a, &mut item, false, false, audio, rng) {
                    break;
                }
            }
            if item.kind == 0 {
                continue;
            }
            // `FillAmmo`'s empty-ammo arm (`Player.cs:39694-39715`): a kind
            // that `CanFillEmptyAmmoSlot`s claims the first empty ammo row
            // (`inventory[j].type == 0`, `:39698`) WHOLE
            // (`inventory[j] = newItem`) before any grid pass, with its own
            // case-7 chime (`:39710`). A phantom of another kind is NOT an
            // empty row.
            if crate::item::can_fill_empty_ammo_slot(item.kind) {
                if let Some(a) = ammo.iter_mut().find(|s| s.kind == 0) {
                    audio.play_pickup_sound(false, rng); // `:39710`
                    *a = item;
                    item.count = 0;
                    continue;
                }
            }
            // `GetItem` (`Player.cs:39737-39740`): after `FillAmmo`, `if
            // (item.type == 0 || item.stack == 0) return new Item();` — a
            // zero-stack remainder (nothing accepted the phantom) is consumed
            // here, never walked through the grid passes.
            if item.count == 0 {
                continue;
            }
        }
        // The occupied walk: coins merge into the coin rows (pInv 50-53)
        // first, then the grid 0-49; non-coins walk the grid only.
        // S1-P-i50 — the coin fills carry `DoCoins(i)` IMMEDIATELY after
        // every accepted fill (`Player.cs:39503` full-fit / `:39519`
        // cap-fill): a conversion merges-and-airs a coin row the later
        // empty pass then refills, so the deferred sweep changed slot
        // placement. The conversion is RNG-free — the cue order is
        // unchanged (S1-P-i43's per-slot chime stays at `:39491`).
        if is_coin {
            let coin_cap = crate::registry::max_stack(item.kind);
            let mut slots = crate::item::carry_slots_mut(inventory, coins, None);
            let n = slots.len(); // INV + COINS = 54
            // C# i = -4..50 → port indices 50..54 then 0..50.
            for i in (crate::item::INV..n).chain(0..crate::item::INV) {
                if item.kind == 0 {
                    break;
                }
                let s = &mut slots[i];
                // `GetItem_FillIntoOccupiedSlot` (`Player.cs:39875-39914`) is
                // the same function for the coin rows (`num3 = 54 + i`,
                // `:39744-39748`): the gate is `type > 0`, not count.
                if s.kind > 0
                    && s.count < coin_cap
                    && !(is_favorite(i) && only_need_one_in_inventory(s.kind))
                    && can_stack(s, &item)
                {
                    audio.play_pickup_sound(true, rng); // `:39491`
                    if item.count + s.count <= coin_cap {
                        s.count += item.count;
                        item = EMPTY_SLOT; // `:39503`'s `return true`
                        crate::item::do_coins_fav(&mut slots, i, Some(&mut *favorites)); // `:39893`
                        break;
                    }
                    let num = coin_cap - s.count;
                    item.count -= num;
                    s.count = coin_cap;
                    crate::item::do_coins_fav(&mut slots, i, Some(&mut *favorites)); // `:39909`
                }
            }
        }
        // The item is "still there" while its kind is set: a consumed
        // remainder is cleared to EMPTY_SLOT above, a zero-count phantom
        // (kind > 0, count == 0) is still an item the C# keeps walking.
        if item.kind > 0 && !is_coin {
            for (i, s) in inventory.iter_mut().enumerate() {
                if merge_into(s, &mut item, false, is_favorite(i), audio, rng) {
                    break;
                }
            }
        }
        // The hotbar-first empty arm for usable non-coin kinds
        // (`!isACoin && useStyle != 0`, `:39365-39374`).
        if item.kind > 0 && !is_coin && crate::item::use_style(item.kind) != 0 {
            for s in inventory[..crate::item::HOTBAR].iter_mut() {
                if fill_empty(s, &mut item, false, audio, rng) {
                    break;
                }
            }
        }
        // The reverse empty walk (`:39387-39394`): coins scan the coin rows
        // descending first (`num = 54`), then the grid 49..0; non-coins the
        // grid only. (The favorited forward arm `:39375-39384` is unreachable
        // — chest/bank items cannot be favorited, `can_favorite_at`.)
        // S1-P-i50 — every coin empty fill carries `DoCoins(i)` immediately
        // (`Player.cs:39569`), the conversion RNG-free.
        if item.kind > 0 && is_coin {
            let mut slots = crate::item::carry_slots_mut(inventory, coins, None);
            let n = slots.len(); // INV + COINS = 54
            // C# i = 53..0 descending — one pass covers coin rows then grid.
            for i in (0..n).rev() {
                if item.kind == 0 {
                    break;
                }
                if slots[i].kind == 0 {
                    audio.play_pickup_sound(true, rng); // `:39559`
                    *slots[i] = item;
                    item = EMPTY_SLOT;
                    crate::item::do_coins_fav(&mut slots, i, Some(&mut *favorites)); // `:39959`
                }
            }
        }
        if item.kind > 0 {
            for s in inventory.iter_mut().rev() {
                if fill_empty(s, &mut item, is_coin, audio, rng) {
                    break;
                }
            }
        }
        // The void vault (`:39395-39398`): `CanGoIntoVoidVault &&
        // IsVoidVaultEnabled && CanVoidVaultAccept` — the caller passes the
        // vault only when enabled; `CanVoidVaultAccept` gates the kinds
        // (`:39425-39433`). The fills chime per accepted slot inside the
        // helper (`:39834`/`:39924`, S1-P-i43). The gate is the KIND, not the
        // count (`Player.cs:39784` calls `GetItem_VoidVault` for any stack):
        // a zero-count phantom is merged into a matching partial vault slot
        // or parked in an empty slot and consumed, and stays in the container
        // only when the vault refuses it.
        if item.kind > 0 {
            if let Some(vault) = vault.as_deref_mut() {
                if can_void_vault_accept(item.kind) {
                    let mut carry = crate::item::carry_slots_mut(inventory, coins, None);
                    let (accepted, taken) = void_vault_take_checked(
                        vault,
                        item.kind,
                        item.prefix,
                        item.count,
                        crate::registry::max_stack(item.kind),
                        is_coin,
                        Some(&mut carry),
                        audio,
                        rng,
                        Some(&mut *favorites),
                        None,
                    );
                    if accepted {
                        item = EMPTY_SLOT; // the whole stack went into the vault
                    } else {
                        item.count -= taken;
                    }
                }
            }
        }
        // The remainder rides back home (`:400-414`'s returned item). A
        // zero-count phantom that nothing accepted stays in the container
        // too — the C# returns `item` unchanged, so the slot keeps it.
        if item.kind > 0 {
            *slot = item;
        }
    }
}

/// `ChestUI.MoveCoins` (:997-1207): the container's coin stacks and the
/// player's (un-favorited) coin stacks consolidate into the container — the
/// denomination carry `>= 100 -> next tier` included. The pull only runs
/// when the CONTAINER held a coin stack (`flag2`, :1044 —
/// `if (!flag2) return 0L;` :1048-1051 makes a coin-less container a total
/// no-op). The container refill is the C#'s three ordered stages: each
/// coin-origin slot gets ITS OWN tier back (`array2`, :1090-1114), the
/// remaining coin-origin slots take the largest tier (:1115-1147), then the
/// free slots drain the rest largest-first (:1148-1175). The overflow
/// returns platinum-first into the exact pInv slots the pull emptied
/// (`list`, :1176-1196).
pub(crate) fn move_coins(
    container: &mut [ItemSlot],
    inventory: &mut [ItemSlot; crate::item::INV],
    coins: &mut [ItemSlot; 4],
    ammo: &mut [ItemSlot; 4],
    is_favorite: &dyn Fn(usize) -> bool,
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
) {
    // The vanilla consolidates INTO the container (`MoveCoins(pInv, cInv)`,
    // :1002-1207): pass 1 sucks the container's coin stacks into the
    // tallies (:1011-1046) and sets `flag2` only then (:1044), pass 2 pulls
    // the player's un-favorited coin stacks — the whole 0..58 range, the
    // grid rows included (:1052-1080's `j != 58` skip); the carry rolls
    // 100-per-tier (:1082-1089); the three container refill stages
    // (:1090-1175); the pulled pInv slots get the leftovers back
    // (:1176-1196). The chime (`:1197-1200`) is `if (flag) PlaySound(7)` —
    // `flag` sets when a player coin stack is pulled (:1075) and clears
    // when overflow returns (:1189); one case-7 draw (S1-P-i43, the Lead's
    // faithful-cue decision).
    let chest_len = container.len();
    // `array2` (:1009-1013): the denomination each container slot held, -1
    // for empty/non-coin, so a coin-origin slot can be refilled with ITS
    // OWN tier before the largest-first passes.
    let mut denom: Vec<i8> = vec![-1; chest_len];
    // `list2` (:1007): the drained container slots the refill walks.
    let mut free_slots: Vec<usize> = Vec::new();
    // `list` (:1006): the exact pInv slots the pull emptied.
    let mut pulled: Vec<usize> = Vec::new();
    let mut tallies = [0u64; 4];
    let mut container_had_coins = false; // `:1044`'s `flag2`
    let mut pulled_player_coins = false; // `:1075`'s `flag`
    for i in 0..chest_len {
        if container[i].count == 0 || container[i].kind == 0 {
            container[i] = EMPTY_SLOT; // `:1014-1018`
            free_slots.push(i);
            continue;
        }
        if let Some(d) = COIN_TYPES.iter().position(|t| *t == container[i].kind) {
            tallies[d] += container[i].count as u64;
            denom[i] = d as i8; // `:1021-1038`
            free_slots.push(i); // `:1042`
            container[i] = EMPTY_SLOT;
            container_had_coins = true;
        }
    }
    // `ChestUI.cs:1048-1051` — `if (!flag2) return 0L;`: a coin-less
    // container is a total no-op, the player's coins stay put.
    if !container_had_coins {
        return;
    }
    let coin_cap = |d: usize| crate::registry::max_stack(COIN_TYPES[d]);
    let coin_slot = |d: usize, count: u32| ItemSlot {
        kind: COIN_TYPES[d],
        name: crate::registry::name(COIN_TYPES[d]),
        count,
        prefix: 0,
    };
    for i in 0..50 {
        if inventory[i].count > 0 && !is_favorite(i) {
            if let Some(d) = COIN_TYPES
                .iter()
                .position(|t| *t == inventory[i].kind)
            {
                tallies[d] += inventory[i].count as u64;
                inventory[i] = EMPTY_SLOT;
                pulled.push(i); // `:1077`
                pulled_player_coins = true; // `:1075`
            }
        }
    }
    // The coin rows are pInv 50-53 (`ChestUI.cs:1052-1054` reads each coin
    // item's own flag) — the grid-index space (0-49) must not alias them.
    for i in 0..4 {
        if coins[i].count > 0 && !is_favorite(50 + i) {
            if let Some(d) = COIN_TYPES.iter().position(|t| *t == coins[i].kind) {
                tallies[d] += coins[i].count as u64;
                coins[i] = EMPTY_SLOT;
                pulled.push(50 + i); // `:1077` — the pInv coin-row index
                pulled_player_coins = true; // `:1075`
            }
        }
    }
    // The AMMO rows are pInv 54-57: the C# single scan (`:1048-1050` skips
    // only the trash slot 58) covers them too, so a coin parked in an ammo
    // row by a loaded save is pulled and returned to that exact index.
    for i in 0..4 {
        if ammo[i].count > 0 && !is_favorite(54 + i) {
            if let Some(d) = COIN_TYPES.iter().position(|t| *t == ammo[i].kind) {
                tallies[d] += ammo[i].count as u64;
                ammo[i] = EMPTY_SLOT;
                pulled.push(54 + i); // `:1077` — the pInv ammo-row index
                pulled_player_coins = true; // `:1075`
            }
        }
    }
    // The carry (:1082-1089): 100 of a tier rolls into the next.
    for k in 0..3 {
        tallies[k + 1] += tallies[k] / 100;
        tallies[k] %= 100;
    }
    // Stage A (`:1090-1114`): a slot that held a coin gets ITS OWN tier back
    // in the same index (capped at the tier's maxStack); it then leaves
    // `list2` regardless (`:1113`).
    for l in 0..chest_len {
        if denom[l] < 0 || container[l].kind != 0 {
            continue; // `:1092`
        }
        let d = denom[l] as usize;
        if tallies[d] > 0 {
            let put = tallies[d].min(coin_cap(d) as u64) as u32;
            container[l] = coin_slot(d, put); // `:1100-1106`
            tallies[d] -= put as u64;
            denom[l] = -1; // `:1107`
        }
        free_slots.retain(|&x| x != l); // `:1113`
    }
    // Stage B (`:1115-1147`): a still-empty coin-origin slot takes the
    // largest tier that still has coins — one stack per slot.
    for m in 0..chest_len {
        if denom[m] < 0 || container[m].kind != 0 {
            continue; // `:1117`
        }
        let mut d: i32 = 3;
        while d >= 0 {
            let di = d as usize;
            if tallies[di] > 0 {
                let put = tallies[di].min(coin_cap(di) as u64) as u32;
                container[m] = coin_slot(di, put); // `:1127-1133`
                tallies[di] -= put as u64;
                denom[m] = -1; // `:1134`
                break;
            }
            if tallies[di] == 0 {
                d -= 1; // `:1137-1140`
            }
        }
        free_slots.retain(|&x| x != m); // `:1146`
    }
    // Stage C (`:1148-1175`): each remaining free slot drains one stack,
    // largest tier first; the slot is consumed either way (`:1174`).
    while !free_slots.is_empty() {
        let idx = free_slots[0];
        let mut d: i32 = 3;
        while d >= 0 {
            let di = d as usize;
            if tallies[di] > 0 {
                let put = tallies[di].min(coin_cap(di) as u64) as u32;
                container[idx] = coin_slot(di, put); // `:1156-1162`
                tallies[di] -= put as u64;
                break;
            }
            if tallies[di] == 0 {
                d -= 1; // `:1165-1168`
            }
        }
        free_slots.remove(0);
    }
    // The overflow tail (`:1176-1196`): platinum-first into the exact pInv
    // slots the pull drained.
    let mut d: i32 = 3;
    while d >= 0 {
        let Some(&idx) = pulled.first() else {
            break; // `:1177` — `list.Count > 0`
        };
        let di = d as usize;
        if tallies[di] > 0 {
            let put = tallies[di].min(coin_cap(di) as u64) as u32;
            {
                let mut slots = crate::item::carry_slots_mut(inventory, coins, Some(ammo));
                if let Some(slot) = slots.get_mut(idx) {
                    **slot = coin_slot(di, put); // `:1182-1187`
                }
            }
            tallies[di] -= put as u64;
            pulled_player_coins = false; // `:1189` — overflow returned
            pulled.remove(0); // `:1190`
        }
        if tallies[di] == 0 {
            d -= 1; // `:1192-1195`
        }
    }
    if pulled_player_coins {
        audio.play_pickup_sound(false, rng); // `:1197-1200`
    }
}

/// `ChestUI.DepositAll` (:540-659) after MoveCoins: the storage rows scan
/// 49..=10 descending (the hotbar stays), the favorited rows stay; the
/// stack-merge phase (maxStack > 1, type+prefix equality, :516-524) then the
/// empty-slot phase (the first free slot per source, :579-655). The merge
/// chime (`:490`/`:525`) and the empty-placement chime (`:587`/`:605`/`:619`/
/// `:633`/`:647`) are `PlaySound(7)` — one case-7 pitch draw each (S1-P-i43,
/// the Lead's faithful-cue decision).
pub(crate) fn deposit_all(
    container: &mut [ItemSlot],
    inventory: &mut [ItemSlot; crate::item::INV],
    is_favorite: &dyn Fn(usize) -> bool,
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
) {
    for num in (10..50).rev() {
        if inventory[num].count == 0 || inventory[num].kind == 0 || is_favorite(num) {
            continue;
        }
        let max = crate::registry::max_stack(inventory[num].kind);
        if max > 1 {
            // The merge phase (:567-578).
            for cs in container.iter_mut() {
                if inventory[num].count == 0 {
                    break;
                }
                if cs.count < max && can_stack(cs, &inventory[num]) {
                    let moved = inventory[num].count.min(max - cs.count);
                    cs.count += moved;
                    inventory[num].count -= moved;
                    audio.play_pickup_sound(false, rng); // `:490`/`:525`
                    if inventory[num].count == 0 {
                        // `SetDefaults(0)` + break (`:522-525` local, `:487-494` world).
                        inventory[num] = EMPTY_SLOT;
                        break;
                    }
                }
            }
        }
        if inventory[num].count > 0 {
            // The empty-slot phase (:579-655): the first free slot.
            if let Some(free) = container.iter().position(|sl| sl.count == 0) {
                audio.play_pickup_sound(false, rng); // `:587` et al.
                container[free] = std::mem::replace(&mut inventory[num], EMPTY_SLOT);
            }
        }
    }
}

/// `ChestUI.QuickStack` (:661-825) after its MoveCoins gate: the container's
/// non-coin stacks are the merge targets (the coin exclusion 71-74 rides the
/// TARGET side, :703-714), the source scan = the storage rows 10..50 (+ the
/// coin rows when a bank is open, :715-725), the same-type filter (:726-732),
/// the CanStack merge (:733-760) and the empty-slot phase (:772-812 — for
/// each empty container slot the first queued source moves whole into it and
/// every subsequent CanStack source stacks into it until maxStack). The
/// MoveCoins pre-pass is the DISPATCH layer's (M3-CHEST-INT decision): the
/// C# runs it for the bank kinds only (:670-685 — the world chest gets
/// none), so the bank call site does `move_coins` + `quick_stack` and the
/// world call site calls this alone.
pub(crate) fn quick_stack(
    container: &mut [ItemSlot],
    inventory: &mut [ItemSlot; crate::item::INV],
    coins: &mut [ItemSlot; 4],
    is_favorite: &dyn Fn(usize) -> bool,
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
) {
    // The bank arm walks the coin rows too (`num = 54`, `:717-720`).
    quick_stack_with(container, inventory, coins, true, is_favorite, audio, rng);
}

/// [`quick_stack`] with the C# `num` choice explicit: a world chest passes
/// `include_coin_rows = false` (its source walk stops at pInv 49), a bank
/// passes `true` (`ChestUI.QuickStack` `:711-722`, `+4` for `player.chest <= -2`).
pub(crate) fn quick_stack_with(
    container: &mut [ItemSlot],
    inventory: &mut [ItemSlot; crate::item::INV],
    coins: &mut [ItemSlot; 4],
    include_coin_rows: bool,
    is_favorite: &dyn Fn(usize) -> bool,
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
) {
    // The targets: the container's non-coin occupied stacks.
    let mut types: Vec<u16> = Vec::new();
    for cs in container.iter() {
        if cs.count > 0 && cs.kind > 0 && !COIN_TYPES.contains(&cs.kind) {
            types.push(cs.kind);
        }
    }
    // The merge phase (`ChestUI.cs:733-760`): TARGET-outer (the container's
    // non-coin occupied stacks, `list2`) × SOURCE-inner (the player's
    // same-type un-favorited rows, `dictionary` — storage rows 10..50 then
    // the coin rows 50..53 for a bank, `:715-725`). The C# breaks the source
    // walk when the target is FULL (`num5 == 0`, `:742-745`); the chime is
    // `PlaySound(7)` per accepted merge (`:750`), one case-7 draw each
    // (S1-P-i43, the Lead's faithful-cue decision). The source favorite gate
    // (`:728`) covers the coin rows too.
    // The source queue (`dictionary`, `:726-732`): pInv 10..50 (the grid
    // storage rows) then 50..54 (the coin rows) — `num = 50`, `+4` for a bank
    // (`player.chest <= -2`, `:717-720`). The caller selects the walk through
    // `include_coin_rows`: the C# walks `num2..num` with `num = 50` for a world
    // chest and 54 for a bank (`:711-722`), so the world-chest call site passes
    // `false` (audit a09-B02-2: a save-loaded NON-coin on pInv 50..53 — the
    // `.plr` loader fills 50..53 verbatim — must not be Quick-Stacked into a
    // world chest). The dictionary has NO stack gate (`ChestUI.cs:722-728`:
    // `if (list.Contains(array[j].type) && !array[j].favorited)
    // dictionary.Add(j, array[j].type);` — a zero-count phantom source still
    // enters it, asks for a chime, adds 0 and clears itself in the merge
    // phase, `:746-752`). The C# PRUNES the drained ones after the merge
    // phase (`list4`, `:757-767`) and the empty phase re-checks `stack == 0`
    // per source (`:774`).
    let mut sources: Vec<usize> = (10..50)
        .chain(if include_coin_rows { 50..54 } else { 50..50 })
        .filter(|&j| {
            let sl = if j < 50 { &inventory[j] } else { &coins[j - 50] };
            types.contains(&sl.kind) && !is_favorite(j)
        })
        .collect();
    for k in 0..container.len() {
        // `list2`'s members: the non-coin occupied container stacks (`:705`).
        if container[k].count == 0 || container[k].kind == 0 || COIN_TYPES.contains(&container[k].kind)
        {
            continue;
        }
        for &j in &sources {
            let src = if j < 50 { &mut inventory[j] } else { &mut coins[j - 50] };
            if !can_stack(src, &container[k]) {
                continue; // `:738`
            }
            let cap = crate::registry::max_stack(container[k].kind);
            let room = cap.saturating_sub(container[k].count);
            if room == 0 {
                break; // `:742-745` — the target is full
            }
            // `:746-752` — `moved` may be 0 for a zero-count phantom: the
            // cue still plays, 0 is added, and the source resets to air
            // (`SetDefaults(0)` when `stack == 0`); the `room == 0` break
            // above stays before the chime (`:738-741`).
            let moved = src.count.min(room);
            audio.play_pickup_sound(false, rng); // `:750`
            container[k].count += moved;
            src.count -= moved;
            if src.count == 0 {
                *src = EMPTY_SLOT; // `:753-755`
            }
        }
    }
    // `list4` (`:761-770`): the drained sources leave the queue BEFORE the
    // empty phase (S1-P-i43: the explicit prune mirrors the C# list surgery;
    // the per-source `stack == 0` re-check below is `:778`'s own — together
    // they keep a drained source out of the `flag` first-placement).
    sources.retain(|&j| {
        let sl = if j < 50 { &inventory[j] } else { &coins[j - 50] };
        sl.count > 0
    });
    // The empty-slot phase (:772-812): for each initially-empty container
    // slot in order (`list3`), the first queued source moves WHOLE into it
    // (:783-788) and every subsequent CanStack source stacks into it until
    // maxStack (:789-808) — all the same-type leftovers consolidate into the
    // chest. A source skipped for its prefix stays queued for the next empty
    // slot (`flag` resets per slot, :775). The chime is `PlaySound(7)` per
    // placement (`:782`), before the first/stacked branch. The sources ride
    // the PRUNED `dictionary` as ONE queue in pInv order (the grid rows then
    // the coin rows — the dictionary's insertion order; S1-P-i43 collapsed
    // the old two separate walks into the C#'s single `foreach`, behaviour
    // preserved: a coin-row source can be an empty slot's first placement
    // when the grid drained).
    for free in 0..container.len() {
        if container[free].kind != 0 && container[free].count != 0 {
            continue; // `list3`'s members — the initially-empty slots
        }
        let mut first = true; // `:775`'s `flag`
        for &j in &sources {
            let src = if j < 50 { &mut inventory[j] } else { &mut coins[j - 50] };
            if src.count == 0 {
                continue; // `:778` — drained inside this phase
            }
            if !first && !can_stack(src, &container[free]) {
                continue; // `:778` — after the first placement, same type+prefix only
            }
            audio.play_pickup_sound(false, rng); // `:782`
            if first {
                // `:781-783` — `item[num6] = array[item5.Key];
                // array[item5.Key] = new Item();`: the copy overwrites the
                // container slot (a zero-count phantom there is DISCARDED)
                // and the source slot resets to air — never a swap.
                container[free] = *src;
                *src = EMPTY_SLOT;
                first = false;
            } else {
                // `:789-808` — the capped stack into the slot.
                let cap = crate::registry::max_stack(container[free].kind)
                    .saturating_sub(container[free].count);
                if cap == 0 {
                    break; // `:793-795` — the slot is full
                }
                let moved = src.count.min(cap);
                container[free].count += moved;
                src.count -= moved;
                if src.count == 0 {
                    *src = EMPTY_SLOT;
                }
            }
        }
    }
}

/// `Item.OnlyNeedOneInInventory` (`Item.cs:1176-1192`): the canonical port
/// (the override table `ItemID.cs:1387-1445` plus `!consumable &&
/// (useStyle != 0 || CanBeEquipped())`, hook and pet arms included) lives in
/// `item.rs` ([`crate::item::only_need_one_in_inventory`]); this wrapper
/// keeps the `bank::` path the Restock demand gate (`ChestUI.cs:908`) and
/// `app::journey_clicks` already read.
pub(crate) fn only_need_one_in_inventory(kind: u16) -> bool {
    crate::item::only_need_one_in_inventory(kind)
}

/// `ChestUI.Restock` (:871-995): the container -> the player. The demand =
/// the player's stackable types, walked pInv 57..=0 (:899-917 — the ammo
/// rows 54-57 included, the coin rows 50-53 and coin types 71-74 excluded
/// throughout); the supply = the container's UNPREFIXED stacks of demanded
/// types (:919-924's `prefix != 0` + `hashSet.Contains` gate, which governs
/// the whole loop); the capped fill (:925-965) and the ammo-into-empty
/// bonus (:966-989 — a demanded ammo stack that did NOT fully empty into
/// the partials swaps into the first free empty slot). Returns whether
/// anything moved (the single PlaySound(7), :991-994).
pub(crate) fn restock(
    container: &mut [ItemSlot],
    inventory: &mut [ItemSlot; crate::item::INV],
    ammo: &mut [ItemSlot; 4],
    is_favorite: &dyn Fn(usize) -> bool,
    audio: &mut crate::audio::Audio,
    rng: &mut tr_core::UnifiedRandom,
) -> bool {
    let mut moved_any = false;
    let mut demand_types: Vec<u16> = Vec::new();
    // The row references ride the C#'s pInv index space: grid 0-49, ammo
    // 54-57 (`ChestUI.cs:899`'s single `inventory` walk maps onto the
    // port's split arrays).
    let mut partial: Vec<usize> = Vec::new();
    let mut empty_slots: Vec<usize> = Vec::new();
    // `ChestUI.cs:899-917` — the demand walk 57..=0: coin types are
    // excluded throughout (:902's type gate — they register neither demand
    // nor free slots), empty slots join `list2`, stackable types join
    // `hashSet` and partials join `list`. The demand gate (:908) is
    // `maxStack > 1 && (!favorited || !OnlyNeedOneInInventory())` — a
    // favorited one-needed row (a summon staff, an accessory) registers no
    // demand (S1-P-i43). The `favorited` half is the port's slot-POSITIONAL
    // `is_favorite(p_inv)` (the `ItemSlot` carries no favorite field yet —
    // KNOWN DEVIATION, audit a09-T13-2: the C# reads the Item's own flag,
    // `Item.cs:140`, so the model needs `ItemSlot.favorited` hydrated from
    // the `.plr` per-slot booleans and moved by every swap).
    let mut scan_row = |sl: &ItemSlot,
                        p_inv: usize,
                        demand_types: &mut Vec<u16>,
                        partial: &mut Vec<usize>,
                        empty_slots: &mut Vec<usize>| {
        if COIN_TYPES.contains(&sl.kind) {
            return; // `:902` — `(type < 71 || type > 74)`
        }
        if sl.count == 0 || sl.kind == 0 {
            empty_slots.push(p_inv); // `:904-907`'s `list2`
        } else if crate::registry::max_stack(sl.kind) > 1
            && (!is_favorite(p_inv) || !only_need_one_in_inventory(sl.kind))
        {
            demand_types.push(sl.kind); // `:910`'s `hashSet`
            if sl.count < crate::registry::max_stack(sl.kind) {
                partial.push(p_inv); // `:911-914`'s `list`
            }
        }
    };
    for i in (0..4).rev() {
        scan_row(
            &ammo[i],
            54 + i,
            &mut demand_types,
            &mut partial,
            &mut empty_slots,
        );
    }
    for i in (0..50).rev() {
        scan_row(
            &inventory[i],
            i,
            &mut demand_types,
            &mut partial,
            &mut empty_slots,
        );
    }
    // The supply scan (:919-924): the `hashSet.Contains` gate governs the
    // whole loop — unprefixed demanded types only.
    for i in 0..container.len() {
        let cap_kind = container[i].kind;
        if container[i].count == 0 || container[i].prefix != 0 || !demand_types.contains(&cap_kind)
        {
            continue;
        }
        // The partial fill (:925-965): the capped fill into the demand-side
        // partials; `emptied` is the C#'s `flag2` (:955-958). The C# removes
        // a partial from `list` once it FILLS to maxStack (`:946-954`'s
        // `list.RemoveAt(j); j--`) — S1-P-i43 mirrors that with an index walk.
        let mut emptied = false;
        let mut j = 0;
        while j < partial.len() {
            let p = partial[j];
            // `ItemSlot.PickItemMovementAction` (:934, `ItemSlot.cs:1484-
            // 1516`): context 0 (grid) always accepts; context 2 (the ammo
            // rows, `num2 >= 50`) accepts only `FitsAmmoSlot` kinds — a
            // non-ammo supply never pours into an ammo-row partial
            // (S1-P-i43).
            if p >= 54 && !crate::item::fits_ammo_slot(container[i].kind) {
                j += 1;
                continue;
            }
            let target = if p >= 54 {
                &mut ammo[p - 54]
            } else {
                &mut inventory[p]
            };
            if !can_stack(target, &container[i]) {
                j += 1;
                continue;
            }
            let cap = crate::registry::max_stack(target.kind).saturating_sub(target.count);
            let moved = container[i].count.min(cap);
            target.count += moved;
            container[i].count -= moved;
            moved_any = moved_any || moved > 0;
            let target_full = target.count == crate::registry::max_stack(target.kind);
            if container[i].count == 0 {
                container[i] = EMPTY_SLOT;
                emptied = true;
                if target_full {
                    partial.remove(j); // `:952-953` — the filled partial leaves
                }
                break;
            }
            if target_full {
                partial.remove(j); // `:952-953` — `RemoveAt(j); j--` (no advance)
            } else {
                j += 1;
            }
        }
        // The ammo-into-empty bonus (:966-989): a demanded ammo stack that
        // did NOT fully empty into the partials, with an empty slot left,
        // swaps into the first ACCEPTING empty slot (:970-988 — the
        // `PickItemMovementAction` gate skips a context-2 ammo row for a
        // non-`FitsAmmoSlot` kind without consuming it; `list2.RemoveAt(k)`
        // consumes the accepted one, and the filled slot joins the
        // demand-side partials, :984-985, so later stacks can pour into it).
        if emptied || empty_slots.is_empty() {
            continue;
        }
        let is_ammo_item = crate::registry::get(container[i].kind).is_some_and(|d| d.ammo != 0);
        if !is_ammo_item {
            continue;
        }
        let Some(k) = empty_slots
            .iter()
            .position(|&e| e < 54 || crate::item::fits_ammo_slot(container[i].kind))
        else {
            continue;
        };
        let e = empty_slots.remove(k);
        if e >= 54 {
            std::mem::swap(&mut ammo[e - 54], &mut container[i]);
        } else {
            std::mem::swap(&mut inventory[e], &mut container[i]);
        }
        moved_any = true;
        partial.push(e);
    }
    // The single chime (`:991-994`): `if (flag) PlaySound(7)` — one case-7
    // draw when anything moved (S1-P-i43, the Lead's faithful-cue decision).
    if moved_any {
        audio.play_pickup_sound(false, rng);
    }
    moved_any
}

#[cfg(test)]
mod tests {
    use super::*;
    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            name: "",
            count,
            prefix: 0,
        }
    }

    /// The headless audio + a fixed-seed bare stream for the transfer cues
    /// (S1-P-i43 — the Lead's faithful-cue decision: every `PlaySound(7/38)`
    /// consumes a case-7/38 draw). `Audio::new(None)` has no output device but
    /// keeps `sound_volume` 1.0, so the unpositioned gate passes and the draw
    /// is spent exactly as in production.
    fn cue_rig() -> (crate::audio::Audio, tr_core::UnifiedRandom) {
        (crate::audio::Audio::new(None), tr_core::UnifiedRandom::new(0))
    }

    #[test]
    fn loot_all_drains_into_the_player_and_routes_the_coins() {
        // `ChestUI.LootAll` (:389-469): the container drains; the coins ride
        // `GetItem`'s coin rows, the stacks ride the pickup; the overflow
        // stays in the container.
        let mut container = [
            slot(9, 5),      // the wood stack -> the pickup
            slot(71, 50),    // the copper coins -> the coin rows
            slot(1, 1),      // the pickaxe (stack 1) -> the pickup
            ItemSlot { kind: 0, name: "", count: 0, prefix: 0 },
        ];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let mut coins = [slot(71, 10), slot(0, 0), slot(0, 0), slot(0, 0)];
        let mut ammo = empty_vault_ammo();
        let (mut audio, mut rng) = cue_rig();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(coins[0].count, 60, "the coins merged into row 0");
        assert!(inventory.iter().any(|sl| sl.kind == 9 && sl.count == 5));
        assert!(inventory.iter().any(|sl| sl.kind == 1 && sl.count == 1));
        assert!(container[0].count == 0 && container[1].count == 0);
    }

    #[test]
    fn loot_all_merges_to_the_cap_and_keeps_the_overflow() {
        // `GetItem`'s returned item (:400-414): the stack merges to
        // `maxStack` (9999 for the 1.4.5 common items); a FULL same-kind
        // stack leaves the remainder in the slot.
        let mut container = [slot(9, 500)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[40] = slot(9, 9499); // cap - 500: the whole stack fits
        let mut coins = [slot(0, 0), slot(0, 0), slot(0, 0), slot(0, 0)];
        let mut ammo = empty_vault_ammo();
        let (mut audio, mut rng) = cue_rig();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(inventory[40].count, 9999, "the merge filled to the cap");
        assert_eq!(container[0].count, 0);
        // The true overflow: every slot occupied — the full wood stack
        // refuses the merge and no empty slot exists, so the remainder
        // stays in the chest.
        let mut container = [slot(9, 500)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| slot(3, 9999));
        inventory[40] = slot(9, 9999);
        let mut coins = [slot(0, 0), slot(0, 0), slot(0, 0), slot(0, 0)];
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(inventory[40].count, 9999);
        assert_eq!(container[0].count, 500, "no pickup slot accepted it");
    }

    /// `GetItem_FillIntoOccupiedSlot` (`Player.cs:39875-39878`) gates the
    /// occupied merge on `CanItemSlotAcceptPickup` (`:39609-39624`): a
    /// favorited `OnlyNeedOneInInventory` destination refuses the merge, so
    /// the looted stack stays in the container when no empty slot exists.
    #[test]
    fn loot_all_with_favorites_refuses_a_favorited_one_per_inventory_partial() {
        // The Large Amethyst (1522) is `OnlyNeedOneInInventory` (the override
        // list) and stacks to 9999, so a partial stack would normally soak up
        // the looted copy.
        let mut container = [slot(1522, 10)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| slot(2, 9999)); // full: no empty slot
        inventory[40] = slot(1522, 5);
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = empty_vault_ammo();
        let (mut audio, mut rng) = cue_rig();
        // Favorited slot 40: the merge is refused, the loot stays in the chest.
        loot_all_with_favorites(
            &mut container,
            &mut inventory,
            &mut coins,
            &mut ammo,
            None,
            &|i: usize| i == 40,
            &mut audio,
            &mut rng,
            &mut Vec::new(),
        );
        assert_eq!(inventory[40].count, 5, "the favorited partial refused the merge");
        assert_eq!(container[0].count, 10, "the loot stays in the container");
        // Unfavorited: the same partial merges (`:39619-39622`).
        let mut container = [slot(1522, 10)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| slot(2, 9999));
        inventory[40] = slot(1522, 5);
        loot_all_with_favorites(
            &mut container,
            &mut inventory,
            &mut coins,
            &mut ammo,
            None,
            &|_: usize| false,
            &mut audio,
            &mut rng,
            &mut Vec::new(),
        );
        assert_eq!(inventory[40].count, 15, "unfavorited the partial merges");
        assert_eq!(container[0].count, 0, "the chest drained");
        // A favorited CONSUMABLE stack still merges: the guard is only for
        // `OnlyNeedOneInInventory` kinds (`:39615`).
        let mut container = [slot(9, 10)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| slot(2, 9999));
        inventory[40] = slot(9, 5);
        loot_all_with_favorites(
            &mut container,
            &mut inventory,
            &mut coins,
            &mut ammo,
            None,
            &|i: usize| i == 40,
            &mut audio,
            &mut rng,
            &mut Vec::new(),
        );
        assert_eq!(inventory[40].count, 15, "a favorited consumable merges");
        assert_eq!(container[0].count, 0, "the chest drained");
    }

    #[test]
    fn loot_all_routes_the_overflow_into_the_void_vault_when_allowed() {
        // `Player.cs:39784` — `GetItem`'s `CanGoIntoVoidVault`
        // (`GetItemSettings.cs:55-56`) makes the vault `GetItem`'s per-item
        // last resort: the inventory passes fail, the overflow fills the
        // vault (occupied stackable slots then empty ones), the coins still
        // ride the coin rows first. The bank variant (`LootAllFromBank`,
        // :55) passes `None` and keeps the overflow in the chest.
        let mut container = [slot(9, 5), slot(71, 50), slot(3, 500)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        for s in inventory.iter_mut() {
            *s = slot(3, 9999); // stone everywhere: nothing else fits
        }
        let mut coins = [slot(0, 0), slot(0, 0), slot(0, 0), slot(0, 0)];
        let mut vault = empty_vault();
        let mut ammo = empty_vault_ammo();
        let (mut audio, mut rng) = cue_rig();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, Some(&mut vault), &mut audio, &mut rng);
        // S1-P-i50 retry: the empty coin rows fill DESCENDING (row 53 first,
        // `GetItem`'s `num = 54` reverse scan, `Player.cs:39776-39783`).
        assert_eq!(coins[3].count, 50, "the empty coin fill is DESCENDING (pInv 53, `:39776`)");
        assert_eq!(coins[0].count, 0, "row 0 stays empty");
        assert_eq!(container[0].count, 0, "the vault took the whole wood stack");
        assert_eq!(container[2].count, 0, "the vault took the whole stone stack");
        assert_eq!(vault[0].kind, 9);
        assert_eq!(vault[0].count, 5);
        assert_eq!(vault[1].kind, 3);
        assert_eq!(vault[1].count, 500);
        // Without the vault (`LootAllFromBank`, `GetItemSettings.cs:55`):
        // the overflow stays in the chest.
        let mut container = [slot(9, 5)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        for s in inventory.iter_mut() {
            *s = slot(3, 9999);
        }
        let mut coins = [slot(0, 0), slot(0, 0), slot(0, 0), slot(0, 0)];
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(container[0].count, 5, "the overflow stays put");
        // A kind the vault refuses (`CanVoidVaultAccept`, `Player.cs:
        // 39814-39826` — the DD2 Energy Crystal kind 3822) stays too.
        let mut container = [slot(3822, 5)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        for s in inventory.iter_mut() {
            *s = slot(3, 9999);
        }
        let mut coins = [slot(0, 0), slot(0, 0), slot(0, 0), slot(0, 0)];
        let mut vault = empty_vault();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, Some(&mut vault), &mut audio, &mut rng);
        assert_eq!(container[0].count, 5, "CanVoidVaultAccept refused");
        assert_eq!(vault[0].count, 0);
    }

    /// S1 audit a09-CH10-2 — `ChestUI.LootAll`'s slot gate is
    /// `if (chest.item[i].type > 0)` (`ChestUI.cs:398`), with no stack test:
    /// a `type > 0, stack == 0` phantom (a slot a loaded save can hold) still
    /// rides `GetItem`, and the reverse empty walk
    /// (`GetItem_FillEmptyInventorySlot`'s `type != 0` destination gate,
    /// `Player.cs:39943`) parks the zero stack in the player's LAST free slot.
    /// The container slot then drains (`return new Item()`, `:39780`).
    #[test]
    fn loot_all_walks_a_zero_count_phantom_slot() {
        let mut container = [slot(3822, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| EMPTY_SLOT);
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = empty_vault_ammo();
        let (mut audio, mut rng) = cue_rig();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(inventory[49].kind, 3822, "the phantom parked in the last free slot");
        assert_eq!(inventory[49].count, 0, "a phantom stays zero-count");
        assert_eq!(container[0].kind, 0, "the container slot drained");
    }

    /// S1-P-i50 (retry) — `Player.GetItem`'s isACoin empty-fill order
    /// (`Player.cs:39776-39783`, the `num = 54` reverse scan): with every
    /// coin row EMPTY the stack lands in row 53 (the LAST row), not row 50;
    /// and when all four coin rows are FULL the coins overflow into the grid
    /// (the empty grid 49-0 descending), never back into the container while
    /// a grid slot is free. The pre-retry port filled row 0 first and had no
    /// grid passes — the C# walks `i = num - 1 .. 0` over 0..54.
    #[test]
    fn s1_p_i50_loot_all_fills_the_coin_rows_descending_and_overflows_to_the_grid() {
        // All rows empty: row 53 takes the stack.
        let mut container = [slot(71, 50)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let mut coins = [slot(0, 0), slot(0, 0), slot(0, 0), slot(0, 0)];
        let mut ammo = empty_vault_ammo();
        let (mut audio, mut rng) = cue_rig();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(coins[3].count, 50, "the empty fill is DESCENDING (row 53)");
        assert_eq!(coins[0].count, 0, "row 50 stays empty");
        assert_eq!(container[0].count, 0);
        // All four coin rows full: the overflow rides the grid's LAST slot.
        let mut container = [slot(71, 50)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let mut coins = [slot(71, 100), slot(71, 100), slot(71, 100), slot(71, 100)];
        let (mut audio, mut rng) = cue_rig();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(inventory[49].kind, 71, "the grid overflow takes slot 49");
        assert_eq!(inventory[49].count, 50);
        assert_eq!(container[0].count, 0, "nothing stays while a grid slot is free");
        // The occupied grid merge precedes the empty fills (`:39742-39753`):
        // a partial grid copper soaks the drop before any empty row is used.
        let mut container = [slot(71, 50)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[12] = slot(71, 60);
        let mut coins = [slot(0, 0), slot(0, 0), slot(0, 0), slot(0, 0)];
        let (mut audio, mut rng) = cue_rig();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        // 60 + 50 = 110 → the occupied merge caps at 100, DoCoins converts
        // the row to 1 silver (the merge arm `:39901-39910`, DoCoins `:39909`), the 10
        // remainder rides the empty coin row 53.
        assert_eq!(inventory[12].kind, 72, "the 100-copper row converted");
        assert_eq!(inventory[12].count, 1);
        assert_eq!(coins[3].count, 10, "the remainder rides row 53");
        assert_eq!(container[0].count, 0);
    }

    #[test]
    fn deposit_all_merges_then_parks_the_rest() {
        // `ChestUI.DepositAll` (:536-655): the rows scan 49..=10 (the hotbar
        // stays), the merge phase then the first free slot; the favorited
        // rows stay.
        let mut container = [slot(9, 500), slot(3, 100), slot(0, 0), slot(0, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[0] = slot(9, 50); // the hotbar: untouched
        inventory[20] = slot(9, 200); // merges 500 -> 700
        inventory[21] = slot(3, 999); // merges 100 -> 1099, nothing left
        inventory[22] = slot(41, 1); // a non-merge kind -> the first free slot
        let fav = |_: usize| false;
        let (mut audio, mut rng) = cue_rig();
        deposit_all(&mut container, &mut inventory, &fav, &mut audio, &mut rng);
        assert_eq!(container[0].count, 700);
        assert_eq!(container[1].count, 1099, "the 9999 cap takes the whole 999");
        assert!(container.iter().any(|sl| sl.kind == 41), "the leftover parked in the free slot");
        // `:522-525` / `:487-494`: a fully merged source is `SetDefaults(0)` —
        // EMPTY_SLOT (air), not a zero-count phantom of its old kind.
        assert_eq!(inventory[20], EMPTY_SLOT, "fully merged row resets to air");
        assert_eq!(inventory[21], EMPTY_SLOT, "fully merged row resets to air");
        assert_eq!(inventory[0].count, 50, "the hotbar untouched");
    }

    #[test]
    fn quick_stack_matches_types_and_excludes_coins_on_the_container_side() {
        // `ChestUI.QuickStack` (:657-821) after the M3-CHEST-INT hoist: the
        // container's non-coin stacks are the targets; the coins never match
        // (the exclusion is container-side, :703-714); NO MoveCoins runs
        // here — the pre-pass is the dispatch layer's (the C# bank arm
        // :670-685 vs the world chest :687+; the dispatch-level bank
        // regression rides the clicks.rs tests).
        let mut container = [slot(9, 100), slot(71, 30), slot(0, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[20] = slot(9, 150); // merges into the wood target
        inventory[21] = slot(71, 200); // a grid coin stack: no target, stays
        let mut coins = [slot(71, 5), slot(0, 0), slot(0, 0), slot(0, 0)];
        let fav = |_: usize| false;
        let (mut audio, mut rng) = cue_rig();
        quick_stack(&mut container, &mut inventory, &mut coins, &fav, &mut audio, &mut rng);
        assert_eq!(container[0].count, 250, "the wood merged");
        assert_eq!(container[1].count, 30, "the chest's coin stack is not a target");
        assert_eq!(inventory[20].count, 0);
        assert_eq!(inventory[21].count, 200, "no MoveCoins ran (the dispatch owns it)");
        assert_eq!(coins[0].count, 5, "the coin rows untouched");
    }

    #[test]
    fn quick_stack_consolidates_every_same_type_leftover_into_the_free_slots() {
        // `ChestUI.cs:768-808` — the empty-slot phase: for each empty
        // container slot the first queued source moves WHOLE into it
        // (:779-783) and every subsequent CanStack source stacks into it
        // until maxStack (:785-802) — all the same-type leftovers
        // consolidate into the chest. A different-prefix source skips the
        // filled slot and takes the next one whole (`flag` resets per slot,
        // :771; CanStack's prefix gate, :774).
        let mut container = [slot(9, 9000), slot(0, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[20] = slot(9, 9999); // full: pours 999, keeps 9000
        inventory[21] = slot(9, 500);
        let mut coins = [slot(0, 0), slot(0, 0), slot(0, 0), slot(0, 0)];
        let fav = |_: usize| false;
        let (mut audio, mut rng) = cue_rig();
        quick_stack(&mut container, &mut inventory, &mut coins, &fav, &mut audio, &mut rng);
        assert_eq!(container[0].count, 9999, "the merge filled the partial");
        assert_eq!(container[1].kind, 9);
        assert_eq!(
            container[1].count, 9500,
            "the whole 9000 moved in and the 500 stacked after it"
        );
        assert_eq!(inventory[20].count, 0);
        assert_eq!(inventory[21].count, 0, "no same-type leftover stays behind");
        // The prefix gate: a different-prefix source skips the filled slot
        // (:774) and takes the next empty slot whole (:779-783).
        let mut container = [slot(9, 10), slot(0, 0), slot(0, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[20] = slot(9, 9999); // pours 9989, keeps 10
        inventory[21] = ItemSlot { kind: 9, name: "", count: 50, prefix: 3 };
        let mut coins = [slot(0, 0), slot(0, 0), slot(0, 0), slot(0, 0)];
        let fav = |_: usize| false;
        quick_stack(&mut container, &mut inventory, &mut coins, &fav, &mut audio, &mut rng);
        assert_eq!(container[0].count, 9999);
        assert_eq!(container[1].count, 10, "the unprefixed remainder moved whole");
        assert_eq!(
            container[2],
            ItemSlot { kind: 9, name: "", count: 50, prefix: 3 },
            "the prefixed stack took the next slot whole — never blended"
        );
        assert_eq!(inventory[20].count, 0);
        assert_eq!(inventory[21].count, 0);
    }

    #[test]
    fn move_coins_is_a_noop_when_the_container_holds_no_coins() {
        // `ChestUI.cs:1044`/`:1048-1051` — `flag2` is set only when the
        // CONTAINER held a coin stack and `if (!flag2) return 0L;` follows:
        // a coin-less container never pulls the player's coins.
        let mut container = [slot(9, 100), slot(0, 0), slot(0, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[20] = slot(71, 200); // a grid coin stack
        let mut coins = [slot(71, 60), slot(0, 0), slot(0, 0), slot(0, 0)];
        let mut ammo = empty_vault_ammo();
        let fav = |_: usize| false;
        let (mut audio, mut rng) = cue_rig();
        move_coins(&mut container, &mut inventory, &mut coins, &mut ammo, &fav, &mut audio, &mut rng);
        assert_eq!(container[0].count, 100, "the container untouched");
        assert_eq!(inventory[20].count, 200, "the grid coins stay put");
        assert_eq!(coins[0].count, 60, "the coin rows stay put");
    }

    #[test]
    fn move_coins_pulls_the_player_coins_and_checks_the_pinv_favorite_space() {
        // `ChestUI.cs:1052-1081` — with a coin in the container the pull
        // runs; the favorited check reads each coin item's own flag over the
        // pInv indices — the coin rows are pInv 50-53 (:1050), so a GRID
        // favorite (hotbar slot 0) must not alias onto coin row 0.
        let mut container = [slot(71, 10)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[0] = slot(71, 20); // the hotbar slot 0: favorited
        inventory[20] = slot(71, 30);
        let mut coins = [slot(71, 5), slot(0, 0), slot(0, 0), slot(0, 0)];
        let mut ammo = empty_vault_ammo();
        let fav = |i: usize| i == 0; // favorite_slots = [0] — a grid index
        let (mut audio, mut rng) = cue_rig();
        move_coins(&mut container, &mut inventory, &mut coins, &mut ammo, &fav, &mut audio, &mut rng);
        // The favorited grid stack stays (:1050's own-flag check); the
        // unfavored grid stack and the coin row pull (10 + 30 + 5 = 45 — no
        // carry at 45).
        assert_eq!(inventory[0].count, 20, "the favorited grid stack stays");
        assert_eq!(inventory[20].count, 0);
        assert_eq!(coins[0].count, 0, "coin row 0 pulled — pInv 50, not grid 0");
        assert_eq!(container[0].kind, 71);
        assert_eq!(container[0].count, 45, "the tallies consolidated into the container");
    }

    /// AUDIT 4 (c4081/c4082/c4084) — `ChestUI.MoveCoins` scans the whole
    /// `pInv` 0..57 skipping only the trash slot 58 (`ChestUI.cs:1048-1050`),
    /// so a coin stack in the ammo rows 54-57 is pulled, and overflow is
    /// returned to that exact ammo index (`:1176-1196`).
    #[test]
    fn move_coins_pulls_and_returns_coins_in_the_ammo_rows() {
        // Pull from pInv 54-57 (ammo row 1 = pInv 55).
        let mut container = [slot(71, 10)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = empty_vault_ammo();
        ammo[1] = slot(71, 5);
        let fav = |_: usize| false;
        let (mut audio, mut rng) = cue_rig();
        move_coins(&mut container, &mut inventory, &mut coins, &mut ammo, &fav, &mut audio, &mut rng);
        assert_eq!(ammo[1], EMPTY_SLOT, "the ammo-row coin was pulled");
        assert_eq!(container[0].count, 15, "10 + 5 consolidated into the container");
        // Overflow returns to the exact ammo index the pull drained (pInv 56).
        let mut container = [slot(72, 1)];
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = empty_vault_ammo();
        ammo[2] = slot(71, 1);
        let (mut audio, mut rng) = cue_rig();
        move_coins(&mut container, &mut inventory, &mut coins, &mut ammo, &fav, &mut audio, &mut rng);
        assert_eq!(container[0].kind, 72);
        assert_eq!(container[0].count, 1, "the silver-origin slot keeps its tier");
        assert_eq!(ammo[2].kind, 71, "copper overflow returned to pInv 56");
        assert_eq!(ammo[2].count, 1, "the overflow stack count");
    }

    #[test]
    fn restock_fills_from_unprefixed_supply_only() {
        // `ChestUI.Restock` (:867-991): the container -> the player; the
        // supply must be UNPREFIXED demanded types (:917-920 — the
        // `hashSet.Contains` gate governs the whole loop, the ammo bonus
        // included); the capped fill.
        let mut ammo: [ItemSlot; 4] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let (mut audio, mut rng) = cue_rig();
        let mut container = [
            slot(40, 30), // the arrows: demanded (partial in inv)
            slot(40, 10),
            slot(40, 20),
        ];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[20] = ItemSlot { kind: 40, name: "", count: 50, prefix: 0 }; // partial
        inventory[21] = slot(43, 5); // the demand type
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|_: usize| false, &mut audio, &mut rng);
        assert!(moved);
        assert_eq!(inventory[20].count, 110, "the 9999 cap takes all 60");
        assert!(container[0].count == 0 && container[1].count == 0 && container[2].count == 0);
        // The prefixed supply is refused everywhere (:917-920's gate — the
        // ammo bonus rides the same gated scan, so a prefixed stack never
        // moves via restock).
        let mut container = [ItemSlot { kind: 40, name: "", count: 5, prefix: 2 }];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[21] = slot(43, 5);
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|_: usize| false, &mut audio, &mut rng);
        assert!(!moved, "the prefixed stack is not a restock source");
        assert_eq!(container[0].count, 5);
        // The UNPREFIXED undemanded ammo stack: :921's gate skips it before
        // the :966-989 bonus can see it — nothing moves.
        let mut container = [slot(40, 5)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[21] = slot(43, 5);
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|_: usize| false, &mut audio, &mut rng);
        assert!(!moved, "an undemanded stack is not a restock source");
        assert_eq!(container[0].count, 5, "the chest stack never moved");
        assert!(inventory.iter().all(|sl| sl.kind != 40), "the inventory untouched");
    }

    #[test]
    fn restock_excludes_coin_types_from_the_demand() {
        // `ChestUI.cs:898` — coin types (71-74) register neither demand nor
        // free slots: chest coins never "restock" into a grid coin partial
        // (vanilla moves nothing here).
        let mut ammo: [ItemSlot; 4] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let (mut audio, mut rng) = cue_rig();
        let mut container = [slot(71, 100)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[20] = slot(71, 100); // a grid coin partial — not a demand
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|_: usize| false, &mut audio, &mut rng);
        assert!(!moved, "coin types are not restock sources or demand");
        assert_eq!(container[0].count, 100, "the chest coins stay put");
        assert_eq!(inventory[20].count, 100, "the grid coins stay put");
    }

    #[test]
    fn restock_registers_ammo_row_demand_and_fills_it() {
        // `ChestUI.cs:899-917` — the demand walk runs pInv 57..=0: the ammo
        // rows 54-57 register demand and partials like the grid rows (the
        // coin rows 50-53 are the skipped span).
        let mut ammo: [ItemSlot; 4] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let (mut audio, mut rng) = cue_rig();
        ammo[0] = slot(40, 50); // pInv 54: a partial ammo row — the demand
        let mut container = [slot(40, 30)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|_: usize| false, &mut audio, &mut rng);
        assert!(moved);
        assert_eq!(ammo[0].count, 80, "the ammo-row partial filled");
        assert_eq!(container[0].count, 0, "the chest stack drained");
        assert!(inventory.iter().all(|sl| sl.kind != 40), "the grid untouched");
    }

    #[test]
    fn restock_bonus_swaps_a_demanded_ammo_remainder_into_an_empty_slot() {
        // `ChestUI.cs:966-989` — the bonus: a demanded ammo stack that did
        // NOT fully empty into the partials (`flag2 == false`, :955-964)
        // swaps into the first free empty slot — the demand walk's
        // descending order (:899) puts the empty AMMO rows first, so the
        // remainder lands on pInv 57 (`list2.RemoveAt(k)` consumes it, and
        // the filled slot joins the partials, :984-985). A stack that fully
        // emptied, a non-ammo kind, or no empty slot skips (:966).
        let mut ammo: [ItemSlot; 4] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let (mut audio, mut rng) = cue_rig();
        let mut container = [slot(40, 20)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[20] = slot(40, 9990); // partial: room 9 — the fill leaves 11
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|_: usize| false, &mut audio, &mut rng);
        assert!(moved);
        assert_eq!(inventory[20].count, 9999, "the partial filled to the cap");
        assert_eq!(ammo[3].kind, 40, "the remainder swapped into pInv 57");
        assert_eq!(ammo[3].count, 11);
        assert_eq!(inventory[49].count, 0, "the grid empties come after the ammo rows");
        assert_eq!(container[0].count, 0, "the swap emptied the container slot");
        // A stack that fully emptied into the partials skips the bonus
        // (:955-964's `flag2` → :966's `continue`).
        let mut ammo: [ItemSlot; 4] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let mut container = [slot(40, 5)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[20] = slot(40, 9990); // room 9 takes the whole 5
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|_: usize| false, &mut audio, &mut rng);
        assert!(moved);
        assert_eq!(inventory[20].count, 9995);
        assert_eq!(ammo[3].count, 0, "no bonus after a full empty");
        assert_eq!(inventory[49].count, 0);
        assert_eq!(container[0].count, 0);
        // A non-ammo remainder never swaps (:966's `item.ammo == 0`).
        let mut ammo: [ItemSlot; 4] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        let mut container = [slot(9, 20)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| ItemSlot { kind: 0, name: "", count: 0, prefix: 0 });
        inventory[20] = slot(9, 9990); // room 9 leaves 11
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|_: usize| false, &mut audio, &mut rng);
        assert!(moved, "the partial fill moved");
        assert_eq!(inventory[20].count, 9999);
        assert_eq!(container[0].count, 11, "the wood remainder stays in the chest");
        assert_eq!(inventory[49].count, 0, "no bonus for a non-ammo kind");
        assert_eq!(ammo[3].count, 0);
    }



    fn empty_vault() -> BankStore {
        std::array::from_fn(|_| ItemSlot {
            kind: 0,
            name: "",
            count: 0,
            prefix: 0,
        })
    }

    /// The four empty ammo rows for the `loot_all` FillAmmo pre-pass.
    fn empty_vault_ammo() -> [ItemSlot; 4] {
        std::array::from_fn(|_| EMPTY_SLOT)
    }

    #[test]
    fn bank_index_space_maps_chest_to_store() {
        // `Player.cs:33812-33823`: -2..-5 → bank/bank2/bank3/bank4.
        assert_eq!(bank_for_chest(-1), None);
        assert_eq!(bank_for_chest(0), None);
        assert_eq!(bank_for_chest(-2), Some(0));
        assert_eq!(bank_for_chest(-3), Some(1));
        assert_eq!(bank_for_chest(-4), Some(2));
        assert_eq!(bank_for_chest(-5), Some(3));
    }

    #[test]
    fn void_vault_accept_fills_stacks_then_empty_slots() {
        // `Player.cs:39791-39812`: the occupied stackable slots first, then
        // ONE empty slot takes the WHOLE remainder (`inv[i] = returnItem`,
        // `:39926` — no cap, no multi-slot split; S1-P-i43 fix), each
        // accepted slot chiming before the fill (`:39834`/`:39924`).
        let mut vault = empty_vault();
        vault[0] = ItemSlot {
            kind: 9,
            name: "Wood",
            count: 999,
            prefix: 0,
        };
        vault[1] = ItemSlot {
            kind: 9,
            name: "Wood",
            count: 10,
            prefix: 0,
        };
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        // 999 (full, silent) + 10: slot 1 takes 989 more (one cue), then the
        // FIRST empty slot takes the whole 1011 remainder (one cue).
        let taken = void_vault_take(&mut vault, 9, 0, 2000, 999, false, None, &mut audio, &mut rng, None);
        assert_eq!(taken, 2000);
        assert_eq!(vault[0].count, 999);
        assert_eq!(vault[1].count, 999, "slot 1 took 989 more");
        assert_eq!(vault[2].kind, 9);
        assert_eq!(vault[2].count, 1011, "one empty slot takes the WHOLE remainder");
        assert_eq!(vault[3].count, 0, "no multi-slot split");
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 draw per accepted slot");
        // The full vault refuses — no slot accepts, no cue draws.
        let mut vault = empty_vault();
        for slot in vault.iter_mut() {
            *slot = ItemSlot {
                kind: 3,
                name: "Stone Block",
                count: 999,
                prefix: 0,
            };
        }
        let before = rng.clone();
        let taken = void_vault_take(&mut vault, 9, 0, 10, 999, false, None, &mut audio, &mut rng, None);
        assert_eq!(taken, 0);
        assert_eq!(rng, before, "a refusal draws nothing");
        // A whole fit into an occupied slot RETURNS — the empty pass never
        // runs (`:39883-39898`), exactly one cue.
        let mut vault = empty_vault();
        vault[5] = ItemSlot { kind: 9, name: "Wood", count: 10, prefix: 0 };
        let before = rng.clone();
        let taken = void_vault_take(&mut vault, 9, 0, 10, 999, false, None, &mut audio, &mut rng, None);
        assert_eq!(taken, 10);
        assert_eq!(vault[5].count, 20);
        assert_eq!(vault[0].count, 0, "the empty pass never ran");
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one cue for the occupied whole fit");
    }

    #[test]
    fn void_vault_rejects_the_excluded_kinds() {
        // `CanVoidVaultAccept` (`Player.cs:39814-39826`): 3822 refuses.
        assert!(!can_void_vault_accept(3822));
        assert!(can_void_vault_accept(9));
    }

    // --- S1-P-i43: the transfer census fixes --------------------------------

    /// S1-P-i43 — the LootAll coin arm rides the FULL `GetItem` pass order
    /// (`Player.cs:39719-39789`): occupied coin rows → occupied GRID → empty
    /// coin rows DESCENDING → empty grid reverse. The old coin-only shortcut
    /// skipped the grid merge and filled the empty coin rows ascending.
    #[test]
    fn s1_p_i43_loot_all_coins_merge_into_the_grid_then_fill_coin_rows_descending() {
        // A copper stack looted with a partial GRID copper stack present:
        // the occupied walk merges the grid partial FIRST (pInv 0-49 after
        // the coin rows), exactly like GetItem's `num2 = -4` loop.
        // Gate V4 re-pin: the fixture's 60+50 = 110 crosses the DoCoins
        // threshold — the grid row hits 100 (`:39909`), converts IN PLACE
        // to 1 silver (`DoCoins` `:39635-39651`, no other silver row exists),
        // and the 10 remainder rides the descending empty coin row 53.
        // (The i43 witness predates i50's DoCoins and pinned the raw 100.)
        let mut container = [slot(71, 50)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| EMPTY_SLOT);
        inventory[30] = slot(71, 60); // a grid copper partial (room 40)
        let mut coins = [EMPTY_SLOT; 4]; // the coin rows are empty
        let mut ammo = empty_vault_ammo();
        let (mut audio, mut rng) = cue_rig();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        // The grid partial soaked 40 (60 -> 100 -> DoCoins -> 1 silver), the
        // remaining 10 landed on the HIGHEST empty coin row (pInv 53).
        assert_eq!(inventory[30].kind, 72, "the 100-copper row converted (DoCoins)");
        assert_eq!(inventory[30].count, 1, "the occupied grid merge ran");
        assert_eq!(coins[3].count, 10, "the empty coin fill is descending (row 3)");
        assert_eq!(coins[0].count, 0, "row 0 stays empty — not ascending");
        assert_eq!(container[0].count, 0, "the stack drained");
    }

    /// S1-P-i43 — the transfer cues consume the case-7 pitch draws on the
    /// caller's stream (the Lead's faithful-cue decision): a LootAll that
    /// moves N stacks spends N `Next(-10, 11)` draws, in emission order.
    #[test]
    fn s1_p_i43_loot_all_cues_draw_one_case7_pitch_per_moved_stack() {
        let mut container = [slot(9, 5), slot(3, 7)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| EMPTY_SLOT);
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = empty_vault_ammo();
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        // Two stacks moved (wood + stone), each into an empty grid slot —
        // two case-7 pitch draws (`Player.cs:39949`).
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 draw per moved stack");
    }

    /// S1-P-i43 — the QuickStack merge phase checks the coin-row favorite
    /// gate (`ChestUI.cs:724`, `array[j].favorited` over pInv 50-53): a
    /// favorited coin-row source never merges. (Coin types are excluded from
    /// the TARGET set, so this witness uses a non-coin source on a coin row —
    /// the gate is the source-side favorite check, not the type filter.)
    #[test]
    fn s1_p_i43_quick_stack_merge_checks_the_coin_row_favorite() {
        // A wood stack on coin row 0 (pInv 50), favorited: the merge phase
        // must skip it even though wood is a target type.
        let mut container = [slot(9, 100), slot(0, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| EMPTY_SLOT);
        let mut coins = [slot(9, 50), EMPTY_SLOT, EMPTY_SLOT, EMPTY_SLOT];
        let fav = |i: usize| i == 50; // pInv 50 favorited
        let (mut audio, mut rng) = cue_rig();
        quick_stack(&mut container, &mut inventory, &mut coins, &fav, &mut audio, &mut rng);
        // The favorited coin-row wood never merged into the chest target...
        assert_eq!(container[0].count, 100, "the favorited source skipped the merge");
        // ...but the empty-slot phase also gates on the favorite (:774), so
        // it stays on the coin row entirely.
        assert_eq!(coins[0].count, 50, "the favorited coin-row stack stays");
    }

    /// S1-P-i43 — the Restock partial-list removal (`ChestUI.cs:946-954`):
    /// a demand partial that FILLS to maxStack leaves `list`, so a later
    /// supply stack sees fewer candidates. Two supply stacks, one partial
    /// with room for exactly the first: the first fills it (and removes it),
    /// the second finds no partial and rides the ammo bonus / stays.
    #[test]
    fn s1_p_i43_restock_removes_a_filled_partial_from_the_demand_list() {
        let mut ammo: [ItemSlot; 4] = std::array::from_fn(|_| EMPTY_SLOT);
        // Two arrow supply stacks; the grid partial has room for only the
        // first (9990 + 9 = 9999). The first fills it and is removed from
        // `list`; the second (10) finds no partial left.
        let mut container = [slot(40, 9), slot(40, 10)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| EMPTY_SLOT);
        inventory[20] = slot(40, 9990); // the only partial, room 9
        let (mut audio, mut rng) = cue_rig();
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|_: usize| false, &mut audio, &mut rng);
        assert!(moved);
        assert_eq!(inventory[20].count, 9999, "the first supply filled the partial");
        // The second supply (10) had no partial left (the filled one was
        // removed) and is ammo, so the bonus swaps it into an empty ammo row.
        assert_eq!(container[0].count, 0, "the first supply drained");
        assert_eq!(ammo[3].kind, 40, "the second supply rode the ammo bonus");
        assert_eq!(ammo[3].count, 10);
        assert_eq!(container[1].count, 0, "the bonus emptied the second slot");
    }

    /// S1-P-i43 — the QuickStack empty phase's `list4` prune
    /// (`ChestUI.cs:757-767`) + the ONE pInv-ordered dictionary queue: a
    /// source drained by the MERGE phase leaves the dictionary before the
    /// empty phase, and a coin-row source that never merged rides the SAME
    /// queue as the grid sources — it stacks into the empty slot after the
    /// grid survivor's first placement (the C#'s single `foreach`, :777).
    #[test]
    fn s1_p_i43_quick_stack_prunes_drained_sources_and_interleaves_the_coin_rows() {
        // The wood target has room 100: grid source 20 (100 wood) merges and
        // DRAINS; grid source 21 (50 wood) merges nothing (the target is
        // full — the `num5 == 0` break) and stays queued. The coin-row wood
        // (pInv 50, 30) also stays. Empty slot 1 takes the FIRST queued
        // survivor — grid 21 (50) whole — then the coin row's 30 stacks in
        // (one interleaved walk, both land on slot 1).
        let mut container = [slot(9, 9899), slot(0, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| EMPTY_SLOT);
        inventory[20] = slot(9, 100); // drains into the target
        inventory[21] = slot(9, 50); // the target fills — stays queued
        let mut coins = [slot(9, 30), EMPTY_SLOT, EMPTY_SLOT, EMPTY_SLOT];
        let fav = |_: usize| false;
        let (mut audio, mut rng) = cue_rig();
        quick_stack(&mut container, &mut inventory, &mut coins, &fav, &mut audio, &mut rng);
        assert_eq!(container[0].count, 9999, "the merge filled the target");
        assert_eq!(inventory[20].count, 0, "the first source drained");
        assert_eq!(container[1].count, 80, "the empty slot took grid 21 first, then the coin row");
        assert_eq!(inventory[21].count, 0);
        assert_eq!(coins[0].count, 0, "the coin-row source rode the same queue");
        // Three cues: the merge (:750), the first placement + the stacked
        // placement (:778) — the drained source plays nothing.
        let mut witness = tr_core::UnifiedRandom::new(0);
        for _ in 0..3 {
            let _ = witness.next_range(-10, 11);
        }
        assert_eq!(rng, witness, "one case-7 draw per accepted placement");
    }

    /// S1-P-i43 — the Restock ammo-row `PickItemMovementAction` gate
    /// (`ChestUI.cs:930`, `ItemSlot.cs:1474-1479`): a non-`FitsAmmoSlot`
    /// supply never pours into a context-2 ammo-row partial, and the
    /// ammo-into-empty bonus skips (without consuming) an ammo row for a
    /// non-fitting kind — it lands on the grid's empty slot instead.
    #[test]
    fn s1_p_i43_restock_ammo_rows_gate_on_fits_ammo_slot() {
        // Ebonsand Block 370 (ammo = AmmoID.Sand but notAmmo — `Item.cs:4979-4988`):
        // demanded by the ammo-row partial, supplied by the chest.
        // `fits_ammo_slot` refuses it, so the partial fill skips the ammo
        // row... and the bonus skips the ammo empty rows too, landing on
        // the grid.
        let mut ammo: [ItemSlot; 4] = std::array::from_fn(|_| EMPTY_SLOT);
        ammo[0] = slot(370, 50); // pInv 54: the Ebonsand Block partial (the demand)
        let mut container = [slot(370, 20)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| EMPTY_SLOT);
        let (mut audio, mut rng) = cue_rig();
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|_: usize| false, &mut audio, &mut rng);
        assert!(moved);
        assert_eq!(ammo[0].count, 50, "the notAmmo Ebonsand Block never poured into the ammo partial");
        // The bonus: Ebonsand Block's `ammo != 0` passes :966, but the ammo empty rows
        // (55-57) refuse it — the first GRID empty slot (pInv 49, the
        // descending scan's last) takes the swap.
        assert_eq!(inventory[49].kind, 370, "Ebonsand Block landed on the grid, not an ammo row");
        assert_eq!(inventory[49].count, 20);
        assert!(ammo[1..].iter().all(|s| s.count == 0), "no ammo row took the Ebonsand Block");
        assert_eq!(container[0].count, 0);
        // A TRUE ammo kind (arrows 40) still rides the ammo rows.
        let mut ammo: [ItemSlot; 4] = std::array::from_fn(|_| EMPTY_SLOT);
        ammo[0] = slot(40, 50);
        let mut container = [slot(40, 20)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| EMPTY_SLOT);
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|_: usize| false, &mut audio, &mut rng);
        assert!(moved);
        assert_eq!(ammo[0].count, 70, "the arrows poured into the ammo partial");
    }

    /// S1-P-i43 — the Restock demand favorite gate (`ChestUI.cs:908`,
    /// `!favorited || !OnlyNeedOneInInventory()`): a favorited one-needed
    /// row registers no demand; a favorited row whose kind answers FALSE
    /// (the override table's bucket rows) still demands.
    #[test]
    fn s1_p_i43_restock_demand_skips_favorited_one_needed_rows() {
        // The Empty Bucket 205 (a `false` override row): favorited, it
        // STILL demands (OnlyNeedOneInInventory false).
        let mut ammo: [ItemSlot; 4] = std::array::from_fn(|_| EMPTY_SLOT);
        let mut container = [slot(205, 10)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| EMPTY_SLOT);
        inventory[20] = slot(205, 5); // favorited partial
        let (mut audio, mut rng) = cue_rig();
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|i: usize| i == 20, &mut audio, &mut rng);
        assert!(moved, "the false-override row demands through the favorite");
        assert_eq!(inventory[20].count, 15);
        // The Magic Mirror 50 (useStyle 4, non-consumable → one-needed):
        // favorited, it registers NO demand — the chest supply stays.
        let mut container = [slot(50, 2)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| EMPTY_SLOT);
        inventory[20] = slot(50, 1); // favorited one-needed partial
        let moved = restock(&mut container, &mut inventory, &mut ammo, &|i: usize| i == 20, &mut audio, &mut rng);
        assert!(!moved, "the favorited one-needed row demands nothing");
        assert_eq!(container[0].count, 2, "the supply stayed");
        assert_eq!(inventory[20].count, 1);
        // The override table's own pins.
        assert!(only_need_one_in_inventory(329), "the shadow key override");
        assert!(only_need_one_in_inventory(1522), "the large amethyst gem override (1522..=1527)");
        assert!(!only_need_one_in_inventory(205), "the bucket false override");
        assert!(!only_need_one_in_inventory(267), "the voodoo doll false override");
        assert!(only_need_one_in_inventory(50), "useStyle != 0 non-consumable");
        assert!(!only_need_one_in_inventory(9), "wood is consumable");
    }

    // --- AUDIT 3 fix job F384 (c0469, c0471, c0473, c0474) ----------------

    /// c0469 — `void_vault_take` gates on the slot TYPE, not the count
    /// (`Player.cs:39830` `inv[i].type > 0` for the occupied pass; `:39918`
    /// `if (inv[i].type != 0) return false;` for the empty pass). A
    /// zero-count phantom of another kind is occupied: the occupied pass
    /// skips it and the empty pass leaves it alone.
    #[test]
    fn void_vault_treats_zero_count_phantoms_by_kind() {
        let mut vault = empty_vault();
        vault[0] = slot(3, 0); // a stone phantom (kind > 0, count == 0)
        vault[1] = EMPTY_SLOT;
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        let taken = void_vault_take(&mut vault, 9, 0, 5, 9999, false, None, &mut audio, &mut rng, None);
        assert_eq!(taken, 5);
        assert_eq!(vault[0], slot(3, 0), "the non-matching phantom slot is left alone");
        assert_eq!(vault[1].kind, 9);
        assert_eq!(vault[1].count, 5, "the next type==0 slot takes the whole stack");
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 cue for the empty placement");
        // A matching phantom is OCCUPIED: the occupied pass merges into it.
        let mut vault = empty_vault();
        vault[0] = slot(9, 0);
        vault[1] = EMPTY_SLOT;
        let before = rng.clone();
        let taken = void_vault_take(&mut vault, 9, 0, 5, 9999, false, None, &mut audio, &mut rng, None);
        assert_eq!(taken, 5);
        assert_eq!(vault[0].kind, 9);
        assert_eq!(vault[0].count, 5, "merged into the matching phantom");
        assert_eq!(vault[1], EMPTY_SLOT, "the empty pass never ran");
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 cue for the occupied merge");
        // The same phantom with a surplus past maxStack: the occupied pass
        // caps it at maxStack and the empty pass takes the remainder.
        let mut vault = empty_vault();
        vault[0] = slot(9, 0);
        vault[1] = EMPTY_SLOT;
        let before = rng.clone();
        let taken = void_vault_take(&mut vault, 9, 0, 1500, 999, false, None, &mut audio, &mut rng, None);
        assert_eq!(taken, 1500);
        assert_eq!(vault[0].count, 999, "the phantom slot filled to maxStack");
        assert_eq!(vault[1].kind, 9);
        assert_eq!(vault[1].count, 501, "the surplus took the empty slot");
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one cue per accepted slot");
    }

    /// AUDIT 4 (c4072..c4080) — `loot_all` routes a zero-count phantom
    /// (`kind > 0, count == 0`) into the void vault like C#
    /// `GetItem_VoidVault` (`Player.cs:39784`, no stack gate): a matching
    /// partial occupied slot chimes and absorbs it (`:39830-39846`), an empty
    /// vault slot parks the phantom (`:39918-39938`), and a full vault
    /// refuses it so the phantom stays in the container (`return item`).
    #[test]
    fn loot_all_routes_a_zero_count_phantom_into_the_void_vault() {
        // Matching partial occupied slot: chime, +0, container drained.
        let mut container = [slot(9, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| slot(3, 9999));
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = empty_vault_ammo();
        let mut vault = empty_vault();
        vault[0] = slot(9, 5);
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, Some(&mut vault), &mut audio, &mut rng);
        assert_eq!(vault[0].count, 5, "phantom added 0 to the matching occupied slot");
        assert_eq!(vault[1], EMPTY_SLOT, "empty pass never ran");
        assert_eq!(container[0], EMPTY_SLOT, "phantom consumed from the container");
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 cue for the occupied merge");
        // Empty vault slot: chime, phantom parked with count 0.
        let mut container = [slot(9, 0)];
        let mut vault = empty_vault();
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, Some(&mut vault), &mut audio, &mut rng);
        assert_eq!(vault[0].kind, 9, "phantom parked in the first empty vault slot");
        assert_eq!(vault[0].count, 0, "phantom stays zero-count");
        assert_eq!(container[0], EMPTY_SLOT, "phantom consumed from the container");
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 cue for the empty placement");
        // Full vault (no matching partial slot, no empty slot): refused, the
        // phantom stays in the container.
        let mut container = [slot(9, 0)];
        let mut vault = empty_vault();
        for s in vault.iter_mut() {
            *s = slot(3, 9999);
        }
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, Some(&mut vault), &mut audio, &mut rng);
        assert_eq!(container[0], slot(9, 0), "a refused phantom stays in the container");
        assert_eq!(rng, before, "no cue for a refused phantom");
    }

    /// c4062/c4063/c4064 — the empty void-bag fill's `DoCoins(i)`
    /// (`GetItem_FillEmptyInventorySlot_VoidBag`, `Player.cs:39932-39935`)
    /// reads `this.inventory[i]` — the PLAYER's slot at the vault index, not
    /// the vault slot.
    #[test]
    fn void_vault_empty_fill_runs_do_coins_on_the_player_slot_at_the_same_index() {
        let mut vault = empty_vault();
        vault[0] = slot(3, 0); // occupied phantom: the empty fill lands in slot 1
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| EMPTY_SLOT);
        let mut coins = [slot(0, 0), slot(0, 0), slot(0, 0), slot(0, 0)];
        inventory[1] = slot(71, 100); // 100 copper at the player's slot 1
        let (mut audio, mut rng) = cue_rig();
        let mut carry = crate::item::carry_slots_mut(&mut inventory, &mut coins, None);
        let taken = void_vault_take(
            &mut vault,
            9,
            0,
            5,
            9999,
            false,
            Some(&mut carry),
            &mut audio,
            &mut rng,
            None,
        );
        assert_eq!(taken, 5);
        assert_eq!(vault[1].kind, 9, "the empty fill landed in vault slot 1");
        assert_eq!(inventory[1].kind, 72, "DoCoins(1) upgraded the player's slot 1");
        assert_eq!(inventory[1].count, 1, "one silver coin");
    }

    /// c0471 — `loot_all`'s FillAmmo empty row searches `type == 0`
    /// (`Player.cs:39698` `if (inventory[j].type == 0)`), not `count == 0`,
    /// and the occupied merge gate is `type > 0` (`:39657`, `:39877`): a
    /// zero-count phantom is an item by type on both sides.
    #[test]
    fn loot_all_treats_zero_count_phantoms_by_type_in_the_ammo_and_occupied_arms() {
        // A phantom ammo row of another kind is NOT an empty row: the first
        // kind==0 ammo row takes the arrows and the phantom stays.
        let mut container = [slot(40, 10)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| EMPTY_SLOT);
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = [slot(41, 0), EMPTY_SLOT, EMPTY_SLOT, EMPTY_SLOT];
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(ammo[0], slot(41, 0), "the phantom ammo row is not an empty row");
        assert_eq!(ammo[1].kind, 40, "the first kind==0 ammo row takes the arrows");
        assert_eq!(ammo[1].count, 10);
        assert_eq!(container[0], EMPTY_SLOT, "the container slot drained");
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 cue for the filled ammo row");
        // A phantom ammo row of the SAME kind is occupied: the occupied arm
        // merges into it by type and no empty row is used.
        let mut container = [slot(40, 10)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| EMPTY_SLOT);
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = [slot(40, 0), EMPTY_SLOT, EMPTY_SLOT, EMPTY_SLOT];
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(ammo[0].kind, 40);
        assert_eq!(ammo[0].count, 10, "merged into the matching phantom ammo row");
        assert_eq!(ammo[1], EMPTY_SLOT, "no empty ammo row was used");
        assert_eq!(container[0], EMPTY_SLOT);
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 cue for the occupied ammo merge");
        // A phantom grid destination merges by type in the occupied walk
        // (`GetItem_FillIntoOccupiedSlot`, `Player.cs:39877`).
        let mut container = [slot(9, 5)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| slot(3, 9999));
        inventory[20] = slot(9, 0);
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = empty_vault_ammo();
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(inventory[20].kind, 9);
        assert_eq!(inventory[20].count, 5, "merged into the phantom grid slot");
        assert_eq!(container[0], EMPTY_SLOT);
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 cue for the occupied grid merge");
        // The coin rows reuse the same occupied gate (`num3 = 54 + i`): a
        // zero-count copper phantom accepts the coins by type.
        let mut container = [slot(71, 5)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| slot(3, 9999));
        let mut coins = [slot(71, 0), EMPTY_SLOT, EMPTY_SLOT, EMPTY_SLOT];
        let mut ammo = empty_vault_ammo();
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(coins[0].kind, 71);
        assert_eq!(coins[0].count, 5, "merged into the phantom coin row");
        assert_eq!(container[0], EMPTY_SLOT);
        let mut witness = before;
        let _ = witness.next_range(0, 5);
        let _ = witness.next_range(-40, 41);
        assert_eq!(rng, witness, "one case-38 cue for the occupied coin merge");
        // A phantom AMMO source still rides FillAmmo: no occupied match ->
        // the empty (`type == 0`) ammo row takes the phantom itself, with
        // the case-7 cue (`Player.cs:39694-39715`).
        let mut container = [slot(40, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| EMPTY_SLOT);
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = empty_vault_ammo();
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(ammo[0].kind, 40, "the phantom moved to the empty ammo row");
        assert_eq!(ammo[0].count, 0);
        assert_eq!(container[0], EMPTY_SLOT, "the container slot drained");
        assert!(inventory.iter().all(|sl| sl.kind != 40), "no grid pass ran");
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 cue for the phantom ammo placement");
        // The phantom AMMO source merged into an occupied same-type ammo
        // row: cue, adds 0, consumed (`Player.cs:39657-39678`).
        let mut container = [slot(40, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| EMPTY_SLOT);
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = [slot(40, 10), EMPTY_SLOT, EMPTY_SLOT, EMPTY_SLOT];
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(ammo[0].count, 10, "the phantom added 0 to the occupied row");
        assert_eq!(container[0], EMPTY_SLOT);
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 cue for the occupied ammo merge");
        // A phantom AMMO source that neither merges nor finds an empty ammo
        // row is consumed by GetItem's early return (`if (item.type == 0 ||
        // item.stack == 0) return new Item();`, `Player.cs:39737-39740`) —
        // it never falls through to the grid passes.
        let mut container = [slot(40, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| slot(3, 9999));
        inventory[20] = slot(40, 50); // a matching grid row the grid pass would take
        let mut coins = [EMPTY_SLOT; 4];
        let mut ammo = [slot(41, 20), slot(42, 20), slot(43, 20), slot(44, 20)];
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        loot_all(&mut container, &mut inventory, &mut coins, &mut ammo, None, &mut audio, &mut rng);
        assert_eq!(inventory[20].count, 50, "the grid occupied merge never ran");
        assert_eq!(container[0], EMPTY_SLOT, "the phantom ammo was consumed");
        assert_eq!(rng, before, "no cue for the consumed phantom");
    }

    /// c0473 — `ChestUI.QuickStack`'s dictionary has NO stack gate
    /// (`ChestUI.cs:722-728`): a zero-count phantom source matching a
    /// container stack is still queued, plays the case-7 cue, adds 0 and is
    /// cleared via `SetDefaults(0)` (`:746-752`).
    #[test]
    fn quick_stack_keeps_zero_count_sources_for_chime_and_cleanup() {
        let mut container = [slot(9, 100), EMPTY_SLOT];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| EMPTY_SLOT);
        inventory[20] = slot(9, 0); // the phantom source
        let mut coins = [EMPTY_SLOT; 4];
        let fav = |_: usize| false;
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        quick_stack(&mut container, &mut inventory, &mut coins, &fav, &mut audio, &mut rng);
        assert_eq!(container[0].count, 100, "the phantom added 0");
        assert_eq!(inventory[20], EMPTY_SLOT, "the phantom source reset to air");
        assert_eq!(container[1], EMPTY_SLOT, "the empty phase had no source");
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 cue for the phantom merge");
        // A phantom whose type has no container target is not queued: it
        // stays untouched and draws no cue.
        let mut container = [slot(3, 100), EMPTY_SLOT];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| EMPTY_SLOT);
        inventory[20] = slot(9, 0);
        let mut coins = [EMPTY_SLOT; 4];
        let before = rng.clone();
        quick_stack(&mut container, &mut inventory, &mut coins, &fav, &mut audio, &mut rng);
        assert_eq!(inventory[20], slot(9, 0), "an unmatched phantom is not queued");
        assert_eq!(container[0].count, 100);
        assert_eq!(rng, before, "no cue without a matching target");
    }

    /// c0474 — the empty-slot phase's first placement is a COPY + reset
    /// (`ChestUI.cs:781-783`: `item[num6] = array[item5.Key];
    /// array[item5.Key] = new Item();`): a zero-count phantom container slot
    /// (`list3`: `type == 0 || stack <= 0`, `:706-709`) is overwritten and
    /// discarded — it must not be swapped into the player's source slot.
    #[test]
    fn quick_stack_first_placement_overwrites_a_phantom_container_slot() {
        let mut container = [slot(3, 9999), slot(3, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] =
            std::array::from_fn(|_| EMPTY_SLOT);
        inventory[20] = slot(3, 50); // the full target leaves the source queued
        let mut coins = [EMPTY_SLOT; 4];
        let fav = |_: usize| false;
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        quick_stack(&mut container, &mut inventory, &mut coins, &fav, &mut audio, &mut rng);
        assert_eq!(container[0].count, 9999, "the full target stayed full");
        assert_eq!(container[1], slot(3, 50), "the phantom slot was overwritten by the source");
        assert_eq!(
            inventory[20], EMPTY_SLOT,
            "the source slot reset to air, never holding the phantom"
        );
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 cue for the first placement");
    }

    /// c4085..c4090 — `DepositAll` merge phase has no `stack > 0` target gate
    /// (`ChestUI.cs:512`: `stack < maxStack && Item.CanStack`), so a zero-count
    /// phantom of the same kind/prefix takes the stack in place; the empty
    /// phase tests only `stack == 0` (`:641`), not `kind == 0 || count == 0`.
    #[test]
    fn deposit_all_merges_a_same_kind_phantom_and_ignores_air_with_count() {
        let mut container = [slot(0, 0), slot(9, 0), slot(9, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| EMPTY_SLOT);
        inventory[20] = slot(9, 50);
        let fav = |_: usize| false;
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        deposit_all(&mut container, &mut inventory, &fav, &mut audio, &mut rng);
        assert_eq!(container[1], slot(9, 50), "merged into the first same-kind phantom");
        assert_eq!(container[0], EMPTY_SLOT, "the earlier air slot stayed empty");
        assert_eq!(container[2], slot(9, 0), "the second phantom stayed untouched");
        assert_eq!(inventory[20], EMPTY_SLOT);
        let mut witness = before;
        let _ = witness.next_range(-10, 11);
        assert_eq!(rng, witness, "one case-7 cue for the phantom merge");
        // Air-with-count is not a free slot in C# (`stack == 0`).
        let mut container = [slot(0, 5), slot(0, 0)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| EMPTY_SLOT);
        inventory[20] = slot(41, 7);
        deposit_all(&mut container, &mut inventory, &fav, &mut audio, &mut rng);
        assert_eq!(container[0], slot(0, 5), "air-with-count is not overwritten");
        assert_eq!(container[1], slot(41, 7), "the stack lands in the count==0 slot");
    }

    /// c4093..c4095 — `QuickStack`'s merge room uses `saturating_sub` (the
    /// empty phase's pattern, `:799-800`): an over-max container stack (loaded
    /// from a save) hits `room == 0` and breaks instead of underflowing u32.
    #[test]
    fn quick_stack_over_max_container_stack_breaks_without_underflow() {
        let mut container = [slot(9, 12000)];
        let mut inventory: [ItemSlot; crate::item::INV] = std::array::from_fn(|_| EMPTY_SLOT);
        inventory[20] = slot(9, 50);
        let mut coins = [EMPTY_SLOT; 4];
        let fav = |_: usize| false;
        let (mut audio, mut rng) = cue_rig();
        let before = rng.clone();
        quick_stack(&mut container, &mut inventory, &mut coins, &fav, &mut audio, &mut rng);
        assert_eq!(container[0].count, 12000, "the over-max target is untouched");
        assert_eq!(inventory[20].count, 50, "the source stayed");
        assert_eq!(rng, before, "no cue when the target is over maxStack");
    }
}
