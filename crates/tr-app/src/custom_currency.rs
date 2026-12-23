//! The custom-currency wallet — `Terraria.GameContent.UI.CustomCurrencyManager`
//! / `CustomCurrencySystem` / `CustomCurrencySingleCoin` (W4-d122 shop
//! currency remainder).
//!
//! Census (1.4.6.2): `CustomCurrencyManager.Initialize`
//! (`CustomCurrencyManager.cs:14-18`) registers EXACTLY ONE currency —
//! `CustomCurrencyID.DefenderMedals = RegisterCurrency(new
//! CustomCurrencySingleCoin(3817, 999L))` — so the only special currency is
//! the Defender Medal, item **3817** (`ItemID.DefenderMedal`), worth 1 per
//! unit, capped at 999 per container AND on the combined total. The Elder/
//! Eternia Crystal **3822** is NOT a currency (it is the sentry ammo,
//! `Player.PayDD2CrystalsBeforeUse` — `world_sim/editing/sentry.rs`); the
//! golf balls are plain coin-priced goods (`Chest.cs:3156-3262`, case 22 —
//! no `shopSpecialCurrency` stamp anywhere outside the Tavernkeep's case 21,
//! `Chest.cs:2987-3150`).
//!
//! The buy chain: `Player.BuyItem(price, customCurrency)`
//! (`Player.cs:35737-35742`) routes a non-(-1) currency to
//! `CustomCurrencyManager.BuyItem` (`CustomCurrencyManager.cs:69-119`):
//! count the player inventory IGNORING slots {58, 57, 56, 55, 54} (the C#'s
//! ammo+trash tail 54..58, NOT the coin slots — `:72`/`:98`; the port keeps
//! the 50-slot grid plus the four coin rows as slots 50..53, and none of the
//! ignored indices exists) plus bank/bank2/bank3/bank4
//! (`:73-76`), combine the capped counts (`:77`), refuse when short,
//! then spend through
//! `CustomCurrencySingleCoin.TryPurchasing` (`CustomCurrencySingleCoin.cs:
//! 26-74`): a full item-cache snapshot, consume min(stack, remaining) per
//! accepted slot in inventory→bank→bank2→bank3→bank4 slot order, and
//! RESTORE the whole cache when the price is not fully covered (`:68-72`).
//!
//! RNG census: NONE of `CountCurrency` / `CombineStacks` / `TryPurchasing` /
//! `BuyItem` draws `Main.rand` — the wallet is pure arithmetic over the slot
//! arrays (the medal DROP side's gravity draws are W4-f36's slice,
//! `DD2Event.cs:802-813` → `Item.cs:49749-49750`, already landed fac5f222).
//!
//! Port shape: the C# passes `List<Item[]>` + `Point` slot lists; the port
//! passes six fixed slot slices in the same order (index 0 = the 50-slot
//! grid, 1 = the four coin rows = the C# inventory's slots 50..53, 2..5 =
//! the banks — `bank.rs`'s `banks[0..4]` resolver order,
//! `Player.cs:33812-33823` `GetCurrentContainer`). The base `CustomCurrencySystem.
//! TryPurchasing`'s coin-denomination ladder (`CustomCurrencySystem.cs:
//! 65-216`) is NOT ported: the only registered currency OVERRIDES it with
//! the single-coin walk, and the plain-coin purse rides the recorded
//! aggregate `App.coins` model (ANALYSIS "the purse"). The savings-draw /
//! price-text chrome (`DrawSavings`, `GetPriceText`) is the UI follow-up.

use crate::item::{ItemSlot, EMPTY_SLOT};

/// `CustomCurrencyID.None` (`CustomCurrencyID.cs:5`) — the plain coin purse.
pub(crate) const CURRENCY_NONE: i32 = -1;
/// `CustomCurrencyID.DefenderMedals` after `Initialize`
/// (`CustomCurrencyManager.cs:17` — the FIRST registration, index 0).
pub(crate) const DEFENDER_MEDALS: i32 = 0;
/// The Defender Medal item (`ItemID.DefenderMedal` = 3817,
/// `CustomCurrencyManager.cs:17`'s `CustomCurrencySingleCoin(3817, …)`).
pub(crate) const DEFENDER_MEDAL_ITEM: u16 = 3817;
/// The single coin's cap (`CustomCurrencyManager.cs:17`'s `999L`;
/// `CustomCurrencySystem.cs:12`'s base default 999999999 is overridden).
pub(crate) const MEDAL_CAP: i64 = 999;
/// `CustomCurrencySingleCoin`'s `Include(coinItemID, 1)`
/// (`CustomCurrencySingleCoin.cs:22`) — one medal is worth one unit.
const MEDAL_VALUE: i64 = 1;

/// `CustomCurrencySystem.Accepts` (`CustomCurrencySystem.cs:218-221`) for
/// the single registered currency: the `_valuePerUnit` dictionary holds
/// exactly the medal kind.
pub(crate) fn accepts(kind: u16) -> bool {
    kind == DEFENDER_MEDAL_ITEM
}

/// `CustomCurrencySystem.CountCurrency` (`CustomCurrencySystem.cs:26-47`):
/// sum `value * stack` over the accepted slots, clamped at the cap with the
/// overflow flag. The C# passes a slot-ignore list on the `BuyItem` `:72`
/// call alone (`58, 57, 56, 55, 54` — the ammo+trash tail, NOT the coin
/// slots: coins sit at 50..53, ammo at 54..57, trash at 58, `inv.rs:12-15`);
/// none of those indices exists on the port's 50-slot grid (`item.rs::INV`),
/// so the filter has no port counterpart. The clamp fires MID-WALK
/// (`:38-42`), so a container over the cap returns exactly the cap.
fn count_currency(slots: &[ItemSlot]) -> (i64, bool) {
    let mut num = 0i64;
    for slot in slots {
        if accepts(slot.kind) {
            num += MEDAL_VALUE * slot.count as i64;
        }
        if num >= MEDAL_CAP {
            return (MEDAL_CAP, true); // `:38-42`
        }
    }
    (num, false)
}

/// `CustomCurrencySystem.CombineStacks` (`CustomCurrencySystem.cs:49-63`):
/// add the per-container counts in order, clamping at the cap the moment
/// the running total reaches it.
fn combine_stacks(counts: &[i64]) -> (i64, bool) {
    let mut num = 0i64;
    for c in counts {
        num += c;
        if num >= MEDAL_CAP {
            return (MEDAL_CAP, true);
        }
    }
    (num, false)
}

/// `CustomCurrencyManager.BuyItem`'s count half (`:72-77`): the inventory
/// grid + the coin rows (the C# inventory's 0..53, minus the ammo+trash tail
/// 54..58 absent from the port) + the four banks, each capped, then
/// combined. `inventories[0]` is the player grid, `[1]` the coin rows
/// (slots 50..53), `[2..6]` the banks in the C#'s bank/bank2/bank3/bank4
/// order.
pub(crate) fn count_wallet(inventories: [&[ItemSlot]; 6]) -> i64 {
    let mut counts = [0i64; 6];
    for (i, slots) in inventories.iter().enumerate() {
        counts[i] = count_currency(slots).0;
    }
    combine_stacks(&counts).0
}

/// `CustomCurrencyManager.DrawSavings`' count half (`:32-36`): the FOUR
/// BANKS ONLY (no inventory, no ignore slots — the savings display shows
/// the stored medals), each `CountCurrency` capped at 999 mid-walk then
/// `CombineStacks` capped on the running total. Returns
/// `(per_bank, combined)` for the pile's per-bank gates.
pub(crate) fn count_savings(banks: [&[ItemSlot]; 4]) -> ([i64; 4], i64) {
    let counts = banks.map(|b| count_currency(b).0);
    (counts, combine_stacks(&counts).0)
}

/// `CustomCurrencySingleCoin.TryPurchasing` (`CustomCurrencySingleCoin.cs:
/// 26-74`): snapshot EVERY slot of every container (`ItemCacheCreate`,
/// `CustomCurrencySystem.cs:244-255`), then walk the accepted slots in
/// container order / slot order (the C#'s `slotCoins` list is built by
/// `BuyItem`'s `:99-108` scan in exactly that order), consuming
/// `min(stack, remaining)` per slot; a drained slot keeps its type with a
/// zeroed stack (`CustomCurrencySingleCoin.cs:39` `stack -= num2` — the C#
/// only appends it to the pre-computed `slotsEmpty` list at `:40-62`, which
/// is never read again; `Item.IsAir` already reads `count == 0`). When the
/// price is not fully covered, RESTORE the whole cache
/// (`ItemCacheRestore`, `CustomCurrencySystem.cs:258-264`) and return false —
/// nothing moves on a failed buy.
fn try_purchasing(price: i64, mut inventories: [&mut [ItemSlot]; 6]) -> bool {
    let mut num = price;
    if num == 0 {
        return true; // `:73` — a zero price covers before the walk
    }
    // `:28` — the full-cache snapshot (the port's slots are Copy).
    let cache: [Vec<ItemSlot>; 6] =
        std::array::from_fn(|i| inventories[i].to_vec());
    for slots in inventories.iter_mut() {
        for slot in slots.iter_mut() {
            // `BuyItem`'s `:103` Accepts scan (the `:98` ignore list is the
            // C# ammo+trash tail 54..58, absent from the port's 50-slot grid).
            if !accepts(slot.kind) {
                continue;
            }
            // `:33-39` — num2 = min(stack, remaining); consume it.
            let num2 = (slot.count as i64).min(num);
            num -= num2;
            slot.count -= num2 as u32;
            // `CustomCurrencySingleCoin.cs:39` only zeroes the stack: the slot
            // keeps its type (is_air already reads `count == 0`).
            if num == 0 {
                return true; // `:63-66`'s break → `:73`'s true
            }
        }
    }
    // `:68-72` — the price was not covered: restore every slot.
    for (i, slots) in inventories.iter_mut().enumerate() {
        for (k, slot) in slots.iter_mut().enumerate() {
            *slot = cache[i][k];
        }
    }
    false
}

/// `CustomCurrencyManager.BuyItem` (`CustomCurrencyManager.cs:69-119`):
/// the combined wallet must cover the price (`:77-80`'s refusal), then the
/// single-coin spend (`:114-117`). Returns false without touching any slot
/// when short OR when the spend cannot cover (the restore arm).
pub(crate) fn buy_with_currency(price: i64, mut inventories: [&mut [ItemSlot]; 6]) -> bool {
    // `:72-77` — the count half over immutable views of the same arrays.
    let total = count_wallet(std::array::from_fn(|i| &*inventories[i]));
    if total < price {
        return false;
    }
    try_purchasing(price, inventories)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::BANK_SLOTS;
    use crate::item::INV;

    fn medal(count: u32) -> ItemSlot {
        ItemSlot {
            kind: DEFENDER_MEDAL_ITEM,
            name: "Defender Medal",
            count,
            prefix: 0,
        }
    }

    fn empty_wallet() -> [Vec<ItemSlot>; 6] {
        std::array::from_fn(|i| {
            vec![
                EMPTY_SLOT;
                if i == 0 {
                    INV
                } else if i == 1 {
                    crate::inv::COINS
                } else {
                    BANK_SLOTS
                }
            ]
        })
    }

    fn views(w: &[Vec<ItemSlot>; 6]) -> [&[ItemSlot]; 6] {
        std::array::from_fn(|i| w[i].as_slice())
    }

    fn mut_views(w: &mut [Vec<ItemSlot>; 6]) -> [&mut [ItemSlot]; 6] {
        let [a, b, c, d, e, f] = w;
        [
            a.as_mut_slice(),
            b.as_mut_slice(),
            c.as_mut_slice(),
            d.as_mut_slice(),
            e.as_mut_slice(),
            f.as_mut_slice(),
        ]
    }

    /// The census pins: the currency item is 3817 (NOT the 3822 crystal),
    /// the id is 0, the cap is 999 (`CustomCurrencyManager.cs:17`).
    #[test]
    fn the_medal_currency_constants_match_the_registration() {
        assert_eq!(DEFENDER_MEDAL_ITEM, 3817);
        assert_eq!(DEFENDER_MEDALS, 0);
        assert_eq!(CURRENCY_NONE, -1);
        assert_eq!(MEDAL_CAP, 999);
        assert!(accepts(3817));
        assert!(!accepts(3822), "the Eternia Crystal is sentry ammo, not money");
        assert!(!accepts(71) && !accepts(74), "the coins are the plain purse");
    }

    /// `CountCurrency` (`:26-47`): the accepted stacks sum and the cap
    /// clamps mid-walk. The C# `:98` ignore list (ammo+trash 54..58) has no
    /// port counterpart — its indices lie outside the 50-slot
    /// `item.rs::INV` grid, asserted here so a future grid widening is
    /// caught before it silently starts counting ammo as currency.
    #[test]
    fn the_count_sums_and_clamps_without_an_ignore_list() {
        assert!(INV < 54, "the C# ignore tail 54..58 stays outside the grid");
        let mut inv = vec![EMPTY_SLOT; INV];
        inv[0] = medal(3);
        inv[10] = medal(4);
        assert_eq!(count_currency(&inv), (7, false));
        // The cap clamp: 999 exactly trips the overflow flag (`>=`).
        let mut big = vec![EMPTY_SLOT; INV];
        big[0] = medal(999);
        assert_eq!(count_currency(&big), (999, true));
        big[0] = medal(1500);
        assert_eq!(count_currency(&big), (999, true));
        // A non-medal kind contributes nothing (`Accepts`).
        let mut other = vec![EMPTY_SLOT; INV];
        other[0] = ItemSlot { kind: 3822, count: 99, ..medal(0) };
        assert_eq!(count_currency(&other), (0, false));
    }

    /// `CombineStacks` (`:49-63`): the running total clamps at the cap.
    #[test]
    fn the_combine_clamps_the_running_total() {
        assert_eq!(combine_stacks(&[100, 200, 300, 300, 99]), (999, true));
        assert_eq!(combine_stacks(&[100, 200, 300, 300, 98]), (998, false));
        assert_eq!(combine_stacks(&[999, 999]), (999, true));
    }

    /// `BuyItem`'s count half (`:72-77`): inventory + coin rows + all four banks.
    #[test]
    fn the_wallet_counts_the_inventory_and_every_bank() {
        let mut w = empty_wallet();
        w[0][0] = medal(5);
        w[2][0] = medal(15);
        w[3][39] = medal(60);
        w[4][7] = medal(50);
        w[5][12] = medal(1);
        assert_eq!(count_wallet(views(&w)), 131);
        // Each container caps at 999 before the combine.
        w[2][0] = medal(1500);
        assert_eq!(count_wallet(views(&w)), 999, "the combine clamps too");
    }

    /// The C# inventory's coin rows (slots 50..53) sit in the wallet after
    /// the 50-slot grid and before the banks (`CustomCurrencyManager.cs:72`
    /// ignores only 54..58, `:98`'s list is ammo+trash).
    #[test]
    fn the_wallet_counts_and_spends_the_coin_rows_after_the_grid() {
        let mut w = empty_wallet();
        w[0][10] = medal(2);
        w[1][3] = medal(10); // a medal sitting in the copper coin row (slot 53)
        w[2][0] = medal(10);
        assert_eq!(count_wallet(views(&w)), 22);
        assert!(buy_with_currency(5, mut_views(&mut w)));
        assert_eq!(w[0][10].count, 0);
        assert_eq!(w[1][3].count, 7, "the coin row pays after the grid");
        assert_eq!(w[2][0].count, 10, "the bank untouched");
    }

    /// `CustomCurrencyManager.DrawSavings`' count half (`:32-36`): the
    /// FOUR BANKS ONLY — the inventory's medals never show in the savings
    /// display — each bank capped 999 then the combine capped 999.
    #[test]
    fn the_savings_count_reads_the_banks_only() {
        let mut w = empty_wallet();
        w[0][0] = medal(999); // the inventory — NOT counted
        w[2][0] = medal(15);
        w[3][39] = medal(60);
        w[4][7] = medal(50);
        w[5][12] = medal(1);
        let banks = [&w[2][..], &w[3][..], &w[4][..], &w[5][..]];
        let (counts, total) = count_savings(banks);
        assert_eq!(counts, [15, 60, 50, 1]);
        assert_eq!(total, 126);
        // The per-bank cap clamps mid-walk; the combine clamps at 999.
        w[2][0] = medal(1500);
        w[3][39] = medal(500);
        let banks = [&w[2][..], &w[3][..], &w[4][..], &w[5][..]];
        let (counts, total) = count_savings(banks);
        assert_eq!(counts, [999, 500, 50, 1]);
        assert_eq!(total, 999);
        // An empty bank set draws nothing (`:37`'s `> 0` gate reads this).
        let empty = empty_wallet();
        let banks = [&empty[2][..], &empty[3][..], &empty[4][..], &empty[5][..]];
        assert_eq!(count_savings(banks), ([0, 0, 0, 0], 0));
    }

    /// The spend walks inventory→bank→bank2→bank3→bank4 in slot order and
    /// drains the touched slots to air (`SingleCoin.TryPurchasing`).
    #[test]
    fn the_spend_consumes_in_container_and_slot_order() {
        let mut w = empty_wallet();
        w[0][3] = medal(2);
        w[0][7] = medal(10);
        w[2][0] = medal(5);
        assert!(buy_with_currency(9, mut_views(&mut w)));
        assert_eq!(w[0][3].count, 0, "the first stack's count drained");
        assert_eq!(
            w[0][3].kind, DEFENDER_MEDAL_ITEM,
            "the drained slot keeps its type (`:39` only zeroes the stack)"
        );
        assert_eq!(w[0][7].count, 3, "7 taken from the second stack");
        assert_eq!(w[2][0].count, 5, "the bank untouched");
        // A cross-container spend: the inventory empties, the bank pays.
        assert!(buy_with_currency(6, mut_views(&mut w)));
        assert_eq!(w[0][7].count, 0);
        assert_eq!(w[2][0].count, 2);
    }

    /// The refusal arms: a short wallet changes NOTHING (`:77-80`), and a
    /// spend that cannot cover restores the full cache (`:68-72`).
    #[test]
    fn the_failed_buy_restores_every_slot() {
        let mut w = empty_wallet();
        w[0][0] = medal(3);
        w[3][5] = medal(4);
        let before = w.clone();
        assert!(!buy_with_currency(8, mut_views(&mut w)), "7 < 8 refuses");
        assert_eq!(w, before, "the short-wallet refusal moves nothing");
        // The exact-price buy succeeds and drains both stacks.
        assert!(buy_with_currency(7, mut_views(&mut w)));
        assert_eq!(w[0][0].count, 0);
        assert_eq!(w[3][5].count, 0);
        // Zero price: nothing consumed, success (`num == 0` before the walk).
        let mut w2 = empty_wallet();
        w2[0][0] = medal(1);
        assert!(buy_with_currency(0, mut_views(&mut w2)));
        assert_eq!(w2[0][0].count, 1);
    }

    /// The cap interaction: 999+ medals across containers still buy at the
    /// COMBINED cap (the C# clamps the count, then spends the real stacks).
    #[test]
    fn the_capped_wallet_buys_at_the_cap() {
        let mut w = empty_wallet();
        w[0][0] = medal(999);
        w[2][0] = medal(999);
        assert_eq!(count_wallet(views(&w)), 999);
        assert!(!buy_with_currency(1000, mut_views(&mut w)));
        assert!(buy_with_currency(999, mut_views(&mut w)));
        assert_eq!(w[0][0].count, 0);
        assert_eq!(w[2][0].count, 999, "the second container untouched");
    }
}
