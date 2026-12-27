//! NPC buff storage and the DoT tick — the `NPC.buffType[20]` / `buffTime[20]`
//! engine (`NPC.AddBuff`, `NPC.DelBuff`), the per-tick buff block of
//! `UpdateNPC` (set flags → clear expired → apply DOTs) and the roster's
//! debuff immunities.
//!
//! Source map (all line numbers into `decompiled/Terraria/`):
//! - `NPC.maxBuffs = 20`: `NPC.cs:6205`; `buffType`/`buffTime`/`buffImmune`:
//!   `NPC.cs:6207-6211`; `lifeRegen`/`lifeRegenCount`: `NPC.cs:6261-6263`
//! - `NPC.AddBuff`: `NPC.cs:91190-91247`; `NPC.DelBuff`: `NPC.cs:91266-91287`;
//!   `NPC.FindBuffIndex`: `NPC.cs:91174-91188`
//! - the `UpdateNPC` buff block order: `NPC.cs:91607-91611` (flags reset → set
//!   flags → soul drain → clear expired → apply DOTs)
//! - `UpdateNPC_BuffSetFlags` (timer decrement + id→flag map): `NPC.cs:93227-93411`
//! - `UpdateNPC_BuffFlagsReset`: `NPC.cs:93413-93454`
//! - `UpdateNPC_BuffClearExpiredBuffs`: `NPC.cs:93152-93171`
//! - `UpdateNPC_BuffApplyDOTs` + `DOTTally`: `NPC.cs:92854-93036`, `NPC.cs:59-141`
//! - `NPC.GetHurtByDebuff`: `NPC.cs:93126-93150`
//! - debuff immunities: `NPC.cs:17862-17881`, `DataStructures/NPCDebuffImmunityData.cs`,
//!   `NPCID.Sets.DebuffImmunitySets` (`NPCID.cs:395`); the shimmer-353
//!   flag: `NPC.cs:17882` + `NPCID.Sets.ShimmerImmunity` (`NPCID.cs:4843`,
//!   W4-d6 residual 9)
//!
//! The Player-side chains live in `buffs.rs` (`Player.AddBuff` family); the C#
//! keeps the two chains separate (no fed/pet/melee stages, no
//! `DetermineBuffTimeToAdd` here) and so does the port.

use crate::buffs::{self, BUFF_ID_COUNT};
use crate::npc::NpcKind;

/// `NPC.maxBuffs` (`NPC.cs:6205`).
pub const NPC_MAX_BUFFS: usize = 20;

/// The per-tick buff flags of `UpdateNPC_BuffSetFlags` (`NPC.cs:93227-93411`),
/// restricted to the ids the ported systems consume. The C# keeps them as NPC
/// fields wiped by `UpdateNPC_BuffFlagsReset` (`NPC.cs:93413-93454`) at the
/// start of every tick; deriving them fresh each tick is equivalent.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NpcBuffFlags {
    /// buff 20 `Poisoned` (`NPC.cs:93243-93246`).
    pub poisoned: bool,
    /// buff 30 `Bleeding` (`NPC.cs:93251-93254`).
    pub bleeding: bool,
    /// buff 375 `Hemorrhage` (`NPC.cs:93255-93258`).
    pub hemorrhage: bool,
    /// buff 70 `Venom` (`NPC.cs:93259-93262`).
    pub venom: bool,
    /// buff 395 `PotentAcid` (`NPC.cs:93267-93270`).
    pub potent_acid: bool,
    /// buff 397 `ChlorophyteSpore` (`NPC.cs:93263-93266`).
    pub chlorophyte_spore: bool,
    /// buff 24 `OnFire` (`NPC.cs:93271-93278`).
    pub on_fire: bool,
    /// buff 323 `OnFire3` (`NPC.cs:93387-93390`).
    pub on_fire3: bool,
    /// buff 44 `Frostburn` (`NPC.cs:93299-93306`).
    pub on_frost_burn: bool,
    /// buff 324 `Frostburn2` (`NPC.cs:93391-93394`).
    pub on_frost_burn2: bool,
    /// buff 39 `CursedInferno` (`NPC.cs:93295-93298`).
    pub on_fire2: bool,
    /// buff 153 `ShadowFlame` (`NPC.cs:93331-93334`).
    pub shadow_flame: bool,
    /// buff 204 `Oiled` (`NPC.cs:93367-93370`).
    pub oiled: bool,
    /// buff 169 `Javelined` (`NPC.cs:93339-93342`) — the
    /// `AddStackedProjecitle(598, 3, 1)` DoT row (`NPC.cs:92913-92916`).
    javelined: bool,
    /// buff 337 `TentacleSpiked` (`NPC.cs:93343-93346`) — the
    /// `AddStackedProjecitle(971, 3, 1)` row (`NPC.cs:92917-92920`).
    tentacle_spiked: bool,
    /// buff 344 `BloodButchered` (`NPC.cs:93347-93350`) — the
    /// `AddStackedProjecitle(975, 4, 1)` row (`NPC.cs:92925-92928`).
    blood_butchered: bool,
    /// buff 183 `Celled` (`NPC.cs:93351-93354`) — the
    /// `AddStackedProjecitle(614, 20, 1)` row (`NPC.cs:92933-92936`).
    celled: bool,
    /// buff 189 `Daybreak` (`NPC.cs:93359-93362`) — the
    /// `AddStackedProjecitle(636, 100, 4)` row (`NPC.cs:92929-92932`).
    pub daybreak: bool,
    /// buff 186 `DryadBane` (`NPC.cs:93355-93358`) — the progression-scaled
    /// `Add(dps*2, dps/3)` row (`:92937-92941`, `GetDryadsBaneDamagePerSecond`
    /// `:93038-93103`). The dps rides the [`DryadBaneInput`] snapshot.
    pub dryad_bane: bool,
    /// buff 362 `markedByEelWhip` (`NPC.cs:93375-93378`) — the `Add(100, 50)`
    /// DoT row (`:92921-92924`).
    pub marked_by_eel_whip: bool,
    /// buff 398 `AcceleratePoisons` (`NPC.cs:93235-93238`).
    accelerate_poisons: bool,
    /// buff 137 `drippingSlime` (`NPC.cs:93311-93314`).
    pub dripping_slime: bool,
    /// buff 25 `Tipsy` (`NPC.cs:93247-93250`).
    pub tipsy: bool,
    /// buff 31 `Confused` (`NPC.cs:93291-93294`) — latched on `Npc::confused`.
    pub confused: bool,
    /// buff 36 `BrokenArmor` (`NPC.cs:93287-93290`).
    pub broken_armor: bool,
    /// buff 69 `Ichor` (`NPC.cs:93283-93286`).
    pub ichor: bool,
    /// buff 72 `Midas` (`NPC.cs:93279-93282`).
    pub midas: bool,
    /// buff 103 `Wet` (`NPC.cs:93307-93310`) — arms the
    /// `TryRemovingWaterPerishableEffects(false)` tail (`:93407-93410`).
    pub dripping: bool,
    /// buff 119 `LoveStruck` (`NPC.cs:93319-93322`).
    pub love_struck: bool,
    /// buff 120 `Stinky` (`NPC.cs:93323-93326`).
    pub stinky: bool,
    /// buff 165 `DryadWard` (`NPC.cs:93335-93338`).
    pub dryad_ward: bool,
    /// buff 203 `BetsysCurse` (`NPC.cs:93363-93366`).
    pub betsys_curse: bool,
    /// buff 310 `markedByScytheWhip` (`NPC.cs:93371-93374`).
    pub marked_by_scythe_whip: bool,
    /// buff 320 `drippingSparkleSlime` (`NPC.cs:93315-93318`).
    pub dripping_sparkle_slime: bool,
    /// buff 399 `blueLightning` (`NPC.cs:93379-93382`).
    pub blue_lightning: bool,
    /// buff 400 `redLightning` (`NPC.cs:93383-93386`).
    pub red_lightning: bool,
    /// buff 353 `Shimmering` (`NPC.cs:93395-93405`) - the immune-353 branch
    /// DELETES the buff mid-scan instead of setting this flag (verbatim
    /// `DelBuff(i)`, the shift-left skips the shifted-in slot this tick).
    pub shimmering: bool,
    /// buff 151 `SoulDrain` (`NPC.cs:93327-93330`) - the Spirit Flame's NPC flag
    /// (`UpdateNPC_SoulDrainDebuff`, `:92214-92242`).
    pub soul_drain: bool,
}

/// `DOTTally` (`NPC.cs:59-141`): one tick's sum of per-debuff `regenLoss`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct DotTally {
    life_regen_loss: i32,
    life_regen_loss_that_can_be_boosted: i32,
    expected_damage_per_second: i32,
    block_natural_regeneration: bool,
    /// `DOTTally.SuperNaturalLifeRegen` (`NPC.cs:71`): the regen the
    /// vampirism / `lavaWet` rows add back (`:92946-92960`), folded by
    /// [`Self::add_super_natural_regeneration`] from the [`NpcBuffContext`]
    /// snapshot; the `lifeRegen +=` consumer (`:92974`) is wired.
    super_natural_life_regen: i32,
}

impl DotTally {
    /// `DOTTally.Add` (`NPC.cs:80-88`).
    fn add(&mut self, regen_loss: i32, expected_amount_per_second: i32) {
        self.block_natural_regeneration = true;
        self.life_regen_loss += regen_loss;
        if self.expected_damage_per_second < expected_amount_per_second {
            self.expected_damage_per_second = expected_amount_per_second;
        }
    }

    /// `DOTTally.SupportAcceleration` (`NPC.cs:135-141`).
    fn support_acceleration(&mut self, regen_loss: i32, accelerate_poisons: bool) {
        if accelerate_poisons {
            self.life_regen_loss_that_can_be_boosted += regen_loss;
        }
    }

    /// `DOTTally.AddPoison` (`NPC.cs:90-94`).
    fn add_poison(&mut self, regen_loss: i32, expected: i32, accelerate_poisons: bool) {
        self.support_acceleration(regen_loss, accelerate_poisons);
        self.add(regen_loss, expected);
    }

    /// `DOTTally.AddBloodLoss` (`NPC.cs:96-100`).
    fn add_blood_loss(&mut self, regen_loss: i32, expected: i32, accelerate_poisons: bool) {
        self.support_acceleration(regen_loss, accelerate_poisons);
        self.add(regen_loss, expected);
    }

    /// `DOTTally.AddSuperNaturalRegeneration` (`NPC.cs:75-78`): the regen the
    /// `lavaWet`/slime rows add back.
    fn add_super_natural_regeneration(&mut self, amount: i32) {
        self.super_natural_life_regen += amount;
    }

    /// `DOTTally.AddFlamable` (`NPC.cs:102-114`): `drippingSlime` (buff 137)
    /// doubles the fire family, and the vampire-slime seed adds a flat `+16`
    /// (`type == 1 && ai[1] == 9f`, `NPC.cs:108-111`) — the [`NpcBuffContext`]
    /// snapshot carries the `type`/`ai[1]` pair. The port's own slime spawner
    /// writes that `ai[1]` under the vampirism micro-seed (`npc_ai_slime.rs:626-632`,
    /// mirroring `NPC.cs:61264-61267`).
    fn add_flamable(
        &mut self,
        mut regen_loss: i32,
        expected: i32,
        flags: &NpcBuffFlags,
        ctx: &NpcBuffContext,
    ) {
        if flags.dripping_slime {
            regen_loss *= 2;
        }
        if ctx.is_vampire_slime() {
            regen_loss += 16; // NPC.cs:108-111
        }
        self.support_acceleration(regen_loss, flags.accelerate_poisons);
        self.add(regen_loss, expected);
    }

    /// `DOTTally.AddStackedProjecitle` (`NPC.cs:116-133`) with the
    /// `Main.projectile[]` census handed in: `stacks` is the number of
    /// `active` projectiles of the requested type pinned to this NPC
    /// (`ai[0] == 1 && ai[1] == whoAmI`, the `:120-126` scan). Zero takes
    /// the `:127-130` one-stack fallback, exactly like the C#.
    fn add_stacked_projecitle(
        &mut self,
        stacks: i32,
        damage_per_second: i32,
        expected_damage_per_second_divider: i32,
    ) {
        let num = if stacks == 0 { 1 } else { stacks };
        self.add(
            num * 2 * damage_per_second,
            num * damage_per_second / expected_damage_per_second_divider,
        );
    }
}

/// The `Main.projectile[]` side of `DOTTally.AddStackedProjecitle`
/// (`NPC.cs:118-130`): per NPC slot, how many ACTIVE projectiles of each of
/// the five stacked-DoT types are pinned to it (`ai[0] == 1f &&
/// ai[1] == whoAmI`). Column order is [`crate::npc::Npc::dot_stacks`]'s: 598 the Bone
/// Javelin, 971 the Tentacle Spike, 975 the Blood Butcherer, 636 the
/// Daybreak and 614 the Stardust Cell shot.
///
/// The sim builds it ONCE per `UpdateNPCs` (`world_sim/npcs.rs`) — the C#
/// re-scans inside every NPC's `ApplyDOTs`, but no projectile of these types
/// spawns during the NPC pass (`UpdateProjectiles`, `Main.cs:18055`, is the
/// later phase), so the tick-start scan is the same count.
#[derive(Debug, Default, Clone)]
pub struct StackedDotCensus {
    counts: std::collections::HashMap<u16, [i32; 5]>,
}

impl StackedDotCensus {
    /// The five stacked-DoT projectile ids, in [`crate::npc::Npc::dot_stacks`] order.
    pub const IDS: [u16; 5] = [598, 971, 975, 636, 614];

    /// `NPC.cs:118-130` — the pin scan over the pool.
    pub fn scan(projectiles: &crate::projectile::ProjectilePool) -> Self {
        let mut counts: std::collections::HashMap<u16, [i32; 5]> =
            std::collections::HashMap::new();
        for p in projectiles.slots() {
            if !p.active || p.ai[0] != 1.0 {
                continue;
            }
            let col = match Self::IDS.iter().position(|&k| k == p.kind) {
                Some(c) => c,
                None => continue,
            };
            // `ai[1] == (float)whoAmI`: the NPC slot index, `-1`/negative
            // for the tile-stuck arm (`:11335`'s `ai[1] == -1`).
            if !(p.ai[1] >= 0.0) {
                continue;
            }
            let slot = p.ai[1] as u16;
            let entry = counts.entry(slot).or_insert([0; 5]);
            entry[col] += 1;
        }
        Self { counts }
    }

    /// The per-slot counts (the all-zero row for an NPC with no pins).
    pub fn get(&self, slot: usize) -> [i32; 5] {
        if slot > u16::MAX as usize {
            return [0; 5];
        }
        self.counts
            .get(&(slot as u16))
            .copied()
            .unwrap_or([0; 5])
    }

    /// The count for one projectile id (`NPC.cs:127-130`'s fallback is the
    /// caller's `add_stacked_projecitle`).
    pub fn count_for(stacks: &[i32; 5], projectile_id: i32) -> i32 {
        Self::IDS
            .iter()
            .position(|&k| i32::from(k) == projectile_id)
            .map_or(0, |c| stacks[c])
    }
}

/// A02-0013 / `NPC.cs:118-132`: the aiStyle-113 pins
/// (`AI_113_TargetSticker`, `Projectile.cs:41238-41577`) store their target
/// in `ai[1]` as the `Main.npc[]` index (`ai[1] = victimIndex`,
/// `Projectile.cs:13174`; `AI_113_UpdateDrawLayer` `:41590`; `StatusNPC`'s
/// pin-gated debuffs; the 614 chase shot `:41270`). In the C# those slots are
/// stable `whoAmI` values; the port's `App::npcs` is a compacting
/// `Vec<Npc>`, so every NPC removal shifts the indices. Call this right
/// after an NPC compaction with the pre-compaction `uid`s (`old_uids`) to
/// re-key the live pins (`ai[0] == 1f`, `Projectile.cs:41387`) and the
/// flying 614 chase shot (`ai[0] == 0f && type == 614`, `:41270`) to the
/// live Vec indices. A pin whose target is gone is pointed at the dead-slot
/// sentinel `u16::MAX`, which fails the sticker's `num12 >= npcs.len()`
/// gate (`:41433-41436`) exactly like the C# inactive `Main.npc[num12]`
/// arm (`:41437-41449` -> Kill / card return).
pub(crate) fn remap_sticker_pins(
    projectiles: &mut crate::projectile::ProjectilePool,
    old_uids: &[u32],
    npcs: &[crate::npc::Npc],
) {
    if old_uids.is_empty() {
        return;
    }
    // `old index -> live index` (`u16::MAX` = the target is gone); the
    // `remap_npc_immunity` convention for default-uid (uid == 0) test NPCs
    // keeps the slot while it still exists.
    let map: Vec<u16> = old_uids
        .iter()
        .enumerate()
        .map(|(old_idx, &uid)| {
            if uid == 0 {
                return if old_idx < npcs.len() && npcs[old_idx].uid == 0 {
                    old_idx as u16
                } else {
                    u16::MAX
                };
            }
            npcs.iter()
                .position(|n| n.uid == uid)
                .filter(|&i| i < u16::MAX as usize)
                .map_or(u16::MAX, |i| i as u16)
        })
        .collect();
    for p in projectiles.slots_mut() {
        if !p.active || p.ai[1] < 0.0 {
            continue;
        }
        if !crate::projectile::proj_data(p.kind).is_some_and(|d| d.ai_style == 113) {
            continue;
        }
        // `ai[0] == 1` is the stuck pin; `ai[0] == 0` of the 614 shot carries
        // the chased target index. The other kinds' `ai[0] == 0` `ai[1]` is
        // the arc age (`Projectile.cs:41288`), and the 1024 card's
        // `ai[0] == 2` return flight no longer indexes an NPC.
        let is_target = p.ai[0] == 1.0
            || (p.ai[0] == 0.0 && p.kind == crate::projectile::STARDUST_CELL_MINION_SHOT);
        if !is_target {
            continue;
        }
        let old = p.ai[1] as usize;
        p.ai[1] = map.get(old).copied().unwrap_or(u16::MAX) as f32;
    }
}

/// The NPC identity the DoT pass reads (`NPC.cs:93273`, `:93301`,
/// `:92946-92960`, `:92942-92945`, `:92873-92876`, `:92991` and `AddFlamable`'s
/// `:108-111`): the C# tally dereferences `npc.type`, `npc.ai[1]`,
/// `npc.lavaWet`, `npc.realLife`, `npc.immortal` and `Main.getGoodWorld` for
/// the vampire-slime clamps, the supernatural-regeneration rows, the soul-drain
/// carrier gate, the For the Worthy Torch Slime OnFire exclusion and the
/// immortal heal/drain gates. The buff engine owns no NPC, so the owner hands
/// this snapshot in: the live tick builds it from the NPC via
/// [`crate::npc::Npc::buff_context`] (`Npc::update_preamble_with`), while the
/// plain entry points pass the default (an ordinary life-owning NPC with every
/// gate off).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct NpcBuffContext {
    /// The C# `NPC.type` (the roster's `cs_id`).
    pub npc_type: i32,
    /// `NPC.ai[1]` — the vampire-slime marker is `9f` (`:93273`/`:93301`), the
    /// Torch Slime marker is `8f` (`:92873`).
    pub ai1: f32,
    /// `NPC.lavaWet` — the Underworld-slime `:92946` gate.
    pub lava_wet: bool,
    /// `NPC.realLife != -1` — the soul-drain row applies only when the NPC
    /// owns its life (`:92942`); a chain head (`realLife = whoAmI`,
    /// `NPC.cs:51765-51766`) and every linked segment skip it.
    /// [`crate::npc::Npc::has_real_life`] answers this (distinct from
    /// [`crate::npc::Npc::has_carrier`], the `StrikeNPC` routing predicate).
    pub has_carrier: bool,
    /// `Main.getGoodWorld` — the `onFire` row skips the For the Worthy Torch
    /// Slime (`type == 1 && ai[1] == 8f`, `NPC.cs:92873-92876`). The world's
    /// `SeedFlags::FOR_THE_WORTHY` answers this.
    pub get_good_world: bool,
    /// `NPC.immortal` (`NPC.cs:6259`) — gates the heal half's life writes
    /// (`:92991`) and, on the life pool `GetHurtByDebuff` drains, the
    /// subtraction (`:93137-93140`) and the kill (`:93142-93149`).
    /// `Npc.immortal` answers this.
    pub immortal: bool,
}

impl NpcBuffContext {
    /// `NPC.cs:93273-93276`/`:93301-93304`, `AddFlamable`'s `:108-111`: the
    /// vampire-slime seed (`type == 1 && ai[1] == 9f`) clamps OnFire/Frostburn
    /// to 60 ticks and adds `+16` regen loss.
    fn is_vampire_slime(&self) -> bool {
        self.npc_type == 1 && self.ai1 == 9.0
    }
}

/// The `Main.npc[num]` life pool `NPC.GetHurtByDebuff` (`NPC.cs:93132-93149`)
/// mutates: `num = whoAmI`, or `num = realLife` for a linked segment
/// (`:93132-93136`), i.e. the carrier that owns the segment's life
/// ([`crate::npc::Npc::carrier_index`]). `immortal` is that pool's
/// `NPC.immortal`, which suppresses both the subtraction (`:93137-93140`) and
/// the kill check (`:93142-93149`).
pub struct NpcDotLife<'a> {
    /// The pool's `life` (`NPC.cs:93139`).
    pub hp: &'a mut i32,
    /// The pool's `immortal` (`NPC.cs:93137`/`:93142`).
    pub immortal: bool,
    /// The pool's recorded strike side (`Npc::last_hit_dir`); reset to 0 on
    /// the `StrikeNPCNoInteraction(9999, 0f, 0)` kill (`hitDirection = 0`,
    /// `NPC.cs:93147`, which runs the argument-less `HitEffect()`).
    pub hit_dir: Option<&'a mut i32>,
}

/// The world-progression snapshot `NPC.GetDryadsBaneDamagePerSecond`
/// (`NPC.cs:93038-93103`) reads: thirteen downed-boss flags,
/// `Main.hardMode`, `Main.infectedSeed` and the
/// `GameDifficultyData.TownNPCDamageMultiplier` that
/// `GetAttackDamage_ForTownNPC` (`:7096-7099`) samples.
///
/// The `Default` is the fresh Classic world — exactly what the C# computes
/// there (`num = 4`, `num2 = 1f`, multiplier 1 → 4 dps). The live tick hands
/// in the world's snapshot: `Npc::dryad_bane_input` builds it from the world
/// and `Npc::update_preamble_with` passes it to the buff entry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DryadBaneInput {
    /// `Main.downedBoss1` / 2 / 3 (the Eye, Eater/Brain, Skeletron) — +0.1 each.
    pub downed_boss1: bool,
    pub downed_boss2: bool,
    pub downed_boss3: bool,
    /// `Main.downedQueenBee` — +0.1.
    pub downed_queen_bee: bool,
    /// `Main.hardMode` — +0.4.
    pub hard_mode: bool,
    /// The post-WoF bosses — +0.15 each.
    pub downed_queen_slime: bool,
    pub downed_mech1: bool,
    pub downed_mech2: bool,
    pub downed_mech3: bool,
    pub downed_plant: bool,
    pub downed_golem: bool,
    pub downed_cultist: bool,
    pub downed_empress: bool,
    pub downed_fishron: bool,
    /// `Main.infectedSeed` — doubles the base before the multiplier.
    pub infected_seed: bool,
    /// `GameDifficultyData.TownNPCDamageMultiplier.Sample(Main.Difficulty)`
    /// (`NPC.cs:7096-7099`): Journey 2 / Classic 1 / Expert 1.5 / Legendary 2
    /// (+1 FTW level).
    pub town_damage_multiplier: f32,
}

impl Default for DryadBaneInput {
    fn default() -> Self {
        Self {
            downed_boss1: false,
            downed_boss2: false,
            downed_boss3: false,
            downed_queen_bee: false,
            hard_mode: false,
            downed_queen_slime: false,
            downed_mech1: false,
            downed_mech2: false,
            downed_mech3: false,
            downed_plant: false,
            downed_golem: false,
            downed_cultist: false,
            downed_empress: false,
            downed_fishron: false,
            infected_seed: false,
            town_damage_multiplier: 1.0,
        }
    }
}

impl DryadBaneInput {
    /// `NPC.GetDryadsBaneDamagePerSecond` (`NPC.cs:93038-93103`): base 4,
    /// +0.1 per early boss, +0.4 hardmode, +0.15 per late boss, ×2 infected,
    /// then `GetAttackDamage_ForTownNPC`'s `(int)(normalDamage * multiplier)`
    /// truncation (`:7096-7099`).
    pub fn damage_per_second(&self) -> i32 {
        let mut num = 4i32;
        let mut num2 = 1.0f32;
        if self.downed_boss1 {
            num2 += 0.1;
        }
        if self.downed_boss2 {
            num2 += 0.1;
        }
        if self.downed_boss3 {
            num2 += 0.1;
        }
        if self.downed_queen_bee {
            num2 += 0.1;
        }
        if self.hard_mode {
            num2 += 0.4;
        }
        if self.downed_queen_slime {
            num2 += 0.15;
        }
        if self.downed_mech1 {
            num2 += 0.15;
        }
        if self.downed_mech2 {
            num2 += 0.15;
        }
        if self.downed_mech3 {
            num2 += 0.15;
        }
        if self.downed_plant {
            num2 += 0.15;
        }
        if self.downed_golem {
            num2 += 0.15;
        }
        if self.downed_cultist {
            num2 += 0.15;
        }
        if self.downed_empress {
            num2 += 0.15;
        }
        if self.downed_fishron {
            num2 += 0.15;
        }
        if self.infected_seed {
            num *= 2;
        }
        // `GetAttackDamage_ForTownNPC` (`NPC.cs:7096-7099`).
        (num as f32 * num2 * self.town_damage_multiplier) as i32
    }
}

/// The NPC's 20 buff slots plus the `buffImmune` table and the drain
/// accumulator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcBuffs {
    /// `NPC.buffType[20]` (`NPC.cs:6207`); 0 = empty slot.
    pub buff_type: [i32; NPC_MAX_BUFFS],
    /// `NPC.buffTime[20]`, in ticks (`NPC.cs:6209`).
    pub buff_time: [i32; NPC_MAX_BUFFS],
    /// `NPC.buffImmune[BuffID.Count]` (`NPC.cs:6211`).
    pub buff_immune: [bool; BUFF_ID_COUNT],
    /// `NPC.lifeRegenCount` (`NPC.cs:6263`): the ±120 damage/heal chunk
    /// accumulator carried between ticks.
    pub life_regen_count: i32,
    /// W4-c28: the `NPC.AddBuff` HOST `54` intent (`NPC.cs:91243-91246`):
    /// every accepted (type, time) pair queues one here at the write point;
    /// the immune/same-id/20-debuff rejections never reach it (the C# host
    /// send sits after the apply). The App-side drains
    /// (`netglue::drain_npc_buff_sends`, at the sim-pass tails + the 60 Hz
    /// net-step catch-all) send one full `54` list per touched NPC.
    /// NOT part of the buff state — the `54` reader's array writes never
    /// touch it.
    pub net_sends: Vec<(i32, i32)>,
    /// W4 B7/F3: the client `53` intent (`NPC.cs:91196-91199`). The C#
    /// client send sits immediately after the immune guard, BEFORE the
    /// same-id and 20-debuff rejection returns, so those two reject paths
    /// still report the attempt; every non-immune `add_buff` queues one
    /// here. The drain's client arm sends these and drops `net_sends` (a
    /// client never sends `54`); the host arm drops these (a host never
    /// sends `53`). NOT part of the buff state.
    pub client_sends: Vec<(i32, i32)>,
    /// F6/B6: the App's `Main.netMode` mirror (0 SP, 1 client, 2 host),
    /// stamped before the NPC pass (`world_sim::npcs::update_npcs`). The C#
    /// `UpdateNPC_BuffClearExpiredBuffs` returns on `netMode == 1`
    /// (`NPC.cs:93152-93157`) — a client keeps expired slots until the
    /// server's `54` — so [`Self::clear_expired_buffs`] reads it. Default 0
    /// (SP) keeps the sweep for every non-net caller/test.
    pub net_mode: u8,
    /// W4-c28: the host `54` latch. The C# sends the full buff list from two
    /// places that both produce the same body: the expired sweep's `flag`
    /// (`UpdateNPC_BuffClearExpiredBuffs`, `NPC.cs:93158-93170`) and a
    /// non-quiet `DelBuff` (`:91283-91286`, reached by the buff-353 immune
    /// mid-scan delete `:93399`, the town-shimmer removal `:92849` and the
    /// water strip `:94569`/`:94581`). The buff engine only mirrors the
    /// netMode for the expiry-sweep gate (see [`Self::net_mode`]), so both
    /// sites latch here and the App-side drain
    /// (`netglue::drain_npc_buff_sends`) sends one list host-only
    /// (`net_npc_sync::expired_buff_sweep` owns the role gate). NOT part of
    /// the buff state.
    pub expired_send: bool,
    /// `NPC.GetHurtByDebuff`'s DoT combat-text requests (`NPC.cs:93141`):
    /// `(amount, x, y, width, height)` in the struck NPC's truncated hitbox
    /// ([`Self::debuff_text_rect`]). The App drains these into
    /// `combat_text::spawn_amount` (`CombatText.LifeRegenNegative`,
    /// `dramatic: false`, `dot: true`) after the NPC pass. NOT part of the
    /// buff state.
    pub pending_debuff_texts: Vec<(i32, i32, i32, i32, i32)>,
    /// A02-0014 / `NPC.GetHurtByDebuff`'s `NPCDamageTracker.AddDamage(this,
    /// 255, amount)` (`NPC.cs:93128-93131`; `NPCDamageTracker.cs:213-228`):
    /// `(amount, life_before)` for every DoT chunk drained while
    /// `net_mode != 1`, queued BEFORE the life subtraction and outside the
    /// immortal gate (exactly like the C#), with `life_before` = the target
    /// pool's life at that moment (the C# `Math.Min(damage, npc.life)`).
    /// The App drain (`world_sim/npcs.rs`, beside `pending_debuff_texts`)
    /// resolves the calling NPC's `realLife` carrier and feeds
    /// `NpcDamageTrackerSet::add_damage` with owner 255. NOT part of the
    /// buff state.
    pub pending_dot_damage: Vec<(i32, i32)>,
    /// The calling NPC's `getRect()` rect (`(int)position.X`, `(int)position.Y`,
    /// `width`, `height`, `NPC.cs:93141`) for [`Self::pending_debuff_texts`];
    /// stamped by the tick owner ([`crate::npc::Npc::update_preamble_with`])
    /// before the buff tick. NOT part of the buff state.
    pub debuff_text_rect: [i32; 4],
}

impl Default for NpcBuffs {
    fn default() -> Self {
        Self {
            buff_type: [0; NPC_MAX_BUFFS],
            buff_time: [0; NPC_MAX_BUFFS],
            buff_immune: [false; BUFF_ID_COUNT],
            life_regen_count: 0,
            net_sends: Vec::new(),
            client_sends: Vec::new(),
            net_mode: 0,
            expired_send: false,
            pending_debuff_texts: Vec::new(),
            pending_dot_damage: Vec::new(),
            debuff_text_rect: [0; 4],
        }
    }
}

/// The roster's slice of `NPCID.Sets.DebuffImmunitySets` (`NPCID.cs:395`)
/// — each ported kind's `SpecificallyImmuneTo` list, keyed on the C#
/// `NPC.type` (the [`crate::npc::NpcKind::cs_id`] / WIRE_IDS mapping).
/// Kinds with a null or absent `DebuffImmunitySets` entry answer `&[]`, like
/// the C# else-branch (`NPC.cs:17862-17872`). The
/// `ImmuneToAllBuffsThatAreNotWhips` rows are modelled separately by
/// [`immune_to_all_buffs_that_are_not_whips`] and `ImmuneToWhips` by
/// [`whip_immune`] — both applied by `NpcBuffs::for_kind` in the C#
/// `ApplyToNPC` order. This table used to be a merge pile with dozens of
/// unreachable duplicate arms (the first arm silently won); it is now one
/// live arm per immunity set, regenerated from the C# dictionary.
fn debuff_immune_ids(kind: NpcKind) -> &'static [i32] {
    match kind {
        // `SpecificallyImmuneTo = [20]`
        NpcKind::AngryBones
        | NpcKind::AngryBonesBig
        | NpcKind::AngryBonesBigHelmet
        | NpcKind::AngryBonesBigMuscle
        | NpcKind::ArmoredSkeleton
        | NpcKind::BlackRecluse
        | NpcKind::BlackRecluseWall
        | NpcKind::BloodCrawler
        | NpcKind::BloodCrawlerWall
        | NpcKind::BlueArmoredBones
        | NpcKind::BlueArmoredBonesMace
        | NpcKind::BlueArmoredBonesNoPants
        | NpcKind::BlueArmoredBonesSword
        | NpcKind::BoneLee
        | NpcKind::BoneThrowingSkeleton
        | NpcKind::BoneThrowingSkeleton2
        | NpcKind::BoneThrowingSkeleton3
        | NpcKind::BoneThrowingSkeleton4
        | NpcKind::ChaosElemental
        | NpcKind::CorruptSlime
        | NpcKind::Crimslime
        | NpcKind::DesertScorpionWalk
        | NpcKind::DesertScorpionWall
        | NpcKind::DungeonSlime
        | NpcKind::FaceMonster
        | NpcKind::GreekSkeleton
        | NpcKind::HeadacheSkeleton
        | NpcKind::HoppinJack
        | NpcKind::IlluminantBat
        | NpcKind::IlluminantSlime
        | NpcKind::JungleCreeper
        | NpcKind::JungleCreeperWall
        | NpcKind::Lihzahrd
        | NpcKind::LihzahrdCrawler
        | NpcKind::MisassembledSkeleton
        | NpcKind::MotherSlime
        | NpcKind::PantlessSkeleton
        | NpcKind::RainbowSlime
        | NpcKind::RustyArmoredBonesAxe
        | NpcKind::RustyArmoredBonesFlail
        | NpcKind::RustyArmoredBonesSword
        | NpcKind::RustyArmoredBonesSwordNoArmor
        | NpcKind::SandSlime
        | NpcKind::Skeleton
        | NpcKind::SkeletonAlien
        | NpcKind::SkeletonArcher
        | NpcKind::SkeletonAstonaut
        | NpcKind::SkeletonCommando
        | NpcKind::SkeletonSniper
        | NpcKind::SkeletonTopHat
        | NpcKind::Slime
        | NpcKind::SlimeMasked
        | NpcKind::SlimeRibbonGreen
        | NpcKind::SlimeRibbonRed
        | NpcKind::SlimeRibbonWhite
        | NpcKind::SlimeRibbonYellow
        | NpcKind::SlimeSpiked
        | NpcKind::Slimer
        | NpcKind::SpikedJungleSlime
        | NpcKind::SporeSkeleton
        | NpcKind::SwampThing
        | NpcKind::TacticalSkeleton
        | NpcKind::UmbrellaSlime
        | NpcKind::UndeadMiner
        | NpcKind::WallCreeper
        | NpcKind::WallCreeperWall => &[20],
        // `SpecificallyImmuneTo = [31]`
        NpcKind::AncientDoom
        | NpcKind::AncientLight
        | NpcKind::Angler
        | NpcKind::AnglerFish
        | NpcKind::Antlion
        | NpcKind::Arapaima
        | NpcKind::ArmsDealer
        | NpcKind::BartenderUnconscious
        | NpcKind::Bird
        | NpcKind::BirdBlue
        | NpcKind::BirdRed
        | NpcKind::BlackDragonfly
        | NpcKind::BloodEelBody
        | NpcKind::BloodEelHead
        | NpcKind::BloodEelTail
        | NpcKind::BloodFeeder
        | NpcKind::BloodJelly
        | NpcKind::BloodNautilus
        | NpcKind::BloodSquid
        | NpcKind::BlueDragonfly
        | NpcKind::BlueJellyfish
        | NpcKind::BlueMacaw
        | NpcKind::BoundGoblin
        | NpcKind::BoundMechanic
        | NpcKind::BoundTownSlimeOld
        | NpcKind::BoundWizard
        | NpcKind::BrainOfCthulhu
        | NpcKind::BrainScrambler
        | NpcKind::BrainSuckler
        | NpcKind::Buggy
        | NpcKind::Bunny
        | NpcKind::BunnySlimed
        | NpcKind::BunnyXmas
        | NpcKind::BurningSphere
        | NpcKind::Butterfly
        | NpcKind::ChaosBall
        | NpcKind::ChaosBallTim
        | NpcKind::ChatteringTeethBomb
        | NpcKind::Clothier
        | NpcKind::Clown
        | NpcKind::CochinealBeetle
        | NpcKind::CorruptGoldfish
        | NpcKind::Corruptor
        | NpcKind::Crab
        | NpcKind::Crawdad
        | NpcKind::Crawdad2
        | NpcKind::CreatureFromTheDeep
        | NpcKind::Creeper
        | NpcKind::Crimera
        | NpcKind::CrimsonGoldfish
        | NpcKind::CultistArcherBlue
        | NpcKind::CultistArcherWhite
        | NpcKind::CultistDevote
        | NpcKind::CultistTablet
        | NpcKind::CyanBeetle
        | NpcKind::Cyborg
        | NpcKind::DD2Bartender
        | NpcKind::DD2DarkMage
        | NpcKind::DD2DarkMageT3
        | NpcKind::DD2DrakinT2
        | NpcKind::DD2DrakinT3
        | NpcKind::DD2EterniaCrystal
        | NpcKind::DD2GoblinBomberT1
        | NpcKind::DD2GoblinBomberT2
        | NpcKind::DD2GoblinBomberT3
        | NpcKind::DD2GoblinT1
        | NpcKind::DD2GoblinT2
        | NpcKind::DD2GoblinT3
        | NpcKind::DD2JavelinT1
        | NpcKind::DD2JavelinT2
        | NpcKind::DD2JavelinT3
        | NpcKind::DD2KoboldFlyerT2
        | NpcKind::DD2KoboldFlyerT3
        | NpcKind::DD2KoboldWalkerT2
        | NpcKind::DD2KoboldWalkerT3
        | NpcKind::DD2LightningBug
        | NpcKind::DD2OgreT2
        | NpcKind::DD2OgreT3
        | NpcKind::DD2WitherBeast
        | NpcKind::DD2WitherBeastT3
        | NpcKind::DD2WyvernT1
        | NpcKind::DD2WyvernT2
        | NpcKind::DD2WyvernT3
        | NpcKind::Dandelion
        | NpcKind::Deerclops
        | NpcKind::Demolitionist
        | NpcKind::Derpling
        | NpcKind::DetonatingBubble
        | NpcKind::DevourerBody
        | NpcKind::DevourerHead
        | NpcKind::DevourerTail
        | NpcKind::DiggerBody
        | NpcKind::DiggerHead
        | NpcKind::DiggerTail
        | NpcKind::Dolphin
        | NpcKind::Dryad
        | NpcKind::Duck
        | NpcKind::Duck2
        | NpcKind::DuckWhite
        | NpcKind::DuckWhite2
        | NpcKind::DukeFishron
        | NpcKind::DuneSplicerBody
        | NpcKind::DuneSplicerHead
        | NpcKind::DuneSplicerTail
        | NpcKind::DyeTrader
        | NpcKind::EaterOfSouls
        | NpcKind::ElfCopter
        | NpcKind::EmpressOfLight
        | NpcKind::EnchantedNightcrawler
        | NpcKind::ExplosiveBunny
        | NpcKind::EyeOfCthulhu
        | NpcKind::Firefly
        | NpcKind::Frog
        | NpcKind::FungiSpore
        | NpcKind::FungoFish
        | NpcKind::GemBunnyAmber
        | NpcKind::GemBunnyAmethyst
        | NpcKind::GemBunnyDiamond
        | NpcKind::GemBunnyEmerald
        | NpcKind::GemBunnyRuby
        | NpcKind::GemBunnySapphire
        | NpcKind::GemBunnyTopaz
        | NpcKind::GemSquirrelAmber
        | NpcKind::GemSquirrelAmethyst
        | NpcKind::GemSquirrelDiamond
        | NpcKind::GemSquirrelEmerald
        | NpcKind::GemSquirrelRuby
        | NpcKind::GemSquirrelSapphire
        | NpcKind::GemSquirrelTopaz
        | NpcKind::GiantShelly
        | NpcKind::GiantShelly2
        | NpcKind::GiantWormBody
        | NpcKind::GiantWormHead
        | NpcKind::GiantWormTail
        | NpcKind::GlowingSnail
        | NpcKind::Gnome
        | NpcKind::GoblinShark
        | NpcKind::GoblinSorcerer
        | NpcKind::GoblinTinkerer
        | NpcKind::GoldBird
        | NpcKind::GoldBunny
        | NpcKind::GoldButterfly
        | NpcKind::GoldDragonfly
        | NpcKind::GoldFrog
        | NpcKind::GoldGoldfish
        | NpcKind::GoldGoldfishWalker
        | NpcKind::GoldGrasshopper
        | NpcKind::GoldLadyBug
        | NpcKind::GoldMouse
        | NpcKind::GoldSeahorse
        | NpcKind::GoldWaterStrider
        | NpcKind::GoldWorm
        | NpcKind::Goldfish
        | NpcKind::GoldfishWalker
        | NpcKind::Golfer
        | NpcKind::Grasshopper
        | NpcKind::GrayCockatiel
        | NpcKind::Grebe
        | NpcKind::Grebe2
        | NpcKind::GreenDragonfly
        | NpcKind::GreenJellyfish
        | NpcKind::Grubby
        | NpcKind::Guide
        | NpcKind::HallowBoss
        | NpcKind::Harpy
        | NpcKind::HellButterfly
        | NpcKind::Herpling
        | NpcKind::Hungry
        | NpcKind::LacBeetle
        | NpcKind::LadyBug
        | NpcKind::Lavafly
        | NpcKind::LeechBody
        | NpcKind::LeechHead
        | NpcKind::LeechTail
        | NpcKind::LightningBug
        | NpcKind::LostGirl
        | NpcKind::Maggot
        | NpcKind::MagmaSnail
        | NpcKind::Mechanic
        | NpcKind::Medusa
        | NpcKind::Merchant
        | NpcKind::MoonLordCore
        | NpcKind::MoonLordFreeEye
        | NpcKind::MoonLordHand
        | NpcKind::MoonLordHead
        | NpcKind::MoonLordLeechBlob
        | NpcKind::Mothron
        | NpcKind::MothronEgg
        | NpcKind::MothronSpawn
        | NpcKind::Mouse
        | NpcKind::NebulaFloater
        | NpcKind::Nurse
        | NpcKind::OldMan
        | NpcKind::OrangeDragonfly
        | NpcKind::Orca
        | NpcKind::Owl
        | NpcKind::OwlMimic
        | NpcKind::Painter
        | NpcKind::PalworldCattivaDistressed
        | NpcKind::PalworldFoxsparksDistressed
        | NpcKind::PartyBunny
        | NpcKind::PartyGirl
        | NpcKind::Penguin
        | NpcKind::PenguinBlack
        | NpcKind::PinkJellyfish
        | NpcKind::Piranha
        | NpcKind::Pirate
        | NpcKind::PirateCaptain
        | NpcKind::Princess
        | NpcKind::PrismaticLacewing
        | NpcKind::Pufferfish
        | NpcKind::Pupfish
        | NpcKind::Rat
        | NpcKind::Raven
        | NpcKind::RedDragonfly
        | NpcKind::SandShark
        | NpcKind::SandsharkCorrupt
        | NpcKind::SandsharkCrimson
        | NpcKind::SandsharkHallow
        | NpcKind::SantaClaus
        | NpcKind::ScarletMacaw
        | NpcKind::Scorpion
        | NpcKind::ScorpionBlack
        | NpcKind::SeaSnail
        | NpcKind::SeaTurtle
        | NpcKind::Seagull
        | NpcKind::Seagull2
        | NpcKind::Seahorse
        | NpcKind::SeekerBody
        | NpcKind::SeekerHead
        | NpcKind::SeekerTail
        | NpcKind::ServantOfCthulhu
        | NpcKind::Shark
        | NpcKind::Sharkron
        | NpcKind::Sharkron2
        | NpcKind::Shimmerfly
        | NpcKind::SkeletonMerchant
        | NpcKind::SleepingAngler
        | NpcKind::SleepingGolfer
        | NpcKind::Sluggy
        | NpcKind::Snail
        | NpcKind::Snatcher
        | NpcKind::SolarCrawltipedeBody
        | NpcKind::SolarCrawltipedeHead
        | NpcKind::SolarCrawltipedeTail
        | NpcKind::SolarFlare
        | NpcKind::SolarGoop
        | NpcKind::SolarSpearman
        | NpcKind::Spore
        | NpcKind::Squid
        | NpcKind::Squirrel
        | NpcKind::SquirrelGold
        | NpcKind::SquirrelRed
        | NpcKind::StardustCellBig
        | NpcKind::StardustCellSmall
        | NpcKind::StardustJellyfishBig
        | NpcKind::StardustWormHead
        | NpcKind::Steampunker
        | NpcKind::Stinkbug
        | NpcKind::Stylist
        | NpcKind::TargetDummy
        | NpcKind::TaxCollector
        | NpcKind::TheHungryII
        | NpcKind::TombCrawlerBody
        | NpcKind::TombCrawlerHead
        | NpcKind::TombCrawlerTail
        | NpcKind::Toucan
        | NpcKind::TownBunny
        | NpcKind::TownCat
        | NpcKind::TownDog
        | NpcKind::TownSlimeBlue
        | NpcKind::TownSlimeCopper
        | NpcKind::TownSlimeGreen
        | NpcKind::TownSlimeOld
        | NpcKind::TownSlimePurple
        | NpcKind::TownSlimeRainbow
        | NpcKind::TownSlimeRed
        | NpcKind::TownSlimeYellow
        | NpcKind::TravellingMerchant
        | NpcKind::Truffle
        | NpcKind::TruffleWorm
        | NpcKind::TruffleWormDigger
        | NpcKind::Tumbleweed
        | NpcKind::Turtle
        | NpcKind::TurtleJungle
        | NpcKind::VileSpit
        | NpcKind::VileSpitEoW
        | NpcKind::VortexHeadcrab
        | NpcKind::Vulture
        | NpcKind::WaterSphere
        | NpcKind::WaterStrider
        | NpcKind::WebbedStylist
        | NpcKind::WindyBalloon
        | NpcKind::WitchDoctor
        | NpcKind::Wizard
        | NpcKind::Worm
        | NpcKind::WyvernBody
        | NpcKind::WyvernBody2
        | NpcKind::WyvernBody3
        | NpcKind::WyvernHead
        | NpcKind::WyvernLegs
        | NpcKind::WyvernTail
        | NpcKind::YellowCockatiel
        | NpcKind::YellowDragonfly
        | NpcKind::Zoologist => &[31],
        // `SpecificallyImmuneTo = [20, 31]`
        NpcKind::AngryNimbus
        | NpcKind::AngryTrapper
        | NpcKind::Bee
        | NpcKind::BeeSmall
        | NpcKind::CursedSkull
        | NpcKind::DD2SkeletonT1
        | NpcKind::DD2SkeletonT3
        | NpcKind::DarkCaster
        | NpcKind::DiabolistRed
        | NpcKind::DiabolistWhite
        | NpcKind::FloatyGross
        | NpcKind::FungiBulb
        | NpcKind::Gastropod
        | NpcKind::GiantCursedSkull
        | NpcKind::GiantFungiBulb
        | NpcKind::Hornet
        | NpcKind::HornetFatty
        | NpcKind::HornetHoney
        | NpcKind::HornetLeafy
        | NpcKind::HornetSpikey
        | NpcKind::HornetStingy
        | NpcKind::KingSlime
        | NpcKind::LibrarianSkeleton
        | NpcKind::ManEater
        | NpcKind::MartianDrone
        | NpcKind::MartianProbe
        | NpcKind::MartianTurret
        | NpcKind::Mimic
        | NpcKind::MossHornet
        | NpcKind::Moth
        | NpcKind::MourningWood
        | NpcKind::Necromancer
        | NpcKind::NecromancerArmored
        | NpcKind::Plantera
        | NpcKind::PlanterasHook
        | NpcKind::PlanterasTentacle
        | NpcKind::PrimeCannon
        | NpcKind::PrimeLaser
        | NpcKind::PrimeSaw
        | NpcKind::PrimeVice
        | NpcKind::QueenBee
        | NpcKind::QueenSlimeBoss
        | NpcKind::QueenSlimeMinionBlue
        | NpcKind::QueenSlimeMinionPink
        | NpcKind::QueenSlimeMinionPurple
        | NpcKind::RaggedCaster
        | NpcKind::RaggedCasterOpenCoat
        | NpcKind::Retinazer
        | NpcKind::RuneWizard
        | NpcKind::SandElemental
        | NpcKind::SkeletronHand
        | NpcKind::Spazmatism
        | NpcKind::Tim
        | NpcKind::WaterBoltMimic => &[20, 31],
        // `SpecificallyImmuneTo = [20, 69]`
        NpcKind::IchorSticker => &[20, 69],
        // `SpecificallyImmuneTo = [24, 323]`
        NpcKind::Hellbat
        | NpcKind::Lavabat => &[24, 323],
        // `SpecificallyImmuneTo = [31, 153]`
        NpcKind::GoblinSummoner
        | NpcKind::ShadowFlameApparition => &[31, 153],
        // `SpecificallyImmuneTo = [39, 31]`
        NpcKind::Clinger => &[39, 31],
        // `SpecificallyImmuneTo = [44, 324]`
        NpcKind::ArmedZombieEskimo
        | NpcKind::IceBat
        | NpcKind::IceTortoise
        | NpcKind::IcyMerman
        | NpcKind::Krampus
        | NpcKind::SnowFlinx
        | NpcKind::Yeti
        | NpcKind::ZombieElf
        | NpcKind::ZombieElfBeard
        | NpcKind::ZombieElfGirl
        | NpcKind::ZombieEskimo => &[44, 324],
        // `SpecificallyImmuneTo = [20, 24, 323]`
        NpcKind::HellArmoredBones
        | NpcKind::HellArmoredBonesMace
        | NpcKind::HellArmoredBonesSpikeShield
        | NpcKind::HellArmoredBonesSword
        | NpcKind::Hellhound
        | NpcKind::LavaSlime
        | NpcKind::PossessedArmor => &[20, 24, 323],
        // `SpecificallyImmuneTo = [20, 31, 69]`
        NpcKind::Paladin => &[20, 31, 69],
        // `SpecificallyImmuneTo = [20, 44, 324]`
        NpcKind::ArmoredViking
        | NpcKind::IceSlime
        | NpcKind::SnowBalla
        | NpcKind::MisterStabby
        | NpcKind::SnowmanGangsta
        | NpcKind::SpikedIceSlime
        | NpcKind::UndeadViking => &[20, 44, 324],
        // `SpecificallyImmuneTo = [20, 70, 395]`
        NpcKind::ToxicSludge => &[20, 70, 395],
        // `SpecificallyImmuneTo = [24, 31, 323]`
        NpcKind::DD2Betsy
        | NpcKind::FireImp
        | NpcKind::WallOfFlesh
        | NpcKind::WallOfFleshEye => &[24, 31, 323],
        // `SpecificallyImmuneTo = [31, 30, 375]`
        NpcKind::EaterOfWorldsBody
        | NpcKind::EaterOfWorldsHead
        | NpcKind::EaterOfWorldsTail => &[31, 30, 375],
        // `SpecificallyImmuneTo = [20, 24, 31, 323]`
        NpcKind::BigMimicCorruption
        | NpcKind::BigMimicCrimson
        | NpcKind::BigMimicHallow
        | NpcKind::BigMimicJungle
        | NpcKind::BoneSerpentBody
        | NpcKind::BoneSerpentHead
        | NpcKind::BoneSerpentTail
        | NpcKind::CrimsonAxe
        | NpcKind::CursedHammer
        | NpcKind::DeadlySphere
        | NpcKind::EnchantedSword
        | NpcKind::Golem
        | NpcKind::GolemFistLeft
        | NpcKind::GolemFistRight
        | NpcKind::GolemHead
        | NpcKind::GolemHeadFree
        | NpcKind::GraniteFlyer
        | NpcKind::GraniteGolem
        | NpcKind::HeadlessHorseman
        | NpcKind::MartianWalker
        | NpcKind::MeteorHead
        | NpcKind::PresentMimic
        | NpcKind::Pumpking
        | NpcKind::PumpkingBlade
        | NpcKind::RockGolem
        | NpcKind::SolarCorite => &[20, 24, 31, 323],
        // `SpecificallyImmuneTo = [20, 31, 44, 324]`
        NpcKind::Everscream
        | NpcKind::Flocko
        | NpcKind::IceElemental
        | NpcKind::IceGolem
        | NpcKind::IceQueen
        | NpcKind::SantaNK1 => &[20, 31, 44, 324],
        // `SpecificallyImmuneTo = [24, 31, 153, 323]`
        NpcKind::Demon
        | NpcKind::RedDevil
        | NpcKind::VoodooDemon => &[24, 31, 153, 323],
        // `SpecificallyImmuneTo = [20, 31, 169, 337, 344]`
        NpcKind::SkeletronHead
        | NpcKind::SkeletronPrime => &[20, 31, 169, 337, 344],
        // `SpecificallyImmuneTo = [20, 24, 31, 44, 323, 324]`
        NpcKind::IceMimic => &[20, 24, 31, 44, 323, 324],
        // `SpecificallyImmuneTo = [20, 24, 31, 39, 70, 395, 323]`
        NpcKind::SpikeBall => &[20, 24, 31, 39, 70, 395, 323],
        // `SpecificallyImmuneTo = [20, 24, 31, 39, 44, 69, 70, 395, 153, 189, 203, 204, 323, 324]`
        NpcKind::AncientCultistSquidhead
        | NpcKind::DesertDjinn
        | NpcKind::Ghost => &[20, 24, 31, 39, 44, 69, 70, 395, 153, 189, 203, 204, 323, 324],
        // Port-local aliases that share their canonical kind's C# row:
        // EmpressButterfly → PrismaticLacewing (661), VileSpitEaterOfWorlds
        // → VileSpitEoW (666), both `[31]`.
        NpcKind::EmpressButterfly | NpcKind::VileSpitEaterOfWorlds => &[31],
        _ => &[],
    }
}
/// `NPCID.Sets.ShimmerImmunity` (`NPCID.cs:4843`) — the C# `NPC.type`
/// ids whose `SetDefaults` writes `buffImmune[353] = true` (`NPC.cs:17882`).
/// The set verbatim, compressed to ranges where the C# lists contiguous
/// runs (245-249, 381-421, 423-429, 516-523, 551-578, 657-660, 678-683).
/// Keyed on `cs_id` — the snail trio 359/360/655 is NOT in the set (their
/// aiStyle-67 probe owns the shimmer transform, `NPC.cs:34707-34718`),
/// the Shimmerfly 677 IS (the transform target never re-shimmers).
fn shimmer_immune(cs_id: u16) -> bool {
    matches!(
        cs_id,
        637 | 638
            | 656
            | 670
            | 684
            | 678..=683
            | 356
            | 669
            | 676
            | 244
            | 677
            | 594
            | 667
            | 662
            | 5
            | 115
            | 116
            | 139
            | 245..=249
            | 344
            | 325
            | 50
            | 535
            | 657..=660
            | 668
            | 25
            | 30
            | 33
            | 70
            | 72
            | 665
            | 666
            | 112
            | 516..=523
            | 381..=421
            | 423..=429
            | 548
            | 549
            | 551..=578
    )
}

/// `NPCDebuffImmunityData.ImmuneToWhips` — the 11 `NPCID.cs` rows
/// (`:6499`/`:6528`/`:8378`/`:8601`/`:8899`/`:9194`/`:9415`/`:9423`/`:9431`/
/// `:10034`/`:10042`): DungeonGuardian 68, BlazingWheel 72, MartianSaucer 392,
/// CultistBossClone 440, FlyingDutchman 491, DD2LanePortal 549, the fairy
/// critters 583/584/585, the bound town slimes 686/687. The saucer, the
/// pirate ship, the lane portal, the Dungeon Guardian and the three fairy
/// critters are on the ported roster — the whip tag gate
/// (`WhipTagEffect.CanApplyTagToNPC`) reads this.
pub fn whip_immune(kind: NpcKind) -> bool {
    // W4-d43: the bound town slimes (686/687) carry `ImmuneToWhips = true`
    // (`NPCID.cs:10029-10043`).
    matches!(
        kind,
        NpcKind::MartianSaucer
            | NpcKind::FlyingDutchman
            | NpcKind::DungeonGuardian
            | NpcKind::BlazingWheel
            // W4-d41 — the BlazingWheel 72's `ImmuneToWhips` row
            // (`NPCID.cs:6524-6529`) — the wheel is on the ported roster.
            | NpcKind::DD2LanePortal
            | NpcKind::CultistBossClone
            | NpcKind::FairyCritterPink
            | NpcKind::FairyCritterGreen
            | NpcKind::FairyCritterBlue
            | NpcKind::BoundTownSlimePurple
            | NpcKind::BoundTownSlimeYellow
    )
}

/// `NPCDebuffImmunityData.ImmuneToAllBuffsThatAreNotWhips` (`NPCID.cs:395`)
/// — the 37 rows that mark every buff except the two NPC-whip debuffs
/// (`BuffID.Sets.IsAnNPCWhipDebuff` = 310/362, `BuffID.cs:20`). The C#
/// `ApplyToNPC` mask loop overwrites the whole `buffImmune` array; the
/// `SpecificallyImmuneTo` list is applied afterwards (`NPC.cs:17862-17881`).
fn immune_to_all_buffs_that_are_not_whips(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::AncientCultist
        | NpcKind::BlazingWheel
        | NpcKind::BoundTownSlimePurple
        | NpcKind::BoundTownSlimeYellow
        | NpcKind::CultistBossClone
        | NpcKind::CultistDragonBody1
        | NpcKind::CultistDragonBody2
        | NpcKind::CultistDragonBody3
        | NpcKind::CultistDragonBody4
        | NpcKind::CultistDragonHead
        | NpcKind::CultistDragonTail
        | NpcKind::DD2LanePortal
        | NpcKind::DungeonGuardian
        | NpcKind::DungeonSpirit
        | NpcKind::FairyCritterBlue
        | NpcKind::FairyCritterGreen
        | NpcKind::FairyCritterPink
        | NpcKind::FlyingDutchman
        | NpcKind::FlyingDutchmanCannon
        | NpcKind::ForceBubble
        | NpcKind::MartianSaucer
        | NpcKind::MartianSaucerCannon
        | NpcKind::MartianSaucerCore
        | NpcKind::MartianSaucerTurret
        | NpcKind::NebulaTower
        | NpcKind::PirateGhost
        | NpcKind::Poltergeist
        | NpcKind::Probe
        | NpcKind::Reaper
        | NpcKind::SolarTower
        | NpcKind::StardustTower
        | NpcKind::StatueMimic
        | NpcKind::TheDestroyer
        | NpcKind::TheDestroyerBody
        | NpcKind::TheDestroyerTail
        | NpcKind::VortexTower
        | NpcKind::Wraith
    )
}

impl NpcBuffs {
    /// `SetDefaults`' immunity application (`NPC.cs:17862-17881`): the kind's
    /// `DebuffImmunitySets` entry, then the derived rules — immune 20 ⇒
    /// immune 30 + 375 (`NPC.cs:17873-17881`), immune 69 ⇒ immune 36
    /// (`:17878`-shaped second rule). The 69/36 rule is data-driven in the C#
    /// (no roster entry carries 69) and stays unconditional like the original.
    pub fn for_kind(kind: NpcKind) -> Self {
        let mut buffs = Self::default();
        // `ApplyToNPC` (`NPCDebuffImmunityData.cs:11-24`): the whip mask,
        // then the `SpecificallyImmuneTo` list.
        let all_not_whips = immune_to_all_buffs_that_are_not_whips(kind);
        let whips = whip_immune(kind);
        if all_not_whips || whips {
            for i in 1..BUFF_ID_COUNT {
                let is_whip = i == 310 || i == 362;
                buffs.buff_immune[i] = (is_whip && whips) || (!is_whip && all_not_whips);
            }
        }
        for &id in debuff_immune_ids(kind) {
            buffs.buff_immune[id as usize] = true;
        }
        if buffs.buff_immune[20] {
            buffs.buff_immune[30] = true;
            buffs.buff_immune[375] = buffs.buff_immune[30];
        }
        if buffs.buff_immune[69] {
            buffs.buff_immune[36] = true;
        }
        // `NPC.cs:17882` — `buffImmune[353] = NPCID.Sets.ShimmerImmunity
        // [this.type]`: the unconditional post-dictionary write, keyed on
        // the C# `NPC.type` (the roster's `cs_id`), NOT the debuff rows
        // above. The set (`NPCID.cs:4843`) is the range-compressed
        // `shimmer_immune` predicate. The Shimmerfly 677 (a set member)
        // rejects buff 353 so it never re-shimmers; the snail trio
        // (non-members) stays susceptible — the aiStyle-67 probe owns
        // their transform (`NPC.cs:34707-34718`).
        buffs.buff_immune[353] = shimmer_immune(kind.cs_id());
        buffs
    }

    /// `NPC.AddBuff` (`NPC.cs:91190-91247`): the immune guard, the same-id
    /// early-outs, then the evict loop — first non-debuff slot, first empty
    /// slot from there, evict and retry, otherwise reject. A bar of 20
    /// debuffs rejects everything. The net branches (`NPC.cs:91196-91199`
    /// client `53`, `:91243-91246` host `54`) queue role-tagged intents that
    /// the App drain sends by role; unlike `Player.AddBuff` there are no
    /// fed/pet/melee/reduce-time/`DetermineBuffTimeToAdd` stages.
    pub fn add_buff(&mut self, buff_type: i32, time: i32) {
        // PORT-ONLY defensive guard (same as buffs.rs `add_buff_inner`): the
        // C# `buffImmune[type]` read (`NPC.cs:91192`) is unguarded and a bad
        // id throws inside GetData; here the u16 off the wire (`AddNpcBuff`)
        // would index past `buffImmune[BUFF_ID_COUNT]` and panic the host.
        if buff_type <= 0 || buff_type as usize >= BUFF_ID_COUNT {
            return;
        }
        if self.buff_immune[buff_type as usize] {
            return; // NPC.cs:91192-91195
        }
        // W4 B7/F3 — the C# client `53` is sent HERE, right after the immune
        // guard and before the rejection returns (`NPC.cs:91196-91199`): a
        // same-id/longer-time or 20-debuff rejection still reports the
        // attempt. The host's `54` stays at the accepted write below
        // (`:91243-91246`), so the two role intents are queued separately.
        self.client_sends.push((buff_type, time));
        let mut num: i32 = -1;
        for i in 0..NPC_MAX_BUFFS {
            if self.buff_type[i] == buff_type {
                if self.buff_time[i] >= time {
                    return; // the longer existing time wins (NPC.cs:91205-91208)
                }
                num = i as i32; // refresh this slot below (NPC.cs:91209-91210)
                break;
            }
        }
        while num == -1 {
            // First slot that is not a debuff — an empty slot 0 qualifies,
            // `Main.debuff[0]` is false (NPC.cs:91216-91223).
            let mut num2: i32 = -1;
            for j in 0..NPC_MAX_BUFFS {
                if !buffs::is_debuff(self.buff_type[j]) {
                    num2 = j as i32;
                    break;
                }
            }
            if num2 == -1 {
                return; // 20 debuffs — nothing to evict (NPC.cs:91224-91227)
            }
            for k in num2 as usize..NPC_MAX_BUFFS {
                if self.buff_type[k] == 0 {
                    num = k as i32;
                    break;
                }
            }
            if num == -1 {
                self.del_buff(num2 as usize); // evict and retry (NPC.cs:91236-91239)
            }
        }
        self.buff_type[num as usize] = buff_type; // NPC.cs:91241-91242
        self.buff_time[num as usize] = time;
        // W4-c28/B7: the host `54` intent (`NPC.cs:91243-91246`) queues at
        // the accepted-write point; the client `53` already queued after the
        // immune guard above. The App-side drain sends one wire per role.
        self.net_sends.push((buff_type, time));
    }

    /// W4-c28: takes the queued `NPC.AddBuff` net intents
    /// (`NPC.cs:91196-91199`/`:91243-91246`) — the App-side drain owns the
    /// wire slot + the role gate.
    pub fn take_net_sends(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.net_sends)
    }

    /// W4 B7/F3: takes the queued client `53` intents
    /// (`NPC.cs:91196-91199`) — the drain's client arm owns the wire.
    pub fn take_client_sends(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.client_sends)
    }

    /// `NPC.FindBuffIndex` (`NPC.cs:91174-91188`): the immune table hides the
    /// buff, then the first slot with time left. The `type <= 0` bound guard
    /// follows the `buffs.rs` port of the Player variant.
    pub fn find_buff_index(&self, buff_type: i32) -> Option<usize> {
        if buff_type <= 0
            || buff_type as usize >= BUFF_ID_COUNT
            || self.buff_immune[buff_type as usize]
        {
            return None;
        }
        (0..NPC_MAX_BUFFS).find(|&i| self.buff_time[i] >= 1 && self.buff_type[i] == buff_type)
    }

    /// S1-P-i18 — whether the buff is active (the `FindBuffIndex` gate: the
    /// immune table hides it, then a slot with time left). The special-bullet
    /// debuff witnesses read it.
    pub fn has_buff(&self, buff_type: i32) -> bool {
        self.find_buff_index(buff_type).is_some()
    }

    /// S1-P-i18 — the buff's remaining ticks (0 when absent). The nano's
    /// Confused-roll witness pins the 180/60 branch through it.
    pub fn buff_time_of(&self, buff_type: i32) -> i32 {
        self.find_buff_index(buff_type)
            .map_or(0, |i| self.buff_time[i])
    }

    /// `NPC.DelBuff` (`NPC.cs:91266-91287`), QUIET form (the C# `quiet: true`
    /// callers: the `AddBuff` eviction `:91238` and the expiry sweep `:93163`).
    /// Unlike `Player.DelBuff` (which compacts every non-empty slot to the
    /// front), the NPC version shifts the tail left by one per empty slot,
    /// scanned left to right without rescanning: `[empty, empty, C]` compacts
    /// to `[empty, C, 0]`, not `[C, 0, 0]`. The non-quiet default (the host
    /// `54`, `:91283-91286`) is [`Self::del_buff_loud`].
    pub(crate) fn del_buff(&mut self, buff_index: usize) {
        self.buff_time[buff_index] = 0;
        self.buff_type[buff_index] = 0;
        for i in 0..NPC_MAX_BUFFS - 1 {
            if self.buff_time[i] == 0 || self.buff_type[i] == 0 {
                for j in (i + 1)..NPC_MAX_BUFFS {
                    self.buff_time[j - 1] = self.buff_time[j];
                    self.buff_type[j - 1] = self.buff_type[j];
                    self.buff_time[j] = 0;
                    self.buff_type[j] = 0;
                }
            }
        }
    }

    /// `NPC.DelBuff(index)` with the default `quiet = false` (`NPC.cs:91283-91286`):
    /// the host queues one `54` list after the shift. The port cannot test
    /// `Main.netMode` here, so the intent latches on [`Self::expired_send`],
    /// which the App drain sends host-only (same list body as the expiry
    /// sweep, so a same-pass coalesce is wire-identical).
    fn del_buff_loud(&mut self, buff_index: usize) {
        self.del_buff(buff_index);
        self.expired_send = true;
    }

    /// The buff block of `UpdateNPC` (`NPC.cs:91607-91611`), once per fixed
    /// step before the AI: flags reset (implicit — the flags are derived
    /// fresh) → set flags with the timer decrement → clear expired → apply
    /// DOTs. `UpdateNPC_SoulDrainDebuff` (`:91609`) is the port's
    /// `Npc::soul_drain_tick` (`npc.rs:12797-12814`); the VFX pass
    /// (`:91612`) has no port system yet. Returns the tick's flags — the
    /// caller stores `shimmering` (buff 353) for the transparency ramp
    /// (`NPC.cs:92253`, W4-f47).
    pub fn update_buffs_tick(&mut self, hp: &mut i32, max_hp: i32) -> NpcBuffFlags {
        self.update_buffs_tick_gated(hp, max_hp, false)
    }

    /// [`Self::update_buffs_tick`] with the C# `dontTakeDamage` gate
    /// (`NPC.cs:92856`): the whole `DOTTally` block is skipped for a
    /// shielded NPC, while the flag/timer passes still run. The old entry
    /// above stays for the tests and for callers that never hold the flag.
    /// This form runs with an EMPTY `AddStackedProjecitle` census — every
    /// stacked row takes the C# `:127-130` one-stack fallback. A caller that
    /// owns the `Main.projectile[]` pool passes the real counts through
    /// [`Self::update_buffs_tick_gated_with_stacks`].
    pub fn update_buffs_tick_gated(
        &mut self,
        hp: &mut i32,
        max_hp: i32,
        dont_take_damage: bool,
    ) -> NpcBuffFlags {
        self.update_buffs_tick_gated_with_stacks(hp, max_hp, dont_take_damage, |_| 0)
    }

    /// [`Self::update_buffs_tick_gated`] with the `Main.projectile[]` census
    /// handed in (`NPC.cs:118-130`): `stacks(type)` returns how many ACTIVE
    /// projectiles of that type are pinned to this NPC (`ai[0] == 1f &&
    /// ai[1] == (float)whoAmI`), which is exactly what
    /// `DOTTally.AddStackedProjectile` counts before its one-stack fallback
    /// (`:127-130`). The C# tally reads `npc.whoAmI` itself; the port's buff
    /// engine has no NPC identity, so the owner of the pool builds the
    /// closure (and supplies `0` from a caller that has none).
    pub fn update_buffs_tick_gated_with_stacks(
        &mut self,
        hp: &mut i32,
        max_hp: i32,
        dont_take_damage: bool,
        stacks: impl Fn(i32) -> i32,
    ) -> NpcBuffFlags {
        self.update_buffs_tick_gated_with_stacks_and_bane(
            hp,
            max_hp,
            dont_take_damage,
            stacks,
            DryadBaneInput::default(),
        )
    }

    /// [`Self::update_buffs_tick_gated_with_stacks`] plus the world-progression
    /// snapshot `GetDryadsBaneDamagePerSecond` reads (`NPC.cs:93038-93103`):
    /// the buff-186 `Add(dps*2, dps/3)` row (`:92937-92941`) is scaled by
    /// `bane`. The plain entry above passes [`DryadBaneInput::default`] (the
    /// fresh Classic world, where the C# also computes dps 4).
    pub fn update_buffs_tick_gated_with_stacks_and_bane(
        &mut self,
        hp: &mut i32,
        max_hp: i32,
        dont_take_damage: bool,
        stacks: impl Fn(i32) -> i32,
        bane: DryadBaneInput,
    ) -> NpcBuffFlags {
        self.update_buffs_tick_gated_with_stacks_bane_and_context(
            hp,
            max_hp,
            dont_take_damage,
            stacks,
            bane,
            NpcBuffContext::default(),
        )
    }

    /// [`Self::update_buffs_tick_gated_with_stacks_and_bane`] plus the NPC
    /// identity the type/ai[1]/lavaWet/getGoodWorld/immortal-gated rows read
    /// (`NPC.cs:93273`, `:93301`, `:92873`, `:92946-92960`, `:92991`,
    /// `AddFlamable`'s `:108-111`): the vampire-slime OnFire/Frostburn 60-tick
    /// clamps, the `AddFlamable` `+16`, the supernatural-regeneration rows, the
    /// For the Worthy Torch Slime OnFire exclusion and the `immortal` heal/drain
    /// gates. The plain entry above passes [`NpcBuffContext::default`] and
    /// therefore models none of them.
    pub fn update_buffs_tick_gated_with_stacks_bane_and_context(
        &mut self,
        hp: &mut i32,
        max_hp: i32,
        dont_take_damage: bool,
        stacks: impl Fn(i32) -> i32,
        bane: DryadBaneInput,
        ctx: NpcBuffContext,
    ) -> NpcBuffFlags {
        self.update_buffs_tick_gated_with_stacks_bane_context_and_carrier(
            hp,
            max_hp,
            dont_take_damage,
            stacks,
            bane,
            ctx,
            None,
        )
    }

    /// [`Self::update_buffs_tick_gated_with_stacks_bane_and_context`] plus
    /// the `NPC.realLife` life pool `NPC.GetHurtByDebuff` (`NPC.cs:93132-93149`)
    /// drains: a linked segment (`ctx.has_carrier`) passes its carrier's
    /// `life` + `immortal` as `carrier` so the DoT chunk lands on the carrier
    /// (`num = realLife`, `:93133-93136`) under the carrier's own `immortal`
    /// gate; `None` falls back to the NPC's own `hp` gated by `ctx.immortal`.
    /// The heal half (`:92988-93002`) always writes `hp` and is gated by
    /// `ctx.immortal` (`:92991`).
    pub fn update_buffs_tick_gated_with_stacks_bane_context_and_carrier(
        &mut self,
        hp: &mut i32,
        max_hp: i32,
        dont_take_damage: bool,
        stacks: impl Fn(i32) -> i32,
        bane: DryadBaneInput,
        ctx: NpcBuffContext,
        carrier: Option<NpcDotLife<'_>>,
    ) -> NpcBuffFlags {
        let flags = self.set_flags_tick(&ctx, true);
        self.clear_expired_buffs();
        if !dont_take_damage {
            self.apply_dots(&flags, hp, max_hp, stacks, bane, &ctx, carrier);
        }
        flags
    }

    /// `NPC.TryAddingRepeatedBuff` (`NPC.cs:94586-94596`): not immune, and
    /// (absent OR `buffTime <= low_threshold`) → `AddBuff(id, time)`. The
    /// shimmer contact calls it with (353, 100, default 10) (`:94351-94356`).
    pub fn try_adding_repeated_buff(&mut self, buff_id: i32, time: i32, low_threshold: i32) {
        if self.buff_immune[buff_id as usize] {
            return;
        }
        match self.find_buff_index(buff_id) {
            None => self.add_buff(buff_id, time),
            Some(i) if self.buff_time[i] <= low_threshold => self.add_buff(buff_id, time),
            Some(_) => {}
        }
    }

    /// The `FindBuffIndex(353)` → **non-quiet** `DelBuff(num)` pair the town
    /// shimmer arm runs (`NPC.cs:92846-92850`; the water strip calls the same
    /// pair at `:94569`/`:94581`), so the host queues the `54` list.
    pub fn remove_buff(&mut self, buff_type: i32) {
        if let Some(i) = self.find_buff_index(buff_type) {
            self.del_buff_loud(i);
        }
    }

    /// `UpdateNPC_BuffSetFlags` (`NPC.cs:93227-93411`): per non-empty slot
    /// with time left — decrement `buffTime`, then map the id to its flag
    /// (the full C# 93247-93405 id→flag table, including tipsy 25, midas 72,
    /// ichor 69, confused 31, brokenArmor 36, dripping 103, loveStruck 119,
    /// stinky 120, dryadWard 165, betsysCurse 203, markedByScytheWhip 310,
    /// drippingSparkleSlime 320, blue/redLightning 399/400). The
    /// vampire-slime `buffTime = 60` clamps (buffs 24/44 when `type == 1 &&
    /// ai[1] == 9`, `NPC.cs:93273-93276`/`:93301-93304`) read the
    /// [`NpcBuffContext`] snapshot; the port's spawner writes that `ai[1]`
    /// under vampirism (`npc_ai_slime.rs:626-632`). The `dripping` tail
    /// (`TryRemovingWaterPerishableEffects(false)`, `:93407-93410`,
    /// `:94560-94584`) strips 24/323 and 120 after the slot loop.
    /// `UpdateNPC_BuffSetFlags(lowerBuffTime: false)` (`NPC.cs:93227-93411`),
    /// the mid-hit refresh `ProjectileID.Sets.ImmediatelyUpdatesNPCBuffFlags`
    /// (636 only, `Projectile.cs:13570-13573`) runs after `StatusNPC`: rebuild
    /// the flags from the live buff table without decaying timers.
    pub fn update_buff_flags_no_lower(&mut self, ctx: &NpcBuffContext) -> NpcBuffFlags {
        self.set_flags_tick(ctx, false)
    }

    fn set_flags_tick(&mut self, ctx: &NpcBuffContext, lower_buff_time: bool) -> NpcBuffFlags {
        let mut flags = NpcBuffFlags::default();
        for i in 0..NPC_MAX_BUFFS {
            let t = self.buff_type[i];
            if t <= 0 || self.buff_time[i] <= 0 {
                continue; // NPC.cs:93231-93234
            }
            if t == 398 {
                flags.accelerate_poisons = true; // NPC.cs:93235-93238
            }
            if lower_buff_time {
                self.buff_time[i] -= 1; // NPC.cs:93239-93242
            }
            match t {
                20 => flags.poisoned = true,
                25 => flags.tipsy = true,
                31 => flags.confused = true, // NPC.cs:93291-93294
                30 => flags.bleeding = true,
                375 => flags.hemorrhage = true,
                70 => flags.venom = true,
                395 => flags.potent_acid = true,
                397 => flags.chlorophyte_spore = true,
                36 => flags.broken_armor = true,
                69 => flags.ichor = true,
                72 => flags.midas = true,
                103 => flags.dripping = true,
                119 => flags.love_struck = true,
                120 => flags.stinky = true,
                165 => flags.dryad_ward = true,
                203 => flags.betsys_curse = true,
                310 => flags.marked_by_scythe_whip = true,
                320 => flags.dripping_sparkle_slime = true,
                399 => flags.blue_lightning = true,
                400 => flags.red_lightning = true,
                24 => {
                    if ctx.is_vampire_slime() {
                        self.buff_time[i] = 60; // NPC.cs:93273-93276
                    }
                    flags.on_fire = true;
                }
                323 => flags.on_fire3 = true,
                44 => {
                    if ctx.is_vampire_slime() {
                        self.buff_time[i] = 60; // NPC.cs:93301-93304
                    }
                    flags.on_frost_burn = true;
                }
                324 => flags.on_frost_burn2 = true,
                39 => flags.on_fire2 = true,
                153 => flags.shadow_flame = true,
                // buff 169 `Javelined` (`NPC.cs:93339-93342`), 337
                // `TentacleSpiked` (`:93343-93346`), 344 `BloodButchered`
                // (`:93347-93350`), 183 `Celled` (`:93351-93354`), 189
                // `Daybreak` (`:93359-93362`) — the `AddStackedProjecitle`
                // rows applied in `apply_dots`. 186 `DryadBane`
                // (`:93355-93358`) rides its own flag; its row is scaled by
                // the [`DryadBaneInput`] snapshot (the port DOES grant the
                // buff: the Dryad aura, `projectile.rs:15538`).
                169 => flags.javelined = true,
                337 => flags.tentacle_spiked = true,
                344 => flags.blood_butchered = true,
                183 => flags.celled = true,
                189 => flags.daybreak = true,
                186 => flags.dryad_bane = true,
                204 => flags.oiled = true,
                137 => flags.dripping_slime = true,
                // buff 362 `markedByEelWhip` (`NPC.cs:93375-93378`) — its
                // `Add(100, 50)` DoT row is applied in `apply_dots`.
                362 => flags.marked_by_eel_whip = true,
                353 => {
                    // `NPC.cs:93395-93405`: immune → DelBuff(i) MID-scan
                    // (the shift-left skips the shifted-in slot this tick,
                    // exactly like the C# — the index loop re-reads the
                    // arrays each pass); the C# call is NON-quiet, so it
                    // latches the host `54`; else the shimmering flag arms the
                    // transparency ramp (`:92253`).
                    if self.buff_immune[353] {
                        self.del_buff_loud(i);
                    } else {
                        flags.shimmering = true;
                    }
                }
                // buff 151 `SoulDrain` (`NPC.cs:93327-93330` — the flag the Spirit
                // Flame's NPC half reads, `UpdateNPC_SoulDrainDebuff`).
                151 => flags.soul_drain = true,
                _ => {}
            }
        }
        if flags.dripping && (flags.on_fire || flags.on_fire3 || flags.stinky) {
            // `NPC.cs:93407-93410`: `if (dripping) TryRemovingWaterPerishableEffects(isInLava: false)`
            // (`:94560-94584`): strips 24/323 (not in lava) and 120 (stinky).
            let net_mode = self.net_mode as i32;
            crate::ambient_sound::try_removing_water_perishable_effects(self, false, net_mode);
        }
        flags
    }

    /// `UpdateNPC_BuffClearExpiredBuffs` (`NPC.cs:93152-93171`). The C# head
    /// returns immediately on `netMode == 1` (`:93154-93157`), so a client
    /// keeps its expired slots until the server's `54` rewrites the list;
    /// [`Self::net_mode`] carries the App role. Like the C#, the loop does
    /// not rescan after `DelBuff`: an expired buff shifted into an
    /// already-passed slot is only removed on a later tick. The per-slot
    /// `DelBuff`s are QUIET (`:93163`); the sweep's `flag` (`:93164`)
    /// rides `expired_send` — the ONE host `54` (`:93167-93170`) fires at the
    /// App-side drain (the sweep itself runs with no netMode).
    fn clear_expired_buffs(&mut self) {
        if self.net_mode == 1 {
            return; // NPC.cs:93154-93157
        }
        for i in 0..NPC_MAX_BUFFS {
            if self.buff_type[i] > 0 && self.buff_time[i] <= 0 {
                self.del_buff(i);
                self.expired_send = true; // NPC.cs:93164 — flag = true
            }
        }
    }

    /// `UpdateNPC_BuffApplyDOTs` (`NPC.cs:92854-93036`): build the tick's
    /// `DOTTally` from the flags in the C# branch order, fold it into
    /// `lifeRegen`/`lifeRegenCount` and drain `hp` in chunks. The
    /// `dontTakeDamage` gate (`NPC.cs:92856`) is applied by
    /// [`Self::update_buffs_tick_gated`] (the caller threads the NPC flag).
    /// `markedByEelWhip` (362, `:92921-92924`) is ported, as are the
    /// stack-counted rows (`AddStackedProjecitle`: javelined 169,
    /// tentacleSpiked 337, bloodButchered 344, daybreak 189, celled 183,
    /// `:92913-92920`, `:92925-92936`) — `stacks(type)` is the caller's
    /// `Main.projectile[]` census (`:120-126`); a zero goes through the C#
    /// `:127-130` one-stack fallback exactly like the original. The
    /// progression-scaled `dryadBane` row (186, `:92937-92941`) is applied
    /// from the [`DryadBaneInput`] snapshot (`GetDryadsBaneDamagePerSecond`,
    /// `:93038-93103`). The `soulDrain` row (151, gated on `realLife == -1`,
    /// `:92942-92945`) applies `Add(50, 5)` unless the [`NpcBuffContext`]
    /// snapshot marks an NPC whose `realLife != -1` (`has_carrier`: a linked
    /// segment, the carrier-sharing chain's head with `realLife = whoAmI`,
    /// the WoF eye). `SuperNaturalLifeRegen` (`:92946-92960`,
    /// `:92974`) comes
    /// from the [`NpcBuffContext`] snapshot (the `lavaWet` 59/174 row and the
    /// slime ai[1] rows). The For the Worthy Torch Slime skips the `onFire`
    /// row (`:92873-92876`). The drain resolves `GetHurtByDebuff`'s
    /// `realLife`/`immortal` target (`:93132-93149`): `carrier` when a linked
    /// segment forwards its life pool, else `hp`; `ctx.immortal` gates the
    /// heal (`:92991`) and the own-life drain (`:93137-93140`). The lethal
    /// chunk clamps `life = 1` and runs the host's instant kill
    /// (`:93142-93149`). The spore-particle tail (`:93020-93035`) is the
    /// caller's (the RNG-bearing preamble) after this gated block.
    fn apply_dots(
        &mut self,
        flags: &NpcBuffFlags,
        hp: &mut i32,
        max_hp: i32,
        stacks: impl Fn(i32) -> i32,
        bane: DryadBaneInput,
        ctx: &NpcBuffContext,
        carrier: Option<NpcDotLife<'_>>,
    ) {
        let mut tally = DotTally::default();
        if flags.poisoned {
            tally.add_poison(12, 0, flags.accelerate_poisons); // NPC.cs:92861-92864
        }
        if flags.bleeding {
            tally.add_blood_loss(24, 4, flags.accelerate_poisons); // NPC.cs:92865-92868
        }
        if flags.hemorrhage {
            tally.add_blood_loss(200, 40, flags.accelerate_poisons); // NPC.cs:92869-92872
        }
        // `NPC.cs:92873-92876`: the `onFire` row is skipped for the For the
        // Worthy Torch Slime (`type == 1 && ai[1] == 8f && Main.getGoodWorld`).
        if flags.on_fire && !(ctx.npc_type == 1 && ctx.ai1 == 8.0 && ctx.get_good_world) {
            tally.add_flamable(8, 0, flags, ctx); // NPC.cs:92875-92876
        }
        if flags.on_fire3 {
            tally.add_flamable(30, 5, flags, ctx); // NPC.cs:92877-92880
        }
        if flags.on_frost_burn {
            tally.add_flamable(16, 2, flags, ctx); // NPC.cs:92881-92884
        }
        if flags.on_frost_burn2 {
            tally.add_flamable(50, 10, flags, ctx); // NPC.cs:92885-92888
        }
        if flags.on_fire2 {
            tally.add_flamable(48, 10, flags, ctx); // NPC.cs:92889-92892
        }
        if flags.venom {
            tally.add_poison(60, 15, flags.accelerate_poisons); // NPC.cs:92893-92896
        }
        if flags.potent_acid {
            tally.add_poison(180, 60, flags.accelerate_poisons); // NPC.cs:92897-92900
        }
        if flags.chlorophyte_spore {
            tally.add_poison(180, 60, flags.accelerate_poisons); // NPC.cs:92901-92904
        }
        if flags.shadow_flame {
            tally.add_flamable(30, 5, flags, ctx); // NPC.cs:92905-92908
        }
        if flags.oiled
            && (flags.on_fire
                || flags.on_fire2
                || flags.on_fire3
                || flags.on_frost_burn
                || flags.on_frost_burn2
                || flags.shadow_flame)
        {
            tally.add(50, 10); // NPC.cs:92909-92912 — a plain Add: not boostable
        }
        // The `AddStackedProjecitle` rows (`NPC.cs:92913-92920`,
        // `:92925-92936`). The C# census scans `Main.projectile[]` for active
        // projectiles of the row's type pinned to this NPC (`ai[0] == 1 &&
        // ai[1] == whoAmI`, `:120-126`), and only a zero count takes the
        // `:127-130` one-stack fallback. `stacks(type)` is that census for
        // this NPC, supplied by the owner of the projectile pool.
        if flags.javelined {
            tally.add_stacked_projecitle(stacks(598), 3, 1); // NPC.cs:92913-92916
        }
        if flags.tentacle_spiked {
            tally.add_stacked_projecitle(stacks(971), 3, 1); // NPC.cs:92917-92920
        }
        // NPC.cs:92921-92924: `markedByEelWhip` → `Add(100, 50)`.
        if flags.marked_by_eel_whip {
            tally.add(100, 50); // NPC.cs:92921-92924
        }
        if flags.blood_butchered {
            tally.add_stacked_projecitle(stacks(975), 4, 1); // NPC.cs:92925-92928
        }
        if flags.daybreak {
            tally.add_stacked_projecitle(stacks(636), 100, 4); // NPC.cs:92929-92932
        }
        if flags.celled {
            tally.add_stacked_projecitle(stacks(614), 20, 1); // NPC.cs:92933-92936
        }
        // `dryadBane` (186, `:92937-92941`): the progression-scaled
        // `Add(dps*2, dps/3)` row — `bane` carries the world snapshot
        // (`GetDryadsBaneDamagePerSecond`, `:93038-93103`).
        if flags.dryad_bane {
            let dps = bane.damage_per_second();
            tally.add(dps * 2, dps / 3);
        }
        // `soulDrain` (151, `:92942-92945`): `Add(50, 5)` only when
        // `realLife == -1` — the `has_carrier` snapshot is that predicate
        // (`realLife != -1`: linked segments, the carrier-sharing head whose
        // `realLife = whoAmI`, the WoF eye), so those skip the row.
        if flags.soul_drain && !ctx.has_carrier {
            tally.add(50, 5);
        }
        // `SuperNaturalLifeRegen` (`NPC.cs:92946-92960`): the lava-wet
        // Underworld slime (type 59, ai[1] 174) adds 32 back; the vampire
        // slimes add 16 (ai[1] 29) or 24 (the 364/1104/365/1105/366/1106
        // variants). The gates read the [`NpcBuffContext`] snapshot.
        if ctx.npc_type == 59 && ctx.ai1 == 174.0 && ctx.lava_wet {
            tally.add_super_natural_regeneration(32); // NPC.cs:92946-92949
        }
        if ctx.npc_type == 1 {
            if ctx.ai1 == 29.0 {
                tally.add_super_natural_regeneration(16); // NPC.cs:92950-92955
            } else if ctx.ai1 == 364.0
                || ctx.ai1 == 1104.0
                || ctx.ai1 == 365.0
                || ctx.ai1 == 1105.0
                || ctx.ai1 == 366.0
                || ctx.ai1 == 1106.0
            {
                tally.add_super_natural_regeneration(24); // NPC.cs:92956-92959
            }
        }
        // `NPC.lifeRegen` after `UpdateNPC_BuffFlagsReset` (`NPC.cs:93415`);
        // the port has no other NPC regen source yet, so it starts at 0.
        let mut life_regen = 0i32;
        if tally.block_natural_regeneration && life_regen > 0 {
            life_regen = 0; // NPC.cs:92961-92964
        }
        let mut num = -1i32;
        let mut regen_loss = tally.life_regen_loss;
        if flags.accelerate_poisons {
            let boosted = tally.life_regen_loss_that_can_be_boosted;
            // `loss - boosted + (int)((float)boosted * 2f)` — exact for the
            // ported values (NPC.cs:92965-92972).
            regen_loss = tally.life_regen_loss - boosted + (boosted as f32 * 2.0) as i32;
        }
        life_regen -= regen_loss; // NPC.cs:92973
        life_regen += tally.super_natural_life_regen; // NPC.cs:92974
        if tally.expected_damage_per_second != 0 {
            num = tally.expected_damage_per_second; // NPC.cs:92975-92978
        }
        self.life_regen_count += life_regen; // NPC.cs:92979
        if num == -1 {
            // Default chunk: grow with the accumulated deficit
            // (NPC.cs:92980-92987).
            let default_num = self.life_regen_count / -120;
            if default_num > 1 {
                num = default_num;
            }
        }
        // The heal half (`NPC.cs:92988-93002`): +1 hp per positive 120 count;
        // `if (!immortal)` (`:92991`) wraps the life writes while the count
        // still drains.
        while self.life_regen_count >= 120 {
            self.life_regen_count -= 120;
            if !ctx.immortal {
                if *hp < max_hp {
                    *hp += 1;
                }
                if *hp > max_hp {
                    *hp = max_hp;
                }
            }
        }
        // `NPC.GetHurtByDebuff`'s target (`NPC.cs:93132-93140`): the carrier's
        // pool for a linked segment (`realLife >= 0`), else the NPC's own hp.
        let mut target = match carrier {
            Some(life) => NpcDotLife {
                hp: &mut *life.hp,
                immortal: life.immortal,
                hit_dir: life.hit_dir,
            },
            None => NpcDotLife {
                hp: &mut *hp,
                immortal: ctx.immortal,
                hit_dir: None,
            },
        };
        if num > 0 {
            while self.life_regen_count <= -120 * num {
                self.life_regen_count += 120 * num; // NPC.cs:93005-93008
                if let Some(req) = get_hurt_by_debuff(&mut target, num, self.net_mode) {
                    self.pending_dot_damage.push(req); // NPC.cs:93128-93131
                }
                self.pending_debuff_texts.push((
                    num,
                    self.debuff_text_rect[0],
                    self.debuff_text_rect[1],
                    self.debuff_text_rect[2],
                    self.debuff_text_rect[3],
                ));
            }
        } else {
            while self.life_regen_count <= -120 {
                self.life_regen_count += 120; // NPC.cs:93013-93017
                if let Some(req) = get_hurt_by_debuff(&mut target, 1, self.net_mode) {
                    self.pending_dot_damage.push(req); // NPC.cs:93128-93131
                }
                self.pending_debuff_texts.push((
                    1,
                    self.debuff_text_rect[0],
                    self.debuff_text_rect[1],
                    self.debuff_text_rect[2],
                    self.debuff_text_rect[3],
                ));
            }
        }
    }
}

/// `NPC.GetHurtByDebuff` (`NPC.cs:93126-93150`): the DoT drain bypasses
/// `StrikeNPC` — a direct `life -= amount` with no i-frames and no knockback.
/// The `NPCDamageTracker` add (`:93128-93131`: `if (Main.netMode != 1)
/// NPCDamageTracker.AddDamage(this, 255, amount)`; `NPCDamageTracker.cs:213-228`)
/// runs BEFORE the life subtraction and outside the immortal gate, capped at
/// the calling NPC's pool life (`Math.Min(damage, npc.life)` after the
/// `realLife` redirect): this fn returns `Some((amount, life_before))` for
/// the caller to queue on [`NpcBuffs::pending_dot_damage`] (drained into
/// `NpcDamageTrackerSet::add_damage`, owner 255, by the App's NPC pass) when
/// `netMode != 1`, and `None` on a client. The combat text (`:93141`,
/// `CombatText.LifeRegenNegative`, `dramatic: false`, `dot: true`) is queued
/// by the caller in [`NpcBuffs::pending_debuff_texts`] (always, even for an
/// immortal target — `:93141` is outside the immortal gate) and spawned by
/// the App's NPC-pass drain. The `realLife`/`immortal` resolution
/// (`:93132-93140`) is the `target`: a linked segment's carrier pool when
/// `realLife >= 0`, else the NPC itself; an `immortal` target neither loses
/// life nor dies (`:93137-93140`/`:93142-93149`).
///
/// The lethal chunk (`:93142-93149`): the C# clamps `life = 1`, then on
/// `netMode != 1` calls `StrikeNPCNoInteraction(9999, 0f, 0)` in the same
/// tick, which subtracts 9999 (`:82222`/`:82368`: `num = max(1,
/// 9999 - defense * 0.5)`) and leaves `life = 1 - 9999 = -9998` at defense
/// 0 (the Spore's row, `NPC.cs:12469`). The port keeps that negative
/// remainder (`-9998`; only the sign is modelled, the defense-scaled
/// remainder is not): the `world_sim/npcs.rs` death retain collects
/// `hp <= 0` (`n.hp > 0` retain) and runs the normal coin/gel path exactly
/// once, while `HitEffect` arms gated on the raw sign — the Spore's
/// `if (life >= 0) return;` (`NPC.cs:88361`, A02-0069) — still see C#'s
/// `life < 0` (an overkill strike already leaves `hp < 0`; an exact kill
/// leaves `hp == 0`). A client (`netMode == 1`) keeps `life = 1` and waits
/// for the server's kill, matching the C# gate. The drain loops keep
/// running (`NPC.cs:93005-93018` have no break).
fn get_hurt_by_debuff(
    target: &mut NpcDotLife<'_>,
    amount: i32,
    net_mode: u8,
) -> Option<(i32, i32)> {
    // A02-0014 / NPC.cs:93128-93131: the tracker add precedes the life write
    // and sees the target pool's pre-chunk life (NPCDamageTracker.cs:227).
    let tracker_req = (net_mode != 1).then_some((amount, *target.hp));
    if !target.immortal {
        *target.hp -= amount; // NPC.cs:93139
        if *target.hp <= 0 {
            // NPC.cs:93144 `life = 1`; `:93145-93148` the host's
            // `StrikeNPCNoInteraction(9999, 0f, 0)` leaves `life = 1 - 9999
            // = -9998` (the negative remainder is preserved: A02-0069);
            // `hitDirection = 0` resets the death dust's strike side.
            *target.hp = if net_mode == 1 { 1 } else { -9998 };
            if net_mode != 1 {
                if let Some(dir) = target.hit_dir.as_deref_mut() {
                    *dir = 0;
                }
            }
        }
    }
    tracker_req
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    /// The occupied slot ids, in slot order.
    fn occupied(b: &NpcBuffs) -> Vec<i32> {
        b.buff_type.iter().copied().filter(|&t| t > 0).collect()
    }

    /// Distinct debuff ids for filling slots (all in `Main.debuff`); none of
    /// the ids the DoT tests drive individually (24, 30, 39, 44, 70, 137,
    /// 204, 398, 400).
    const FILLER_DEBUFFS: [i32; 21] = [
        20, 21, 22, 23, 25, 28, 31, 32, 33, 34, 35, 36, 37, 38, 43, 46, 47, 67, 68, 69, 72,
    ];

    fn fill_debuffs(b: &mut NpcBuffs, n: usize) -> Vec<i32> {
        let ids: Vec<i32> = FILLER_DEBUFFS.iter().copied().take(n).collect();
        for (i, &id) in ids.iter().enumerate() {
            b.buff_type[i] = id;
            b.buff_time[i] = 100;
        }
        ids
    }

    /// A flat dirt world with a surface, for the Npc-backed tests.
    fn flat_world() -> tr_core::World {
        let mut w = tr_core::World::new("t".into(), 64, 64);
        for x in 0..64 {
            for y in 30..64 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.spawn_x = 20;
        w.spawn_y = 20;
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    #[test]
    fn add_to_empty_occupies_the_first_slot() {
        // NPC.cs:91213-91242 — an empty bar places at slot 0, the next add
        // behind it.
        let mut b = NpcBuffs::default();
        b.add_buff(20, 60);
        assert_eq!(b.buff_type[0], 20);
        assert_eq!(b.buff_time[0], 60);
        b.add_buff(24, 60);
        assert_eq!(b.buff_type[1], 24);
    }

    #[test]
    fn dw_3_1_immune_reject_blocks_the_add() {
        // NPC.cs:91192-91195 — buffImmune is the first guard.
        let mut b = NpcBuffs::default();
        b.buff_immune[24] = true; // OnFire
        b.add_buff(24, 100);
        assert!(occupied(&b).is_empty());
    }

    #[test]
    fn dw_3_1_same_id_only_raises_the_time() {
        // NPC.cs:91200-91212 — an existing slot with time >= the new time
        // returns unchanged; a greater time replaces it (no additive stack).
        let mut b = NpcBuffs::default();
        b.add_buff(20, 60);
        b.add_buff(20, 30);
        assert_eq!(b.buff_time[0], 60);
        assert_eq!(occupied(&b), vec![20]);
        b.add_buff(20, 90);
        assert_eq!(b.buff_time[0], 90);
        assert_eq!(occupied(&b), vec![20]);
    }

    #[test]
    fn dw_3_1_mixed_bar_evicts_the_first_non_debuff() {
        // NPC.cs:91213-91240 — 19 debuffs plus one positive buff: the new
        // debuff evicts the positive slot and re-places into the freed slot.
        let mut b = NpcBuffs::default();
        let debuffs = fill_debuffs(&mut b, 19);
        b.add_buff(2, 100); // a positive buff lands at slot 19
        assert_eq!(b.buff_type[19], 2);
        b.add_buff(400, 100); // a 20th distinct debuff
        assert!(debuffs.iter().all(|&id| occupied(&b).contains(&id)));
        assert!(occupied(&b).contains(&400));
        assert!(!occupied(&b).contains(&2), "the positive buff was evicted");
        assert_eq!(b.buff_type[19], 400);
    }

    #[test]
    fn dw_3_1_twenty_debuffs_reject_the_21st() {
        // NPC.cs:91224-91227 — a full debuff bar finds no non-debuff slot to
        // evict and rejects both debuffs and positives.
        let mut b = NpcBuffs::default();
        fill_debuffs(&mut b, 20);
        b.add_buff(400, 100);
        assert_eq!(occupied(&b).len(), 20);
        assert!(!occupied(&b).contains(&400));
        b.add_buff(2, 100); // a positive is rejected the same way
        assert!(!occupied(&b).contains(&2));
    }

    #[test]
    fn dw_3_2_fire_family_dots_stack() {
        // NPC.cs:92873-92908 — each fire flag adds its own AddFlamable;
        // nothing replaces an earlier fire buff (the only replace is the
        // same-id branch of AddBuff, and the ids differ).
        let mut b = NpcBuffs::default();
        b.add_buff(24, 100); // OnFire — 8
        b.add_buff(323, 100); // OnFire3 — 30
        b.add_buff(44, 100); // Frostburn — 16
        let mut hp = 100;
        b.update_buffs_tick(&mut hp, 100);
        assert_eq!(b.life_regen_count, -(8 + 30 + 16));
        assert_eq!(hp, 100, "-54 has not reached the first -120 chunk");
    }

    #[test]
    fn dw_3_2_dps_is_regen_loss_over_two_on_120_ticks() {
        // Poisoned: regenLoss 12/tick drains 1 hp per -120 count → 12 hp over
        // 120 ticks = 6 DPS = 12/2 (NPC.cs:92979-93018).
        let mut b = NpcBuffs::default();
        b.add_buff(20, 1000);
        let mut hp = 100;
        for _ in 0..120 {
            b.update_buffs_tick(&mut hp, 100);
        }
        assert_eq!(hp, 88);
        assert_eq!(b.life_regen_count, 0);
    }

    #[test]
    fn dw_3_2_expected_damage_per_second_sets_the_chunk_size() {
        // Bleeding: AddBloodLoss(24, 4) — ExpectedDamagePerSecond 4 chunks the
        // drain at -480 with 4 damage per chunk (NPC.cs:92865-92868,
        // :92975-93018): the same regenLoss/2 DPS, bigger chunks.
        let mut b = NpcBuffs::default();
        b.add_buff(30, 1000);
        let mut hp = 100;
        for _ in 0..20 {
            b.update_buffs_tick(&mut hp, 100);
        }
        assert_eq!(hp, 96, "the first -480 chunk lands at tick 20");
        for _ in 20..120 {
            b.update_buffs_tick(&mut hp, 100);
        }
        assert_eq!(hp, 76, "6 chunks x 4 over 120 ticks = 24 damage");
        assert_eq!(b.life_regen_count, 0);
    }

    #[test]
    fn default_chunk_grows_with_the_accumulated_deficit() {
        // NPC.cs:92980-92987 — when no ExpectedDamagePerSecond row fired, the
        // chunk size becomes lifeRegenCount / -120 once that exceeds 1.
        // Poisoned (12/tick, expected 0) over a pre-seeded -300 count: the
        // deficit reaches -312, num3 = 2 → one 2-damage chunk at -240.
        let mut b = NpcBuffs::default();
        b.life_regen_count = -300;
        b.add_buff(20, 1000);
        let mut hp = 100;
        b.update_buffs_tick(&mut hp, 100);
        assert_eq!(hp, 98, "one chunk of num = 2 damage");
        assert_eq!(b.life_regen_count, -72, "-312 + 240");
    }

    #[test]
    fn dot_drain_crosses_zero_by_at_most_one_chunk_per_tick() {
        // NPC.cs:93003-93018 — the C# loop keeps chunking and its kill half
        // (NPC.cs:93142-93149) clamps life to 1 then runs
        // StrikeNPCNoInteraction(9999) on netMode != 1, leaving life = 1 - 9999
        // = -9998. The port keeps that negative remainder (A02-0069: the
        // world_sim death retain's collect predicate is hp <= 0, and the
        // Spore's `life >= 0` HitEffect gate needs the negative sign); a
        // client (netMode == 1) keeps the C# life = 1 and waits for the
        // server. Bleeding(24) + Poisoned(12) = 36/tick with
        // ExpectedDamagePerSecond 4 → 4-damage chunks at -480; 480/36 = 13.33,
        // so the first chunk lands on tick 14 (-504, overshoot -24).
        let mut b = NpcBuffs::default();
        b.add_buff(30, 1000);
        b.add_buff(20, 1000);
        let mut hp = 2;
        for _ in 0..14 {
            b.update_buffs_tick(&mut hp, 45);
        }
        assert_eq!(
            hp, -9998,
            "the death chunk kills on the host (life = 1 - 9999 = -9998)"
        );
        // Ten further ticks accumulate -360 (count -384, above the -480
        // threshold): no second chunk in the window where the collect
        // (world_sim/npcs.rs:30) would already have removed the NPC.
        for _ in 0..10 {
            b.update_buffs_tick(&mut hp, 45);
        }
        assert_eq!(hp, -9998, "no death spiral once hp <= 0");

        // Client (netMode == 1): NPC.cs:93144-93148 sets life = 1 and skips
        // the strike; the server's kill lands later.
        let mut client = NpcBuffs::default();
        client.net_mode = 1;
        client.add_buff(30, 1000);
        client.add_buff(20, 1000);
        let mut client_hp = 2;
        for _ in 0..14 {
            client.update_buffs_tick(&mut client_hp, 45);
        }
        assert_eq!(client_hp, 1, "client clamps to life = 1, no client-side strike");
    }

    #[test]
    fn dw_3_3_buff_time_decrements_and_expires() {
        // NPC.cs:93239-93242 (decrement) + :93152-93171 (expiry). A 3-tick
        // buff ticks its DoT three times — the last tick still applies
        // (SetFlags runs before ClearExpired) — and is then removed.
        let mut b = NpcBuffs::default();
        b.add_buff(20, 3);
        let mut hp = 100;
        b.update_buffs_tick(&mut hp, 100);
        assert_eq!(b.buff_time[0], 2);
        b.update_buffs_tick(&mut hp, 100);
        assert_eq!(b.buff_time[0], 1);
        b.update_buffs_tick(&mut hp, 100);
        assert_eq!(b.buff_type[0], 0, "the expired buff is removed");
        assert_eq!(b.life_regen_count, -36, "three damage ticks at 12");
    }

    #[test]
    fn dw_3_3_one_tick_buff_still_ticks_then_expires() {
        // Boundary NPC.cs:93231-93234/93239-93242 — a time-1 buff: the decrement lands on
        // 0, the flag still applies this tick, ClearExpired removes it.
        let mut b = NpcBuffs::default();
        b.add_buff(20, 1);
        let mut hp = 100;
        b.update_buffs_tick(&mut hp, 100);
        assert_eq!(b.buff_type[0], 0);
        assert_eq!(b.life_regen_count, -12);
    }

    #[test]
    fn dw_3_3_zero_time_add_is_removed_without_effect() {
        // NPC.cs:93231-93234 — a time-0 slot is skipped by SetFlags and swept
        // by ClearExpired without ever applying its effect.
        let mut b = NpcBuffs::default();
        b.add_buff(20, 0);
        assert_eq!(b.buff_type[0], 20, "the C# stores it first");
        let mut hp = 100;
        b.update_buffs_tick(&mut hp, 100);
        assert_eq!(b.buff_type[0], 0);
        assert_eq!(b.life_regen_count, 0);
    }

    #[test]
    fn dw_3_4_dot_damage_bypasses_hurt_cd_and_knockback() {
        // NPC.cs:93139 — GetHurtByDebuff subtracts life directly; StrikeNPC's
        // hurt_cd stand-in and the knockback impulse never run. A zombie: no
        // DebuffImmunitySets entry, so Poisoned sticks (slimes are immune
        // to 20).
        let w = flat_world();
        let mut npc = crate::npc::Npc::spawn_zombie(&w, 20).unwrap();
        npc.hurt_cd = 0.5;
        npc.vx = 3.0;
        npc.buffs.add_buff(20, 1000);
        let before = npc.hp;
        for _ in 0..10 {
            npc.buffs.update_buffs_tick(&mut npc.hp, npc.max_hp);
        }
        assert_eq!(npc.hp, before - 1, "one -120 chunk over 10 poison ticks");
        assert_eq!(npc.hurt_cd, 0.5, "hurt_cd untouched");
        assert_eq!(npc.vx, 3.0, "no knockback");
    }

    #[test]
    fn dw_3_4_drain_stops_at_zero_and_death_reaches_the_collect() {
        // NPC.cs:93142-93149 kills via life = 1 + StrikeNPCNoInteraction(9999):
        // the lethal chunk clamps to 1 and the host instant kill leaves
        // hp = 1 - 9999 = -9998 (the negative remainder kept, A02-0069; the
        // existing hp<=0 collect, world_sim/npcs.rs:30, then runs the normal
        // coin/gel drop path exactly once; the dead NPC is retained out in the
        // same update_npcs pass, so it never ticks again). A zombie: 45 hp,
        // no poison immunity.
        let w = flat_world();
        let mut npc = crate::npc::Npc::spawn_zombie(&w, 20).unwrap(); // 45 hp
        npc.buffs.add_buff(20, 1000); // Poisoned: 1 damage per 10 ticks
        for _ in 0..450 {
            npc.buffs.update_buffs_tick(&mut npc.hp, npc.max_hp);
        }
        assert_eq!(
            npc.hp, -9998,
            "45 hp drained in 45 chunks; the lethal chunk leaves life = 1 - 9999 = -9998"
        );
        // One more tick on the dead NPC: the count sits below the chunk
        // threshold, so nothing further drains within the tick.
        npc.buffs.update_buffs_tick(&mut npc.hp, npc.max_hp);
        assert_eq!(npc.hp, -9998);
        // The world_sim collect predicate (world_sim/npcs.rs:30) picks it up —
        // the same filter a melee kill satisfies, so coins/gel drop once.
        let dead: Vec<&crate::npc::Npc> = std::iter::once(&npc).filter(|n| n.hp <= 0).collect();
        assert_eq!(dead.len(), 1);
    }

    /// W4-d6 residual 9 — `NPC.cs:17882`: `buffImmune[353] =
    /// NPCID.Sets.ShimmerImmunity[type]` (`NPCID.cs:4843`). The ShimmerGun's
    /// NPC contact (`Projectile.cs:29039` AddBuff(353, 100)) rides the
    /// immune guard: King Slime (50) and the whole martian family refuse,
    /// the plain slime/zombie accept. WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_d6_the_shimmer_immunity_set_gates_buff_353() {
        // The listed ids: King Slime 50, the ForceBubble 384, the walker
        // 520, the Hungry 115 — all in the :4843 set.
        for kind in [
            NpcKind::KingSlime,
            NpcKind::ForceBubble,
            NpcKind::MartianWalker,
            NpcKind::Hungry,
        ] {
            let mut b = NpcBuffs::for_kind(kind);
            assert!(b.buff_immune[353], "{kind:?} in the ShimmerImmunity set");
            b.add_buff(353, 100);
            assert_eq!(b.find_buff_index(353), None, "{kind:?} AddBuff refuses");
        }
        // The unlisted ids: the plain slime (1) and the zombie (3).
        for kind in [NpcKind::Slime, NpcKind::Zombie] {
            let mut b = NpcBuffs::for_kind(kind);
            assert!(!b.buff_immune[353], "{kind:?} outside the set");
            b.add_buff(353, 100);
            assert!(b.has_buff(353), "{kind:?} AddBuff lands");
        }
        // The set is EXACTLY the :4843 list — the 422 gap stays false
        // (the list jumps 421 → 423) and 550 is absent (549 → 551) — and the
        // enumerated id set equals an explicit sorted copy of the C# list, so
        // a range-compression swap that keeps the count at 131 fails.
        assert!(!shimmer_immune(422));
        assert!(!shimmer_immune(550));
        assert!(shimmer_immune(421) && shimmer_immune(423));
        // `NPCID.Sets.ShimmerImmunity` (`NPCID.cs:4843`) verbatim, sorted.
        const EXPECTED_SHIMMER_IMMUNE: [u16; 131] = [
            5, 25, 30, 33, 50, 70, 72, 112, 115, 116, 139, 244, 245, 246, 247, 248, 249, 325,
            344, 356, 381, 382, 383, 384, 385, 386, 387, 388, 389, 390, 391, 392, 393, 394, 395,
            396, 397, 398, 399, 400, 401, 402, 403, 404, 405, 406, 407, 408, 409, 410, 411, 412,
            413, 414, 415, 416, 417, 418, 419, 420, 421, 423, 424, 425, 426, 427, 428, 429, 516,
            517, 518, 519, 520, 521, 522, 523, 535, 548, 549, 551, 552, 553, 554, 555, 556, 557,
            558, 559, 560, 561, 562, 563, 564, 565, 566, 567, 568, 569, 570, 571, 572, 573, 574,
            575, 576, 577, 578, 594, 637, 638, 656, 657, 658, 659, 660, 662, 665, 666, 667, 668,
            669, 670, 676, 677, 678, 679, 680, 681, 682, 683, 684,
        ];
        let actual: Vec<u16> = (0..NpcKind::CS_ID_COUNT as u16)
            .filter(|&id| shimmer_immune(id))
            .collect();
        assert_eq!(
            actual.as_slice(),
            EXPECTED_SHIMMER_IMMUNE.as_slice(),
            "the enumerated :4843 set equals the C# list"
        );
    }

    #[test]
    fn dw_3_5_immune_kind_rejects_buffs_and_derives_30_375() {
        // `NPCID.Sets.DebuffImmunitySets` (the `NPCID.cs:395` dictionary;
        // King Slime key 50 at `:706-712`, `[20, 31]`) + `NPC.cs:17873-17881`
        // — poison immunity pulls Bleeding (30) and Hemorrhage (375) with it.
        let mut king = NpcBuffs::for_kind(NpcKind::KingSlime);
        assert!(king.buff_immune[20] && king.buff_immune[31]);
        assert!(
            king.buff_immune[30] && king.buff_immune[375],
            "derived from 20"
        );
        assert!(!king.buff_immune[24]);
        king.add_buff(20, 100);
        king.add_buff(31, 100);
        assert!(occupied(&king).is_empty(), "immune kinds reject the add");
        // All slime variants share type 1 (dictionary key 1, `NPCID.cs:398-404`).
        let blue = NpcBuffs::for_kind(NpcKind::Slime);
        assert!(blue.buff_immune[20] && blue.buff_immune[30] && blue.buff_immune[375]);
        // Null dictionary entries: fully susceptible (`NPC.cs:17866-17872`).
        let zombie = NpcBuffs::for_kind(NpcKind::Zombie);
        assert!(!zombie.buff_immune[20] && !zombie.buff_immune[69]);
        let eye = NpcBuffs::for_kind(NpcKind::DemonEye);
        let wandering = NpcBuffs::for_kind(NpcKind::WanderingEye);
        assert!(!eye.buff_immune[20] && !wandering.buff_immune[20]);
    }

    /// W4-g4 P9 — the fighter-roster immunity census fix
    /// (`NPCID.Sets.DebuffImmunitySets`, `NPCID.cs:395`): the old
    /// table folded whole families to `&[]` where the C# carries rows.
    /// The Confused (31) half is the fighter lane's: every kind below
    /// that is [31]-carrying REJECTS the buff-31 add, so the P3/P6
    /// confused arms never fire for it — the null-row kinds keep the
    /// flip. The [20] rows derive 30/375 (`NPC.cs:17873-17881`).
    #[test]
    fn w4_g4_the_fighter_roster_immunity_rows_match_the_csharp_sets() {
        // The Confused-immune fighters (the `NPCID.cs:395` dictionary rows,
        // keyed by the C# NPC id; `[31]` etc. are the SpecificallyImmuneTo
        // lists of that entry): the add is rejected outright.
        for kind in [
            NpcKind::GoblinSummoner,      // 471 [31, 153]
            NpcKind::VortexHeadcrab,      // 428 [31]
            NpcKind::NebulaFloater,       // 420 [31]
            NpcKind::BrainSuckler,        // 421 [31]
            NpcKind::StardustCellBig,     // 405 [31]
            NpcKind::StardustCellSmall,   // 406 [31]
            NpcKind::StardustJellyfishBig, // 407 [31]
            NpcKind::StardustWormHead,    // 402 [31]
            NpcKind::SolarSpearman,       // 518 [31]
            NpcKind::SolarCrawltipedeHead, // 412 [31]
            NpcKind::SolarCorite,         // 418 [20, 24, 31, 323]
            NpcKind::PirateCaptain,       // 216 [31]
            NpcKind::DD2GoblinT1,         // 552 [31]
            NpcKind::DD2SkeletonT1,       // 566 [20, 31]
            NpcKind::DD2Betsy,            // 551 [24, 31, 323]
            NpcKind::DD2Bartender,        // 550 [31]
            NpcKind::DD2EterniaCrystal,   // 548 [31]
            NpcKind::DD2OgreT2,           // 576 [31]
            NpcKind::DD2KoboldFlyerT2,    // 574 [31]
        ] {
            let mut b = NpcBuffs::for_kind(kind);
            assert!(b.buff_immune[31], "{kind:?} Confused-immune");
            b.add_buff(31, 600);
            assert!(b.find_buff_index(31).is_none(), "{kind:?} rejects the add");
        }
        // The null-row fighters: Confused LANDS (the P3/P6 arms fire).
        for kind in [
            NpcKind::Zombie,              // 3 null (no dictionary entry)
            NpcKind::GoblinArcher,        // 111 null
            NpcKind::VortexRifleman,      // 425 null
            NpcKind::VortexSoldier,       // 429 null
            NpcKind::MartianEngineer,     // 386 null
            NpcKind::GigaZapper,          // 389 null
            NpcKind::RayGunner,           // 382 null
            NpcKind::Predictor,           // 424 null
            NpcKind::StardustSoldier,     // 411 null
            NpcKind::SolarDrakomire,      // 415 null
            NpcKind::PirateDeckhand,      // 212 null
            NpcKind::Scarecrow1,          // 305 null
            NpcKind::Yeti,                // 343 [44, 324] — no 31
            NpcKind::Krampus,             // 351 [44, 324] — no 31
        ] {
            let mut b = NpcBuffs::for_kind(kind);
            assert!(!b.buff_immune[31], "{kind:?} Confused can land");
            b.add_buff(31, 600);
            assert!(b.find_buff_index(31).is_some(), "{kind:?} takes the add");
        }
        // The [20] rows and their derived 30/375 chain (net 144 MisterStabby,
        // net 145 SnowBalla).
        for kind in [
            NpcKind::Skeleton,            // 21 [20]
            NpcKind::UndeadMiner,         // 44 [20]
            NpcKind::SnowmanGangsta,      // 143 [20, 44, 324]
            NpcKind::MisterStabby,        // 144 [20, 44, 324]
            NpcKind::SnowBalla,           // 145 [20, 44, 324]
            NpcKind::DD2SkeletonT3,       // 567 [20, 31]
        ] {
            let b = NpcBuffs::for_kind(kind);
            assert!(b.buff_immune[20], "{kind:?} Poisoned-immune");
            assert!(b.buff_immune[30] && b.buff_immune[375], "{kind:?} derived");
        }
        // The whip rows: the wheel 72 + the lane portal 549 join the
        // saucer 392 + the Dutchman 491 (their dictionary keys carry
        // `ImmuneToWhips = true`).
        for kind in [
            NpcKind::MartianSaucer,
            NpcKind::FlyingDutchman,
            NpcKind::BlazingWheel,
            NpcKind::DD2LanePortal,
        ] {
            assert!(whip_immune(kind), "{kind:?} ImmuneToWhips");
        }
        assert!(!whip_immune(NpcKind::Zombie));
        assert!(!whip_immune(NpcKind::DD2GoblinT1));
    }

    #[test]
    fn w4_c9_shimmer_immunity_write_keys_the_cs_type() {
        // NPC.cs:17882 — `buffImmune[353] = ShimmerImmunity[type]` runs
        // AFTER the debuff dictionary for EVERY kind. NPCID.cs:4843:
        // the snail trio 359/360/655 is NOT in the set (the aiStyle-67
        // probe owns their transform); the Shimmerfly 677 IS — the
        // transform target must reject buff 353 so it never re-shimmers
        // (the f47 transparency ramp reads `buff_immune[353]`).
        let snail = NpcBuffs::for_kind(NpcKind::Snail);
        let glowing = NpcBuffs::for_kind(NpcKind::GlowingSnail);
        let magma = NpcBuffs::for_kind(NpcKind::MagmaSnail);
        assert!(!snail.buff_immune[353]);
        assert!(!glowing.buff_immune[353]);
        assert!(!magma.buff_immune[353]);
        let mut fly = NpcBuffs::for_kind(NpcKind::Shimmerfly);
        assert!(fly.buff_immune[353], "NPCID.cs:4843 lists 677");
        fly.add_buff(353, 100);
        assert!(occupied(&fly).is_empty(), "the immune guard rejects 353");
        // Set members on the landed roster: BlazingWheel 72, ForceBubble
        // 384 (NPCID.cs:10821/:11445), the butterfly-free zombie 3 is not.
        assert!(NpcBuffs::for_kind(NpcKind::BlazingWheel).buff_immune[353]);
        assert!(NpcBuffs::for_kind(NpcKind::ForceBubble).buff_immune[353]);
        assert!(!NpcBuffs::for_kind(NpcKind::Zombie).buff_immune[353]);
        // The full-set compare ran scripted against NPCID.cs:4843
        // (131 ids, zero drift) — the range compression is exact.
    }

    /// W4-g5 RETIRE — the caster/sphere family's `DebuffImmunitySets` rows
    /// (the base's "no debuff-immunity rows" comment was wrong; the rows are
    /// the `NPCID.cs:395` dictionary keys): 29 {31}, 45/32 {20,31},
    /// 24 {24,31,323}, 533 the 14-row set, 25/30/33 {31}; the 665
    /// ChaosBallTim clone shares the 30's {31} — the R4
    /// fold's one kind carries both net ids' immunity. (W4 B8/F10: this used
    /// to sit spliced inside `w4_c9_...`, so the harness never collected it.)
    #[test]
    fn w4_g5_the_caster_family_immunity_rows_match_the_id_sets() {
        let sorc = NpcBuffs::for_kind(NpcKind::GoblinSorcerer);
        assert!(sorc.buff_immune[31] && !sorc.buff_immune[20]);
        for kind in [NpcKind::Tim, NpcKind::DarkCaster] {
            let b = NpcBuffs::for_kind(kind);
            assert!(b.buff_immune[20] && b.buff_immune[31], "{kind:?}");
        }
        let imp = NpcBuffs::for_kind(NpcKind::FireImp);
        assert!(imp.buff_immune[24] && imp.buff_immune[31] && imp.buff_immune[323]);
        assert!(!imp.buff_immune[20], "the 24 row has no Poisoned");
        let djinn = NpcBuffs::for_kind(NpcKind::DesertDjinn);
        for id in [20, 24, 31, 39, 44, 69, 70, 395, 153, 189, 203, 204, 323, 324] {
            assert!(djinn.buff_immune[id], "the 533 row's {id}");
        }
        assert!(!djinn.buff_immune[46], "no row outside the 14");
        for kind in [NpcKind::ChaosBall, NpcKind::BurningSphere, NpcKind::WaterSphere] {
            let b = NpcBuffs::for_kind(kind);
            assert!(b.buff_immune[31], "{kind:?} Confused-immune");
            assert!(!b.buff_immune[20], "{kind:?} not Poisoned-immune");
        }
    }

    /// c2706: `53 AddNpcBuff` carries a `u16` id; an out-of-range id must be
    /// dropped before `buff_immune[type]` (port-only guard like buffs.rs),
    /// with no buff applied and no queued net send.
    #[test]
    fn add_buff_rejects_out_of_range_ids_without_panicking() {
        let mut b = NpcBuffs::for_kind(NpcKind::Zombie);
        for bad in [0, BUFF_ID_COUNT as i32, u16::MAX as i32] {
            b.add_buff(bad, 60);
        }
        assert!(b.buff_type.iter().all(|&t| t == 0));
        assert!(b.buff_time.iter().all(|&t| t == 0));
        assert!(b.take_net_sends().is_empty());
        assert!(b.take_client_sends().is_empty());
    }

    #[test]
    fn dw_3_5_accelerate_poisons_doubles_the_boostable_part() {
        // NPC.cs:92965-92972 — num2 = loss - boosted + boosted*2; AddPoison,
        // AddBloodLoss and AddFlamable all feed SupportAcceleration
        // (NPC.cs:59-142), so the fire family doubles too; Oiled's plain Add
        // (:92909-92912) does not.
        let mut b = NpcBuffs::default();
        b.add_buff(20, 100); // Poisoned 12, boostable
        b.add_buff(398, 100); // AcceleratePoisons
        let mut hp = 100;
        b.update_buffs_tick(&mut hp, 100);
        assert_eq!(b.life_regen_count, -24, "12 doubled");

        let mut c = NpcBuffs::default();
        c.add_buff(24, 100); // OnFire 8, boostable
        c.add_buff(398, 100);
        c.update_buffs_tick(&mut hp, 100);
        assert_eq!(c.life_regen_count, -16, "the fire part doubles too");

        let mut d = NpcBuffs::default();
        d.add_buff(20, 100); // 12 boostable
        d.add_buff(24, 100); // 8 boostable
        d.add_buff(204, 100); // Oiled +50, only with fire, not boostable
        d.add_buff(398, 100);
        d.update_buffs_tick(&mut hp, 100);
        // loss 70, boosted 20 → 70 - 20 + 40 = 90.
        assert_eq!(d.life_regen_count, -90);

        // AddBloodLoss feeds SupportAcceleration too (NPC.cs:96-100):
        // Bleeding (30) Add(24, 4) doubles to 48.
        let mut e = NpcBuffs::default();
        e.add_buff(30, 100); // Bleeding 24, boostable
        e.add_buff(398, 100);
        e.update_buffs_tick(&mut hp, 100);
        assert_eq!(e.life_regen_count, -48, "AddBloodLoss 24 doubled");

        // Hemorrhage (375) Add(200, 40) doubles to 400.
        let mut f = NpcBuffs::default();
        f.add_buff(375, 100); // Hemorrhage 200, boostable
        f.add_buff(398, 100);
        f.update_buffs_tick(&mut hp, 100);
        assert_eq!(f.life_regen_count, -400, "AddBloodLoss 200 doubled");
    }

    #[test]
    fn dot_table_rows_match_the_decompile() {
        // One tick per row (NPC.cs:92861-92912) asserts the regenLoss; then
        // the row runs to its first chunk and asserts the ExpectedDamagePerSecond
        // amount (`num = expected`, chunk threshold -120 * expected that deals
        // `expected` damage, NPC.cs:92975-93018; the expected-0 rows use the
        // default chunk of 1 at -120).
        let rows: [(i32, i32, i32); 12] = [
            // (buff id, regenLoss, ExpectedDamagePerSecond)
            (20, 12, 0),    // Poisoned — expected 0, default 1-damage chunk at -120
            (70, 60, 15),   // Venom — expected 15, chunks at -1800
            (395, 180, 60), // PotentAcid — expected 60, chunks at -7200
            (397, 180, 60), // ChlorophyteSpore — expected 60
            (30, 24, 4),    // Bleeding — expected 4, chunks at -480
            (375, 200, 40), // Hemorrhage — expected 40, chunks at -4800
            (24, 8, 0),     // OnFire — expected 0, default chunk at -120
            (323, 30, 5),   // OnFire3 — expected 5, chunks at -600
            (44, 16, 2),    // Frostburn — expected 2, chunks at -240
            (324, 50, 10),  // Frostburn2 — expected 10, chunks at -1200
            (39, 48, 10),   // CursedInferno — expected 10, chunks at -1200
            (153, 30, 5),   // ShadowFlame — expected 5, chunks at -600
        ];
        for (id, loss, expected) in rows {
            let mut b = NpcBuffs::default();
            b.add_buff(id, 10);
            let mut hp = 10_000;
            b.update_buffs_tick(&mut hp, 10_000);
            assert_eq!(b.life_regen_count, -loss, "buff {id} regenLoss {loss}");
            assert_eq!(hp, 10_000, "buff {id}: no chunk in the first tick");

            let chunk = expected.max(1);
            let threshold = 120 * chunk;
            let ticks = threshold / loss;
            assert_eq!(ticks * loss, threshold, "buff {id} reaches the threshold exactly");
            let mut c = NpcBuffs::default();
            c.add_buff(id, ticks + 10);
            let mut hp2 = 10_000;
            for _ in 0..ticks - 1 {
                c.update_buffs_tick(&mut hp2, 10_000);
            }
            assert_eq!(hp2, 10_000, "buff {id}: no chunk before -{threshold}");
            c.update_buffs_tick(&mut hp2, 10_000);
            assert_eq!(hp2, 10_000 - chunk, "buff {id}: first chunk deals {chunk}");
        }
    }

    #[test]
    fn stacked_projectile_rows_take_the_one_stack_fallback() {
        // NPC.cs:92913-92936 — the AddStackedProjecitle rows. The tally is
        // built with an empty projectile census, so every row takes the C#
        // `:127-130` fallback (num == 0 -> 1): Add(2*dps, dps/divider), i.e.
        // one stack's regen loss per tick. None of the expected chunks
        // (num*120) is reached in one tick.
        let rows: [(i32, i32); 5] = [
            // (buff id, one-stack regen loss)
            (169, 6),   // Javelined — (598, 3, 1)
            (337, 6),   // TentacleSpiked — (971, 3, 1)
            (344, 8),   // BloodButchered — (975, 4, 1)
            (189, 200), // Daybreak — (636, 100, 4)
            (183, 40),  // Celled — (614, 20, 1)
        ];
        for (id, loss) in rows {
            let mut b = NpcBuffs::default();
            b.add_buff(id, 10);
            let mut hp = 10_000;
            b.update_buffs_tick(&mut hp, 10_000);
            assert_eq!(b.life_regen_count, -loss, "buff {id}");
            assert_eq!(hp, 10_000, "buff {id}: the expected chunk is past one tick");
        }
    }

    #[test]
    fn stacked_projectile_census_scales_the_row() {
        // NPC.cs:118-133 — a non-zero `Main.projectile[]` census replaces the
        // one-stack fallback: Add(num * 2 * dps, num * dps / divider), num =
        // the projectiles with ai[0] == 1 && ai[1] == whoAmI.
        let mut b = NpcBuffs::default();
        b.add_buff(169, 10); // Javelined (598, 3, 1)
        let mut hp = 10_000;
        b.update_buffs_tick_gated_with_stacks(&mut hp, 10_000, false, |t| {
            if t == 598 { 3 } else { 0 }
        });
        assert_eq!(b.life_regen_count, -18, "3 javelins: 3*2*3");
        assert_eq!(hp, 10_000);

        let mut c = NpcBuffs::default();
        c.add_buff(189, 10); // Daybreak (636, 100, 4)
        let mut hp2 = 10_000;
        c.update_buffs_tick_gated_with_stacks(&mut hp2, 10_000, false, |t| {
            if t == 636 { 3 } else { 0 }
        });
        assert_eq!(c.life_regen_count, -600, "3 daybreak stacks: 3*2*100");

        // The `ExpectedDamagePerSecond` term `num * dps / divider` (Daybreak
        // 3*100/4 = 75): first chunk at -120 * 75 = -9000, 600/tick → tick 15,
        // dealing 75 (a dropped /4 divider would chunk differently).
        let mut d = NpcBuffs::default();
        d.add_buff(189, 100); // Daybreak (636, 100, 4)
        let mut hp3 = 10_000;
        for _ in 0..14 {
            d.update_buffs_tick_gated_with_stacks(&mut hp3, 10_000, false, |t| {
                if t == 636 { 3 } else { 0 }
            });
        }
        assert_eq!(hp3, 10_000, "no chunk before -9000");
        d.update_buffs_tick_gated_with_stacks(&mut hp3, 10_000, false, |t| {
            if t == 636 { 3 } else { 0 }
        });
        assert_eq!(hp3, 9_925, "3-daybreak expected 75 chunk");
        assert_eq!(d.life_regen_count, 0);
    }

    #[test]
    fn a02_0013_sticker_pins_follow_the_compacted_npc_slots() {
        // A02-0013 / NPC.cs:118-132, Projectile.cs:13171-13178: aiStyle-113
        // stickers pin `ai[1] = whoAmI` (stable in C#); the port's `App::npcs`
        // compacts on death, so `remap_sticker_pins` must re-key the pins.
        use crate::npc::Npc;
        use crate::projectile::{
            Projectile, ProjectilePool, BLOOD_BUTCHERER, DAYBREAK, STARDUST_CELL_MINION_SHOT,
            TENTACLE_SPIKE,
        };
        let mk = |kind: u16, ai0: f32, ai1: f32| Projectile {
            kind,
            active: true,
            ai: [ai0, ai1, 0.0],
            ..Default::default()
        };
        let mut pool = ProjectilePool::default();
        {
            let slots = pool.slots_mut();
            slots[0] = mk(DAYBREAK, 1.0, 1.0); // pinned to NPC index 1
            slots[1] = mk(TENTACLE_SPIKE, 1.0, 0.0); // pinned to NPC index 0 (dies)
            slots[2] = mk(STARDUST_CELL_MINION_SHOT, 0.0, 1.0); // flying, chasing index 1
            slots[3] = mk(BLOOD_BUTCHERER, 0.0, 7.0); // flying arc age, not a target
            slots[4] = mk(DAYBREAK, 1.0, -1.0); // negative pin stays
        }
        let mut a = Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        a.uid = 10;
        let mut b = Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        b.uid = 20;
        let old_uids = [a.uid, b.uid];
        // NPC 0 dies: the retain compacts `[a, b]` to `[b]`.
        let npcs = vec![b];
        super::remap_sticker_pins(&mut pool, &old_uids, &npcs);
        assert_eq!(pool.slots()[0].ai[1], 0.0, "the Daybreak pin follows NPC 20 to slot 0");
        assert_eq!(
            pool.slots()[1].ai[1],
            u16::MAX as f32,
            "a pin on the dead NPC takes the dead-slot sentinel"
        );
        assert_eq!(
            pool.slots()[2].ai[1],
            0.0,
            "the flying Stardust Cell shot re-targets NPC 20"
        );
        assert_eq!(pool.slots()[3].ai[1], 7.0, "the non-614 ai[0]==0 age counter is untouched");
        assert_eq!(pool.slots()[4].ai[1], -1.0, "negative pins are untouched");
        // NPC.cs:118-130 census: the Daybreak now counts on slot 0, not 1.
        let census = StackedDotCensus::scan(&pool);
        assert_eq!(census.get(0), [0, 0, 0, 1, 0], "slot 0 owns the 636 pin only");
        assert_eq!(census.get(1), [0; 5], "no pin points at the old index");
    }

    #[test]
    fn a02_0014_dot_damage_queues_the_npc_damage_tracker_add() {
        // A02-0014 / NPC.cs:93128-93131: `if (Main.netMode != 1)
        // NPCDamageTracker.AddDamage(this, 255, amount)` runs before the
        // `life -= amount` write and outside the immortal gate. Bleeding (30):
        // Add(24, 4) -> a 4-damage chunk at -480.
        let mut b = NpcBuffs::default();
        b.add_buff(30, 1000);
        let mut hp = 50;
        for _ in 0..19 {
            b.update_buffs_tick(&mut hp, 50);
        }
        assert!(b.pending_dot_damage.is_empty(), "no chunk before -480");
        b.update_buffs_tick(&mut hp, 50);
        assert_eq!(hp, 46, "the chunk lands");
        assert_eq!(
            b.pending_dot_damage,
            vec![(4, 50)],
            "host queues (amount, life_before the subtraction)"
        );

        // A client (netMode == 1) never calls AddDamage (`:93128`).
        let mut client = NpcBuffs::default();
        client.net_mode = 1;
        client.add_buff(30, 1000);
        let mut hp_c = 50;
        for _ in 0..20 {
            client.update_buffs_tick(&mut hp_c, 50);
        }
        assert_eq!(hp_c, 46, "the client still takes the synced DoT chunk");
        assert!(client.pending_dot_damage.is_empty(), "client skips the tracker add");

        // Immortal: AddDamage sits above the `!immortal` life gate, so the
        // tracker request is still queued while the life write is skipped.
        let immortal = NpcBuffContext {
            immortal: true,
            ..NpcBuffContext::default()
        };
        let mut imm = NpcBuffs::default();
        imm.add_buff(30, 1000);
        let mut hp_i = 50;
        for _ in 0..20 {
            imm.update_buffs_tick_gated_with_stacks_bane_and_context(
                &mut hp_i,
                50,
                false,
                |_| 0,
                DryadBaneInput::default(),
                immortal,
            );
        }
        assert_eq!(hp_i, 50, "immortal takes no life loss");
        assert_eq!(imm.pending_dot_damage, vec![(4, 50)], "the tracker add still happens");

        // The App drain feeds `NpcDamageTrackerSet::add_damage` with owner 255
        // (world credit), capped at the pre-chunk life (`NPCDamageTracker.cs:227`).
        use crate::npc::Npc;
        use crate::npc_damage_tracker::NpcDamageTrackerSet;
        // Eye of Cthulhu is a boss with no Bleeding immunity (King Slime's
        // `[20, 31]` row derives immunity to 30 and would reject the add).
        let mut boss = Npc::new(NpcKind::EyeOfCthulhu, 0.0, 0.0, 1, 0.0);
        let boss_hp = boss.hp;
        assert!(boss.boss && boss_hp > 4, "a live boss NPC");
        assert!(
            !boss.buffs.buff_immune[30],
            "the test boss must accept Bleeding"
        );
        boss.buffs.add_buff(30, 1000);
        let mut hp_b = boss_hp;
        for _ in 0..20 {
            boss.buffs.update_buffs_tick(&mut hp_b, boss.max_hp);
        }
        assert_eq!(hp_b, boss_hp - 4);
        let mut set = NpcDamageTrackerSet::default();
        let reqs: Vec<(i32, i32)> = boss.buffs.pending_dot_damage.drain(..).collect();
        assert_eq!(reqs, vec![(4, boss_hp)]);
        for (amount, life_before) in reqs {
            set.add_damage(std::slice::from_ref(&boss), 0, 255, amount, life_before, None);
        }
        // The boss is gone: the DoT-created tracker closes and reports the
        // 4-damage chunk as world credit.
        set.update(&[], 0, false, false);
        let reports = set.recent_reports("");
        assert_eq!(reports.len(), 1, "the DoT-created boss tracker is kept");
        assert!(
            reports[0].contains("100%  4"),
            "the DoT chunk is credited: {}",
            reports[0]
        );
        assert!(
            reports[0].contains(&crate::lang::text("BossDamageCommand.WorldCreditName")),
            "the owner-255 row is the world credit: {}",
            reports[0]
        );
    }

    #[test]
    fn dripping_slime_doubles_flamable_losses() {
        // DOTTally.AddFlamable (NPC.cs:102-114): buff 137 present → x2.
        let mut b = NpcBuffs::default();
        b.add_buff(24, 100); // OnFire 8
        b.add_buff(137, 100); // drippingSlime
        let mut hp = 100;
        b.update_buffs_tick(&mut hp, 100);
        assert_eq!(b.life_regen_count, -16);
        // Poison is not flammable: unaffected.
        let mut c = NpcBuffs::default();
        c.add_buff(20, 100);
        c.add_buff(137, 100);
        c.update_buffs_tick(&mut hp, 100);
        assert_eq!(c.life_regen_count, -12);
    }

    #[test]
    fn vampire_slime_clamps_the_timer_and_adds_sixteen() {
        // NPC.cs:93273-93276 (buff 24) / :93301-93304 (buff 44): the vampire
        // seed slime (`type == 1 && ai[1] == 9f`) resets the timer to 60 ticks
        // AFTER the decrement, and AddFlamable adds a flat +16 (`:108-111`).
        let vamp = NpcBuffContext {
            npc_type: 1,
            ai1: 9.0,
            lava_wet: false,
            has_carrier: false,
            get_good_world: false,
            immortal: false,
        };
        let mut b = NpcBuffs::default();
        b.add_buff(24, 100);
        let mut hp = 10_000;
        b.update_buffs_tick_gated_with_stacks_bane_and_context(
            &mut hp,
            10_000,
            false,
            |_| 0,
            DryadBaneInput::default(),
            vamp,
        );
        assert_eq!(b.buff_time_of(24), 60, "the clamp lands after the decrement");
        assert_eq!(b.life_regen_count, -24, "AddFlamable(8) + the 16");

        let mut c = NpcBuffs::default();
        c.add_buff(44, 100);
        let mut hp2 = 10_000;
        c.update_buffs_tick_gated_with_stacks_bane_and_context(
            &mut hp2,
            10_000,
            false,
            |_| 0,
            DryadBaneInput::default(),
            vamp,
        );
        assert_eq!(c.buff_time_of(44), 60, "Frostburn clamps too");
        assert_eq!(c.life_regen_count, -32, "AddFlamable(16) + the 16");

        // A non-vampire slime keeps the plain row (no clamp, no +16).
        let mut plain = NpcBuffs::default();
        plain.add_buff(24, 100);
        let mut hp3 = 10_000;
        plain.update_buffs_tick_gated_with_stacks_bane_and_context(
            &mut hp3,
            10_000,
            false,
            |_| 0,
            DryadBaneInput::default(),
            NpcBuffContext {
                npc_type: 1,
                ai1: 8.0,
                lava_wet: false,
                has_carrier: false,
                get_good_world: false,
                immortal: false,
            },
        );
        assert_eq!(plain.buff_time_of(24), 99, "no clamp without ai[1] == 9");
        assert_eq!(plain.life_regen_count, -8);
    }

    #[test]
    fn supernatural_regeneration_rows_read_the_npc_context() {
        // NPC.cs:92946-92960: the lava-wet 59/174 slime adds 32 back, type-1
        // ai[1] 29 adds 16 and the 364/1104/365/1105/366/1106 slimes add 24.
        // The only loss row present is OnFire's 8, so the net count is
        // SuperNaturalLifeRegen - 8.
        let tick = |ctx: NpcBuffContext| {
            let mut b = NpcBuffs::default();
            b.add_buff(24, 100);
            let mut hp = 10_000;
            b.update_buffs_tick_gated_with_stacks_bane_and_context(
                &mut hp,
                10_000,
                false,
                |_| 0,
                DryadBaneInput::default(),
                ctx,
            );
            b.life_regen_count
        };
        assert_eq!(
            tick(NpcBuffContext {
                npc_type: 59,
                ai1: 174.0,
                lava_wet: true,
                has_carrier: false,
                get_good_world: false,
                immortal: false,
            }),
            32 - 8
        );
        assert_eq!(
            tick(NpcBuffContext {
                npc_type: 59,
                ai1: 174.0,
                lava_wet: false,
                has_carrier: false,
                get_good_world: false,
                immortal: false,
            }),
            -8,
            "no lavaWet → no 32 (`:92946`)"
        );
        assert_eq!(
            tick(NpcBuffContext {
                npc_type: 1,
                ai1: 29.0,
                lava_wet: false,
                has_carrier: false,
                get_good_world: false,
                immortal: false,
            }),
            16 - 8
        );
        assert_eq!(
            tick(NpcBuffContext {
                npc_type: 1,
                ai1: 1104.0,
                lava_wet: false,
                has_carrier: false,
                get_good_world: false,
                immortal: false,
            }),
            24 - 8
        );
        assert_eq!(
            tick(NpcBuffContext {
                npc_type: 1,
                ai1: 366.0,
                lava_wet: false,
                has_carrier: false,
                get_good_world: false,
                immortal: false,
            }),
            24 - 8
        );
        assert_eq!(
            tick(NpcBuffContext {
                npc_type: 2,
                ai1: 30.0,
                lava_wet: false,
                has_carrier: false,
                get_good_world: false,
                immortal: false,
            }),
            -8,
            "no supernatural row for other types"
        );
    }

    #[test]
    fn oiled_alone_adds_nothing() {
        // NPC.cs:92909-92912 — Oiled needs a fire flag in the same tick.
        let mut b = NpcBuffs::default();
        b.add_buff(204, 100);
        let mut hp = 100;
        b.update_buffs_tick(&mut hp, 100);
        assert_eq!(b.life_regen_count, 0);
        b.add_buff(39, 100); // CursedInferno lights the combo
        b.update_buffs_tick(&mut hp, 100);
        assert_eq!(b.life_regen_count, -(48 + 50));
    }

    #[test]
    fn positive_count_heals_one_per_120() {
        // NPC.cs:92988-93002 — the heal half of the count loop (reachable by
        // a pre-seeded count until a positive-regen source exists), with the
        // lifeMax clamp.
        let mut b = NpcBuffs::default();
        b.life_regen_count = 240;
        let mut hp = 10;
        b.update_buffs_tick(&mut hp, 20);
        assert_eq!(hp, 12);
        assert_eq!(b.life_regen_count, 0);

        let mut c = NpcBuffs::default();
        c.life_regen_count = 120;
        let mut hp2 = 20;
        c.update_buffs_tick(&mut hp2, 20);
        assert_eq!(hp2, 20, "lifeMax clamps the heal");
    }

    #[test]
    fn clear_expired_quirk_keeps_a_shifted_in_expired_buff_one_tick() {
        // NPC.cs:93159-93168 — the loop does not rescan after DelBuff: the
        // expired buff shifted into an already-passed slot survives one tick.
        let mut b = NpcBuffs::default();
        b.buff_type[0] = 20;
        b.buff_time[0] = 0; // Poisoned expired
        b.buff_type[1] = 30;
        b.buff_time[1] = 0; // Bleeding expired
        b.buff_type[2] = 70;
        b.buff_time[2] = 5; // Venom alive
        let mut hp = 100;
        b.update_buffs_tick(&mut hp, 100);
        // DelBuff(0) pulled Bleeding into slot 0; the scan never re-checks it.
        assert_eq!(b.buff_type[0], 30);
        assert_eq!(b.buff_time[0], 0);
        assert_eq!(b.buff_type[1], 70);
        assert_eq!(b.buff_time[1], 4);
        // The next tick's pass removes it.
        b.update_buffs_tick(&mut hp, 100);
        assert_eq!(b.buff_type[0], 70, "the shifted-in expired buff is gone");
        assert_eq!(b.buff_type[1], 0);
    }

    #[test]
    fn del_buff_shifts_the_tail_once_per_empty_without_rescanning() {
        // NPC.cs:91266-91287 — unlike Player.DelBuff's full compaction, the
        // NPC version shifts the tail left by one per empty slot: two leading
        // empties leave the buff at slot 1, not slot 0.
        let mut b = NpcBuffs::default();
        b.buff_type[2] = 70;
        b.buff_time[2] = 5;
        b.del_buff(0);
        assert_eq!(b.buff_type[0], 0);
        assert_eq!(b.buff_type[1], 70, "one shift per empty slot");
        assert_eq!(b.buff_type[2], 0);
    }

    /// W4-c28: the expired-buff sweep's `54` send decision
    /// (`NPC.cs:93152-93171`): the per-slot `DelBuff`s are QUIET (`:93163`),
    /// and ONE `54` fires only when at least one buff expired AND the role is
    /// the host (`:93167-93170`). The port's `clear_expired_buffs` runs inside
    /// `update_buffs_tick` with no netMode, so the App-side drain
    /// (`netglue::drain_npc_buff_sends`' host arm) owns the wire — this pins
    /// the decision layer's gate: a sweep that expired something queues the
    /// list on the host, nothing on the client, nothing when nothing expired.
    #[test]
    fn the_expired_sweep_queues_one_54_on_the_host_only_when_something_expired() {
        use crate::app::net_npc_sync::{expired_buff_sweep, NpcSend};
        // Host + an expiry: one BuffList.
        let mut out = Vec::new();
        expired_buff_sweep(3, 2, true, &mut out);
        assert_eq!(out, vec![NpcSend::BuffList { slot: 3 }]);
        // Client: the sweep returns before the send (`:93154-93157`).
        let mut out = Vec::new();
        expired_buff_sweep(3, 1, true, &mut out);
        assert!(out.is_empty(), "the client never sends the 54");
        // Host + no expiry: nothing (`:93167`'s flag gate).
        let mut out = Vec::new();
        expired_buff_sweep(3, 2, false, &mut out);
        assert!(out.is_empty(), "no expiry, no 54");
        // SP: nothing (the netMode == 2 gate).
        let mut out = Vec::new();
        expired_buff_sweep(3, 0, true, &mut out);
        assert!(out.is_empty(), "single-player sends nothing");
    }

    /// W4-c28: the sweep's `flag` latch (`NPC.cs:93158`/`:93164`) — the quiet
    /// `DelBuff`s set `expired_send` when a slot expired; a sweep over a live
    /// bar leaves it false. The drain takes the latch (the App-side witness
    /// `an_expired_buff_sweep_sends_one_54_from_the_host` pins the wire).
    #[test]
    fn the_sweep_latches_expired_send_only_when_a_slot_expired() {
        let mut b = NpcBuffs::default();
        b.buff_type[0] = 31;
        b.buff_time[0] = 0; // expired: type > 0, time <= 0 (`:93161`)
        b.clear_expired_buffs();
        assert!(b.expired_send, "the expiry latched the flag");
        assert_eq!(b.buff_type[0], 0, "the quiet DelBuff cleared the slot");
        // A live bar: no expiry, no latch.
        let mut b = NpcBuffs::default();
        b.buff_type[0] = 31;
        b.buff_time[0] = 60;
        b.clear_expired_buffs();
        assert!(!b.expired_send, "a live bar latches nothing");
    }

    #[test]
    fn find_buff_index_matches_the_c_sharp() {
        // NPC.cs:91174-91188 — the immune table hides the buff, then the
        // first slot with time >= 1.
        let mut b = NpcBuffs::default();
        assert_eq!(b.find_buff_index(20), None);
        b.add_buff(20, 60);
        b.add_buff(70, 60);
        assert_eq!(b.find_buff_index(70), Some(1));
        b.buff_immune[20] = true;
        assert_eq!(b.find_buff_index(20), None);
        assert_eq!(b.find_buff_index(0), None);
    }

    // -----------------------------------------------------------------
    // W4-f47 — buff 353 (Shimmering) + the repeated-buff helper witnesses
    // (WRITTEN NOT RUN, code-only mode)
    // -----------------------------------------------------------------

    #[test]
    fn w4_f47_buff_353_sets_the_shimmering_flag() {
        // NPC.cs:93395-93405 — the non-immune branch sets shimmering.
        let mut b = NpcBuffs::default();
        b.add_buff(353, 100);
        let mut hp = 100;
        let flags = b.update_buffs_tick(&mut hp, 100);
        assert!(flags.shimmering);
        assert_eq!(b.buff_time_of(353), 99, "the tick decremented");
        // No 353 → the flag is false (the reset is implicit).
        let mut b2 = NpcBuffs::default();
        let flags2 = b2.update_buffs_tick(&mut hp, 100);
        assert!(!flags2.shimmering);
    }

    #[test]
    fn w4_f47_buff_353_immune_deletes_mid_scan() {
        // NPC.cs:93397-93400 — buffImmune[353] → DelBuff(i) IN the scan:
        // the shift-left skips the shifted-in slot this tick.
        let mut b = NpcBuffs::default();
        b.buff_immune[353] = true;
        b.buff_type[0] = 353;
        b.buff_time[0] = 50;
        b.buff_type[1] = 20; // Poisoned shifts into slot 0, skipped this tick
        b.buff_time[1] = 50;
        let mut hp = 100;
        let flags = b.update_buffs_tick(&mut hp, 100);
        assert!(
            b.expired_send,
            "the non-quiet DelBuff(i) latches the host 54"
        );
        assert!(!flags.shimmering, "the immune branch never sets the flag");
        assert!(!flags.poisoned, "the shifted-in slot is skipped this tick");
        assert_eq!(b.buff_type[0], 20);
        assert_eq!(b.buff_time[0], 50, "the shifted-in buff did not decrement");
        assert_eq!(b.find_buff_index(353), None, "353 is gone");
        // The next tick processes the shifted-in Poisoned.
        let flags2 = b.update_buffs_tick(&mut hp, 100);
        assert!(flags2.poisoned);
    }

    #[test]
    fn w4_f47_try_adding_repeated_buff_respects_the_low_threshold() {
        // NPC.cs:94586-94596 — absent → add; present with time <= 10 →
        // refresh; present above 10 → no-op; immune → never.
        let mut b = NpcBuffs::default();
        b.try_adding_repeated_buff(353, 100, 10);
        assert_eq!(b.buff_time_of(353), 100);
        // Above the threshold: no refresh. Start below the offered time (50)
        // so an unconditional AddBuff(353, 100) would raise it to 100
        // (AddBuff's `buffTime >= time` early return only hides it at 100).
        b.buff_time[0] = 50;
        b.try_adding_repeated_buff(353, 100, 10);
        assert_eq!(b.buff_time_of(353), 50);
        // At/below the threshold: refresh.
        b.buff_time[0] = 10;
        b.try_adding_repeated_buff(353, 100, 10);
        assert_eq!(b.buff_time_of(353), 100);
        // Immune: never added.
        let mut b2 = NpcBuffs::default();
        b2.buff_immune[353] = true;
        b2.try_adding_repeated_buff(353, 100, 10);
        assert_eq!(b2.find_buff_index(353), None);
    }

    #[test]
    fn w4_f47_remove_buff_deletes_the_found_index() {
        // The town arm's FindBuffIndex(353) → DelBuff (NPC.cs:92846-92850).
        let mut b = NpcBuffs::default();
        b.add_buff(353, 100);
        b.add_buff(20, 60);
        b.remove_buff(353);
        assert_eq!(b.find_buff_index(353), None);
        assert_eq!(b.find_buff_index(20), Some(0), "the tail shifted left");
        assert_eq!(b.buff_time[0], 60, "the shifted buff keeps its time");
        assert!(b.expired_send, "remove_buff is the non-quiet DelBuff (host 54)");
        // Absent → no-op, no latch.
        b.expired_send = false;
        b.remove_buff(353);
        assert_eq!(b.find_buff_index(20), Some(0));
        assert!(!b.expired_send, "a missed FindBuffIndex queues nothing");
    }

    #[test]
    fn c1159_thw_torch_slime_on_fire_row_is_skipped_only_with_get_good_world() {
        // NPC.cs:92873-92876: `if (onFire && (type != 1 || ai[1] != 8f ||
        // !Main.getGoodWorld)) { none.AddFlamable(8); }` — the For the Worthy
        // Torch Slime (type 1, ai[1] == 8f) skips the row; the other fire rows
        // are not gated.
        let torch_good = NpcBuffContext {
            npc_type: 1,
            ai1: 8.0,
            get_good_world: true,
            ..NpcBuffContext::default()
        };
        let mut b = NpcBuffs::default();
        b.add_buff(24, 100);
        let mut hp = 10_000;
        b.update_buffs_tick_gated_with_stacks_bane_and_context(
            &mut hp,
            10_000,
            false,
            |_| 0,
            DryadBaneInput::default(),
            torch_good,
        );
        assert_eq!(
            b.life_regen_count, 0,
            "the getGood Torch Slime skips AddFlamable(8)"
        );

        // The same slime without getGoodWorld takes the row.
        let mut plain = NpcBuffs::default();
        plain.add_buff(24, 100);
        plain.update_buffs_tick_gated_with_stacks_bane_and_context(
            &mut hp,
            10_000,
            false,
            |_| 0,
            DryadBaneInput::default(),
            NpcBuffContext {
                npc_type: 1,
                ai1: 8.0,
                ..NpcBuffContext::default()
            },
        );
        assert_eq!(plain.life_regen_count, -8, "no getGoodWorld → AddFlamable(8)");

        // Only the onFire row is gated: OnFire3 (323) still lands for the same
        // Torch Slime context (`:92877-92880` has no getGood gate).
        let mut fire3 = NpcBuffs::default();
        fire3.add_buff(323, 100);
        fire3.update_buffs_tick_gated_with_stacks_bane_and_context(
            &mut hp,
            10_000,
            false,
            |_| 0,
            DryadBaneInput::default(),
            torch_good,
        );
        assert_eq!(fire3.life_regen_count, -30);
    }

    #[test]
    fn c1161_immortal_npc_skips_heal_and_dot_life_writes() {
        // NPC.cs:92988-93002 heal: `while (lifeRegenCount >= 120) {
        // lifeRegenCount -= 120; if (!immortal) { ... } }` — the count still
        // drains, the life writes are skipped.
        let immortal = NpcBuffContext {
            immortal: true,
            ..NpcBuffContext::default()
        };
        let mut heal = NpcBuffs::default();
        heal.life_regen_count = 240;
        let mut hp = 10;
        heal.update_buffs_tick_gated_with_stacks_bane_and_context(
            &mut hp,
            20,
            false,
            |_| 0,
            DryadBaneInput::default(),
            immortal,
        );
        assert_eq!(hp, 10, "immortal skips the heal writes");
        assert_eq!(heal.life_regen_count, 0, "the count still drained");

        // NPC.cs:93137-93140: `if (!Main.npc[num].immortal)
        // Main.npc[num].life -= amount;` — the chunk loop still consumes the
        // count, the life subtraction is skipped. Bleeding (30) chunks 4 per
        // 20 ticks at -480.
        let mut dot = NpcBuffs::default();
        dot.add_buff(30, 1000);
        let mut hp = 100;
        for _ in 0..20 {
            dot.update_buffs_tick_gated_with_stacks_bane_and_context(
                &mut hp,
                100,
                false,
                |_| 0,
                DryadBaneInput::default(),
                immortal,
            );
        }
        assert_eq!(hp, 100, "immortal takes no DoT damage");
        assert_eq!(dot.life_regen_count, 0, "the chunk consumed the count");
    }

    #[test]
    fn c1160_linked_segment_dot_drains_the_carrier_pool() {
        // NPC.cs:93132-93140: `int num = whoAmI; if (realLife >= 0) num =
        // realLife; if (!Main.npc[num].immortal) Main.npc[num].life -= amount;`
        // — a segment's DoT chunk lands on the carrier's life under the
        // carrier's immortal flag.
        let segment_ctx = NpcBuffContext {
            has_carrier: true,
            ..NpcBuffContext::default()
        };
        let mut seg = NpcBuffs::default();
        seg.add_buff(30, 1000); // Bleeding: Add(24, 4), 4-damage chunks at -480
        let mut seg_hp = 100;
        let mut carrier_hp = 100;
        for _ in 0..20 {
            seg.update_buffs_tick_gated_with_stacks_bane_context_and_carrier(
                &mut seg_hp,
                100,
                false,
                |_| 0,
                DryadBaneInput::default(),
                segment_ctx,
                Some(NpcDotLife {
                    hp: &mut carrier_hp,
                    immortal: false,
                    hit_dir: None,
                }),
            );
        }
        assert_eq!(carrier_hp, 96, "the chunk drains the carrier's pool");
        assert_eq!(seg_hp, 100, "the segment's own hp is untouched");

        // An immortal carrier takes nothing (`:93137`/`:93142`).
        let mut seg2 = NpcBuffs::default();
        seg2.add_buff(30, 1000);
        let mut seg_hp2 = 100;
        let mut carrier_hp2 = 100;
        for _ in 0..20 {
            seg2.update_buffs_tick_gated_with_stacks_bane_context_and_carrier(
                &mut seg_hp2,
                100,
                false,
                |_| 0,
                DryadBaneInput::default(),
                segment_ctx,
                Some(NpcDotLife {
                    hp: &mut carrier_hp2,
                    immortal: true,
                    hit_dir: None,
                }),
            );
        }
        assert_eq!(
            carrier_hp2, 100,
            "the carrier's immortal skips the subtraction"
        );
        assert_eq!(seg_hp2, 100);
        assert_eq!(seg2.life_regen_count, 0, "the count was consumed");
    }

    /// c11773 — the LIVE tick path (Npc::update_preamble_with fed the real
    /// Npc::buff_context / Npc::dryad_bane_input snapshots, what
    /// world_sim::npcs::live_update_preamble and the style wrapper call) must
    /// see the NPC + world progression, not a defaulted Classic snapshot:
    /// hardMode + infectedSeed → buff 186 dps 11 → Add(11*2, 11/3) = -22.
    #[test]
    fn live_npc_preamble_buff_tick_uses_the_real_npc_and_world_context() {
        use crate::npc::Npc;
        use tr_core::world::World;
        let mut world = World::new("t".into(), 200, 200);
        world.hard_mode = true;
        world
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::WORLD_IS_INFECTED);
        let mut n = Npc::new(NpcKind::Zombie, 100.0, 100.0, 1, 0.0);
        n.buffs.add_buff(186, 1000);
        let ctx = n.buff_context(&world);
        let bane = Npc::dryad_bane_input(&world);
        assert_eq!(bane.damage_per_second(), 11, "(int)(8 * 1.4)");
        let hp_before = n.hp;
        let flags = n.update_preamble_with(1.0 / 60.0, ctx, bane, None);
        assert!(flags.dryad_bane, "buff 186 maps to the flag");
        assert_eq!(
            n.buffs.life_regen_count, -22,
            "the live tick uses the world dps, not the default 4 (-8)"
        );
        assert_eq!(n.hp, hp_before, "-22 has not reached the -120 chunk");
    }
}


#[cfg(test)]
mod w5_npc_stats_tests {
    use super::*;

    fn immune(kind: NpcKind, id: usize) -> bool {
        NpcBuffs::for_kind(kind).buff_immune[id]
    }

    /// F-4 — the town roster's `SpecificallyImmuneTo = [31]` rows were all
    /// dropped by the merge. WRITTEN NOT RUN (code-only).
    #[test]
    fn w5_npc_stats_town_npcs_are_confused_immune() {
        for kind in [
            NpcKind::Guide,
            NpcKind::Merchant,
            NpcKind::Dryad,
            NpcKind::Nurse,
            NpcKind::ArmsDealer,
            NpcKind::Demolitionist,
            NpcKind::Painter,
            NpcKind::WitchDoctor,
            NpcKind::Clothier,
            NpcKind::Wizard,
            NpcKind::BoundWizard,
            NpcKind::Mechanic,
            NpcKind::BoundMechanic,
            NpcKind::Angler,
            NpcKind::Stylist,
            NpcKind::TaxCollector,
            NpcKind::Golfer,
            NpcKind::DyeTrader,
            NpcKind::PartyGirl,
            NpcKind::Zoologist,
            NpcKind::Princess,
            NpcKind::SantaClaus,
            NpcKind::Truffle,
            NpcKind::Steampunker,
            NpcKind::Cyborg,
        ] {
            assert!(immune(kind, 31), "{kind:?} is Confused-immune (NPCID.cs:395)");
        }
    }

    /// F-4 — the combat roster's non-empty rows. WRITTEN NOT RUN (code-only).
    #[test]
    fn w5_npc_stats_combat_immunities_match_csharp() {
        assert!(immune(NpcKind::Hornet, 20) && immune(NpcKind::Hornet, 31));
        assert!(immune(NpcKind::Hellbat, 24) && immune(NpcKind::Hellbat, 323));
        assert!(!immune(NpcKind::Hellbat, 31));
        for id in [24, 31, 153, 323] {
            assert!(immune(NpcKind::VoodooDemon, id), "VoodooDemon {id}");
        }
        assert!(immune(NpcKind::EaterOfSouls, 31));
        for id in [20, 24, 31, 323] {
            assert!(immune(NpcKind::MeteorHead, id), "MeteorHead {id}");
            assert!(immune(NpcKind::Golem, id), "Golem {id}");
            assert!(immune(NpcKind::GolemHead, id), "GolemHead {id}");
        }
        for id in [30, 31, 375] {
            assert!(immune(NpcKind::EaterOfWorldsHead, id), "EoW {id}");
            assert!(immune(NpcKind::EaterOfWorldsBody, id), "EoW body {id}");
            assert!(immune(NpcKind::EaterOfWorldsTail, id), "EoW tail {id}");
        }
        for id in [20, 31, 169, 337, 344] {
            assert!(immune(NpcKind::SkeletronHead, id), "Skeletron {id}");
            assert!(immune(NpcKind::SkeletronPrime, id), "Prime {id}");
        }
        for id in [24, 31, 323] {
            assert!(immune(NpcKind::WallOfFlesh, id), "WoF {id}");
            assert!(immune(NpcKind::WallOfFleshEye, id), "WoF eye {id}");
        }
        for kind in [
            NpcKind::MoonLordHead,
            NpcKind::MoonLordHand,
            NpcKind::MoonLordCore,
            NpcKind::MoonLordFreeEye,
            NpcKind::MoonLordLeechBlob,
            NpcKind::Firefly,
            NpcKind::Lavafly,
            NpcKind::Shimmerfly,
            NpcKind::Snail,
            NpcKind::GlowingSnail,
            NpcKind::MagmaSnail,
            NpcKind::Duck,
            NpcKind::TownBunny,
            NpcKind::TownCat,
            NpcKind::TownDog,
            NpcKind::SandElemental,
            NpcKind::SandShark,
            NpcKind::Sharkron,
            NpcKind::Sharkron2,
        ] {
            assert!(immune(kind, 31), "{kind:?} is Confused-immune");
        }
        for kind in [
            NpcKind::DevourerHead,
            NpcKind::DevourerBody,
            NpcKind::DevourerTail,
            NpcKind::GiantWormHead,
            NpcKind::GiantWormBody,
            NpcKind::GiantWormTail,
            NpcKind::Hungry,
            NpcKind::LeechHead,
            NpcKind::LeechBody,
            NpcKind::LeechTail,
            NpcKind::Shark,
            NpcKind::Piranha,
            NpcKind::Goldfish,
            NpcKind::Antlion,
            NpcKind::Frog,
            NpcKind::LadyBug,
            NpcKind::GoldLadyBug,
        ] {
            assert!(immune(kind, 31), "{kind:?} is Confused-immune");
        }
    }

    /// F-5 — the 37 `ImmuneToAllBuffsThatAreNotWhips` rows set every
    /// non-whip buff; `ImmuneToWhips` adds the two whip ids (310/362).
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w5_npc_stats_all_not_whips_mask_is_modelled() {
        assert!(immune_to_all_buffs_that_are_not_whips(NpcKind::TheDestroyer));
        assert!(immune_to_all_buffs_that_are_not_whips(NpcKind::MartianSaucer));
        assert!(!immune_to_all_buffs_that_are_not_whips(NpcKind::Zombie));
        // Non-whip debuffs are refused, the whip debuffs are not (no
        // ImmuneToWhips on the Destroyer).
        for id in [20, 24, 31, 39, 44, 153, 323, 324] {
            assert!(immune(NpcKind::TheDestroyer, id), "Destroyer non-whip {id}");
        }
        assert!(!immune(NpcKind::TheDestroyer, 310));
        assert!(!immune(NpcKind::TheDestroyer, 362));
        // BlazingWheel carries both flags.
        assert!(immune(NpcKind::BlazingWheel, 31));
        assert!(immune(NpcKind::BlazingWheel, 310) && immune(NpcKind::BlazingWheel, 362));
        assert!(whip_immune(NpcKind::CultistBossClone));
    }

    /// F-4 — the regenerated table is one live arm per kind: a spot-check
    /// that no later duplicate can shadow a different value.
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w5_npc_stats_immunity_table_has_one_arm_per_kind() {
        // These used to be early `&[]` arms shadowing later correct rows.
        assert_eq!(debuff_immune_ids(NpcKind::Duck), &[31]);
        assert_eq!(debuff_immune_ids(NpcKind::Firefly), &[31]);
        assert_eq!(debuff_immune_ids(NpcKind::Snail), &[31]);
        assert_eq!(debuff_immune_ids(NpcKind::Hornet), &[20, 31]);
        assert_eq!(debuff_immune_ids(NpcKind::Tumbleweed), &[31]);
        assert_eq!(debuff_immune_ids(NpcKind::Vulture), &[31]);
    }

    /// a05-S05-076-1 — the buff-186 Dryad's Bane row now lands: the flag maps
    /// (`NPC.cs:93355-93358`) and `Add(dps*2, dps/3)` folds into the tick
    /// (`:92937-92941`). The fresh Classic default is dps 4 → -8 regen count;
    /// a hardmode + infected snapshot doubles the base and adds 0.4 to the
    /// multiplier: (int)(8 * 1.4) = 11 → -22.
    #[test]
    fn a05_s05_076_the_dryad_bane_row_uses_the_progression_dps() {
        let mut fresh = NpcBuffs::default();
        fresh.add_buff(186, 1000);
        let mut hp = 100;
        let flags = fresh.update_buffs_tick_gated_with_stacks_and_bane(
            &mut hp,
            100,
            false,
            |_| 0,
            DryadBaneInput::default(),
        );
        assert!(flags.dryad_bane, "buff 186 maps to the flag");
        assert_eq!(fresh.life_regen_count, -8, "Add(4*2, 4/3) → -8 regen count");
        assert_eq!(hp, 100, "-8 has not reached the first -120 chunk");

        let bane = DryadBaneInput {
            hard_mode: true,
            infected_seed: true,
            ..DryadBaneInput::default()
        };
        assert_eq!(bane.damage_per_second(), 11, "(int)(8 * 1.4)");
        let mut hard = NpcBuffs::default();
        hard.add_buff(186, 1000);
        let mut hp2 = 100;
        hard.update_buffs_tick_gated_with_stacks_and_bane(&mut hp2, 100, false, |_| 0, bane);
        assert_eq!(hard.life_regen_count, -22, "Add(11*2, 11/3)");
    }

    /// a05-S05-076-1 — the buff-151 SoulDrain row: `Add(50, 5)` for an NPC
    /// that owns its life (`realLife == -1`), skipped for a linked worm
    /// segment (`realLife != -1`), per `NPC.cs:92942-92945`.
    #[test]
    fn a05_s05_076_the_soul_drain_row_skips_a_carrier_segment() {
        let mut own = NpcBuffs::default();
        own.add_buff(151, 1000);
        let mut hp = 100;
        let flags = own.update_buffs_tick_gated_with_stacks_bane_and_context(
            &mut hp,
            100,
            false,
            |_| 0,
            DryadBaneInput::default(),
            NpcBuffContext::default(),
        );
        assert!(flags.soul_drain, "buff 151 maps to the flag");
        assert_eq!(own.life_regen_count, -50, "Add(50, 5) → -50 regen count");

        let segment = NpcBuffContext {
            has_carrier: true,
            ..NpcBuffContext::default()
        };
        let mut seg = NpcBuffs::default();
        seg.add_buff(151, 1000);
        let mut hp2 = 100;
        seg.update_buffs_tick_gated_with_stacks_bane_and_context(
            &mut hp2,
            100,
            false,
            |_| 0,
            DryadBaneInput::default(),
            segment,
        );
        assert_eq!(seg.life_regen_count, 0, "realLife != -1 skips the row");
    }
}
