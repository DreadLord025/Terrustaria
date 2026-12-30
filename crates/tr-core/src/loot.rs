//! The item drop rule engine — `Terraria.GameContent.ItemDropRules`
//! (`IItemDropRule` + the chain attempts, `ItemDropResolver`,
//! `ItemDropRule.cs` factories, `Luck.cs`).
//!
//! The engine is RNG-generic ([`DropRng`]) and produces [`DropRequest`]s for
//! the caller to execute (spawn the `Item`, reset the boss money, …); it never
//! touches world state itself. The per-NPC rule registrations live in
//! [`ItemDropDatabase`] (M4-LOOT-2 fills the 643 registrations; this module
//! ships the engine and the container).

/// The random source the rules roll against — `UnifiedRandom` in the C#
/// (`DropAttemptInfo.rng`). `Next(min, max)` is exclusive of `max`, exactly
/// like the C# overload.
pub trait DropRng {
    fn next_range(&mut self, min: i32, max: i32) -> i32;
    fn next_float(&mut self) -> f32;
    /// `UnifiedRandom.NextDouble()` (`UnifiedRandom.cs:143-146`) — one
    /// `Sample()` draw, the SAME stream step `next_float` takes (which is
    /// `NextDouble() as f32`, `Utils.cs:1198-1201`); the f64 precision
    /// survives for the double-angle `RotatedBy` rolls. The default
    /// mirrors that cast-back shape; the concrete impls override with the
    /// real `sample()`.
    fn next_double(&mut self) -> f64 {
        self.next_float() as f64
    }
    /// `UnifiedRandom.Next(max)` (`UnifiedRandom.cs:134-141`) — one
    /// `Sample()` draw, the SAME stream step `Next(0, max)` takes
    /// (`Sample() * max + 0`), so the default is stream-exact for every
    /// implementor (W4-g16 wiring: the gore site fns ride this seam).
    fn next_max(&mut self, max: i32) -> i32 {
        self.next_range(0, max)
    }
    /// `Utils.NextFloatDirection` (`Utils.cs:1203-1206`) —
    /// `NextDouble() as f32 * 2 - 1`, one `Sample()` draw (W4-g16).
    fn next_float_direction(&mut self) -> f32 {
        self.next_double() as f32 * 2.0 - 1.0
    }
    /// H2-1 — the concrete `UnifiedRandom` view for the arms that forward a
    /// stream into a `&mut UnifiedRandom` helper (`tr_core::spread`'s
    /// `convert_cleanse`). The live `UpdateProjectiles` stream IS a
    /// `UnifiedRandom` (the C# `WorldGen.genRand => Main.rand` under the
    /// `SwapRandom`), so the production path returns `Some(self)`; the
    /// scripted test streams return `None` and the caller falls back to a
    /// scratch generator.
    fn as_unified_random(&mut self) -> Option<&mut crate::UnifiedRandom> {
        None
    }
}

impl DropRng for crate::tile_light::FastRandom {
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        crate::tile_light::FastRandom::next_range(self, min, max)
    }
    fn next_float(&mut self) -> f32 {
        crate::tile_light::FastRandom::next_float(self)
    }
    fn next_double(&mut self) -> f64 {
        crate::tile_light::FastRandom::next_double(self)
    }
}

/// `UnifiedRandom` IS the drop engine's rng in the C# (`DropAttemptInfo.rng`
/// is a `UnifiedRandom`): the trait methods delegate to the identically shaped
/// C# methods — `Next(min, max)` (`UnifiedRandom.cs:120-132`) and
/// `Utils.NextFloat` (`Utils.cs:1198-1201`), both already golden-pinned on
/// [`crate::UnifiedRandom`] itself.
impl DropRng for crate::UnifiedRandom {
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        crate::UnifiedRandom::next_range(self, min, max)
    }
    fn next_float(&mut self) -> f32 {
        crate::UnifiedRandom::next_float(self)
    }
    fn next_double(&mut self) -> f64 {
        crate::UnifiedRandom::next_double(self)
    }
    fn as_unified_random(&mut self) -> Option<&mut crate::UnifiedRandom> {
        Some(self)
    }
}

/// One active `Main.player[i]` slot for the `Main.netMode == 2` arm of
/// `CommonCode.DropItemForEachInteractingPlayerOnThePlayer`
/// (`CommonCode.cs:43-51`): the slot index (`Main.player[i]` /
/// `npc.playerInteraction[i]`), `player.Center` (the
/// `Item.NewItem(..., player.Center, ...)` drop point, `:48`) and whether the
/// player interacted with the dying NPC (`npc.playerInteraction[i]`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LootPlayer {
    pub slot: u8,
    pub center_x: f32,
    pub center_y: f32,
    pub interacted: bool,
}

/// `DropAttemptInfo` (`DropAttemptInfo.cs`): the roll inputs. The NPC and the
/// player references stay with the caller; the engine only reads the scalars
/// the rules consume.
pub struct DropAttemptInfo<'a> {
    pub rng: &'a mut dyn DropRng,
    /// `Player.luck` (`Luck.RollLuck` branches on its sign).
    pub luck: f32,
    pub is_expert: bool,
    pub is_master: bool,
    /// `Main.CurrentFrameFlags.ActivePlayersCount` (`DropOneByOne`'s bonus
    /// stacks).
    pub active_players: u32,
    /// `SpecialSeedFeatures.ShouldDropExtraGel` (`DropBasedOnExtraGel`).
    pub extra_gel: bool,
    /// `DropAttemptInfo.IsInSimulation` (`DropAttemptInfo.cs:13`) — the loot
    /// path always passes false (`NPC.cs:78933`); the mech-spawner gate reads
    /// it (`MechBossSpawnersDropRule.cs:21`).
    pub is_in_simulation: bool,
    /// `Language.GetTextValue` (`Conditions.cs:970`) — the live localization
    /// lookup `NamedNPC`'s key resolves through (the engine is language-free;
    /// the caller supplies the lookup, `None` makes `NamedNPC` refuse).
    pub get_text_value: Option<&'a dyn Fn(&str) -> String>,
    /// The world/event state the `Conditions.*` gates read (the caller
    /// snapshots it once per drop attempt).
    pub flags: LootFlags,
    /// The dying NPC's fields the conditions read (`info.npc.*`).
    pub npc: LootNpc<'a>,
    /// `Main.netMode` (`0` single-player, `1` client, `2` host/server) —
    /// `CommonCode.DropItemForEachInteractingPlayerOnThePlayer` branches on
    /// `Main.netMode == 2` (`CommonCode.cs:41-56`).
    pub net_mode: u8,
    /// The active `Main.player[i]` slots for that `netMode == 2` arm, slot
    /// ascending (the C# `for (i = 0; i < 255; i++)` walk) — `player.Center`
    /// + `npc.playerInteraction[i]` (`CommonCode.cs:43-51`). Empty in
    /// single-player (the non-server arm reads no slots).
    pub players: &'a [LootPlayer],
}

/// The world/event snapshot the drop conditions read — `Main.hardMode`,
/// `Main.bloodMoon`, `Main.xMas`, `Main.halloween`, `NPC.downed*`,
/// `NPC.waveNumber`, the special seeds and the closest player's zones.
#[derive(Clone, Copy, Default, Debug)]
pub struct LootFlags {
    pub hard_mode: bool,
    /// `WorldGen.crimson` — the WORLD evil type, not the player zone.
    pub crimson_world: bool,
    pub blood_moon: bool,
    pub day_time: bool,
    pub xmas: bool,
    pub halloween: bool,
    /// `Main.tenthAnniversaryWorld`.
    pub tenth_anniversary: bool,
    /// `Main.dontStarveWorld`.
    pub dont_starve: bool,
    /// `WorldGen.Skyblock.lowTiles` — the active-tile census (`< 10%` active
    /// tiles on a skyblock world, `WorldGen.cs:3163-3171`), fed from
    /// `World::skyblock_low_tiles` (the gen-time census IS ported; the old
    /// seed-flag stand-in diverged on dense skyblock worlds).
    pub skyblock: bool,
    /// The player holds the Skyblock sickle (1786) —
    /// `HasItemInInventoryOrOpenVoidBag` (`Conditions.cs:1561`), the f35
    /// wiring scans the 58-slot carry view + the OPEN void bag.
    pub player_has_sickle: bool,
    /// `SpecialSeedFeatures.RemixSeed`.
    pub remix_seed: bool,
    /// `SpecialSeedFeatures.Mechdusa`.
    pub mechdusa: bool,
    /// `Main.WindyEnoughForKiteDrops`.
    pub windy: bool,
    /// `NPC.waveNumber`.
    pub wave_number: i32,
    /// `Main.pumpkinMoon` / `Main.snowMoon`.
    pub pumpkin_moon: bool,
    pub frost_moon: bool,
    pub downed_eoc: bool,
    pub downed_boss2: bool,
    pub downed_boss3: bool,
    pub downed_mech1: bool,
    pub downed_mech2: bool,
    pub downed_mech3: bool,
    /// `NPC.downedMechBossAny`.
    pub downed_mech_any: bool,
    /// `NPC.downedPlantBoss` (`Conditions.DownedPlantera` reads it directly
    /// `Conditions.cs:322`; `FirstTimeKillingPlantera` inverts it). One flag,
    /// two conditions — the pre-f35 `downed_plantera` second flag was a
    /// misread (nothing ever set it, so the 460/466/468 rows stayed dead).
    pub downed_plant_boss: bool,
    /// `NPC.downedMechdusa`.
    pub downed_mechdusa: bool,
    /// `Conditions.EmpressOfLightIsGenuinelyEnraged` — the caller folds the
    /// AI-120 rage gate in.
    pub empress_enraged: bool,
    /// `Conditions.EyeOfCthulhuDefeatedAndNoAltarsInWorld`.
    pub eoc_defeated_no_altars: bool,
    /// The underworld depth band (`Conditions.LivingFlames`).
    pub underworld: bool,
    /// The closest player's zones (`Player.Zone*`).
    pub zone_jungle: bool,
    pub zone_corrupt: bool,
    pub zone_crimson: bool,
    pub zone_hallow: bool,
    pub zone_desert: bool,
    pub zone_snow: bool,
    /// `Conditions.SoulOfWhateverConditionCanDrop`'s depth band
    /// (`Conditions.cs:1606`): the dying NPC's `position.Y > rockLayer * 16`
    /// (the NPC's own position, not the player's zone). The remix world
    /// ignores it (`:1599-1605`).
    pub soul_depth_ok: bool,
    /// The PirateMap band (`Conditions.cs:395-398`): the NPC's
    /// `position.Y / 16 < worldSurface + 10` AND its `Center.X / 16` outside
    /// the middle (left of 380 or right of `maxTilesX - 380`).
    pub pirate_map_band: bool,
    /// `HalloweenWeapons`' `info.npc.value` cap (500 × the difficulty mult).
    pub halloween_value_cap: f32,
    /// `HalloweenWeapons`' `info.npc.damage` cap (40 × the difficulty mult).
    pub halloween_damage_cap: f32,
    /// `Conditions.YoyoCascade`'s deep band (`y / 16 > maxTilesY - 350`).
    pub deep_yoyo_band: bool,
    /// `Conditions.YoyosHelFire`'s deep band
    /// (`y / 16 > (rockLayer + maxTilesY * 2) / 3`).
    pub helfire_band: bool,
    /// The closest player's `Player.ZoneDungeon`.
    pub zone_dungeon: bool,
}

/// The dying NPC's fields the conditions read (`info.npc.SpawnedFromStatue`,
/// `.value > 0f`, `.lifeMax > 1`, `.damage > 0`, `.friendly`, `.type`, `.ai`,
/// `.localAI`, `.GivenName`).
#[derive(Clone, Copy, Default, Debug)]
pub struct LootNpc<'a> {
    pub kind: i32,
    /// `info.npc.value`.
    pub value: f32,
    /// `info.npc.lifeMax`.
    pub life_max: i32,
    /// `info.npc.damage`.
    pub damage: i32,
    /// `info.npc.defense`.
    pub defense: i32,
    pub friendly: bool,
    /// `info.npc.boss` (`Conditions.LegacyHack_IsABoss`).
    pub is_boss: bool,
    pub spawned_from_statue: bool,
    /// `NPCID.Sets.DontDropDungeonKeysOrSouls[type]` (`ID/NPCID.cs:4440`).
    pub dont_drop_keys: bool,
    /// The Twin's other half is absent (`Conditions.MissingTwin`).
    pub twin_missing: bool,
    /// The other Mechdusa parts are absent (`Conditions.MechdusaKill`).
    pub mechdusa_parts_cleared: bool,
    /// `info.npc.HasPlayerTarget` (the yoyo gates).
    pub has_player_target: bool,
    /// `info.npc.ai` — `ai[1]` carries the slime body's item / the statue
    /// mimic's style (`SlimeBodyItemDropRule.cs:19-22`,
    /// `StatueMimicItemDropRule.cs:14-20`), `ai[3]` the RedHat Skeletron
    /// state (`NPC.cs:66671`).
    pub ai: [f32; 4],
    /// `info.npc.localAI` — RedHat Skeletron's types 36/32 read
    /// `localAI[3]` (`NPC.cs:66673-66675`).
    pub local_ai: [f32; 4],
    /// `info.npc.GivenName` (`NPC.cs:6755`) — `Some` only while
    /// `HasGivenName` (`NPC.cs:6741`, `_givenName.Length != 0`; the caller
    /// maps the empty string to `None`). `NamedNPC`'s comparison reads it.
    pub given_name: Option<&'a str>,
}

/// One resolved drop — the arguments of `CommonCode.DropItemFromNPC`.
/// `resets_money` mirrors `DropItemLocalPerClientAndSetNPCMoneyTo0`'s
/// `npc.value = 0f` side effect (boss bags); the caller applies it.
/// `instanced` + `interaction_required` mirror its
/// `DropItemLocalPerClientAndSetNPCMoneyTo0` spawn
/// (`CommonCode.cs:25-33`): `Item.NewItem(..., noBroadcast: true, -1)` +
/// `MakeInstanced((Player p) => npc.playerInteraction[p.whoAmI] ||
/// !interactionRequired)` on the client; `MakeInstanced` is a no-op at
/// `Main.netMode != 2` (`WorldItem.cs:330-335`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropRequest {
    pub item: i32,
    pub stack: i32,
    pub scattered: bool,
    pub resets_money: bool,
    /// `Some(slot)` — the `Main.netMode == 2` arm of
    /// `CommonCode.DropItemForEachInteractingPlayerOnThePlayer`
    /// (`CommonCode.cs:48`): `Item.NewItem(..., player.Center, ...)` spawns at
    /// that `Main.player[slot]`'s centre instead of the NPC rect centre.
    pub player_slot: Option<u8>,
    /// The drop goes through `CommonCode.DropItemLocalPerClientAndSetNPCMoneyTo0`
    /// (`CommonCode.cs:25-33`) — `noBroadcast` spawn + `MakeInstanced`
    /// (host sends a `90 SpawnInstancedItem` per allowed player,
    /// `WorldItem.cs:330-345`).
    pub instanced: bool,
    /// `MakeInstanced`'s `interactionRequired` argument (`CommonCode.cs:25`,
    /// default `true`): only players whose `npc.playerInteraction[p.whoAmI]`
    /// is set receive the instanced drop when true.
    pub interaction_required: bool,
}

fn drop_request(item: i32, stack: i32, scattered: bool) -> DropRequest {
    DropRequest {
        item,
        stack,
        scattered,
        resets_money: false,
        player_slot: None,
        instanced: false,
        interaction_required: false,
    }
}

/// The `CommonCode.DropItemFromNPC` emit sink. C# calls `Item.NewItem`
/// (seasonal remap, prefix, velocity draws) INLINE at the moment a rule
/// resolves (`ItemDropResolver.cs:14-36`), so a caller that must keep the
/// `UpdateNPCs` stream order passes an emitting sink: `push` runs the drop
/// spawn right then, before the resolver rolls the next rule/chain (or the
/// next `DropOneByOne` chunk / coin tier). `Vec<DropRequest>` collects the
/// requests for tests and report-only callers.
pub trait DropSink {
    fn push(&mut self, req: DropRequest, rng: &mut dyn DropRng);
}

impl DropSink for Vec<DropRequest> {
    fn push(&mut self, req: DropRequest, _rng: &mut dyn DropRng) {
        Vec::push(self, req);
    }
}

/// The closure sink: `EmitSink(|req, rng| ...)` emits the drop inline. The
/// engine hands back the same stream as `rng` so the sink's `Item.NewItem`
/// draws interleave with the rule rolls exactly like C#'s `Main.rand`.
pub struct EmitSink<F: FnMut(DropRequest, &mut dyn DropRng)>(pub F);

impl<F: FnMut(DropRequest, &mut dyn DropRng)> DropSink for EmitSink<F> {
    fn push(&mut self, req: DropRequest, rng: &mut dyn DropRng) {
        (self.0)(req, rng);
    }
}

/// `ItemDropAttemptResult` + `ItemDropAttemptResultState`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropResultState {
    DidNotRunCode,
    Success,
    FailedRandomRoll,
    DoesntFillConditions,
}

#[derive(Clone, Copy, Debug)]
pub struct DropAttemptResult {
    pub state: DropResultState,
}

/// `IItemDropRuleCondition.CanDrop` (`Conditions.cs`). `CanShowItemDropInUI`
/// is bestiary-side and stays out until M4-BEST-1.
pub trait DropCondition: Send + Sync {
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool;
    /// The condition's report tag (`DropRateInfoChainFeed.AddCondition`):
    /// carried into `DropRateInfo.conditions` by the `ReportDroprates`
    /// overrides (`DropBasedOn*`, `ItemDropWithConditionRule`,
    /// `LeadingConditionRule`, `MechBossSpawnersDropRule`). `None` for a
    /// condition outside the `Cond` vocabulary (no report tag yet).
    fn report_tag(&self) -> Option<Cond> {
        None
    }
}

/// `IItemDropRuleChainAttempt` (`Chains.cs`): the three chain kinds keyed by
/// the parent result.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChainKind {
    /// `TryIfFailedRandomRoll`.
    OnFailedRoll,
    /// `TryIfSucceeded`.
    OnSuccess,
    /// `TryIfDoesntFillConditions`.
    OnDoesntFillConditions,
}

impl ChainKind {
    /// `CanChainIntoRule`.
    pub fn can_chain_into(self, parent: &DropAttemptResult) -> bool {
        match self {
            ChainKind::OnFailedRoll => parent.state == DropResultState::FailedRandomRoll,
            ChainKind::OnSuccess => parent.state == DropResultState::Success,
            ChainKind::OnDoesntFillConditions => {
                parent.state == DropResultState::DoesntFillConditions
            }
        }
    }
}

pub struct ChainRule {
    pub kind: ChainKind,
    pub rule: Box<dyn ItemDropRule>,
    /// `TryIfFailedRandomRoll.hideLootReport` / `TryIfSucceeded.hideLootReport`
    /// / `TryIfDoesntFillConditions.hideLootReport` (`Chains.cs:9,35,61`):
    /// when true the chain is skipped in `ReportDroprates` (`:26,52,78`).
    pub hide_loot_report: bool,
}

/// The downcast hook the chain sugar needs to reach a concrete rule's
/// `chains` vec (the C# mutates `ChainedRules` through the interface; Rust
/// walks one concrete level).
#[doc(hidden)]
pub trait AsChains {
    fn chains_mut(&mut self) -> &mut Vec<ChainRule>;
}

/// `DropRateInfo` (`DropRateInfo.cs`): one reported drop row — the
/// bestiary's "Drops:" entries (the item, the stack range, the rate and the
/// rule/chain conditions).
#[derive(Clone, Debug, PartialEq)]
pub struct DropRateInfo {
    pub item_id: i32,
    pub stack_min: i32,
    pub stack_max: i32,
    /// The drop chance as a fraction (1 = always).
    pub drop_rate: f32,
    /// `DropRateInfo.conditions` (`DropRateInfo.cs:15,24-27`): the feed's
    /// condition list copied at row construction (empty = C# `null`).
    pub conditions: Vec<Cond>,
}

/// `DropRateInfoChainFeed` (`DropRateInfoChainFeed.cs`): the parent's rate
/// and condition list carried into a rule's report — `With` multiplies the
/// rate and copies the list (`:26-34`), `AddCondition` appends (`:11-18`).
#[derive(Clone, Debug, Default)]
pub struct DropRateInfoChainFeed {
    pub parent_droprate_chance: f32,
    /// `DropRateInfoChainFeed.conditions` (`:9`, null/empty initially).
    pub conditions: Vec<Cond>,
}

impl DropRateInfoChainFeed {
    pub fn new(chance: f32) -> Self {
        Self {
            parent_droprate_chance: chance,
            conditions: Vec::new(),
        }
    }

    /// `DropRateInfoChainFeed.AddCondition` (`:11-18`).
    pub fn add_condition(&mut self, condition: Cond) {
        self.conditions.push(condition);
    }

    /// `DropRateInfoChainFeed.With` (`:26-34`).
    pub fn with(&self, multiplier: f32) -> Self {
        Self {
            parent_droprate_chance: self.parent_droprate_chance * multiplier,
            conditions: self.conditions.clone(),
        }
    }
}

/// `Chains.ReportDroprates` (`Chains.cs:24-30`, `:50-56`, `:76-82`): the
/// chain attempt's own scaling — `TryIfFailedRandomRoll` reports its rule
/// with the feed scaled by `1 - the parent's own rate`; `TryIfSucceeded` and
/// `TryIfDoesntFillConditions` scale by the parent's rate itself. A chain with
/// `hide_loot_report` true reports nothing (`if (!hideLootReport)` in all
/// three attempts, `Chains.cs:26,52,78`).
fn report_chained_rules(
    chains: &[ChainRule],
    personal_drop_rate: f32,
    drops: &mut Vec<DropRateInfo>,
    feed: &DropRateInfoChainFeed,
) {
    for chain in chains {
        if chain.hide_loot_report {
            continue;
        }
        let scale = match chain.kind {
            ChainKind::OnFailedRoll => 1.0 - personal_drop_rate,
            ChainKind::OnSuccess | ChainKind::OnDoesntFillConditions => personal_drop_rate,
        };
        chain.rule.report_droprates(drops, &feed.with(scale));
    }
}

/// `IItemDropRule` (`IItemDropRule.cs`). `INestedItemDropRule` rules
/// (`DropBasedOnExpertMode`, `DropBasedOnMasterMode`, `DropBasedOnExtraGel`)
/// override [`ItemDropRule::try_nested`] to route a sub-rule through the
/// resolver themselves; the resolver treats a `Some` result as the rule
/// outcome instead of `try_dropping_item`.
pub trait ItemDropRule: AsChains + Send + Sync {
    fn chained_rules(&self) -> &[ChainRule];
    /// `IItemDropRule.ReportDroprates` (`IItemDropRule.cs`): the drop rows
    /// the bestiary prints. The default reports nothing (a rule with no
    /// display data — the C#'s `DropNothing` and the not-yet-ported rule
    /// classes).
    fn report_droprates(&self, _drops: &mut Vec<DropRateInfo>, _feed: &DropRateInfoChainFeed) {}
    fn can_drop(&self, _info: &mut DropAttemptInfo) -> bool {
        true
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult;
    fn try_nested(
        &self,
        _info: &mut DropAttemptInfo,
        _out: &mut dyn DropSink,
    ) -> Option<DropAttemptResult> {
        None
    }
}

/// `ItemDropResolver.ResolveRule` (`ItemDropResolver.cs:23-42`).
pub fn resolve_rule(
    rule: &dyn ItemDropRule,
    info: &mut DropAttemptInfo,
    out: &mut dyn DropSink,
) -> DropAttemptResult {
    if !rule.can_drop(info) {
        let result = DropAttemptResult {
            state: DropResultState::DoesntFillConditions,
        };
        resolve_chains(rule.chained_rules(), info, &result, out);
        return result;
    }
    let result = rule
        .try_nested(info, out)
        .unwrap_or_else(|| rule.try_dropping_item(info, out));
    resolve_chains(rule.chained_rules(), info, &result, out);
    result
}

/// `ItemDropResolver.ResolveRuleChains` (`:47-62`).
fn resolve_chains(
    chains: &[ChainRule],
    info: &mut DropAttemptInfo,
    parent: &DropAttemptResult,
    out: &mut dyn DropSink,
) {
    for chain in chains {
        if chain.kind.can_chain_into(parent) {
            resolve_rule(chain.rule.as_ref(), info, out);
        }
    }
}

/// `ItemDropDatabase`: the per-net-id rule lists
/// (`RegisterToNPC` / `RegisterToMultipleNPCs` / `RemoveFromMultipleNPCs`).
#[derive(Default)]
pub struct ItemDropDatabase {
    /// `ItemDropDatabase._globalEntries` — applied to EVERY npc before the
    /// per-net-id entries (`GetRulesForNPCID`, `ItemDropDatabase.cs:41-52`).
    globals: Vec<Box<dyn ItemDropRule>>,
    /// One shared `Arc` per registered entry: `RegisterToMultipleNPCs`
    /// (`ItemDropDatabase.cs:83-90`) registers the SAME object under every
    /// id, so `RemoveFromMultipleNPCs` removes it from all of them by
    /// reference (`:110-138`).
    rules: std::collections::BTreeMap<i32, Vec<std::sync::Arc<dyn ItemDropRule>>>,
}

#[allow(dead_code)]
fn _db_key_type_check(
    db: &ItemDropDatabase,
    net_id: i32,
) -> &[std::sync::Arc<dyn ItemDropRule>] {
    db.rules.get(&net_id).map(|v| v.as_slice()).unwrap_or(&[])
}

impl ItemDropDatabase {
    pub fn new() -> Self {
        Self::default()
    }

    /// `RegisterToNPC` (`ItemDropDatabase.cs:61-72`).
    ///
    /// The C# expands a positive `type` to every negative net id in
    /// `_npcNetIdsByType`; this port has no runtime type→family map — the
    /// family expansion is the table generator's job (`tools/gen_loot.py`
    /// via `NPCID.NetIdMap`, and the hand-written slime slice lists the
    /// negative ids explicitly), so this container stores exactly the
    /// `net_id` it is given.
    pub fn register_to_npc(&mut self, net_id: i32, rule: Box<dyn ItemDropRule>) {
        self.rules
            .entry(net_id)
            .or_default()
            .push(std::sync::Arc::from(rule));
    }

    /// `RegisterToMultipleNPCs` (`ItemDropDatabase.cs:83-90`): creates ONE
    /// entry (`make_rule` runs once) and registers that same object under
    /// every id, returning its handle like the C# returns `entry`.
    pub fn register_to_multiple(
        &mut self,
        net_ids: &[i32],
        make_rule: &dyn Fn() -> Box<dyn ItemDropRule>,
    ) -> std::sync::Arc<dyn ItemDropRule> {
        let entry: std::sync::Arc<dyn ItemDropRule> = std::sync::Arc::from(make_rule());
        for id in net_ids {
            self.rules
                .entry(*id)
                .or_default()
                .push(std::sync::Arc::clone(&entry));
        }
        entry
    }

    /// `RemoveFromMultipleNPCs` (`ItemDropDatabase.cs:131-138`, `:110-116`):
    /// removes the EXACT registered `entry` (the C# `List.Remove(entry)`
    /// reference match) wherever it sits in each id's list — because
    /// `register_to_multiple` shares one `Arc`, the same handle is removed
    /// from EVERY listed id, not just one.
    pub fn remove_from_multiple(&mut self, net_ids: &[i32], entry: &dyn ItemDropRule) {
        let wanted: *const dyn ItemDropRule = entry;
        for id in net_ids {
            if let Some(list) = self.rules.get_mut(id) {
                if let Some(pos) = list
                    .iter()
                    .position(|rule| std::ptr::eq(std::sync::Arc::as_ptr(rule), wanted))
                {
                    list.remove(pos);
                }
            }
        }
    }

    /// `GetRulesForNPCID`.
    /// `ItemDropDatabase.RegisterToGlobal` (`ItemDropDatabase.cs:55-59`).
    pub fn register_global(&mut self, rule: Box<dyn ItemDropRule>) {
        self.globals.push(rule);
    }

    /// `BestiaryDatabase.ExtractDropsForNPC` (`BestiaryDatabase.cs:70-88`):
    /// the NPC's rules report their drop rows with a fresh feed (the rate
    /// 1.0).
    pub fn report_droprates(&self, net_id: i32) -> Vec<DropRateInfo> {
        let mut drops = Vec::new();
        let feed = DropRateInfoChainFeed::new(1.0);
        for rule in self.rules_for_npc(net_id) {
            rule.report_droprates(&mut drops, &feed);
        }
        drops
    }

    pub fn rules_for_npc(
        &self,
        net_id: i32,
    ) -> &[std::sync::Arc<dyn ItemDropRule>] {
        self.rules.get(&net_id).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

/// `ItemDropResolver.TryDropping` (`:14-21`).
pub fn try_dropping(
    db: &ItemDropDatabase,
    net_id: i32,
    info: &mut DropAttemptInfo,
    out: &mut dyn DropSink,
) {
    // `GetRulesForNPCID(includeGlobalDrops = true)`: the globals first.
    for rule in &db.globals {
        resolve_rule(rule.as_ref(), info, out);
    }
    for rule in db.rules_for_npc(net_id) {
        resolve_rule(rule.as_ref(), info, out);
    }
}

// --- Luck (`GameContent/Luck.cs`) -------------------------------------------

/// `Luck.RollLuck` (`Luck.cs:5-14`): positive luck shrinks the roll range
/// (better odds), negative luck widens it; both consume the stream only when
/// the gate float passes.
pub fn roll_luck(rng: &mut dyn DropRng, luck: f32, range: i32) -> i32 {
    if luck > 0.0 && rng.next_float() < luck {
        let shrunk = rng.next_range(range / 2, range);
        return rng.next_range(0, shrunk);
    }
    if luck < 0.0 && rng.next_float() < 0.0 - luck {
        let widened = rng.next_range(range, range * 2);
        return rng.next_range(0, widened);
    }
    rng.next_range(0, range)
}

/// `Luck.RollBadLuck` (`Luck.cs:16-26`).
pub fn roll_bad_luck(rng: &mut dyn DropRng, luck: f32, range: i32) -> i32 {
    if luck > 0.0 && rng.next_float() < luck {
        let widened = rng.next_range(range, range * 2);
        return rng.next_range(0, widened);
    }
    if luck < 0.0 && rng.next_float() < 0.0 - luck {
        let shrunk = rng.next_range(range / 2, range);
        return rng.next_range(0, shrunk);
    }
    rng.next_range(0, range)
}

/// `Luck.RollOnlyBadLuck` (`Luck.cs:28-36`).
pub fn roll_only_bad_luck(rng: &mut dyn DropRng, luck: f32, range: i32) -> i32 {
    if luck < 0.0 && rng.next_float() < 0.0 - luck {
        let shrunk = rng.next_range(range / 2, range);
        return rng.next_range(0, shrunk);
    }
    rng.next_range(0, range)
}

/// `Luck.RollBadLuckExtreme` (`Luck.cs:38-48`).
pub fn roll_bad_luck_extreme(rng: &mut dyn DropRng, luck: f32, range: i32) -> i32 {
    if luck > 0.0 && rng.next_float() < luck {
        return rng.next_range(0, range * 10);
    }
    if luck < 0.0 && rng.next_float() < 0.0 - luck {
        return rng.next_range(0, range / 10);
    }
    rng.next_range(0, range)
}

/// `Luck.RollOnlyBadLuckExtreme` (`Luck.cs:50-58`).
pub fn roll_only_bad_luck_extreme(rng: &mut dyn DropRng, luck: f32, range: i32) -> i32 {
    if luck < 0.0 && rng.next_float() < 0.0 - luck {
        return rng.next_range(0, range / 10);
    }
    -1
}

// --- Money (`NPC.NPCLoot_DropMoney`, `NPC.cs:80591-80722`) -------------------

/// `NPCID.Sets.StatueSpawnedDropRarity` (`ID/NPCID.cs:4799`): the custom
/// float set, default -1f (no rarity gate). `NPCLoot`'s statue arm
/// (`NPC.cs:79803-79806`) reads it by TYPE.
pub fn statue_spawned_drop_rarity(kind: i32) -> f32 {
    match kind {
        480 | 82 | 86 | 48 | 490 | 489 | 170 | 180 | 171 | 24 | 481 | 42 | 6 | 2 => 0.05,
        167 => 0.25,
        73 => 0.01,
        49 | 3 | 58 | 21 | 65 | 449 | 482 | 103 | 64 | 63 => 0.2,
        85 => 0.0,
        _ => -1.0,
    }
}

/// `NPCID.Sets.NoEarlymodeLootWhenSpawnedFromStatue` (`ID/NPCID.cs:4801`):
/// the six statue kinds whose pre-hardmode kills drop NOTHING.
pub fn no_earlymode_loot_when_spawned_from_statue(kind: i32) -> bool {
    matches!(kind, 480 | 82 | 86 | 170 | 180 | 171)
}

/// `NPCLoot`'s statue loot gate (`NPC.cs:79803-79806`): a statue-spawned
/// kill refuses when (a) its kind is in `NoEarlymodeLootWhenSpawnedFromStatue`
/// and the world is pre-hardmode, or (b) its rarity row is not -1 and the
/// `Main.rand.NextFloat()` draw misses the rarity OR nobody interacted.
/// The float draw happens ONLY inside the rarity arm (the `||` chain
/// short-circuits: a non-statue kill and the early-mode refusal draw
/// nothing). `any_interactions` is `NPC.AnyInteractions` (`:79676-79696`).
pub fn statue_loot_refused(
    rng: &mut dyn DropRng,
    spawned_from_statue: bool,
    kind: i32,
    hard_mode: bool,
    any_interactions: bool,
) -> bool {
    if spawned_from_statue && no_earlymode_loot_when_spawned_from_statue(kind) && !hard_mode {
        return true;
    }
    if spawned_from_statue {
        let rarity = statue_spawned_drop_rarity(kind);
        if rarity != -1.0 && (rng.next_float() >= rarity || !any_interactions) {
            return true;
        }
    }
    false
}

/// `NPC.NPCLoot_DropMoney` (`NPC.cs:80591-80722`): the value rolls (midas,
/// the ±20-75 % spread, the six bonus chains, the blood-moon bump, the luck
/// double-roll keeping the best/worst) then the platinum(74)/gold(73)/
/// silver(72)/copper(71) split with the >50-count shrink rolls. `extra_value`
/// is `NPC.extraValue` (0 for every ported kind). Coin ids are the C#
/// literals; the stack is copper value.
pub fn drop_money(
    rng: &mut dyn DropRng,
    value: f32,
    luck: f32,
    midas: bool,
    blood_moon: bool,
    extra_value: f32,
    out: &mut dyn DropSink,
) {
    let mut num = 0f32;
    // The luck double-roll: `NextFloat() < |luck|` rolls twice; positive luck
    // keeps the best roll, negative the worst (`NPC.cs:80596-80599`).
    let rolls = if rng.next_float() < luck.abs() { 2 } else { 1 };
    for i in 0..rolls {
        let mut roll = value;
        if midas {
            // `Midas`: `* (1 + Next(30, 51) * 0.01f)` (`NPC.cs:80603-80606`).
            roll *= 1.0 + rng.next_range(30, 51) as f32 * 0.01;
        }
        roll *= 1.0 + rng.next_range(-20, 76) as f32 * 0.01;
        // The bonus chains: 1/2:+5-10 %, 1/4:+10-20 %, 1/8:+15-30 %,
        // 1/16:+20-40 %, 1/32:+25-50 %, 1/64:+50-100 % (`NPC.cs:80608-80631`).
        if rng.next_range(0, 2) == 0 {
            roll *= 1.0 + rng.next_range(5, 11) as f32 * 0.01;
        }
        if rng.next_range(0, 4) == 0 {
            roll *= 1.0 + rng.next_range(10, 21) as f32 * 0.01;
        }
        if rng.next_range(0, 8) == 0 {
            roll *= 1.0 + rng.next_range(15, 31) as f32 * 0.01;
        }
        if rng.next_range(0, 16) == 0 {
            roll *= 1.0 + rng.next_range(20, 41) as f32 * 0.01;
        }
        if rng.next_range(0, 32) == 0 {
            roll *= 1.0 + rng.next_range(25, 51) as f32 * 0.01;
        }
        if rng.next_range(0, 64) == 0 {
            roll *= 1.0 + rng.next_range(50, 101) as f32 * 0.01;
        }
        if blood_moon {
            roll *= 1.0 + rng.next_range(0, 101) as f32 * 0.01;
        }
        // The first roll is the floor; later rolls win by best/worst luck
        // (`NPC.cs:80636-80650`).
        if i == 0 {
            num = roll;
        } else if luck < 0.0 {
            if roll < num {
                num = roll;
            }
        } else if roll > num {
            num = roll;
        }
    }
    num += extra_value;

    // The coin split (`NPC.cs:80653-80721`). Every tier shrink-rolls a >50 count
    // down (`Next(5) == 0` then `Next(3) + 1`, twice; copper's second roll is
    // `Next(4) + 1`) and the copper remainder clamps to >= 1. The loop guard
    // truncates (`while ((int)num > 0)`), so a sub-1 remainder exits instead
    // of minting bonus coins.
    while num as i32 > 0 {
        if num > 1_000_000.0 {
            let mut count = (num / 1_000_000.0) as i32;
            if count > 50 && rng.next_range(0, 5) == 0 {
                count /= rng.next_range(0, 3) + 1;
            }
            if rng.next_range(0, 5) == 0 {
                count /= rng.next_range(0, 3) + 1;
            }
            let mut stack = count;
            while stack > 999 {
                stack -= 999;
                out.push(drop_request(74, 999, false), &mut *rng);
            }
            num -= (1_000_000 * count) as f32;
            out.push(drop_request(74, stack, false), &mut *rng);
        } else if num > 10_000.0 {
            let mut count = (num / 10_000.0) as i32;
            if count > 50 && rng.next_range(0, 5) == 0 {
                count /= rng.next_range(0, 3) + 1;
            }
            if rng.next_range(0, 5) == 0 {
                count /= rng.next_range(0, 3) + 1;
            }
            num -= (10_000 * count) as f32;
            out.push(drop_request(73, count, false), &mut *rng);
        } else if num > 100.0 {
            let mut count = (num / 100.0) as i32;
            if count > 50 && rng.next_range(0, 5) == 0 {
                count /= rng.next_range(0, 3) + 1;
            }
            if rng.next_range(0, 5) == 0 {
                count /= rng.next_range(0, 3) + 1;
            }
            num -= (100 * count) as f32;
            out.push(drop_request(72, count, false), &mut *rng);
        } else {
            let mut count = num as i32;
            if count > 50 && rng.next_range(0, 5) == 0 {
                count /= rng.next_range(0, 3) + 1;
            }
            if rng.next_range(0, 5) == 0 {
                count /= rng.next_range(0, 4) + 1;
            }
            if count < 1 {
                count = 1;
            }
            num -= count as f32;
            out.push(drop_request(71, count, false), &mut *rng);
        }
    }
}

// --- Rules -------------------------------------------------------------------

macro_rules! impl_chains {
    ($t:ty) => {
        impl AsChains for $t {
            fn chains_mut(&mut self) -> &mut Vec<ChainRule> {
                &mut self.chains
            }
        }
    };
}

/// `DropNothing` (`ItemDropRule.cs:75-78`).
pub struct DropNothing {
    chains: Vec<ChainRule>,
}

impl DropNothing {
    pub fn new() -> Box<Self> {
        Box::new(Self { chains: Vec::new() })
    }
}

impl ItemDropRule for DropNothing {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    /// `DropNothing.CanDrop` (`DropNothing.cs:14-17`): never.
    fn can_drop(&self, _info: &mut DropAttemptInfo) -> bool {
        false
    }
    fn try_dropping_item(
        &self,
        _info: &mut DropAttemptInfo,
        _out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // `DropNothing.TryDroppingItem` (`DropNothing.cs:19-25`) reports
        // `DoesntFillConditions`, not `FailedRandomRoll` (the resolver reaches
        // this state directly via the `can_drop` override too).
        DropAttemptResult {
            state: DropResultState::DoesntFillConditions,
        }
    }
    /// `DropNothing.ReportDroprates` (`DropNothing.cs:27-30`): the chains
    /// report at rate 1.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        report_chained_rules(self.chained_rules(), 1.0, drops, feed);
    }
}
impl_chains!(DropNothing);

/// `CommonDrop` (`CommonDrop.cs`): `RollLuck(chanceDenominator) <
/// chanceNumerator` gates `min..=max` of one item id.
pub struct CommonDrop {
    pub item: i32,
    pub chance_denominator: i32,
    pub amount_min: i32,
    pub amount_max: i32,
    pub chance_numerator: i32,
    /// `CommonDropNotScalingWithLuck` flips this off
    /// (`ItemDropRule.NotScalingWithLuck`, `ItemDropRule.cs:50-52`).
    pub uses_luck: bool,
    /// `CommonDropScalingWithOnlyBadLuck` keeps only the bad-luck side
    /// (`ItemDropRule.ScalingWithOnlyBadLuck`, `:45-48`).
    pub bad_luck_only: bool,
    chains: Vec<ChainRule>,
}

impl CommonDrop {
    /// The `Common` factory (`ItemDropRule.cs:5-8`).
    pub fn new(item: i32, chance_denominator: i32, min: i32, max: i32) -> Box<Self> {
        Box::new(Self {
            item,
            chance_denominator,
            amount_min: min,
            amount_max: max,
            chance_numerator: 1,
            uses_luck: true,
            bad_luck_only: false,
            chains: Vec::new(),
        })
    }

    pub fn with_numerator(
        item: i32,
        chance_denominator: i32,
        min: i32,
        max: i32,
        chance_numerator: i32,
    ) -> Box<Self> {
        Box::new(Self {
            item,
            chance_denominator,
            amount_min: min,
            amount_max: max,
            chance_numerator,
            uses_luck: true,
            bad_luck_only: false,
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for CommonDrop {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // `CommonDrop.TryDroppingItem`: the stack range is inclusive of the
        // maximum (`Next(min, max + 1)`). The luck variants swap the scaled
        // luck for 0 (NotScalingWithLuck) or for its bad side only
        // (ScalingWithOnlyBadLuck, `CommonDropScalingWithOnlyBadLuck.cs:17`,
        // which calls `RollOnlyBadLuck`, not `RollLuck`).
        let roll = if !self.uses_luck {
            info.rng.next_range(0, self.chance_denominator)
        } else if self.bad_luck_only {
            roll_only_bad_luck(info.rng, info.luck, self.chance_denominator)
        } else {
            roll_luck(info.rng, info.luck, self.chance_denominator)
        };
        if roll < self.chance_numerator {
            let stack = info.rng.next_range(self.amount_min, self.amount_max + 1);
            out.push(drop_request(self.item, stack, false), &mut *info.rng);
            DropAttemptResult {
                state: DropResultState::Success,
            }
        } else {
            DropAttemptResult {
                state: DropResultState::FailedRandomRoll,
            }
        }
    }

    /// `CommonDrop.ReportDroprates` (`CommonDrop.cs:50-56`): the rate
    /// `(numerator / denominator) * the parent's rate`, the row's item and
    /// stack range, then the chained rules with the rule's own rate.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let num = self.chance_numerator as f32 / self.chance_denominator as f32;
        drops.push(DropRateInfo {
            item_id: self.item,
            stack_min: self.amount_min,
            stack_max: self.amount_max,
            drop_rate: num * feed.parent_droprate_chance,
            conditions: feed.conditions.clone(),
        });
        report_chained_rules(self.chained_rules(), num, drops, feed);
    }
}
impl_chains!(CommonDrop);

/// `CommonDropWithRerolls` (`CommonDropWithRerolls.cs`): `rerolls + 1` gate
/// rolls, one stack on any hit.
pub struct CommonDropWithRerolls {
    pub item: i32,
    pub chance_denominator: i32,
    pub amount_min: i32,
    pub amount_max: i32,
    pub rerolls: i32,
    chains: Vec<ChainRule>,
}

impl CommonDropWithRerolls {
    /// The `WithRerolls` factory (`ItemDropRule.cs:35-38`).
    pub fn new(item: i32, rerolls: i32, chance_denominator: i32, min: i32, max: i32) -> Box<Self> {
        Box::new(Self {
            item,
            chance_denominator,
            amount_min: min,
            amount_max: max,
            rerolls,
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for CommonDropWithRerolls {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        let times = self.rerolls + 1;
        let mut flag = false;
        for _ in 0..times {
            flag = flag || roll_luck(info.rng, info.luck, self.chance_denominator) < 1;
        }
        if flag {
            let stack = info.rng.next_range(self.amount_min, self.amount_max + 1);
            out.push(drop_request(self.item, stack, false), &mut *info.rng);
            DropAttemptResult {
                state: DropResultState::Success,
            }
        } else {
            DropAttemptResult {
                state: DropResultState::FailedRandomRoll,
            }
        }
    }

    /// `CommonDropWithRerolls.ReportDroprates` (`CommonDropWithRerolls.cs:38-44`):
    /// the chance of at least one success across `timesToRoll = rerolls + 1`
    /// rolls — `1 - (1 - numerator/denominator)^(rerolls + 1)`.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        // The port's `CommonDropWithRerolls` carries no numerator (the C#'s
        // derived rule has `chanceNumerator = 1`).
        let num = 1.0 - 1.0 / self.chance_denominator as f32;
        let mut num2 = 1.0f32;
        for _ in 0..(self.rerolls + 1) {
            num2 *= num;
        }
        let num3 = 1.0 - num2;
        drops.push(DropRateInfo {
            item_id: self.item,
            stack_min: self.amount_min,
            stack_max: self.amount_max,
            drop_rate: num3 * feed.parent_droprate_chance,
            conditions: feed.conditions.clone(),
        });
        report_chained_rules(self.chained_rules(), num3, drops, feed);
    }
}
impl_chains!(CommonDropWithRerolls);

/// `OneFromOptionsDropRule` (`OneFromOptionsDropRule.cs`): the gate picks one
/// option uniformly.
pub struct OneFromOptionsDrop {
    pub options: Vec<i32>,
    pub chance_denominator: i32,
    pub chance_numerator: i32,
    /// `OneFromOptionsNotScaledWithLuckDropRule` flips this off
    /// (`ItemDropRule.OneFromOptionsNotScalingWithLuck`).
    pub uses_luck: bool,
    chains: Vec<ChainRule>,
}

impl OneFromOptionsDrop {
    /// The `OneFromOptions` factory (`ItemDropRule.cs:65-68`).
    pub fn new(chance_denominator: i32, options: &[i32]) -> Box<Self> {
        Box::new(Self {
            options: options.to_vec(),
            chance_denominator,
            chance_numerator: 1,
            uses_luck: true,
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for OneFromOptionsDrop {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // `OneFromOptionsNotScaledWithLuckDropRule.cs:30` draws a plain
        // `Next(chanceDenominator)` — no luck float, no scaled range.
        let roll = if self.uses_luck {
            roll_luck(info.rng, info.luck, self.chance_denominator)
        } else {
            info.rng.next_range(0, self.chance_denominator)
        };
        if roll < self.chance_numerator {
            let pick = info.rng.next_range(0, self.options.len() as i32);
            if let Some(item) = self.options.get(pick as usize) {
                out.push(drop_request(*item, 1, false), &mut *info.rng);
            }
            DropAttemptResult {
                state: DropResultState::Success,
            }
        } else {
            DropAttemptResult {
                state: DropResultState::FailedRandomRoll,
            }
        }
    }

    /// `OneFromOptionsDropRule.ReportDroprates` (`OneFromOptionsDropRule.cs:44-54`):
    /// every option gets a row with the shared rate
    /// `(1 / the option count) * the rule's own rate * the parent's rate`.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let num = self.chance_numerator as f32 / self.chance_denominator as f32;
        let num2 = num * feed.parent_droprate_chance;
        // C# `OneFromOptionsDropRule.cs:48`: `1f / (float)dropIds.Length * num2`
        // (reciprocal multiply, NOT `num2 / len` — f32 rounding differs).
        let drop_rate = (1.0f32 / self.options.len() as f32) * num2;
        for &item in &self.options {
            drops.push(DropRateInfo {
                item_id: item,
                stack_min: 1,
                stack_max: 1,
                drop_rate,
                conditions: feed.conditions.clone(),
            });
        }
        report_chained_rules(self.chained_rules(), num, drops, feed);
    }
}
impl_chains!(OneFromOptionsDrop);

/// `ItemDropWithConditionRule` (`ItemDropWithConditionRule.cs`): the condition
/// gates both `CanDrop` and the attempt (the `FailedRandomRoll` vs
/// `DoesntFillConditions` split drives the two chain kinds).
pub struct ItemDropWithCondition {
    pub condition: Box<dyn DropCondition>,
    pub item: i32,
    pub chance_denominator: i32,
    pub amount_min: i32,
    pub amount_max: i32,
    pub chance_numerator: i32,
    chains: Vec<ChainRule>,
}

impl ItemDropWithCondition {
    /// The `ByCondition` factory (`ItemDropRule.cs:40-43`).
    pub fn new(
        condition: Box<dyn DropCondition>,
        item: i32,
        chance_denominator: i32,
        min: i32,
        max: i32,
    ) -> Box<Self> {
        Box::new(Self {
            condition,
            item,
            chance_denominator,
            amount_min: min,
            amount_max: max,
            chance_numerator: 1,
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for ItemDropWithCondition {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        self.condition.can_drop(info)
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // `ItemDropWithConditionRule.TryDroppingItem` inherits
        // `CommonDrop.TryDroppingItem` (`CommonDrop.cs:34-48`) and does NOT
        // re-check the condition — the resolver already ran `CanDrop` once
        // (`ItemDropResolver.cs:25-35`). Re-checking here would roll the
        // condition's RNG twice (e.g. the moon trophy gates).
        if roll_luck(info.rng, info.luck, self.chance_denominator) < self.chance_numerator {
            let stack = info.rng.next_range(self.amount_min, self.amount_max + 1);
            out.push(drop_request(self.item, stack, false), &mut *info.rng);
            DropAttemptResult {
                state: DropResultState::Success,
            }
        } else {
            DropAttemptResult {
                state: DropResultState::FailedRandomRoll,
            }
        }
    }

    /// `ItemDropWithConditionRule.ReportDroprates`
    /// (`ItemDropWithConditionRule.cs:20-28`): `ratesInfo.With(1f)` +
    /// `AddCondition(condition)` feeds the row and the chains.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let mut rates = feed.with(1.0);
        if let Some(tag) = self.condition.report_tag() {
            rates.add_condition(tag);
        }
        let num = self.chance_numerator as f32 / self.chance_denominator as f32;
        drops.push(DropRateInfo {
            item_id: self.item,
            stack_min: self.amount_min,
            stack_max: self.amount_max,
            drop_rate: num * rates.parent_droprate_chance,
            conditions: rates.conditions.clone(),
        });
        report_chained_rules(self.chained_rules(), num, drops, &rates);
    }
}
impl_chains!(ItemDropWithCondition);

/// `DropBasedOnExpertMode` (`DropBasedOnExpertMode.cs`, an
/// `INestedItemDropRule`).
pub struct DropBasedOnExpertMode {
    pub normal: Box<dyn ItemDropRule>,
    pub expert: Box<dyn ItemDropRule>,
    chains: Vec<ChainRule>,
}

impl DropBasedOnExpertMode {
    pub fn new(normal: Box<dyn ItemDropRule>, expert: Box<dyn ItemDropRule>) -> Box<Self> {
        Box::new(Self {
            normal,
            expert,
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for DropBasedOnExpertMode {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn try_dropping_item(
        &self,
        _info: &mut DropAttemptInfo,
        _out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // The C# nested rules' plain `TryDroppingItem` reports DidNotRunCode —
        // the resolver only reaches them through `try_nested`.
        DropAttemptResult {
            state: DropResultState::DidNotRunCode,
        }
    }
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        if info.is_expert {
            self.expert.can_drop(info)
        } else {
            self.normal.can_drop(info)
        }
    }
    fn try_nested(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> Option<DropAttemptResult> {
        Some(if info.is_expert {
            resolve_rule(self.expert.as_ref(), info, out)
        } else {
            resolve_rule(self.normal.as_ref(), info, out)
        })
    }

    /// `DropBasedOnExpertMode.ReportDroprates`
    /// (`DropBasedOnExpertMode.cs:46-55`): the expert rule reports under
    /// `IsExpert`, the normal rule under `NotExpert` (both `With(1f)`).
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let mut expert_feed = feed.with(1.0);
        expert_feed.add_condition(Cond::IsExpert);
        self.expert.report_droprates(drops, &expert_feed);
        let mut normal_feed = feed.with(1.0);
        normal_feed.add_condition(Cond::NotExpert);
        self.normal.report_droprates(drops, &normal_feed);
        report_chained_rules(self.chained_rules(), 1.0, drops, feed);
    }
}
impl_chains!(DropBasedOnExpertMode);

/// `DropBasedOnMasterMode` (`DropBasedOnMasterMode.cs`) — the same nested
/// shape on `IsMasterMode`.
pub struct DropBasedOnMasterMode {
    pub normal: Box<dyn ItemDropRule>,
    pub master: Box<dyn ItemDropRule>,
    chains: Vec<ChainRule>,
}

impl DropBasedOnMasterMode {
    pub fn new(normal: Box<dyn ItemDropRule>, master: Box<dyn ItemDropRule>) -> Box<Self> {
        Box::new(Self {
            normal,
            master,
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for DropBasedOnMasterMode {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn try_dropping_item(
        &self,
        _info: &mut DropAttemptInfo,
        _out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // The C# nested rules' plain `TryDroppingItem` reports DidNotRunCode —
        // the resolver only reaches them through `try_nested`.
        DropAttemptResult {
            state: DropResultState::DidNotRunCode,
        }
    }
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        if info.is_master {
            self.master.can_drop(info)
        } else {
            self.normal.can_drop(info)
        }
    }
    fn try_nested(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> Option<DropAttemptResult> {
        Some(if info.is_master {
            resolve_rule(self.master.as_ref(), info, out)
        } else {
            resolve_rule(self.normal.as_ref(), info, out)
        })
    }

    /// `DropBasedOnMasterMode.ReportDroprates`
    /// (`DropBasedOnMasterMode.cs:46-55`): the master rule reports under
    /// `IsMasterMode`, the default rule under `NotMasterMode`.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let mut master_feed = feed.with(1.0);
        master_feed.add_condition(Cond::IsMasterMode);
        self.master.report_droprates(drops, &master_feed);
        let mut normal_feed = feed.with(1.0);
        normal_feed.add_condition(Cond::NotMasterMode);
        self.normal.report_droprates(drops, &normal_feed);
        report_chained_rules(self.chained_rules(), 1.0, drops, feed);
    }
}
impl_chains!(DropBasedOnMasterMode);

/// `DropBasedOnMasterAndExpertMode` (`DropBasedOnMasterAndExpertMode.cs`,
/// an `INestedItemDropRule`): master takes precedence over expert, then the
/// default rule. Replaces the earlier nested
/// `DropBasedOnMasterMode(DropBasedOnExpertMode(..))` emulation, whose extra
/// level called the leaf `CanDrop` 3x instead of the C# 2x (A10-0075).
pub struct DropBasedOnMasterAndExpertMode {
    pub normal: Box<dyn ItemDropRule>,
    pub expert: Box<dyn ItemDropRule>,
    pub master: Box<dyn ItemDropRule>,
    chains: Vec<ChainRule>,
}

impl DropBasedOnMasterAndExpertMode {
    pub fn new(
        normal: Box<dyn ItemDropRule>,
        expert: Box<dyn ItemDropRule>,
        master: Box<dyn ItemDropRule>,
    ) -> Box<Self> {
        Box::new(Self {
            normal,
            expert,
            master,
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for DropBasedOnMasterAndExpertMode {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn try_dropping_item(
        &self,
        _info: &mut DropAttemptInfo,
        _out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // `DropBasedOnMasterAndExpertMode.TryDroppingItem` (`:36-42`).
        DropAttemptResult {
            state: DropResultState::DidNotRunCode,
        }
    }
    /// `DropBasedOnMasterAndExpertMode.CanDrop` (`:23-34`).
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        if info.is_master {
            self.master.can_drop(info)
        } else if info.is_expert {
            self.expert.can_drop(info)
        } else {
            self.normal.can_drop(info)
        }
    }
    /// `DropBasedOnMasterAndExpertMode.TryDroppingItem(info, resolveAction)`
    /// (`:44-55`).
    fn try_nested(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> Option<DropAttemptResult> {
        Some(if info.is_master {
            resolve_rule(self.master.as_ref(), info, out)
        } else if info.is_expert {
            resolve_rule(self.expert.as_ref(), info, out)
        } else {
            resolve_rule(self.normal.as_ref(), info, out)
        })
    }

    /// `DropBasedOnMasterAndExpertMode.ReportDroprates` (`:57-71`): master
    /// under `IsMasterMode`, expert under `NotMasterMode` + `IsExpert`,
    /// default under `NotMasterMode` + `NotExpert` (all `With(1f)`).
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let mut master_feed = feed.with(1.0);
        master_feed.add_condition(Cond::IsMasterMode);
        self.master.report_droprates(drops, &master_feed);
        let mut expert_feed = feed.with(1.0);
        expert_feed.add_condition(Cond::NotMasterMode);
        expert_feed.add_condition(Cond::IsExpert);
        self.expert.report_droprates(drops, &expert_feed);
        let mut normal_feed = feed.with(1.0);
        normal_feed.add_condition(Cond::NotMasterMode);
        normal_feed.add_condition(Cond::NotExpert);
        self.normal.report_droprates(drops, &normal_feed);
        report_chained_rules(self.chained_rules(), 1.0, drops, feed);
    }
}
impl_chains!(DropBasedOnMasterAndExpertMode);

/// `DropLocalPerClientAndResetsNPCMoneyTo0` (`DropLocalPerClient...cs`): the
/// boss-bag drop whose `CommonCode` side effect zeroes `npc.value`
/// (`CommonCode.cs:29-39`).
pub struct DropLocalPerClientAndResetsMoney {
    pub item: i32,
    pub chance_denominator: i32,
    pub amount_min: i32,
    pub amount_max: i32,
    pub condition: Option<Box<dyn DropCondition>>,
    chains: Vec<ChainRule>,
}

impl DropLocalPerClientAndResetsMoney {
    /// The `BossBag` factory's inner rule (`ItemDropRule.cs:10-13`).
    pub fn new(item: i32, denom: i32, min: i32, max: i32) -> Box<Self> {
        Box::new(Self {
            item,
            chance_denominator: denom,
            amount_min: min,
            amount_max: max,
            condition: None,
            chains: Vec::new(),
        })
    }

    /// `BossBagByCondition`.
    pub fn with_condition(
        item: i32,
        denom: i32,
        min: i32,
        max: i32,
        condition: Box<dyn DropCondition>,
    ) -> Box<Self> {
        Box::new(Self {
            item,
            chance_denominator: denom,
            amount_min: min,
            amount_max: max,
            condition: Some(condition),
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for DropLocalPerClientAndResetsMoney {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        self.condition.as_ref().map_or(true, |c| c.can_drop(info))
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // `DropLocalPerClientAndResetsNPCMoneyTo0.TryDroppingItem`
        // (`DropLocalPerClient...cs:22-36`): the gate is the PLAIN
        // `info.rng.Next(chanceDenominator)` — NOT `RollLuck`. The C#
        // class overrides the base `CommonDrop`'s luck roll away; the
        // bag always drops in expert (denominator 1) and its stream
        // consumption must not depend on the killer's luck.
        if info.rng.next_range(0, self.chance_denominator) < 1 {
            let stack = info.rng.next_range(self.amount_min, self.amount_max + 1);
            // C1088 / `CommonCode.cs:25-33`: `DropItemLocalPerClientAndSetNPCMoneyTo0`
            // ignores an out-of-range item id and does not zero `npc.value`
            // (the gate and stack draws above still happen in C#).
            if self.item <= 0 || self.item >= ITEM_COUNT {
                return DropAttemptResult {
                    state: DropResultState::Success,
                };
            }
            out.push(
                DropRequest {
                    item: self.item,
                    stack,
                    scattered: false,
                    resets_money: true,
                    player_slot: None,
                    // `CommonCode.DropItemLocalPerClientAndSetNPCMoneyTo0`
                    // (`CommonCode.cs:25-33`): `noBroadcast: true` + the
                    // default `interactionRequired: true` `MakeInstanced`.
                    instanced: true,
                    interaction_required: true,
                },
                &mut *info.rng,
            );
            DropAttemptResult {
                state: DropResultState::Success,
            }
        } else {
            DropAttemptResult {
                state: DropResultState::FailedRandomRoll,
            }
        }
    }

    /// `CommonDrop.ReportDroprates` (`CommonDrop.cs:50-56`), inherited by
    /// `DropLocalPerClientAndResetsNPCMoneyTo0` (the class overrides only
    /// `CanDrop`/`TryDroppingItem`): rate `1 / chanceDenominator * parent`,
    /// the row's item and stack range, then the chains at the rule's own rate.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let num = 1.0 / self.chance_denominator as f32;
        drops.push(DropRateInfo {
            item_id: self.item,
            stack_min: self.amount_min,
            stack_max: self.amount_max,
            drop_rate: num * feed.parent_droprate_chance,
            conditions: feed.conditions.clone(),
        });
        report_chained_rules(self.chained_rules(), num, drops, feed);
    }
}
impl_chains!(DropLocalPerClientAndResetsMoney);

/// `DropOneByOne.Parameters` (`DropOneByOne.cs:7-29`).
#[derive(Clone, Copy, Debug)]
pub struct DropOneByOneParams {
    pub chance_numerator: i32,
    pub chance_denominator: i32,
    pub min_drops_count: i32,
    pub max_drops_count: i32,
    pub min_stack_per_chunk_base: i32,
    pub max_stack_per_chunk_base: i32,
    pub bonus_min_per_player: i32,
    pub bonus_max_per_player: i32,
}

/// `DropOneByOne` (`DropOneByOne.cs`): N chunks of one item, each scattered.
pub struct DropOneByOne {
    pub item: i32,
    pub params: DropOneByOneParams,
    chains: Vec<ChainRule>,
}

impl DropOneByOne {
    pub fn new(item: i32, params: DropOneByOneParams) -> Box<Self> {
        Box::new(Self {
            item,
            params,
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for DropOneByOne {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        let p = &self.params;
        if roll_luck(info.rng, info.luck, p.chance_denominator) < p.chance_numerator {
            let count = info
                .rng
                .next_range(p.min_drops_count, p.max_drops_count + 1);
            let min_stack =
                p.min_stack_per_chunk_base + info.active_players as i32 * p.bonus_min_per_player;
            let max_stack =
                p.max_stack_per_chunk_base + info.active_players as i32 * p.bonus_max_per_player;
            for _ in 0..count {
                let stack = info.rng.next_range(min_stack, max_stack + 1);
                // `DropOneByOne.cs:52-55`: each chunk's `DropItemFromNPC`
                // (`Item.NewItem`) runs inline right after its stack draw, so
                // its scatter/seasonal/prefix/velocity draws precede the next
                // chunk's `Next(minStack, maxStack + 1)`.
                out.push(drop_request(self.item, stack, true), &mut *info.rng);
            }
            DropAttemptResult {
                state: DropResultState::Success,
            }
        } else {
            DropAttemptResult {
                state: DropResultState::FailedRandomRoll,
            }
        }
    }

    /// `DropOneByOne.ReportDroprates` (`DropOneByOne.cs:67-72`): the
    /// personal rate and the chunk-scaled stack range.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let personal_drop_rate =
            self.params.chance_numerator as f32 / self.params.chance_denominator as f32;
        let min = self.params.min_drops_count
            * (self.params.min_stack_per_chunk_base + self.params.bonus_min_per_player);
        let max = self.params.max_drops_count
            * (self.params.max_stack_per_chunk_base + self.params.bonus_max_per_player);
        drops.push(DropRateInfo {
            item_id: self.item,
            stack_min: min,
            stack_max: max,
            drop_rate: personal_drop_rate * feed.parent_droprate_chance,
            conditions: feed.conditions.clone(),
        });
        report_chained_rules(self.chained_rules(), personal_drop_rate, drops, feed);
    }
}
impl_chains!(DropOneByOne);

/// `DropBasedOnExtraGel` (`DropBasedOnExtraGel.cs`): the `Gel` factory's
/// normal-vs-extra-seed routing.
pub struct DropBasedOnExtraGel {
    pub normal: Box<dyn ItemDropRule>,
    pub extra: Box<dyn ItemDropRule>,
    chains: Vec<ChainRule>,
}

impl DropBasedOnExtraGel {
    pub fn new(normal: Box<dyn ItemDropRule>, extra: Box<dyn ItemDropRule>) -> Box<Self> {
        Box::new(Self {
            normal,
            extra,
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for DropBasedOnExtraGel {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn try_dropping_item(
        &self,
        _info: &mut DropAttemptInfo,
        _out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // The C# nested rules' plain `TryDroppingItem` reports DidNotRunCode —
        // the resolver only reaches them through `try_nested`.
        DropAttemptResult {
            state: DropResultState::DidNotRunCode,
        }
    }
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        if info.extra_gel {
            self.extra.can_drop(info)
        } else {
            self.normal.can_drop(info)
        }
    }
    fn try_nested(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> Option<DropAttemptResult> {
        Some(if info.extra_gel {
            resolve_rule(self.extra.as_ref(), info, out)
        } else {
            resolve_rule(self.normal.as_ref(), info, out)
        })
    }

    /// `DropBasedOnExtraGel.ReportDroprates`
    /// (`DropBasedOnExtraGel.cs:46-55`): the extra-gel rule reports under
    /// `DropExtraGel`, the normal rule under `NotDropExtraGel`.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let mut extra_feed = feed.with(1.0);
        extra_feed.add_condition(Cond::DropExtraGel);
        self.extra.report_droprates(drops, &extra_feed);
        let mut normal_feed = feed.with(1.0);
        normal_feed.add_condition(Cond::NotDropExtraGel);
        self.normal.report_droprates(drops, &normal_feed);
        report_chained_rules(self.chained_rules(), 1.0, drops, feed);
    }
}
impl_chains!(DropBasedOnExtraGel);

// --- Chain sugar (`Chains.cs:93-109`) ----------------------------------------

/// The `OnSuccess`/`OnFailedRoll`/`OnFailedConditions` chain builders as a
/// trait so they are callable on `Box<ConcreteRule>` and `Box<dyn
/// ItemDropRule>` alike (the C# extension methods on `IItemDropRule`).
///
/// Deliberate divergence (F8, recorded in docs/ANALYSIS.md "The full drop
/// database (M4-LOOT-2)"): the C# extension methods append to `rule` and
/// `return ruleToChain` (`Chains.cs:93-109`), so a fluent reuse sees the NEW
/// chained rule. A Rust `Box<Self>` receiver cannot return a different erased
/// `Box<dyn ItemDropRule>` without losing `Self` (the returned box IS the
/// registered root), so these return the PARENT (the rule that received the
/// chain). Discard the result when the C# result is unused; to keep chaining
/// on the sub-rule, use the sub-rule's own handle or the right-nested free
/// [`chain_on_success`]/[`chain_on_failed_roll`]/
/// [`chain_on_failed_conditions`] builders.
pub trait ChainSugar {
    fn on_failed_roll(self: Box<Self>, rule: Box<dyn ItemDropRule>) -> Box<dyn ItemDropRule>;
    fn on_success(self: Box<Self>, rule: Box<dyn ItemDropRule>) -> Box<dyn ItemDropRule>;
    fn on_failed_conditions(self: Box<Self>, rule: Box<dyn ItemDropRule>) -> Box<dyn ItemDropRule>;
}

impl<T: ItemDropRule + 'static> ChainSugar for T {
    fn on_failed_roll(mut self: Box<Self>, rule: Box<dyn ItemDropRule>) -> Box<dyn ItemDropRule> {
        self.chains_mut().push(ChainRule {
            kind: ChainKind::OnFailedRoll,
            rule,
            hide_loot_report: false,
        });
        self
    }
    fn on_success(mut self: Box<Self>, rule: Box<dyn ItemDropRule>) -> Box<dyn ItemDropRule> {
        self.chains_mut().push(ChainRule {
            kind: ChainKind::OnSuccess,
            rule,
            hide_loot_report: false,
        });
        self
    }
    fn on_failed_conditions(
        mut self: Box<Self>,
        rule: Box<dyn ItemDropRule>,
    ) -> Box<dyn ItemDropRule> {
        self.chains_mut().push(ChainRule {
            kind: ChainKind::OnDoesntFillConditions,
            rule,
            hide_loot_report: false,
        });
        self
    }
}

/// The erased-rule chain builders (the C# extension methods
/// `Chains.OnSuccess`/`OnFailedRoll`/`OnFailedConditions` over `IItemDropRule`
/// references; the `self: Box<Self>` receivers do not erase across `dyn`).
///
/// C# `rule.OnFailedRoll(A).OnFailedRoll(B)` mutates the chain list and
/// returns `ruleToChain` (`Chains.cs:93-97`), so the fluent chain is serial
/// `rule -> A -> B`. A Rust `Box<dyn ItemDropRule>` builder that returned the
/// newly chained sub-rule would lose the registered root, so these return the
/// PARENT (`rule`) and the caller expresses the C# serial chain by
/// RIGHT-nesting: `chain_on_failed_roll(root, chain_on_failed_roll(a, b))`
/// builds `root -> a -> b`. The LEFT-nested form
/// `chain_on_failed_roll(chain_on_failed_roll(root, a), b)` attaches `a` and
/// `b` as independent siblings on `root` (the AUDIT 3 c3095 / F074
/// flattening bug) — always right-nest. This accepted deviation (the
/// builders return the registered root, not C# `ruleToChain`) is recorded as
/// F8 in docs/ANALYSIS.md.
pub fn chain_on_success(
    rule: Box<dyn ItemDropRule>,
    sub: Box<dyn ItemDropRule>,
) -> Box<dyn ItemDropRule> {
    push_chain(rule, ChainKind::OnSuccess, sub, false)
}

pub fn chain_on_failed_roll(
    rule: Box<dyn ItemDropRule>,
    sub: Box<dyn ItemDropRule>,
) -> Box<dyn ItemDropRule> {
    push_chain(rule, ChainKind::OnFailedRoll, sub, false)
}

pub fn chain_on_failed_conditions(
    rule: Box<dyn ItemDropRule>,
    sub: Box<dyn ItemDropRule>,
) -> Box<dyn ItemDropRule> {
    push_chain(rule, ChainKind::OnDoesntFillConditions, sub, false)
}

/// The same builders with C#'s `hideLootReport: true` (`Chains.cs:93-109`,
/// `ItemDropDatabase.cs:218,219,356,363,365,434,435,663`): the chain still
/// fires in the drop roll, but its rows stay out of the bestiary report.
pub fn chain_on_success_hidden(
    rule: Box<dyn ItemDropRule>,
    sub: Box<dyn ItemDropRule>,
) -> Box<dyn ItemDropRule> {
    push_chain(rule, ChainKind::OnSuccess, sub, true)
}

pub fn chain_on_failed_roll_hidden(
    rule: Box<dyn ItemDropRule>,
    sub: Box<dyn ItemDropRule>,
) -> Box<dyn ItemDropRule> {
    push_chain(rule, ChainKind::OnFailedRoll, sub, true)
}

pub fn chain_on_failed_conditions_hidden(
    rule: Box<dyn ItemDropRule>,
    sub: Box<dyn ItemDropRule>,
) -> Box<dyn ItemDropRule> {
    push_chain(rule, ChainKind::OnDoesntFillConditions, sub, true)
}

fn push_chain(
    mut rule: Box<dyn ItemDropRule>,
    kind: ChainKind,
    sub: Box<dyn ItemDropRule>,
    hide_loot_report: bool,
) -> Box<dyn ItemDropRule> {
    rule.chains_mut().push(ChainRule {
        kind,
        rule: sub,
        hide_loot_report,
    });
    rule
}

// --- Conditions (the few the engine and the tests need; the ~71 concrete
// classes land with M4-LOOT-2's registrations) --------------------------------

/// `Conditions.NeverTrue`.
pub struct NeverTrue;
impl DropCondition for NeverTrue {
    fn can_drop(&self, _info: &mut DropAttemptInfo) -> bool {
        false
    }
    fn report_tag(&self) -> Option<Cond> {
        Some(Cond::NeverTrue)
    }
}

/// `Conditions.IsExpert`.
pub struct IsExpert;
impl DropCondition for IsExpert {
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        info.is_expert
    }
    fn report_tag(&self) -> Option<Cond> {
        Some(Cond::IsExpert)
    }
}

/// `Conditions.NotExpert`.
pub struct NotExpert;
impl DropCondition for NotExpert {
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        !info.is_expert
    }
    fn report_tag(&self) -> Option<Cond> {
        Some(Cond::NotExpert)
    }
}

/// `Conditions.IsMasterMode`.
pub struct IsMasterMode;
impl DropCondition for IsMasterMode {
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        info.is_master
    }
    fn report_tag(&self) -> Option<Cond> {
        Some(Cond::IsMasterMode)
    }
}

/// `Conditions.NamedNPC` (`Conditions.cs:957-984`): the npc's given name
/// equals the localized `neededName` key (the special-name drops — the Guide
/// "Andrew" green cap, the Steampunker "Whitney", the Painter "Jim").
pub struct NamedNPC {
    /// `NamedNPC.neededName` — the localization KEY (`GuideNames.Andrew`).
    pub needed_name: String,
}

impl NamedNPC {
    /// The `NamedNPC(string neededName)` constructor (`:961-964`).
    pub fn new(needed_name: impl Into<String>) -> Box<Self> {
        Box::new(Self {
            needed_name: needed_name.into(),
        })
    }
}

impl DropCondition for NamedNPC {
    fn report_tag(&self) -> Option<Cond> {
        Some(Cond::NamedNPC)
    }
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        // `Conditions.NamedNPC.CanDrop` (`Conditions.cs:966-973`):
        // `!info.npc.HasGivenName` refuses, then
        // `info.npc.GivenName == Language.GetTextValue(this.neededName)`.
        // The engine is language-free — the lookup rides `get_text_value`
        // (Decision D2); an unwired lookup refuses.
        let Some(given) = info.npc.given_name else {
            return false;
        };
        match info.get_text_value {
            Some(text) => given == text(&self.needed_name),
            None => false,
        }
    }
}

// --- Factories (`ItemDropRule.cs:5-115`) -------------------------------------

/// The `Gel` factory (`ItemDropRule.cs:80-85`): the base rule with the stacks
/// doubled under the extra-gel seed feature.
pub fn gel(chance_denominator: i32, min: i32, max: i32) -> Box<dyn ItemDropRule> {
    DropBasedOnExtraGel::new(
        CommonDrop::new(23, chance_denominator, min, max),
        CommonDrop::new(23, chance_denominator, min * 2, max * 2),
    )
}

/// The `BossBag` factory (`ItemDropRule.cs:10-13`).
pub fn boss_bag(item: i32) -> Box<dyn ItemDropRule> {
    DropBasedOnExpertMode::new(
        DropNothing::new(),
        DropLocalPerClientAndResetsMoney::new(item, 1, 1, 1),
    )
}

/// The `Common` factory (`ItemDropRule.cs:5-8`).
pub fn common(item: i32, chance_denominator: i32, min: i32, max: i32) -> Box<dyn ItemDropRule> {
    CommonDrop::new(item, chance_denominator, min, max)
}

/// The `NormalvsExpert` factory (`ItemDropRule.cs:87-90`).
pub fn normalvs_expert(item: i32, denom_normal: i32, denom_expert: i32) -> Box<dyn ItemDropRule> {
    DropBasedOnExpertMode::new(
        CommonDrop::new(item, denom_normal, 1, 1),
        CommonDrop::new(item, denom_expert, 1, 1),
    )
}

/// The `ExpertGetsRerolls` factory (`ItemDropRule.cs:20-23`).
pub fn expert_gets_rerolls(
    item: i32,
    chance_denominator: i32,
    expert_rerolls: i32,
) -> Box<dyn ItemDropRule> {
    DropBasedOnExpertMode::new(
        CommonDropWithRerolls::new(item, 0, chance_denominator, 1, 1),
        CommonDropWithRerolls::new(item, expert_rerolls, chance_denominator, 1, 1),
    )
}

/// The `OneFromOptions` factory (`ItemDropRule.cs:65-68`).
pub fn one_from_options(chance_denominator: i32, options: &[i32]) -> Box<dyn ItemDropRule> {
    OneFromOptionsDrop::new(chance_denominator, options)
}

/// The `DropNothing` factory (`ItemDropRule.cs:75-78`).
pub fn drop_nothing() -> Box<dyn ItemDropRule> {
    DropNothing::new()
}

// --- Conditions (`GameContent/ItemDropRules/Conditions.cs`) ------------------
//
// The data-driven `Cond` enum ports the gates the registrations use; each
// variant's `can_drop` is the verbatim `Conditions.<Name>.CanDrop` body over
// [`LootFlags`]/[`LootNpc`] (the caller snapshots the world/player/NPC state).

/// `Conditions.SoulOfWhateverConditionCanDrop` (`Conditions.cs:1579-1612`):
/// the shared soul gate — NOT a boss, not the `DontDropDungeonKeysOrSouls`
/// set (the caller folds it into `dont_drop_keys`, `ID/NPCID.cs:4440` = {23}),
/// not the six exempt types, then hardmode + lifeMax > 1 + !friendly +
/// value >= 1; the classic world adds the depth band
/// (`position.Y > rockLayer * 16`), the remix world drops it.
/// `soul_depth_ok` carries the caller's depth snapshot; on a remix world
/// the depth term is IGNORED (`:1599-1605`).
fn soul_of_whatever_can_drop(info: &DropAttemptInfo) -> bool {
    let f = &info.flags;

    let n = &info.npc;
    if n.is_boss || n.dont_drop_keys {
        return false;
    }
    // The type switch (`:1589-1597`) — the slime 1, the EoW segments
    // 13/14/15, the Slimer 121, the Spiked Slime 535 never drop souls.
    if matches!(n.kind, 1 | 13 | 14 | 15 | 121 | 535) {
        return false;
    }
    if !f.hard_mode || n.life_max <= 1 || n.friendly || n.value < 1.0 {
        return false;
    }
    f.remix_seed || f.soul_depth_ok
}

/// The pumpkin/frost moon gates' wave-scaled chance denominator
/// (`Conditions.cs:55-122`).
fn moon_wave_gate(
    rng: &mut dyn DropRng,
    luck: f32,
    is_pumpkin: bool,
    is_expert: bool,
    wave: i32,
) -> bool {
    let mut num = wave;
    if is_expert {
        num += 5;
    }
    let base = if is_pumpkin { 24 } else { 28 };
    let mut num2 = ((base - num) as f64 / 2.5) as i32;
    if is_expert {
        num2 -= if is_pumpkin { 1 } else { 2 };
    }
    if num2 < 1 {
        num2 = 1;
    }
    // `info.player.RollLuck(num2) == 0` (`Player.RollLuck` = the luck roll).
    roll_luck(rng, luck, num2) == 0
}

/// The trophy gates' wave table (`Conditions.cs:124-180`).
fn moon_trophy_gate(rng: &mut dyn DropRng, is_pumpkin: bool, is_expert: bool, wave: i32) -> bool {
    if wave < 15 {
        return false;
    }
    let mut num = 4;
    if wave == 17 || wave == 18 {
        num = 3;
    }
    if wave >= 19 {
        num = 2;
    }
    // `if (Main.expertMode && Main.rand.Next(3) == 0) num--;`
    if is_expert && rng.next_range(0, 3) == 0 {
        num -= 1;
    }
    rng.next_range(0, num) == 0
}

/// Every `Conditions.*` gate the database registrations reference, keyed for
/// the data-driven rules.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cond {
    NotExpert,
    IsExpert,
    IsMasterMode,
    /// `Conditions.NotMasterMode` (`Conditions.cs:484`).
    NotMasterMode,
    /// `Conditions.DropExtraGel` (`Conditions.cs:448`).
    DropExtraGel,
    /// `Conditions.NotDropExtraGel` (`Conditions.cs:466`).
    NotDropExtraGel,
    /// `Conditions.MechanicalBossesDummyCondition` (`Conditions.cs:372`).
    MechanicalBossesDummy,
    /// Report tag for `Conditions.NamedNPC` (`Conditions.cs:957-984`); the
    /// drop gate itself is the [`NamedNPC`] struct (which carries the key).
    NamedNPC,
    /// `Conditions.Easymode` — `!Main.hardMode`.
    Easymode,
    IsHardmode,
    WindyEnoughForKiteDrops,
    RemixSeed,
    NotRemixSeed,
    NotRemixSeedHardmode,
    RemixSeedHardmode,
    RemixSeedEasymode,
    NotRemixSeedEasymode,
    TenthAnniversaryIsUp,
    TenthAnniversaryIsNotUp,
    DontStarveIsUp,
    DontStarveIsNotUp,
    /// `Conditions.SkyblockIsUp` (`WorldGen.Skyblock.lowTiles`).
    SkyblockIsUp,
    /// `Conditions.SkyblockIsUpNoSickle` — up + the player lacks the sickle.
    SkyblockIsUpNoSickle,
    /// `Conditions.MechdusaKill` — the remix merge + the other parts gone.
    MechdusaKill,
    BeatAnyMechBoss,
    DownedAllMechBosses,
    DownedPlantera,
    /// `Conditions.FirstTimeKillingPlantera` — `!NPC.downedPlantBoss`.
    FirstTimeKillingPlantera,
    /// `Conditions.MissingTwin` — the other Twin half is absent.
    MissingTwin,
    /// `Conditions.LegacyHack_IsABoss` — `info.npc.boss`.
    LegacyHack_IsABoss,
    LegacyHack_IsBossAndExpert,
    LegacyHack_IsBossAndNotExpert,
    IsBloodMoonAndNotFromStatue,
    IsCrimsonAndNotExpert,
    IsCorruptionAndNotExpert,
    IsPumpkinMoon,
    IsChristmas,
    /// `Conditions.PumpkinMoonDropGatingChance` — the wave-scaled roll.
    PumpkinMoonDropGatingChance,
    FrostMoonDropGatingChance,
    PumpkinMoonDropGateForTrophies,
    FrostMoonDropGateForTrophies,
    HalloweenWeapons,
    HalloweenGoodieBagDrop,
    XmasPresentDrop,
    LivingFlames,
    SoulOfLight,
    SoulOfNight,
    NotFromStatue,
    PirateMap,
    JungleKeyCondition,
    CorruptKeyCondition,
    CrimsonKeyCondition,
    HallowKeyCondition,
    FrozenKeyCondition,
    DesertKeyCondition,
    EyeOfCthulhuDefeatedAndNoAltarsInWorld,
    EmpressOfLightIsGenuinelyEnraged,
    /// `Conditions.FromCertainWaveAndAbove` — `NPC.waveNumber >= wave`.
    FromCertainWaveAndAbove(i32),
    /// `Conditions.YoyoCascade` (the pre-hardmode underground yoyo gate).
    YoyoCascade,
    YoyosAmarok,
    YoyosYelets,
    YoyosHelFire,
    /// `Conditions.YoyosKraken` (`Conditions.cs:1202-1222`).
    YoyosKraken,
    /// `Conditions.IsCrimson` (`Conditions.cs:712-728`).
    IsCrimson,
    /// `Conditions.IsCorruption` (`Conditions.cs:730-746`).
    IsCorruption,
    /// `Conditions.SkyblockIsNotUp` (`Conditions.cs:1534-1550`).
    SkyblockIsNotUp,
    /// `Conditions.NeverTrue` (the explicit dead rule).
    NeverTrue,
    /// `Conditions.RedHatSkeletron` (`Conditions.cs:543`).
    RedHatSkeletron,
}

impl DropCondition for Cond {
    fn report_tag(&self) -> Option<Cond> {
        Some(*self)
    }
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        let f = &info.flags;
        let n = &info.npc;
        match *self {
            Cond::NotExpert => !info.is_expert,
            Cond::IsExpert => info.is_expert,
            Cond::IsMasterMode => info.is_master,
            Cond::NotMasterMode => !info.is_master,
            Cond::DropExtraGel => info.extra_gel,
            Cond::NotDropExtraGel => !info.extra_gel,
            Cond::MechanicalBossesDummy => true,
            Cond::NamedNPC => false,
            Cond::Easymode => !f.hard_mode,
            Cond::IsHardmode => f.hard_mode,
            Cond::WindyEnoughForKiteDrops => f.windy,
            Cond::RemixSeed => f.remix_seed,
            Cond::NotRemixSeed => !f.remix_seed,
            Cond::NotRemixSeedHardmode => !f.remix_seed && f.hard_mode,
            Cond::RemixSeedHardmode => f.remix_seed && f.hard_mode,
            Cond::RemixSeedEasymode => f.remix_seed && !f.hard_mode,
            Cond::NotRemixSeedEasymode => !f.remix_seed && !f.hard_mode,
            Cond::TenthAnniversaryIsUp => f.tenth_anniversary,
            Cond::TenthAnniversaryIsNotUp => !f.tenth_anniversary,
            Cond::DontStarveIsUp => f.dont_starve,
            Cond::DontStarveIsNotUp => !f.dont_starve,
            Cond::SkyblockIsUp => f.skyblock,
            Cond::SkyblockIsUpNoSickle => f.skyblock && !f.player_has_sickle,
            Cond::MechdusaKill => f.mechdusa && n.mechdusa_parts_cleared,
            Cond::BeatAnyMechBoss => f.downed_mech_any,
            Cond::DownedAllMechBosses => f.downed_mech1 && f.downed_mech2 && f.downed_mech3,
            // `Conditions.DownedPlantera` (`Conditions.cs:318-326`) reads
            // `NPC.downedPlantBoss` — the SAME flag FirstTimeKillingPlantera
            // inverts (`:354-362`), not a second flag.
            Cond::DownedPlantera => f.downed_plant_boss,
            Cond::FirstTimeKillingPlantera => !f.downed_plant_boss,
            Cond::MissingTwin => n.twin_missing,
            Cond::LegacyHack_IsABoss => n.is_boss,
            Cond::LegacyHack_IsBossAndExpert => n.is_boss && info.is_expert,
            Cond::LegacyHack_IsBossAndNotExpert => n.is_boss && !info.is_expert,
            Cond::IsBloodMoonAndNotFromStatue => {
                !f.day_time && f.blood_moon && !n.spawned_from_statue && !info.is_in_simulation
            }
            Cond::IsCrimsonAndNotExpert => f.crimson_world && !info.is_expert,
            Cond::IsCorruptionAndNotExpert => !f.crimson_world && !info.is_expert,
            Cond::IsPumpkinMoon => f.pumpkin_moon,
            Cond::IsChristmas => f.xmas,
            Cond::PumpkinMoonDropGatingChance => {
                f.pumpkin_moon
                    && moon_wave_gate(info.rng, info.luck, true, info.is_expert, f.wave_number)
            }
            Cond::FrostMoonDropGatingChance => {
                f.frost_moon
                    && moon_wave_gate(info.rng, info.luck, false, info.is_expert, f.wave_number)
            }
            Cond::PumpkinMoonDropGateForTrophies => {
                f.pumpkin_moon && moon_trophy_gate(info.rng, true, info.is_expert, f.wave_number)
            }
            Cond::FrostMoonDropGateForTrophies => {
                f.frost_moon && moon_trophy_gate(info.rng, false, info.is_expert, f.wave_number)
            }
            // `HalloweenWeapons` (`Conditions.cs:800-823`): the value/damage/
            // defense caps over the difficulty multipliers (folded into the
            // caps by the caller).
            Cond::HalloweenWeapons => {
                f.halloween
                    && n.value > 0.0
                    && n.value < f.halloween_value_cap
                    && (n.damage as f32) < f.halloween_damage_cap
                    && (n.defense as f32) < 20.0
                    && !info.is_in_simulation
            }
            Cond::HalloweenGoodieBagDrop => {
                f.halloween
                    && n.life_max > 1
                    && n.damage > 0
                    && !n.friendly
                    && n.kind != 121
                    && n.kind != 23
                    && n.value > 0.0
                    && !info.is_in_simulation
            }
            Cond::XmasPresentDrop => {
                f.xmas
                    && n.life_max > 1
                    && n.damage > 0
                    && !n.friendly
                    && n.kind != 121
                    && n.kind != 23
                    && n.value > 0.0
                    && !info.is_in_simulation
            }
            // `LivingFlames` (`Conditions.cs:940-955`): lifeMax > 5 + value +
            // !friendly + hardmode + the underworld depth.
            Cond::LivingFlames => {
                n.life_max > 5
                    && n.value > 0.0
                    && !n.friendly
                    && f.hard_mode
                    && f.underworld
                    && !info.is_in_simulation
            }
            Cond::SoulOfLight => soul_of_whatever_can_drop(info) && f.zone_hallow,
            Cond::SoulOfNight => {
                soul_of_whatever_can_drop(info) && (f.zone_corrupt || f.zone_crimson)
            }
            Cond::NotFromStatue => !n.spawned_from_statue,
            Cond::PirateMap => {
                n.value > 0.0 && f.hard_mode && f.pirate_map_band && !info.is_in_simulation
            }
            Cond::JungleKeyCondition => {
                n.value > 0.0 && !n.dont_drop_keys && f.hard_mode && f.zone_jungle && !info.is_in_simulation
            }
            Cond::CorruptKeyCondition => {
                n.value > 0.0 && !n.dont_drop_keys && f.hard_mode && f.zone_corrupt && !info.is_in_simulation
            }
            Cond::CrimsonKeyCondition => {
                n.value > 0.0 && !n.dont_drop_keys && f.hard_mode && f.zone_crimson && !info.is_in_simulation
            }
            Cond::HallowKeyCondition => {
                n.value > 0.0 && !n.dont_drop_keys && f.hard_mode && f.zone_hallow && !info.is_in_simulation
            }
            Cond::FrozenKeyCondition => {
                n.value > 0.0 && !n.dont_drop_keys && f.hard_mode && f.zone_snow && !info.is_in_simulation
            }
            // `DesertKeyCondition` adds `!player.ZoneBeach` — folded into the
            // zone_desert snapshot (the caller excludes the beach).
            Cond::DesertKeyCondition => {
                n.value > 0.0 && !n.dont_drop_keys && f.hard_mode && f.zone_desert && !info.is_in_simulation
            }
            Cond::EyeOfCthulhuDefeatedAndNoAltarsInWorld => f.eoc_defeated_no_altars,
            Cond::EmpressOfLightIsGenuinelyEnraged => f.empress_enraged,
            Cond::FromCertainWaveAndAbove(wave) => f.wave_number >= wave,
            // The yoyo gates (`Conditions.cs:1136-1244`): the depth/hardmode
            // bands over a worth-dropping NPC.
            Cond::YoyoCascade => {
                !f.hard_mode
                    && n.has_player_target
                    && n.life_max > 5
                    && !n.friendly
                    && n.value > 0.0
                    && f.deep_yoyo_band
                    && f.downed_boss3
                    && !info.is_in_simulation
            }
            Cond::YoyosAmarok => {
                f.hard_mode
                    && n.has_player_target
                    && f.zone_snow
                    && n.life_max > 5
                    && !n.friendly
                    && n.value > 0.0
                    && !info.is_in_simulation
            }
            Cond::YoyosYelets => {
                f.hard_mode
                    && f.zone_jungle
                    && f.downed_mech_any
                    && n.life_max > 5
                    && n.has_player_target
                    && !n.friendly
                    && n.value > 0.0
                    && !info.is_in_simulation
            }
            Cond::YoyosHelFire => {
                f.hard_mode
                    && !f.zone_dungeon
                    && f.helfire_band
                    && n.life_max > 5
                    && n.has_player_target
                    && !n.friendly
                    && n.value > 0.0
                    && !info.is_in_simulation
            }
            // `Conditions.YoyosKraken` (`Conditions.cs:1204-1211`).
            Cond::YoyosKraken => {
                f.hard_mode
                    && f.zone_dungeon
                    && f.downed_plant_boss
                    && n.life_max > 5
                    && n.has_player_target
                    && !n.friendly
                    && n.value > 0.0
                    && !info.is_in_simulation
            }
            // `Conditions.IsCrimson` / `IsCorruption` / `SkyblockIsNotUp`
            // (`Conditions.cs:714-740,1536-1544`): `WorldGen.crimson` /
            // `!WorldGen.Skyblock.lowTiles`.
            Cond::IsCrimson => f.crimson_world,
            Cond::IsCorruption => !f.crimson_world,
            Cond::SkyblockIsNotUp => !f.skyblock,
            Cond::NeverTrue => false,
            // `Conditions.RedHatSkeletron` (`Conditions.cs:543-548`) →
            // `NPC.RedHatSkeletronAdjustmentsEnabled` (`NPC.cs:67535-67546`):
            // type 35 → `ai[3] == 1`, 36/32 → `localAI[3] == 1`, 33 →
            // `ai[3] == 1`; every other kind refuses.
            Cond::RedHatSkeletron => {
                if (n.kind != 35 || n.ai[3] != 1.0)
                    && (n.kind != 36 || n.local_ai[3] != 1.0)
                    && (n.kind != 32 || n.local_ai[3] != 1.0)
                {
                    n.kind == 33 && n.ai[3] == 1.0
                } else {
                    true
                }
            }
        }
    }
}

impl Cond {
    /// `IItemDropRuleCondition.CanShowItemDropInUI` (`Conditions.cs`) — the
    /// per-condition predicate `ItemDropBestiaryInfoElement.ShouldShowItem`
    /// (`ItemDropBestiaryInfoElement.cs:31-46`) ANDs over a drop row. The
    /// condition's own override verbatim over the live world state: `flags`
    /// carries the world/seed fields (`hard_mode`, `crimson_world`,
    /// `remix_seed`, `tenth_anniversary`, `dont_starve`, `skyblock`,
    /// `mechdusa`), `expert`/`master` are `Main.expertMode`/`Main.masterMode`
    /// (`Main.cs:2897-2899`), `difficulty` is `Main.Difficulty` (`Main.cs:2901`)
    /// and `extra_gel` is `SpecialSeedFeatures.ShouldDropExtraGel`. Every
    /// condition not matched here returns `true` in the C#.
    pub fn can_show_item_drop_in_ui(
        self,
        flags: &LootFlags,
        expert: bool,
        master: bool,
        extra_gel: bool,
        difficulty: f32,
    ) -> bool {
        match self {
            Cond::NotExpert => !expert,
            Cond::IsExpert => expert,
            Cond::IsMasterMode => master,
            Cond::NotMasterMode => !master,
            Cond::DropExtraGel => extra_gel,
            Cond::NotDropExtraGel => !extra_gel,
            Cond::Easymode => !flags.hard_mode,
            Cond::LegacyHack_IsBossAndExpert => expert,
            Cond::LegacyHack_IsBossAndNotExpert => !expert,
            Cond::IsCrimsonAndNotExpert => flags.crimson_world && !expert,
            Cond::IsCorruptionAndNotExpert => !flags.crimson_world && !expert,
            Cond::IsCrimson => flags.crimson_world,
            Cond::IsCorruption => !flags.crimson_world,
            Cond::SkyblockIsNotUp => !flags.skyblock,
            Cond::RemixSeed => flags.remix_seed,
            Cond::NotRemixSeed => !flags.remix_seed,
            Cond::NotRemixSeedHardmode => !flags.remix_seed && flags.hard_mode,
            Cond::RemixSeedHardmode => flags.remix_seed && flags.hard_mode,
            Cond::RemixSeedEasymode => flags.remix_seed && !flags.hard_mode,
            Cond::NotRemixSeedEasymode => !flags.remix_seed && !flags.hard_mode,
            Cond::TenthAnniversaryIsUp => flags.tenth_anniversary,
            Cond::TenthAnniversaryIsNotUp => !flags.tenth_anniversary,
            Cond::DontStarveIsUp => flags.dont_starve,
            Cond::DontStarveIsNotUp => !flags.dont_starve,
            Cond::SkyblockIsUp => flags.skyblock,
            // `Conditions.SkyblockIsUpNoSickle.CanShowItemDropInUI` = false.
            Cond::SkyblockIsUpNoSickle => false,
            Cond::MechdusaKill => flags.mechdusa,
            // `Main.Difficulty >= GameDifficultyLevel.Legendary` (4f).
            Cond::RedHatSkeletron => difficulty >= 4.0,
            // `Conditions.EyeOfCthulhuDefeatedAndNoAltarsInWorld`
            // (`Conditions.cs:1433`) returns false unconditionally.
            Cond::EyeOfCthulhuDefeatedAndNoAltarsInWorld => false,
            _ => true,
        }
    }
}

/// A boxed condition for the data rules.
pub fn cond(kind: Cond) -> Box<dyn DropCondition> {
    Box::new(kind)
}

/// `LeadingConditionRule` (`LeadingConditionRule.cs`): `CanDrop` = the
/// condition; `TryDroppingItem` drops nothing and returns `Success`, so the
/// `OnSuccess` chains fire only when the gate passes (a failed gate yields
/// `DoesntFillConditions`).
pub struct LeadingConditionRule {
    pub condition: Box<dyn DropCondition>,
    chains: Vec<ChainRule>,
}

impl LeadingConditionRule {
    pub fn new(condition: Box<dyn DropCondition>) -> Box<Self> {
        Box::new(Self {
            condition,
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for LeadingConditionRule {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    /// `LeadingConditionRule.ReportDroprates` (`LeadingConditionRule.cs:22-26`):
    /// the gate drops nothing itself; its condition is added to the feed
    /// (`ratesInfo.AddCondition(condition)`) and its chains report at rate 1.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let mut rates = feed.clone();
        if let Some(tag) = self.condition.report_tag() {
            rates.add_condition(tag);
        }
        report_chained_rules(&self.chains, 1.0, drops, &rates);
    }
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        self.condition.can_drop(info)
    }
    fn try_dropping_item(
        &self,
        _info: &mut DropAttemptInfo,
        _out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        DropAttemptResult {
            state: DropResultState::Success,
        }
    }
}
impl_chains!(LeadingConditionRule);

/// The leading-condition factory the generated table uses
/// (`new LeadingConditionRule(new Conditions.X())`).
pub fn leading_condition(condition: Cond) -> Box<dyn ItemDropRule> {
    LeadingConditionRule::new(Box::new(condition))
}

/// `DropPerPlayerOnThePlayer` (`DropPerPlayerOnThePlayer.cs`): one stack roll
/// PER active player (`MasterModeDropOnAllPlayers`' inner rule).
pub struct DropPerPlayerOnThePlayer {
    pub item: i32,
    pub chance_denominator: i32,
    pub amount_min: i32,
    pub amount_max: i32,
    pub condition: Option<Box<dyn DropCondition>>,
    chains: Vec<ChainRule>,
}

impl DropPerPlayerOnThePlayer {
    pub fn new(
        item: i32,
        chance_denominator: i32,
        min: i32,
        max: i32,
        condition: Option<Box<dyn DropCondition>>,
    ) -> Box<Self> {
        Box::new(Self {
            item,
            chance_denominator,
            amount_min: min,
            amount_max: max,
            condition,
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for DropPerPlayerOnThePlayer {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    /// `DropPerPlayerOnThePlayer.CanDrop` (`DropPerPlayerOnThePlayer.cs:13-20`):
    /// the optional condition gates the rule; the resolver evaluates it here
    /// before `try_dropping_item` (`ItemDropResolver.cs:23-42`).
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        self.condition.as_ref().is_none_or(|c| c.can_drop(info))
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // `DropPerPlayerOnThePlayer.TryDroppingItem`
        // (`DropPerPlayerOnThePlayer.cs:22-29`): the stack
        // `info.rng.Next(min, max + 1)` is a CALL ARGUMENT to
        // `CommonCode.DropItemForEachInteractingPlayerOnThePlayer` — it
        // draws ONCE, BEFORE the per-player gate (the C# argument
        // evaluation order), even when every gate misses. The gate is
        // the PLAIN `rng.Next(chanceDenominator) < chanceNumerator`
        // (`CommonCode.cs:46/:53` — NOT RollLuck), and the CommonCode
        // tail zeroes `npc.value` unconditionally (`CommonCode.cs:57`).
        //
        // `Main.netMode == 2` (`CommonCode.cs:41-52`): the 255-slot walk
        // `for (i = 0; i < 255; i++)` gated `player.active &&
        // (npc.playerInteraction[i] || !interactionRequired)` — this rule
        // passes the default `interactionRequired: true`
        // (`DropPerPlayerOnThePlayer.cs:24`), so only active slots that
        // interacted with the NPC (`info.players`, slot ascending) roll, and
        // each hit drops that player's copy at `player.Center`
        // (`DropRequest.player_slot`, `:48`). The C# `&&` short-circuit means
        // a skipped slot draws NOTHING.
        //
        // `Main.netMode != 2` (`CommonCode.cs:53-56`): exactly ONE plain
        // `Next(chanceDenominator)` roll regardless of `ActivePlayersCount`
        // (so `active_players == 0` still rolls once), dropped at the NPC.
        let stack = info.rng.next_range(self.amount_min, self.amount_max + 1);
        // C1088 / `CommonCode.cs:37-40`: an out-of-range item id returns
        // before the per-player gate rolls and before `npc.value = 0f`; the
        // stack call argument above was already evaluated (C# argument order).
        if self.item <= 0 || self.item >= ITEM_COUNT {
            return DropAttemptResult {
                state: DropResultState::Success,
            };
        }
        let denominator = self.chance_denominator.max(1);
        let mut any_hit = false;
        if info.net_mode == 2 {
            for p in info.players {
                if p.slot >= 255 || !p.interacted {
                    continue;
                }
                if info.rng.next_range(0, denominator) < 1 {
                    any_hit = true;
                    out.push(
                        DropRequest {
                            item: self.item,
                            stack,
                            scattered: false,
                            resets_money: true,
                            player_slot: Some(p.slot),
                            // `CommonCode.cs:48`: a plain `Item.NewItem`
                            // (`noBroadcast: false`), not `MakeInstanced`.
                            instanced: false,
                            interaction_required: false,
                        },
                        &mut *info.rng,
                    );
                }
            }
        } else if info.rng.next_range(0, denominator) < 1 {
            any_hit = true;
            out.push(
                DropRequest {
                    item: self.item,
                    stack,
                    scattered: false,
                    resets_money: true,
                    player_slot: None,
                    instanced: false,
                    interaction_required: false,
                },
                &mut *info.rng,
            );
        }
        // `CommonCode.cs:57` zeroes `npc.value` on the unconditional tail,
        // even when every gate missed. The caller only sees the requests, so
        // signal the side effect with an item-less request (`item = 0` is
        // skipped by the drop loop, exactly like `DropItemFromNPC`'s
        // `itemId > 0` guard).
        if !any_hit {
            out.push(
                DropRequest {
                    item: 0,
                    stack: 0,
                    scattered: false,
                    resets_money: true,
                    player_slot: None,
                    instanced: false,
                    interaction_required: false,
                },
                &mut *info.rng,
            );
        }
        DropAttemptResult {
            state: DropResultState::Success,
        }
    }

    /// `CommonDrop.ReportDroprates` (`CommonDrop.cs:50-56`), inherited by
    /// `DropPerPlayerOnThePlayer` (the class overrides only
    /// `CanDrop`/`TryDroppingItem`): rate `1 / chanceDenominator * parent`,
    /// the row's item and stack range, then the chains at the rule's own rate.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let num = 1.0 / self.chance_denominator as f32;
        drops.push(DropRateInfo {
            item_id: self.item,
            stack_min: self.amount_min,
            stack_max: self.amount_max,
            drop_rate: num * feed.parent_droprate_chance,
            conditions: feed.conditions.clone(),
        });
        report_chained_rules(self.chained_rules(), num, drops, feed);
    }
}
impl_chains!(DropPerPlayerOnThePlayer);

/// `OneFromRulesRule` (`OneFromRulesRule.cs:5-61`): the chance gate, then ONE
/// randomly-picked option resolved through the resolver.
pub struct OneFromRulesRule {
    pub chance_denominator: i32,
    pub rules: Vec<Box<dyn ItemDropRule>>,
    chains: Vec<ChainRule>,
}

impl OneFromRulesRule {
    /// The `OneFromRulesRule(int chanceDenominator, params IItemDropRule[])`
    /// ctor (`OneFromRulesRule.cs:13-18`).
    pub fn new(chance_denominator: i32, rules: Vec<Box<dyn ItemDropRule>>) -> Box<Self> {
        Box::new(Self {
            chance_denominator,
            rules,
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for OneFromRulesRule {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // `OneFromRulesRule.TryDroppingItem` (`OneFromRulesRule.cs:33-49`):
        // `rng.Next(chanceDenominator) == 0` gates, then `rng.Next(options.Length)`
        // picks ONE option and resolves it (a nested rule, so its own chains and
        // condition run); the result is Success regardless of the option's outcome.
        if info.rng.next_range(0, self.chance_denominator) == 0 {
            let pick = info.rng.next_range(0, self.rules.len() as i32);
            if let Some(rule) = self.rules.get(pick as usize) {
                resolve_rule(rule.as_ref(), info, out);
            }
            DropAttemptResult {
                state: DropResultState::Success,
            }
        } else {
            DropAttemptResult {
                state: DropResultState::FailedRandomRoll,
            }
        }
    }

    /// `OneFromRulesRule.ReportDroprates` (`OneFromRulesRule.cs:51-60`): each
    /// option reports at `(1/optionCount) * (1/denominator) * parent`; the chains
    /// report at the rule's own rate.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let num = 1.0 / self.chance_denominator as f32;
        let multiplier = (1.0 / self.rules.len() as f32) * num;
        for rule in &self.rules {
            rule.report_droprates(drops, &feed.with(multiplier));
        }
        report_chained_rules(self.chained_rules(), num, drops, feed);
    }
}
impl_chains!(OneFromRulesRule);

// --- The skipped rule classes (S1-E-14) ---------------------------------------
//
// The four `IItemDropRule` classes `tools/gen_loot.py`'s skip map dropped,
// ported verbatim (`Terraria/GameContent/ItemDropRules/*.cs`).

/// `ItemID.Count` (`ID/ItemID.cs:13936`) — the `ai[1]` upper bound of the
/// slime-body and statue-mimic gates.
pub const ITEM_COUNT: i32 = 6196;

/// `NPCID.Sets.SlimeCanContainItems` (`ID/NPCID.cs:4795`,
/// `CreateBoolSet(1, 59, 147, 184, 537)`) — the slime kinds whose body can
/// carry an item.
const SLIME_CAN_CONTAIN_ITEMS: [i32; 5] = [1, 59, 147, 184, 537];

fn slime_can_contain_items(kind: i32) -> bool {
    SLIME_CAN_CONTAIN_ITEMS.contains(&kind)
}

/// `WorldGen.StatueStyleToItem` (`WorldGen.cs:38353-38416`): the statue
/// spawn style → the item id the statue's mimic drops. The C#'s default arm
/// (`438 + style - 2`) covers styles 2..42, 83+ and negatives.
pub fn statue_style_to_item(style: i32) -> i32 {
    match style {
        0 => 360,
        1 => 52,
        43 => 1152,
        44 => 1153,
        45 => 1154,
        46 => 1408,
        47 => 1409,
        48 => 1410,
        49 => 1462,
        50 => 2672,
        51..=62 => 3651 + style - 51,
        63..=75 => 3708 + style - 63,
        76 => 4397,
        77 => 4360,
        78 => 4342,
        79 => 4466,
        80 => 5317,
        81 => 5318,
        82 => 5319,
        _ => 438 + style - 2,
    }
}

/// `SlimeBodyItemDropRule` (`SlimeBodyItemDropRule.cs`): the slime body's
/// carried item — `npc.ai[1]` names it, the stack table scales the payload.
pub struct SlimeBodyItemDropRule {
    chains: Vec<ChainRule>,
}

impl SlimeBodyItemDropRule {
    /// The parameterless C# constructor.
    pub fn new() -> Box<Self> {
        Box::new(Self { chains: Vec::new() })
    }

    /// `SlimeBodyItemDropRule.GetDropInfo` (`:44-105`): the stack table —
    /// `(min, max)` per item family, the default `1..1`.
    pub fn get_drop_info(item_id: i32) -> (i32, i32) {
        match item_id {
            8 => (5, 10),
            166 => (2, 6),
            965 => (20, 45),
            // The gem / rare family.
            11 | 12 | 13 | 14 | 174 | 364 | 365 | 366 | 699 | 700 | 701 | 702 | 1104 | 1105
            | 1106 | 3347 => (3, 13),
            71 => (50, 99),
            72 => (20, 99),
            73 => (1, 2),
            4343 | 4344 => (2, 5),
            // The gel / wood family.
            2 | 3 | 9 | 150 | 593 | 751 | 1103 | 3081 | 3086 | 3609 | 3610 | 5395 => (10, 25),
            147 | 314 | 1124 | 1125 | 1345 | 3736 | 3737 | 3738 => (2, 5),
            _ => (1, 1),
        }
    }
}

impl ItemDropRule for SlimeBodyItemDropRule {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    /// `SlimeBodyItemDropRule.ReportDroprates` (`SlimeBodyItemDropRule.cs:118-121`):
    /// the chains report at rate 1 with the feed unchanged.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        report_chained_rules(self.chained_rules(), 1.0, drops, feed);
    }
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        // `SlimeBodyItemDropRule.CanDrop` (`:14-21`): the slime set gates the
        // kind, then `ai[1]` must name a valid item id.
        slime_can_contain_items(info.npc.kind)
            && info.npc.ai[1] > 0.0
            && info.npc.ai[1] < ITEM_COUNT as f32
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // `TryDroppingItem` (`:23-34`): `itemId = (int)npc.ai[1]`, one
        // `Next(min, max + 1)` stack roll (the inclusive upper bound),
        // Success. `CommonCode.DropItemFromNPC`'s own `itemId > 0 && <
        // ItemID.Count` guard rides the caller's request filter (no RNG).
        let item_id = info.npc.ai[1] as i32;
        let (min, max) = Self::get_drop_info(item_id);
        let stack = info.rng.next_range(min, max + 1);
        out.push(drop_request(item_id, stack, false), &mut *info.rng);
        DropAttemptResult {
            state: DropResultState::Success,
        }
    }
}
impl_chains!(SlimeBodyItemDropRule);

/// `StatueMimicItemDropRule` (`StatueMimicItemDropRule.cs`): NPC 690's item —
/// `WorldGen.StatueStyleToItem` maps the spawn style (`npc.ai[1]`).
pub struct StatueMimicItemDropRule {
    chains: Vec<ChainRule>,
}

impl StatueMimicItemDropRule {
    /// The parameterless C# constructor.
    pub fn new() -> Box<Self> {
        Box::new(Self { chains: Vec::new() })
    }
}

impl ItemDropRule for StatueMimicItemDropRule {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    /// `StatueMimicItemDropRule.ReportDroprates` (`StatueMimicItemDropRule.cs:24-27`):
    /// the chains report at rate 1 with the feed unchanged.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        report_chained_rules(self.chained_rules(), 1.0, drops, feed);
    }
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        // `StatueMimicItemDropRule.CanDrop` (`:14-20`): `ai[1]` names a valid
        // item id.
        info.npc.ai[1] > 0.0 && info.npc.ai[1] < ITEM_COUNT as f32
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // `TryDroppingItem` (`:33-40`): the mapped item, stack 1, no roll.
        let item = statue_style_to_item(info.npc.ai[1] as i32);
        out.push(drop_request(item, 1, false), &mut *info.rng);
        DropAttemptResult {
            state: DropResultState::Success,
        }
    }
}
impl_chains!(StatueMimicItemDropRule);

/// `MechBossSpawnersDropRule` (`MechBossSpawnersDropRule.cs`): the global
/// hardmode mech-spawner drop — one sequential arm per un-downed boss, each
/// a `RollLuck(2500)` draw, the first hit wins.
pub struct MechBossSpawnersDropRule {
    chains: Vec<ChainRule>,
}

impl MechBossSpawnersDropRule {
    /// The parameterless C# constructor.
    pub fn new() -> Box<Self> {
        Box::new(Self { chains: Vec::new() })
    }
}

impl ItemDropRule for MechBossSpawnersDropRule {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
        // `MechBossSpawnersDropRule.CanDrop` (`:15-23`): a valuable NPC in
        // hardmode with a mech boss still standing, outside the simulation.
        info.npc.value > 0.0
            && info.flags.hard_mode
            && (!info.flags.downed_mech1 || !info.flags.downed_mech2 || !info.flags.downed_mech3)
            && !info.is_in_simulation
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // `TryDroppingItem` (`:25-51`): the three arms run in order — each
        // arm rolls `player.RollLuck(2500)` ONLY when its boss is un-downed
        // (`&&` short-circuits both languages); the first hit returns
        // Success and skips the rest; the fall-through is FailedRandomRoll.
        if !info.flags.downed_mech1 && roll_luck(info.rng, info.luck, 2500) == 0 {
            out.push(drop_request(556, 1, false), &mut *info.rng);
            return DropAttemptResult {
                state: DropResultState::Success,
            };
        }
        if !info.flags.downed_mech2 && roll_luck(info.rng, info.luck, 2500) == 0 {
            out.push(drop_request(544, 1, false), &mut *info.rng);
            return DropAttemptResult {
                state: DropResultState::Success,
            };
        }
        if !info.flags.downed_mech3 && roll_luck(info.rng, info.luck, 2500) == 0 {
            out.push(drop_request(557, 1, false), &mut *info.rng);
            return DropAttemptResult {
                state: DropResultState::Success,
            };
        }
        DropAttemptResult {
            state: DropResultState::FailedRandomRoll,
        }
    }

    /// `MechBossSpawnersDropRule.ReportDroprates` (`:57-66`): the three
    /// spawner items at `0.0004 * the parent's rate`, then the chains at the
    /// rule's own rate; the dummy condition is added to the feed first.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let mut rates = feed.clone();
        rates.add_condition(Cond::MechanicalBossesDummy);
        let num = 0.0004f32;
        let drop_rate = num * rates.parent_droprate_chance;
        for item_id in [556, 544, 557] {
            drops.push(DropRateInfo {
                item_id,
                stack_min: 1,
                stack_max: 1,
                drop_rate,
                conditions: rates.conditions.clone(),
            });
        }
        report_chained_rules(self.chained_rules(), num, drops, &rates);
    }
}
impl_chains!(MechBossSpawnersDropRule);

/// `FromOptionsWithoutRepeatsDropRule` (`FromOptionsWithoutRepeatsDropRule.cs`):
/// `dropCount` distinct picks — each iteration draws `Next(count)` over the
/// SHRINKING list and removes the hit (`:29-46`). The C# reuses an instance
/// field for the temp list; the port builds it per attempt (`Clear` +
/// `AddRange` reset it every call, so behavior is identical).
pub struct FromOptionsWithoutRepeatsDropRule {
    /// `.dropIds`.
    pub drop_ids: Vec<i32>,
    /// `.dropCount`.
    pub drop_count: i32,
    chains: Vec<ChainRule>,
}

impl FromOptionsWithoutRepeatsDropRule {
    /// The `(dropCount, options)` constructor (`:13-19`).
    pub fn new(drop_count: i32, options: &[i32]) -> Box<Self> {
        Box::new(Self {
            drop_count,
            drop_ids: options.to_vec(),
            chains: Vec::new(),
        })
    }
}

impl ItemDropRule for FromOptionsWithoutRepeatsDropRule {
    fn chained_rules(&self) -> &[ChainRule] {
        &self.chains
    }
    fn can_drop(&self, _info: &mut DropAttemptInfo) -> bool {
        // `FromOptionsWithoutRepeatsDropRule.CanDrop` (`:21-23`): `true`.
        true
    }
    fn try_dropping_item(
        &self,
        info: &mut DropAttemptInfo,
        out: &mut dyn DropSink,
    ) -> DropAttemptResult {
        // `TryDroppingItem` (`:25-46`): the temp list copies `dropIds`, then
        // `dropCount` iterations of `Next(list.Count)` over the SHRINKING
        // list — drop `list[index]` stack 1, `RemoveAt(index)` — breaking
        // when the list empties. Success always, even after the break.
        let mut available = self.drop_ids.clone();
        for _ in 0..self.drop_count {
            if available.is_empty() {
                break;
            }
            let index = info.rng.next_range(0, available.len() as i32);
            let item = available[index as usize];
            out.push(drop_request(item, 1, false), &mut *info.rng);
            available.remove(index as usize);
        }
        DropAttemptResult {
            state: DropResultState::Success,
        }
    }

    /// `FromOptionsWithoutRepeatsDropRule.ReportDroprates` (`:47-65`): the
    /// chance that at least one of the `dropCount` distinct picks lands is
    /// `1 - product((n-1)/n)` over the shrinking option count; every option
    /// is reported at that rate (stack 1). The chains report at rate 1.
    fn report_droprates(&self, drops: &mut Vec<DropRateInfo>, feed: &DropRateInfoChainFeed) {
        let mut num = self.drop_ids.len();
        let mut num2 = 1.0f32;
        let mut num3 = 0;
        while num3 < self.drop_count && num > 0 {
            num2 *= (num as f32 - 1.0) / num as f32;
            num3 += 1;
            num -= 1;
        }
        let drop_rate = (1.0 - num2) * feed.parent_droprate_chance;
        for &item_id in &self.drop_ids {
            drops.push(DropRateInfo {
                item_id,
                stack_min: 1,
                stack_max: 1,
                drop_rate,
                conditions: feed.conditions.clone(),
            });
        }
        report_chained_rules(self.chained_rules(), 1.0, drops, feed);
    }
}
impl_chains!(FromOptionsWithoutRepeatsDropRule);

// --- The remaining factories (`ItemDropRule.cs:15-115`) ----------------------

/// The `MasterModeCommonDrop` factory (`ItemDropRule.cs:25-28`) — a plain
/// `ByCondition(IsMasterMode)` gate.
pub fn master_mode_common_drop(item: i32) -> Box<dyn ItemDropRule> {
    by_condition(Cond::IsMasterMode, item, 1, 1, 1, 1)
}

/// The `MasterModeDropOnAllPlayers` factory (`ItemDropRule.cs:30-33`).
pub fn master_mode_drop_on_all_players(
    item: i32,
    chance_denominator: i32,
) -> Box<dyn ItemDropRule> {
    DropBasedOnMasterMode::new(
        DropNothing::new(),
        DropPerPlayerOnThePlayer::new(
            item,
            chance_denominator,
            1,
            1,
            Some(Box::new(Cond::IsMasterMode)),
        ),
    )
}

/// The `BossBagByCondition` factory (`ItemDropRule.cs:15-18`).
pub fn boss_bag_by_condition(condition: Cond, item: i32) -> Box<dyn ItemDropRule> {
    DropBasedOnExpertMode::new(
        DropNothing::new(),
        DropLocalPerClientAndResetsMoney::with_condition(item, 1, 1, 1, Box::new(condition)),
    )
}

/// The `WithRerolls` factory (`ItemDropRule.cs:35-38`).
pub fn with_rerolls(
    item: i32,
    rerolls: i32,
    chance_denominator: i32,
    min: i32,
    max: i32,
) -> Box<dyn ItemDropRule> {
    CommonDropWithRerolls::new(item, rerolls, chance_denominator, min, max)
}

/// The `ByCondition` factory (`ItemDropRule.cs:40-43`).
pub fn by_condition(
    condition: Cond,
    item: i32,
    chance_denominator: i32,
    min: i32,
    max: i32,
    chance_numerator: i32,
) -> Box<dyn ItemDropRule> {
    let mut rule =
        ItemDropWithCondition::new(Box::new(condition), item, chance_denominator, min, max);
    rule.chance_numerator = chance_numerator;
    rule
}

/// The `Food` factory (`ItemDropRule.cs:107-110`) — the NotFromStatue gate
/// (the `ItemID.Sets.IsFood` marking is the item registry's concern).
pub fn food(item: i32, chance_denominator: i32, min: i32, max: i32) -> Box<dyn ItemDropRule> {
    by_condition(Cond::NotFromStatue, item, chance_denominator, min, max, 1)
}

/// The `StatusImmunityItem` factory (`ItemDropRule.cs:112-115`).
pub fn status_immunity_item(item: i32, drops_out_of_x: i32) -> Box<dyn ItemDropRule> {
    expert_gets_rerolls(item, drops_out_of_x, 1)
}

/// The `ScalingWithOnlyBadLuck` factory (`ItemDropRule.cs:45-48`).
pub fn scaling_with_only_bad_luck(
    item: i32,
    chance_denominator: i32,
    min: i32,
    max: i32,
) -> Box<dyn ItemDropRule> {
    let mut rule = CommonDrop::new(item, chance_denominator, min, max);
    rule.bad_luck_only = true;
    rule
}

/// The `NotScalingWithLuck` factory (`ItemDropRule.cs:50-53`).
pub fn not_scaling_with_luck(
    item: i32,
    chance_denominator: i32,
    min: i32,
    max: i32,
) -> Box<dyn ItemDropRule> {
    let mut rule = CommonDrop::new(item, chance_denominator, min, max);
    rule.uses_luck = false;
    rule
}

/// The `OneFromOptionsNotScalingWithLuck` factory (`ItemDropRule.cs:55-58`).
pub fn one_from_options_not_scaling_with_luck(
    chance_denominator: i32,
    options: &[i32],
) -> Box<dyn ItemDropRule> {
    let mut rule = OneFromOptionsDrop::new(chance_denominator, options);
    rule.uses_luck = false;
    rule
}

/// The `NormalvsExpertNotScalingWithLuck` factory (`ItemDropRule.cs:92-95`).
pub fn normalvs_expert_not_scaling_with_luck(
    item: i32,
    denom_normal: i32,
    denom_expert: i32,
) -> Box<dyn ItemDropRule> {
    DropBasedOnExpertMode::new(
        not_scaling_with_luck(item, denom_normal, 1, 1),
        not_scaling_with_luck(item, denom_expert, 1, 1),
    )
}

/// The `NormalvsExpertOneFromOptions` factory (`ItemDropRule.cs:102-105`).
pub fn normalvs_expert_one_from_options(
    denom_normal: i32,
    denom_expert: i32,
    options: &[i32],
) -> Box<dyn ItemDropRule> {
    DropBasedOnExpertMode::new(
        one_from_options(denom_normal, options),
        one_from_options(denom_expert, options),
    )
}

/// The `NormalvsExpertOneFromOptionsNotScalingWithLuck` factory
/// (`ItemDropRule.cs:97-100`).
pub fn normalvs_expert_one_from_options_not_scaling_with_luck(
    denom_normal: i32,
    denom_expert: i32,
    options: &[i32],
) -> Box<dyn ItemDropRule> {
    DropBasedOnExpertMode::new(
        one_from_options_not_scaling_with_luck(denom_normal, options),
        one_from_options_not_scaling_with_luck(denom_expert, options),
    )
}

#[cfg(test)]
mod report_tests {
    use super::*;

    #[test]
    fn the_common_drop_reports_its_rate_and_stacks() {
        // `CommonDrop.ReportDroprates` (`CommonDrop.cs:50-56`): the rate
        // `(numerator / denominator) * the parent's rate`.
        let mut drops = Vec::new();
        let rule = CommonDrop::new(23, 1, 1, 2);
        rule.report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0].item_id, 23);
        assert_eq!((drops[0].stack_min, drops[0].stack_max), (1, 2));
        assert!((drops[0].drop_rate - 1.0).abs() < 1e-6);

        // A half-chance rule under the parent's rate 0.5 → 0.25.
        let mut drops = Vec::new();
        let rule = CommonDrop::new(23, 2, 1, 1);
        rule.report_droprates(&mut drops, &DropRateInfoChainFeed::new(0.5));
        assert!((drops[0].drop_rate - 0.25).abs() < 1e-6);
    }

    #[test]
    fn the_rerolls_report_the_at_least_one_chance() {
        // `CommonDropWithRerolls.ReportDroprates` tries every roll:
        // `1 - (1 - 1/denominator)^(rerolls + 1)` (`CommonDropWithRerolls.cs`).
        let mut drops = Vec::new();
        let rule = CommonDropWithRerolls::new(23, 2, 2, 1, 1);
        rule.report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        // 1 - (1 - 1/2)^(2+1) = 0.875
        assert!((drops[0].drop_rate - 0.875).abs() < 1e-6, "{:?}", drops);
    }

    #[test]
    fn the_options_rule_splits_the_rate_over_the_options() {
        // `OneFromOptionsDropRule.ReportDroprates`: each option gets the
        // shared rate `(1 / the option count) * the rule's own rate`.
        let mut drops = Vec::new();
        let rule = OneFromOptionsDrop::new(1, &[23, 24]);
        rule.report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(drops.len(), 2);
        assert_eq!(drops[0].item_id, 23);
        assert_eq!(drops[1].item_id, 24);
        assert!((drops[0].drop_rate - 0.5).abs() < 1e-6);
    }

    #[test]
    fn hidden_chains_are_skipped_in_the_drop_report() {
        // `Chains.cs:24-30`, `:50-56`, `:76-82`: `if (!hideLootReport)` skips
        // the chained rule's `ReportDroprates` for all three chain attempts.
        let mut drops = Vec::new();
        let rule = chain_on_success_hidden(
            CommonDrop::new(1835, 1, 1, 1),
            CommonDrop::new(1836, 1, 30, 60),
        );
        rule.report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0].item_id, 1835);

        // Control: without `hideLootReport` the chained row is reported.
        let mut drops = Vec::new();
        let rule = chain_on_success(
            CommonDrop::new(1835, 1, 1, 1),
            CommonDrop::new(1836, 1, 30, 60),
        );
        rule.report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(
            drops.iter().map(|d| d.item_id).collect::<Vec<_>>(),
            vec![1835, 1836]
        );

        // The other two chain kinds honour the same flag.
        let mut drops = Vec::new();
        let rule = chain_on_failed_roll_hidden(
            CommonDrop::new(1, 10, 1, 1),
            CommonDrop::new(2, 1, 1, 1),
        );
        rule.report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(drops.len(), 1);
        let mut drops = Vec::new();
        let rule = chain_on_failed_conditions_hidden(
            CommonDrop::new(1, 10, 1, 1),
            CommonDrop::new(2, 1, 1, 1),
        );
        rule.report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(drops.len(), 1);
    }

    #[test]
    fn the_database_reports_the_rows_of_one_npc() {
        // `BestiaryDatabase.ExtractDropsForNPC` (`BestiaryDatabase.cs:70-88`).
        let mut db = ItemDropDatabase::new();
        db.register_to_npc(1, CommonDrop::new(23, 1, 1, 2));
        db.register_to_npc(2, CommonDrop::new(24, 4, 1, 1));
        // A global drop — `GetRulesForNPCID(npcId, includeGlobalDrops: false)`
        // (`BestiaryDatabase.cs:78`) leaves the globals out of the report.
        db.register_global(CommonDrop::new(999, 1, 1, 1));
        let rows = db.report_droprates(1);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].item_id, 23);
        let other = db.report_droprates(2);
        assert_eq!(other.len(), 1);
        assert_eq!(other[0].item_id, 24);
        assert!((other[0].drop_rate - 0.25).abs() < 1e-6);
    }

    #[test]
    fn report_rows_carry_the_rule_conditions() {
        // `DropBasedOnExpertMode.cs:46-55`: IsExpert / NotExpert.
        let mut drops = Vec::new();
        normalvs_expert(1309, 8000, 5600)
            .report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(drops.len(), 2);
        assert_eq!(drops[0].conditions, vec![Cond::IsExpert]);
        assert_eq!(drops[1].conditions, vec![Cond::NotExpert]);
        // `ItemDropWithConditionRule.cs:20-28`: AddCondition(condition).
        let mut drops = Vec::new();
        by_condition(Cond::IsHardmode, 5, 2, 1, 1, 1)
            .report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(drops[0].conditions, vec![Cond::IsHardmode]);
        // `LeadingConditionRule.cs:22-26` + `With` copies the list.
        let mut drops = Vec::new();
        chain_on_success(leading_condition(Cond::RemixSeed), common(1325, 250, 1, 1))
            .report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0].conditions, vec![Cond::RemixSeed]);

        // c28565-c28568: `SlimeBodyItemDropRule.cs:118-121` and
        // `StatueMimicItemDropRule.cs:24-27` forward their chains at rate 1.
        let mut drops = Vec::new();
        chain_on_success(SlimeBodyItemDropRule::new(), common(1325, 2, 1, 1))
            .report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0].item_id, 1325);
        assert!((drops[0].drop_rate - 0.5).abs() < 1e-6);
        let mut drops = Vec::new();
        chain_on_success(StatueMimicItemDropRule::new(), common(1325, 2, 1, 1))
            .report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0].item_id, 1325);
        assert!((drops[0].drop_rate - 0.5).abs() < 1e-6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::s1_e_14_tests::{info_npc, ScriptRng};

    pub(super) fn info<'a>(rng: &'a mut dyn DropRng) -> DropAttemptInfo<'a> {
        DropAttemptInfo {
            rng,
            luck: 0.0,
            is_expert: false,
            is_master: false,
            active_players: 1,
            extra_gel: false,
            is_in_simulation: false,
            get_text_value: None,
            flags: LootFlags::default(),
            npc: LootNpc::default(),
            net_mode: 0,
            players: &[],
        }
    }

    #[test]
    fn common_drop_gate_and_stack_range() {
        // CommonDrop.TryDroppingItem: `RollLuck(denominator) < numerator` then
        // `Next(min, max + 1)` — both consume the same FastRandom stream.
        let mut rng = crate::tile_light::FastRandom::new(42);
        let rule = CommonDrop::new(23, 2, 1, 2);
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut info(&mut rng), &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].item, 23);
        assert!((1..=2).contains(&out[0].stack));
    }

    #[test]
    fn always_drop_rule_drops_the_exact_stack() {
        // denominator 1: `RollLuck(1)` = `Next(1)` = 0, `0 < 1` succeeds; the
        // stack roll still consumes the stream (the C# call order).
        let mut rng = crate::tile_light::FastRandom::new(7);
        let rule = CommonDrop::new(9, 1, 3, 3);
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut info(&mut rng), &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out[0].stack, 3);
    }

    #[test]
    fn failed_roll_fires_the_on_failed_roll_chain() {
        let mut rng = crate::tile_light::FastRandom::new(1);
        // A 100% gate never fails, so the chain must not run.
        let rule = CommonDrop::new(1, 1, 1, 1).on_failed_roll(CommonDrop::new(2, 1, 1, 1));
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut info(&mut rng), &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].item, 1);
        // A never-succeeding gate always chains into the fallback.
        let rule = CommonDrop::with_numerator(1, 1000, 1, 1, 0)
            .on_failed_roll(CommonDrop::new(2, 1, 1, 1));
        let mut out = Vec::new();
        resolve_rule(rule.as_ref(), &mut info(&mut rng), &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].item, 2);
    }

    #[test]
    fn success_fires_the_on_success_chain() {
        let mut rng = crate::tile_light::FastRandom::new(8);
        let rule = CommonDrop::new(1, 1, 1, 1).on_success(CommonDrop::new(2, 1, 1, 1));
        let mut out = Vec::new();
        resolve_rule(rule.as_ref(), &mut info(&mut rng), &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].item, out[1].item), (1, 2));
    }

    #[test]
    fn expert_mode_routes_to_the_expert_rule() {
        let rule =
            DropBasedOnExpertMode::new(CommonDrop::new(11, 1, 1, 1), CommonDrop::new(22, 1, 1, 1));
        let mut rng = crate::tile_light::FastRandom::new(5);
        let mut i = info(&mut rng);
        i.is_expert = true;
        let mut out = Vec::new();
        resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(out[0].item, 22);
        let mut rng = crate::tile_light::FastRandom::new(5);
        let mut out = Vec::new();
        resolve_rule(rule.as_ref(), &mut info(&mut rng), &mut out);
        assert_eq!(out[0].item, 11);
    }

    #[test]
    fn condition_gate_splits_fail_states() {
        // The condition failing inside the attempt reports
        // DoesntFillConditions, which fires OnFailedConditions chains.
        let mut rng = crate::tile_light::FastRandom::new(3);
        let rule = ItemDropWithCondition::new(Box::new(NeverTrue), 5, 1, 1, 1)
            .on_failed_conditions(CommonDrop::new(6, 1, 1, 1));
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut info(&mut rng), &mut out);
        assert_eq!(r.state, DropResultState::DoesntFillConditions);
        assert_eq!(out[0].item, 6);
    }

    #[test]
    fn rerolls_zero_matches_the_plain_common_drop_on_the_same_seed() {
        // rerolls = 0 -> one gate roll: identical outcomes to CommonDrop.
        let mut a = crate::tile_light::FastRandom::new(99);
        let mut b = crate::tile_light::FastRandom::new(99);
        let mut out_a = Vec::new();
        let mut out_b = Vec::new();
        let ra = resolve_rule(
            CommonDropWithRerolls::new(9, 0, 2, 1, 1).as_ref(),
            &mut info(&mut a),
            &mut out_a,
        );
        let rb = resolve_rule(
            CommonDrop::new(9, 2, 1, 1).as_ref(),
            &mut info(&mut b),
            &mut out_b,
        );
        assert_eq!(ra.state, rb.state);
        assert_eq!(out_a, out_b);
        // More rerolls: a valid stack range (1..=3) is drawn on the hit and
        // missed gates drop nothing. The first gate hits (0 < 1), short-
        // circuits the remaining rolls, then the stack roll asks Next(1, 4).
        let mut rng = ScriptRng::new(&[], &[0, 2]);
        let mut out_c = Vec::new();
        let rc = resolve_rule(
            CommonDropWithRerolls::new(9, 5, 2, 1, 3).as_ref(),
            &mut info_npc(&mut rng, LootNpc::default()),
            &mut out_c,
        );
        assert_eq!(rc.state, DropResultState::Success);
        assert_eq!(out_c.len(), 1);
        assert_eq!(out_c[0].stack, 2);
        assert_eq!(rng.ranges, [(0, 2), (1, 4)]);
        // All six gate rolls miss (rerolls + 1): FailedRandomRoll, no stack draw.
        let mut rng = ScriptRng::new(&[], &[1, 1, 1, 1, 1, 1]);
        let mut out_c = Vec::new();
        let rc = resolve_rule(
            CommonDropWithRerolls::new(9, 5, 2, 1, 3).as_ref(),
            &mut info_npc(&mut rng, LootNpc::default()),
            &mut out_c,
        );
        assert_eq!(rc.state, DropResultState::FailedRandomRoll);
        assert!(out_c.is_empty());
        assert_eq!(rng.ranges, [(0, 2); 6]);
    }

    #[test]
    fn drop_one_by_one_emits_the_chunk_shape() {
        let mut rng = crate::tile_light::FastRandom::new(13);
        let rule = DropOneByOne::new(
            502,
            DropOneByOneParams {
                chance_numerator: 1,
                chance_denominator: 1,
                min_drops_count: 2,
                max_drops_count: 3,
                min_stack_per_chunk_base: 1,
                max_stack_per_chunk_base: 2,
                bonus_min_per_player: 0,
                bonus_max_per_player: 0,
            },
        );
        let mut out = Vec::new();
        resolve_rule(rule.as_ref(), &mut info(&mut rng), &mut out);
        assert!((2..=3).contains(&out.len()));
        for req in &out {
            assert_eq!(req.item, 502);
            assert!(req.scattered, "DropOneByOne passes scattered: true");
            assert!((1..=2).contains(&req.stack));
        }
        // The per-player bonus widens the chunk range with 4 active players
        // (`DropOneByOne.cs:49-51`): min = 1 + 4*1 = 5, max = 2 + 4*2 = 10,
        // so each chunk's stack asks Next(5, 11).
        let bonus_rule = DropOneByOne::new(
            502,
            DropOneByOneParams {
                chance_numerator: 1,
                chance_denominator: 1,
                min_drops_count: 2,
                max_drops_count: 3,
                min_stack_per_chunk_base: 1,
                max_stack_per_chunk_base: 2,
                bonus_min_per_player: 1,
                bonus_max_per_player: 2,
            },
        );
        let mut rng = ScriptRng::new(&[], &[0, 2, 5, 10]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        i.active_players = 4;
        let mut out = Vec::new();
        resolve_rule(bonus_rule.as_ref(), &mut i, &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(out.iter().map(|req| req.stack).collect::<Vec<_>>(), vec![5, 10]);
        drop(i);
        assert_eq!(rng.ranges, [(0, 1), (2, 4), (5, 11), (5, 11)]);
    }

    #[test]
    fn gel_factory_doubles_stacks_under_the_extra_gel_seed() {
        // ItemDropRule.Gel: Common(23, d, min, max) vs
        // Common(23, d, min*2, max*2).
        let mut rng = crate::tile_light::FastRandom::new(21);
        let rule = gel(1, 1, 2);
        let mut i = info(&mut rng);
        i.extra_gel = true;
        let mut out = Vec::new();
        resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(out[0].item, 23);
        assert!((2..=4).contains(&out[0].stack));
    }

    #[test]
    fn boss_bag_requests_the_money_reset() {
        let rule = boss_bag(123);
        let mut rng = crate::tile_light::FastRandom::new(17);
        let mut i = info(&mut rng);
        i.is_expert = true;
        let mut out = Vec::new();
        resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(out[0].item, 123);
        assert!(out[0].resets_money);
        // c28545 — `CommonCode.DropItemLocalPerClientAndSetNPCMoneyTo0`
        // (`CommonCode.cs:25-33`): `noBroadcast: true` + `MakeInstanced` with
        // the default `interactionRequired: true`.
        assert!(out[0].instanced, "the boss bag is a per-client instanced drop");
        assert!(out[0].interaction_required);
        // Normal mode: the bag is DropNothing (no resets either).
        let mut rng = crate::tile_light::FastRandom::new(17);
        let mut out = Vec::new();
        resolve_rule(boss_bag(123).as_ref(), &mut info(&mut rng), &mut out);
        assert!(out.is_empty());
    }

    /// W4-f35 doc-sweep: the bag rule's gate is the PLAIN
    /// `info.rng.Next(chanceDenominator)` (`DropLocalPerClient...cs:24`),
    /// NOT `CommonDrop`'s `RollLuck` — the override drops the luck roll.
    /// At luck 1.0 the bag's stream consumption is IDENTICAL to luck 0
    /// (one gate draw + one stack draw), and the gate float is never read.
    #[test]
    fn w4_f35_boss_bag_gate_is_luck_free() {
        for luck in [0.0f32, 1.0, -0.7] {
            let mut rng = ScriptRng::new(&[], &[0, 1]);
            let mut i = DropAttemptInfo {
                luck,
                is_expert: true,
                ..info_npc(&mut rng, LootNpc::default())
            };
            let mut out = Vec::new();
            let r = resolve_rule(boss_bag(3318).as_ref(), &mut i, &mut out);
            assert_eq!(r.state, DropResultState::Success, "luck {luck}");
            assert_eq!(out.len(), 1);
            assert_eq!(out[0].item, 3318);
            assert!(out[0].resets_money);
            drop(i); // releases the rng borrow
            // Exactly the gate Next(0,1) + the stack Next(1,2) — no luck
            // float gate, no shrunk/widened extra draws. The ScriptRng's
            // float script is EMPTY: any `next_float` (the RollLuck gate)
            // would panic "script exhausted".
            assert_eq!(rng.ranges, [(0, 1), (1, 2)], "luck {luck}");
        }
    }

    /// W4-f35 doc-sweep: the master pet/mount rule
    /// (`DropPerPlayerOnThePlayer.cs:22-29` → `CommonCode.cs:35-58`)
    /// draws the stack ONCE as a call argument BEFORE the per-player
    /// gate (the C# argument-evaluation order), the gate is the PLAIN
    /// `rng.Next(denominator)` (no RollLuck), and the CommonCode tail
    /// zeroes `npc.value` even when every gate misses. The denominator
    /// is `_masterModeDropRng = 4` (`ItemDropDatabase.cs:15`).
    #[test]
    fn w4_f35_master_pet_draws_the_stack_before_the_gate() {
        // Gate HIT: stack draw first (1,2), then the gate (0,4) = 0.
        let mut rng = ScriptRng::new(&[], &[1, 0]);
        let mut i = DropAttemptInfo {
            is_master: true,
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(
            master_mode_drop_on_all_players(4797, 4).as_ref(),
            &mut i,
            &mut out,
        );
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].item, out[0].stack), (4797, 1));
        assert!(out[0].resets_money, "CommonCode.cs:57 zeroes npc.value");
        drop(i);
        // The STACK draw precedes the gate draw (the argument order).
        assert_eq!(rng.ranges, [(1, 2), (0, 4)]);

        // Gate MISS: the stack STILL draws (the argument is evaluated
        // before the call), the gate (0,4) = 3 misses, nothing drops —
        // but the money reset still fires (`CommonCode.cs:57`, signalled as
        // the item-less `{ item: 0, resets_money: true }` request,
        // loot.rs:2191-2203).
        let mut rng = ScriptRng::new(&[], &[1, 3]);
        let mut i = DropAttemptInfo {
            is_master: true,
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        resolve_rule(
            master_mode_drop_on_all_players(4797, 4).as_ref(),
            &mut i,
            &mut out,
        );
        assert_eq!(out.len(), 1, "only the money-reset request");
        assert_eq!((out[0].item, out[0].stack), (0, 0), "no item row");
        assert!(out[0].resets_money, "the 1/4 miss still zeroes npc.value");
        drop(i);
        assert_eq!(rng.ranges, [(1, 2), (0, 4)], "the stack drew anyway");

        // NOT master: the DropBasedOnMasterMode normal arm is
        // DropNothing — no draws at all.
        let mut rng = ScriptRng::new(&[], &[]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        resolve_rule(
            master_mode_drop_on_all_players(4797, 4).as_ref(),
            &mut i,
            &mut out,
        );
        assert!(out.is_empty());
        drop(i);
        assert!(rng.ranges.is_empty(), "the classic arm draws nothing");
    }

    /// W4-f35 LOOT FINAL: `SoulOfWhateverConditionCanDrop`
    /// (`Conditions.cs:1574-1607`) is a FULL gate, not a depth flag — the
    /// boss / DontDropDungeonKeysOrSouls / six-type refusals, the hardmode
    /// + lifeMax + friendly + value terms, then the classic depth band;
    /// the remix world IGNORES the depth term. Both soul conditions AND
    /// the gate (`SoulOfLight` `:853-860`, `SoulOfNight` `:827-838`).
    /// The gate draws NOTHING (an empty script proves it).
    #[test]
    fn w4_f35_soul_gate_is_the_full_condition_not_a_depth_flag() {
        // The healthy hardmode underground hallow kill: kind 6 (value 150,
        // lifeMax > 1), depth ok, hallow zone — SoulOfLight passes.
        let soul_npc = LootNpc {
            kind: 6,
            value: 150.0,
            life_max: 200,
            ..Default::default()
        };
        let soul_flags = LootFlags {
            hard_mode: true,
            soul_depth_ok: true,
            zone_hallow: true,
            zone_corrupt: true,
            ..Default::default()
        };
        let mut rng = ScriptRng::new(&[], &[]);
        let mut i = DropAttemptInfo {
            flags: soul_flags,
            ..info_npc(&mut rng, soul_npc)
        };
        assert!(Cond::SoulOfLight.can_drop(&mut i));
        assert!(Cond::SoulOfNight.can_drop(&mut i));
        drop(i);
        assert!(rng.ranges.is_empty(), "the gate draws nothing");

        // Each refusal term kills BOTH soul conditions on its own. A helper
        // builds the info from a (flags, npc) pair so every case is explicit
        // (no fn-pointer table over the lifetime-parameterized LootNpc).
        fn both_refuse(f: LootFlags, n: LootNpc<'static>, label: &str) {
            let mut rng = ScriptRng::new(&[], &[]);
            let mut i = DropAttemptInfo {
                flags: f,
                ..info_npc(&mut rng, n)
            };
            assert!(!Cond::SoulOfLight.can_drop(&mut i), "{label}");
            assert!(!Cond::SoulOfNight.can_drop(&mut i), "{label}");
        }
        both_refuse(
            soul_flags,
            LootNpc { is_boss: true, ..soul_npc },
            "boss (:1576-1578)",
        );
        both_refuse(
            soul_flags,
            LootNpc { dont_drop_keys: true, ..soul_npc },
            "DontDropDungeonKeysOrSouls (:1580)",
        );
        for kind in [1, 13, 14, 15, 121, 535] {
            both_refuse(
                soul_flags,
                LootNpc { kind, ..soul_npc },
                "the exempt type (:1584-1592)",
            );
        }
        both_refuse(
            LootFlags { hard_mode: false, ..soul_flags },
            soul_npc,
            "pre-hardmode (:1596/:1601)",
        );
        both_refuse(
            soul_flags,
            LootNpc { life_max: 1, ..soul_npc },
            "lifeMax <= 1",
        );
        both_refuse(
            soul_flags,
            LootNpc { friendly: true, ..soul_npc },
            "friendly",
        );
        both_refuse(
            soul_flags,
            LootNpc { value: 0.5, ..soul_npc },
            "value < 1",
        );
        both_refuse(
            LootFlags { soul_depth_ok: false, ..soul_flags },
            soul_npc,
            "above rockLayer (classic depth)",
        );

        // The remix world drops the DEPTH term only (`:1594-1600`): the
        // surface kill (depth false) passes; a pre-hardmode remix kill
        // still refuses.
        let mut rng = ScriptRng::new(&[], &[]);
        let mut i = DropAttemptInfo {
            flags: LootFlags {
                remix_seed: true,
                soul_depth_ok: false,
                ..soul_flags
            },
            ..info_npc(&mut rng, soul_npc)
        };
        assert!(Cond::SoulOfLight.can_drop(&mut i), "remix ignores depth");
        drop(i);
        let mut rng = ScriptRng::new(&[], &[]);
        let mut i = DropAttemptInfo {
            flags: LootFlags {
                remix_seed: true,
                soul_depth_ok: false,
                hard_mode: false,
                ..soul_flags
            },
            ..info_npc(&mut rng, soul_npc)
        };
        assert!(!Cond::SoulOfLight.can_drop(&mut i), "remix keeps hardmode");
        drop(i);

        // The zones AND the gate: hallow-only drops light, evil-only night.
        let mut rng = ScriptRng::new(&[], &[]);
        let mut i = DropAttemptInfo {
            flags: LootFlags {
                zone_corrupt: false,
                ..soul_flags
            },
            ..info_npc(&mut rng, soul_npc)
        };
        assert!(Cond::SoulOfLight.can_drop(&mut i));
        assert!(!Cond::SoulOfNight.can_drop(&mut i));
        drop(i);
    }

    /// W4-f35 LOOT FINAL: `Conditions.DownedPlantera` (`Conditions.cs:322`)
    /// reads `NPC.downedPlantBoss` — the SAME flag FirstTimeKillingPlantera
    /// (`:358`) inverts. The pre-final port read a second `downed_plantera`
    /// flag nothing ever set, so the 460/463/466/467/468 rows stayed dead
    /// after the first Plantera kill.
    #[test]
    fn w4_f35_downed_plantera_is_the_plant_boss_flag() {
        for downed in [false, true] {
            let mut rng = ScriptRng::new(&[], &[]);
            let mut i = DropAttemptInfo {
                flags: LootFlags {
                    downed_plant_boss: downed,
                    ..Default::default()
                },
                ..info_npc(&mut rng, LootNpc::default())
            };
            assert_eq!(Cond::DownedPlantera.can_drop(&mut i), downed);
            assert_eq!(
                Cond::FirstTimeKillingPlantera.can_drop(&mut i),
                !downed,
                "the two conditions are exact complements"
            );
        }
    }

    /// W4-f35 LOOT FINAL: the statue loot gate's two type tables
    /// (`ID/NPCID.cs:4799-4801`) and the gate's draw shape
    /// (`NPC.cs:79803-79806`): the early-mode refusal draws NOTHING, the
    /// rarity arm draws ONE NextFloat (a miss refuses, a hit passes), the
    /// no-interaction refusal still draws the float first (the `||` order),
    /// and a non-statue kill draws nothing.
    #[test]
    fn w4_f35_statue_gate_tables_and_draw_shape() {
        // The rarity table's rows (the 0.05 / 0.25 / 0.01 / 0.2 / 0 bands).
        assert_eq!(statue_spawned_drop_rarity(480), 0.05);
        assert_eq!(statue_spawned_drop_rarity(42), 0.05);
        assert_eq!(statue_spawned_drop_rarity(167), 0.25);
        assert_eq!(statue_spawned_drop_rarity(73), 0.01);
        assert_eq!(statue_spawned_drop_rarity(3), 0.2);
        assert_eq!(statue_spawned_drop_rarity(85), 0.0);
        assert_eq!(statue_spawned_drop_rarity(1), -1.0); // the slime: no row
        // The early-mode set (the six statue kinds).
        for k in [480, 82, 86, 170, 180, 171] {
            assert!(no_earlymode_loot_when_spawned_from_statue(k));
        }
        assert!(!no_earlymode_loot_when_spawned_from_statue(42));
        assert!(!no_earlymode_loot_when_spawned_from_statue(1));

        // The early-mode refusal: no draw (the empty float script).
        let mut rng = ScriptRng::new(&[], &[]);
        assert!(statue_loot_refused(&mut rng, true, 170, false, true));
        assert!(rng.ranges.is_empty());

        // The rarity arm: the float draws; 0.04 < 0.05 passes (with an
        // interaction), 0.05 >= 0.05 refuses (the C# `>=`).
        let mut rng = ScriptRng::new(&[0.04], &[]);
        assert!(!statue_loot_refused(&mut rng, true, 42, true, true));
        let mut rng = ScriptRng::new(&[0.05], &[]);
        assert!(statue_loot_refused(&mut rng, true, 42, true, true));

        // The no-interaction refusal: the float STILL draws first (the
        // `NextFloat() >= rarity || !AnyInteractions()` order), then the
        // interaction term refuses even on a passing float. Count the
        // `next_float` calls with a probe: a reversed `!any_interactions || ...`
        // short-circuit would skip the draw (0 calls) and fail here.
        struct FloatCounter<'a> {
            rng: &'a mut ScriptRng,
            floats: usize,
        }
        impl DropRng for FloatCounter<'_> {
            fn next_range(&mut self, min: i32, max: i32) -> i32 {
                self.rng.next_range(min, max)
            }
            fn next_float(&mut self) -> f32 {
                self.floats += 1;
                self.rng.next_float()
            }
        }
        let mut rng = ScriptRng::new(&[0.0], &[]);
        let mut probe = FloatCounter { rng: &mut rng, floats: 0 };
        assert!(statue_loot_refused(&mut probe, true, 42, true, false));
        assert_eq!(probe.floats, 1, "the float draws before !AnyInteractions");

        // The 0.0 rarity (the Mimic 85): any float >= 0 refuses.
        let mut rng = ScriptRng::new(&[0.0], &[]);
        assert!(statue_loot_refused(&mut rng, true, 85, true, true));

        // A non-statue kill and a no-row statue kill draw nothing.
        let mut rng = ScriptRng::new(&[], &[]);
        assert!(!statue_loot_refused(&mut rng, false, 170, false, false));
        let mut rng = ScriptRng::new(&[], &[]);
        assert!(!statue_loot_refused(&mut rng, true, 1, true, true));
    }

    #[test]
    fn database_registers_and_removes_per_net_id() {
        let mut db = ItemDropDatabase::new();
        let entry = db.register_to_multiple(&[1, -3], &|| CommonDrop::new(23, 1, 1, 2));
        db.register_to_npc(1, CommonDrop::new(99, 1, 1, 1));
        assert_eq!(db.rules_for_npc(1).len(), 2);
        assert_eq!(db.rules_for_npc(-3).len(), 1);
        assert_eq!(db.rules_for_npc(50).len(), 0);
        // `RegisterToMultipleNPCs` registers one shared entry
        // (`ItemDropDatabase.cs:83-90`): a value-equal rule is a different
        // object and is NOT removed (`List.Remove(entry)` is a reference
        // match, `:110-116`).
        let other = CommonDrop::new(23, 1, 1, 2);
        db.remove_from_multiple(&[1], &*other);
        assert_eq!(db.rules_for_npc(1).len(), 2);
        // The returned entry handle IS the registered object, so
        // `RemoveFromMultipleNPCs` removes it from every listed id.
        db.remove_from_multiple(&[1, -3], entry.as_ref());
        assert_eq!(db.rules_for_npc(1).len(), 1);
        assert_eq!(db.rules_for_npc(-3).len(), 0);
        let rows = db.report_droprates(1);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].item_id, 99);
    }

    #[test]
    fn right_nested_chains_are_serial_like_the_fluent_csharp() {
        // Chains.cs:93-97 returns `ruleToChain`, so C#
        // `root.OnSuccess(a).OnFailedRoll(b)` is the serial chain
        // root -> a -> b. The builder returns the parent, so the right-nested
        // form `chain_on_success(root, chain_on_failed_roll(a, b))` must
        // reach `b` after `a` fails; the old left-nested form attached both
        // as siblings on root and never ran `b` (AUDIT 3 c3095).
        let mut rng = crate::tile_light::FastRandom::new(21);
        let root = CommonDrop::new(1, 1, 1, 1);
        let a = CommonDrop::with_numerator(2, 1, 1, 1, 0);
        let b = CommonDrop::new(3, 1, 1, 1);
        let rule = chain_on_success(root, chain_on_failed_roll(a, b));
        let mut out = Vec::new();
        resolve_rule(rule.as_ref(), &mut info(&mut rng), &mut out);
        assert_eq!(
            out.iter().map(|d| d.item).collect::<Vec<_>>(),
            vec![1, 3],
            "a fails, so its OnFailedRoll chain b must fire"
        );

        // Control: the flattened sibling form leaves root's OnFailedRoll
        // sibling keyed on root's SUCCESS result, so it never fires.
        let mut rng = crate::tile_light::FastRandom::new(21);
        let root = CommonDrop::new(1, 1, 1, 1);
        let a = CommonDrop::with_numerator(2, 1, 1, 1, 0);
        let b = CommonDrop::new(3, 1, 1, 1);
        let rule = chain_on_failed_roll(chain_on_success(root, a), b);
        let mut out = Vec::new();
        resolve_rule(rule.as_ref(), &mut info(&mut rng), &mut out);
        assert_eq!(out.iter().map(|d| d.item).collect::<Vec<_>>(), vec![1]);
    }

    #[test]
    fn roll_luck_luck_zero_is_the_plain_roll() {
        // Luck.RollLuck with luck == 0: exactly one Next(range).
        let mut a = crate::tile_light::FastRandom::new(31);
        let mut b = crate::tile_light::FastRandom::new(31);
        let rolled = roll_luck(&mut a, 0.0, 100);
        let plain = b.next_range(0, 100);
        assert_eq!(rolled, plain);
        // Positive luck never leaves the range.
        let mut c = crate::tile_light::FastRandom::new(31);
        for _ in 0..50 {
            let v = roll_luck(&mut c, 1.0, 100);
            assert!((0..100).contains(&v));
        }
    }

    #[test]
    fn drop_money_splits_a_small_value_into_copper() {
        // ScriptRng-pinned (NPC.cs:80596-80720): the luck gate float, the
        // ±20-75 % spread draw = 0 -> 25.0, the six bonus-chain rolls all
        // miss, the copper split keeps count 25 (no shrink, Next(5) = 1).
        let mut rng = ScriptRng::new(&[0.0], &[0, 1, 1, 1, 1, 1, 1, 1]);
        let mut out = Vec::new();
        drop_money(&mut rng, 25.0, 0.0, false, false, 0.0, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].item, out[0].stack), (71, 25));
        assert_eq!(
            rng.ranges,
            [(-20, 76), (0, 2), (0, 4), (0, 8), (0, 16), (0, 32), (0, 64), (0, 5)]
        );

        // A hit on the first bonus chain: 25 x 1.05 = 26.25 -> 26 copper.
        let mut rng = ScriptRng::new(&[0.0], &[0, 0, 5, 1, 1, 1, 1, 1, 1]);
        let mut out = Vec::new();
        drop_money(&mut rng, 25.0, 0.0, false, false, 0.0, &mut out);
        assert_eq!((out[0].item, out[0].stack), (71, 26));

        // The copper >50 shrink (80706-80713): 100 copper, Next(5) == 0 and
        // Next(3) = 0 -> /1 stays 100, the second Next(5) = 1 misses.
        let mut rng = ScriptRng::new(&[0.0], &[0, 1, 1, 1, 1, 1, 1, 0, 0, 1]);
        let mut out = Vec::new();
        drop_money(&mut rng, 100.0, 0.0, false, false, 0.0, &mut out);
        assert_eq!((out[0].item, out[0].stack), (71, 100));
        assert_eq!(rng.ranges[7..], [(0, 5), (0, 3), (0, 5)]);
    }

    #[test]
    fn drop_money_makes_a_gold_coin_from_10000_copper() {
        // 10000 copper raised by the spread draw (-20..76 = 1) -> 10100 >
        // 10000: the gold tier (`NPC.cs:80675`) mints 1 gold (73), the 100
        // remainder becomes copper (71).
        let mut rng = ScriptRng::new(&[0.0], &[1, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
        let mut out = Vec::new();
        drop_money(&mut rng, 10_000.0, 0.0, false, false, 0.0, &mut out);
        let rows: Vec<(i32, i32)> = out.iter().map(|r| (r.item, r.stack)).collect();
        assert!(rows.iter().any(|&(item, _)| item == 73), "gold tier: {rows:?}");
        assert_eq!(rows, vec![(73, 1), (71, 100)]);

        // Exactly 10000 (spread draw 0): `num > 10000f` is false -> silver (72).
        let mut rng = ScriptRng::new(&[0.0], &[0, 1, 1, 1, 1, 1, 1, 1, 1]);
        let mut out = Vec::new();
        drop_money(&mut rng, 10_000.0, 0.0, false, false, 0.0, &mut out);
        let rows: Vec<(i32, i32)> = out.iter().map(|r| (r.item, r.stack)).collect();
        assert_eq!(rows, vec![(72, 100)]);

        // > 1_000_000 -> the platinum tier (74): 2_000_000 mints 2 coins.
        let mut rng = ScriptRng::new(&[0.0], &[0, 1, 1, 1, 1, 1, 1, 1]);
        let mut out = Vec::new();
        drop_money(&mut rng, 2_000_000.0, 0.0, false, false, 0.0, &mut out);
        let rows: Vec<(i32, i32)> = out.iter().map(|r| (r.item, r.stack)).collect();
        assert_eq!(rows, vec![(74, 2)]);
    }

    #[test]
    fn drop_money_two_luck_rolls_keep_the_best() {
        // luck 1.0: the gate `NextFloat() < 1.0` always passes, so TWO rolls
        // run (`NPC.cs:80596-80599`). Scripted spreads 20 (+20 % -> 30) and
        // 40 (+40 % -> 35); positive luck keeps the larger (35, 80647-80650),
        // negative the smaller (30, 80640-80645).
        let script = [20, 1, 1, 1, 1, 1, 1, 40, 1, 1, 1, 1, 1, 1, 1];
        let mut rng = ScriptRng::new(&[0.0], &script);
        let mut out = Vec::new();
        drop_money(&mut rng, 25.0, 1.0, false, false, 0.0, &mut out);
        let rows: Vec<(i32, i32)> = out.iter().map(|r| (r.item, r.stack)).collect();
        assert_eq!(rows, vec![(71, 35)]);
        assert_eq!(
            rng.ranges.iter().filter(|&&r| r == (-20, 76)).count(),
            2,
            "luck 1.0 takes two rolls"
        );

        let mut rng = ScriptRng::new(&[0.0], &script);
        let mut out = Vec::new();
        drop_money(&mut rng, 25.0, -1.0, false, false, 0.0, &mut out);
        let rows: Vec<(i32, i32)> = out.iter().map(|r| (r.item, r.stack)).collect();
        assert_eq!(rows, vec![(71, 30)]);
    }

    #[test]
    fn drop_money_blood_moon_rolls_the_bump() {
        // The blood-moon bump `1 + Next(101) * 0.01` (`NPC.cs:80632-80635`)
        // is drawn AFTER the six bonus chains: spread 0 -> 25 copper, chains
        // miss, Next(101) = 100 -> x2 = 50. Control without blood moon (no
        // Next(101) draw) stays 25.
        let mut rng = ScriptRng::new(&[0.0], &[0, 1, 1, 1, 1, 1, 1, 100, 1]);
        let mut out = Vec::new();
        drop_money(&mut rng, 25.0, 0.0, false, true, 0.0, &mut out);
        let rows: Vec<(i32, i32)> = out.iter().map(|r| (r.item, r.stack)).collect();
        assert_eq!(rows, vec![(71, 50)]);
        assert_eq!(rng.ranges[7], (0, 101), "the bump is drawn after the chains");

        let mut rng = ScriptRng::new(&[0.0], &[0, 1, 1, 1, 1, 1, 1, 1]);
        let mut out = Vec::new();
        drop_money(&mut rng, 25.0, 0.0, false, false, 0.0, &mut out);
        let rows: Vec<(i32, i32)> = out.iter().map(|r| (r.item, r.stack)).collect();
        assert_eq!(rows, vec![(71, 25)]);
    }

    #[test]
    fn try_dropping_walks_every_registered_rule() {
        // ItemDropResolver.TryDropping: each rule in the net id's list
        // resolves once.
        let mut db = ItemDropDatabase::new();
        db.register_to_npc(1, CommonDrop::new(10, 1, 1, 1));
        db.register_to_npc(1, CommonDrop::new(20, 1, 1, 1));
        let mut rng = crate::tile_light::FastRandom::new(2);
        let mut out = Vec::new();
        try_dropping(&db, 1, &mut info(&mut rng), &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].item, out[1].item), (10, 20));
    }

    /// DW-1.2: `DropRng for UnifiedRandom` replays the dotnet golden vectors
    /// through the trait object — the delegation adds no draws and reshapes
    /// nothing. The two vectors are the `unified_random` module's own
    /// `golden_next_range` / `golden_next_float_bits` prefixes (fresh seed-42
    /// stream each, as there).
    #[test]
    fn golden_drop_rng_for_unified_random_replays_the_csharp_vectors() {
        let range_expected: [i32; 8] = [16, 11, 11, 15, 11, 12, 17, 15];
        let mut through_trait: &mut dyn DropRng = &mut crate::UnifiedRandom::new(42);
        for (i, &want) in range_expected.iter().enumerate() {
            assert_eq!(
                DropRng::next_range(through_trait, 10, 20),
                want,
                "seed 42 Next(10,20) through the trait, draw {i}"
            );
        }

        let float_expected: [u32; 8] = [
            0x3f2b0906, 0x3e104a01, 0x3e0087de, 0x3f05d3e1, 0x3e2c7a05, 0x3e86728c, 0x3f3972d4,
            0x3f034ee8,
        ];
        let mut through_trait: &mut dyn DropRng = &mut crate::UnifiedRandom::new(42);
        for (i, &want) in float_expected.iter().enumerate() {
            assert_eq!(
                DropRng::next_float(through_trait).to_bits(),
                want,
                "seed 42 NextFloat through the trait, draw {i}"
            );
        }
    }

    /// W4-f32 DOC-SWEEP — `Conditions.SoulOfWhateverConditionCanDrop`
    /// (`Conditions.cs:1574-1607`): the shared soul gate. A worth-dropping
    /// hardmode hostile below the rock layer passes; bosses, the
    /// `DontDropDungeonKeysOrSouls` set (23), the 1/13/14/15/121/535
    /// exclusion list, lifeMax <= 1, friendlies, value < 1 and the
    /// above-rock-layer band all refuse. The remix seed drops the depth
    /// term (`:1594-1600`).
    #[test]
    fn soul_of_whatever_gate_matches_the_csharp() {
        // A fresh passing-shape info per check (the rng borrow is exclusive,
        // so each check owns its own stream — the gate draws nothing).
        fn good<'a>(rng: &'a mut dyn DropRng) -> DropAttemptInfo<'a> {
            let mut i = info(rng);
            i.flags.hard_mode = true;
            i.flags.soul_depth_ok = true;
            i.npc.kind = 6; // Eater of Souls — not on the exclusion list
            i.npc.life_max = 50;
            i.npc.value = 100.0;
            i
        }
        let mut rng = crate::tile_light::FastRandom::new(1);
        assert!(
            soul_of_whatever_can_drop(&good(&mut rng)),
            "the worth-dropping deep hostile"
        );
        // Boss refuses (`:1576`).
        let mut boss = good(&mut rng);
        boss.npc.is_boss = true;
        assert!(!soul_of_whatever_can_drop(&boss));
        // DontDropDungeonKeysOrSouls (23) refuses (`:1580`).
        let mut keys = good(&mut rng);
        keys.npc.dont_drop_keys = true;
        assert!(!soul_of_whatever_can_drop(&keys));
        // The exclusion list (`:1584-1592`).
        for id in [1, 13, 14, 15, 121, 535] {
            let mut ex = good(&mut rng);
            ex.npc.kind = id;
            assert!(!soul_of_whatever_can_drop(&ex), "type {id} excluded");
        }
        // Pre-hardmode refuses (`:1601`).
        let mut pre = good(&mut rng);
        pre.flags.hard_mode = false;
        assert!(!soul_of_whatever_can_drop(&pre));
        // lifeMax <= 1 refuses.
        let mut critter = good(&mut rng);
        critter.npc.life_max = 1;
        assert!(!soul_of_whatever_can_drop(&critter));
        // Friendly refuses.
        let mut friendly = good(&mut rng);
        friendly.npc.friendly = true;
        assert!(!soul_of_whatever_can_drop(&friendly));
        // value < 1 refuses.
        let mut worthless = good(&mut rng);
        worthless.npc.value = 0.0;
        assert!(!soul_of_whatever_can_drop(&worthless));
        // Above the rock layer refuses outside remix (`:1601`).
        let mut shallow = good(&mut rng);
        shallow.flags.soul_depth_ok = false;
        assert!(!soul_of_whatever_can_drop(&shallow));
        // The remix seed drops the depth term (`:1594-1600`).
        let mut remix = good(&mut rng);
        remix.flags.soul_depth_ok = false;
        remix.flags.remix_seed = true;
        assert!(soul_of_whatever_can_drop(&remix), "remix ignores the depth");
        // The zone gates: light needs hallow, night needs corrupt/crimson.
        let mut light = good(&mut rng);
        light.flags.zone_hallow = true;
        assert!(Cond::SoulOfLight.can_drop(&mut light));
        let mut light_no = good(&mut rng);
        light_no.flags.zone_hallow = false;
        assert!(!Cond::SoulOfLight.can_drop(&mut light_no));
        let mut night = good(&mut rng);
        night.flags.zone_corrupt = true;
        assert!(Cond::SoulOfNight.can_drop(&mut night));
        let mut night_crim = good(&mut rng);
        night_crim.flags.zone_crimson = true;
        assert!(Cond::SoulOfNight.can_drop(&mut night_crim));
        let mut night_no = good(&mut rng);
        night_no.flags.zone_corrupt = false;
        night_no.flags.zone_crimson = false;
        assert!(!Cond::SoulOfNight.can_drop(&mut night_no));
    }
}

/// The S1-E-14 phase tests — the four skipped rule classes and the two
/// conditions, each hand-traced against its C# body.
#[cfg(test)]
mod s1_e_14_tests {
    use super::*;

    /// A scripted rng for the draw-order pins: each call pops the next
    /// scripted value and records the requested `(min, max)` range, so the
    /// tests pin both the draw ORDER and the requested bounds.
    pub(super) struct ScriptRng {
        floats: std::collections::VecDeque<f32>,
        values: std::collections::VecDeque<i32>,
        pub(super) ranges: Vec<(i32, i32)>,
    }

    impl ScriptRng {
        pub(super) fn new(floats: &[f32], values: &[i32]) -> Self {
            Self {
                floats: floats.iter().copied().collect(),
                values: values.iter().copied().collect(),
                ranges: Vec::new(),
            }
        }
    }

    impl DropRng for ScriptRng {
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.ranges.push((min, max));
            self.values.pop_front().expect("script exhausted")
        }
        fn next_float(&mut self) -> f32 {
            self.floats.pop_front().expect("script exhausted")
        }
    }

    fn npc(kind: i32, ai1: f32) -> LootNpc<'static> {
        LootNpc {
            kind,
            ai: [0.0, ai1, 0.0, 0.0],
            ..Default::default()
        }
    }

    pub(super) fn info_npc<'a>(rng: &'a mut dyn DropRng, npc: LootNpc<'a>) -> DropAttemptInfo<'a> {
        DropAttemptInfo {
            rng,
            luck: 0.0,
            is_expert: false,
            is_master: false,
            active_players: 1,
            extra_gel: false,
            is_in_simulation: false,
            get_text_value: None,
            flags: LootFlags::default(),
            npc,
            net_mode: 0,
            players: &[],
        }
    }

    /// DW-1.1: every stack-table family pins its `(min, max)` and the
    /// `Next(min, max + 1)` draw — the stack equals the same-seed stream's
    /// own draw and exactly one draw is consumed (the streams re-align after
    /// the rule's single stack roll).
    #[test]
    fn s1_e_14_slime_table_pins_each_family_stack_range() {
        // (itemId, min, max) — one representative per C# switch arm
        // (`SlimeBodyItemDropRule.cs:35-116`).
        let families: [(i32, i32, i32); 11] = [
            (8, 5, 10),
            (166, 2, 6),
            (965, 20, 45),
            (11, 3, 13),
            (71, 50, 99),
            (72, 20, 99),
            (73, 1, 2),
            (4343, 2, 5),
            (2, 10, 25),
            (147, 2, 5),
            (5, 1, 1), // the default arm (item 5 is in no listed family)
        ];
        for (item, min, max) in families {
            let mut rng = crate::tile_light::FastRandom::new(77);
            let mut trace = crate::tile_light::FastRandom::new(77);
            let mut out = Vec::new();
            let mut i = info_npc(&mut rng, npc(1, item as f32));
            let r = resolve_rule(SlimeBodyItemDropRule::new().as_ref(), &mut i, &mut out);
            assert_eq!(r.state, DropResultState::Success, "item {item}");
            assert_eq!(out.len(), 1);
            assert_eq!(
                out[0],
                DropRequest {
                    item,
                    stack: out[0].stack,
                    scattered: false,
                    resets_money: false,
                    player_slot: None,
                    instanced: false,
                    interaction_required: false,
                }
            );
            assert!(
                (min..=max).contains(&out[0].stack),
                "item {item} stack {}",
                out[0].stack
            );
            // Exactly one draw: after the rule's stack roll both streams
            // produce the same next value.
            let _ = trace.next_range(min, max + 1);
            assert_eq!(
                rng.next_range(min, max + 1),
                trace.next_range(min, max + 1),
                "item {item}: one stack draw, then the streams re-align"
            );
        }
    }

    /// DW-1.1: the default family is exactly `1..1` — the stack is 1 for
    /// every seed, one draw consumed.
    #[test]
    fn s1_e_14_slime_default_family_drops_exactly_one() {
        for seed in [1, 9, 313] {
            let mut rng = crate::tile_light::FastRandom::new(seed);
            let mut out = Vec::new();
            let mut i = info_npc(&mut rng, npc(1, 37.0));
            let r = resolve_rule(SlimeBodyItemDropRule::new().as_ref(), &mut i, &mut out);
            assert_eq!(r.state, DropResultState::Success);
            assert_eq!(
                out[0],
                DropRequest {
                    item: 37,
                    stack: 1,
                    scattered: false,
                    resets_money: false,
                    player_slot: None,
                    instanced: false,
                    interaction_required: false,
                }
            );
        }
    }

    /// DW-1.1: the gates — a kind outside `SlimeCanContainItems`, an unset
    /// payload (`ai[1] == 0`) and out-of-range payloads refuse; the five set
    /// members pass; `ai[1] == ItemID.Count` refuses while `Count - 1` runs.
    #[test]
    fn s1_e_14_slime_gates_refuse_out_of_set_and_bad_ai() {
        // A non-slime kind refuses (DoesntFillConditions at the resolver).
        let mut rng = crate::tile_light::FastRandom::new(5);
        let mut out = Vec::new();
        let mut i = info_npc(&mut rng, npc(22, 8.0));
        let r = resolve_rule(SlimeBodyItemDropRule::new().as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::DoesntFillConditions);
        assert!(out.is_empty());
        // The five set members pass the kind gate (`ID/NPCID.cs:4795`).
        for kind in [1, 59, 147, 184, 537] {
            let mut rng = crate::tile_light::FastRandom::new(5);
            let mut i = info_npc(&mut rng, npc(kind, 8.0));
            let mut out = Vec::new();
            let r = resolve_rule(SlimeBodyItemDropRule::new().as_ref(), &mut i, &mut out);
            assert_eq!(r.state, DropResultState::Success, "kind {kind}");
        }
        // ai[1] == 0, negative and >= ItemID.Count refuse.
        for ai1 in [0.0, -1.0, ITEM_COUNT as f32, 7000.0] {
            let mut rng = crate::tile_light::FastRandom::new(5);
            let mut i = info_npc(&mut rng, npc(1, ai1));
            let mut out = Vec::new();
            let r = resolve_rule(SlimeBodyItemDropRule::new().as_ref(), &mut i, &mut out);
            assert_eq!(
                r.state,
                DropResultState::DoesntFillConditions,
                "ai[1] {ai1}"
            );
            assert!(out.is_empty());
        }
        // ai[1] == 6195 (Count - 1) runs: item 6195 is in no family → 1..1.
        let mut rng = crate::tile_light::FastRandom::new(5);
        let mut i = info_npc(&mut rng, npc(1, 6195.0));
        let mut out = Vec::new();
        let r = resolve_rule(SlimeBodyItemDropRule::new().as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(
            out[0],
            DropRequest {
                item: 6195,
                stack: 1,
                scattered: false,
                resets_money: false,
                player_slot: None,
                instanced: false,
                interaction_required: false,
            }
        );
    }

    /// DW-1.1: `TryDroppingItem` casts `(int)npc.ai[1]` — a fractional
    /// payload names the truncated item (5.9 → item 5, the default family).
    #[test]
    fn s1_e_14_slime_casts_ai1_to_the_item_id() {
        let mut rng = crate::tile_light::FastRandom::new(11);
        let mut i = info_npc(&mut rng, npc(1, 5.9));
        let mut out = Vec::new();
        let r = resolve_rule(SlimeBodyItemDropRule::new().as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out[0].item, 5);
        assert_eq!(out[0].stack, 1);
    }

    /// DW-1.1: the stack table is exhaustive — EVERY member id of every C#
    /// family asserts its range (a typo'd id cannot hide).
    #[test]
    fn s1_e_14_slime_family_table_is_exhaustive() {
        for item in [8] {
            assert_eq!(SlimeBodyItemDropRule::get_drop_info(item), (5, 10));
        }
        assert_eq!(SlimeBodyItemDropRule::get_drop_info(166), (2, 6));
        assert_eq!(SlimeBodyItemDropRule::get_drop_info(965), (20, 45));
        for item in [
            11, 12, 13, 14, 174, 364, 365, 366, 699, 700, 701, 702, 1104, 1105, 1106, 3347,
        ] {
            assert_eq!(
                SlimeBodyItemDropRule::get_drop_info(item),
                (3, 13),
                "item {item}"
            );
        }
        assert_eq!(SlimeBodyItemDropRule::get_drop_info(71), (50, 99));
        assert_eq!(SlimeBodyItemDropRule::get_drop_info(72), (20, 99));
        assert_eq!(SlimeBodyItemDropRule::get_drop_info(73), (1, 2));
        for item in [4343, 4344] {
            assert_eq!(
                SlimeBodyItemDropRule::get_drop_info(item),
                (2, 5),
                "item {item}"
            );
        }
        for item in [2, 3, 9, 150, 593, 751, 1103, 3081, 3086, 3609, 3610, 5395] {
            assert_eq!(
                SlimeBodyItemDropRule::get_drop_info(item),
                (10, 25),
                "item {item}"
            );
        }
        for item in [147, 314, 1124, 1125, 1345, 3736, 3737, 3738] {
            assert_eq!(
                SlimeBodyItemDropRule::get_drop_info(item),
                (2, 5),
                "item {item}"
            );
        }
    }

    /// DW-1.2: `WorldGen.StatueStyleToItem`'s map — the explicit arms, the
    /// two range arms, and the default arm (styles 2..42, 83+ and negatives).
    #[test]
    fn s1_e_14_statue_style_to_item_pins_the_map() {
        let pins: [(i32, i32); 26] = [
            (0, 360),
            (1, 52),
            (2, 438),
            (42, 478),
            (43, 1152),
            (44, 1153),
            (45, 1154),
            (46, 1408),
            (47, 1409),
            (48, 1410),
            (49, 1462),
            (50, 2672),
            (51, 3651),
            (62, 3662),
            (63, 3708),
            (75, 3720),
            (76, 4397),
            (77, 4360),
            (78, 4342),
            (79, 4466),
            (80, 5317),
            (81, 5318),
            (82, 5319),
            (83, 519), // 438 + 83 - 2
            (100, 536),
            (-1, 435), // 438 - 1 - 2
        ];
        for (style, item) in pins {
            assert_eq!(statue_style_to_item(style), item, "style {style}");
        }
    }

    /// DW-1.2: the statue rule drops the mapped item, stack 1, consuming no
    /// draw; the ai[1] gates refuse 0 and >= ItemID.Count.
    #[test]
    fn s1_e_14_statue_rule_drops_the_mapped_item_stack_1() {
        let mut rng = crate::tile_light::FastRandom::new(31);
        let mut trace = crate::tile_light::FastRandom::new(31);
        let mut i = info_npc(&mut rng, npc(690, 44.0));
        let mut out = Vec::new();
        let r = resolve_rule(StatueMimicItemDropRule::new().as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(
            out[0],
            DropRequest {
                item: 1153,
                stack: 1,
                scattered: false,
                resets_money: false,
                player_slot: None,
                instanced: false,
                interaction_required: false,
            }
        );
        // No roll: the stream stays at its first draw.
        assert_eq!(rng.next_range(0, 1000), trace.next_range(0, 1000));
        for ai1 in [0.0, ITEM_COUNT as f32] {
            let mut rng = crate::tile_light::FastRandom::new(31);
            let mut i = info_npc(&mut rng, npc(690, ai1));
            let mut out = Vec::new();
            let r = resolve_rule(StatueMimicItemDropRule::new().as_ref(), &mut i, &mut out);
            assert_eq!(
                r.state,
                DropResultState::DoesntFillConditions,
                "ai[1] {ai1}"
            );
            assert!(out.is_empty());
        }
    }

    fn mech_flags(d1: bool, d2: bool, d3: bool) -> LootFlags {
        LootFlags {
            hard_mode: true,
            downed_mech1: d1,
            downed_mech2: d2,
            downed_mech3: d3,
            ..Default::default()
        }
    }

    /// DW-1.3: the three arms roll IN ORDER over the scripted stream and the
    /// first hit short-circuits (the untouched scripted draws prove it); a
    /// downed boss's arm consumes NO draw.
    #[test]
    fn s1_e_14_mech_arms_roll_in_sequence_and_short_circuit() {
        let rule = MechBossSpawnersDropRule::new();
        // All three un-downed, rolls [0]: arm 1 wins (556), exactly one draw.
        let mut rng = ScriptRng::new(&[], &[0]);
        let mut i = DropAttemptInfo {
            flags: mech_flags(false, false, false),
            npc: LootNpc {
                value: 1.0,
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(
            out[0],
            DropRequest {
                item: 556,
                stack: 1,
                scattered: false,
                resets_money: false,
                player_slot: None,
                instanced: false,
                interaction_required: false,
            }
        );
        assert!(rng.values.is_empty());
        assert_eq!(rng.ranges, [(0, 2500)]);
        // Rolls [5, 0, 9]: arm 1 misses, arm 2 wins (544), two draws — the
        // third scripted draw stays untouched.
        let mut rng = ScriptRng::new(&[], &[5, 0, 9]);
        let mut i = DropAttemptInfo {
            flags: mech_flags(false, false, false),
            npc: LootNpc {
                value: 1.0,
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out[0].item, 544);
        assert_eq!(rng.values.len(), 1);
        // Rolls [5, 7, 0]: arm 3 wins (557), three draws.
        let mut rng = ScriptRng::new(&[], &[5, 7, 0]);
        let mut i = DropAttemptInfo {
            flags: mech_flags(false, false, false),
            npc: LootNpc {
                value: 1.0,
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out[0].item, 557);
        assert!(rng.values.is_empty());
        // Rolls [5, 7, 9]: all arms miss → FailedRandomRoll, three draws.
        let mut rng = ScriptRng::new(&[], &[5, 7, 9]);
        let mut i = DropAttemptInfo {
            flags: mech_flags(false, false, false),
            npc: LootNpc {
                value: 1.0,
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::FailedRandomRoll);
        assert!(out.is_empty());
        assert!(rng.values.is_empty());
        // Boss 1 downed: arm 1 consumes NO draw — the scripted [0] is arm 2's
        // roll and wins 544 with one draw total.
        let mut rng = ScriptRng::new(&[], &[0]);
        let mut i = DropAttemptInfo {
            flags: mech_flags(true, false, false),
            npc: LootNpc {
                value: 1.0,
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out[0].item, 544);
        assert!(rng.values.is_empty());
        // Bosses 1+2 downed: the [0] is arm 3's roll → 557, one draw.
        let mut rng = ScriptRng::new(&[], &[0]);
        let mut i = DropAttemptInfo {
            flags: mech_flags(true, true, false),
            npc: LootNpc {
                value: 1.0,
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out[0].item, 557);
        // Boss 1 downed, arms 2+3 miss their rolls [5, 7] → FailedRandomRoll
        // after exactly two draws (arm 1 never rolled).
        let mut rng = ScriptRng::new(&[], &[5, 7, 9]);
        let mut i = DropAttemptInfo {
            flags: mech_flags(true, false, false),
            npc: LootNpc {
                value: 1.0,
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::FailedRandomRoll);
        assert_eq!(rng.values.len(), 1);
    }

    /// DW-1.3: the `npc.value > 0 && hardMode && (!d1 || !d2 || !d3) &&
    /// !IsInSimulation` gate — each miss refuses without consuming a draw.
    #[test]
    fn s1_e_14_mech_gates_refuse_without_value_hardmode_or_standing_boss() {
        let rule = MechBossSpawnersDropRule::new();
        let cases: [(LootFlags, LootNpc<'static>, &str); 4] = [
            (
                mech_flags(false, false, false),
                LootNpc::default(),
                "value 0",
            ),
            (
                LootFlags {
                    hard_mode: false,
                    downed_mech1: false,
                    ..Default::default()
                },
                LootNpc {
                    value: 1.0,
                    ..Default::default()
                },
                "not hardmode",
            ),
            (
                mech_flags(true, true, true),
                LootNpc {
                    value: 1.0,
                    ..Default::default()
                },
                "all downed",
            ),
            (
                mech_flags(false, false, false),
                LootNpc {
                    value: 1.0,
                    ..Default::default()
                },
                "positive",
            ),
        ];
        for (flags, npc_fields, label) in cases {
            let mut rng = ScriptRng::new(&[], &[0]);
            let mut i = DropAttemptInfo {
                flags,
                npc: npc_fields,
                ..info_npc(&mut rng, LootNpc::default())
            };
            let mut out = Vec::new();
            let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
            if label == "positive" {
                assert_eq!(r.state, DropResultState::Success, "{label}");
                assert_eq!(out[0].item, 556);
            } else {
                assert_eq!(r.state, DropResultState::DoesntFillConditions, "{label}");
                assert!(out.is_empty(), "{label}");
                assert_eq!(rng.values.len(), 1, "{label}: no draw consumed");
            }
        }
        // The simulation refuses even a passing gate (`MechBossSpawnersDropRule.cs:20`).
        let mut rng = ScriptRng::new(&[], &[0]);
        let mut i = DropAttemptInfo {
            flags: mech_flags(false, false, false),
            npc: LootNpc {
                value: 1.0,
                ..Default::default()
            },
            is_in_simulation: true,
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::DoesntFillConditions);
    }

    /// DW-1.3: the rolls route through `Luck.RollLuck` — luck 0 is one plain
    /// `Next(0, 2500)`; luck 1.0 takes the shrunk path `(1250, 2500)` then
    /// `(0, shrunk)` and still hits on the scripted 0.
    #[test]
    fn s1_e_14_mech_rolls_through_luck() {
        // luck 1.0: the gate float 0.5 < 1.0 passes, the shrunk draw is 1300,
        // the final draw 0 hits → item 556 via the luck path.
        let mut rng = ScriptRng::new(&[0.5], &[1300, 0]);
        let mut i = DropAttemptInfo {
            luck: 1.0,
            flags: mech_flags(false, false, false),
            npc: LootNpc {
                value: 1.0,
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(MechBossSpawnersDropRule::new().as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out[0].item, 556);
        assert_eq!(rng.ranges, [(1250, 2500), (0, 1300)]);
    }

    /// DW-1.4: the remove-at-index order — each iteration draws
    /// `Next(count)` over the SHRINKING list and drops the hit.
    #[test]
    fn s1_e_14_without_repeats_removes_at_index_in_order() {
        // Draws [2, 0] over [100, 200, 300]: pick 300, remove → [100, 200];
        // pick 100 → out == [300, 100]. The requested ranges pin the
        // shrinking counts.
        let mut rng = ScriptRng::new(&[], &[2, 0]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let r = resolve_rule(
            FromOptionsWithoutRepeatsDropRule::new(2, &[100, 200, 300]).as_ref(),
            &mut i,
            &mut out,
        );
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].item, out[1].item), (300, 100));
        assert!(out
            .iter()
            .all(|req| req.stack == 1 && !req.scattered && !req.resets_money));
        assert_eq!(rng.ranges, [(0, 3), (0, 2)]);
        // Draws [0, 0]: pick 100, the list shrinks to [200, 300], pick 200.
        let mut rng = ScriptRng::new(&[], &[0, 0]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        resolve_rule(
            FromOptionsWithoutRepeatsDropRule::new(2, &[100, 200, 300]).as_ref(),
            &mut i,
            &mut out,
        );
        assert_eq!((out[0].item, out[1].item), (100, 200));
    }

    /// DW-1.4: `dropCount > options` breaks when the list empties — the
    /// exhausted attempt still reports Success and stops drawing.
    #[test]
    fn s1_e_14_without_repeats_breaks_when_options_exhausted() {
        let mut rng = ScriptRng::new(&[], &[1, 0]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let r = resolve_rule(
            FromOptionsWithoutRepeatsDropRule::new(5, &[100, 200]).as_ref(),
            &mut i,
            &mut out,
        );
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].item, out[1].item), (200, 100));
        // Exactly two draws: the empty-list iteration breaks before rolling.
        assert_eq!(rng.ranges, [(0, 2), (0, 1)]);
    }

    /// DW-1.4: Success always — `dropCount == 0` draws nothing; a single
    /// option drops once and breaks; `CanDrop` is unconditionally true.
    #[test]
    fn s1_e_14_without_repeats_always_succeeds_and_handles_zero_and_one() {
        let mut rng = ScriptRng::new(&[], &[]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let rule = FromOptionsWithoutRepeatsDropRule::new(0, &[100, 200]);
        assert!(rule.can_drop(&mut i));
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert!(out.is_empty());
        assert!(rng.ranges.is_empty());
        // One option, three requested: `Next(1)` is 0 → 700 once, then break.
        let mut rng = ScriptRng::new(&[], &[0]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let r = resolve_rule(
            FromOptionsWithoutRepeatsDropRule::new(3, &[700]).as_ref(),
            &mut i,
            &mut out,
        );
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out.len(), 1);
        assert_eq!(
            out[0],
            DropRequest {
                item: 700,
                stack: 1,
                scattered: false,
                resets_money: false,
                player_slot: None,
                instanced: false,
                interaction_required: false,
            }
        );
        assert_eq!(rng.ranges, [(0, 1)]);
    }

    /// DW-1.5: `Conditions.NamedNPC` — the given name must equal the
    /// localized needed key; `!HasGivenName` refuses BEFORE the lookup (the
    /// stub records how often it ran); an unwired lookup refuses.
    #[test]
    fn s1_e_14_named_npc_compares_given_name_to_localized_key() {
        let calls = std::cell::Cell::new(0u32);
        let text = |key: &str| {
            calls.set(calls.get() + 1);
            assert_eq!(key, "GuideNames.Andrew");
            String::from("Andrew")
        };
        let cond = NamedNPC::new("GuideNames.Andrew");
        // The guide named Andrew passes.
        let mut rng = crate::tile_light::FastRandom::new(1);
        let mut i = DropAttemptInfo {
            get_text_value: Some(&text),
            npc: LootNpc {
                given_name: Some("Andrew"),
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        assert!(cond.can_drop(&mut i));
        assert_eq!(calls.get(), 1);
        // A differently named guide refuses (the lookup ran).
        let mut rng = crate::tile_light::FastRandom::new(1);
        let mut i = DropAttemptInfo {
            get_text_value: Some(&text),
            npc: LootNpc {
                given_name: Some("Aaron"),
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        assert!(!cond.can_drop(&mut i));
        assert_eq!(calls.get(), 2);
        // No given name refuses BEFORE the lookup (`Conditions.cs:968-972`).
        let mut rng = crate::tile_light::FastRandom::new(1);
        let mut i = DropAttemptInfo {
            get_text_value: Some(&text),
            npc: LootNpc {
                given_name: None,
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        assert!(!cond.can_drop(&mut i));
        assert_eq!(calls.get(), 2);
        // An unwired lookup refuses (the engine's default).
        let mut rng = crate::tile_light::FastRandom::new(1);
        let mut i = DropAttemptInfo {
            npc: LootNpc {
                given_name: Some("Andrew"),
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        assert!(!cond.can_drop(&mut i));
        assert_eq!(calls.get(), 2);
    }

    /// DW-1.5: the RedHat Skeletron state machine — type 35 reads `ai[3]`,
    /// 36/32 read `localAI[3]`, 33 reads `ai[3]`, every other kind refuses
    /// regardless of the state (`NPC.cs:67535-67546`).
    #[test]
    fn s1_e_14_red_hat_skeletron_state_machine() {
        let cases: [(i32, f32, f32, bool); 10] = [
            // (type, ai[3], localAI[3], expected)
            (35, 1.0, 0.0, true),
            (35, 0.0, 1.0, false), // 35 reads ai, not localAI
            (35, 1.0, 1.0, true),
            (36, 0.0, 1.0, true),
            (36, 1.0, 0.0, false), // 36 reads localAI, not ai
            (32, 0.0, 1.0, true),
            (32, 1.0, 0.0, false), // 32 reads localAI, not ai
            (33, 1.0, 0.0, true),
            (33, 0.0, 1.0, false), // 33 reads ai, not localAI
            (22, 1.0, 1.0, false), // any other kind refuses
        ];
        for (kind, ai3, local3, expected) in cases {
            let mut rng = crate::tile_light::FastRandom::new(1);
            let npc = LootNpc {
                kind,
                ai: [0.0, 0.0, 0.0, ai3],
                local_ai: [0.0, 0.0, 0.0, local3],
                ..Default::default()
            };
            let mut i = info_npc(&mut rng, npc);
            assert_eq!(
                Cond::RedHatSkeletron.can_drop(&mut i),
                expected,
                "type {kind} ai[3] {ai3} localAI[3] {local3}"
            );
        }
    }

    /// c28561/c28563/c28564: `DropPerPlayerOnThePlayer.CanDrop`
    /// (`DropPerPlayerOnThePlayer.cs:13-20`) checks the optional condition
    /// before `TryDroppingItem`, and the non-server CommonCode arm
    /// (`CommonCode.cs:53-56`) takes exactly ONE `Next(chanceDenominator)`
    /// roll regardless of the active-player count (0 or 4 included).
    #[test]
    fn drop_per_player_condition_gates_can_drop_and_rolls_once() {
        let rule = DropPerPlayerOnThePlayer::new(
            4797,
            4,
            1,
            1,
            Some(Box::new(Cond::IsMasterMode)),
        );
        // Not master: `can_drop` refuses before any RNG draw.
        let mut rng = ScriptRng::new(&[], &[]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::DoesntFillConditions);
        assert!(out.is_empty());
        drop(i);
        assert!(rng.ranges.is_empty());

        // Master with 0/1/4 active players: stack draw + ONE gate draw.
        for players in [0u32, 1, 4] {
            let mut rng = ScriptRng::new(&[], &[1, 0]);
            let mut i = DropAttemptInfo {
                is_master: true,
                active_players: players,
                ..info_npc(&mut rng, LootNpc::default())
            };
            let mut out = Vec::new();
            resolve_rule(rule.as_ref(), &mut i, &mut out);
            assert_eq!(out.len(), 1, "players {players}");
            assert_eq!(out[0].item, 4797);
            drop(i);
            assert_eq!(rng.ranges, [(1, 2), (0, 4)], "players {players}");
        }
    }

    /// c28563: the `Main.netMode == 2` arm of
    /// `CommonCode.DropItemForEachInteractingPlayerOnThePlayer`
    /// (`CommonCode.cs:41-52`): the 255-slot walk only rolls for active
    /// `playerInteraction[i]` slots (slot ascending), skips non-interacting
    /// slots without a draw, and tags each hit with the player slot
    /// (`player.Center` drop); a zero-hit run still zeroes `npc.value`.
    #[test]
    fn drop_per_player_server_arm_walks_interacting_slots_only() {
        let rule = DropPerPlayerOnThePlayer::new(4797, 4, 1, 1, None);
        let players = [
            LootPlayer {
                slot: 2,
                center_x: 100.0,
                center_y: 200.0,
                interacted: true,
            },
            LootPlayer {
                slot: 5,
                center_x: 300.0,
                center_y: 400.0,
                interacted: false,
            },
            LootPlayer {
                slot: 7,
                center_x: 500.0,
                center_y: 600.0,
                interacted: true,
            },
        ];
        // Stack (1,2)=1; slot 2 gate (0,4)=0 hits; slot 5 skipped (no
        // draw); slot 7 gate (0,4)=3 misses. One drop on slot 2.
        let mut rng = ScriptRng::new(&[], &[1, 0, 3]);
        let mut i = DropAttemptInfo {
            net_mode: 2,
            players: &players,
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(
            out,
            vec![DropRequest {
                item: 4797,
                stack: 1,
                scattered: false,
                resets_money: true,
                player_slot: Some(2),
                instanced: false,
                interaction_required: false,
            }]
        );
        drop(i);
        assert_eq!(rng.ranges, [(1, 2), (0, 4), (0, 4)]);

        // No interacting slot: only the stack draw, the tail still zeroes
        // `npc.value` (item-less resets_money request).
        let mut rng = ScriptRng::new(&[], &[1]);
        let mut i = DropAttemptInfo {
            net_mode: 2,
            players: &players[1..2],
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(
            out,
            vec![DropRequest {
                item: 0,
                stack: 0,
                scattered: false,
                resets_money: true,
                player_slot: None,
                instanced: false,
                interaction_required: false,
            }]
        );
        drop(i);
        assert_eq!(rng.ranges, [(1, 2)]);
    }

    /// c28594: `OneFromRulesRule.TryDroppingItem`
    /// (`OneFromRulesRule.cs:33-49`) — the `Next(chanceDenominator) == 0`
    /// gate, then `Next(options.Length)` picks ONE option and resolves it as
    /// a nested rule. A gate miss is `FailedRandomRoll` after one draw; the
    /// rule returns `Success` even when the picked option fails its own gate.
    #[test]
    fn s1_e_14_one_from_rules_gate_pick_and_nested_resolve() {
        let rule = OneFromRulesRule::new(3, vec![common(100, 1, 1, 1), common(200, 1, 1, 1)]);
        // Gate miss: one draw Next(3), FailedRandomRoll, no option resolved.
        let mut rng = ScriptRng::new(&[], &[1]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::FailedRandomRoll);
        assert!(out.is_empty());
        assert_eq!(rng.ranges, [(0, 3)]);

        // Gate hit, pick 0: Next(3), then Next(2), then the chosen
        // CommonDrop's own gate Next(1) and stack Next(1, 2).
        let mut rng = ScriptRng::new(&[], &[0, 0, 0, 1]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].item, 100);
        assert_eq!(rng.ranges, [(0, 3), (0, 2), (0, 1), (1, 2)]);

        // Gate hit, pick 1: item 200, same four-draw shape.
        let mut rng = ScriptRng::new(&[], &[0, 1, 0, 1]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].item, 200);
        assert_eq!(rng.ranges, [(0, 3), (0, 2), (0, 1), (1, 2)]);

        // A picked LeadingConditionRule that fails its condition draws
        // nothing; the OneFromRulesRule still returns Success.
        let nested = OneFromRulesRule::new(
            1,
            vec![leading_condition(Cond::RemixSeed), common(200, 1, 1, 1)],
        );
        let mut rng = ScriptRng::new(&[], &[0, 0]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let r = resolve_rule(nested.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert!(out.is_empty());
        assert_eq!(rng.ranges, [(0, 1), (0, 2)]);
    }

    /// c28594: `OneFromRulesRule`'s own `OnSuccess` chain fires on both a
    /// gate hit and a picked option's failure (the rule returned Success),
    /// but not on a gate miss (FailedRandomRoll).
    #[test]
    fn s1_e_14_one_from_rules_chains_and_report() {
        let rule = chain_on_success(
            OneFromRulesRule::new(3, vec![common(100, 1, 1, 1), common(200, 1, 1, 1)]),
            common(999, 1, 1, 1),
        );
        // Gate miss: the OnSuccess chain must not fire.
        let mut rng = ScriptRng::new(&[], &[2]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::FailedRandomRoll);
        assert!(out.is_empty());
        assert_eq!(rng.ranges, [(0, 3)]);

        // Gate hit: option 100 resolves, then the OnSuccess chain drops 999.
        let mut rng = ScriptRng::new(&[], &[0, 0, 0, 1, 0, 1]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(
            out.iter().map(|d| d.item).collect::<Vec<_>>(),
            vec![100, 999]
        );
        assert_eq!(
            rng.ranges,
            [(0, 3), (0, 2), (0, 1), (1, 2), (0, 1), (1, 2)]
        );

        // `OneFromRulesRule.ReportDroprates` (`OneFromRulesRule.cs:51-60`):
        // each option reports at (1/options.Length) * (1/denominator), the
        // chains at 1/denominator.
        let report = chain_on_success(
            OneFromRulesRule::new(4, vec![common(100, 1, 1, 1), common(200, 2, 1, 1)]),
            common(999, 1, 1, 1),
        );
        let mut drops = Vec::new();
        report.report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(
            drops.iter().map(|d| d.item_id).collect::<Vec<_>>(),
            vec![100, 200, 999]
        );
        assert!((drops[0].drop_rate - 0.125).abs() < 1e-6, "{drops:?}");
        assert!((drops[1].drop_rate - 0.0625).abs() < 1e-6, "{drops:?}");
        assert!((drops[2].drop_rate - 0.25).abs() < 1e-6, "{drops:?}");
    }

    /// c28594: `LeadingConditionRule` (`LeadingConditionRule.cs:17-34`) —
    /// `CanDrop` = the condition; a false gate is `DoesntFillConditions`
    /// (TryDroppingItem and the OnSuccess chain never run), a true gate is a
    /// no-draw `Success` with the chain firing; the report adds the condition
    /// and scales the chain by 1.0 (`:22-26`).
    #[test]
    fn s1_e_14_leading_condition_gates_chains_and_report() {
        let rule = chain_on_success(leading_condition(Cond::IsHardmode), common(1325, 1, 1, 1));
        // False gate: DoesntFillConditions, chain does not fire, no draws.
        let mut rng = ScriptRng::new(&[], &[]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::DoesntFillConditions);
        assert!(out.is_empty());
        assert!(rng.ranges.is_empty());

        // True gate: Success with no draws of its own, then the chain's
        // CommonDrop gate + stack draws.
        let mut rng = ScriptRng::new(&[], &[0, 1]);
        let mut i = DropAttemptInfo {
            flags: LootFlags {
                hard_mode: true,
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].item, 1325);
        assert_eq!(rng.ranges, [(0, 1), (1, 2)]);

        // Report: condition added, chain at the parent's 0.25 * 1.0.
        let mut drops = Vec::new();
        rule.report_droprates(&mut drops, &DropRateInfoChainFeed::new(0.25));
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0].item_id, 1325);
        assert_eq!(drops[0].conditions, vec![Cond::IsHardmode]);
        assert!((drops[0].drop_rate - 0.25).abs() < 1e-6, "{drops:?}");
    }

    /// A10-0075: the real `DropBasedOnMasterAndExpertMode` routes
    /// master -> expert -> default and calls the routed leaf's `CanDrop`
    /// exactly twice (outer `CanDrop` + `ResolveRule(leaf)`), matching
    /// `DropBasedOnMasterAndExpertMode.cs:23-55` — the old nested emulation
    /// added a third call. Also pins the 3-way report conditions (`:57-71`).
    #[test]
    fn a10_0075_master_and_expert_routes_and_calls_leaf_can_drop_twice() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        struct CountingRule {
            item: i32,
            calls: Arc<AtomicUsize>,
            chains: Vec<ChainRule>,
        }
        impl AsChains for CountingRule {
            fn chains_mut(&mut self) -> &mut Vec<ChainRule> {
                &mut self.chains
            }
        }
        impl ItemDropRule for CountingRule {
            fn chained_rules(&self) -> &[ChainRule] {
                &self.chains
            }
            fn can_drop(&self, info: &mut DropAttemptInfo) -> bool {
                self.calls.fetch_add(1, Ordering::SeqCst);
                CommonDrop::new(self.item, 1, 1, 1).can_drop(info)
            }
            fn try_dropping_item(
                &self,
                info: &mut DropAttemptInfo,
                out: &mut dyn DropSink,
            ) -> DropAttemptResult {
                CommonDrop::new(self.item, 1, 1, 1).try_dropping_item(info, out)
            }
        }
        let counts: Vec<Arc<AtomicUsize>> =
            (0..3).map(|_| Arc::new(AtomicUsize::new(0))).collect();
        let leaf = |i: usize| -> Box<dyn ItemDropRule> {
            Box::new(CountingRule {
                item: 10 + i as i32,
                calls: Arc::clone(&counts[i]),
                chains: Vec::new(),
            })
        };
        let rule = DropBasedOnMasterAndExpertMode::new(leaf(0), leaf(1), leaf(2));
        for (is_master, is_expert, expected_item, expected_idx) in [
            (false, false, 10, 0usize),
            (false, true, 11, 1usize),
            (true, false, 12, 2usize),
            (true, true, 12, 2usize),
        ] {
            for c in &counts {
                c.store(0, Ordering::SeqCst);
            }
            let mut rng = crate::tile_light::FastRandom::new(5);
            let mut i = super::tests::info(&mut rng);
            i.is_master = is_master;
            i.is_expert = is_expert;
            let mut out = Vec::new();
            let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
            assert_eq!(r.state, DropResultState::Success);
            assert_eq!(out.len(), 1);
            assert_eq!(out[0].item, expected_item);
            for (idx, c) in counts.iter().enumerate() {
                let want = if idx == expected_idx { 2 } else { 0 };
                assert_eq!(
                    c.load(Ordering::SeqCst),
                    want,
                    "master={is_master} expert={is_expert} leaf={idx}"
                );
            }
        }

        // `ReportDroprates` (`:57-71`): master -> [IsMasterMode],
        // expert -> [NotMasterMode, IsExpert],
        // default -> [NotMasterMode, NotExpert].
        let report_rule = DropBasedOnMasterAndExpertMode::new(
            common(10, 1, 1, 1),
            common(11, 1, 1, 1),
            common(12, 1, 1, 1),
        );
        let mut drops = Vec::new();
        report_rule.report_droprates(&mut drops, &DropRateInfoChainFeed::new(1.0));
        assert_eq!(
            drops.iter().map(|d| d.item_id).collect::<Vec<_>>(),
            vec![12, 11, 10]
        );
        assert_eq!(drops[0].conditions, vec![Cond::IsMasterMode]);
        assert_eq!(
            drops[1].conditions,
            vec![Cond::NotMasterMode, Cond::IsExpert]
        );
        assert_eq!(
            drops[2].conditions,
            vec![Cond::NotMasterMode, Cond::NotExpert]
        );
    }

    /// A10-0077: the ported `Conditions.IsCrimson` / `IsCorruption` /
    /// `SkyblockIsNotUp` / `YoyosKraken` bodies match `Conditions.cs`.
    #[test]
    fn a10_0077_crimson_corruption_skyblock_not_up_and_kraken() {
        let mut rng = ScriptRng::new(&[], &[]);
        let mut crimson = DropAttemptInfo {
            flags: LootFlags {
                crimson_world: true,
                skyblock: true,
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        assert!(Cond::IsCrimson.can_drop(&mut crimson));
        assert!(!Cond::IsCorruption.can_drop(&mut crimson));
        assert!(!Cond::SkyblockIsNotUp.can_drop(&mut crimson));
        drop(crimson);
        let mut corruption = DropAttemptInfo {
            flags: LootFlags {
                crimson_world: false,
                skyblock: false,
                ..Default::default()
            },
            ..info_npc(&mut rng, LootNpc::default())
        };
        assert!(!Cond::IsCrimson.can_drop(&mut corruption));
        assert!(Cond::IsCorruption.can_drop(&mut corruption));
        assert!(Cond::SkyblockIsNotUp.can_drop(&mut corruption));
        drop(corruption);
        // YoyosKraken: hardmode + ZoneDungeon + downedPlantBoss + worth-dropping
        // NPC + not in simulation (`Conditions.cs:1204-1211`).
        let kraken_npc = LootNpc {
            life_max: 6,
            has_player_target: true,
            value: 1.0,
            ..Default::default()
        };
        let mut i = DropAttemptInfo {
            flags: LootFlags {
                hard_mode: true,
                zone_dungeon: true,
                downed_plant_boss: true,
                ..Default::default()
            },
            ..info_npc(&mut rng, kraken_npc)
        };
        assert!(Cond::YoyosKraken.can_drop(&mut i));
        i.flags.zone_dungeon = false;
        assert!(!Cond::YoyosKraken.can_drop(&mut i));
        i.flags.zone_dungeon = true;
        i.is_in_simulation = true;
        assert!(!Cond::YoyosKraken.can_drop(&mut i));
        drop(i);
        // CanShowItemDropInUI: IsCrimson / IsCorruption / SkyblockIsNotUp
        // mirror the world flags; YoyosKraken returns true
        // (`Conditions.cs:1213-1216`).
        let crimson_flags = LootFlags {
            crimson_world: true,
            skyblock: true,
            ..Default::default()
        };
        assert!(Cond::IsCrimson.can_show_item_drop_in_ui(
            &crimson_flags,
            false,
            false,
            false,
            0.0
        ));
        assert!(!Cond::IsCorruption.can_show_item_drop_in_ui(
            &crimson_flags,
            false,
            false,
            false,
            0.0
        ));
        assert!(!Cond::SkyblockIsNotUp.can_show_item_drop_in_ui(
            &crimson_flags,
            false,
            false,
            false,
            0.0
        ));
        assert!(Cond::YoyosKraken.can_show_item_drop_in_ui(
            &LootFlags::default(),
            false,
            false,
            false,
            0.0
        ));
    }

    /// C1088 / `CommonCode.cs:37-40`: an out-of-range item id returns before
    /// the per-player chance gate and before `npc.value = 0f`; only the stack
    /// call argument is evaluated. `DropItemLocalPerClientAndSetNPCMoneyTo0`
    /// (`CommonCode.cs:25-33`) likewise emits neither the drop nor the money
    /// reset for an invalid item id (its own gate + stack draws stay).
    #[test]
    fn a5_c1088_invalid_item_skips_gate_and_money_reset() {
        for item in [0, -1, ITEM_COUNT, ITEM_COUNT + 10] {
            // netMode != 2: stack draw only, no gate, no reset request.
            let rule = DropPerPlayerOnThePlayer::new(item, 1, 1, 1, None);
            let mut rng = ScriptRng::new(&[], &[1]);
            let mut i = info_npc(&mut rng, LootNpc::default());
            let mut out = Vec::new();
            let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
            assert_eq!(r.state, DropResultState::Success, "item {item}");
            assert!(out.is_empty(), "item {item}: no drop / no reset request");
            drop(i);
            assert_eq!(rng.ranges, [(1, 2)], "item {item}: only the stack draw");

            // Server arm with an interacting player: still nothing.
            let players = [LootPlayer {
                slot: 1,
                center_x: 0.0,
                center_y: 0.0,
                interacted: true,
            }];
            let mut rng = ScriptRng::new(&[], &[1]);
            let mut i = DropAttemptInfo {
                net_mode: 2,
                players: &players,
                ..info_npc(&mut rng, LootNpc::default())
            };
            let mut out = Vec::new();
            let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
            assert_eq!(r.state, DropResultState::Success, "item {item} server");
            assert!(out.is_empty(), "item {item} server: no request");
            drop(i);
            assert_eq!(rng.ranges, [(1, 2)], "item {item} server: only stack draw");

            // Boss-bag rule: its own gate + stack still draw, but no request.
            let bag = DropLocalPerClientAndResetsMoney::new(item, 1, 1, 1);
            let mut rng = ScriptRng::new(&[], &[0, 1]);
            let mut i = info_npc(&mut rng, LootNpc::default());
            let mut out = Vec::new();
            let r = resolve_rule(bag.as_ref(), &mut i, &mut out);
            assert_eq!(r.state, DropResultState::Success, "bag item {item}");
            assert!(out.is_empty(), "bag item {item}: no reset request");
            drop(i);
            assert_eq!(rng.ranges, [(0, 1), (1, 2)], "bag item {item}: gate + stack");
        }
        // The upper valid boundary (ITEM_COUNT - 1) still rolls and drops.
        let rule = DropPerPlayerOnThePlayer::new(ITEM_COUNT - 1, 1, 1, 1, None);
        let mut rng = ScriptRng::new(&[], &[1, 0]);
        let mut i = info_npc(&mut rng, LootNpc::default());
        let mut out = Vec::new();
        let r = resolve_rule(rule.as_ref(), &mut i, &mut out);
        assert_eq!(r.state, DropResultState::Success);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].item, ITEM_COUNT - 1);
        assert!(out[0].resets_money);
        drop(i);
        assert_eq!(rng.ranges, [(1, 2), (0, 1)]);
    }
}
