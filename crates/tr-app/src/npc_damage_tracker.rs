//! `NPCDamageTracker` (`GameContent/NPCDamageTracker.cs`), its
//! `InvasionDamageTracker` (`GameContent/InvasionDamageTracker.cs`) and
//! `BossDamageTracker` (`GameContent/BossDamageTracker.cs`) subclasses.
//!
//! Audit 4 c25349/c25350: `Main.StartInvasion` ends with
//! `NPCDamageTracker.Start(new InvasionDamageTracker(invasionType))`
//! (`Main.cs:66303`); `startPumpkinMoon`/`startSnowMoon` start the -2/-1
//! trackers (`Main.cs:11297`/`:11316`); `Main.UpdateWorld` calls
//! `NPCDamageTracker.Update()` (`Main.cs:18196`); the celebrate-boss-death
//! tail calls `NPCDamageTracker.BossKilled(this)` (`NPC.cs:79977`); the
//! `StrikeNPC_Inner` tail calls `AddDamage` (`NPC.cs:82356`) on the landed
//! melee/projectile hits. `/bossdamage` renders `RecentAttempts()`
//! (`BossDamageCommand.cs:11-25`).
//!
//! `UseExpandedSources` and `SetSourceForNextHit` stay at their C# defaults
//! (false / source-free): the debug toggle is outside this port.

use crate::app::App;
use crate::npc::Npc;

/// `MAX_RECENT_TRACKERS` (`NPCDamageTracker.cs:137`).
const MAX_RECENT_TRACKERS: usize = 3;
/// `EXTRA_RECENT_TRACKER_EXPIRY_TIME` (`NPCDamageTracker.cs:138`).
const EXTRA_RECENT_TRACKER_EXPIRY_TIME: i32 = 54000;

/// `NPCDamageTracker.BossTypeForMob` (`NPCDamageTracker.cs:140-155`,
/// `RegisterMobsForBoss` rows): mob vanilla type → boss type.
fn boss_type_for_mob(mob: i32) -> Option<i32> {
    Some(match mob {
        1 | 535 => 50,
        5 => 4,
        210 | 211 => 222,
        115 | 116 | 117 | 118 | 119 => 113,
        658 | 659 | 660 => 657,
        139 => 134,
        264 => 262,
        372 | 373 => 370,
        454 | 455 | 456 | 457 | 458 | 459 => 439,
        _ => return None,
    })
}

/// `NPCDamageTracker.CustomBossDefinitions` (`NPCDamageTracker.cs:143-155`,
/// `RegisterCompositeTypeBoss` rows): the composite boss family (members in
/// registration order, the first being the tracker's type) and the optional
/// override name key.
fn custom_boss_types(npc_type: i32) -> Option<(&'static [i32], Option<&'static str>)> {
    Some(match npc_type {
        13 | 14 | 15 => (&[13, 14, 15], None),
        266 | 267 => (&[266, 267], None),
        35 | 36 => (&[35, 36], None),
        125 | 126 => (&[126, 125], Some("Enemies.TheTwins")),
        127 | 128 | 129 | 130 | 131 => (&[127, 128, 129, 130, 131], None),
        245 | 246 | 247 | 248 => (&[245, 246, 247, 248], None),
        396 | 397 | 398 => (&[398, 396, 397], Some("Enemies.MoonLord")),
        _ => return None,
    })
}

/// `NPC.type` for the port's kind (`bestiary` net id fallback, the
/// `spawn_heals` convention; A02-0128: slime variants keep vanilla type 1).
fn npc_net_type(npc: &Npc) -> i32 {
    // A02-0128 / `NPCDamageTracker.cs:140`: every slime variant keeps the
    // vanilla `NPC.type == 1` (`SetDefaultsFromNetId` runs `SetDefaults(1)`
    // and only then overwrites `netID = id`, `NPC.cs:7688-7696`, `:8373`).
    // The negative bestiary net ids are credit/save ids only; the King Slime
    // tracker (`RegisterMobsForBoss(50, 1, 535)`) must see type 1 for the
    // Red/Green/... variants too.
    if npc.kind == crate::npc::NpcKind::Slime {
        return 1;
    }
    crate::bestiary::try_entry_for_npc(npc.kind, npc.slime)
        .map(|e| e.net_id)
        .unwrap_or_else(|| npc.kind.net_id())
}

/// `InvasionDamageTracker.VanillaInvasionNameKeys` (`:8-16`).
fn invasion_name_key(group: i32) -> Option<&'static str> {
    Some(match group {
        1 => "Bestiary_Invasions.Goblins",
        2 => "Bestiary_Invasions.FrostLegion",
        3 => "Bestiary_Invasions.Pirates",
        4 => "Bestiary_Invasions.Martian",
        -2 => "Bestiary_Invasions.PumpkinMoon",
        -1 => "Bestiary_Invasions.FrostMoon",
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CreditKey {
    World,
    Player { name: String },
}

/// `NPCDamageTracker.CreditEntry` (`:20-41`) + the two concrete rows.
#[derive(Clone, Debug)]
struct CreditEntry {
    key: CreditKey,
    damage: i32,
    hit_count: i32,
}

#[derive(Clone, Debug)]
enum TrackerKind {
    /// `InvasionDamageTracker` (`:6-57`): positive groups are `invasionType`,
    /// -2 the Pumpkin Moon, -1 the Frost Moon.
    Invasion {
        group: i32,
    },
    /// `BossDamageTracker` (`BossDamageTracker.cs:5-78`).
    Boss {
        npc_type: i32,
        group: &'static [i32],
        name_key: Option<&'static str>,
        custom: bool,
        killed: bool,
    },
}

/// One `NPCDamageTracker` instance.
#[derive(Clone, Debug)]
pub(crate) struct DamageTracker {
    kind: TrackerKind,
    credits: Vec<CreditEntry>,
    ticks: i32,
    last_hit_time: i32,
    last_attacker: Option<usize>,
}

impl DamageTracker {
    fn new_invasion(group: i32) -> Self {
        Self {
            kind: TrackerKind::Invasion { group },
            credits: Vec::new(),
            ticks: 0,
            last_hit_time: 0,
            last_attacker: None,
        }
    }

    fn new_boss(
        npc_type: i32,
        custom_def: Option<(&'static [i32], Option<&'static str>)>,
    ) -> Self {
        let (group, name_key): (&'static [i32], Option<&'static str>) = match custom_def {
            Some((group, name_key)) => (group, name_key),
            None => (&[], None),
        };
        let npc_type = if custom_def.is_some() {
            group[0]
        } else {
            npc_type
        };
        Self {
            kind: TrackerKind::Boss {
                npc_type,
                group,
                name_key,
                custom: custom_def.is_some(),
                killed: false,
            },
            credits: Vec::new(),
            ticks: 0,
            last_hit_time: 0,
            last_attacker: None,
        }
    }

    /// `IncludeDamageFor` (`NPCDamageTracker.cs:299`; the two subclasses).
    fn include_damage_for(&self, npc_type: i32) -> bool {
        match &self.kind {
            TrackerKind::Invasion { group } => {
                crate::npc_scaling::get_npc_invasion_group(npc_type) == *group
            }
            TrackerKind::Boss {
                npc_type: boss_type,
                group,
                custom,
                ..
            } => {
                if boss_type_for_mob(npc_type) == Some(*boss_type) {
                    return true;
                }
                if *custom {
                    group.contains(&npc_type)
                } else {
                    npc_type == *boss_type
                }
            }
        }
    }

    /// `IsEmpty` (`:100`).
    fn is_empty(&self) -> bool {
        self.credits.is_empty()
    }

    /// `TimeSinceLastHit` (`:104`).
    fn time_since_last_hit(&self) -> i32 {
        self.ticks - self.last_hit_time
    }

    /// `Tick` (`:309-312`).
    fn tick(&mut self) {
        self.ticks += 1;
    }

    /// `CheckActive` (`InvasionDamageTracker.cs:37-56`,
    /// `BossDamageTracker.cs:50-72`). The boss arm reads the live roster in
    /// place of `NPC.npcsFoundForCheckActive` (refreshed each tick by
    /// `NPC.UpdateFoundActiveNPCs`).
    ///
    /// A10-0058: a dead clone (`hp <= 0`) still in the roster is a pending
    /// death — the port defers C#'s `checkDead` -> `NPCLoot` ->
    /// `BossKilled` (`NPC.cs:79977`) to the death batch at the end of
    /// `update_npcs`, after this update. C# still has the NPC `active` at the
    /// tick-head `UpdateFoundActiveNPCs` and retires the tracker on the next
    /// tick, so the pending clone must count as active here too.
    fn is_active(
        &self,
        npcs: &[Npc],
        invasion_type: i32,
        pumpkin_moon: bool,
        snow_moon: bool,
    ) -> bool {
        match &self.kind {
            TrackerKind::Invasion { group } => {
                if *group == -2 {
                    pumpkin_moon
                } else if *group == -1 {
                    snow_moon
                } else {
                    invasion_type == *group
                }
            }
            TrackerKind::Boss {
                npc_type,
                group,
                custom,
                ..
            } => {
                let live = |t: i32| npcs.iter().any(|n| npc_net_type(n) == t);
                if *custom {
                    group.iter().any(|&t| live(t))
                } else {
                    live(*npc_type)
                }
            }
        }
    }

    /// `GetOrAddEntry` (`:333-361`): `owner` outside 0..255 is the world
    /// credit; players group by name (the source is always default).
    fn get_or_add_entry(&mut self, owner: i32, owner_name: Option<&str>) -> usize {
        if !(0..255).contains(&owner) {
            if let Some(i) = self
                .credits
                .iter()
                .position(|e| e.key == CreditKey::World)
            {
                return i;
            }
            self.credits.push(CreditEntry {
                key: CreditKey::World,
                damage: 0,
                hit_count: 0,
            });
            return self.credits.len() - 1;
        }
        let name = owner_name.unwrap_or("").to_string();
        for (i, e) in self.credits.iter().enumerate() {
            if let CreditKey::Player { name: n } = &e.key {
                if *n == name {
                    return i;
                }
            }
        }
        self.credits.push(CreditEntry {
            key: CreditKey::Player { name },
            damage: 0,
            hit_count: 0,
        });
        self.credits.len() - 1
    }

    /// `AddDamage` (`:319-326`).
    fn add_damage(&mut self, owner: i32, damage: i32, owner_name: Option<&str>) {
        self.last_hit_time = self.ticks;
        let idx = self.get_or_add_entry(owner, owner_name);
        self.credits[idx].damage += damage;
        self.credits[idx].hit_count += 1;
        self.last_attacker = Some(idx);
    }

    /// `AddDamageToLastAttack` (`:328-331`).
    fn add_damage_to_last_attack(&mut self, damage: i32) {
        if let Some(i) = self.last_attacker {
            if let Some(e) = self.credits.get_mut(i) {
                e.damage += damage;
            }
        }
    }

    /// `OnBossKilled` (`BossDamageTracker.cs:74-77`); the invasion tracker
    /// inherits the base no-op.
    fn on_boss_killed(&mut self) {
        if let TrackerKind::Boss { killed, .. } = &mut self.kind {
            *killed = true;
        }
    }

    /// `Name` key (`InvasionDamageTracker.cs:22-30`,
    /// `BossDamageTracker.cs:13-23`): `None` mirrors `LocalizedText.Empty`.
    fn name_key(&self) -> Option<String> {
        match &self.kind {
            TrackerKind::Invasion { group } => invasion_name_key(*group).map(str::to_string),
            TrackerKind::Boss {
                npc_type, name_key, ..
            } => match name_key {
                Some(key) => Some((*key).to_string()),
                None => crate::lang::npc_name_key(*npc_type),
            },
        }
    }

    /// `Name.ToNetworkText()` (`LocalizedText.cs:136-139`): keyed so each
    /// client resolves the boss/invasion name in its own culture.
    fn name_wire(&self) -> crate::chat::WireText {
        match self.name_key() {
            Some(key) => crate::chat::WireText::key(&key, Vec::new()),
            None => crate::chat::WireText::literal(String::new()),
        }
    }

    /// `KillTimeMessage` (`InvasionDamageTracker.cs:24`,
    /// `BossDamageTracker.cs:25`).
    fn kill_time_key(&self) -> Option<&'static str> {
        match &self.kind {
            TrackerKind::Invasion { .. } => None,
            TrackerKind::Boss { killed, .. } => Some(if *killed {
                "BossDamageCommand.KillTime"
            } else {
                "BossDamageCommand.KillTimeEscaped"
            }),
        }
    }

    /// `GetReport` (`NPCDamageTracker.cs:363-410`) as its `NetworkText`:
    /// `FromFormattable(template, [FromKey("BossDamageCommand.Title", Name),
    /// KillTime key, credit names / WorldCreditName key ...])`, the
    /// recipient's own row wrapped in `[c/FFAF00:...]`. The wire keeps modes
    /// 1/2 so each client localizes the title/kill-time/world-credit rows
    /// (A09-0173).
    fn report_wire(&self, for_player: &str) -> Option<crate::chat::WireText> {
        use crate::chat::WireText;
        if self.credits.is_empty() {
            return None;
        }
        // `_list.Sort()` (`:365`, `CreditEntry.CompareTo` `:28-40`): damage
        // descending, then hit count descending, stable.
        let mut list: Vec<&CreditEntry> = self.credits.iter().collect();
        list.sort_by(|a, b| {
            b.damage
                .cmp(&a.damage)
                .then_with(|| b.hit_count.cmp(&a.hit_count))
        });
        let damages: Vec<i32> = list.iter().map(|e| e.damage).collect();
        let pct = calculate_percentages(&damages);
        let max_len = list
            .iter()
            .map(|e| e.damage.to_string().len())
            .max()
            .unwrap_or(0);
        let mut subs: Vec<WireText> = Vec::with_capacity(list.len() + 2);
        subs.push(WireText::key(
            "BossDamageCommand.Title",
            vec![self.name_wire()],
        ));
        let mut template = String::from("{0}");
        if let Some(key) = self.kill_time_key() {
            template.push_str("\n{1}");
            let secs = self.last_hit_time as f64 / 60.0;
            let mins = (secs / 60.0) as i64;
            let rem = (secs % 60.0) as i64;
            subs.push(WireText::key(
                key,
                vec![WireText::literal(format!("{mins}:{rem:02}"))],
            ));
        }
        for (i, e) in list.iter().enumerate() {
            let mut row = format!("{}%", pct[i]);
            while row.chars().count() < 6 {
                row.push(' ');
            }
            row.push_str(&e.damage.to_string());
            while row.chars().count() < 8 + max_len {
                row.push(' ');
            }
            // `stringBuilder2.Append('{').Append(list.Count).Append('}')`
            // runs BEFORE `list.Add(creditEntry.Name)` (`:394-395`).
            row.push('{');
            row.push_str(&subs.len().to_string());
            row.push('}');
            subs.push(match &e.key {
                CreditKey::World => {
                    WireText::key("BossDamageCommand.WorldCreditName", Vec::new())
                }
                CreditKey::Player { name } => WireText::literal(name.clone()),
            });
            let own =
                matches!(&e.key, CreditKey::Player { name } if name.as_str() == for_player);
            template.push('\n');
            if own {
                template.push_str("[c/FFAF00:");
                template.push_str(&row);
                template.push(']');
            } else {
                template.push_str(&row);
            }
        }
        Some(WireText::formattable(&template, subs))
    }

    /// `GetReport` (`NPCDamageTracker.cs:363-410`) rendered to its final
    /// display string (`NetworkText.ToString()` in the active culture).
    fn report(&self, for_player: &str) -> String {
        self.report_wire(for_player)
            .map(|w| w.resolve())
            .unwrap_or_default()
    }
}

/// `NPCDamageTracker.CalculatePercentages` (`:412-441`): floors every share,
/// then hands the remaining points to the largest remainders (ties pick the
/// first index, the C# `>` scan).
pub(crate) fn calculate_percentages(damages: &[i32]) -> Vec<i32> {
    if damages.is_empty() {
        return Vec::new();
    }
    let total: i64 = damages.iter().map(|&d| d as i64).sum();
    let mut out = vec![0i32; damages.len()];
    let mut remainders = vec![0f64; damages.len()];
    let mut sum = 0i32;
    for (j, &d) in damages.iter().enumerate() {
        let value = (d as i64 * 100) as f64 / total as f64;
        let floor = value as i32;
        out[j] = floor;
        remainders[j] = value - floor as f64;
        sum += floor;
    }
    let mut i = sum;
    while i < 100 {
        let mut best = 0usize;
        let mut best_rem = 0.0f64;
        for (k, &r) in remainders.iter().enumerate() {
            if r > best_rem {
                best_rem = r;
                best = k;
            }
        }
        remainders[best] = 0.0;
        out[best] += 1;
        i += 1;
    }
    out
}

/// `NPCDamageTracker._activeTrackers` + `_recentFinishedTrackers`
/// (`NPCDamageTracker.cs:78-80`), stored on `App` instead of static globals.
#[derive(Default)]
pub(crate) struct NpcDamageTrackerSet {
    active: Vec<DamageTracker>,
    recent_finished: Vec<DamageTracker>,
}

impl NpcDamageTrackerSet {
    /// `NPCDamageTracker.Reset` (`:256-260`; `WorldGen.cs:7063`). A fresh
    /// `App` starts with an empty set, so every world load/build resets by
    /// construction.
    #[allow(dead_code)] // `WorldGen.Reset` (`WorldGen.cs:7063`) — fresh App resets by construction
    pub(crate) fn reset(&mut self) {
        self.active.clear();
        self.recent_finished.clear();
    }

    /// `NPCDamageTracker.Start(new InvasionDamageTracker(type))`
    /// (`Main.cs:66303`, `:11297`, `:11316`).
    pub(crate) fn start_invasion(&mut self, invasion_type: i32) {
        if invasion_name_key(invasion_type).is_some() {
            self.active.push(DamageTracker::new_invasion(invasion_type));
        }
    }

    /// `NPCDamageTracker.Update` (`:267-285`): tick every live and recent
    /// tracker, stop the inactive ones (newest first, as the C# reverse
    /// walk), then expire the oldest finished attempt.
    pub(crate) fn update(
        &mut self,
        npcs: &[Npc],
        invasion_type: i32,
        pumpkin_moon: bool,
        snow_moon: bool,
    ) {
        for t in self.active.iter_mut() {
            t.tick();
        }
        for t in self.recent_finished.iter_mut() {
            t.tick();
        }
        let mut i = self.active.len();
        while i > 0 {
            i -= 1;
            if !self.active[i].is_active(npcs, invasion_type, pumpkin_moon, snow_moon) {
                let tracker = self.active.remove(i);
                self.stop_tracking(tracker);
            }
        }
        while self.recent_finished.len() > 1
            && self.recent_finished[0].time_since_last_hit() > EXTRA_RECENT_TRACKER_EXPIRY_TIME
        {
            self.recent_finished.remove(0);
        }
    }

    /// `StopTracking` (`:287-297`).
    fn stop_tracking(&mut self, tracker: DamageTracker) {
        if !tracker.is_empty() {
            self.recent_finished.push(tracker);
            if self.recent_finished.len() > MAX_RECENT_TRACKERS {
                self.recent_finished.remove(0);
            }
        }
    }

    /// `TryGetTrackerFor` + `CreateTrackerFor` (`:183-211`): the first active
    /// tracker whose `IncludeDamageFor` accepts the NPC, else a new
    /// `BossDamageTracker` when the type has a custom definition or is a boss.
    fn tracker_for_mut(&mut self, npc: &Npc) -> Option<&mut DamageTracker> {
        let npc_type = npc_net_type(npc);
        if let Some(pos) = self
            .active
            .iter()
            .position(|t| t.include_damage_for(npc_type))
        {
            return self.active.get_mut(pos);
        }
        let custom = custom_boss_types(npc_type);
        if custom.is_none() && !npc.boss {
            return None;
        }
        self.active.push(DamageTracker::new_boss(npc_type, custom));
        self.active.last_mut()
    }

    /// `NPCDamageTracker.AddDamage` (`:213-228`). A02-0129: `life_before`
    /// is the CARRIER's (`GetRealActiveNPC` `realLife` redirect, `:170-181`)
    /// pre-strike life — the C# `npc.life <= 0` gate and the
    /// `Math.Min(damage, npc.life)` cap (`:215-227`) read the carrier's pool
    /// before the `life -= num` write (`NPC.cs:82356` → `:82368`), never the
    /// struck segment's own life.
    pub(crate) fn add_damage(
        &mut self,
        npcs: &[Npc],
        idx: usize,
        owner: i32,
        damage: i32,
        life_before: i32,
        owner_name: Option<&str>,
    ) {
        // `GetRealActiveNPC` (`:170-181`): `realLife >= 0` redirects to the
        // carrier.
        let real = Npc::carrier_index(npcs, idx).unwrap_or(idx);
        let Some(npc) = npcs.get(real) else {
            return;
        };
        let damage = damage.min(life_before);
        if damage <= 0 {
            return;
        }
        if let Some(tracker) = self.tracker_for_mut(npc) {
            tracker.add_damage(owner, damage, owner_name);
        }
    }

    /// `NPCDamageTracker.AddDamageToLastAttack` (`:230-236`; the EoW
    /// segment fold `NPC.cs:52090-52110`, wired from the worm pass in
    /// `world_sim/npcs.rs` — A02-0068).
    pub(crate) fn add_damage_to_last_attack(&mut self, npcs: &[Npc], idx: usize, life: i32) {
        if life <= 0 {
            return;
        }
        let real = Npc::carrier_index(npcs, idx).unwrap_or(idx);
        let Some(npc) = npcs.get(real) else {
            return;
        };
        let npc_type = npc_net_type(npc);
        if let Some(pos) = self
            .active
            .iter()
            .position(|t| t.include_damage_for(npc_type))
        {
            self.active[pos].add_damage_to_last_attack(life);
        }
    }

    /// `NPCDamageTracker.BossKilled` (`:243-249`; `NPC.cs:79977`).
    ///
    /// A10-0058 / A10-0039: the death batch runs after the `hp > 0` retain
    /// dropped the dying NPC from `app.npcs`, so the caller passes the dead
    /// clone (`dead` batch) instead of a roster index; match the active
    /// tracker by the clone's type (`TryGetTrackerFor` -> `IncludeDamageFor`).
    pub(crate) fn boss_killed(&mut self, npc: &Npc) {
        let npc_type = npc_net_type(npc);
        if let Some(pos) = self
            .active
            .iter()
            .position(|t| t.include_damage_for(npc_type))
        {
            self.active[pos].on_boss_killed();
        }
    }

    /// `NPCDamageTracker.RecentAttempts` (`:262-265`) rendered for the
    /// `/bossdamage` command (`BossDamageCommand.cs:11-25`).
    pub(crate) fn recent_reports(&self, for_player: &str) -> Vec<String> {
        self.recent_finished
            .iter()
            .map(|t| t.report(for_player))
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// `NPCDamageTracker.RecentAttempts()` (`:262-265`) as the `NetworkText`
    /// of `GetReport` (`:363-410`): the Formattable/keyed wire form the host
    /// sends per recipient (`BossDamageCommand.cs:19`, A09-0173).
    pub(crate) fn recent_report_wires(&self, for_player: &str) -> Vec<crate::chat::WireText> {
        self.recent_finished
            .iter()
            .filter_map(|t| t.report_wire(for_player))
            .collect()
    }
}

/// `Main.player[owner].name` (`NPCDamageTracker.cs:350`): the local slot
/// carries `App::player_name`, peers their synced `PlayerNet::name`; the
/// world credit owners (outside 0..255) have no name.
pub(crate) fn player_name_for(app: &App, owner: i32) -> String {
    if !(0..255).contains(&owner) {
        return String::new();
    }
    if owner as u32 == app.local_id {
        return app.player_name.clone();
    }
    app.remote_players
        .get(&(owner as u32))
        .map(|p| p.name.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_round_the_largest_remainders_up() {
        assert_eq!(calculate_percentages(&[50, 50]), vec![50, 50]);
        assert_eq!(calculate_percentages(&[1, 1, 1]), vec![34, 33, 33]);
        assert!(calculate_percentages(&[]).is_empty());
    }

    #[test]
    fn invasion_tracker_starts_reports_and_stops_when_the_event_ends() {
        let mut set = NpcDamageTrackerSet::default();
        set.start_invasion(1);
        assert_eq!(set.active.len(), 1);
        // No damage yet: stopping an empty tracker drops it (StopTracking).
        set.update(&[], 0, false, false);
        assert!(set.active.is_empty());
        assert!(set.recent_finished.is_empty());

        set.start_invasion(1);
        let tracker = set.active.last_mut().expect("invasion tracker");
        tracker.add_damage(0, 60, Some("Belsin"));
        tracker.add_damage(255, 40, None);
        let report = tracker.report("Belsin");
        assert!(report.contains("Belsin"), "own row present: {report}");
        assert!(report.contains("[c/FFAF00:60%"), "{report}");
        assert!(report.contains("40%"), "{report}");
        set.update(&[], 0, false, false);
        assert!(set.active.is_empty());
        assert_eq!(set.recent_finished.len(), 1, "non-empty attempt kept");
        assert_eq!(set.recent_reports("Belsin").len(), 1);
    }

    /// A10-0058 / A10-0039 — a boss struck to `hp <= 0` before the NPC phase
    /// (`NPCDamageTracker.cs:267-285`, `NPC.cs:7268-7270`) keeps its tracker
    /// active through the deferred dead batch: the pending-death clone still
    /// counts as active in `update`, `boss_killed` marks it from the dead
    /// clone (already dropped from `app.npcs` by the `hp > 0` retain), and
    /// the report prints KillTime instead of KillTimeEscaped.
    #[test]
    fn a10_0058_boss_killed_before_the_dead_batch_reports_kill_time() {
        let mut set = NpcDamageTrackerSet::default();
        let mut slime = Npc::new(crate::npc::NpcKind::KingSlime, 0.0, 0.0, 1, 0.0);
        slime.boss = true;
        let life_before = slime.hp;
        assert!(life_before > 40, "King Slime life {life_before}");
        set.add_damage(std::slice::from_ref(&slime), 0, 0, 40, life_before, Some("Belsin"));
        assert_eq!(set.active.len(), 1);
        assert_eq!(
            set.active[0].kill_time_key(),
            Some("BossDamageCommand.KillTimeEscaped")
        );
        // Killing blow lands before `update_npcs`: the dead clone is still in
        // `app.npcs` when the tick-head `update` runs.
        let mut dead = slime;
        dead.hp = 0;
        let pending = [dead.clone()];
        set.update(&pending, 0, false, false);
        assert_eq!(set.active.len(), 1, "the pending death clone keeps the tracker");
        assert!(set.recent_finished.is_empty());
        // Death batch: retain drops the clone, then `boss_killed(&dead)`.
        set.boss_killed(&dead);
        assert!(matches!(
            &set.active[0].kind,
            TrackerKind::Boss { killed: true, .. }
        ));
        set.update(&[], 0, false, false);
        assert!(set.active.is_empty());
        assert_eq!(set.recent_finished.len(), 1);
        assert_eq!(
            set.recent_finished[0].kill_time_key(),
            Some("BossDamageCommand.KillTime")
        );
        let report = set.recent_reports("Belsin").remove(0);
        assert!(report.contains("100%  40"), "damage row: {report}");
        assert!(
            report.contains(&crate::lang::text_args(
                "BossDamageCommand.KillTime",
                &["0:00".to_string()]
            )),
            "KillTime line: {report}"
        );
        assert!(
            !report.contains(&crate::lang::text("BossDamageCommand.KillTimeEscaped")),
            "no escaped line: {report}"
        );
    }

    /// A02-0128 / `NPCDamageTracker.cs:140`: every slime variant keeps the
    /// vanilla `NPC.type == 1` (`SetDefaultsFromNetId` -> `SetDefaults(1)`,
    /// then `netID = id`; `NPC.cs:7688-7696`, `:8373`), so the King Slime
    /// tracker (`RegisterMobsForBoss(50, 1, 535)`) must credit damage dealt to
    /// ANY slime variant — not only Blue (net_id 1).
    #[test]
    fn a02_0128_slime_variants_credit_the_king_slime_tracker() {
        use crate::npc::{NpcKind, SlimeVariant};
        let mut king = Npc::new(NpcKind::KingSlime, 0.0, 0.0, 1, 0.0);
        king.boss = true;
        let king_hp = king.hp;
        assert!(king_hp >= 10, "King Slime life {king_hp}");
        let mut set = NpcDamageTrackerSet::default();
        set.add_damage(std::slice::from_ref(&king), 0, 0, 10, king_hp, Some("Belsin"));
        assert_eq!(set.active.len(), 1);
        assert!(matches!(
            &set.active[0].kind,
            TrackerKind::Boss { npc_type: 50, .. }
        ));
        let mut expected = 10;
        for variant in [
            SlimeVariant::Blue,
            SlimeVariant::Green,
            SlimeVariant::Pinky,
            SlimeVariant::Baby,
            SlimeVariant::Black,
            SlimeVariant::Purple,
            SlimeVariant::Red,
            SlimeVariant::Yellow,
            SlimeVariant::Jungle,
            SlimeVariant::Slimeling,
        ] {
            let mut slime = Npc::new(NpcKind::Slime, 0.0, 0.0, 1, 0.0);
            slime.slime = variant;
            assert_eq!(npc_net_type(&slime), 1, "{variant:?} keeps NPC.type 1");
            let life = slime.hp.max(1);
            set.add_damage(std::slice::from_ref(&slime), 0, 1, 7, life, Some("Alex"));
            expected += 7;
        }
        assert_eq!(set.active.len(), 1, "all slimes feed the one King Slime tracker");
        assert_eq!(set.active[0].credits.len(), 2);
        let alex = set.active[0]
            .credits
            .iter()
            .find(|e| e.key == CreditKey::Player { name: "Alex".to_string() })
            .expect("the slime damage credited to Alex");
        assert_eq!(alex.damage, expected - 10, "all 10 variants credited");
        assert_eq!(alex.hit_count, 10);
        assert!(set.active[0].report("Belsin").contains("Alex"));
    }

    /// A02-0129 / `NPCDamageTracker.cs:170-181,213-227`: the tracker's
    /// `npc.life <= 0` gate and `Math.Min(damage, npc.life)` cap use the
    /// CARRIER's pre-hit life after the `realLife` redirect — not the struck
    /// segment's own life.
    #[test]
    fn a02_0129_add_damage_caps_at_the_carrier_pre_hit_life() {
        use crate::npc::NpcKind;
        let mut head = Npc::new(NpcKind::TheDestroyer, 0.0, 0.0, 1, 0.0);
        head.boss = true;
        head.worm_id = 7;
        head.seg_index = 0;
        head.hp = 100;
        let mut body = Npc::new(NpcKind::TheDestroyerBody, 0.0, 0.0, 1, 0.0);
        body.worm_id = 7;
        body.seg_index = 1;
        body.hp = 500; // the segment's own life is far above the pool
        let npcs = vec![head, body];
        let mut set = NpcDamageTrackerSet::default();
        // The caller passes the carrier's pre-hit life (100): the overkill
        // 140 is capped to 100 even though the segment reports 500.
        set.add_damage(&npcs, 1, 0, 140, 100, Some("Belsin"));
        assert_eq!(set.active.len(), 1, "the carrier (head, boss) opens the tracker");
        assert_eq!(set.active[0].credits[0].damage, 100);
        // A dead carrier (pre-hit life 0) gates the credit (`npc.life <= 0`).
        let mut dead = NpcDamageTrackerSet::default();
        dead.add_damage(&npcs, 1, 0, 25, 0, Some("Belsin"));
        assert!(dead.active.is_empty(), "no tracker fed by a dead carrier");
    }

    /// A02-0068 / `NPCDamageTracker.cs:230-236,328-331`: the EoW segment fold
    /// adds the remaining life to the LAST attacker only (no new hit count, no
    /// last-hit-time reset) and ignores a non-positive life.
    #[test]
    fn a02_0068_add_damage_to_last_attack_credits_only_the_last_attacker() {
        use crate::npc::NpcKind;
        let mut seg = Npc::new(NpcKind::EaterOfWorldsHead, 0.0, 0.0, 1, 0.0);
        seg.worm_id = 5;
        seg.seg_index = 0;
        seg.worm_inited = true;
        seg.hp = 150;
        let npcs = vec![seg];
        let mut set = NpcDamageTrackerSet::default();
        set.add_damage(&npcs, 0, 0, 40, 150, Some("Belsin"));
        set.add_damage(&npcs, 0, 255, 10, 110, None);
        set.add_damage(&npcs, 0, 0, 5, 100, Some("Belsin"));
        set.active[0].tick();
        set.add_damage_to_last_attack(&npcs, 0, 95);
        let t = &set.active[0];
        assert_eq!(t.credits.len(), 2);
        assert_eq!(t.credits[0].damage, 140, "last attacker: 40 + 5 + 95");
        assert_eq!(t.credits[0].hit_count, 2, "the fold is not a hit");
        assert_eq!(t.credits[1].damage, 10, "earlier attacker untouched");
        assert_eq!(t.last_hit_time, 0, "last-hit time untouched");
        set.add_damage_to_last_attack(&npcs, 0, 0);
        assert_eq!(set.active[0].credits[0].damage, 140, "life <= 0 is ignored");
    }

    /// A02-0130 / `NPC.cs:82354`: `Main.netMode != 1` gates the `AddDamage`
    /// funnels — the melee strike and the projectile drain feed the trackers
    /// only when `!app.is_client()`.
    #[test]
    fn a02_0130_add_damage_call_sites_are_gated_off_clients() {
        let editing = include_str!("world_sim/editing.rs");
        assert!(editing.contains(
            "if landed && !app.npcs[idx].immortal && !app.is_client() {"
        ));
        let projectiles = include_str!("world_sim/projectiles.rs");
        let drain = projectiles
            .find("let damage_events = app.projectiles.drain_npc_damage_events();")
            .expect("the projectile damage drain");
        let gate = projectiles[drain..]
            .find("if !app.is_client() {")
            .expect("the client gate after the drain");
        let feed = projectiles[drain..]
            .find("for (idx, owner, damage) in damage_events {")
            .expect("the host-only feed");
        assert!(gate < feed, "the projectile drain is gated before feeding trackers");
    }
}
