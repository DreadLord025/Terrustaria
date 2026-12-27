//! The quick-stack-all engine — a 1:1 port of `Terraria/GameContent/QuickStacking.cs`
//! (1.4.5.8) behind the inventory's quick-stack button (`Main.cs:42930-42966`,
//! site `:42945`) and `Player.QuickStackAllChests` (`Player.cs:23353-23360`).
//!
//! W4-g50 RE-PROBE CONSTANTS-COPY of W4-g21 batch 3 (`c07c1eb95`,
//! `origin/task/W4-g21-sounds-main-1` `crates/tr-app/src/quick_stack.rs`,
//! tip lineage 7da02f439): the engine below is copied verbatim — KEEP-ONE at
//! the union merge (g21's copy is the survivor). The net entry this lane
//! adds is `quick_stack_net_source` (the `ReadNetInventory` scratch shape,
//! `QuickStacking.cs:310-323`): the host's `85` arm reads the sender's slot
//! list, snapshots those slots from the `5`-fed inventory copy and runs
//! `transfer` + a slot-wise restore (`RestoreToPlayer`'s `netMode == 2`
//! arm re-sends one `5` per slot, `:356-359`).
//!
//! Structure mirrors the source: [`pack_quick_stackable_items`] is
//! `PackQuickStackableItems` (`:379-404`), [`transfer`] is `Transfer`
//! (`:406-461`) with the `DestinationHelper` metrics (`:14-98`) and the
//! `MatchingItemTypeDestinationList` first-free-slot lookup (`:100-185`).
//! The C# `QuickStackToNearbyInventories` (`:232-236`) is the banks-then-chests
//! entry; the port keeps its two halves as [`quick_stack_to_nearby_banks`] and
//! [`quick_stack_to_nearby_chests`], called in that order by the caller. No
//! `quick_stack_to_nearby_inventories` fn exists here.
//!
//! Faithfulness notes (W4-g21 batch 3):
//! * The C# `SourceInventory` holds live `Item` references; the port snapshots
//!   the source slots into a Vec and writes them back in `RestoreToPlayer`
//!   (`:345-365`) — behaviour-identical because the transfer only mutates the
//!   snapshot and the destinations, never the source slots in place.
//! * `Chest.VisualizeChestTransfer` / `IndicateBlockedChest` /
//!   `ItemSlot.IndicateBlockedSlot` are the particle/pulse visuals
//!   (`Chest.cs:318-339/:3582`, `ItemSlot.cs:555-558`) — the port has no
//!   ItemTransfer particle system, so they are no-ops (docs/ANALYSIS.md).
//! * The net arms (`SendQuickStackToNearbyChests` `:289-299`, `SyncSlot`
//!   `:91-97`, `RestoreToPlayer`'s `SendData(5)`) are single-player no-ops.
//! * `GetBanksInRangeOf`'s projectile-bank half (`NearbyChests.cs:33-58`, the
//!   Money Trough 525/960 + Void Lens 734) rides the unported interactive
//!   projectiles (hosts 24-27 stay deferred); the tile-bank half
//!   (`:59-83`, piggy 29 / safe 97 / defender 463 / void 491) is ported.
//!
//! KEEP-ONE MUTUAL RECEIPT (W4-g21 ↔ W4-g50, 2026-11-21): this file is the
//! CANONICAL engine (g21 batch 3, `c07c1eb95`). W4-g50's `1c023f0ad`
//! constants-copied it verbatim for the `85` QuickStackChests host arm and
//! records the mirror note on its side ("g21's copy is the survivor").
//! Verified by `git diff` g21-HEAD ↔ g50-tip: the engine body and all 6
//! `w4_g21_*` witnesses are byte-identical; g50's ONLY deltas are the net
//! extensions — the `pub(crate)` widenings (`SourceSlot`/`Dest`/`transfer`),
//! the `Dest.changed` SyncSlot ledger + its two `push` sites (`:540`/`:567`)
//! + the `chest_index`/`changed_slots` accessors, and three
//! `#[allow(dead_code)]` attrs. UNION RULE: keep THIS engine body + g21's
//! witnesses (dedupe g50's identical copies), graft g50's net-extension
//! hunks additively (its `netglue.rs::host_quick_stack` reads them). Note:
//! g50's module doc names a `quick_stack_net_source` entry that does not
//! exist as a fn on either tree — the `ReadNetInventory` scratch lives
//! inline in `netglue.rs::host_quick_stack` (g50 `:1751-1766`); the doc
//! name is a phantom, no code is owed. See ANALYSIS "The W4-g21 co-lane
//! receipts" §2.

use crate::item::{ItemSlot, EMPTY_SLOT};

/// `QuickStacking.GetCategory` (`QuickStacking.cs:227-230`) →
/// `ItemSorting.GetSortingLayerIndex`.
fn category(kind: u16) -> usize {
    crate::item_sorting::sorting_layer_index(kind)
}

/// `Item.CanStack` (`Item.cs:49865-49871`): same type AND same prefix.
fn can_stack(a: &ItemSlot, b: &ItemSlot) -> bool {
    a.kind == b.kind && a.prefix == b.prefix
}

fn is_air(s: &ItemSlot) -> bool {
    s.kind == 0 || s.count == 0
}

/// `PlayerItemSlotID.Bank4_0` (`PlayerItemSlotID.cs:185` = 700, the sum of the
/// preceding `AllocateSlots` rows): the first void-vault slot id.
pub(crate) const BANK4_0: usize = 700;

/// One source slot: its vanilla `PlayerItemSlotID` slot id (grid 0..50, coins
/// 50..54, ammo 54..58, void vault `Bank4_0 + j` = 700 + j) and the item
/// snapshot.
#[derive(Clone, Copy)]
pub(crate) struct SourceSlot {
    /// The `PlayerItemSlotID.SlotReference.SlotId` — the vanilla
    /// grid/coin/ammo numbering; the void vault rows start at `Bank4_0` (700).
    pub(crate) slot_id: usize,
    pub(crate) item: ItemSlot,
    /// `SourceInventory.transferBlocked[i]` (`:195`).
    pub(crate) blocked: bool,
}

/// `QuickStacking.DestinationHelper` (`QuickStacking.cs:14-98`): one non-empty
/// destination chest with its free-slot queue and per-category scores.
pub(crate) struct Dest<'a> {
    slots: &'a mut [ItemSlot],
    item_count: usize,
    locked: bool,
    transfer_blocked: bool,
    free_slots: Vec<usize>,
    free_start: usize,
    category_scores: Vec<usize>,
    /// `PositionedChest.position` — the chest centre (the particle anchor).
    #[allow(dead_code)]
    position: (f32, f32),
    /// `ChestIndex` (`:36-43`) — the world-chest store index (banks assert).
    chest_index: i32,
    /// W4-g50 net extension: the slots `FillStack`/`InsertIntoFreeSlot`
    /// touched — the C# fires `SyncSlot(slot)` at each write (`:540`/`:567`,
    /// the `SendData(32)` seam); the host arm replays them after the walk.
    changed: Vec<usize>,
}

impl<'a> Dest<'a> {
    /// `Reset` (`:49-64`) + the `BuildDestinationMetricsAndStackItems` free-slot
    /// and category-score pre-pass (`:476-486`).
    pub(crate) fn new(slots: &'a mut [ItemSlot], locked: bool, position: (f32, f32), chest_index: i32) -> Self {
        let item_count = slots.len();
        let mut free_slots = Vec::new();
        let mut category_scores = vec![0usize; crate::item_sorting::SETUP_LAYER_COUNT];
        for (i, s) in slots.iter().enumerate() {
            if is_air(s) {
                free_slots.push(i);
            } else {
                let c = category(s.kind);
                if c < category_scores.len() {
                    category_scores[c] += 1;
                }
            }
        }
        Self {
            slots,
            item_count,
            locked,
            transfer_blocked: false,
            free_slots,
            free_start: 0,
            category_scores,
            position,
            chest_index,
            changed: Vec::new(),
        }
    }
    /// The world-chest store index (`ChestIndex`, `:36-43`) — the g50 net
    /// arm's `SyncSlot`/blocked-list key.
    pub(crate) fn chest_index(&self) -> i32 {
        self.chest_index
    }
    /// The slots the transfer wrote, in write order (the `SyncSlot` sites)
    /// — the g50 host arm broadcasts one `32` per entry.
    pub(crate) fn changed_slots(&self) -> impl Iterator<Item = (usize, ItemSlot)> + '_ {
        self.changed.iter().map(|&i| (i, self.slots[i]))
    }
    /// `IsEmpty` (`:45`): every slot is free.
    fn is_empty(&self) -> bool {
        self.free_slots.len() == self.item_count
    }
    /// `HasFreeSlots` (`:47`).
    fn has_free(&self) -> bool {
        self.free_start < self.free_slots.len()
    }
    /// `TryGetCategoryScore` (`:76-84`): 0 scores answer false.
    fn category_score(&self, c: usize) -> Option<usize> {
        let s = self.category_scores.get(c).copied().unwrap_or(0);
        (s > 0).then_some(s)
    }
    /// `ConsumeFreeSlot` (`:86-89`).
    fn consume_free(&mut self) -> usize {
        let i = self.free_slots[self.free_start];
        self.free_start += 1;
        i
    }
}

/// `QuickStacking.PackQuickStackableItems` (`:379-389`) +
/// `AddQuickStackableItems` (`:391-404`): the storage rows 10..50 (the C#
/// `Inventory0 + 10`, 40 slots), then the void vault when `includeVoidBag` and
/// `useVoidBag`. Only non-air, non-favorited, non-coin stacks pack. The vault
/// rows carry the vanilla `PlayerItemSlotID.Bank4_0 + j` slot ids (700 + j,
/// `:386`), so the favorite predicate sees the same id space as C#
/// `item.favorited` (`:397`).
pub(crate) fn pack_quick_stackable_items(
    grid: &[ItemSlot; crate::item::INV],
    vault: Option<&[ItemSlot]>,
    fav: &dyn Fn(usize) -> bool,
) -> Vec<SourceSlot> {
    let mut out = Vec::new();
    for i in 10..50 {
        let s = grid[i];
        if !is_air(&s) && !fav(i) && !is_coin(s.kind) {
            out.push(SourceSlot { slot_id: i, item: s, blocked: false });
        }
    }
    if let Some(v) = vault {
        for (j, &s) in v.iter().enumerate() {
            let slot_id = BANK4_0 + j;
            if !is_air(&s) && !fav(slot_id) && !is_coin(s.kind) {
                out.push(SourceSlot { slot_id, item: s, blocked: false });
            }
        }
    }
    out
}

fn is_coin(kind: u16) -> bool {
    matches!(kind, 71 | 72 | 73 | 74)
}

/// `QuickStacking.FillStack` (`:528-541`): merge the source into a partial
/// destination stack up to its maxStack; the source turns to air at 0.
fn fill_stack(src: &mut ItemSlot, dest: &mut ItemSlot) {
    let max = crate::registry::max_stack(dest.kind);
    let num = (max - dest.count).min(src.count);
    dest.count += num;
    src.count -= num;
    if src.count == 0 {
        *src = EMPTY_SLOT;
    }
}

/// `QuickStacking.Consolidate` (`:543-560`): fold every later same-type source
/// stack into source `i` up to its maxStack.
fn consolidate(source: &mut [SourceSlot], i: usize) {
    let max = crate::registry::max_stack(source[i].item.kind);
    for j in (i + 1)..source.len() {
        if can_stack(&source[i].item, &source[j].item) {
            // A10-0060 / QuickStacking.cs:551: saturating room so an over-max
            // source stack (raw MP inventory) cannot underflow; num stays 0
            // and the over-max slot is left untouched instead of absorbing j.
            let num = max.saturating_sub(source[i].item.count).min(source[j].item.count);
            source[i].item.count += num;
            source[j].item.count -= num;
            if source[j].item.count == 0 {
                source[j].item = EMPTY_SLOT;
            }
        }
    }
}

/// `QuickStacking.InsertIntoFreeSlot` (`:562-568`): swap the source whole into
/// the destination's next free slot.
fn insert_into_free_slot(src: &mut ItemSlot, dest: &mut Dest<'_>) {
    let n = dest.consume_free();
    std::mem::swap(src, &mut dest.slots[n]);
    dest.changed.push(n); // `dest.SyncSlot(num)` (`:567`)
}

/// `QuickStacking.BuildDestinationMetricsAndStackItems` (`:476-511`): for each
/// occupied destination slot, merge every same-type source stack into it (a
/// locked destination blocks the source instead); the destination joins the
/// type's matching list when it still has free slots.
fn build_metrics_and_stack(
    source: &mut [SourceSlot],
    dest: &mut Dest<'_>,
    matching: &mut Vec<(u16, usize)>,
    dest_idx: usize,
) {
    for i in 0..dest.item_count {
        if is_air(&dest.slots[i]) {
            continue; // the free slots were queued in `Dest::new`
        }
        let dest_kind = dest.slots[i].kind;
        for j in 0..source.len() {
            if source[j].item.kind != dest_kind {
                continue;
            }
            if dest.locked {
                source[j].blocked = true;
                dest.transfer_blocked = true;
                continue;
            }
            let max = crate::registry::max_stack(dest.slots[i].kind);
            if can_stack(&source[j].item, &dest.slots[i]) && dest.slots[i].count < max {
                fill_stack(&mut source[j].item, &mut dest.slots[i]);
                dest.changed.push(i); // `FillStack`'s `dest.SyncSlot(slotIndex)` (`:540`)
                if is_air(&source[j].item) {
                    continue;
                }
            }
            // `destinationsForItemTypes.Add(item.type, dest)` (`:508`) — the
            // list dedupes by destination (`MatchingItemTypeDestinationList.Add`,
            // `:141-152`); the port keeps `(type, dest_idx)` pairs unique.
            if !matching.iter().any(|&(t, d)| t == dest_kind && d == dest_idx) {
                matching.push((dest_kind, dest_idx));
            }
        }
    }
}

/// `MatchingItemTypeDestinationList.Lookup` (`:168-184`): the first destination
/// for the type that still has free slots (the C# advances `firstEntryForType`
/// past the exhausted ones — the port scans the pairs in insertion order).
fn lookup_matching(matching: &[(u16, usize)], kind: u16, dests: &[Dest<'_>]) -> Option<usize> {
    matching
        .iter()
        .filter(|&&(t, _)| t == kind)
        .map(|&(_, d)| d)
        .find(|&d| dests[d].has_free())
}

/// `QuickStacking.TryGetBestDestinationForCategory` (`:513-526`): the free-slot
/// destination with the highest score for the category (strict `>` keeps the
/// first on ties).
fn best_for_category(c: usize, dests: &[Dest<'_>]) -> Option<usize> {
    let mut best: Option<usize> = None;
    let mut best_score = usize::MIN;
    for (d, dest) in dests.iter().enumerate() {
        if dest.has_free() {
            if let Some(score) = dest.category_score(c) {
                if score > best_score {
                    best = Some(d);
                    best_score = score;
                }
            }
        }
    }
    best
}

/// `QuickStacking.Transfer` (`:406-461`): the matching-type merge pass, then the
/// smart-stack category pass. Returns the blocked world-chest indices
/// (`_blockedChests`, `:452-460`).
pub(crate) fn transfer(source: &mut [SourceSlot], dests: &mut [Dest<'_>], smart_stack: bool) -> Vec<i32> {
    let mut matching: Vec<(u16, usize)> = Vec::new();
    for (d, dest) in dests.iter_mut().enumerate() {
        if !dest.is_empty() {
            build_metrics_and_stack(source, dest, &mut matching, d);
        }
    }
    // The matching-type pass (`:423-431`).
    for i in 0..source.len() {
        if !is_air(&source[i].item) {
            if let Some(d) = lookup_matching(&matching, source[i].item.kind, dests) {
                consolidate(source, i);
                insert_into_free_slot(&mut source[i].item, &mut dests[d]);
            }
        }
    }
    // The smart-stack pass (`:432-451`).
    if smart_stack {
        for j in 0..source.len() {
            if !is_air(&source[j].item) && !source[j].blocked {
                if let Some(d) = best_for_category(category(source[j].item.kind), dests) {
                    if dests[d].locked {
                        source[j].blocked = true;
                        dests[d].transfer_blocked = true;
                    } else {
                        consolidate(source, j);
                        insert_into_free_slot(&mut source[j].item, &mut dests[d]);
                    }
                }
            }
        }
    }
    dests
        .iter()
        .filter(|d| d.transfer_blocked)
        .map(|d| d.chest_index)
        .collect()
}

/// `QuickStacking.RestoreToPlayer` (`:345-365`): write every source snapshot
/// back to its slot (the blocked ones too — the C# restores them and pulses
/// the slot red, `ItemSlot.IndicateBlockedSlot`). Grid rows restore in place;
/// void-vault rows carry the vanilla `Bank4_0 + j` id (`700 + j`). Returns the
/// `transferBlocked` source slot ids so the caller can arm the blocked slot
/// pulses.
fn restore_to_player(
    source: &[SourceSlot],
    grid: &mut [ItemSlot; crate::item::INV],
    mut vault: Option<&mut [ItemSlot]>,
) -> Vec<usize> {
    let mut blocked_slots = Vec::new();
    for s in source {
        if s.blocked {
            blocked_slots.push(s.slot_id);
        }
        if s.slot_id < 50 {
            grid[s.slot_id] = s.item;
        } else if s.slot_id >= BANK4_0 {
            if let Some(v) = vault.as_deref_mut() {
                let j = s.slot_id - BANK4_0;
                if j < v.len() {
                    v[j] = s.item;
                } else {
                    debug_assert!(false, "void-vault slot id {} out of range", s.slot_id);
                }
            }
        } else {
            debug_assert!(false, "unexpected source slot id {}", s.slot_id);
        }
    }
    blocked_slots
}

/// The quick-stack destination set: the world chests in range (the banks are
/// handled separately by [`quick_stack_to_nearby_banks`]).
pub(crate) struct QuickStackInput<'a> {
    pub grid: &'a mut [ItemSlot; crate::item::INV],
    /// The void vault (`Player.bank4`) when `useVoidBag` — packed as source and
    /// restored, never a destination. Its rows carry the vanilla
    /// `PlayerItemSlotID.Bank4_0 + j` ids (700 + j), so [`Self::fav`] must
    /// answer them (the caller's vault favorites).
    pub vault: Option<&'a mut [ItemSlot]>,
    /// The favorite predicate keyed by the vanilla slot id: grid 0..58, void
    /// vault `Bank4_0 + j` (700 + j).
    pub fav: &'a dyn Fn(usize) -> bool,
    /// `(slots, locked, centre, store_index)` per in-range world chest, in
    /// `Main.chest[]` order (`NearbyChests.GetChestsInRangeOf`, `:10-31`).
    pub chests: Vec<(&'a mut [ItemSlot], bool, (f32, f32), i32)>,
    pub smart_stack: bool,
}

/// The full result of the `QuickStackToNearbyChests` single-player/host arm:
/// the blocked chest indices (`_blockedChests`), the changed chest slots the
/// `SyncSlot` `32` broadcasts cover, the packed source rows (the host `5`
/// restore fan-out) and the blocked source slot ids (`IndicateBlockedSlot`).
pub(crate) struct QuickStackChestsResult {
    pub(crate) blocked_chests: Vec<i32>,
    pub(crate) changed_chests: Vec<(i32, usize, ItemSlot)>,
    pub(crate) source: Vec<SourceSlot>,
    pub(crate) blocked_slots: Vec<usize>,
}

/// `QuickStacking.QuickStackToNearbyChests` (`:252-268`, the `netMode != 1`
/// `Transfer` + `IndicateBlockedChests` + `RestoreToPlayer` arm): pack the
/// storage rows (+ void vault), transfer into the in-range chests, restore the
/// leftovers, and return the feedback lists the caller replays.
#[allow(dead_code)] // the single-player entry is g21's button lane; g50 uses the net path
pub(crate) fn quick_stack_to_nearby_chests_full(input: QuickStackInput<'_>) -> QuickStackChestsResult {
    let QuickStackInput { grid, vault, fav, chests, smart_stack } = input;
    let mut source = pack_quick_stackable_items(grid, vault.as_deref(), fav);
    let mut dests: Vec<Dest<'_>> = chests
        .into_iter()
        .map(|(slots, locked, pos, idx)| Dest::new(slots, locked, pos, idx))
        .collect();
    let blocked_chests = transfer(&mut source, &mut dests, smart_stack);
    let mut changed_chests: Vec<(i32, usize, ItemSlot)> = Vec::new();
    for dest in &dests {
        let idx = dest.chest_index();
        for (slot, item) in dest.changed_slots() {
            changed_chests.push((idx, slot, item));
        }
    }
    let blocked_slots = restore_to_player(&source, grid, vault);
    QuickStackChestsResult { blocked_chests, changed_chests, source, blocked_slots }
}

/// `QuickStacking.QuickStackToNearbyChests` (`:252-268`, the single-player
/// `Transfer` + `RestoreToPlayer` arm): pack the storage rows (+ void vault),
/// transfer into the in-range chests, restore the leftovers. Returns the
/// blocked chest indices (the `IndicateBlockedChest` particle is a no-op).
#[allow(dead_code)] // the single-player entry is g21's button lane; g50 uses the net path
pub(crate) fn quick_stack_to_nearby_chests(input: QuickStackInput<'_>) -> Vec<i32> {
    quick_stack_to_nearby_chests_full(input).blocked_chests
}

/// `QuickStacking.QuickStackToNearbyBanks` (`:238-250`): MoveCoins into each
/// in-range bank, then pack the storage rows (NO void vault) and transfer into
/// the banks (never smart-stacked, never locked). The `MoveCoins` pre-pass is
/// the caller's (it owns the audio/rng); this fn runs the item transfer.
#[allow(dead_code)] // g21's button lane owns the caller
pub(crate) fn quick_stack_to_nearby_banks(
    grid: &mut [ItemSlot; crate::item::INV],
    fav: &dyn Fn(usize) -> bool,
    banks: Vec<&mut [ItemSlot]>,
) {
    let mut source = pack_quick_stackable_items(grid, None, fav);
    let mut dests: Vec<Dest<'_>> = banks
        .into_iter()
        .map(|slots| Dest::new(slots, false, (0.0, 0.0), -1))
        .collect();
    let _ = transfer(&mut source, &mut dests, false);
    let _ = restore_to_player(&source, grid, None);
}

/// `Player.Settings.CycleQuickStackMode` (`Player.cs:370-373`): the
/// QuickStack ↔ SmartStack toggle (the right-click arm, `Main.cs:42948-42954`).
#[allow(dead_code)] // g21's button lane owns the caller
pub(crate) fn cycle_quick_stack_mode(mode: i32) -> i32 {
    if mode == 0 { 1 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(kind: u16, count: u32) -> ItemSlot {
        ItemSlot { kind, name: "", count, prefix: 0 }
    }

    /// `Transfer`'s matching-type pass: a source stack merges into a partial
    /// destination stack of the same type, the overflow takes a free slot.
    #[test]
    fn w4_g21_transfer_merges_matching_types_then_fills_free_slots() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        grid[10] = slot(9, 50); // 50 wood
        let mut chest = [slot(9, 9900), EMPTY_SLOT, EMPTY_SLOT]; // wood maxStack 9999
        let blocked = quick_stack_to_nearby_chests(QuickStackInput {
            grid: &mut grid,
            vault: None,
            fav: &|_| false,
            chests: vec![(&mut chest[..], false, (0.0, 0.0), 0)],
            smart_stack: false,
        });
        assert!(blocked.is_empty());
        assert_eq!(chest[0].count, 9950, "the 50 wood merged into the partial stack");
        assert!(is_air(&grid[10]), "the source drained");
    }

    /// A non-matching type does NOT transfer without smart-stack (the C# only
    /// fills free slots for types the chest already holds).
    #[test]
    fn w4_g21_non_matching_type_stays_without_smart_stack() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        grid[10] = slot(9, 50);
        let mut chest = [slot(2, 10), EMPTY_SLOT]; // stone, not wood
        quick_stack_to_nearby_chests(QuickStackInput {
            grid: &mut grid,
            vault: None,
            fav: &|_| false,
            chests: vec![(&mut chest[..], false, (0.0, 0.0), 0)],
            smart_stack: false,
        });
        assert_eq!(grid[10].count, 50, "the wood stayed");
        assert!(is_air(&chest[1]), "no free-slot fill for a foreign type");
    }

    /// Smart-stack routes a foreign type into the chest whose category score
    /// is highest (`TryGetBestDestinationForCategory`).
    #[test]
    fn w4_g21_smart_stack_routes_by_category_score() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        grid[10] = slot(9, 50); // wood
        // Chest 0 holds stone (a different category), chest 1 holds wood.
        let mut c0 = [slot(2, 10), EMPTY_SLOT];
        let mut c1 = [slot(9, 10), EMPTY_SLOT];
        quick_stack_to_nearby_chests(QuickStackInput {
            grid: &mut grid,
            vault: None,
            fav: &|_| false,
            chests: vec![
                (&mut c0[..], false, (0.0, 0.0), 0),
                (&mut c1[..], false, (0.0, 0.0), 1),
            ],
            smart_stack: true,
        });
        // The wood merges into chest 1's partial wood stack (matching pass).
        assert_eq!(c1[0].count, 60);
        assert!(is_air(&grid[10]));
    }

    /// A locked destination blocks the matching source (the C# sets
    /// `transferBlocked` on both, `:494-499`).
    #[test]
    fn w4_g21_locked_chest_blocks_the_matching_source() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        grid[10] = slot(9, 50);
        let mut chest = [slot(9, 10), EMPTY_SLOT];
        let blocked = quick_stack_to_nearby_chests(QuickStackInput {
            grid: &mut grid,
            vault: None,
            fav: &|_| false,
            chests: vec![(&mut chest[..], true, (0.0, 0.0), 3)],
            smart_stack: false,
        });
        assert_eq!(blocked, vec![3], "the locked chest is reported");
        assert_eq!(grid[10].count, 50, "the source stayed (restored)");
        assert_eq!(chest[0].count, 10, "nothing merged into the locked chest");
    }

    /// The full outcome keeps the blocked slot id for the `IndicateBlockedSlot`
    /// pulse and the packed source rows for the host `5` fan-out.
    #[test]
    fn w4_g21_full_outcome_reports_blocked_slot_and_source() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        grid[10] = slot(9, 50);
        let mut chest = [slot(9, 10), EMPTY_SLOT];
        let out = quick_stack_to_nearby_chests_full(QuickStackInput {
            grid: &mut grid,
            vault: None,
            fav: &|_| false,
            chests: vec![(&mut chest[..], true, (0.0, 0.0), 3)],
            smart_stack: false,
        });
        assert_eq!(out.blocked_chests, vec![3]);
        assert_eq!(out.blocked_slots, vec![10], "the blocked grid slot is pulsed");
        assert_eq!(out.source.len(), 1);
        assert!(out.source[0].blocked);
        assert!(out.changed_chests.is_empty(), "a locked chest is never written");
    }

    /// Favorited and coin stacks never pack (`AddQuickStackableItems`, `:397`).
    #[test]
    fn w4_g21_favorited_and_coin_stacks_never_pack() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        grid[10] = slot(9, 50); // favorited
        grid[11] = slot(71, 50); // copper coin
        grid[12] = slot(2, 30); // plain stone
        let mut chest = [slot(2, 10), slot(9, 10), slot(71, 10), EMPTY_SLOT];
        quick_stack_to_nearby_chests(QuickStackInput {
            grid: &mut grid,
            vault: None,
            fav: &|i| i == 10,
            chests: vec![(&mut chest[..], false, (0.0, 0.0), 0)],
            smart_stack: true,
        });
        assert_eq!(grid[10].count, 50, "the favorited wood stayed");
        assert_eq!(grid[11].count, 50, "the coin stayed");
        assert!(is_air(&grid[12]), "the plain stone transferred");
    }

    /// `CycleQuickStackMode` toggles 0 ↔ 1.
    #[test]
    fn w4_g21_cycle_quick_stack_mode_toggles() {
        assert_eq!(cycle_quick_stack_mode(0), 1);
        assert_eq!(cycle_quick_stack_mode(1), 0);
    }

    /// The overflow arm: a partial merge (`FillStack`, `:528-541`) leaves a
    /// remainder, and `InsertIntoFreeSlot` (`:562-568`) puts the whole leftover
    /// stack into the destination's next free slot.
    #[test]
    fn w4_g21_transfer_overflow_takes_the_free_slot() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        grid[10] = slot(9, 50); // 50 wood
        // Room for 19 only (wood maxStack 9999): the other 31 must move whole.
        let mut chest = [slot(9, 9980), EMPTY_SLOT];
        let blocked = quick_stack_to_nearby_chests(QuickStackInput {
            grid: &mut grid,
            vault: None,
            fav: &|_| false,
            chests: vec![(&mut chest[..], false, (0.0, 0.0), 0)],
            smart_stack: false,
        });
        assert!(blocked.is_empty());
        assert_eq!(chest[0].count, 9999, "the partial stack filled to maxStack");
        assert_eq!(chest[1].kind, 9);
        assert_eq!(chest[1].count, 31, "the overflow took the free slot");
        assert!(is_air(&grid[10]), "the source drained");
    }

    /// The smart-stack pass alone: a type the chest does not hold reaches a free
    /// slot through `TryGetBestDestinationForCategory` (`:513-526`). Dirt and
    /// stone are both `Last - Tiles (Common), Walls`, so the stone score routes
    /// the source even though no stone stack exists to merge into.
    #[test]
    fn w4_g21_smart_stack_routes_a_foreign_type_to_a_free_slot() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        grid[10] = slot(3, 99); // stone block — no stone in the chest
        let mut chest = [slot(2, 10), EMPTY_SLOT]; // dirt block only
        quick_stack_to_nearby_chests(QuickStackInput {
            grid: &mut grid,
            vault: None,
            fav: &|_| false,
            chests: vec![(&mut chest[..], false, (0.0, 0.0), 0)],
            smart_stack: true,
        });
        assert_eq!(chest[0].count, 10, "the dirt stack is untouched");
        assert_eq!(chest[1].kind, 3, "the stone took the free slot");
        assert_eq!(chest[1].count, 99);
        assert!(is_air(&grid[10]));
    }

    /// `Consolidate` (`:543-560`) with a live item: two source wood stacks, the
    /// partial merge drains only one of them, and the later stack folds into the
    /// first before `InsertIntoFreeSlot` moves the combined count.
    #[test]
    fn w4_g21_consolidate_folds_a_second_source_stack() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        grid[10] = slot(9, 50); // first wood stack
        grid[11] = slot(9, 30); // second wood stack, same type
        // Room for 1 only: the first stack keeps 49, and grid[11]'s 30 folds
        // into it (79) before the free-slotted move.
        let mut chest = [slot(9, 9998), EMPTY_SLOT];
        quick_stack_to_nearby_chests(QuickStackInput {
            grid: &mut grid,
            vault: None,
            fav: &|_| false,
            chests: vec![(&mut chest[..], false, (0.0, 0.0), 0)],
            smart_stack: false,
        });
        assert_eq!(chest[0].count, 9999, "the partial stack filled to maxStack");
        assert_eq!(chest[1].kind, 9);
        assert_eq!(chest[1].count, 79, "both source stacks consolidated into one");
        assert!(is_air(&grid[10]), "the source drained");
        assert!(is_air(&grid[11]), "the second source drained");
    }

    /// `PackQuickStackableItems` (`QuickStacking.cs:386`) packs the void vault
    /// under the vanilla `PlayerItemSlotID.Bank4_0` (700) ids, not 58.
    #[test]
    fn void_vault_rows_use_vanilla_bank4_slot_ids() {
        let grid = [EMPTY_SLOT; crate::item::INV];
        let mut vault = [EMPTY_SLOT; 3];
        vault[1] = slot(9, 50);
        let packed = pack_quick_stackable_items(&grid, Some(&vault[..]), &|_| false);
        assert_eq!(packed.len(), 1);
        assert_eq!(BANK4_0, 700, "PlayerItemSlotID.Bank4_0 (:185)");
        assert_eq!(packed[0].slot_id, 701, "vault[1] is Bank4_0 + 1");
    }

    /// A starred void-bag item is skipped (`item.favorited`, `:397`) and the
    /// un-favorited vault rows restore back into their own vault index.
    #[test]
    fn favorited_void_vault_item_is_not_packed_and_others_restore() {
        let mut grid = [EMPTY_SLOT; crate::item::INV];
        let mut vault = [EMPTY_SLOT; 3];
        vault[0] = slot(9, 50); // starred vault wood
        vault[1] = slot(2, 30); // vault stone (chest holds stone)
        vault[2] = slot(3, 99); // vault stone block (no destination)
        let mut chest = [slot(2, 10), EMPTY_SLOT, EMPTY_SLOT];
        quick_stack_to_nearby_chests(QuickStackInput {
            grid: &mut grid,
            vault: Some(&mut vault[..]),
            fav: &|i| i == BANK4_0, // the caller maps stars to Bank4_0 + j
            chests: vec![(&mut chest[..], false, (0.0, 0.0), 0)],
            smart_stack: false,
        });
        assert_eq!(vault[0].count, 50, "the starred vault wood stayed");
        assert!(is_air(&vault[1]), "the vault stone transferred");
        assert_eq!(chest[0].count, 40, "the stone merged into the chest stack");
        assert_eq!(vault[2].kind, 3, "the unreachable block restored to vault[2]");
        assert_eq!(vault[2].count, 99);
        assert!(grid.iter().all(is_air), "the grid was untouched");
    }

    /// A10-0060 / `QuickStacking.cs:551`: an over-max first stack (raw MP
    /// inventory) must not underflow `max - count` in `Consolidate`; it stays
    /// untouched and the later stack is not absorbed (release wrap bug).
    #[test]
    fn a10_0060_consolidate_over_max_stack_does_not_underflow() {
        let base = slot(9, 0);
        let max = crate::registry::max_stack(base.kind);
        let mut source = [
            SourceSlot { slot_id: 10, item: slot(9, max + 1), blocked: false },
            SourceSlot { slot_id: 11, item: slot(9, 30), blocked: false },
        ];
        consolidate(&mut source, 0);
        assert_eq!(source[0].item.count, max + 1, "over-max stack is left as-is");
        assert_eq!(source[1].item.count, 30, "the later stack is not absorbed");
        // Normal partial room still merges and clamps at max.
        let mut source = [
            SourceSlot { slot_id: 10, item: slot(9, max - 9), blocked: false },
            SourceSlot { slot_id: 11, item: slot(9, 30), blocked: false },
        ];
        consolidate(&mut source, 0);
        assert_eq!(source[0].item.count, max, "merged count is clamped to max");
        assert_eq!(source[1].item.count, 21, "overflow stays in the later stack");
    }
}
