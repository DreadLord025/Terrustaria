//! The bestiary filter/sort engine (W4-e23): `EntryFilterer`/`EntrySorter`
//! (`DataStructures/EntryFilterer.cs:6-100`, `EntrySorter.cs:6-51`), the
//! `Filters` family (`GameContent/Bestiary/Filters.cs:10-184`), the
//! `SortingSteps` family (`SortingSteps.cs:9-233`) and the
//! `ContentSamples.NpcBestiarySortingId` order
//! (`ID/ContentSamples.cs:751-759`/`:1069-1077`).
//!
//! The data half (tags, priority lists, aliases) is the generated
//! [`crate::bestiary_tags`]; the sorting-id table is the generated
//! [`crate::bestiary_sorting_ids`] (the FULL vanilla NPC set's nine-key
//! order, W4-e23 remainder 5); the unlock ladder is `tr_core::bestiary` +
//! [`crate::bestiary_data`] (W4-c37). This module is the working-set
//! machinery `UIBestiaryTest.UpdateBestiaryContents` drives
//! (`UIBestiaryTest.cs:436-448`): filter → sort → fill.
//!
//! Documented deviations (ANALYSIS "The bestiary grid/filters/sort (W4-e23)"):
//! * `Alphabetical` approximates the C# `string.CompareTo` culture collation
//!   (`SortingSteps.cs:140`) with [`culture_sort_key`] (case-folded primary,
//!   apostrophe/hyphen dropped, raw tie-break): the engine has no ICU
//!   dependency, so accented letters fall back to code-point order (c4259);
//! * `BySearch` lowercases both sides (`Filters.cs:30`'s
//!   `ToLower().IndexOf(..., OrdinalIgnoreCase)`); culture case-folds beyond
//!   ASCII are not modelled.

use std::cmp::Ordering;

use tr_core::bestiary::{UnlockState, WorldBestiary};
use tr_core::localization::Substitution;

use crate::bestiary::{BestiaryEntryDef, ENTRIES};
use crate::bestiary_tags as tags;

// --- Filters (Filters.cs) -----------------------------------------------------

/// One `IBestiaryEntryFilter` of the database's `AvailableFilters` list —
/// `RegisterFilters` (`BestiaryDatabaseNPCsPopulator.cs:493-503`): the three
/// named filters, then one `ByInfoElement` per common tag (57). The search
/// filter is NOT in this list — `SetSearchFilterObject` keeps it separate
/// (`UIBestiaryTest.cs:55`, `EntryFilterer.cs:80-83`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    /// `Filters.ByUnlockState` (`Filters.cs:60-84`).
    UnlockState,
    /// `Filters.ByBoss` (`:118-148`).
    Boss,
    /// `Filters.ByRareCreature` (`:86-116`).
    RareCreature,
    /// `Filters.ByInfoElement(tag)` (`:150-183`) — the tag id indexes
    /// [`tags::TAGS`]'s common-filter prefix.
    Tag(u32),
}

/// `AvailableFilters.Count` — 3 + `COMMON_FILTER_COUNT` (`:495-502`).
pub const FILTER_COUNT: usize = 3 + tags::COMMON_FILTER_COUNT;

/// `AvailableFilters[i]` in registration order.
pub fn filter_at(i: usize) -> Filter {
    match i {
        0 => Filter::UnlockState,
        1 => Filter::Boss,
        2 => Filter::RareCreature,
        _ => Filter::Tag((i - 3) as u32),
    }
}

/// The entry carries a `BossBestiaryInfoElement` — the factory's boss rule
/// (`BestiaryEntry.cs:37-41`) minus the Martian Saucer's `RemoveAll`
/// (`BestiaryDatabaseNPCsPopulator.cs:580`).
pub fn is_boss_entry(net_id: i32) -> bool {
    (crate::bestiary_data::set_defaults_boss(net_id)
        || crate::bestiary_data::counted_as_boss_for_bestiary(net_id))
        && net_id != 395
}

/// The factory's rare-element rule (`Filters.cs:90-99`): only
/// `BestiaryEntry.Enemy` adds a `RareSpawnBestiaryInfoElement`, and only when
/// `nPC.rarity != 0` (`BestiaryEntry.cs:32-35`); the `Critter` (`:82-103`)
/// and `TownNPC` (`:59-80`) factories never do. Mirrors `bestiary.rs`'s
/// critter gate (`:62-87`) without reaching into that module's private
/// helpers.
pub fn has_rare_element(entry: &BestiaryEntryDef) -> bool {
    let critter = entry.kind != crate::npc::NpcKind::DD2LanePortal
        && entry.kind.max_hp() <= 5
        && entry.kind.contact_damage() == 0
        && entry.kind.cs_id() != 594
        && entry.kind.cs_id() != 686;
    !critter && !entry.kind.is_town_npc_like() && crate::bestiary_data::rarity(entry.net_id) != 0
}

/// `FitsFilter` per filter (`Filters.cs:64-68`/`:90-100`/`:122-132`/
/// `:161-164`). `unlock` is the entry's live tier; the tag arm is the
/// reference-equality membership of [`tags::has_tag`].
pub fn filter_fits(f: Filter, entry: &BestiaryEntryDef, unlock: UnlockState) -> bool {
    match f {
        // `entry.Icon.GetUnlockState` = tier > 0 (`UnlockableNPCEntryIcon.cs:223-226`).
        Filter::UnlockState => unlock > UnlockState::NotKnownAtAll,
        Filter::Boss => is_boss_entry(entry.net_id),
        Filter::RareCreature => has_rare_element(entry),
        Filter::Tag(t) => tags::has_tag(entry.net_id, t),
    }
}

/// `ForcedDisplay` (`Filters.cs:62`/`:88`/`:120`/`:154`): the unlock filter
/// forces itself visible; the rest ride the availability test.
pub fn filter_forced_display(f: Filter) -> Option<bool> {
    match f {
        Filter::UnlockState => Some(true),
        _ => None,
    }
}

/// `GetDisplayNameKey` (`Filters.cs:70-73`/`:102-105`/`:134-137`/
/// `:166-173` → `FilterProviderInfoElement.cs:50-53`).
pub fn filter_display_name_key(f: Filter) -> &'static str {
    match f {
        Filter::UnlockState => "BestiaryInfo.IfUnlocked",
        Filter::Boss => "BestiaryInfo.IsBoss",
        Filter::RareCreature => "BestiaryInfo.IsRare",
        Filter::Tag(t) => tags::TAGS[t as usize].key,
    }
}

/// The filter button's icon: `Icon_Tags_Shadow`'s 16x5 frame index, or
/// `None` for `ByRareCreature`'s whole `Icon_Rank_Light` sheet
/// (`Filters.cs:75-83`/`:107-115`/`:139-147`,
/// `FilterProviderInfoElement.cs:31-39`). ByUnlockState = frame (14, 3),
/// ByBoss = (15, 3).
pub fn filter_icon_frame(f: Filter) -> Option<u32> {
    match f {
        Filter::UnlockState => Some(3 * 16 + 14),
        Filter::Boss => Some(3 * 16 + 15),
        Filter::RareCreature => None,
        Filter::Tag(t) => Some(tags::TAGS[t as usize].frame),
    }
}

// --- the search filter (Filters.BySearch) --------------------------------------

/// The live world state `ItemDropBestiaryInfoElement.ShouldShowItem`
/// (`ItemDropBestiaryInfoElement.cs:31-46`) reads through each condition's
/// `CanShowItemDropInUI()` (`Conditions.cs:430-1576`): `Main.Difficulty`
/// (`expertMode`/`masterMode`/Legendary), `Main.hardMode`, `WorldGen.crimson`,
/// the special-seed features and the skyblock census. `Default` is a Classic,
/// non-crimson, vanilla world.
#[derive(Clone, Copy, Debug)]
pub struct DropUiWorld {
    pub flags: tr_core::loot::LootFlags,
    pub difficulty: f32,
    pub extra_gel: bool,
}

impl Default for DropUiWorld {
    fn default() -> Self {
        Self {
            flags: tr_core::loot::LootFlags::default(),
            difficulty: crate::npc_scaling::CLASSIC,
            extra_gel: false,
        }
    }
}

impl DropUiWorld {
    /// Snapshot the condition-visible world fields from the live world.
    pub fn from_world(
        difficulty: f32,
        hard_mode: bool,
        crimson: bool,
        seeds: tr_core::seeds::SeedFlags,
        skyblock_low_tiles: bool,
    ) -> Self {
        Self {
            flags: tr_core::loot::LootFlags {
                hard_mode,
                crimson_world: crimson,
                remix_seed: seeds.contains(tr_core::seeds::SeedFlags::REMIX),
                tenth_anniversary: seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
                dont_starve: seeds.contains(tr_core::seeds::SeedFlags::DONT_STARVE),
                skyblock: skyblock_low_tiles,
                mechdusa: seeds.mechdusa(),
                ..Default::default()
            },
            difficulty,
            extra_gel: seeds.should_drop_extra_gel(),
        }
    }
}

/// `Filters.BySearch.FitsFilter` (`Filters.cs:18-37`): any
/// `IProvideSearchFilterString` in the entry's Info whose string contains
/// the query (case-insensitive). The port's providers: the name plate
/// (`NamePlateInfoElement.cs:33-40` — the localized name, known only), the
/// tag rows (`FilterProviderInfoElement.cs:41-48` — the tag's display text,
/// known only), the rare/boss markers (`RareSpawnBestiaryInfoElement.cs:20-27`,
/// `BossBestiaryInfoElement.cs:13-20` — tier ≥ 1), the search aliases
/// (`SearchAliasInfoElement.cs:14-21`) and the drop item names
/// (`ItemDropBestiaryInfoElement.cs:48-60` — tier ≥ 2,
/// `ContentSamples.ItemsByType[itemId].Name`, the LOCALIZED `Item.Name`).
/// The drop rows are gated by `ShouldShowItem` / `CanShowItemDropInUI`
/// (`ItemDropBestiaryInfoElement.cs:31-46`) over the live world state in
/// [`search_fits_world`].
pub fn search_fits(entry: &BestiaryEntryDef, unlock: UnlockState, search: &str) -> bool {
    search_fits_world(entry, unlock, search, &DropUiWorld::default())
}

/// [`search_fits`] with the live world state the drop-row `ShouldShowItem` /
/// `CanShowItemDropInUI` gate reads (`ItemDropBestiaryInfoElement.cs:31-59`).
pub fn search_fits_world(
    entry: &BestiaryEntryDef,
    unlock: UnlockState,
    search: &str,
    world: &DropUiWorld,
) -> bool {
    let known = unlock > UnlockState::NotKnownAtAll;
    let needle = search.to_lowercase();
    let hit = |s: &str| s.to_lowercase().contains(&needle);
    if known {
        let name = crate::ui::bestiary::entry_hover_text(entry, unlock);
        if hit(&name) {
            return true;
        }
        for t in tags::entry_tags(entry.net_id) {
            // Wrapped rows are still IProvideSearchFilterString members of
            // Info — the search walks Info, not the filter singletons.
            if hit(&crate::lang::text(tags::TAGS[t.tag as usize].key)) {
                return true;
            }
        }
        if has_rare_element(entry) && hit(&crate::lang::text("BestiaryInfo.IsRare")) {
            return true;
        }
        if is_boss_entry(entry.net_id) && hit(&crate::lang::text("BestiaryInfo.IsBoss")) {
            return true;
        }
        for alias in tags::search_aliases(entry.net_id) {
            if hit(alias) {
                return true;
            }
        }
    }
    if unlock >= UnlockState::CanShowStats {
        let expert = world.difficulty >= crate::npc_scaling::EXPERT;
        let master = world.difficulty >= crate::npc_scaling::MASTER;
        for row in crate::loot_db::drop_rows(entry.net_id) {
            // `ShouldShowItem` (`ItemDropBestiaryInfoElement.cs:31-46`): a row
            // is hidden from the search when any condition's
            // `CanShowItemDropInUI()` is false for the live world.
            if !row.conditions.iter().all(|c| {
                c.can_show_item_drop_in_ui(
                    &world.flags,
                    expert,
                    master,
                    world.extra_gel,
                    world.difficulty,
                )
            }) {
                continue;
            }
            // `ItemDropBestiaryInfoElement.cs:59` returns
            // `ContentSamples.ItemsByType[_droprateInfo.itemId].Name` — the
            // localized `Item.Name`, not the internal registry name.
            if hit(&crate::lang::item_name(row.item_id as u16)) {
                return true;
            }
        }
    }
    false
}

// --- EntryFilterer (EntryFilterer.cs) -------------------------------------------

/// `EntryFilterer<BestiaryEntry, IBestiaryEntryFilter>`
/// (`EntryFilterer.cs:6-100`). `AlwaysActiveFilters` stays empty (the
/// bestiary never adds one); the search filter object is `BySearch`.
#[derive(Clone, Debug, Default)]
pub struct EntryFilterer {
    /// `ActiveFilters` — indices into the `AvailableFilters` order, in
    /// toggle order (the C# list order; only membership is read).
    pub active: Vec<usize>,
    /// `_searchFilter`'s payload — `None` while null/whitespace
    /// (`SetSearchFilter:85-94`).
    pub search: Option<String>,
    /// The live world state the `BySearch` drop-row `ShouldShowItem` gate
    /// reads (`ItemDropBestiaryInfoElement.cs:31-46`); the port's carrier for
    /// the C# `Main`/`WorldGen` statics.
    pub drop_world: DropUiWorld,
}

impl EntryFilterer {
    /// `FitsFilter` (`:30-55`): the search gate first, then the active
    /// filters OR'd (empty active list passes everything).
    pub fn fits(&self, entry: &BestiaryEntryDef, unlock: UnlockState) -> bool {
        if let Some(s) = &self.search {
            if !search_fits_world(entry, unlock, s, &self.drop_world) {
                return false; // `:32-35`
            }
        }
        if self.active.is_empty() {
            return true; // `:43-46`
        }
        self.active
            .iter()
            .any(|&i| filter_fits(filter_at(i), entry, unlock)) // `:47-54`
    }

    /// `ToggleFilter` (`:57-68`).
    pub fn toggle(&mut self, i: usize) {
        if let Some(pos) = self.active.iter().position(|&x| x == i) {
            self.active.remove(pos);
        } else {
            self.active.push(i);
        }
    }

    /// `IsFilterActive` (`:70-78`) — the range gate included.
    pub fn is_active(&self, i: usize) -> bool {
        i < FILTER_COUNT && self.active.contains(&i)
    }

    /// `SetSearchFilter` (`:85-94`): whitespace clears the filter object.
    pub fn set_search(&mut self, text: &str) {
        if text.trim().is_empty() {
            self.search = None;
        } else {
            self.search = Some(text.to_string());
        }
    }

    /// `GetDisplayName` (`:96-99`): `Language.GetTextValueWith(
    /// "BestiaryInfo.Filters", new { ActiveFilters.Count })` — a NAMED
    /// substitution of the `Filters ({Count})` row (Game.json:1495), not a
    /// positional `string.Format` argument.
    pub fn display_name(&self) -> String {
        crate::lang::text_format_with(
            "BestiaryInfo.Filters",
            &[("Count", Substitution::Int(self.active.len() as i64))],
        )
    }
}

// --- the sorting-id order (ContentSamples.BestiaryHelper) ------------------------

/// `ContentSamples.NpcBestiarySortingId[netId]` — the entry's display index
/// (`NPCNetIdBestiaryInfoElement.cs:10`) and the `ByBestiarySortingId` key.
/// W4-e23 remainder 5: the table is the FULL vanilla NPC set's nine-key
/// order (`GetSortedBestiaryEntriesList`, `ID/ContentSamples.cs:751-759`, the
/// `Hide` rows removed `:757`, numbered from 1 `:1069-1077`), generated by
/// `tools/gen_bestiary_sorting_ids.py` — the absolute display numbers match
/// the vanilla, not the port's narrowed roster. An id outside the table
/// reads 0 (the C# dictionary would throw; the port's callers only pass
/// roster ids, and the `Hide`-folded segments read 0 like the C#'s absent
/// keys).
pub fn sorting_id(net_id: i32) -> i32 {
    crate::bestiary_sorting_ids::sorting_id(net_id)
}

// --- SortingSteps (SortingSteps.cs) ----------------------------------------------

/// One `IBestiarySortStep` — `RegisterSortSteps`' registration order
/// (`BestiaryDatabaseNPCsPopulator.cs:474-491`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortStep {
    UnlockState,
    BestiarySortingId,
    Alphabetical,
    NetId,
    Attack,
    Defense,
    Coins,
    Hp,
    BestiaryRarity,
}

/// The registered steps, in order (`:476-486`).
pub const SORT_STEPS: &[SortStep] = &[
    SortStep::UnlockState,
    SortStep::BestiarySortingId,
    SortStep::Alphabetical,
    SortStep::NetId,
    SortStep::Attack,
    SortStep::Defense,
    SortStep::Coins,
    SortStep::Hp,
    SortStep::BestiaryRarity,
];

/// `HiddenFromSortOptions` (`SortingSteps.cs:13`/`:42` true, the rest false).
pub fn step_hidden(step: SortStep) -> bool {
    matches!(step, SortStep::UnlockState | SortStep::NetId)
}

/// `GetDisplayNameKey` per step (`SortingSteps.cs:34-37` etc.).
pub fn step_display_name_key(step: SortStep) -> &'static str {
    match step {
        SortStep::UnlockState => "BestiaryInfo.Sort_Unlocks",
        SortStep::BestiarySortingId => "BestiaryInfo.Sort_BestiaryID",
        SortStep::Alphabetical => "BestiaryInfo.Sort_Alphabetical",
        SortStep::NetId => "BestiaryInfo.Sort_ID",
        SortStep::Attack => "BestiaryInfo.Sort_Attack",
        SortStep::Defense => "BestiaryInfo.Sort_Defense",
        SortStep::Coins => "BestiaryInfo.Sort_Coins",
        SortStep::Hp => "BestiaryInfo.Sort_HitPoints",
        SortStep::BestiaryRarity => "BestiaryInfo.Sort_Rarity",
    }
}

/// One entry's live sort inputs — the C# re-reads the provider/stats on
/// every compare (`SortEntries` runs `UpdateBeforeSorting` first,
/// `UIBestiaryTest.cs:320-333`); the port snapshots them per
/// `UpdateBestiaryContents`, the same refresh cadence.
pub struct SortKey<'a> {
    pub entry: &'a BestiaryEntryDef,
    /// `Icon.GetUnlockState` — the known bool, not the tier
    /// (`SortingSteps.cs:44-49`).
    pub known: bool,
    /// `entry.Info` carries an `NPCStatsReportInfoElement` (`BestiaryEntry.cs:
    /// 24-31`; town/critter entries do not). The `ByStat` null arm
    /// (`SortingSteps.cs:153-163`) sorts these after the card entries — K6-12.
    pub has_stats: bool,
    /// The localized name (`Language.GetTextValue(TypeName)`, `:136`).
    pub name: String,
    /// Precomputed [`culture_sort_key`] of `name` — the `Alphabetical` step
    /// compares these instead of rebuilding two Strings on every comparison
    /// (`SortingSteps.cs:138-140` does no per-compare allocation).
    pub name_sort_key: String,
    pub sorting_id: i32,
    pub stars: i32,
    pub damage: i32,
    pub defense: i32,
    pub value: f32,
    pub hp: i32,
}

/// The world state the `ByStat` sort's `NPC.ScaleStats` pipeline reads
/// (`NPC.cs:18190-18225`, `:18515-18521`): `difficulty` is `Main.Difficulty`
/// (`Main.cs:2901-2923`: Journey 0.5 / Classic 1 / Expert 2 / Master 3, plus
/// the For-the-Worthy bump). `SortScaling::default()` is a Classic world.
/// The getGoodWorld twin arms (`NPC.cs:18232-18261`) read the live NPC scan
/// (`NPC.AnyNPCs`) passed as `live_npcs`; the Expert+ player-count scale reads
/// `net_mode` + `player_slots` (`NPC.GetActivePlayerCount`, `NPC.cs:18540-18555`).
#[derive(Clone, Copy, Debug)]
pub struct SortScaling {
    pub difficulty: f32,
    pub hard_mode: bool,
    pub get_good_world: bool,
    pub downed_plant_boss: bool,
    pub net_mode: i32,
    /// A08-0107 — the `NPC.SetDefaults` seed tail flags (`NPC.cs:17883-17890`):
    /// `Main.zenithWorld` / `Main.remixWorld` / `Main.tenthAnniversaryWorld`.
    pub zenith_world: bool,
    pub remix_world: bool,
    pub tenth_anniversary: bool,
}

impl Default for SortScaling {
    fn default() -> Self {
        Self {
            difficulty: crate::npc_scaling::CLASSIC,
            hard_mode: false,
            get_good_world: false,
            downed_plant_boss: false,
            net_mode: 0,
            zenith_world: false,
            remix_world: false,
            tenth_anniversary: false,
        }
    }
}

/// The entry's `NPCStatsReportInfoElement` values at the world difficulty
/// (`NPCStatsReportInfoElement.cs:44-56` → `NPC.SetDefaults` →
/// `NPC.ScaleStats`, `NPC.cs:18190-18213`): the Expert-hardmode bump
/// (`:18195-18198`), the difficulty curves + `ScaleStats_ByDifficulty_Tweaks`
/// (`:18215-18522`), the player-count scale (`:18200-18203`, over
/// `player_slots` + `scaling.net_mode`) and the populator's `OnRefreshStats`
/// adjustments (`BestiaryDatabaseNPCsPopulator.cs:669-683`: EoW segments,
/// Pirate ship).
fn sort_stats(
    entry: &BestiaryEntryDef,
    scaling: SortScaling,
    live_npcs: &[i32],
    player_slots: &[(bool, bool)],
) -> crate::npc::EntryStats {
    let raw = crate::npc::entry_stats(
        entry.kind,
        entry.variant.unwrap_or(crate::npc::SlimeVariant::Blue),
    );
    let seed_adjust = crate::npc::SeedAdjust {
        zenith: scaling.zenith_world,
        get_good: scaling.get_good_world,
        tenth: scaling.tenth_anniversary,
        remix: scaling.remix_world,
    };
    let any_npcs = |t: i32| live_npcs.contains(&t);
    let env = crate::npc_scaling::ScalingEnv {
        difficulty: scaling.difficulty,
        hard_mode: scaling.hard_mode,
        get_good_world: scaling.get_good_world,
        downed_plant_boss: scaling.downed_plant_boss,
        net_mode: scaling.net_mode,
        any_npcs: &any_npcs,
    };
    let players = player_slots;
    let base = |kind: crate::npc::NpcKind, npc_type: i32, raw: &crate::npc::EntryStats, boss: bool| {
        // A08-0107 — `NPC.SetDefaults`' seed tail writes lifeMax/damage/defense
        // before `ScaleStats` (`NPC.cs:17883-17900`).
        let (life, damage, defense) = crate::npc::seed_adjusted_stats(
            kind,
            raw.hp,
            raw.damage,
            raw.defense,
            seed_adjust,
        );
        crate::npc_scaling::ScalingStats {
            npc_type,
            life,
            life_max: life,
            damage,
            defense,
            value: raw.value,
            knockback_resist: raw.kb,
            scale: 1.0,
            boss,
            friendly: false,
            town_npc: false,
            difficulty: scaling.difficulty,
            def_damage: 0,
            def_defense: 0,
            def_life_max: 0,
            stats_scaled_for_players: 0,
        }
    };
    let mut s = base(entry.kind, entry.net_id, &raw, is_boss_entry(entry.net_id));
    crate::npc_scaling::scale_stats(&mut s, &env, None, None, &players);
    // `OnRefreshStats` (`BestiaryDatabaseNPCsPopulator.cs:669-683`).
    if entry.net_id == 13 {
        // `GetEaterOfWorldsSegmentsCount` (`NPC.cs:51533-51540`): 70 when
        // `Main.expertMode`, else 65.
        let segments = if scaling.difficulty >= crate::npc_scaling::EXPERT {
            70
        } else {
            65
        };
        s.life_max *= segments;
    } else if entry.net_id == 491 {
        // `AdjustPirateShipStats`: 4 × `NPC(492).lifeMax` with the
        // `SetDefaults(492, { playerCountForMultiplayerDifficultyOverride =
        // 1 })` spawn params (`:674-683`).
        let cannon_raw = crate::npc::entry_stats(
            crate::npc::NpcKind::FlyingDutchmanCannon,
            crate::npc::SlimeVariant::Blue,
        );
        let mut cannon = base(
            crate::npc::NpcKind::FlyingDutchmanCannon,
            492,
            &cannon_raw,
            false,
        );
        crate::npc_scaling::scale_stats(&mut cannon, &env, Some(1), None, &players);
        s.life_max = 4 * cannon.life_max;
    }
    crate::npc::EntryStats {
        hp: s.life_max,
        damage: s.damage,
        defense: s.defense,
        value: s.value,
        kb: s.knockback_resist,
    }
}

/// Build the snapshot for one entry at the explicit world scaling — the
/// `ByStat` sort's `NPC.ScaleStats` inputs (`UIBestiaryTest.cs:323-336`
/// `UpdateBeforeSorting` → `RefreshStats` → `SetDefaults`). `live_npcs` is
/// the live active-NPC `type` list for the getGoodWorld twin arms'
/// `NPC.AnyNPCs(13/35/113)` (`NPC.cs:18232-18261` / `:18561-18575`). See
/// [`SortScaling`].
pub fn sort_key_with_scaling<'a>(
    entry: &'a BestiaryEntryDef,
    tracker: &WorldBestiary,
    scaling: SortScaling,
    live_npcs: &[i32],
    player_slots: &[(bool, bool)],
) -> SortKey<'a> {
    let unlock = crate::bestiary::unlock_state_gate(entry, tracker);
    // `NPC.ScaleStats` (`NPC.cs:18190-18213`) keys on `Main.Difficulty`
    // (Journey 0.5 / Classic 1 / Expert 2 / Master 3 + getGoodWorld) and
    // applies the per-type `ScaleStats_ByDifficulty_Tweaks`
    // (`:18227-18522`), so Master (3.0) and the boss tweaks reorder the
    // `ByStat` steps exactly like the C#.
    let stats = sort_stats(entry, scaling, live_npcs, player_slots);
    // `Alphabetical` compares the localized TypeName with NO unlock
    // gate (`SortingSteps.cs:136`) — unlike the hover text's "???".
    let name = {
        let localized = crate::lang::npc_name(entry.net_id);
        if localized.is_empty() {
            entry.name.to_string()
        } else {
            localized
        }
    };
    let name_sort_key = culture_sort_key(&name);
    SortKey {
        entry,
        known: unlock > UnlockState::NotKnownAtAll,
        has_stats: crate::bestiary::entry_has_stats(entry),
        name,
        name_sort_key,
        sorting_id: sorting_id(entry.net_id),
        stars: crate::bestiary_data::rarity_stars(entry),
        damage: stats.damage,
        defense: stats.defense,
        value: stats.value,
        hp: stats.hp,
    }
}

/// Build the snapshot for one entry. `expert` is the active world's
/// `Main.expertMode` (K6-13r, read by the EoW/Pirate stat adjustments); the
/// bool-only seam maps it to Expert 2.0 / Classic 1.0 with the default
/// (non-hardmode, non-goodworld) env. [`sort_key_with_scaling`] takes the
/// full `Main.Difficulty` + flags.
pub fn sort_key<'a>(
    entry: &'a BestiaryEntryDef,
    tracker: &WorldBestiary,
    expert: bool,
) -> SortKey<'a> {
    let scaling = SortScaling {
        difficulty: if expert {
            crate::npc_scaling::EXPERT
        } else {
            crate::npc_scaling::CLASSIC
        },
        ..Default::default()
    };
    sort_key_with_scaling(entry, tracker, scaling, &[], &[])
}

/// One step's `Compare` (`SortingSteps.cs`). Every roster entry carries the
/// net-id/name elements, so only the `ByStat` null arm fires: town/critter
/// entries have no `NPCStatsReportInfoElement` and sort after the card
/// entries (`:149-166`, K6-12).
pub fn compare_step(step: SortStep, x: &SortKey, y: &SortKey) -> Ordering {
    // `SortingSteps.ByStat.Compare`'s null arms (`:153-163`).
    let by_stat = |f: fn(&SortKey, &SortKey) -> Ordering| match (x.has_stats, y.has_stats) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => Ordering::Equal,
        (true, true) => f(x, y),
    };
    match step {
        // `y.GetUnlockState().CompareTo(x...)` — known first (`:48`).
        SortStep::UnlockState => y.known.cmp(&x.known),
        SortStep::BestiarySortingId => x.sorting_id.cmp(&y.sorting_id), // `:77`
        SortStep::Alphabetical => x
            .name_sort_key
            .cmp(&y.name_sort_key)
            .then_with(|| x.name.cmp(&y.name)), // `:136-140`
        SortStep::NetId => x.entry.net_id.cmp(&y.entry.net_id),         // `:31`
        SortStep::Attack => by_stat(|x, y| y.damage.cmp(&x.damage)),    // `:186`
        SortStep::Defense => by_stat(|x, y| y.defense.cmp(&x.defense)), // `:199`
        SortStep::Coins => by_stat(|x, y| y.value.total_cmp(&x.value)), // `:212`
        SortStep::Hp => by_stat(|x, y| y.hp.cmp(&x.hp)),                // `:225`
        SortStep::BestiaryRarity => y.stars.cmp(&x.stars),              // `:107`
    }
}

/// `string.CompareTo`'s culture-sensitive collation (`SortingSteps.cs:140`,
/// `CompareOptions.None`), approximated without an ICU dependency like
/// `ui::journey::compare_culture`: primary key = case-folded name with the
/// apostrophe/hyphen dropped (a linguistic collation gives them near-zero
/// primary weight; this is what orders "Brain of Cthulhu" before
/// "Brain Scrambler" in en-US, where ordinal puts 'S' (83) < 'o' (111));
/// secondary key = the raw names (case/raw tie-break). Accented letters fall
/// back to code-point order. Computed once per [`SortKey`] (C0723), never per
/// comparison.
fn culture_sort_key(s: &str) -> String {
    s.chars()
        .filter(|&c| c != '\'' && c != '-')
        .flat_map(|c| c.to_lowercase())
        .collect()
}

// --- EntrySorter (EntrySorter.cs) -------------------------------------------------

/// `EntrySorter<BestiaryEntry, IBestiarySortStep>` (`EntrySorter.cs:6-51`).
#[derive(Clone, Copy, Debug)]
pub struct EntrySorter {
    /// `_prioritizedStep` — the field default 0 (the hidden ByUnlockState).
    pub prioritized: usize,
}

impl Default for EntrySorter {
    fn default() -> Self {
        Self { prioritized: 0 }
    }
}

impl EntrySorter {
    /// `Compare` (`:17-40`): the prioritized step first (unless -1 — the
    /// port's `usize` never is), then every other step in list order.
    pub fn compare(&self, x: &SortKey, y: &SortKey) -> Ordering {
        let first = compare_step(SORT_STEPS[self.prioritized], x, y);
        if first != Ordering::Equal {
            return first; // `:20-27`
        }
        for (i, &step) in SORT_STEPS.iter().enumerate() {
            if i != self.prioritized {
                let c = compare_step(step, x, y);
                if c != Ordering::Equal {
                    return c; // `:28-38`
                }
            }
        }
        Ordering::Equal // `:39`
    }

    /// `SetPrioritizedStepIndex` (`:42-45`).
    pub fn set_prioritized(&mut self, index: usize) {
        self.prioritized = index;
    }

    /// `GetDisplayName` (`:47-50`).
    pub fn display_name(&self) -> String {
        crate::lang::text(step_display_name_key(SORT_STEPS[self.prioritized]))
    }
}

// --- the working set (UIBestiaryTest.FilterEntries/SortEntries) --------------------

/// `FilterEntries` + `SortEntries` (`UIBestiaryTest.cs:317-336`): the
/// original roster filtered, then sorted — returned as indices into
/// [`ENTRIES`] (the grid's working set). The C# `List.Sort` is unstable,
/// but the chain ends in the unique net ids, a total order — the stable
/// sort produces the identical permutation.
pub fn working_set(
    tracker: &WorldBestiary,
    filterer: &EntryFilterer,
    sorter: &EntrySorter,
    expert: bool,
) -> Vec<usize> {
    let scaling = SortScaling {
        difficulty: if expert {
            crate::npc_scaling::EXPERT
        } else {
            crate::npc_scaling::CLASSIC
        },
        ..Default::default()
    };
    working_set_with_scaling(tracker, filterer, sorter, scaling, &[], &[])
}

/// [`working_set`] with the full `Main.Difficulty` + world flags (`ByStat`
/// sort keys via [`sort_key_with_scaling`]).
pub fn working_set_with_scaling(
    tracker: &WorldBestiary,
    filterer: &EntryFilterer,
    sorter: &EntrySorter,
    scaling: SortScaling,
    live_npcs: &[i32],
    player_slots: &[(bool, bool)],
) -> Vec<usize> {
    let mut keys: Vec<(usize, SortKey)> = ENTRIES
        .iter()
        .enumerate()
        .filter(|(_, e)| filterer.fits(e, crate::bestiary::unlock_state_gate(e, tracker)))
        .map(|(i, e)| {
            let mut key = sort_key_with_scaling(e, tracker, scaling, live_npcs, player_slots);
            // `ContentSamples.NpcBestiarySortingId` has no key for the
            // Hide-folded rows (`CreateBestiarySortingIds` numbers the
            // surviving DB entries only, `ID/ContentSamples.cs:1069-1077`);
            // the port's helper mirrors that absence with 0. When such a
            // row is still in the port roster (the documented GAP rows),
            // give it the sentinel position so it sorts AFTER the visible
            // set instead of ahead of sorting id 1 (Guide). The raw
            // `sorting_id` value stays 0 for the table's own witness.
            if key.sorting_id == 0 {
                key.sorting_id = i32::MAX;
            }
            (i, key)
        })
        .collect();
    keys.sort_by(|(_, a), (_, b)| sorter.compare(a, b));
    keys.into_iter().map(|(i, _)| i).collect()
}

/// `GetIsFilterAvailableForEntries` (`UIBestiaryFilteringOptionsGrid.cs:192-207`)
/// over the whole original roster: forced display wins, else any entry that
/// fits AND is known. The availability test lists are built once from the
/// ORIGINAL roster (`SetupAvailabilityTest:62-78`) — the fits half is
/// tracker-independent for every filter but `ByUnlockState` (forced anyway).
pub fn filter_available(i: usize, tracker: &WorldBestiary) -> bool {
    let f = filter_at(i);
    if let Some(forced) = filter_forced_display(f) {
        return forced;
    }
    ENTRIES.iter().any(|e| {
        let unlock = crate::bestiary::unlock_state_gate(e, tracker);
        filter_fits(f, e, unlock) && unlock > UnlockState::NotKnownAtAll
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(net: i32) -> &'static BestiaryEntryDef {
        ENTRIES
            .iter()
            .find(|e| e.net_id == net)
            .unwrap_or_else(|| panic!("roster carries net {net}"))
    }

    #[test]
    fn the_filter_list_is_three_named_plus_the_common_tags() {
        // RegisterFilters (:493-503): 3 + 57 = 60.
        assert_eq!(FILTER_COUNT, 60);
        assert_eq!(filter_at(0), Filter::UnlockState);
        assert_eq!(filter_at(1), Filter::Boss);
        assert_eq!(filter_at(2), Filter::RareCreature);
        assert_eq!(filter_at(3), Filter::Tag(0)); // Biomes.Surface
        assert_eq!(filter_at(59), Filter::Tag(56)); // Biomes.StardustPillar
        // The icon frames: (14,3)/(15,3) on the 16x5 sheet, the rare
        // filter's whole Icon_Rank_Light, Surface frame 0.
        assert_eq!(filter_icon_frame(Filter::UnlockState), Some(62));
        assert_eq!(filter_icon_frame(Filter::Boss), Some(63));
        assert_eq!(filter_icon_frame(Filter::RareCreature), None);
        assert_eq!(filter_icon_frame(Filter::Tag(0)), Some(0));
        // ForcedDisplay: only the unlock filter.
        assert_eq!(filter_forced_display(Filter::UnlockState), Some(true));
        assert_eq!(filter_forced_display(Filter::Boss), None);
    }

    #[test]
    fn the_active_filters_or_and_the_search_gates_first() {
        // EntryFilterer.FitsFilter (:30-55): empty active passes all;
        // two active filters OR; the search ANDs on top.
        let mut f = EntryFilterer::default();
        let zombie = entry(3);
        assert!(f.fits(zombie, UnlockState::CanShowDropsWithDropRates));
        f.toggle(1); // Boss
        f.toggle(2); // Rare
        assert!(!f.fits(zombie, UnlockState::CanShowDropsWithDropRates));
        assert!(f.fits(entry(4), UnlockState::CanShowDropsWithDropRates)); // EoC boss
        assert!(f.fits(entry(45), UnlockState::CanShowDropsWithDropRates)); // Tim rare
        // Toggle off removes.
        f.toggle(1);
        assert!(!f.is_active(1));
        assert!(f.is_active(2));
        assert!(!f.is_active(FILTER_COUNT)); // the range gate (:72-75)
        // Whitespace search clears the object (:87-91).
        f.set_search("   ");
        assert!(f.search.is_none());
        f.set_search("tim");
        assert_eq!(f.search.as_deref(), Some("tim"));
    }

    #[test]
    fn the_boss_filter_drops_the_martian_saucer() {
        // ModifyEntriesThatNeedIt (:580): 395's BossBestiaryInfoElement is
        // removed — the saucer is a SetDefaults boss but not a boss ENTRY.
        assert!(crate::bestiary_data::set_defaults_boss(395));
        assert!(!is_boss_entry(395));
        assert!(is_boss_entry(4));
        // The pillars count without the SetDefaults flag (NPCID.cs:4871).
        assert!(!crate::bestiary_data::set_defaults_boss(517));
        assert!(is_boss_entry(517));
    }

    #[test]
    fn the_wrapped_tags_do_not_count_for_filter_membership() {
        // 175: the automated pass adds UndergroundJungle (:1252), the
        // manual pass removes it (:1712) then re-adds Jungle +
        // UndergroundJungle plainly (:1713-1717); ModifyEntriesThatNeedIt
        // wraps a SECOND UndergroundJungle (:530). The plain row survives,
        // so the filter still fits — but the wrap itself never matches.
        let tags175 = tags::entry_tags(175);
        assert!(tags175.iter().any(|t| t.tag == 21 && t.preferred));
        assert!(tags175.iter().any(|t| t.tag == 21 && !t.preferred));
        assert!(tags::has_tag(175, 21)); // the plain row carries membership
        // 52 keeps its plain Jungle tag (:1315-1319 adds it plainly) and
        // NightTime (:1315-1319, removed + re-added alongside
        // UndergroundJungle at :1719-1724) alongside the wrap (:532's
        // preference row) — both present, membership via the plain one.
        assert!(tags::has_tag(52, 20));
        assert!(tags::entry_tags(52).iter().any(|t| t.tag == 20 && t.preferred));
        // The sorting-id biome index reads the plain rows: 175's highest
        // common-filter tag is UndergroundJungle (21), not the wrap.
        assert_eq!(tags::lowest_biome_group_index(175), 21);
        // A tag the entry carries ONLY as a wrap would not fit — the
        // helper's `!preferred` gate is the reference-equality rule
        // (`Filters.ByInfoElement.FitsFilter`, Filters.cs:161-164).
        assert!(!tags::entry_tags(175).iter().any(|t| t.preferred && t.tag == 20));
    }

    #[test]
    fn the_sort_chain_runs_the_prioritized_step_first() {
        let _guard = crate::lang::test_lock().lock().unwrap();
        crate::lang::init(tr_core::localization::GameCulture::English);
        // EntrySorter.Compare (:17-40): default prioritized 0 = the hidden
        // ByUnlockState — known entries sort before unknown ones.
        let tracker = WorldBestiary::new();
        let sorter = EntrySorter::default();
        let mut known = sort_key(entry(3), &tracker, false);
        let unknown = sort_key(entry(3), &tracker, false);
        known.known = true;
        assert_eq!(sorter.compare(&known, &unknown), Ordering::Less);
        // Both known: the chain falls to ByBestiarySortingId (step 1).
        let mut a = sort_key(entry(3), &tracker, false);
        let mut b = sort_key(entry(2), &tracker, false);
        a.known = true;
        b.known = true;
        assert_eq!(
            sorter.compare(&a, &b),
            a.sorting_id.cmp(&b.sorting_id)
        );
        // Prioritizing Attack flips to damage-descending.
        let mut s = EntrySorter::default();
        s.set_prioritized(4); // ByAttack
        a.damage = 10;
        b.damage = 20;
        assert_eq!(s.compare(&a, &b), Ordering::Greater);
    }

    /// `NPC.ScaleStats` (`NPC.cs:18190-18213`) + `ScaleStats_ByDifficulty_Tweaks`
    /// (`:18227-18522`): the `ByStat` key uses `Main.Difficulty` (Master 3.0)
    /// and the per-type tweaks, not just a uniform Classic/Expert curve.
    #[test]
    fn the_stat_sort_keys_follow_the_difficulty_tweaks_and_master() {
        let _guard = crate::lang::test_lock().lock().unwrap();
        crate::lang::init(tr_core::localization::GameCulture::English);
        let tracker = WorldBestiary::new();
        let eoc = entry(4); // Eye of Cthulhu
        let classic = sort_key(eoc, &tracker, false);
        let expert = sort_key(eoc, &tracker, true);
        let master = sort_key_with_scaling(
            eoc,
            &tracker,
            SortScaling { difficulty: crate::npc_scaling::MASTER, ..Default::default() },
            &[],
            &[],
        );
        // Classic: the raw SetDefaults row.
        assert_eq!((classic.hp, classic.damage), (2800, 15));
        // Expert: x2 life curve then the 0.65 tweak (`NPC.cs:18273-18277`)
        // with the banker's round (`:18515-18518`) -> 3640; damage x2.
        assert_eq!((expert.hp, expert.damage), (3640, 30));
        // Master: x3 life curve, 0.65 * 0.85 (`CommonMasterBossLifeReduction`)
        // -> 4641; damage x3.
        assert_eq!((master.hp, master.damage), (4641, 45));
        assert_ne!(master.hp, expert.hp);
    }

    #[test]
    fn the_stat_sorts_push_the_no_card_entries_last() {
        // `SortingSteps.ByStat.Compare` returns 1/-1 when one side has no
        // `NPCStatsReportInfoElement` (`:149-166`): town NPCs (Santa 142) and
        // critters have no stat card, so they sort after the enemies (K6-12).
        let _guard = crate::lang::test_lock().lock().unwrap();
        crate::lang::init(tr_core::localization::GameCulture::English);
        let tracker = WorldBestiary::new();
        let town = sort_key(entry(142), &tracker, false); // Santa Claus
        let enemy = sort_key(entry(3), &tracker, false); // Zombie
        assert!(!town.has_stats);
        assert!(enemy.has_stats);
        for step in [SortStep::Attack, SortStep::Defense, SortStep::Coins, SortStep::Hp] {
            assert_eq!(compare_step(step, &town, &enemy), Ordering::Greater, "{step:?} town last");
            assert_eq!(compare_step(step, &enemy, &town), Ordering::Less, "{step:?} enemy first");
        }
        // Two card entries still compare by the value (HP descending here).
        let mut hi = sort_key(entry(3), &tracker, false);
        let mut lo = sort_key(entry(4), &tracker, false);
        hi.hp = 500;
        lo.hp = 50;
        assert_eq!(compare_step(SortStep::Hp, &hi, &lo), Ordering::Less);
    }

    #[test]
    fn the_sort_options_hide_the_two_machine_steps() {
        // HiddenFromSortOptions: ByUnlockState + ByNetId (7 visible).
        let visible: Vec<_> = SORT_STEPS.iter().filter(|s| !step_hidden(**s)).collect();
        assert_eq!(visible.len(), 7);
        assert_eq!(visible[0], &SortStep::BestiarySortingId);
        assert_eq!(visible[6], &SortStep::BestiaryRarity);
        // The re-click fallback target is the field default 0.
        assert_eq!(EntrySorter::default().prioritized, 0);
    }

    #[test]
    fn the_sorting_id_puts_the_town_roster_first() {
        let _guard = crate::lang::test_lock().lock().unwrap();
        crate::lang::init(tr_core::localization::GameCulture::English);
        // GetSortedBestiaryEntriesList's first key is the town priority
        // list (NPCID.cs:4429-4436): 22 Merchant, 17 Guide, 18 Nurse...
        // The FULL vanilla table (W4-e23 remainder 5) numbers them 1/2/3 —
        // the town roster leads the whole vanilla set, not just the port's.
        assert_eq!(sorting_id(22), 1);
        assert_eq!(sorting_id(17), 2);
        assert_eq!(sorting_id(18), 3);
        // The boss priority list ranks the EoC (4) before the EoW (13)
        // among the non-town non-critter entries (NPCID.cs:4418-4427).
        assert!(sorting_id(4) < sorting_id(13));
        // The absolute numbers are the vanilla's, NOT the roster position:
        // the Blue Slime (1) sits at 132 in the full set (the town + gold
        // critter + boss rows interleave ahead of it), not 1.
        assert_eq!(sorting_id(1), 132);
        assert_eq!(sorting_id(398), 546); // the Moon Lord closes the set
        // Every non-Hide roster entry carries a unique positive number; the
        // Hide-folded segments read 0 (the C#'s absent dictionary keys).
        let mut ids: Vec<i32> = ENTRIES
            .iter()
            .map(|e| sorting_id(e.net_id))
            .filter(|&id| id > 0)
            .collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "the non-Hide roster numbers are unique");
        assert!(ids[0] >= 1);
    }

    /// W4-e23 final 4 — the d42 roster join (NPCID 578-630, tip 9b22c091)
    /// vs the full-vanilla sorting table: the generator replays the
    /// DECOMPILED SetDefaults/NPCID sources, never the port roster, so the
    /// 53-kind wave cannot drift it. Every band id either carries a
    /// positive number or is a `NPCBestiaryDrawOffset.Hide` fold reading 0
    /// (the 13 hidden band ids: 579/589/591/593/595-598/600/603/609/622/623
    /// — the antlion larvae, the torch-zombie variant, the gold goldfish
    /// walker, the four dragonfly colours, the grebe/turtle/seagull twins,
    /// the blood eel body/tail). The table stays the 546-permutation.
    /// WRITTEN, NOT RUN (code-only mode).
    #[test]
    fn the_sorting_table_covers_the_d42_band_and_holds_the_hide_invariant() {
        use crate::bestiary_sorting_ids::SORTING_IDS;
        assert_eq!(SORTING_IDS.len(), 546);
        // The numbering is a 1..=546 permutation (CreateBestiarySortingIds
        // numbers the survivors from 1, ID/ContentSamples.cs:1069-1077).
        let mut nums: Vec<i32> = SORTING_IDS.iter().map(|&(_, n)| n).collect();
        nums.sort_unstable();
        assert_eq!(nums, (1..=546).collect::<Vec<_>>());
        // The d42 band: every id resolves visible XOR Hide-folded.
        const HIDDEN_BAND: &[i32] = &[579, 589, 591, 593, 595, 596, 597, 598, 600, 603, 609, 622, 623];
        for net in 578..=630 {
            let id = sorting_id(net);
            if HIDDEN_BAND.contains(&net) {
                assert_eq!(id, 0, "net {net} is a Hide fold");
            } else {
                assert!(id > 0, "net {net} carries a vanilla number");
            }
        }
        // Spot rows from the band: the Maggot (606) and the Gnome (624)
        // are visible critter/enemy rows; the GoldGoldfish (592) rides the
        // gold-critter priority block ahead of the plain critters.
        assert!(sorting_id(606) > 0);
        assert!(sorting_id(624) > 0);
        assert!(sorting_id(592) > 0 && sorting_id(592) < sorting_id(606));
    }

    #[test]
    fn the_search_matches_names_aliases_and_known_tags_only() {
        let _guard = crate::lang::test_lock().lock().unwrap();
        crate::lang::init(tr_core::localization::GameCulture::English);
        let eoc = entry(4);
        // Unknown entries match nothing (every provider gates on tier).
        assert!(!search_fits(eoc, UnlockState::NotKnownAtAll, "eye"));
        assert!(!search_fits(eoc, UnlockState::NotKnownAtAll, "eoc"));
        let known = UnlockState::CanShowDropsWithDropRates;
        // The alias row (:643) is a RAW string — no localization needed.
        assert!(search_fits(eoc, known, "eoc"));
        assert!(search_fits(eoc, known, "EOC")); // case-insensitive
        assert!(!search_fits(eoc, known, "zzzznope"));
        // The localized providers (name / boss marker / tag text) need the
        // resource files; without them the manager returns the key itself,
        // so pin the gate against `lang::text` like the flavor-text test.
        let boss_text = crate::lang::text("BestiaryInfo.IsBoss");
        assert_eq!(
            search_fits(eoc, known, &boss_text.to_lowercase()),
            true,
            "the boss marker's own display text always matches"
        );
        // The Zombie 3 carries NightTime (:981); its tag text matches when
        // the resources are loaded (else the key string is the haystack).
        let night = crate::lang::text("Bestiary_Times.NightTime");
        assert!(search_fits(entry(3), known, &night.to_lowercase()));
        // The drop rows compare the LOCALIZED `Item.Name`
        // (`ItemDropBestiaryInfoElement.cs:59`): the Blue Slime's Gel (23).
        let gel = crate::lang::item_name(23).to_lowercase();
        assert!(!gel.is_empty());
        assert!(search_fits(entry(1), known, &gel), "drop search uses lang::item_name");
    }

    #[test]
    fn the_search_hides_drops_whose_conditions_are_false_in_the_live_world() {
        // `ItemDropBestiaryInfoElement.ShouldShowItem` /
        // `CanShowItemDropInUI` (`ItemDropBestiaryInfoElement.cs:31-59`): the
        // EoC's Eye Mask (2112) is a NotExpert drop (`DropBasedOnExpertMode`),
        // so its name is searchable in a Classic world and hidden in Expert;
        // the permacondition Suspicious Looking Eye (43) on the Demon Eye (2)
        // is never searchable.
        let _guard = crate::lang::test_lock().lock().unwrap();
        crate::lang::init(tr_core::localization::GameCulture::English);
        let eoc = entry(4);
        let known = UnlockState::CanShowDropsWithDropRates;
        let mask = crate::lang::item_name(2112).to_lowercase();
        assert!(!mask.is_empty());
        assert!(search_fits_world(eoc, known, &mask, &DropUiWorld::default()));
        let expert = DropUiWorld { difficulty: crate::npc_scaling::EXPERT, ..Default::default() };
        assert!(!search_fits_world(eoc, known, &mask, &expert));
        let eye = crate::lang::item_name(43).to_lowercase();
        assert!(!eye.is_empty());
        assert!(!search_fits_world(entry(2), known, &eye, &DropUiWorld::default()));
    }

    #[test]
    fn the_working_set_filters_then_sorts() {
        let _guard = crate::lang::test_lock().lock().unwrap();
        crate::lang::init(tr_core::localization::GameCulture::English);
        let tracker = WorldBestiary::new();
        let mut filterer = EntryFilterer::default();
        let sorter = EntrySorter::default();
        // No filters: the whole roster in sorting-id order (all unknown,
        // step 0 ties, step 1 = the sorting id).
        let all = working_set(&tracker, &filterer, &sorter, false);
        assert_eq!(all.len(), ENTRIES.len());
        assert_eq!(ENTRIES[all[0]].net_id, 22);
        // Boss-only: every survivor is a boss entry.
        filterer.toggle(1);
        let bosses = working_set(&tracker, &filterer, &sorter, false);
        assert!(!bosses.is_empty());
        assert!(bosses.iter().all(|&i| is_boss_entry(ENTRIES[i].net_id)));
        assert!(bosses.len() < all.len());
    }

    #[test]
    fn the_availability_test_forces_unlock_and_gates_the_rest() {
        // A fresh world knows nothing: only the forced unlock filter shows.
        let tracker = WorldBestiary::new();
        assert!(filter_available(0, &tracker));
        assert!(!filter_available(1, &tracker)); // Boss — nothing known
        assert!(!filter_available(3, &tracker)); // Surface tag
    }

    #[test]
    fn the_filter_label_fills_the_named_count_substitution() {
        let _guard = crate::lang::test_lock().lock().unwrap();
        crate::lang::init(tr_core::localization::GameCulture::English);
        // GetDisplayName (:96-99): `Language.GetTextValueWith(
        // "BestiaryInfo.Filters", new { ActiveFilters.Count })` — the row is
        // `Filters ({Count})` (Game.json:1495), so `{Count}` is a NAMED
        // substitution (`LocalizedText.FormatWith`); `text_args`' positional
        // `format_net` would leave the literal braces in place.
        let mut f = EntryFilterer::default();
        let expect = |count: i64| {
            crate::lang::text_format_with(
                "BestiaryInfo.Filters",
                &[("Count", Substitution::Int(count))],
            )
        };
        assert_eq!(f.display_name(), expect(0));
        assert!(
            !f.display_name().contains("{Count}"),
            "the named substitution resolves: {}",
            f.display_name()
        );
        f.toggle(1);
        f.toggle(2);
        assert_eq!(f.display_name(), expect(2));
    }

    #[test]
    fn the_alphabetical_step_uses_culture_order() {
        // `SortingSteps.cs:140` `textValue.CompareTo` is culture-aware: en-US
        // orders "Brain of Cthulhu" before "Brain Scrambler" (the primary
        // weight of 'o' < 's'), where ordinal byte order puts 'S' (83) first.
        let tracker = WorldBestiary::new();
        let mut of = sort_key(entry(3), &tracker, false);
        let mut scr = sort_key(entry(3), &tracker, false);
        of.name = "Brain of Cthulhu".to_string();
        of.name_sort_key = culture_sort_key(&of.name);
        scr.name = "Brain Scrambler".to_string();
        scr.name_sort_key = culture_sort_key(&scr.name);
        assert_eq!(compare_step(SortStep::Alphabetical, &of, &scr), Ordering::Less);
        assert_eq!(compare_step(SortStep::Alphabetical, &scr, &of), Ordering::Greater);
        // A hyphen gets a near-zero primary weight ("Alien-Hornisse" == "Alienhornisse").
        let mut hy = sort_key(entry(3), &tracker, false);
        let mut plain = sort_key(entry(3), &tracker, false);
        hy.name = "Alien-Hornisse".to_string();
        hy.name_sort_key = culture_sort_key(&hy.name);
        plain.name = "Alienhornisse".to_string();
        plain.name_sort_key = culture_sort_key(&plain.name);
        assert_eq!(compare_step(SortStep::Alphabetical, &hy, &plain), Ordering::Less);
    }

    #[test]
    fn a5_c0723_alphabetical_uses_precomputed_culture_key() {
        // C0723: the culture key is built once when the SortKey is built and
        // compared directly; only the raw-name tie-break reads `name`.
        let tracker = WorldBestiary::new();
        let key = sort_key(entry(3), &tracker, false);
        assert_eq!(key.name_sort_key, culture_sort_key(&key.name));
        assert_eq!(key.name_sort_key, key.name.to_lowercase());

        // The primary key drops apostrophes/hyphens and case-folds.
        assert_eq!(culture_sort_key("Alien-Hornisse"), "alienhornisse");
        assert_eq!(culture_sort_key("Brain of Cthulhu"), "brain of cthulhu");
        assert_eq!(culture_sort_key("Torch"), "torch");

        // Comparison order is preserved: primary key, then raw tie-break.
        let mut a = sort_key(entry(3), &tracker, false);
        let mut b = sort_key(entry(3), &tracker, false);
        a.name = "Brain of Cthulhu".to_string();
        a.name_sort_key = culture_sort_key(&a.name);
        b.name = "Brain Scrambler".to_string();
        b.name_sort_key = culture_sort_key(&b.name);
        assert_eq!(compare_step(SortStep::Alphabetical, &a, &b), Ordering::Less);
        assert_eq!(compare_step(SortStep::Alphabetical, &b, &a), Ordering::Greater);

        let mut c = sort_key(entry(3), &tracker, false);
        let mut d = sort_key(entry(3), &tracker, false);
        c.name = "Torch".to_string();
        c.name_sort_key = culture_sort_key(&c.name);
        d.name = "torch".to_string();
        d.name_sort_key = culture_sort_key(&d.name);
        assert_eq!(c.name_sort_key, d.name_sort_key);
        assert_eq!(compare_step(SortStep::Alphabetical, &c, &d), Ordering::Less);

        // Source pin: compare_step no longer calls a per-comparison key builder.
        let src = include_str!("bestiary_filter.rs").replace("\r\n", "\n");
        let head = &src[..src.find("#[cfg(test)]").expect("tests module")];
        let compare = &head[head.find("pub fn compare_step(").expect("compare_step")..
            head.find("fn culture_sort_key(").expect("culture_sort_key")];
        assert!(compare.contains("x\n            .name_sort_key\n            .cmp(&y.name_sort_key)"));
        assert!(
            !compare.contains("culture_sort_key("),
            "compare_step must not rebuild the culture key per comparison"
        );
        assert!(!head.contains("fn compare_culture("));
    }

    #[test]
    fn the_stat_sort_reads_the_live_twin_boss_npcs() {
        // `ScaleStats_ByDifficulty_Tweaks` (`NPC.cs:18232-18261`) /
        // `ScaleStats_ForExpertHardmode` (`:18561-18575`): in a For-the-Worthy
        // world the Eater of Souls (type 6) arm reads `NPC.AnyNPCs(13)`.
        let tracker = WorldBestiary::new();
        let scaling = SortScaling {
            difficulty: crate::npc_scaling::MASTER,
            hard_mode: true,
            get_good_world: true,
            ..Default::default()
        };
        let alone = sort_key_with_scaling(entry(6), &tracker, scaling, &[], &[]);
        let with_eow = sort_key_with_scaling(entry(6), &tracker, scaling, &[13], &[]);
        assert_ne!(with_eow.hp, alone.hp);
        // A live NPC other than the twin id does not change the key.
        let other = sort_key_with_scaling(entry(6), &tracker, scaling, &[4], &[]);
        assert_eq!(other.hp, alone.hp);
    }
}
