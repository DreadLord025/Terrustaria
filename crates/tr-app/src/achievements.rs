//! The achievements framework — `Achievement` = a named condition set
//! (`Achievement.cs:11-120`), the manager registry (`AchievementManager`) and
//! the `AchievementsHelper` reporting surface
//! (`GameContent/Achievements/AchievementsHelper.cs`).
//!
//! The registry is the **full 137-row** `AchievementInitializer.Load`
//! (`Initializers/AchievementInitializer.cs:13-441`): every
//! `new Achievement("NAME")` block with its `AddCondition` calls, then the
//! `RegisterIconIndex` pass (`:445-582`, the icon frame each row draws from
//! `Images/UI/Achievements`), the `RegisterAchievementCategory` pass
//! (`:584-736`, the filter buttons) and the `UseTracker*` flags. The table
//! itself lives in [`crate::achievements_data`]; this module is the runtime.
//!
//! `ui::achievements` draws the menu (`UIAchievementsMenu` + its
//! `UIAchievementListItem` rows) on top of this registry.
//!
//! The vanilla save is Rijndael-CBC+BSON with the "RELOGIC-TERRARIA" key
//! (`AchievementManager.cs:40-79`); the port writes its own text format at
//! `achievements.trdat` (documented deviation: writing the vanilla format
//! would touch a real install's `achievements.dat`).

use std::path::{Path, PathBuf};

pub use crate::achievements_data::{Cond, Row, Tracker, ROWS};
use crate::achievements_data::ROWS as REGISTRY;
use tr_core::bestiary::KillTracker;

/// `AchievementCategory.cs` — `None = -1` exists in the enum but no
/// registry row carries it: `Achievement._category` is an unset enum field
/// whose CLR default is `0 = Slayer`, so `GAIN_TORCH_GODS_FAVOR` (the row
/// `AchievementInitializer` never passes to `RegisterAchievementCategory`)
/// filters as Slayer (`Achievement.cs:25`; W4-g53 census correction).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    None,
    Slayer,
    Collector,
    Explorer,
    Challenger,
}

impl Category {
    /// The four toggle buttons, in `UIToggleImage` order
    /// (`UIAchievementsMenu.cs`'s `_categoryButtons` loop, `j = 0..3`):
    /// Slayer, Collector, Explorer, Challenger.
    pub const FILTERS: [Category; 4] = [
        Category::Slayer,
        Category::Collector,
        Category::Explorer,
        Category::Challenger,
    ];

    /// The tooltip key of the category button
    /// (`UIAchievementsMenu.Draw`'s switch): `Achievements.SlayerCategory` …
    pub fn tooltip_key(self) -> &'static str {
        match self {
            Category::None => "Achievements.NoCategory",
            Category::Slayer => "Achievements.SlayerCategory",
            Category::Collector => "Achievements.CollectorCategory",
            Category::Explorer => "Achievements.ExplorerCategory",
            Category::Challenger => "Achievements.ChallengerCategory",
        }
    }

    /// `(int)Category` — the icon frame column of
    /// `Achievement_Categories.Frame(4, 2, …)` and the filter-button index.
    pub fn index(self) -> i32 {
        match self {
            Category::None => -1,
            Category::Slayer => 0,
            Category::Collector => 1,
            Category::Explorer => 2,
            Category::Challenger => 3,
        }
    }

    /// `(AchievementCategory)index` (the `FilterList` cast, clamped to the
    /// enum's range so a stray id reads as `None`).
    pub fn from_index(index: usize) -> Category {
        match index {
            0 => Category::Slayer,
            1 => Category::Collector,
            2 => Category::Explorer,
            3 => Category::Challenger,
            _ => Category::None,
        }
    }
}

/// What one condition listens for — the `AchievementsHelper.Notify*` family
/// narrowed to the ported systems.
///
/// A single vanilla condition can list **many** ids and completes on any of
/// them (`NPCKilledCondition.Create(13, 14, 15)` is one condition named
/// `NPC_KILLED_13`, `NPCKilledCondition.cs:20-30`), so the single-id variants
/// are the event shape and the `…Any` variants carry the initializer's
/// multi-id rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CondKind {
    /// `NPCKilledCondition` — the NPC net id.
    NpcKilled(i32),
    /// The multi-id `NPCKilledCondition(params short[])`.
    NpcKilledAny(&'static [i32]),
    /// `ItemPickupCondition` — the item id.
    ItemPickup(u16),
    /// The multi-id `ItemPickupCondition(params short[])`.
    ItemPickupAny(&'static [u16]),
    /// `TileDestroyedCondition` — the tile kind.
    TileDestroyed(u16),
    /// The multi-id `TileDestroyedCondition(params short[])`.
    TileDestroyedAny(&'static [u16]),
    /// `ItemCraftCondition` — the crafted id (the port's craft event shape;
    /// vanilla's condition class reuses the `ITEM_PICKUP_` name prefix,
    /// `ItemCraftCondition.cs:8`).
    ItemCraft(u16),
    /// The multi-id `ItemCraftCondition(params short[])` — e.g. the
    /// `ItemID.Sets.Workbenches` set of `BENCHED`.
    ItemCraftAny(&'static [u16]),
    /// `ProgressionEventCondition` — the `Main._progressionEvent` id.
    ProgressionEvent(u32),
    /// `CustomFlagCondition` — the named flag (`Peek`/`Use`/`Equip`/…).
    Custom(&'static str),
    /// `CustomIntCondition` — a counted condition with its max.
    CustomInt(&'static str, i32),
    /// `CustomFloatCondition` — the float tracker, stored as its whole value
    /// (every shipped row's max is integral: 10000f, 1106688f).
    CustomFloat(&'static str, i32),
}

/// One `AchievementCondition`: the listener kind plus the tracker state
/// (`Completed` + the int tracker's value, `AchievementCondition.cs:9-45`).
#[derive(Clone, Debug)]
pub struct Condition {
    /// The condition's dictionary key (`NPC_KILLED_4`, `ITEM_PICKUP_9`,
    /// `TILE_DESTROYED_12`, `PROGRESSION_EVENT_8`, `Pick`, `Use`, …) — the
    /// vanilla `AchievementCondition.Name`, which the save file keys on.
    pub name: String,
    pub kind: CondKind,
    /// The int tracker's progress (`ConditionIntTracker.Value`).
    pub value: i32,
    /// `CustomFloatCondition`'s sub-unit fraction: the C# tracker is a float
    /// (`CustomFloatCondition.cs:10`), and its hooks add `pixelsMoved`/
    /// `coinsSpent` per event, so discarding the remainder would lose
    /// distance. Unused (0) by the int and complete-on-event conditions.
    pub frac: f32,
    /// The int tracker's target (`CustomIntCondition`'s max); 1 = the plain
    /// complete-on-event conditions.
    pub max: i32,
    /// `IsCompleted`.
    pub completed: bool,
}

impl Condition {
    fn new(name: String, kind: CondKind) -> Self {
        let max = match kind {
            CondKind::CustomInt(_, max) | CondKind::CustomFloat(_, max) => max.max(1),
            _ => 1,
        };
        Self {
            name,
            kind,
            value: 0,
            frac: 0.0,
            max,
            completed: false,
        }
    }
}

/// `Achievement` (`Achievement.cs:11-120`): complete when every condition is
/// (`IsCompleted => _completedCount == _conditions.Count`). W4-e22: every
/// shipped row carries at least one condition — the initializer's four
/// `CreateMany` rows are expanded 1:1 (`AchievementInitializer.cs:97/131/
/// 188-190/288-291`), so no row is born complete.
#[derive(Clone, Debug)]
pub struct Achievement {
    pub name: &'static str,
    /// `Achievement.Id` — the construction-order index the list sorts by
    /// (`UIAchievementListItem.CompareTo`).
    pub id: u16,
    pub category: Category,
    /// `RegisterIconIndex`'s value: the 64 px icon's index on the
    /// 8-per-row `Images/UI/Achievements` sheet (the locked copy rides
    /// +528 px, `UIAchievementListItem`'s `_iconFrameLocked`).
    pub icon: u16,
    pub conditions: Vec<Condition>,
    /// `Achievement._tracker` — `UseTrackerFromCondition` /
    /// `UseConditionsCompletedTracker`.
    pub tracker: Option<Tracker>,
    pub completed: bool,
}

impl Achievement {
    fn from_row(row: &Row, id: u16) -> Self {
        Self {
            name: row.name,
            id,
            category: row.category,
            icon: row.icon,
            conditions: row.conditions.iter().map(Condition::from).collect(),
            tracker: row.tracker,
            completed: false,
        }
    }

    fn is_completed(&self) -> bool {
        self.conditions.iter().all(|c| c.completed)
    }

    /// `UIAchievementListItem.GetTrackerValues` (`:207-225`) — `(value, max)`
    /// as floats (the C# returns `(decimal)tracker.Value, (decimal)tracker.MaxValue`):
    /// a `CustomFloat` tracker keeps its sub-unit `frac` in the value, and the
    /// caller truncates to int only for the text readout (`:137`). `None`
    /// when the row carries no tracker.
    pub fn tracker_values(&self) -> Option<(f32, f32)> {
        match self.tracker {
            Some(Tracker::ConditionsCompleted) => {
                let done = self.conditions.iter().filter(|c| c.completed).count() as f32;
                Some((done, self.conditions.len() as f32))
            }
            Some(Tracker::FromCondition(name)) => self
                .conditions
                .iter()
                .find(|c| c.name == name)
                .map(|c| match c.kind {
                    CondKind::CustomFloat(..) => (c.value as f32 + c.frac, c.max as f32),
                    _ => (c.value as f32, c.max as f32),
                }),
            None => None,
        }
    }
}

impl Condition {
    /// The initializer's `AddCondition` shape into the runtime condition,
    /// keeping vanilla's `AchievementCondition.Name` keys.
    fn from(cond: &Cond) -> Self {
        let (kind, name) = match *cond {
            Cond::Npc(id) => (CondKind::NpcKilled(id), format!("NPC_KILLED_{id}")),
            Cond::Npcs(ids) => (
                CondKind::NpcKilledAny(ids),
                format!("NPC_KILLED_{}", ids[0]),
            ),
            Cond::Item(id) => (CondKind::ItemPickup(id), format!("ITEM_PICKUP_{id}")),
            Cond::Items(ids) => (
                CondKind::ItemPickupAny(ids),
                format!("ITEM_PICKUP_{}", ids[0]),
            ),
            Cond::Tile(id) => (
                CondKind::TileDestroyed(id),
                format!("TILE_DESTROYED_{id}"),
            ),
            Cond::Tiles(ids) => (
                CondKind::TileDestroyedAny(ids),
                format!("TILE_DESTROYED_{}", ids[0]),
            ),
            // `ItemCraftCondition` names its conditions with the
            // `ITEM_PICKUP_` prefix (`ItemCraftCondition.cs:8`).
            Cond::Craft(id) => (
                CondKind::ItemCraft(id),
                format!("ITEM_PICKUP_{id}"),
            ),
            Cond::Crafts(ids) => (
                CondKind::ItemCraftAny(ids),
                format!("ITEM_PICKUP_{}", ids[0]),
            ),
            Cond::Progression(id) => (
                CondKind::ProgressionEvent(id),
                format!("PROGRESSION_EVENT_{id}"),
            ),
            Cond::Flag(flag) => (CondKind::Custom(flag), flag.to_string()),
            Cond::Int(name, max) => (CondKind::CustomInt(name, max), name.to_string()),
            Cond::Float(name, max) => (CondKind::CustomFloat(name, max), name.to_string()),
        };
        Condition::new(name, kind)
    }
}

/// `SoundID.AchievementComplete` (`SoundID.cs:842`,
/// `CreateTrackable("achievement_complete")` `:1205-1229`): one variation, volume
/// 1, no pitch variance, `SoundType.Sound`, uncapped — the tracked style the
/// completion subscriber plays (`AchievementInitializer.cs:731-734`).
pub fn achievement_complete_style() -> crate::tracked_sound::TrackedStyle {
    crate::tracked_sound::TrackedStyle {
        cue: "achievement_complete",
        variations: 1,
        volume: 1.0,
        pitch_variance: 0.0,
        sound_type: crate::tracked_sound::SoundType::Sound,
        max_tracked_instances: 0,
    }
}

/// The C# hooks' increment: `Value++`/`Value += x` on an int or float
/// condition (`AchievementsHelper.cs:403-427`).
#[derive(Clone, Copy)]
enum NotifyAmount {
    Int(i32),
    Float(f32),
}

/// `AchievementsHelper`'s MechaMayhem statics (`AchievementsHelper.cs:19-25`):
/// `mayhemOK` + the three `mayhemNdown` latches. The machine grants
/// MECHA_MAYHEM (progression 21) when all three mechanical bosses fall while
/// all three were present at the last spawn (`MechaMayhem_Start`). The C#
/// keeps these as `AchievementsHelper` statics; the port carries them on the
/// manager so a fresh registry starts clean (the headless-test convention).
#[derive(Clone, Copy, Debug, Default)]
pub struct MechaMayhem {
    /// `mayhemOK` (`:19`): set by `MechaMayhem_Start` when Prime + Destroyer +
    /// BOTH Twins are alive; cleared by a kill whose family is already gone.
    pub ok: bool,
    /// `mayhem1down` (`:21`): a Twin (125/126) fell while the run was live.
    pub twins_down: bool,
    /// `mayhem2down` (`:23`): the Destroyer (134) fell while the run was live.
    pub destroyer_down: bool,
    /// `mayhem3down` (`:25`): Skeletron Prime (127) fell while the run was live.
    pub prime_down: bool,
}

/// `AchievementManager`: the registry + the notification surface.
#[derive(Clone, Debug, Default)]
pub struct AchievementManager {
    pub list: Vec<Achievement>,
    /// `AchievementManager._savePath` (`AchievementManager.cs:25`, bound in the
    /// constructor `:41-55`). The port binds it at bootstrap
    /// (`App::bind_achievements_save_path`) so a headless test App never
    /// touches the real `achievements.trdat`.
    pub save_path: Option<PathBuf>,
    /// `AchievementManager.OnAchievementCompleted` (`AchievementManager.cs:39`,
    /// fired from `AchievementCompleted` `:200-207`): the names of the rows
    /// completed since the last drain, in registry order. The C# fires the
    /// event once per completing row (`Achievement.OnConditionComplete`,
    /// `Achievement.cs:93-108`); the port queues them here and the App drains
    /// the queue into the notification tracker + the chat/sound subscriber
    /// (`App::drain_achievement_completions`).
    pub completed_events: Vec<&'static str>,
    /// `AchievementsHelper._isMining` (`AchievementsHelper.cs:15`): set only
    /// around the local player's pick/hammer/axe/drill item-checks, so
    /// `NotifyTileDestroyed` counts a tool break and not a bomb/cascade/net
    /// tile change (`:51`).
    pub is_mining: bool,
    /// `AchievementsHelper`'s MechaMayhem statics (`AchievementsHelper.cs:19-25`)
    /// — the MECHA_MAYHEM (progression 21) run state, see [`MechaMayhem`].
    pub mecha_mayhem: MechaMayhem,
}

impl AchievementManager {
    /// `AchievementInitializer.Load` — the full registry in construction
    /// order (`CreateAchievementsList`'s `_achievements.Values`, which
    /// preserves insertion).
    pub fn registry() -> Self {
        Self {
            list: REGISTRY
                .iter()
                .enumerate()
                .map(|(id, row)| Achievement::from_row(row, id as u16))
                .collect(),
            save_path: None,
            completed_events: Vec::new(),
            is_mining: false,
            mecha_mayhem: MechaMayhem::default(),
        }
    }

    /// `AchievementManager.Register`'s completion event shape — the caller
    /// learns which achievement just finished (`OnAchievementCompleted`).
    pub fn notify(&mut self, kind: CondKind) -> Option<&'static str> {
        self.notify_with(kind, NotifyAmount::Int(1))
    }

    /// The shared dispatch behind every notify wrapper. A plain condition is
    /// `AchievementCondition.Complete()`d (`AchievementCondition.cs:37-47`);
    /// the custom ones take `amount` through their `Value` setters, which
    /// clamp to `[0, max]` and complete at the maximum
    /// (`CustomIntCondition.cs:15-32`, `CustomFloatCondition.cs:14-33`).
    fn notify_with(&mut self, kind: CondKind, amount: NotifyAmount) -> Option<&'static str> {
        // `AchievementsHelper.NotifyTileDestroyed` (`AchievementsHelper.cs:49-55`):
        // `if (!Main.gameMenu && _isMining && OnTileDestroyed != null)` — only
        // the local player's pick/hammer/axe/drill item-check sets
        // `CurrentlyMining` (`_isMining`, `Player.cs:46154-46177`/`:54440-54479`),
        // so a tile destroyed by a bomb, a cascade or a net update never counts.
        if matches!(
            kind,
            CondKind::TileDestroyed(_) | CondKind::TileDestroyedAny(_)
        ) && !self.is_mining
        {
            return None;
        }
        let mut done = None;
        let mut newly_completed: Vec<&'static str> = Vec::new();
        for a in &mut self.list {
            if a.completed {
                continue;
            }
            let mut touched = false;
            for c in &mut a.conditions {
                if c.completed || !matches_kind(c.kind, kind) {
                    continue;
                }
                touched = true;
                match c.kind {
                    CondKind::CustomFloat(..) => {
                        let delta = match amount {
                            NotifyAmount::Int(d) => d as f32,
                            NotifyAmount::Float(d) => d,
                        };
                        // `Utils.Clamp(value, 0f, _maxValue)` on the float
                        // accumulator (`:22`, `:28`).
                        let total =
                            (c.value as f32 + c.frac + delta).clamp(0.0, c.max as f32);
                        c.value = total as i32;
                        c.frac = total - c.value as f32;
                    }
                    CondKind::CustomInt(..) => {
                        let delta = match amount {
                            NotifyAmount::Int(d) => d,
                            NotifyAmount::Float(d) => d as i32,
                        };
                        c.value = c.value.saturating_add(delta).clamp(0, c.max);
                        c.frac = 0.0;
                    }
                    // `Complete()` sets the float/int tracker to its maximum;
                    // the plain conditions only carry the flag.
                    _ => c.value = c.max,
                }
                if c.value >= c.max {
                    c.completed = true;
                }
            }
            if touched && a.is_completed() {
                a.completed = true;
                done = Some(a.name);
                newly_completed.push(a.name);
            }
        }
        // `AchievementCompleted` (`AchievementManager.cs:200-207`): Save()
        // then the `OnAchievementCompleted` event — once per completing row
        // (`Achievement.cs:103-106` fires `OnCompleted` for every row whose
        // last condition closed, not only the last one in the list). The
        // event queue is the port's subscriber seam (`App::
        // drain_achievement_completions`).
        for name in newly_completed {
            self.save();
            self.completed_events.push(name);
        }
        done
    }

    /// Drains the `OnAchievementCompleted` queue — the App's subscriber
    /// (`InGameNotificationsTracker.AddCompleted` +
    /// `AchievementInitializer.OnAchievementCompleted`) consumes it once per
    /// frame. Returns the names in completion order.
    pub fn take_completed_events(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.completed_events)
    }

    /// `AchievementsHelper.NotifyProgressionEvent(int)` (`:227-237`) — the
    /// `Main._progressionEvent` id keys `PROGRESSION_EVENT_<id>`
    /// (`ProgressionEventCondition.cs:7`).
    pub fn notify_progression(&mut self, id: u32) -> Option<&'static str> {
        self.notify(CondKind::ProgressionEvent(id))
    }

    /// `AchievementsHelper.TryGrantingBestiary100PercentAchievement` (`:81-84`):
    /// when the bestiary completion reaches 100%, fire progression event 29
    /// (`BOOK_WORM`).
    pub fn try_grant_bestiary_100(&mut self, bestiary: &tr_core::bestiary::WorldBestiary) -> Option<&'static str> {
        let pct = crate::bestiary::completion_percent_world(bestiary);
        if pct >= 1.0 {
            self.notify_progression(29)
        } else {
            None
        }
    }

    /// `AchievementsHelper.HandleSpecialEvent(player, 22)`
    /// (`AchievementsHelper.cs:361-363`): the fairy-nearby check
    /// (`NPC.AI_112_FairyCritter`'s tail, `NPC.cs:49226-49233`) completes
    /// the FIND_A_FAIRY row's "Do" condition DIRECTLY —
    /// `GetCondition("FIND_A_FAIRY", "Do").Complete()` names the row, so
    /// the shared `Custom("Do")` broadcast (which would complete every
    /// open "Do" row) is NOT the right seam. W4-d33 wiring.
    pub fn notify_fairy_nearby(&mut self) -> Option<&'static str> {
        let mut done = None;
        for a in &mut self.list {
            if a.completed || a.name != "FIND_A_FAIRY" {
                continue;
            }
            for c in &mut a.conditions {
                if !c.completed && matches!(c.kind, CondKind::Custom("Do")) {
                    c.value = c.max;
                    c.completed = true;
                }
            }
            if a.is_completed() {
                a.completed = true;
                done = Some(a.name);
            }
        }
        if let Some(name) = done {
            self.save();
            self.completed_events.push(name);
        }
        done
    }
    /// `AchievementsHelper.CheckResearchAchievement` (`AchievementsHelper.cs:
    /// 387-399`, W4-c24c): the version gate (`forced || _lastResearchVersion
    /// != LastEditId`) re-counts the tracker; at half the catalog fully
    /// researched (`fullyResearchedItems >= allItems / 2`, integer divide)
    /// progression event 45 fires — `TRASH_COMPACTOR`
    /// (`AchievementInitializer.cs:435-437`). The per-tick caller is
    /// `Player.Update`'s local-player armor tail (`Player.cs:25703`); the
    /// forced caller is the world-enter (`Player.cs:325`).
    pub fn check_research(
        &mut self,
        tracker: &crate::research::ResearchTracker,
        forced: bool,
    ) -> Option<&'static str> {
        let edit = tracker.last_edit_id();
        if !forced && self.last_research_version == edit {
            return None; // `:390` — nothing changed since the last count
        }
        self.last_research_version = edit; // `:392`
        let (full, all) = tracker.count_fully_researched(); // `:393`
        if full >= all / 2 {
            self.notify_progression(45) // `:396`
        } else {
            None
        }
    }
    /// `Main.Achievements.GetCondition(row, cond).Complete()`
    /// (`AchievementsHelper.cs:290-306`'s HandleSpecialEvent shape): completes
    /// ONE named condition of ONE named row — NOT every listener of the flag
    /// kind (`notify_custom("Use")` would complete STAR_POWER, NOT_THE_BEES …
    /// alongside GET_A_LIFE). The completion tail is `notify_with`'s: Save()
    /// then the `OnAchievementCompleted` event queue.
    pub fn complete_named(&mut self, row: &str, cond: &str) -> Option<&'static str> {
        let a = self.list.iter_mut().find(|a| a.name == row)?;
        if a.completed {
            return None;
        }
        let c = a.conditions.iter_mut().find(|c| c.name == cond)?;
        if c.completed {
            return None;
        }
        // `AchievementCondition.Complete()` (`:37-47`) + the
        // `CustomFloatCondition.Complete()` override (`CustomFloatCondition.cs:68-76`):
        // `_value = _maxValue` — the sub-unit `frac` remainder rides the
        // same f32, so a completed condition's fraction is cleared too.
        c.value = c.max;
        c.frac = 0.0;
        c.completed = true;
        if !a.is_completed() {
            return None;
        }
        a.completed = true;
        let name = a.name; // copy out before the &self save (NLL)
        self.save();
        self.completed_events.push(name);
        Some(name)
    }

    /// `AchievementsHelper.HandleSpecialEvent(player, eventID)`
    /// (`AchievementsHelper.cs:282-306`) — the life/mana crystal/fruit cases.
    /// Case 1 (Mana Crystal `Player.cs:45758`): STAR_POWER + the TOPPED_OFF
    /// 500/200 check; case 2 (Life Fruit `:45774`): GET_A_LIFE + the same
    /// check. Case 0 (Life Crystal `:45790`) has NO arm in the C# switch
    /// (`:288-379`) — a vanilla no-op, kept as the `_ => return`.
    /// `life_max`/`mana_max` are the PERMANENT maxima (`statLifeMax`/
    /// `statManaMax`, NOT the `2` variants). The myPlayer gate (`:284-287`)
    /// always holds single-player. The other cases (3 NOT_THE_BEES …) ride
    /// their own lanes; ids outside 1/2 are a no-op here (documented).
    pub fn handle_special_event_life_mana(
        &mut self,
        event_id: i32,
        life_max: i32,
        mana_max: i32,
    ) {
        match event_id {
            1 => {
                let _ = self.complete_named("STAR_POWER", "Use"); // `:291`
            }
            2 => {
                let _ = self.complete_named("GET_A_LIFE", "Use"); // `:298`
            }
            _ => return,
        }
        // `:292-295` / `:300-303`: TOPPED_OFF at the full 500/200 caps.
        if life_max == 500 && mana_max == 200 {
            let _ = self.complete_named("TOPPED_OFF", "Use");
        }
    }

    /// The `CustomFlagCondition` hook shape (`AchievementsHelper.cs:347`'s
    /// `GetCondition("I_AM_LOOT", "Peek").Complete()`).
    ///
    /// W4-c36: this broadcast form completes EVERY row listening on the flag
    /// — the C# hooks never broadcast; they name ONE row's condition through
    /// [`Self::complete_condition`]. Kept for the event-shape callers; the
    /// `HandleSpecialEvent`/`HandleOnEquip`/`OnPlayerEnteredWorld` sites use
    /// the row-targeted form.
    pub fn notify_custom(&mut self, flag: &'static str) -> Option<&'static str> {
        self.notify(CondKind::Custom(flag))
    }

    /// `Main.Achievements.GetCondition(row, name).Complete()`
    /// (`AchievementsHelper.cs`'s `HandleSpecialEvent` arms) — the ROW-NAMED
    /// complete the broadcast `notify_custom` cannot express: nine rows
    /// share the `CustomFlagCondition("Use")` key (`achievements_data.rs` —
    /// STAR_POWER, GET_A_LIFE, NOT_THE_BEES, THROWING_LINES,
    /// RAINBOWS_AND_UNICORNS, TOPPED_OFF, FLY_A_KITE_ON_A_WINDY_DAY,
    /// DRINK_BOTTLED_WATER_WHILE_DROWNING, GAIN_TORCH_GODS_FAVOR); a
    /// special event completes EXACTLY its own row's condition
    /// (`AchievementCondition.Complete()` sets the flag and fires the
    /// row's `OnConditionComplete`, `Achievement.cs:93-108`), not every
    /// listener of the key. (The potions.rs drowning arm's broadcast
    /// `notify_custom("Use")` predates this seam — its over-completion is
    /// the recorded deviation to fix when the special-event dispatcher
    /// absorbs it.) W4-f33.
    pub fn complete_condition(&mut self, row: &str, cond: &str) -> Option<&'static str> {
        let mut done = None;
        {
            let a = self.list.iter_mut().find(|a| a.name == row)?;
            if a.completed {
                return None;
            }
            let c = a
                .conditions
                .iter_mut()
                .find(|c| c.name == cond && !c.completed)?;
            // `CustomFloatCondition.Complete()` (`CustomFloatCondition.cs:68-76`)
            // sets `_value = _maxValue` on the single f32 accumulator; the
            // port's whole+fraction pair must clear the remainder here too.
            c.value = c.max;
            c.frac = 0.0;
            c.completed = true;
            if a.is_completed() {
                a.completed = true;
                done = Some(a.name);
            }
        }
        // `AchievementCompleted` (`AchievementManager.cs:200-207`): Save()
        // then the OnAchievementCompleted event — outside the list borrow.
        if let Some(name) = done {
            self.save();
            self.completed_events.push(name);
        }
        done
    }

    /// `AchievementsHelper.HandleSpecialEvent(player, eventID)`
    /// (`AchievementsHelper.cs:282-380`) — the `whoAmI != Main.myPlayer`
    /// head folds (the port's single player). Every arm of the C# switch
    /// (`:288-379`) is ported here except ids 1/2 (STAR_POWER / GET_A_LIFE):
    /// those need the player's `statLifeMax`/`statManaMax` for the TOPPED_OFF
    /// double-check and live in [`Self::handle_special_event_life_mana`]
    /// (`:290-303`). An unknown id is a no-op like the C# switch's missing
    /// default; the Life Crystal's id 0 has no C# arm either. Several arms
    /// (6, 9, 17, 20-22 …) still have no production caller — their trigger
    /// sites are separate systems (I10-6 note), but the arm table itself is
    /// complete.
    pub fn handle_special_event(&mut self, event_id: i32) -> Option<&'static str> {
        match event_id {
            // `AchievementsHelper.cs:304-306` (case 3).
            3 => self.complete_condition("NOT_THE_BEES", "Use"),
            // `:307-309` (case 4).
            4 => self.complete_condition("WATCH_YOUR_STEP", "Hit"),
            // `:310-312` (case 6) — the 9-minion summon; the minion hook that
            // calls this id is not ported yet (I10-6).
            6 => self.complete_condition("YOU_AND_WHAT_ARMY", "Spawn"),
            // `:313-315` (case 5).
            5 => self.complete_condition("RAINBOWS_AND_UNICORNS", "Use"),
            // `:316-318` (case 7).
            7 => self.complete_condition("THROWING_LINES", "Use"),
            // `:319-321` (case 17).
            17 => self.complete_condition("FLY_A_KITE_ON_A_WINDY_DAY", "Use"),
            // `:322-324` (case 8).
            8 => self.complete_condition("LUCKY_BREAK", "Hit"),
            // `:325-327` (case 9).
            9 => self.complete_condition("VEHICULAR_MANSLAUGHTER", "Hit"),
            // `:328-330` (case 10).
            10 => self.complete_condition("ROCK_BOTTOM", "Reach"),
            // `:331-333` (case 11).
            11 => self.complete_condition("INTO_ORBIT", "Reach"),
            // `:334-336` (case 12).
            12 => self.complete_condition("WHERES_MY_HONEY", "Reach"),
            // `:337-339` (case 13).
            13 => self.complete_condition("JEEPERS_CREEPERS", "Reach"),
            // `:340-342` (case 14).
            14 => self.complete_condition("ITS_GETTING_HOT_IN_HERE", "Reach"),
            // `:343-345` (case 15).
            15 => self.complete_condition("FUNKYTOWN", "Reach"),
            // `:346-348` (case 16).
            16 => self.complete_condition("I_AM_LOOT", "Peek"),
            // `:349-351` (case 18).
            18 => self.complete_condition("FOUND_GRAVEYARD", "Reach"),
            // `:352-354` (case 19).
            19 => self.complete_condition("GO_LAVA_FISHING", "Do"),
            // `:355-357` (case 20).
            20 => self.complete_condition("TALK_TO_NPC_AT_MAX_HAPPINESS", "Do"),
            // `:358-360` (case 21).
            21 => self.complete_condition("PET_THE_PET", "Do"),
            // `:361-363` (case 22).
            22 => self.complete_condition("FIND_A_FAIRY", "Do"),
            // `:364-366` (case 23).
            23 => self.complete_condition("DIE_TO_DEAD_MANS_CHEST", "Do"),
            // `:367-369` (case 24).
            24 => self.complete_condition("GAIN_TORCH_GODS_FAVOR", "Use"),
            // `:370-372` (case 25).
            25 => self.complete_condition("DRINK_BOTTLED_WATER_WHILE_DROWNING", "Use"),
            // `:373-375` (case 26).
            26 => self.complete_condition("PLAY_ON_A_SPECIAL_SEED", "Do"),
            // `:376-378` (case 27).
            27 => self.complete_condition("PURIFY_ENTIRE_WORLD", "Do"),
            _ => None,
        }
    }

    /// `AchievementsHelper.DoClassicTitleScreenAchievement`
    /// (`AchievementsHelper.cs:382-385`): the classic title screen's
    /// sun/moon grab completes GOING_OLDSCHOOL "Do". The drag surface itself
    /// is a front-end system the port has not built yet (I10-6c note), so
    /// this seam is ready for the call site.
    pub fn do_classic_title_screen_achievement(&mut self) -> Option<&'static str> {
        self.complete_condition("GOING_OLDSCHOOL", "Do")
    }

    /// g58's `complete_row_condition` twin — batch-L keep-one: an alias
    /// onto the a6/c36/g88-established [`Self::complete_condition`] (the
    /// research/138 §3 row-targeted survivor; the bodies are semantically
    /// identical — ONE row, ONE condition, tracker-to-max, save + event
    /// only when the row's LAST condition closes). The alias keeps g58's
    /// call sites + witnesses compiling; the `frac` clear rides the
    /// survivor (the C# `Complete()` clears it).
    pub fn complete_row_condition(
        &mut self,
        row: &'static str,
        condition: &str,
    ) -> Option<&'static str> {
        self.complete_condition(row, condition)
    }

    /// `((CustomIntCondition)Main.Achievements.GetCondition(row, name)).Value++`
    /// / `+= amount` (`AchievementsHelper.cs:403`, `:413-417`, `:427`).
    pub fn notify_custom_int(&mut self, name: &'static str, amount: i32) -> Option<&'static str> {
        self.notify_with(CondKind::CustomInt(name, 0), NotifyAmount::Int(amount))
    }

    /// `((CustomFloatCondition)Main.Achievements.GetCondition(row, name)).Value += amount`
    /// (`AchievementsHelper.cs:408`, `:422`).
    pub fn notify_custom_float(&mut self, name: &'static str, amount: f32) -> Option<&'static str> {
        self.notify_with(CondKind::CustomFloat(name, 0), NotifyAmount::Float(amount))
    }

    /// `AchievementManager.Save()` (`AchievementManager.cs:57-63`): write the
    /// bound `_savePath`. A manager with no path (a headless test App) is a
    /// no-op — the port binds the path at bootstrap, its stand-in for the C#
    /// constructor's `Main.SavePath/achievements.dat` (`:51`).
    pub fn save(&self) {
        let Some(path) = &self.save_path else { return };
        if let Err(e) = save(path, self) {
            log::warn!("achievements save failed: {e}");
        }
    }

    /// `AchievementsHelper.NotifyItemCraft(Recipe)` (`:73-79`) — the crafted
    /// item's id rides the event, so `BENCHED`'s workbench set matches on the
    /// crafted item rather than on any craft.
    pub fn notify_craft(&mut self, item: u16) -> Option<&'static str> {
        self.notify(CondKind::ItemCraft(item))
    }

    /// `AchievementsHelper.ScanForMechs` (`AchievementsHelper.cs:485-504`):
    /// scans the active roster for Skeletron Prime (127), the Destroyer (134)
    /// and BOTH Twins (125 AND 126). `active_net_ids` yields the net id of
    /// every living NPC, in slot order (the C# walks `Main.npc[0..maxNPCs]`).
    fn scan_for_mechs(active_net_ids: impl Iterator<Item = i32>) -> (bool, bool, bool) {
        let mut prime = false;
        let mut destroyer = false;
        let mut twin_126 = false;
        let mut twin_125 = false;
        for id in active_net_ids {
            prime |= id == 127;
            destroyer |= id == 134;
            twin_126 |= id == 126; // `flag |= type == 126` (`:499`)
            twin_125 |= id == 125; // `flag2 |= type == 125` (`:500`)
        }
        (prime, destroyer, twin_126 && twin_125)
    }

    /// `AchievementsHelper.MechaMayhem_Clear` (`AchievementsHelper.cs:430-439`):
    /// called from `NPC.SpawnBoss` BEFORE a mech spawns (`NPC.cs:80664-80668`).
    /// When NO mech family is alive the three down-latches reset (a fresh run).
    pub fn mecha_mayhem_clear(&mut self, active_net_ids: impl Iterator<Item = i32>) {
        let (prime, destroyer, twins) = Self::scan_for_mechs(active_net_ids);
        if !(prime | destroyer | twins) {
            self.mecha_mayhem.twins_down = false;
            self.mecha_mayhem.destroyer_down = false;
            self.mecha_mayhem.prime_down = false;
        }
    }

    /// `AchievementsHelper.MechaMayhem_Start` (`AchievementsHelper.cs:441-445`):
    /// called from `NPC.SpawnBoss` AFTER a mech spawns (`NPC.cs:80682-80685`).
    /// `mayhemOK` arms only when Prime + Destroyer + BOTH Twins are all alive.
    pub fn mecha_mayhem_start(&mut self, active_net_ids: impl Iterator<Item = i32>) {
        let (prime, destroyer, twins) = Self::scan_for_mechs(active_net_ids);
        self.mecha_mayhem.ok = prime & destroyer & twins;
    }

    /// `AchievementsHelper.MechaMayhem_Kill` (`AchievementsHelper.cs:447-483`):
    /// called from `NPC.CountKillForAchievements` on a mech death
    /// (`NPC.cs:79842`/`:79847`). `just_killed` is the dead NPC's net id;
    /// `any_npcs` answers `NPC.AnyNPCs(id)` over the living roster (the dying
    /// NPC is already out). Returns whether progression 21 (MECHA_MAYHEM)
    /// fires — the caller routes it through `notify_progression_net`.
    pub fn mecha_mayhem_kill(
        &mut self,
        just_killed: i32,
        any_npcs: impl Fn(i32) -> bool,
    ) -> bool {
        if !self.mecha_mayhem.ok {
            return false;
        }
        // `:451-459` — the Twins: a Twin kill latches; else if BOTH eyes are
        // gone and the latch never fired, the run aborts.
        if just_killed == 125 || just_killed == 126 {
            self.mecha_mayhem.twins_down = true;
        } else if !any_npcs(125) && !any_npcs(126) && !self.mecha_mayhem.twins_down {
            self.mecha_mayhem.ok = false;
            return false;
        }
        // `:460-468` — the Destroyer.
        if just_killed == 134 {
            self.mecha_mayhem.destroyer_down = true;
        } else if !any_npcs(134) && !self.mecha_mayhem.destroyer_down {
            self.mecha_mayhem.ok = false;
            return false;
        }
        // `:469-477` — Skeletron Prime.
        if just_killed == 127 {
            self.mecha_mayhem.prime_down = true;
        } else if !any_npcs(127) && !self.mecha_mayhem.prime_down {
            self.mecha_mayhem.ok = false;
            return false;
        }
        // `:478-481` — all three down: MECHA_MAYHEM.
        self.mecha_mayhem.twins_down
            && self.mecha_mayhem.destroyer_down
            && self.mecha_mayhem.prime_down
    }

    /// `RegisterIconIndex`'s table (`:445-582`) by name.
    pub fn icon_index(name: &str) -> Option<u16> {
        REGISTRY
            .iter()
            .find(|r| r.name == name)
            .map(|r| r.icon)
    }

    /// `CreateAchievementsList` + `UIAchievementListItem.CompareTo`: the
    /// completed rows first (registration order), then the open ones.
    pub fn sorted_indices(&self) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.list.len()).collect();
        idx.sort_by(|&a, &b| {
            let (x, y) = (&self.list[a], &self.list[b]);
            y.completed
                .cmp(&x.completed)
                .then_with(|| x.id.cmp(&y.id))
        });
        idx
    }

    /// `Load` (`AchievementManager.cs:86-108` shape): the saved condition
    /// states overwrite, the completed flags follow the conditions.
    pub fn load_pairs(&mut self, rows: impl Iterator<Item = (String, Vec<(String, i32, f32, bool)>)>) {
        for (name, conds) in rows {
            let Some(a) = self.list.iter_mut().find(|a| a.name == name) else {
                continue;
            };
            for (cname, value, frac, completed) in conds {
                if let Some(c) = a.conditions.iter_mut().find(|c| c.name == cname) {
                    // `CustomFloatCondition.Load` restores the whole float
                    // (`_value = (float)state["Value"]`, `CustomFloatCondition.cs:48-56`):
                    // the saved whole+fraction pair is applied verbatim.
                    c.value = value;
                    c.frac = frac;
                    c.completed = completed;
                }
            }
            a.completed = a.is_completed();
        }
    }

    /// The save rows — `(achievement name, [(condition name, value, frac, completed)])`.
    pub fn save_rows(&self) -> Vec<(&'static str, Vec<(&str, i32, f32, bool)>)> {
        self.list
            .iter()
            .map(|a| {
                (
                    a.name,
                    a.conditions
                        .iter()
                        .map(|c| (c.name.as_str(), c.value, c.frac, c.completed))
                        .collect(),
                )
            })
            .collect()
    }
}

fn matches_kind(stored: CondKind, event: CondKind) -> bool {
    use CondKind::*;
    match (stored, event) {
        (NpcKilled(a), NpcKilled(b)) => a == b,
        (NpcKilledAny(ids), NpcKilled(b)) => ids.contains(&b),
        (ItemPickup(a), ItemPickup(b)) => a == b,
        (ItemPickupAny(ids), ItemPickup(b)) => ids.contains(&b),
        (TileDestroyed(a), TileDestroyed(b)) => a == b,
        (TileDestroyedAny(ids), TileDestroyed(b)) => ids.contains(&b),
        (ItemCraft(a), ItemCraft(b)) => a == b,
        (ItemCraftAny(ids), ItemCraft(b)) => ids.contains(&b),
        (ProgressionEvent(a), ProgressionEvent(b)) => a == b,
        (Custom(a), Custom(b)) => a == b,
        (CustomInt(a, _), CustomInt(b, _)) => a == b,
        (CustomFloat(a, _), CustomFloat(b, _)) => a == b,
        _ => false,
    }
}

/// `AchievementManager.Save`/`Load` narrowed to the port's text format — the
/// vanilla file is Rijndael-CBC+BSON with the "RELOGIC-TERRARIA" key
/// (`AchievementManager.cs:40-79`); the port writes
/// `Terrustaria/achievements.trdat` (the deviation keeps the vanilla
/// install's real file untouched).
pub fn save(path: &Path, manager: &AchievementManager) -> std::io::Result<()> {
    // v2 appends the `CustomFloatCondition` sub-unit fraction (`frac`); v1
    // lines (no fraction) still parse as `frac = 0`.
    let mut s = String::from("2\n");
    for (name, conds) in manager.save_rows() {
        s.push_str(&format!("{name} {}\n", conds.len()));
        for (cname, value, frac, completed) in conds {
            s.push_str(&format!("  {cname} {value} {frac} {}\n", completed as i32));
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, s)
}

/// Parses the port's text format strictly: `Some(rows)` only when every
/// head and condition line is well formed. `AchievementManager.Load`
/// (`AchievementManager.cs:124-142`) decrypts and deserializes the whole
/// payload inside one `try`, so any malformed byte rejects the whole file.
/// Version "1" carries `name value completed`; version "2" adds `frac`.
fn parse_rows(s: &str) -> Option<Vec<(String, Vec<(String, i32, f32, bool)>)>> {
    let mut lines = s.lines();
    let version = lines.next()?;
    if version != "1" && version != "2" {
        return None;
    }
    let mut rows = Vec::new();
    while let Some(head) = lines.next() {
        let mut parts = head.split_whitespace();
        let name = parts.next()?;
        let count: usize = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        let mut conds = Vec::new();
        for _ in 0..count {
            let mut p = lines.next()?.split_whitespace();
            let cname = p.next()?;
            let value: i32 = p.next()?.parse().ok()?;
            let frac = if version == "2" {
                let frac: f32 = p.next()?.parse().ok()?;
                if !(0.0..1.0).contains(&frac) {
                    return None;
                }
                frac
            } else {
                0.0
            };
            let completed = match p.next()? {
                "1" => true,
                "0" => false,
                _ => return None,
            };
            if p.next().is_some() {
                return None;
            }
            conds.push((cname.to_string(), value, frac, completed));
        }
        rows.push((name.to_string(), conds));
    }
    Some(rows)
}

/// `FileUtilities.Delete(path, cloud)`'s default (`forceDeleteFile = false`,
/// `FileUtilities.cs:23-37`) recycles the file rather than erasing it; the
/// port keeps the corrupt payload next to the save as `<path>.corrupt`.
fn quarantine_corrupt(path: &Path) {
    let mut backup = path.as_os_str().to_os_string();
    backup.push(".corrupt");
    if let Err(e) = std::fs::rename(path, PathBuf::from(backup)) {
        log::warn!("achievements: could not move corrupt file aside: {e}");
    }
}

pub fn load(path: &Path, manager: &mut AchievementManager) {
    // `AchievementManager.Load` (`AchievementManager.cs:118-122`):
    // `FileUtilities.Exists` returns for a missing path, and `ReadAllBytes`
    // sits OUTSIDE the `try` — a read/IO error leaves the file untouched.
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => {
            log::warn!("achievements load: read failed ({e}); keeping the file");
            return;
        }
    };
    // Only a content (decrypt/deserialize) failure reaches the C# `catch`
    // (`AchievementManager.cs:124-142`): a non-UTF-8 payload or a malformed
    // body moves the file aside and applies nothing.
    let Some(rows) = std::str::from_utf8(&bytes).ok().and_then(parse_rows) else {
        quarantine_corrupt(path);
        return;
    };
    manager.load_pairs(rows.into_iter());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W4-a6 — `complete_condition` targets ONE row's ONE condition (the
    /// `HandleSpecialEvent` shape, `AchievementsHelper.cs:290-303`): the
    /// mana crystal's STAR_POWER completes WITHOUT touching GET_A_LIFE or
    /// any other `Flag("Use")` row (the `notify_custom` broadcast would
    /// complete them all); TOPPED_OFF waits for the 500/200 caps; the
    /// completion is idempotent and queues the event once.
    #[test]
    fn complete_condition_targets_one_row_not_the_flag_family() {
        let mut m = AchievementManager::registry();
        m.take_completed_events(); // drain the warm-up completions
        assert_eq!(m.complete_condition("STAR_POWER", "Use"), Some("STAR_POWER"));
        let done = |m: &AchievementManager, name: &str| {
            m.list.iter().any(|a| a.name == name && a.completed)
        };
        assert!(done(&m, "STAR_POWER"));
        assert!(!done(&m, "GET_A_LIFE"), "the named dispatch spares GET_A_LIFE");
        assert!(!done(&m, "TOPPED_OFF"), "no caps check inside the helper");
        assert!(!done(&m, "GAIN_TORCH_GODS_FAVOR"), "no other Use row");
        assert_eq!(m.take_completed_events(), ["STAR_POWER"]);
        // Idempotent: a second Complete() fires nothing (`:39-46`).
        assert_eq!(m.complete_condition("STAR_POWER", "Use"), None);
        assert!(m.take_completed_events().is_empty());
        // Unknown row / condition names are no-ops.
        assert_eq!(m.complete_condition("NO_SUCH_ROW", "Use"), None);
        assert_eq!(m.complete_condition("STAR_POWER", "Nope"), None);
        // The TOPPED_OFF pair closes it when the caps stand.
        assert_eq!(m.complete_condition("TOPPED_OFF", "Use"), Some("TOPPED_OFF"));
        assert_eq!(m.take_completed_events(), ["TOPPED_OFF"]);
    }

    #[test]
    fn the_registry_is_the_initializers_full_table() {
        let m = AchievementManager::registry();
        // 137 `new Achievement` blocks (`AchievementInitializer.cs:13-441`).
        assert_eq!(m.list.len(), 137);
        // `RegisterIconIndex` covers 0..136, one per row.
        let mut icons: Vec<u16> = m.list.iter().map(|a| a.icon).collect();
        icons.sort_unstable();
        assert_eq!(icons, (0..137).collect::<Vec<u16>>());
        // The category pass registers 136 rows; `GAIN_TORCH_GODS_FAVOR`
        // (`:360-362`) is skipped, so its unset `_category` field keeps the
        // CLR enum default `(AchievementCategory)0 = Slayer` — NOT `None`
        // (`Achievement.cs:25`, `AchievementCategory.cs:5-6`; W4-g53 census
        // correction). No registry row is None.
        assert_eq!(
            m.list
                .iter()
                .filter(|a| a.category == Category::None)
                .count(),
            0
        );
        assert_eq!(
            m.list
                .iter()
                .find(|a| a.name == "GAIN_TORCH_GODS_FAVOR")
                .map(|a| a.category),
            Some(Category::Slayer)
        );
    }

    #[test]
    fn every_row_carries_a_distinct_condition_key() {
        let m = AchievementManager::registry();
        for a in &m.list {
            let mut names: Vec<&str> = a.conditions.iter().map(|c| c.name.as_str()).collect();
            let total = names.len();
            names.sort_unstable();
            names.dedup();
            // `Achievement._conditions` is a dictionary keyed by Name — a
            // duplicate would drop a condition.
            assert_eq!(names.len(), total, "{}", a.name);
        }
    }

    #[test]
    fn the_trackers_report_the_ports_progress() {
        let mut m = AchievementManager::registry();
        // BULLDOZER rides `UseTrackerFromCondition("Pick")` — the counter is
        // the condition's own value.
        m.notify(CondKind::CustomInt("Pick", 10000));
        let b = m.list.iter().find(|a| a.name == "BULLDOZER").unwrap();
        assert_eq!(b.tracker_values(), Some((1, 10000)));
        // SLAYER_OF_WORLDS rides the conditions-completed tracker: the
        // initializer's three `Create` groups plus the 12-id `CreateMany`
        // (`AchievementInitializer.cs:287-291`) — one kill closes the first.
        m.notify(CondKind::NpcKilled(13));
        let s = m.list.iter().find(|a| a.name == "SLAYER_OF_WORLDS").unwrap();
        assert_eq!(s.tracker_values(), Some((1, 15)));
    }

    #[test]
    fn the_multi_id_condition_completes_on_any_listed_id() {
        let mut m = AchievementManager::registry();
        // `NPCKilledCondition.Create(13, 14, 15)` is ONE condition
        // (`NPCKilledCondition.cs:20-30`) — the Eater of Souls kill closes it.
        assert_eq!(m.notify(CondKind::NpcKilled(14)), Some("WORM_FODDER"));
        // TIMBER's ten-wood set likewise opens on any listed wood.
        assert_eq!(m.notify(CondKind::ItemPickup(619)), Some("TIMBER"));
        // OOO_SHINY's tile set: any listed ore, inside the local pick's
        // `CurrentlyMining` window (`AchievementsHelper.cs:49-55`).
        m.is_mining = true;
        assert_eq!(m.notify(CondKind::TileDestroyed(169)), Some("OOO_SHINY"));
        // BENCHED only opens on a workbench craft, not on any craft.
        assert_eq!(m.notify_craft(35), None);
        assert_eq!(m.notify_craft(36), Some("BENCHED"));
    }

    /// c0003 — `AchievementsHelper.NotifyTileDestroyed` (`AchievementsHelper.cs:49-55`):
    /// `if (!Main.gameMenu && _isMining && OnTileDestroyed != null)` — a tile
    /// destroyed while `_isMining` is false (bomb, cascade, net) never reaches
    /// the `TileDestroyedCondition` listeners; `CurrentlyMining` is set only
    /// around the local player's item-check (`Player.cs:54440-54479`).
    #[test]
    fn tile_destroyed_requires_is_mining() {
        let mut m = AchievementManager::registry();
        // `TileDestroyedAny` (OOO_SHINY's ore set) and `TileDestroyed`
        // (PHOTOSYNTHESIS's 211) both stay closed outside mining.
        assert_eq!(m.notify(CondKind::TileDestroyed(7)), None);
        assert_eq!(m.notify(CondKind::TileDestroyed(211)), None);
        assert!(!m.list.iter().any(|a| a.completed));
        // The local pick's `CurrentlyMining = true` window lets them through.
        m.is_mining = true;
        assert_eq!(m.notify(CondKind::TileDestroyed(7)), Some("OOO_SHINY"));
        assert_eq!(m.notify(CondKind::TileDestroyed(211)), Some("PHOTOSYNTHESIS"));
    }

    #[test]
    fn the_sorted_list_puts_completed_rows_first() {
        let mut m = AchievementManager::registry();
        m.notify(CondKind::NpcKilled(4)); // EYE_ON_YOU, id 9, icon 9
        let order = m.sorted_indices();
        let names: Vec<&str> = order.iter().map(|&i| m.list[i].name).collect();
        assert_eq!(names[0], "EYE_ON_YOU");
        // The rest keep registration order (`CompareTo`'s id tiebreak).
        assert_eq!(names[1], "TIMBER");
        assert_eq!(names[2], "BENCHED");
    }

    #[test]
    fn the_ported_hooks_still_complete_their_rows() {
        // GELATIN_WORLD_TOUR's tracker shape from the initializer: the 22-id
        // `CreateMany`, the three-gel `Create(183, -24, -25)` and `Create(-4)`
        // — 24 distinct conditions (`AchievementInitializer.cs:187-189`).
        let mut m = AchievementManager::registry();
        // `-25` closes only the three-gel condition; the row stays open.
        assert_eq!(m.notify(CondKind::NpcKilled(-25)), None);
        for id in [
            -5, -6, 1, 81, 71, -3, 147, 138, -10, 50, 59, 16, -7, 244, -8, -1, -2, 184, 204, 225,
            -9, 141, -4,
        ] {
            m.notify(CondKind::NpcKilled(id));
        }
        assert!(m
            .list
            .iter()
            .any(|a| a.name == "GELATIN_WORLD_TOUR" && a.completed));
        // DUNGEON_HEIST needs both of its conditions.
        let mut d = m.list.iter_mut().find(|a| a.name == "DUNGEON_HEIST").unwrap();
        assert!(!d.completed);
        m.notify(CondKind::ItemPickup(327));
        assert!(!m.list.iter().any(|a| a.name == "DUNGEON_HEIST" && a.completed));
        m.notify(CondKind::ProgressionEvent(19));
        assert!(m.list.iter().any(|a| a.name == "DUNGEON_HEIST" && a.completed));
    }

    /// S1-E-18: the wrappers over C#'s `GetCondition(name, conditionName)`
    /// (`AchievementsHelper.cs:347`, `:413`) — the caller names the row's
    /// condition directly instead of hand-building a `CondKind`.
    #[test]
    fn the_progression_and_flag_rows_dispatch_by_id_and_name() {
        let mut m = AchievementManager::registry();
        // `AchievementsHelper.cs` calls `NotifyProgressionEvent(1)` for the
        // first-night row; the event id keys `PROGRESSION_EVENT_1`
        // (`ProgressionEventCondition.cs:7`).
        assert_eq!(m.notify_progression(1), Some("YOU_CAN_DO_IT"));
        // An event id no row listens for is a no-op.
        assert_eq!(m.notify_progression(0), None);
        // BOOK_WORM (progression 29 — `AchievementInitializer.cs:378-380`;
        // there is no "bullseye" row). The old S1-F-15 tier-4 denominator
        // bug is FIXED on main (`kills_needed_for` falls back to the 50
        // default), so the gate is no longer blocked — the remaining
        // early-100% deviation is the town/critter provider fold (c37's
        // provider-enum task), not the ladder.
        assert_eq!(m.notify_progression(29), Some("BOOK_WORM"));
        // W4-g90 lane 7: TRAINING_DAY's row (progression 40,
        // `AchievementInitializer.cs:414-415`) — the both-books hook
        // (`Player.cs:25695-25698`) dispatches here.
        assert_eq!(m.notify_progression(40), Some("TRAINING_DAY"));
        // I_AM_LOOT rides the `Peek` CustomFlag (`:347`).
        assert_eq!(m.notify_custom("Peek"), Some("I_AM_LOOT"));
        assert_eq!(m.notify_custom("Nope"), None);
    }

    /// W4-c24c — `CheckResearchAchievement` (`AchievementsHelper.cs:387-399`):
    /// the version gate skips the recount while the tracker is unchanged, the
    /// half-catalog threshold fires progression 45 (`TRASH_COMPACTOR`), and
    /// the completed row never re-fires.
    #[test]
    fn the_research_achievement_fires_at_half_the_catalog() {
        let mut m = AchievementManager::registry();
        let mut t = crate::research::ResearchTracker::default();
        // A fresh tracker: the per-tick gate skips (version 0 == the initial
        // `_lastResearchVersion` 0); the world-enter check is forced (`:325`).
        assert_eq!(m.check_research(&t, false), None);
        assert_eq!(m.check_research(&t, true), None, "forced counts, threshold far");
        // One registered sacrifice bumps the version — the recount runs, the
        // threshold is nowhere near.
        t.register_sacrifice(8, 1);
        assert_eq!(m.check_research(&t, false), None);
        // Unchanged tracker: the gate skips even the forced=false recount.
        assert_eq!(m.check_research(&t, false), None);
        // Fill half the catalog (the integer-divide threshold, `:394`).
        let (_, all) = t.count_fully_researched();
        let need = all / 2;
        let mut filled = 0u32;
        for id in 0..crate::itemdata::NAMES.len() as u16 {
            if filled >= need {
                break;
            }
            if let Some(cap) = crate::research::sacrifice_cap(id) {
                t.register_sacrifice(id, cap);
                filled += 1;
            }
        }
        assert_eq!(m.check_research(&t, false), Some("TRASH_COMPACTOR"));
        assert!(m
            .list
            .iter()
            .any(|a| a.name == "TRASH_COMPACTOR" && a.completed));
        // The completed row never re-fires (`notify`'s completed skip); the
        // forced recount runs but stays silent.
        assert_eq!(m.check_research(&t, true), None);
    }

    /// W4-g58: `GetCondition(row, name).Complete()` — the ROW-TARGETED
    /// completion (`AchievementsHelper.cs:355-357`'s case 20). The "Do"
    /// flag is shared by nine rows (`PET_THE_PET`, `FIND_A_FAIRY`, …);
    /// the targeted hook completes ONLY the named row, unlike the
    /// broadcast `notify_custom`.
    #[test]
    fn the_row_targeted_complete_hits_only_the_named_row() {
        let mut m = AchievementManager::registry();
        assert_eq!(
            m.complete_row_condition("TALK_TO_NPC_AT_MAX_HAPPINESS", "Do"),
            Some("TALK_TO_NPC_AT_MAX_HAPPINESS")
        );
        assert!(m
            .list
            .iter()
            .any(|a| a.name == "TALK_TO_NPC_AT_MAX_HAPPINESS" && a.completed));
        // The other "Do" rows stay open (the broadcast would close them).
        assert!(!m.list.iter().any(|a| a.name == "PET_THE_PET" && a.completed));
        assert!(!m.list.iter().any(|a| a.name == "FIND_A_FAIRY" && a.completed));
        // The event queue carries exactly the one completion; a second
        // call is a no-op (`AchievementCondition.Complete`'s guard,
        // `AchievementCondition.cs:39`).
        assert_eq!(m.take_completed_events(), vec!["TALK_TO_NPC_AT_MAX_HAPPINESS"]);
        assert_eq!(m.complete_row_condition("TALK_TO_NPC_AT_MAX_HAPPINESS", "Do"), None);
        // A wrong condition name touches nothing.
        let mut m2 = AchievementManager::registry();
        assert_eq!(m2.complete_row_condition("TALK_TO_NPC_AT_MAX_HAPPINESS", "Nope"), None);
    }

    /// `CustomIntCondition.Value` (`CustomIntCondition.cs:15-32`): the setter
    /// clamps to `[0, _maxValue]` and completes at the maximum. The hook
    /// passes a delta (`:403`'s `Value++`, `:414-417`).
    #[test]
    fn the_custom_int_setter_clamps_and_completes_at_the_maximum() {
        let mut m = AchievementManager::registry();
        let pick = |m: &AchievementManager| {
            m.list
                .iter()
                .find(|a| a.name == "BULLDOZER")
                .unwrap()
                .conditions[0]
                .value
        };
        m.notify_custom_int("Pick", 4);
        assert_eq!(pick(&m), 4);
        // The setter's `Utils.Clamp(value, 0, max)` floor: a negative delta
        // cannot take the counter below zero.
        m.notify_custom_int("Pick", -10);
        assert_eq!(pick(&m), 0);
        // Climb to one short of the ceiling — the row stays open.
        assert_eq!(m.notify_custom_int("Pick", 9_999), None);
        assert_eq!(pick(&m), 9_999);
        assert!(!m
            .list
            .iter()
            .any(|a| a.name == "BULLDOZER" && a.completed));
        // The last pick clamps to 10 000 and completes.
        assert_eq!(m.notify_custom_int("Pick", 5), Some("BULLDOZER"));
        assert_eq!(pick(&m), 10_000);
    }

    /// `CustomFloatCondition.Value` (`CustomFloatCondition.cs:14-33`): the
    /// float tracker keeps the sub-unit fraction — the running hook adds
    /// `pixelsMoved` per tick (`AchievementsHelper.cs:422`), so truncating
    /// each step would nearly double MARATHON_MEDALIST's real distance.
    #[test]
    fn the_custom_float_accumulates_sub_unit_steps() {
        let mut m = AchievementManager::registry();
        m.notify_custom_float("Move", 0.5);
        m.notify_custom_float("Move", 0.5);
        let row = m
            .list
            .iter()
            .find(|a| a.name == "MARATHON_MEDALIST")
            .unwrap();
        assert_eq!(row.tracker_values(), Some((1, 1_106_688)));
        // The rest of the marathon: the setter clamps at the ceiling.
        assert_eq!(
            m.notify_custom_float("Move", 1_106_687.0),
            Some("MARATHON_MEDALIST")
        );
        // FREQUENT_FLYER's `Pay` float shares the implementation.
        assert_eq!(m.notify_custom_float("Pay", 9_999.5), None);
        assert_eq!(m.notify_custom_float("Pay", 0.5), Some("FREQUENT_FLYER"));
    }

    /// W4-f33 — the torch-god achievement census: `GAIN_TORCH_GODS_FAVOR`
    /// is a `CustomFlagCondition("Use")` row (`AchievementInitializer.cs:360-362`),
    /// NOT a progression event — the f30 tail census's progression ids
    /// (21/33-46) never name it. The ONLY notify site is the 5043 use's
    /// `HandleSpecialEvent(24)` (`Player.cs:45233` → `AchievementsHelper.cs:367-369`);
    /// the event-end survival grant (`TorchAttack` `:17870-17873`, the 5043
    /// drop) fires NO achievement in the C#. WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_f33_the_torch_god_row_is_a_use_flag_not_a_progression() {
        let m = AchievementManager::registry();
        let row = m
            .list
            .iter()
            .find(|a| a.name == "GAIN_TORCH_GODS_FAVOR")
            .unwrap();
        // The initializer's one condition: `CustomFlagCondition.Create("Use")`
        // (`AchievementInitializer.cs:361`) — the dictionary key is "Use".
        assert_eq!(row.conditions.len(), 1);
        assert_eq!(row.conditions[0].name, "Use");
        assert_eq!(row.conditions[0].kind, CondKind::Custom("Use"));
        // No progression id completes the torch row (the event-end grant is
        // silent). The ids are the f30 tail census's live rows — 21
        // MECHA_MAYHEM / 29 BOOK_WORM / 45 TRASH_COMPACTOR are real — so the
        // assertion names the torch row, not "None".
        let mut m = AchievementManager::registry();
        for id in [21u32, 24, 29, 33, 45] {
            assert_ne!(
                m.notify_progression(id),
                Some("GAIN_TORCH_GODS_FAVOR"),
                "progression {id}"
            );
        }
        assert!(!m
            .list
            .iter()
            .any(|a| a.name == "GAIN_TORCH_GODS_FAVOR" && a.completed));
    }

    /// W4-f33 — `HandleSpecialEvent(24)` completes EXACTLY the torch row:
    /// the nine `CustomFlagCondition("Use")` rows share the key, so the
    /// broadcast `notify_custom("Use")` would over-complete (the potions
    /// drowning arm's recorded deviation). The named seam is the C#'s
    /// `GetCondition("GAIN_TORCH_GODS_FAVOR", "Use").Complete()`.
    #[test]
    fn w4_f33_special_event_24_completes_only_the_torch_row() {
        let mut m = AchievementManager::registry();
        assert_eq!(
            m.handle_special_event(24),
            Some("GAIN_TORCH_GODS_FAVOR")
        );
        // The other eight "Use" rows stay open (STAR_POWER, GET_A_LIFE,
        // NOT_THE_BEES, THROWING_LINES, RAINBOWS_AND_UNICORNS, TOPPED_OFF,
        // FLY_A_KITE_ON_A_WINDY_DAY, DRINK_BOTTLED_WATER_WHILE_DROWNING).
        for name in [
            "STAR_POWER",
            "GET_A_LIFE",
            "NOT_THE_BEES",
            "THROWING_LINES",
            "RAINBOWS_AND_UNICORNS",
            "TOPPED_OFF",
            "FLY_A_KITE_ON_A_WINDY_DAY",
            "DRINK_BOTTLED_WATER_WHILE_DROWNING",
        ] {
            assert!(
                !m.list.iter().any(|a| a.name == name && a.completed),
                "{name} must stay open"
            );
        }
        // The completion event queued once; a second 24 is a no-op (the
        // row is already complete — `AchievementCondition.Complete()` on a
        // completed condition fires nothing, `Achievement.cs:93-108`).
        assert_eq!(m.take_completed_events(), vec!["GAIN_TORCH_GODS_FAVOR"]);
        assert_eq!(m.handle_special_event(24), None);
        assert!(m.take_completed_events().is_empty());
        // An unported event id is a no-op (the C# switch's missing default).
        assert_eq!(m.handle_special_event(99), None);
    }

    /// I10-6 — the three previously unreachable rows now have the C#
    /// completion seams (`AchievementsHelper.cs:325-327`, `:376-377`,
    /// `:382-385`); their runtime call sites still depend on the unported
    /// minecart-on-NPC damage / Dryad purity report / title-screen drag.
    #[test]
    fn i10_6_the_unreachable_rows_have_completion_seams() {
        let mut m = AchievementManager::registry();
        assert_eq!(
            m.handle_special_event(9),
            Some("VEHICULAR_MANSLAUGHTER")
        );
        let mut m = AchievementManager::registry();
        assert_eq!(m.handle_special_event(27), Some("PURIFY_ENTIRE_WORLD"));
        let mut m = AchievementManager::registry();
        assert_eq!(
            m.do_classic_title_screen_achievement(),
            Some("GOING_OLDSCHOOL")
        );
    }

    /// S1-E-18: `NPCKilledCondition.CreateMany` (`NPCKilledCondition.cs:70-79`)
    /// builds **one condition per id**, so the port's folded `Any` sets were
    /// lossy. Pin the four rows against `AchievementInitializer` — the full
    /// name lists, in construction order, plus the tracker totals.
    #[test]
    fn the_create_many_rows_expand_to_one_condition_per_npc() {
        let m = AchievementManager::registry();
        let names = |name: &str| -> Vec<&str> {
            m.list
                .iter()
                .find(|a| a.name == name)
                .unwrap()
                .conditions
                .iter()
                .map(|c| c.name.as_str())
                .collect()
        };
        // `AchievementInitializer.cs:95-97`: `Create(125, 126)` is one
        // condition, `CreateMany(127, 134)` two more.
        assert_eq!(
            names("BUCKETS_OF_BOLTS"),
            ["NPC_KILLED_125", "NPC_KILLED_127", "NPC_KILLED_134"]
        );
        // `:130-131`.
        assert_eq!(
            names("STAR_DESTROYER"),
            ["NPC_KILLED_517", "NPC_KILLED_422", "NPC_KILLED_507", "NPC_KILLED_493"]
        );
        // `:187-189`: the 22-id `CreateMany`, then `Create(183, -24, -25)` and
        // `Create(-4)`.
        assert_eq!(
            names("GELATIN_WORLD_TOUR"),
            [
                "NPC_KILLED_-5",
                "NPC_KILLED_-6",
                "NPC_KILLED_1",
                "NPC_KILLED_81",
                "NPC_KILLED_71",
                "NPC_KILLED_-3",
                "NPC_KILLED_147",
                "NPC_KILLED_138",
                "NPC_KILLED_-10",
                "NPC_KILLED_50",
                "NPC_KILLED_59",
                "NPC_KILLED_16",
                "NPC_KILLED_-7",
                "NPC_KILLED_244",
                "NPC_KILLED_-8",
                "NPC_KILLED_-1",
                "NPC_KILLED_-2",
                "NPC_KILLED_184",
                "NPC_KILLED_204",
                "NPC_KILLED_225",
                "NPC_KILLED_-9",
                "NPC_KILLED_141",
                "NPC_KILLED_183",
                "NPC_KILLED_-4",
            ]
        );
        // `:287-291`: three `Create` groups, then the 12-id `CreateMany`.
        assert_eq!(
            names("SLAYER_OF_WORLDS"),
            [
                "NPC_KILLED_13",
                "NPC_KILLED_113",
                "NPC_KILLED_125",
                "NPC_KILLED_4",
                "NPC_KILLED_266",
                "NPC_KILLED_35",
                "NPC_KILLED_50",
                "NPC_KILLED_222",
                "NPC_KILLED_134",
                "NPC_KILLED_127",
                "NPC_KILLED_262",
                "NPC_KILLED_245",
                "NPC_KILLED_439",
                "NPC_KILLED_398",
                "NPC_KILLED_370",
            ]
        );
        // The conditions-completed trackers report the expanded totals.
        let tracker = |name: &str| {
            m.list
                .iter()
                .find(|a| a.name == name)
                .unwrap()
                .tracker_values()
        };
        assert_eq!(tracker("BUCKETS_OF_BOLTS"), Some((0, 3)));
        assert_eq!(tracker("GELATIN_WORLD_TOUR"), Some((0, 24)));
        assert_eq!(tracker("SLAYER_OF_WORLDS"), Some((0, 15)));
        assert_eq!(tracker("STAR_DESTROYER"), None);
        // The registry's condition total after the expansion (the audit's
        // "139 of 180" figure).
        assert_eq!(
            m.list.iter().map(|a| a.conditions.len()).sum::<usize>(),
            180
        );
    }

    /// S1-E-26 wave A: `Achievement.OnConditionComplete`
    /// (`Achievement.cs:93-108`) fires `OnCompleted` for EVERY row whose last
    /// condition closed on the event — the manager's `AchievementCompleted`
    /// (`AchievementManager.cs:180-187`) saves + raises the event per row.
    /// The old port returned only the last completion; the event queue keeps
    /// them all, in registry order.
    #[test]
    fn one_event_completing_two_rows_queues_both() {
        let mut m = AchievementManager::registry();
        // The gel-family CreateMany's last two ids: the first 22 kills close
        // GELATIN_WORLD_TOUR's CreateMany conditions, then id 50 closes BOTH
        // SLIPPERY_SHINOBI (its only condition, `AchievementInitializer.cs:
        // 139-141`) and GELATIN_WORLD_TOUR's 23rd — id -4 closes the 24th.
        for id in [
            -5, -6, 1, 81, 71, -3, 147, 138, -10, 59, 16, -7, 244, -8, -1, -2, 184, 204, 225,
            -9, 141, 183, -4,
        ] {
            m.notify(CondKind::NpcKilled(id));
        }
        m.take_completed_events(); // drain the warm-up completions
        // King Slime (50) is SLIPPERY_SHINOBI's row AND GELATIN_WORLD_TOUR's
        // remaining CreateMany condition — one kill, two completions.
        assert_eq!(m.notify(CondKind::NpcKilled(50)), Some("GELATIN_WORLD_TOUR"));
        assert_eq!(
            m.take_completed_events(),
            ["SLIPPERY_SHINOBI", "GELATIN_WORLD_TOUR"],
            "registry order, every completing row fires"
        );
        // The queue drained — a repeat kill fires nothing.
        assert_eq!(m.notify(CondKind::NpcKilled(50)), None);
        assert!(m.take_completed_events().is_empty());
    }

    /// W4-c36: `GetCondition(row, cond).Complete()` names ONE row — the
    /// `HandleSpecialEvent` arms never broadcast. A "Use" completion on
    /// DRINK_BOTTLED_WATER_WHILE_DROWNING must leave STAR_POWER/GET_A_LIFE/
    /// TOPPED_OFF open (the old `notify_custom("Use")` closed all four).
    #[test]
    fn the_row_targeted_complete_closes_only_the_named_row() {
        let mut m = AchievementManager::registry();
        assert_eq!(
            m.complete_condition("DRINK_BOTTLED_WATER_WHILE_DROWNING", "Use"),
            Some("DRINK_BOTTLED_WATER_WHILE_DROWNING")
        );
        for open in ["STAR_POWER", "GET_A_LIFE", "TOPPED_OFF", "NOT_THE_BEES"] {
            assert!(
                !m.list.iter().any(|a| a.name == open && a.completed),
                "{open} stays open"
            );
        }
        // Idempotent: a second Complete() fires no event (`AchievementCondition
        // .cs:39`'s `!_isCompleted` guard).
        m.take_completed_events();
        assert_eq!(
            m.complete_condition("DRINK_BOTTLED_WATER_WHILE_DROWNING", "Use"),
            None
        );
        assert!(m.take_completed_events().is_empty());
        // Unknown row/condition names are no-ops.
        assert_eq!(m.complete_condition("NO_SUCH_ROW", "Use"), None);
        assert_eq!(m.complete_condition("STAR_POWER", "Nope"), None);
        // The angler's flag row completes by name; the four `Finish` counters
        // are untouched by it.
        assert_eq!(
            m.complete_condition("SERVANT_IN_TRAINING", "Finish"),
            Some("SERVANT_IN_TRAINING")
        );
        let slave = m.list.iter().find(|a| a.name == "GOOD_LITTLE_SLAVE").unwrap();
        assert_eq!(slave.conditions[0].value, 0);
        // A multi-condition row completes only when its LAST condition closes
        // (`Achievement.OnConditionComplete`, `Achievement.cs:93-108`).
        assert_eq!(m.complete_condition("DUNGEON_HEIST", "ITEM_PICKUP_327"), None);
        assert_eq!(
            m.complete_condition("DUNGEON_HEIST", "PROGRESSION_EVENT_19"),
            Some("DUNGEON_HEIST")
        );
    }

    #[test]
    fn the_save_round_trips_the_condition_state() {
        let mut m = AchievementManager::registry();
        // An Eater of Worlds head closes one of SLAYER_OF_WORLDS' three
        // conditions, a wood pickup closes TIMBER's ten-item row.
        m.notify(CondKind::NpcKilled(13));
        m.notify(CondKind::ItemPickup(9));
        let dir = crate::test_world_helpers::test_scratch("ach-save-roundtrip");
        let path = dir.join("tr-ach-test.trdat");
        save(&path, &m).unwrap();
        let mut fresh = AchievementManager::registry();
        load(&path, &mut fresh);
        let timber = fresh.list.iter().find(|a| a.name == "TIMBER").unwrap();
        assert!(timber.completed);
        let slayer = fresh
            .list
            .iter()
            .find(|a| a.name == "SLAYER_OF_WORLDS")
            .unwrap();
        // One of the fifteen conditions rode the save, so the row stays open.
        assert!(!slayer.completed);
        assert_eq!(slayer.conditions[0].completed, true);
        assert_eq!(slayer.conditions[1].completed, false);
        // Big Booty's `PROGRESSION_EVENT_20` row round-tripped untouched.
        assert_eq!(
            fresh
                .list
                .iter()
                .find(|a| a.name == "BIG_BOOTY")
                .unwrap()
                .conditions[0]
                .completed,
            false
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    // ---- W4-f30: the MechaMayhem machine (progression 21) -----------------

    /// `MechaMayhem_Start` arms `mayhemOK` only when Prime (127) + Destroyer
    /// (134) + BOTH Twins (125 AND 126) are alive (`AchievementsHelper.cs:441-445`
    /// + `ScanForMechs :485-504`). One missing family leaves it off.
    #[test]
    fn f30_mecha_mayhem_start_needs_all_three_families() {
        let mut m = AchievementManager::registry();
        m.mecha_mayhem_start([127, 134, 125, 126].into_iter());
        assert!(m.mecha_mayhem.ok, "all four mechs alive arms the run");
        // A single Twin is not the pair.
        m.mecha_mayhem_start([127, 134, 125].into_iter());
        assert!(!m.mecha_mayhem.ok, "one Twin short of the pair");
        m.mecha_mayhem_start([127, 125, 126].into_iter());
        assert!(!m.mecha_mayhem.ok, "no Destroyer");
    }

    /// `MechaMayhem_Clear` resets the three down-latches only when NO mech
    /// family is alive (`AchievementsHelper.cs:430-439`).
    #[test]
    fn f30_mecha_mayhem_clear_resets_only_when_empty() {
        let mut m = AchievementManager::registry();
        m.mecha_mayhem.twins_down = true;
        m.mecha_mayhem.destroyer_down = true;
        m.mecha_mayhem.prime_down = true;
        // A live mech keeps the latches.
        m.mecha_mayhem_clear([134].into_iter());
        assert!(m.mecha_mayhem.twins_down && m.mecha_mayhem.destroyer_down && m.mecha_mayhem.prime_down);
        // An empty roster resets all three.
        m.mecha_mayhem_clear(std::iter::empty());
        assert!(!m.mecha_mayhem.twins_down && !m.mecha_mayhem.destroyer_down && !m.mecha_mayhem.prime_down);
    }

    /// The full run: all three families up, then each falls in turn — the
    /// third death fires progression 21 (`AchievementsHelper.cs:447-483`).
    /// The Twins latch on the SECOND eye's death (the first eye's death still
    /// sees the other alive, so `CountKillForAchievements` skips it — the
    /// caller's gate; here the machine is fed the surviving roster).
    #[test]
    fn f30_mecha_mayhem_full_run_fires_21() {
        let mut m = AchievementManager::registry();
        m.mecha_mayhem_start([127, 134, 125, 126].into_iter());
        assert!(m.mecha_mayhem.ok);
        // The Destroyer falls (134); the Twins + Prime still alive.
        assert!(!m.mecha_mayhem_kill(134, |id| [127, 125, 126].contains(&id)));
        assert!(m.mecha_mayhem.destroyer_down);
        // Prime falls (127); the Twins still alive.
        assert!(!m.mecha_mayhem_kill(127, |id| [125, 126].contains(&id)));
        assert!(m.mecha_mayhem.prime_down);
        // The second Twin falls (126) with the first (125) already gone.
        assert!(m.mecha_mayhem_kill(126, |_| false), "all three down fires 21");
        assert!(m.mecha_mayhem.twins_down);
    }

    /// A family vanishing WITHOUT its kill latching aborts the run
    /// (`AchievementsHelper.cs:455-458`/`:464-467`/`:473-476`): the Destroyer
    /// despawns (no 134 alive, `mayhem2down` false) while a Twin dies — the
    /// machine clears `mayhemOK` and never fires 21.
    #[test]
    fn f30_mecha_mayhem_abort_when_a_family_vanishes() {
        let mut m = AchievementManager::registry();
        m.mecha_mayhem_start([127, 134, 125, 126].into_iter());
        // A Twin (125) dies, but the Destroyer is already gone (despawned).
        assert!(!m.mecha_mayhem_kill(125, |id| [127, 126].contains(&id)));
        assert!(!m.mecha_mayhem.ok, "the missing Destroyer aborts the run");
        // Even a later Prime kill cannot fire 21 once the run aborted.
        assert!(!m.mecha_mayhem_kill(127, |_| false));
    }

    /// `mayhemOK` off (no Start, or a failed Start) — every kill is a no-op.
    #[test]
    fn f30_mecha_mayhem_inactive_run_never_fires() {
        let mut m = AchievementManager::registry();
        assert!(!m.mecha_mayhem_kill(134, |_| false));
        assert!(!m.mecha_mayhem_kill(127, |_| false));
        assert!(!m.mecha_mayhem_kill(126, |_| false));
    }

    /// a04-002 — `CustomFloatCondition.Complete()` (`CustomFloatCondition.cs:68-76`)
    /// sets `_value = _maxValue` on its single f32 accumulator; the port's
    /// whole+fraction pair must clear `frac` in both row-named completions.
    #[test]
    fn a04_002_row_named_completion_clears_the_custom_float_fraction() {
        let mut m = AchievementManager::registry();
        m.notify_custom_float("Move", 0.5);
        let row = m.list.iter().find(|a| a.name == "MARATHON_MEDALIST").unwrap();
        assert_eq!(row.conditions[0].value, 0);
        assert!(row.conditions[0].frac > 0.0, "the half-unit remainder is kept");
        assert_eq!(
            m.complete_condition("MARATHON_MEDALIST", "Move"),
            Some("MARATHON_MEDALIST")
        );
        let row = m.list.iter().find(|a| a.name == "MARATHON_MEDALIST").unwrap();
        assert_eq!(row.conditions[0].value, 1_106_688);
        assert_eq!(row.conditions[0].frac, 0.0, "Complete(): _value = _maxValue");

        // The `complete_named` path shares the C# `Complete()` override.
        m.notify_custom_float("Pay", 9_999.5);
        assert_eq!(
            m.complete_named("FREQUENT_FLYER", "Pay"),
            Some("FREQUENT_FLYER")
        );
        let row = m.list.iter().find(|a| a.name == "FREQUENT_FLYER").unwrap();
        assert_eq!(row.conditions[0].value, 10_000);
        assert_eq!(row.conditions[0].frac, 0.0, "Complete(): _value = _maxValue");
    }

    /// a04-003 — `AchievementManager.Load` (`AchievementManager.cs:124-142`):
    /// the decrypt/deserialize is one `try`; any exception deletes the file
    /// (`FileUtilities.Delete(path, cloud); return;`) and applies nothing. The
    /// strict parser must remove a file with a valid header but a malformed
    /// body (the old `unwrap_or(0)`/`break` path loaded it partially) and a
    /// non-UTF-8 file, while a missing path stays a silent no-op.
    #[test]
    fn a04_003_load_deletes_a_malformed_or_unreadable_file() {
        let dir = crate::test_world_helpers::test_scratch("ach-load-corrupt");
        // Valid header, non-numeric row count.
        let bad_head = dir.join("bad-head.trdat");
        std::fs::write(&bad_head, "1\nTIMBER notanumber\n").unwrap();
        let mut m = AchievementManager::registry();
        load(&bad_head, &mut m);
        assert!(!bad_head.exists(), "a malformed head deletes the file");

        // Valid header + row head, malformed second condition line: the whole
        // file is rejected before ANY row is applied (`load_pairs` never runs).
        let bad_cond = dir.join("bad-cond.trdat");
        std::fs::write(
            &bad_cond,
            "1\nTIMBER 2\n  ITEM_PICKUP_9 1 1\n  ITEM_PICKUP_619 notai32 0\n",
        )
        .unwrap();
        let mut m = AchievementManager::registry();
        load(&bad_cond, &mut m);
        assert!(!bad_cond.exists(), "a malformed condition line deletes the file");
        let timber = m.list.iter().find(|a| a.name == "TIMBER").unwrap();
        assert!(
            timber.conditions.iter().all(|c| !c.completed && c.value == 0),
            "no partial rows were applied"
        );

        // Non-UTF-8 bytes are a content failure: quarantined like the C# catch
        // (the corrupt file is moved aside, not erased).
        let non_utf8 = dir.join("non-utf8.trdat");
        std::fs::write(&non_utf8, [0xffu8, 0xfe, 0x00, 0x80]).unwrap();
        let mut m = AchievementManager::registry();
        load(&non_utf8, &mut m);
        assert!(!non_utf8.exists(), "a corrupt file is moved aside");
        assert!(dir.join("non-utf8.trdat.corrupt").exists(), "recoverable backup");
        assert!(dir.join("bad-head.trdat.corrupt").exists());
        assert!(dir.join("bad-cond.trdat.corrupt").exists());

        // A missing file is the `FileUtilities.Exists` early return (`:118-121`).
        let missing = dir.join("missing.trdat");
        let mut m = AchievementManager::registry();
        load(&missing, &mut m);
        assert!(!missing.exists());
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// p01172 — a read/IO failure is NOT a format failure: `ReadAllBytes` sits
    /// outside the C# `try` (`AchievementManager.cs:122-142`), so the file is
    /// kept. A directory at the path fails `std::fs::read` with a non-NotFound
    /// error and must be left alone.
    #[test]
    fn p01172_load_keeps_the_file_on_a_read_error() {
        let dir = crate::test_world_helpers::test_scratch("ach-load-io");
        let as_dir = dir.join("io-error.trdat");
        std::fs::create_dir(&as_dir).unwrap();
        let mut m = AchievementManager::registry();
        load(&as_dir, &mut m);
        assert!(as_dir.is_dir(), "a read error must not quarantine the path");
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// p01172 — `CustomFloatCondition._value` is a float
    /// (`CustomFloatCondition.cs:9-10`, `:48-56`): the sub-unit fraction
    /// survives save/load (v2 text format). A legacy v1 file still loads with
    /// `frac = 0`.
    #[test]
    fn p01172_save_load_round_trips_the_custom_float_fraction() {
        let mut m = AchievementManager::registry();
        m.notify_custom_float("Move", 0.5);
        m.notify_custom_float("Move", 0.5);
        m.notify_custom_float("Move", 0.5); // 1.5
        let dir = crate::test_world_helpers::test_scratch("ach-float-roundtrip");
        let path = dir.join("frac.trdat");
        save(&path, &m).unwrap();
        let mut fresh = AchievementManager::registry();
        load(&path, &mut fresh);
        let row = fresh
            .list
            .iter()
            .find(|a| a.name == "MARATHON_MEDALIST")
            .unwrap();
        assert_eq!(row.conditions[0].value, 1);
        assert_eq!(row.conditions[0].frac, 0.5, "the fraction survives the round trip");

        // Legacy v1 (no frac token) parses with frac 0.
        let legacy = dir.join("legacy.trdat");
        std::fs::write(&legacy, "1\nMARATHON_MEDALIST 1\n  Move 3 0\n").unwrap();
        let mut old = AchievementManager::registry();
        load(&legacy, &mut old);
        let row = old
            .list
            .iter()
            .find(|a| a.name == "MARATHON_MEDALIST")
            .unwrap();
        assert_eq!((row.conditions[0].value, row.conditions[0].frac), (3, 0.0));
        crate::test_world_helpers::remove_scratch(&dir);
    }
}
