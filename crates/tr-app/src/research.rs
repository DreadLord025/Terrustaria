//! The Journey research — `CreativeItemSacrificesCatalog.cs` +
//! `ItemsSacrificedUnlocksTracker.cs`: the sacrifice caps (the generated
//! `creative_sacrifices::SACRIFICES` table, the name → the count) and the
//! per-item sacrificed counts. The counts persist through the `.plr`
//! `creativeTracker` block (`Player.cs:54911`/`:55696-55699` →
//! `ItemsSacrificedUnlocksTracker.Save`/`Load`, `:157-196`): the
//! `(persistentId, count)` string pairs the W4-f44 serialization seam
//! carries (`player_file::PlayerFileWrite.research` /
//! `PlayerFile.research`, the same `Vec<(String, i32)>` shape). The
//! persistent id IS the ItemID const name (`ContentSamples.
//! ItemPersistentIdsByNetIds`, the generated `ItemName` table's key) —
//! the port's `itemdata::NAMES` row, the same string the sacrifice caps
//! table keys on once the `CreativeResearchItemPersistentIdOverride`
//! alias remap (`ContentSamples.cs:904-915`) has run.

use crate::creative_sacrifices::SACRIFICES;

/// `ContentSamples.CreativeResearchItemPersistentIdOverride`
/// (`ContentSamples.cs:904-915`, `FillResearchItemOverrides`; filled after
/// the persistent-id maps, `:897`, so the table is live): the 16 alias
/// sacrifice ids mapped to the item whose research they credit. Every
/// research entry point remaps first — `GetSacrificeCount`
/// (`ItemsSacrificedUnlocksTracker.cs:41-44`), `TryGetSacrificeNumbers`
/// (`:79-82`), `RegisterItemSacrifice` (`:118-121`) and `Load` (`:184-187`)
/// — so sacrificing a ClosedVoidBag (5325) researches a VoidLens (4131).
/// Sorted by alias id for the binary search.
const RESEARCH_ID_OVERRIDES: [(u16, u16); 16] = [
    (2611, 5526),
    (5325, 4131),
    (5329, 5324),
    (5330, 5324),
    (5358, 5437),
    (5359, 5437),
    (5360, 5437),
    (5361, 5437),
    (5391, 4346),
    (5453, 4767),
    (5454, 5309),
    (5455, 5323),
    (6169, 6168),
    (6193, 6168),
    (6194, 6168),
    (6195, 6190),
];

/// The `CreativeResearchItemPersistentIdOverride` remap: the alias id in,
/// the credited item id out (`itemId = value` at the four C# sites above).
fn remap_research_id(item_id: u16) -> u16 {
    match RESEARCH_ID_OVERRIDES.binary_search_by_key(&item_id, |&(alias, _)| alias) {
        Ok(idx) => RESEARCH_ID_OVERRIDES[idx].1,
        Err(_) => item_id,
    }
}

/// The canonical persistent id of a loaded `(persistentId, count)` row
/// (`ItemsSacrificedUnlocksTracker.Load`, `ItemsSacrificedUnlocksTracker.cs:
/// 182-193`): `ContentSamples.ItemNetIdsByPersistentIds` (the port's `NAMES`
/// reverse lookup) -> `CreativeResearchItemPersistentIdOverride` remap
/// (`:184-187`) -> re-key to the credited item's persistent id
/// (`ItemPersistentIdsByNetIds`, `:189-192`). An unknown id stays verbatim
/// (`:194`).
pub(crate) fn canonical_persistent_id(name: &str) -> &str {
    let Some(id) = crate::itemdata::NAMES
        .iter()
        .position(|n| *n == name)
        .map(|id| remap_research_id(id as u16) as usize)
    else {
        return name;
    };
    crate::itemdata::NAMES.get(id).copied().unwrap_or(name)
}

/// `_sacrificeCountByItemPersistentId[key] = value` (`ItemsSacrificedUnlocksTracker
/// .cs:194`): the dictionary write is last-wins on an existing key and keeps
/// the first-insertion slot for a new one (the ordered-list stand-in for the
/// C# dictionary; `Save` `:160` writes each unique key once).
pub(crate) fn upsert_research_row(rows: &mut Vec<(String, i32)>, key: &str, value: i32) {
    for (row_key, row_value) in rows.iter_mut() {
        if row_key == key {
            *row_value = value;
            return;
        }
    }
    rows.push((key.to_string(), value));
}

/// `TryGetSacrificeCountCapToUnlockInfiniteItems` (`:95-102`): the item
/// id's needed count via the ItemID const name, after the
/// `CreativeResearchItemPersistentIdOverride` remap (`:79-82`).
pub fn sacrifice_cap(item_id: u16) -> Option<u32> {
    let item_id = remap_research_id(item_id);
    let name = crate::itemdata::NAMES.get(item_id as usize)?;
    let idx = SACRIFICES.binary_search_by(|(n, _)| (*n).cmp(name)).ok()?;
    Some(SACRIFICES[idx].1)
}

/// `ItemsSacrificedUnlocksTracker`: the per-item sacrificed counts.
#[derive(Clone, Debug, Default)]
pub struct ResearchTracker {
    counts: Vec<(u16, i32)>,
    /// `_sacrificeCountByItemPersistentId` (`ItemsSacrificedUnlocksTracker
    /// .cs:13`): the raw `(persistentId, count)` rows the `.plr` carries.
    /// The C# `Save` writes this dictionary in full (`:157-169`), including
    /// the 0 / negative rows and the names without a net id that `Load`
    /// (`:171-196`) and `SetSacrificeCountDirectly` (`:146-155`) can store.
    /// `counts` is the derived raw i32 cache (`_sacrificesCountByItemIdCache`,
    /// keeping the C# raw int including negative loaded rows); this vec keeps
    /// the file rows verbatim.
    rows: Vec<(String, i32)>,
    /// `_newlyUnlocked` (`ItemsSacrificedUnlocksTracker.cs:19`): the kinds
    /// whose research just completed, until the duplication grid's hover
    /// clears them (`UICreativeItemGrid.cs:28`).
    newly: Vec<u16>,
    /// `_unlockedByTeammate` (`ItemsSacrificedUnlocksTracker.cs:17`): the
    /// item id → teammate name credit the tooltip's context-29 arm prints
    /// (`TryGetTeammateUnlockCredit` `:111-114`, `Main.cs:21745-21749`).
    /// Written by `RegisterItemSacrifice` (`:138-142`) when a teammate's
    /// sacrifice completes the item (`any_new_unlocks_from_teammates` arms
    /// alongside it); the net report caller is unported, single-player inert.
    unlocked_by_teammate: Vec<(u16, String)>,
    /// `AnyNewUnlocksFromTeammates` (`ItemsSacrificedUnlocksTracker.cs:21`):
    /// armed when a teammate's sacrifice completes an item (`:140`), cleared
    /// by `DismissNewlyUnlockedFromTeamMatesIcon` (`:25-28`) and `Reset`
    /// (`:212`). Not persisted (`Save` writes a literal `false`, `:159`).
    any_new_unlocks_from_teammates: bool,
    /// `LastEditId` (`ItemsSacrificedUnlocksTracker.cs:23`,
    /// `MarkContentsDirty` `:222-225`): bumps on every successful
    /// registration / reset — the `CheckResearchAchievement` version gate
    /// (`AchievementsHelper.cs:389-392`). Not persisted (the C# save carries
    /// only the count pairs).
    last_edit_id: u32,
    /// The duplication grid's sorted snapshot — C#
    /// `UICreativeInfiniteItemsDisplay._itemList`
    /// (`UICreativeInfiniteItemsDisplay.cs:73`), which only `UpdateContents`
    /// (`:564-577`) rebuilds: on a tracker `LastEditId` change (`:542-547`), a
    /// filter click (`:559-562`) or a search edit (`:579-583`). The hover
    /// `ClearNewlyResearchedStatus` (`:106-109`) removes the flag without
    /// bumping `LastEditId`, so the sorted order holds until the next rebuild.
    /// `ui::journey::grid_items` fills it lazily, keyed on
    /// `(LastEditId, active filter, search)`; the cache lives on the tracker
    /// so a swapped tracker instance starts empty (`_lastTrackerCheckedForEdits`
    /// `:537-541`).
    grid_snapshot: std::cell::RefCell<Option<(i32, Option<usize>, String, Vec<u16>)>>,
}

impl ResearchTracker {
    /// `_sacrificeCountByItemPersistentId[name] = value` — the dictionary
    /// write is last-wins (`RegisterItemSacrifice` `:132`,
    /// `SetSacrificeCountDirectly` `:149`, `Load` `:194`).
    fn write_row(&mut self, name: &str, count: i32) {
        for (row_name, row_count) in self.rows.iter_mut() {
            if row_name.as_str() == name {
                *row_count = count;
                return;
            }
        }
        self.rows.push((name.to_string(), count));
    }

    /// `ItemsSacrificedUnlocksTracker.RegisterItemSacrifice`
    /// (`ItemsSacrificedUnlocksTracker.cs:116-144`): the count clamps at the
    /// catalog cap (`Math.Min(value3 + amount, amountNeeded)`, `:131`), a
    /// capless kind or an already-full row registers nothing (`:122-130`),
    /// and reaching the cap marks the kind newly-unlocked (`:135-137`). The
    /// alias remap (`:118-121`) runs before the catalog/persistent lookups.
    pub fn register_sacrifice(&mut self, item_id: u16, stack: u32) {
        self.register_sacrifice_inner(item_id, stack, None);
    }

    /// `RegisterItemSacrifice(itemId, amount, player.name)` — the
    /// `NetCreativeUnlocksPlayerReportModule.cs:31` caller's seam (A10-0064):
    /// a teammate's reported sacrifice rides the same cap gate as a local
    /// one; the credit and `AnyNewUnlocksFromTeammates` are written ONLY
    /// when THIS call completes the item (`ItemsSacrificedUnlocksTracker.cs:
    /// 135-143`), never on partial progress or an already-full row (`:127-130`).
    /// Called by the client/host module-7 arm (`app/netmodules.rs`, A09-0151).
    pub fn register_teammate_unlock(&mut self, item_id: u16, stack: u32, teammate_name: &str) {
        self.register_sacrifice_inner(item_id, stack, Some(teammate_name));
    }

    fn register_sacrifice_inner(&mut self, item_id: u16, stack: u32, teammate_name: Option<&str>) {
        let item_id = remap_research_id(item_id); // `:118-121`
        let Some(cap) = sacrifice_cap(item_id) else {
            return; // `:122-125` — no catalog row, no registration
        };
        let have = self.sacrificed(item_id); // raw int (`:126`)
        let cap = cap as i32;
        if have >= cap {
            return; // `:127-130`
        }
        // `value3 = Math.Min(value3 + amount, amountNeeded)` (`:131`) — the
        // raw base means a negative loaded row needs more to reach the cap.
        let total = have
            .saturating_add(stack.min(i32::MAX as u32) as i32)
            .min(cap);
        let mut found = false;
        for (eid, count) in self.counts.iter_mut() {
            if *eid == item_id {
                *count = total;
                found = true;
                break;
            }
        }
        if !found {
            self.counts.push((item_id, total));
        }
        if let Some(name) = crate::itemdata::NAMES.get(item_id as usize) {
            self.write_row(name, total); // `:132`
        }
        self.last_edit_id = self.last_edit_id.wrapping_add(1); // `MarkContentsDirty` (`:134`)
        if total >= cap {
            if !self.newly.contains(&item_id) {
                self.newly.push(item_id); // `:135-137`
            }
            if let Some(teammate_name) = teammate_name {
                // `:138-142` — A10-0064: the teammate credit + flag live
                // inside the completion arm, not on every call.
                self.any_new_unlocks_from_teammates = true;
                if let Some((_, name)) = self
                    .unlocked_by_teammate
                    .iter_mut()
                    .find(|(id, _)| *id == item_id)
                {
                    *name = teammate_name.to_string();
                } else {
                    self.unlocked_by_teammate
                        .push((item_id, teammate_name.to_string()));
                }
            }
        }
    }

    /// `SetSacrificeCountDirectly` (`ItemsSacrificedUnlocksTracker.cs:146-155`):
    /// the server's authoritative row (`NetCreativeUnlocksModule.cs:19-22` —
    /// `Main.LocalPlayerCreativeTracker.ItemSacrifices.SetSacrificeCountDirectly(
    /// persistentId, sacrificeCount)`). The count clamps to
    /// `Utils.Clamp(sacrificeCount, 0, 9999)` (`:148`), the persistent row is
    /// always written (`:149`), and the net-id cache is touched only when
    /// `ItemNetIdsByPersistentIds` resolves the name — that arm alone calls
    /// `MarkContentsDirty` (`:151-154`). Unlike `Load` (`:184-187`) and
    /// `RegisterItemSacrifice` (`:118-121`) there is NO alias remap here: the
    /// C# keys `_sacrificeCountByItemPersistentId` with the wire's persistent
    /// id verbatim. Called by the module-5 client arm (`app/netmodules.rs`,
    /// A09-0151; `NetCreativeUnlocksModule.cs:23-26`).
    pub fn set_sacrifice_count_directly(&mut self, name: &str, count: i32) {
        let value = count.clamp(0, 9999); // `Utils.Clamp(sacrificeCount, 0, 9999)` (`:148`)
        self.write_row(name, value); // `:149` — last-wins dictionary write
        let Some(id) = crate::itemdata::NAMES
            .iter()
            .position(|n| *n == name)
            .map(|id| id as u16) // `ItemNetIdsByPersistentIds.TryGetValue` (`:150`)
        else {
            return; // an unresolvable name keeps only its persistent row
        };
        let cached = value; // the port's raw i32 cache; 0..=9999 is exact
        let mut found = false;
        for (eid, c) in self.counts.iter_mut() {
            if *eid == id {
                *c = cached;
                found = true;
                break;
            }
        }
        if !found {
            self.counts.push((id, cached));
        }
        self.last_edit_id = self.last_edit_id.wrapping_add(1); // `MarkContentsDirty` (`:154`)
    }

    /// `IsNewlyResearched` (`ItemsSacrificedUnlocksTracker.cs:101-104`).
    pub fn is_newly_researched(&self, item_id: u16) -> bool {
        self.newly.contains(&item_id)
    }

    /// `ClearNewlyResearchedStatus` (`:106-109`) — the duplication grid's
    /// hover calls it (`UICreativeItemGrid.cs:28`).
    pub fn clear_newly_researched(&mut self, item_id: u16) {
        self.newly.retain(|&id| id != item_id);
    }

    /// `TryGetTeammateUnlockCredit` (`ItemsSacrificedUnlocksTracker.cs:111-114`):
    /// the raw `item_id` key (no override remap here; `RegisterItemSacrifice`
    /// `:118-121` stored under the remapped id). The tooltip's context-29
    /// arm prints `CommonItemTooltip.ItemUnlockedByTeammate` (`Main.cs:21745-21749`).
    pub fn teammate_unlock_credit(&self, item_id: u16) -> Option<&str> {
        self.unlocked_by_teammate
            .iter()
            .find(|(id, _)| *id == item_id)
            .map(|(_, name)| name.as_str())
    }

    /// `AnyNewUnlocksFromTeammates` (`ItemsSacrificedUnlocksTracker.cs:21`):
    /// armed by a teammate's completing sacrifice (`:140`).
    #[allow(dead_code)] // the notification-icon callers (CreativeUI.cs:172, UICreativePowersMenu.cs:486) are unported
    pub fn any_new_unlocks_from_teammates(&self) -> bool {
        self.any_new_unlocks_from_teammates
    }

    /// `DismissNewlyUnlockedFromTeamMatesIcon` (`ItemsSacrificedUnlocksTracker.cs:25-28`):
    /// clears the flag only — `_unlockedByTeammate` stays.
    #[allow(dead_code)] // the powers-menu dismiss caller (UICreativePowersMenu.cs:445) is unported
    pub fn dismiss_newly_unlocked_from_teammates_icon(&mut self) {
        self.any_new_unlocks_from_teammates = false;
    }

    /// `_sacrificesCountByItemIdCache`'s raw read, keyed by the credited net
    /// id — `GetSacrificeCount` (`:39-47`) remaps first, so every caller here
    /// remaps at its own entry point. The C# cache holds the raw `int` from
    /// `Load` (`:188`), including negative rows; it is never clamped on read.
    pub fn sacrificed(&self, item_id: u16) -> i32 {
        for (eid, count) in &self.counts {
            if *eid == item_id {
                return *count;
            }
        }
        0
    }

    /// The full research: the sacrificed total reaches the cap (`:92-99`,
    /// `TryGetSacrificeNumbers` then the compare; the items without a cap row
    /// stay unresearchable). The alias remap rides `sacrifice_numbers`
    /// (`:79-82`).
    pub fn is_fully_researched(&self, item_id: u16) -> bool {
        match self.sacrifice_numbers(item_id) {
            Some((have, cap)) => have >= cap,
            None => false,
        }
    }

    /// `ForEachItemWithResearchProgress` (`ItemsSacrificedUnlocksTracker.cs:47-55`):
    /// every item whose sacrificed count is positive — the duplication grid's
    /// roster (`UICreativeInfiniteItemsDisplay.UpdateContents:536-549`).
    pub fn items_with_progress(&self) -> impl Iterator<Item = u16> + '_ {
        self.counts
            .iter()
            .filter(|(_, count)| *count > 0)
            .map(|(id, _)| *id)
    }

    pub fn reset(&mut self) {
        self.counts.clear();
        self.rows.clear(); // `_sacrificeCountByItemPersistentId.Clear()` (`:211`)
        self.newly.clear(); // `Reset` (`:208-216`)
        self.unlocked_by_teammate.clear(); // `_unlockedByTeammate.Clear()` (`:213`)
        self.any_new_unlocks_from_teammates = false; // `AnyNewUnlocksFromTeammates = false` (`:212`)
        self.last_edit_id = self.last_edit_id.wrapping_add(1); // `MarkContentsDirty` (`:215`)
    }

    /// `LastEditId` (`ItemsSacrificedUnlocksTracker.cs:23`): the edit version
    /// the research-achievement gate compares (`AchievementsHelper.cs:389`).
    pub fn last_edit_id(&self) -> i32 {
        self.last_edit_id as i32
    }

    /// [`crate::ui::journey::grid_items`]'s snapshot seam: returns the cached
    /// `_itemList` when `key` (`(LastEditId, active filter, search)`) matches,
    /// else runs `rebuild` and stores its result.
    pub(crate) fn grid_cache_get_or_build(
        &self,
        key: (i32, Option<usize>, String),
        rebuild: impl FnOnce() -> Vec<u16>,
    ) -> Vec<u16> {
        let mut slot = self.grid_snapshot.borrow_mut();
        if let Some((edit, active, search, items)) = slot.as_ref() {
            if *edit == key.0 && *active == key.1 && search.as_str() == key.2.as_str() {
                return items.clone();
            }
        }
        let items = rebuild();
        *slot = Some((key.0, key.1, key.2, items.clone()));
        items
    }

    /// `CountFullyResearchedItems` (`ItemsSacrificedUnlocksTracker.cs:60-75`):
    /// `(fullyResearchedItems, allItems)` over the whole `ItemID.Count` walk —
    /// every catalog-capped kind counts toward `allItems` (the capless kinds
    /// answer `TryGetSacrificeNumbers` false), the ones at the cap toward the
    /// fully set. The port walks its `NAMES` id space (the same `ItemID.Count`
    /// 6196 rows); the alias remap (`:79-82`) is applied per id, so an alias
    /// id is counted against the credited item's cap exactly like the C#.
    pub fn count_fully_researched(&self) -> (u32, u32) {
        let mut full = 0u32;
        let mut all = 0u32;
        for id in 0..crate::itemdata::NAMES.len() as u16 {
            if let Some((have, cap)) = self.sacrifice_numbers(id) {
                all += 1;
                if have >= cap {
                    full += 1;
                }
            }
        }
        (full, all)
    }

    /// `ItemsSacrificedUnlocksTracker.Save` (`ItemsSacrificedUnlocksTracker.cs:
    /// 157-169`): the `(persistentId, count)` pairs the `.plr`
    /// `creativeTracker` block carries (`Player.cs:54911`). The persistent
    /// id is the ItemID const name (`ContentSamples.ItemPersistentIdsByNetIds`
    /// — the port's `itemdata::NAMES` row). The C# writes
    /// `_sacrificeCountByItemPersistentId` in full, so the 0 / negative rows
    /// and the names no longer in the catalog ride too. The W4-f44 seam
    /// (`player_file::PlayerFileWrite.research`) owns the byte write: the
    /// literal `false` flag + the i32 count + the (string, i32) pairs.
    pub fn save_pairs(&self) -> Vec<(String, i32)> {
        self.rows.clone()
    }

    /// `ItemsSacrificedUnlocksTracker.Load` (`:171-196`): the
    /// `(persistentId, count)` pairs land on the net-id cache through the
    /// persistent-id → net-id map (`ContentSamples.ItemNetIdsByPersistentIds`
    /// — the port's `NAMES` reverse lookup). An unknown id keeps its string
    /// row in the C# (the `_sacrificeCountByItemPersistentId` dictionary,
    /// `:194`) and rides the next `Save`; the tracker's cache never sees it
    /// (the count has no item to attach to — the documented deviation,
    /// ANALYSIS). The `CreativeResearchItemPersistentIdOverride` remap
    /// (`:184-187`) is applied to the resolved net id and the row is re-keyed
    /// to the credited item's persistent id (`:189-192`).
    ///
    /// The C# `Load` always fills a FRESHLY constructed tracker
    /// (`Player.cs:55793` `new Player()` → ctor `:56818`
    /// `creativeTracker = new CreativeUnlocksTracker()`,
    /// `CreativeUnlocksTracker.cs:7`'s `new ItemsSacrificedUnlocksTracker()`),
    /// so it replaces the contents rather than merging: a second character
    /// selected in the same process never inherits the first one's rows, and
    /// the fresh tracker's `LastEditId` starts at 0
    /// (`ItemsSacrificedUnlocksTracker.cs:36`). The port mirrors that by
    /// clearing the three collections and resetting `last_edit_id` to 0;
    /// unlike `Reset` (`:208-216`) the load does NOT call
    /// `MarkContentsDirty`.
    pub fn load_pairs(&mut self, pairs: &[(String, i32)]) {
        self.counts.clear(); // `_sacrificesCountByItemIdCache` starts empty
        self.rows.clear(); // `_sacrificeCountByItemPersistentId` starts empty
        self.newly.clear(); // `_newlyUnlocked` starts empty
        self.unlocked_by_teammate.clear(); // fresh tracker ctor (`:30-37`)
        self.any_new_unlocks_from_teammates = false; // fresh tracker ctor (`:30-37`)
        self.last_edit_id = 0; // fresh tracker ctor (`ItemsSacrificedUnlocksTracker.cs:36`)
        // A5-C0483: a fresh C# tracker also starts with an empty `_itemList`
        // (`UICreativeInfiniteItemsDisplay.cs:537-547` resets
        // `_lastCheckedVersionForEdits = -1` on the tracker identity swap and
        // rebuilds in `UpdateContents`, `:564-577`). The port reuses one
        // `ResearchTracker`, so the cached grid snapshot must be dropped here:
        // otherwise a snapshot built for the previous character at
        // `LastEditId == 0` would collide with the fresh tracker's key
        // `(0, active filter, search)` and show the old character's items.
        *self.grid_snapshot.borrow_mut() = None;
        for (name, count) in pairs {
            // The net-id reverse lookup: the NAMES row whose string matches.
            let Some(id) = crate::itemdata::NAMES
                .iter()
                .position(|n| *n == name.as_str())
                .map(|id| remap_research_id(id as u16)) // `:184-187`
            else {
                // The unknown-id row stays in the persistent dictionary
                // (`:194`); the cache never sees it.
                self.write_row(name, *count);
                continue;
            };
            // `_sacrificesCountByItemIdCache[value2] = value;` (`:188`) stores
            // the raw C# int, including negative rows (no clamp).
            let cached = *count;
            let mut found = false;
            for (eid, c) in self.counts.iter_mut() {
                if *eid == id {
                    *c = cached;
                    found = true;
                    break;
                }
            }
            if !found {
                self.counts.push((id, cached));
            }
            // The persistent row is re-keyed to the credited item's name
            // (`:189-192`) and kept verbatim (`:194`).
            let row_name = crate::itemdata::NAMES
                .get(id as usize)
                .copied()
                .unwrap_or(name.as_str());
            self.write_row(row_name, *count);
        }
    }

    /// `ItemsSacrificedUnlocksTracker.TryGetSacrificeNumbers`
    /// (`ItemsSacrificedUnlocksTracker.cs:75-86`): `(have, needed)` when the
    /// catalog carries the item, `None` for the capless kinds (the UI prints
    /// "X" for them, `UICreativeInfiniteItemsDisplay.cs:426-429`). The c24
    /// Journey-UI port's accessor — the tooltip's research rows read it
    /// (`Main.cs:21736-21744`, the W4-f28 contract). The alias remap
    /// (`:79-82`) runs before both lookups.
    ///
    /// The public signature stays `u32` for the `have >= cap` compares
    /// (`is_fully_researched`/`count_fully_researched`); the C# returns the raw
    /// cache `int`, so the Journey UI and the sacrifice click paths read
    /// [`Self::sacrifice_numbers_raw`] instead (a negative loaded row prints
    /// and remembers the raw int, `UICreativeInfiniteItemsDisplay.cs:445/:460`).
    pub fn sacrifice_numbers(&self, item_id: u16) -> Option<(u32, u32)> {
        let item_id = remap_research_id(item_id); // `:79-82`
        let cap = sacrifice_cap(item_id)?;
        Some((self.sacrificed(item_id).max(0) as u32, cap))
    }

    /// `ItemsSacrificedUnlocksTracker.TryGetSacrificeNumbers`
    /// (`ItemsSacrificedUnlocksTracker.cs:77-90`) with the raw cached `int`
    /// (`Load` `:188` stores negative rows unclamped, `:88` returns them
    /// as-is). `(have, needed)` or `None` for the capless kinds.
    pub fn sacrifice_numbers_raw(&self, item_id: u16) -> Option<(i32, u32)> {
        let item_id = remap_research_id(item_id); // `:79-82`
        let cap = sacrifice_cap(item_id)?;
        Some((self.sacrificed(item_id), cap))
    }
}

/// The Journey research tooltip row's context whitelist
/// (`Main.cs:21736`'s seventeen `tooltipContext` compares): the inventory
/// grid/hotbar/coins/ammo (0/1/2/3/4/32), the shop (15), the chest (6),
/// the crafting family (22/35/7/5/41/42/43), the trash (5) and the
/// duplication grid (29/34).
pub fn research_row_context(context: i32) -> bool {
    matches!(
        context,
        0 | 1 | 2 | 3 | 4 | 32 | 15 | 6 | 22 | 35 | 7 | 5 | 29 | 34 | 41 | 42 | 43
    )
}

/// The Journey research tooltip rows (`Main.cs:21736-21751`): on a
/// difficulty-3 (Journey) character, a whitelisted context and a catalog
/// item print `CommonItemTooltip.CreativeSacrificeNeeded` with the
/// remaining count while unresearched, in `Colors.JourneyMode`
/// (`Color.Lerp(HotPink, White, 0.1f)` = (255, 120, 187) — the byte Lerp
/// truncates per channel: G = 105 + (byte)(150 × 0.1f) = 120, B = 180 +
/// (byte)(75 × 0.1f) = 187, `ID/Colors.cs:113`); the fully-researched
/// duplication-grid hover (context 29) prints
/// `CommonItemTooltip.ItemUnlockedByTeammate` when a teammate credit exists
/// (`Main.cs:21745-21749`) — the caller passes the tracker's
/// `_unlockedByTeammate` lookup (`ResearchTracker::teammate_unlock_credit`).
pub fn research_tooltip_rows(
    context: i32,
    difficulty: u8,
    tracker: &ResearchTracker,
    kind: u16,
    teammate_credit: Option<&str>,
    lines: &mut Vec<(String, [f32; 4])>,
) {
    if difficulty != 3 || !research_row_context(context) {
        return;
    }
    let item_id = remap_research_id(kind); // `:79-82`
    let Some(needed) = sacrifice_cap(item_id) else {
        return;
    };
    // `TryGetSacrificeNumbers` returns the raw cache int (`:88`); the C#
    // prints `amountNeededTotal - amountWeHave` (`Main.cs:21739-21741`), so
    // a negative loaded row prints cap + |have|.
    let have = tracker.sacrificed(item_id);
    let needed = needed as i32;
    // `Colors.JourneyMode` = Lerp(HotPink (255,105,180), White, 0.1) —
    // the BYTE Lerp: `(byte)(start + (byte)((end - start) * amount))`
    // per channel (XNA `Color.Lerp`), G = 105 + 15 = 120, B = 180 + 7 = 187.
    let journey = [1.0, 120.0 / 255.0, 187.0 / 255.0, 1.0];
    if have < needed {
        // A10-0065 / `Main.cs:21741`: C#'s unchecked `needed - have` wraps for
        // an extreme negative loaded row; saturate so a debug build does not
        // panic on i32 overflow (the same guard as `register_sacrifice`'s `:131`).
        let remaining = needed.saturating_sub(have);
        lines.push((
            crate::lang::text_args(
                "CommonItemTooltip.CreativeSacrificeNeeded",
                &[remaining.to_string()],
            ),
            journey,
        ));
    } else if context == 29 {
        if let Some(name) = teammate_credit {
            lines.push((
                crate::lang::text_args(
                    "CommonItemTooltip.ItemUnlockedByTeammate",
                    &[name.to_string()],
                ),
                journey,
            ));
        }
    }
}

/// `AchievementsHelper.CheckResearchAchievement` (`AchievementsHelper.cs:387-399`):
/// when `forced` or the tracker's `LastEditId` moved past the caller's
/// `_lastResearchVersion` latch, count the fully-researched items and fire
/// progression 45 (TRASH_COMPACTOR) once at least half the researchable
/// catalogue is complete (`fullyResearchedItems >= allItems / 2`, integer
/// division). Returns `(fired, new_last_research_version)` — the caller keeps
/// the version latch (the C# static `_lastResearchVersion`, `:17`) and routes
/// `fired` through `notify_progression_net(45)`.
///
/// Wiring (W4-f30): the C# calls this from `Player.UpdateArmorSets`' per-tick
/// tail (`Player.cs:25703`) and `Player.Hooks.EnterWorld` (`:321`, forced).
/// Both call sites are wired — the per-tick check rides `world_sim/player.rs`'s
/// armor tail, the forced check rides `App::enter_loaded_world`. The tracker
/// is `App.research` (the `LastEditId` latch is `App.last_research_version`).
/// The live sacrifice UI is unported, so the tracker never edits in play and
/// the check is inert until the Journey research UI lands — the helper, the
/// count, the App field and both call sites are the landed prep.
pub fn check_research_achievement(
    tracker: &ResearchTracker,
    last_research_version: i32,
    forced: bool,
) -> (bool, i32) {
    let last_edit_id = tracker.last_edit_id();
    if forced || last_research_version != last_edit_id {
        let (fully, all) = tracker.count_fully_researched();
        // `allItems / 2` is C# integer division (`:394`).
        (fully >= all / 2, last_edit_id)
    } else {
        (false, last_research_version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caps_read_through_the_names() {
        // The Torch (8): the grade L = 100 (the TSV's Torch row); the
        // Musket Ball 97: the grade from the TSV row.
        assert_eq!(sacrifice_cap(8), Some(100));
        assert_eq!(sacrifice_cap(97), Some(99));
        // The id past the table's range or the nameless row: none.
        assert_eq!(sacrifice_cap(6196), None);
    }

    #[test]
    fn the_tracker_accumulates_and_unlocks() {
        let mut t = ResearchTracker::default();
        assert!(!t.is_fully_researched(8), "the torch starts unresearched");
        t.register_sacrifice(8, 50);
        assert_eq!(t.sacrificed(8), 50);
        assert!(!t.is_fully_researched(8));
        t.register_sacrifice(8, 50);
        assert_eq!(t.sacrificed(8), 100, "the stacks merge");
        assert!(t.is_fully_researched(8), "the cap reached");
        // The reset clears.
        t.reset();
        assert_eq!(t.sacrificed(8), 0);
        // The capless item never researches.
        t.register_sacrifice(6196, 999);
        assert!(!t.is_fully_researched(6196));
        assert_eq!(t.sacrificed(6196), 0, "capless kinds register nothing (:122)");
    }

    /// `RegisterItemSacrifice` clamps at the cap (`:127-131`) and the
    /// newly-unlocked set arms at the completion, cleared by the grid hover
    /// (`:135-137`, `UICreativeItemGrid.cs:28`).
    #[test]
    fn the_counts_clamp_and_the_newly_set_arms_once() {
        let mut t = ResearchTracker::default();
        t.register_sacrifice(8, 500);
        assert_eq!(t.sacrificed(8), 100, "Math.Min(have + amount, cap) (:131)");
        assert!(t.is_newly_researched(8));
        t.register_sacrifice(8, 500); // the full row registers nothing (:127)
        assert_eq!(t.sacrificed(8), 100);
        t.clear_newly_researched(8);
        assert!(!t.is_newly_researched(8));
        // Partial progress never arms the set.
        t.register_sacrifice(97, 5);
        assert_eq!(t.sacrificed(97), 5);
        assert!(!t.is_newly_researched(97));
        assert_eq!(t.items_with_progress().count(), 2);
        assert_eq!(t.sacrifice_numbers(97), Some((5, 99)));
        assert_eq!(t.sacrifice_numbers(6196), None);
    }

    /// `Save`/`Load` (`ItemsSacrificedUnlocksTracker.cs:157-196`): the
    /// `(persistentId, count)` pairs round-trip through the ItemID const
    /// names — the W4-f44 `.plr` seam's `Vec<(String, i32)>` shape.
    #[test]
    fn the_save_load_pairs_round_trip_through_the_names() {
        let mut t = ResearchTracker::default();
        t.register_sacrifice(8, 100); // Torch, fully
        t.register_sacrifice(2, 37); // DirtBlock, partial
        let pairs = t.save_pairs();
        assert_eq!(
            pairs,
            vec![("Torch".to_string(), 100), ("DirtBlock".to_string(), 37)],
            "the persistent ids are the ItemID const names"
        );
        // The load lands them on a fresh tracker.
        let mut back = ResearchTracker::default();
        back.load_pairs(&pairs);
        assert_eq!(back.sacrificed(8), 100);
        assert_eq!(back.sacrificed(2), 37);
        assert!(back.is_fully_researched(8));
        assert!(!back.is_fully_researched(2));
        // The newly-unlocked set does NOT ride the save (the C#'s
        // `_newlyUnlocked` is not persisted).
        assert!(!back.is_newly_researched(8));
        // An unknown name drops (the C# keeps the string row but the cache
        // never sees it — the port's tracker IS the cache).
        let mut unknown = ResearchTracker::default();
        unknown.load_pairs(&[("NotAnItem".to_string(), 50)]);
        assert_eq!(unknown.items_with_progress().count(), 0);
        // A negative count stays RAW from the C# `Load` (`:188` stores the
        // int; `TryGetSacrificeNumbers` returns it, `Main.cs:21741` prints
        // `amountNeededTotal - amountWeHave`, and `RegisterItemSacrifice`
        // reads the raw row `:126`/`:131`).
        let mut neg = ResearchTracker::default();
        neg.load_pairs(&[("Torch".to_string(), -5)]);
        assert_eq!(neg.sacrificed(8), -5, "the raw negative int survives Load");
        // A reload REPLACES the tracker's contents — the C# `Load` fills a
        // freshly constructed tracker (`Player.cs:55793`/`:56818`,
        // `ItemsSacrificedUnlocksTracker.cs:36` `LastEditId = 0`), so a second
        // character selected in one session never inherits the first's rows
        // or edit version.
        let mut reused = ResearchTracker::default();
        reused.load_pairs(&[("Torch".to_string(), 100), ("DirtBlock".to_string(), 37)]);
        assert!(reused.is_fully_researched(8));
        reused.register_sacrifice(2, 1); // bumps LastEditId
        assert_eq!(reused.last_edit_id(), 1);
        reused.load_pairs(&[("DirtBlock".to_string(), 37)]);
        assert_eq!(reused.sacrificed(8), 0, "the previous character's Torch row is gone");
        assert_eq!(reused.sacrificed(2), 37);
        assert_eq!(
            reused.last_edit_id(),
            0,
            "Load starts a fresh tracker: LastEditId = 0 (:36)"
        );
        assert_eq!(reused.save_pairs(), vec![("DirtBlock".to_string(), 37)]);
    }

    /// C# `Load` stores the raw int in `_sacrificesCountByItemIdCache`
    /// (`ItemsSacrificedUnlocksTracker.cs:188`), and `RegisterItemSacrifice`
    /// reads the raw row (`:126`/`:131`): a Torch = -5 row plus 50 gives 45
    /// (`Math.Min(-5 + 50, 100)`), not 50.
    #[test]
    fn c2263_the_negative_row_stays_raw_and_registers_from_it() {
        let mut t = ResearchTracker::default();
        t.load_pairs(&[("Torch".to_string(), -5)]);
        assert_eq!(t.sacrificed(8), -5);
        assert_eq!(t.sacrifice_numbers_raw(8), Some((-5, 100)), "raw int (:88)");
        assert_eq!(t.sacrifice_numbers(8), Some((0, 100)), "u32 compare accessor floors");
        assert_eq!(t.items_with_progress().count(), 0, "negative is not progress (:53)");
        assert_eq!(t.last_edit_id(), 0, "Load never marks dirty");
        assert!(!t.is_fully_researched(8));
        t.register_sacrifice(8, 50);
        assert_eq!(t.sacrificed(8), 45, "Math.Min(-5 + 50, 100) (:131)");
        assert_eq!(t.last_edit_id(), 1);
        assert_eq!(t.save_pairs(), vec![("Torch".to_string(), 45)]);
        // Registration is refused at/above the cap (`:127`); reaching it arms
        // the newly-unlocked set (`:135-137`).
        t.register_sacrifice(8, 100);
        assert_eq!(t.sacrificed(8), 100);
        assert!(t.is_newly_researched(8));
        // `SetSacrificeCountDirectly` clamps to 0..=9999 (`:148`) and writes
        // the raw i32 cache.
        let mut s = ResearchTracker::default();
        s.load_pairs(&[("Torch".to_string(), -5)]);
        s.set_sacrifice_count_directly("Torch", 7);
        assert_eq!(s.sacrificed(8), 7);
        assert_eq!(s.last_edit_id(), 1);
    }

    /// W4-c24c — `MarkContentsDirty` (`ItemsSacrificedUnlocksTracker.cs:
    /// 222-225`): every successful registration bumps `LastEditId`; the
    /// refused arms (capless `:122-125`, already-full `:127-130`) do not.
    /// `Reset` bumps too (`:215`); the load does NOT bump — the C# `Load`
    /// fills a fresh tracker whose ctor set `LastEditId = 0` (`:36`), and
    /// `load_pairs` resets it to 0.
    #[test]
    fn the_edit_version_bumps_only_on_registered_changes() {
        let mut t = ResearchTracker::default();
        assert_eq!(t.last_edit_id(), 0);
        t.register_sacrifice(6196, 5); // capless — no registration, no bump
        assert_eq!(t.last_edit_id(), 0);
        t.register_sacrifice(8, 50);
        assert_eq!(t.last_edit_id(), 1);
        t.register_sacrifice(8, 50); // completes the research
        assert_eq!(t.last_edit_id(), 2);
        t.register_sacrifice(8, 50); // already-full — the early return (:127)
        assert_eq!(t.last_edit_id(), 2);
        t.reset();
        assert_eq!(t.last_edit_id(), 3, "Reset marks dirty (:215)");
        let mut loaded = ResearchTracker::default();
        loaded.register_sacrifice(8, 1);
        assert_eq!(loaded.last_edit_id(), 1);
        loaded.load_pairs(&[("Torch".to_string(), 100)]);
        assert_eq!(loaded.last_edit_id(), 0, "Load starts a fresh tracker (:36)");
        // The save does not carry the version (only the count pairs).
        assert_eq!(t.save_pairs().len(), 0);
    }

    /// `SetSacrificeCountDirectly` (`ItemsSacrificedUnlocksTracker.cs:146-155`)
    /// — the NetCreativeUnlocks client arm (`NetCreativeUnlocksModule.cs:19-22`)
    /// writes the server's count: `Utils.Clamp(count, 0, 9999)`, the persistent
    /// row always, the net-id cache + `MarkContentsDirty` only when the name
    /// resolves (`:150-154`). No alias remap on this path.
    #[test]
    fn the_net_sacrifice_count_write_clamps_and_dirties_only_known_names() {
        let mut t = ResearchTracker::default();
        t.set_sacrifice_count_directly("Torch", 40);
        assert_eq!(t.sacrificed(8), 40);
        assert_eq!(t.last_edit_id(), 1);
        t.set_sacrifice_count_directly("Torch", 100_000); // clamp high
        assert_eq!(t.sacrificed(8), 9999);
        t.set_sacrifice_count_directly("Torch", -7); // clamp low
        assert_eq!(t.sacrificed(8), 0);
        let edits = t.last_edit_id();
        // An unresolvable persistent id keeps its row, never touches the
        // cache and never calls MarkContentsDirty (`:150` TryGetValue fails).
        t.set_sacrifice_count_directly("NotAnItem", 12);
        assert_eq!(t.last_edit_id(), edits);
        assert_eq!(
            t.save_pairs(),
            vec![("Torch".to_string(), 0), ("NotAnItem".to_string(), 12)],
        );
    }

    /// W4-c24c — `CountFullyResearchedItems` (`:60-75`): the denominator is
    /// the catalog-capped id space (the port's generated SACRIFICES rows over
    /// NAMES), the numerator the kinds at their cap. The Torch reaching 100
    /// moves it into the fully set; the partial Dirt does not.
    #[test]
    fn the_fully_researched_count_walks_the_capped_space() {
        let mut t = ResearchTracker::default();
        let (full0, all) = t.count_fully_researched();
        assert_eq!(full0, 0, "a fresh tracker has researched nothing");
        assert!(all > 6000, "the catalog's capped rows: {all}");
        t.register_sacrifice(8, 100); // Torch, fully
        t.register_sacrifice(2, 5); // DirtBlock, partial
        let (full1, all1) = t.count_fully_researched();
        assert_eq!(all1, all, "the denominator is the catalog, not the tracker");
        assert_eq!(full1, 1);
        t.register_sacrifice(2, 100); // DirtBlock cap 100 — completes
        let (full2, _) = t.count_fully_researched();
        assert_eq!(full2, 2);
        t.reset();
        assert_eq!(t.count_fully_researched().0, 0);
    }

    /// W4-f28 — the Journey research tooltip rows (`Main.cs:21736-21751`):
    /// the difficulty-3 gate, the seventeen-context whitelist, the
    /// remaining-count row in Colors.JourneyMode, and the teammate-credit
    /// arm's context-29 restriction. WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_f28_the_research_rows_gate_and_print_the_remaining_count() {
        let _g = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::test_register_source(
            "Terraria.Localization.Content.en-US.Items.json",
            r#"{ "CommonItemTooltip": {
                    "CreativeSacrificeNeeded": "Research {0} more to unlock duplication",
                    "ItemUnlockedByTeammate": "Research completed by {0}" } }"#,
        );
        let mut t = ResearchTracker::default();
        t.register_sacrifice(8, 40); // the Torch: cap 100, 60 remaining
        let journey = [1.0, 120.0 / 255.0, 187.0 / 255.0, 1.0];
        // The whitelist: all seventeen contexts pass, the others refuse.
        for c in [0, 1, 2, 3, 4, 32, 15, 6, 22, 35, 7, 5, 29, 34, 41, 42, 43] {
            assert!(research_row_context(c), "context {c}");
        }
        for c in [8, 9, 10, 11, 12, 13, 21, 30, -1] {
            assert!(!research_row_context(c), "context {c} must refuse");
        }
        // The remaining-count row on a Journey character.
        let mut lines = Vec::new();
        research_tooltip_rows(0, 3, &t, 8, None, &mut lines);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].0, "Research 60 more to unlock duplication");
        assert_eq!(lines[0].1, journey);
        // Classic (0) / mediumcore (1) / hardcore (2) characters: no row.
        for d in [0u8, 1, 2] {
            let mut lines = Vec::new();
            research_tooltip_rows(0, d, &t, 8, None, &mut lines);
            assert!(lines.is_empty(), "difficulty {d}");
        }
        // A non-whitelisted context: no row even on Journey.
        let mut lines = Vec::new();
        research_tooltip_rows(8, 3, &t, 8, None, &mut lines);
        assert!(lines.is_empty());
        // The capless item: TryGetSacrificeNumbers fails, no row.
        let mut lines = Vec::new();
        research_tooltip_rows(0, 3, &t, 6196, None, &mut lines);
        assert!(lines.is_empty());
        // A negative loaded count stays raw (`Load` `:188`), so the tooltip
        // prints `amountNeededTotal - amountWeHave` = 100 - (-5) = 105
        // (`Main.cs:21739-21741`).
        let mut neg = ResearchTracker::default();
        neg.load_pairs(&[("Torch".to_string(), -5)]);
        let mut lines = Vec::new();
        research_tooltip_rows(0, 3, &neg, 8, None, &mut lines);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].0, "Research 105 more to unlock duplication");
        // Fully researched: the teammate arm fires ONLY on context 29.
        t.register_sacrifice(8, 60);
        let mut lines = Vec::new();
        research_tooltip_rows(0, 3, &t, 8, Some("Bob"), &mut lines);
        assert!(lines.is_empty(), "context 0 never prints the credit");
        research_tooltip_rows(29, 3, &t, 8, Some("Bob"), &mut lines);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].0, "Research completed by Bob");
        assert_eq!(lines[0].1, journey);
        // No credit (the single-player port): no row.
        let mut lines = Vec::new();
        research_tooltip_rows(29, 3, &t, 8, None, &mut lines);
        assert!(lines.is_empty());
        // Tracker credit: `RegisterItemSacrifice`'s teammate arm stores the
        // name under the remapped id only when THIS sacrifice completes the
        // item (`:135-143`), and the context-29 tooltip arm reads it through
        // `teammate_unlock_credit` (`Main.cs:21745-21749`). A10-0064: the
        // old unconditional call on the already-full `t` is now a no-op, so
        // the completing sacrifice runs on a fresh tracker.
        let mut mate = ResearchTracker::default();
        mate.register_teammate_unlock(8, 100, "Bob");
        let mut lines = Vec::new();
        let credit = mate.teammate_unlock_credit(8);
        assert_eq!(credit, Some("Bob"));
        research_tooltip_rows(29, 3, &mate, 8, credit, &mut lines);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].0, "Research completed by Bob");
        // Reset clears the credit (`_unlockedByTeammate.Clear()`, `:213`) and
        // the teammate flag (`:212`).
        mate.reset();
        assert_eq!(mate.teammate_unlock_credit(8), None);
        assert!(!mate.any_new_unlocks_from_teammates());
    }

    // ---- W4-f30: the research family (progression 45) ---------------------

    /// `CountFullyResearchedItems` (`ItemsSacrificedUnlocksTracker.cs:60-75`)
    /// counts every cap-row id toward `all_items` and the cap-reached ones
    /// toward `fully_researched`. The Torch (8, cap 100) and the Musket Ball
    /// (97, cap 99) are two known rows.
    #[test]
    fn f30_the_research_count_walks_the_cap_table() {
        let mut t = ResearchTracker::default();
        let (fully0, all) = t.count_fully_researched();
        assert_eq!(fully0, 0, "nothing researched at start");
        assert!(all > 0, "the catalogue has researchable rows");
        // Research the Torch fully; the Musket Ball stays open.
        t.register_sacrifice(8, 100);
        let (fully1, all1) = t.count_fully_researched();
        assert_eq!(all1, all, "the catalogue size is constant");
        assert_eq!(fully1, 1, "the Torch is fully researched");
        assert!(t.is_fully_researched(8));
        // A partial sacrifice does not count.
        t.register_sacrifice(97, 50);
        let (fully2, _) = t.count_fully_researched();
        assert_eq!(fully2, 1, "the half-researched Musket Ball stays open");
    }

    /// `LastEditId` bumps on every registration and reset
    /// (`MarkContentsDirty`, `:222-225`); `CheckResearchAchievement` latches
    /// against it (`AchievementsHelper.cs:387-399`).
    #[test]
    fn f30_the_edit_id_latches_the_research_check() {
        let mut t = ResearchTracker::default();
        assert_eq!(t.last_edit_id(), 0);
        t.register_sacrifice(8, 1);
        assert_eq!(t.last_edit_id(), 1);
        // An unchanged tracker with a matching version skips the check.
        let (fired, ver) = check_research_achievement(&t, 1, false);
        assert!(!fired, "nothing researched half the catalogue");
        assert_eq!(ver, 1, "the version stays put");
        // A new edit moves the version even when the count is still short.
        t.register_sacrifice(8, 1);
        let (fired2, ver2) = check_research_achievement(&t, 1, false);
        assert!(!fired2);
        assert_eq!(ver2, 2, "the latch follows the edit id");
        // `forced` re-checks regardless of the version.
        let (_, ver3) = check_research_achievement(&t, 2, true);
        assert_eq!(ver3, 2);
    }

    /// The half-catalogue threshold fires progression 45
    /// (`fullyResearchedItems >= allItems / 2`, integer division, `:394`).
    /// Researching every cap-row id to its cap crosses it.
    #[test]
    fn f30_half_the_catalogue_fires_45() {
        let mut t = ResearchTracker::default();
        let (_, all) = t.count_fully_researched();
        // Fill every researchable id to its cap.
        for id in 0..crate::itemdata::ITEMS.len() as u16 {
            if let Some(cap) = sacrifice_cap(id) {
                t.register_sacrifice(id, cap);
            }
        }
        let (fully, _) = t.count_fully_researched();
        assert_eq!(fully, all, "every row researched");
        let (fired, _) = check_research_achievement(&t, 0, false);
        assert!(fired, "the whole catalogue is past half");
    }

    /// W4-f30 — the EnterWorld forced check (`Player.cs:321` →
    /// `CheckResearchAchievement(forced: true)`): a world whose tracker is
    /// already past half fires 45 on entry; an empty tracker does not. The
    /// `enter_loaded_world` call site reads `App.research`. WRITTEN NOT RUN.
    #[test]
    fn f30_the_enter_world_forced_check_fires_45() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        // An empty tracker: the forced check does not fire.
        app.enter_loaded_world();
        let row = app.achievements.list.iter().find(|a| a.name == "TRASH_COMPACTOR").unwrap();
        assert!(!row.completed, "an empty catalogue never fires 45");
        // Fill the tracker past half, then re-enter: the forced check fires.
        let (_, all) = app.research.count_fully_researched();
        let mut filled = 0u32;
        for id in 0..crate::itemdata::ITEMS.len() as u16 {
            if let Some(cap) = sacrifice_cap(id) {
                app.research.register_sacrifice(id, cap);
                filled += 1;
                if filled >= all / 2 + 1 {
                    break;
                }
            }
        }
        app.enter_loaded_world();
        let row = app.achievements.list.iter().find(|a| a.name == "TRASH_COMPACTOR").unwrap();
        assert!(row.completed, "the past-half catalogue fires 45 on entry");
    }

    // ---- fix6 (M599): A10-0064 / A10-0065 ---------------------------------

    /// A10-0064 / `RegisterItemSacrifice` (`ItemsSacrificedUnlocksTracker.cs:
    /// 116-144`): a teammate's reported sacrifice rides the cap gate — the
    /// credit and `AnyNewUnlocksFromTeammates` arm ONLY when this call
    /// completes the item; partial progress writes neither, an already-full
    /// row is refused (`:127-130`), and the alias remap runs first.
    #[test]
    fn a10_0064_teammate_credit_only_on_completing_sacrifice() {
        let mut t = ResearchTracker::default();
        // Partial progress: count registers, no credit, no flag.
        t.register_teammate_unlock(8, 40, "Bob");
        assert_eq!(t.sacrificed(8), 40);
        assert!(!t.is_newly_researched(8), "partial never arms newly (:135-137)");
        assert_eq!(t.teammate_unlock_credit(8), None);
        assert!(!t.any_new_unlocks_from_teammates());
        // The completing report: credit + flag + newly.
        t.register_teammate_unlock(8, 60, "Bob");
        assert_eq!(t.sacrificed(8), 100, "clamped at the cap (:131)");
        assert!(t.is_newly_researched(8));
        assert_eq!(t.teammate_unlock_credit(8), Some("Bob"));
        assert!(t.any_new_unlocks_from_teammates());
        // An already-full row is refused before the teammate write (:127-130).
        t.register_teammate_unlock(8, 5, "Eve");
        assert_eq!(t.teammate_unlock_credit(8), Some("Bob"), "the old credit stands");
        // A local sacrifice never sets the teammate credit/flag.
        let mut local = ResearchTracker::default();
        local.register_sacrifice(8, 100);
        assert_eq!(local.teammate_unlock_credit(8), None);
        assert!(!local.any_new_unlocks_from_teammates());
        // A capless kind registers nothing (:122-125).
        let mut capless = ResearchTracker::default();
        capless.register_teammate_unlock(6196, 999, "Bob");
        assert_eq!(capless.teammate_unlock_credit(6196), None);
        assert!(!capless.any_new_unlocks_from_teammates());
        // Alias remap (:118-121): ClosedVoidBag (5325) credits VoidLens (4131).
        let mut alias = ResearchTracker::default();
        let cap = sacrifice_cap(4131).expect("VoidLens has a cap row");
        alias.register_teammate_unlock(5325, cap, "Alice");
        assert_eq!(alias.teammate_unlock_credit(4131), Some("Alice"));
        assert_eq!(alias.teammate_unlock_credit(5325), None, "raw key (:111-114)");
        assert!(alias.any_new_unlocks_from_teammates());
        // Dismiss clears only the flag (`:25-28`), the credit stays.
        alias.dismiss_newly_unlocked_from_teammates_icon();
        assert!(!alias.any_new_unlocks_from_teammates());
        assert_eq!(alias.teammate_unlock_credit(4131), Some("Alice"));
        // Reset clears both (`:212-213`).
        let mut armed = ResearchTracker::default();
        armed.register_teammate_unlock(8, 100, "Bob");
        assert!(armed.any_new_unlocks_from_teammates());
        armed.reset();
        assert!(!armed.any_new_unlocks_from_teammates());
        assert_eq!(armed.teammate_unlock_credit(8), None);
        // Load fills a fresh tracker: the flag and credit clear.
        let mut reloaded = ResearchTracker::default();
        reloaded.register_teammate_unlock(8, 100, "Bob");
        assert!(reloaded.any_new_unlocks_from_teammates());
        reloaded.load_pairs(&[("Torch".to_string(), 100)]);
        assert!(!reloaded.any_new_unlocks_from_teammates());
        assert_eq!(reloaded.teammate_unlock_credit(8), None);
    }

    /// A10-0065 / `Main.cs:21741`: `amountNeededTotal - amountWeHave` with a
    /// loaded `creativeTracker` row near `i32::MIN` overflows i32. The C#
    /// wraps unchecked (release); the port saturates so a debug build does
    /// not panic while drawing the tooltip.
    #[test]
    fn a10_0065_tooltip_needed_subtraction_saturates_on_i32_min_row() {
        let _g = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::test_register_source(
            "Terraria.Localization.Content.en-US.Items.json",
            r#"{ "CommonItemTooltip": {
                    "CreativeSacrificeNeeded": "Research {0} more to unlock duplication" } }"#,
        );
        let mut t = ResearchTracker::default();
        t.load_pairs(&[("Torch".to_string(), i32::MIN)]);
        assert_eq!(t.sacrificed(8), i32::MIN, "the raw loaded row (:188)");
        let mut lines = Vec::new();
        research_tooltip_rows(0, 3, &t, 8, None, &mut lines);
        assert_eq!(lines.len(), 1);
        assert_eq!(
            lines[0].0,
            format!("Research {} more to unlock duplication", i32::MAX),
        );
    }

    /// A5-C0483 / `UICreativeInfiniteItemsDisplay.cs:537-547`, `:564-577`:
    /// swapping in a new character's tracker (`load_pairs`) leaves
    /// `LastEditId == 0` again exactly like a fresh C# tracker, so the cached
    /// duplication-grid snapshot MUST be invalidated (the C# identity check
    /// resets `_lastCheckedVersionForEdits` and rebuilds `_itemList`).
    #[test]
    fn a5_c0483_load_pairs_clears_grid_snapshot() {
        let mut t = ResearchTracker::default();
        let key = (0i32, None::<usize>, String::new());
        // Character A: the grid snapshot is built while LastEditId is 0.
        let a = t.grid_cache_get_or_build(key.clone(), || vec![8, 9]);
        assert_eq!(a, vec![8, 9]);
        // Same tracker, untouched: the cached snapshot still serves.
        let hit = t.grid_cache_get_or_build(key.clone(), || panic!("cache hit expected"));
        assert_eq!(hit, vec![8, 9]);
        // Character B loads into the same long-lived tracker: fresh tracker,
        // LastEditId back to 0, so the old snapshot must not be reused.
        t.load_pairs(&[("Torch".to_string(), 100)]);
        assert_eq!(t.last_edit_id(), 0);
        let b = t.grid_cache_get_or_build(key, || vec![10]);
        assert_eq!(
            b,
            vec![10],
            "character B must not get character A's cached grid list"
        );
    }
}
