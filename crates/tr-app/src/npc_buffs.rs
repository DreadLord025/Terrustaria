//! NPC buff storage and the DoT tick — the `NPC.buffType[20]` / `buffTime[20]`
//! engine (`NPC.AddBuff`, `NPC.DelBuff`), the per-tick buff block of
//! `UpdateNPC` (set flags → clear expired → apply DOTs) and the roster's
//! debuff immunities.
//!
//! Source map (all line numbers into `decompiled/Terraria/`):
//! - `NPC.maxBuffs = 20`: `NPC.cs:95189`; `buffType`/`buffTime`/`buffImmune`:
//!   `NPC.cs:6193-6197`; `lifeRegen`/`lifeRegenCount`: `NPC.cs:6247-6249`
//! - `NPC.AddBuff`: `NPC.cs:89926-89983`; `NPC.DelBuff`: `NPC.cs:90002-90023`;
//!   `NPC.FindBuffIndex`: `NPC.cs:89910-89924`
//! - the `UpdateNPC` buff block order: `NPC.cs:90373-90377` (flags reset → set
//!   flags → soul drain → clear expired → apply DOTs)
//! - `UpdateNPC_BuffSetFlags` (timer decrement + id→flag map): `NPC.cs:91965-92149`
//! - `UpdateNPC_BuffFlagsReset`: `NPC.cs:92151-92192`
//! - `UpdateNPC_BuffClearExpiredBuffs`: `NPC.cs:91890-91909`
//! - `UpdateNPC_BuffApplyDOTs` + `DOTTally`: `NPC.cs:91594-91774`, `NPC.cs:59-141`
//! - `NPC.GetHurtByDebuff`: `NPC.cs:91864-91888`
//! - debuff immunities: `NPC.cs:17823-17833`, `DataStructures/NPCDebuffImmunityData.cs`,
//!   `NPCID.Sets.DebuffImmunitySets` (`NPCID.cs:6075+`); the shimmer-353
//!   flag: `NPC.cs:17838` + `NPCID.Sets.ShimmerImmunity` (`NPCID.cs:10467`,
//!   W4-d6 residual 9)
//!
//! The Player-side chains live in `buffs.rs` (`Player.AddBuff` family); the C#
//! keeps the two chains separate (no fed/pet/melee stages, no
//! `DetermineBuffTimeToAdd` here) and so does the port.

use crate::buffs::{self, BUFF_ID_COUNT};
use crate::npc::NpcKind;

/// `NPC.maxBuffs` (`NPC.cs:95189`).
pub const NPC_MAX_BUFFS: usize = 20;

/// The per-tick buff flags of `UpdateNPC_BuffSetFlags` (`NPC.cs:91965-92149`),
/// restricted to the ids the ported systems consume. The C# keeps them as NPC
/// fields wiped by `UpdateNPC_BuffFlagsReset` (`NPC.cs:92151-92192`) at the
/// start of every tick; deriving them fresh each tick is equivalent.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NpcBuffFlags {
    /// buff 20 `Poisoned` (`NPC.cs:91981-91984`).
    poisoned: bool,
    /// buff 30 `Bleeding` (`NPC.cs:91989-91992`).
    bleeding: bool,
    /// buff 375 `Hemorrhage` (`NPC.cs:91993-91996`).
    hemorrhage: bool,
    /// buff 70 `Venom` (`NPC.cs:91997-92000`).
    venom: bool,
    /// buff 395 `PotentAcid` (`NPC.cs:92005-92008`).
    potent_acid: bool,
    /// buff 397 `ChlorophyteSpore` (`NPC.cs:92001-92004`).
    chlorophyte_spore: bool,
    /// buff 24 `OnFire` (`NPC.cs:92009-92016`).
    on_fire: bool,
    /// buff 323 `OnFire3` (`NPC.cs:92125-92128`).
    on_fire3: bool,
    /// buff 44 `Frostburn` (`NPC.cs:92037-92044`).
    on_frost_burn: bool,
    /// buff 324 `Frostburn2` (`NPC.cs:92129-92132`).
    on_frost_burn2: bool,
    /// buff 39 `CursedInferno` (`NPC.cs:92033-92036`).
    on_fire2: bool,
    /// buff 153 `ShadowFlame` (`NPC.cs:92069-92072`).
    shadow_flame: bool,
    /// buff 204 `Oiled` (`NPC.cs:92105-92108`).
    oiled: bool,
    /// buff 169 `Javelined` (`NPC.cs:92077-92080`) — the
    /// `AddStackedProjecitle(598, 3, 1)` DoT row (`NPC.cs:91653-91656`).
    javelined: bool,
    /// buff 337 `TentacleSpiked` (`NPC.cs:92081-92084`) — the
    /// `AddStackedProjecitle(971, 3, 1)` row (`NPC.cs:91657-91660`).
    tentacle_spiked: bool,
    /// buff 344 `BloodButchered` (`NPC.cs:92085-92088`) — the
    /// `AddStackedProjecitle(975, 4, 1)` row (`NPC.cs:91665-91668`).
    blood_butchered: bool,
    /// buff 183 `Celled` (`NPC.cs:92089-92092`) — the
    /// `AddStackedProjecitle(614, 20, 1)` row (`NPC.cs:91673-91676`).
    celled: bool,
    /// buff 189 `Daybreak` (`NPC.cs:92097-92100`) — the
    /// `AddStackedProjecitle(636, 100, 4)` row (`NPC.cs:91669-91672`).
    daybreak: bool,
    /// buff 362 `markedByEelWhip` (`NPC.cs:92113-92116`) — the `Add(100, 50)`
    /// DoT row (`:91661-91663`).
    marked_by_eel_whip: bool,
    /// buff 398 `AcceleratePoisons` (`NPC.cs:91973-91976`).
    accelerate_poisons: bool,
    /// buff 137 `drippingSlime` (`NPC.cs:92049-92052`).
    dripping_slime: bool,
    /// buff 353 `Shimmering` (`NPC.cs:92133-92143`) - the immune-353 branch
    /// DELETES the buff mid-scan instead of setting this flag (verbatim
    /// `DelBuff(i)`, the shift-left skips the shifted-in slot this tick).
    pub shimmering: bool,
    /// buff 151 `SoulDrain` (`NPC.cs:91965+`) - the Spirit Flame's NPC flag
    /// (`UpdateNPC_SoulDrainDebuff`, `:90957-90984`).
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
    /// vampirism / `lavaWet` rows add back (`:91686-91700`). Still 0 until a
    /// row sets it — those rows need the NPC `type`/`ai[1]`/`lavaWet`
    /// (W4 B3) — but the `lifeRegen +=` consumer (`:91712`) is wired.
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

    /// `DOTTally.SupportAcceleration` (`NPC.cs:134-140`).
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

    /// `DOTTally.AddFlamable` (`NPC.cs:102-114`): `drippingSlime` (buff 137)
    /// doubles the fire family. The vampire-seed `+16` (`type == 1 && ai[1] == 9`,
    /// `NPC.cs:108-111`) is NOT modelled: this tally receives no NPC `type`/`ai[1]`
    /// input. It is a live gap, not dead code — the port's own slime spawner sets
    /// `ai[1] = 9` under the vampirism micro-seed (`npc_ai_slime.rs:626-632`,
    /// mirroring `NPC.cs:60569-60572`). Closing it needs a signature change
    /// (`RISK:COMPILE`, W4 B4).
    fn add_flamable(&mut self, mut regen_loss: i32, expected: i32, flags: &NpcBuffFlags) {
        if flags.dripping_slime {
            regen_loss *= 2;
        }
        self.support_acceleration(regen_loss, flags.accelerate_poisons);
        self.add(regen_loss, expected);
    }

    /// `DOTTally.AddStackedProjecitle` (`NPC.cs:116-132`) with the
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

/// The NPC's 20 buff slots plus the `buffImmune` table and the drain
/// accumulator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcBuffs {
    /// `NPC.buffType[20]` (`NPC.cs:6193`); 0 = empty slot.
    pub buff_type: [i32; NPC_MAX_BUFFS],
    /// `NPC.buffTime[20]`, in ticks (`NPC.cs:6195`).
    pub buff_time: [i32; NPC_MAX_BUFFS],
    /// `NPC.buffImmune[BuffID.Count]` (`NPC.cs:6197`).
    pub buff_immune: [bool; BUFF_ID_COUNT],
    /// `NPC.lifeRegenCount` (`NPC.cs:6249`): the ±120 damage/heal chunk
    /// accumulator carried between ticks.
    pub life_regen_count: i32,
    /// W4-c28: the `NPC.AddBuff` HOST `54` intent (`NPC.cs:89979-89982`):
    /// every accepted (type, time) pair queues one here at the write point;
    /// the immune/same-id/20-debuff rejections never reach it (the C# host
    /// send sits after the apply). The App-side drains
    /// (`netglue::drain_npc_buff_sends`, at the sim-pass tails + the 60 Hz
    /// net-step catch-all) send one full `54` list per touched NPC.
    /// NOT part of the buff state — the `54` reader's array writes never
    /// touch it.
    pub net_sends: Vec<(i32, i32)>,
    /// W4 B7/F3: the client `53` intent (`NPC.cs:89932-89935`). The C#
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
    /// (`NPC.cs:91890-91896`) — a client keeps expired slots until the
    /// server's `54` — so [`Self::clear_expired_buffs`] reads it. Default 0
    /// (SP) keeps the sweep for every non-net caller/test.
    pub net_mode: u8,
    /// W4-c28: the host `54` latch. The C# sends the full buff list from two
    /// places that both produce the same body: the expired sweep's `flag`
    /// (`UpdateNPC_BuffClearExpiredBuffs`, `NPC.cs:91896-91908`) and a
    /// non-quiet `DelBuff` (`:90019-90022`, reached by the buff-353 immune
    /// mid-scan delete `:92137`, the town-shimmer removal `:91589` and the
    /// water strip `:93286`/`:93298`). The buff engine only mirrors the
    /// netMode for the expiry-sweep gate (see [`Self::net_mode`]), so both
    /// sites latch here and the App-side drain
    /// (`netglue::drain_npc_buff_sends`) sends one list host-only
    /// (`net_npc_sync::expired_buff_sweep` owns the role gate). NOT part of
    /// the buff state.
    pub expired_send: bool,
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
        }
    }
}

/// The roster's slice of `NPCID.Sets.DebuffImmunitySets` (`NPCID.cs:6075+`)
/// — each ported kind's `SpecificallyImmuneTo` list, keyed on the C#
/// `NPC.type` (the [`crate::npc::NpcKind::cs_id`] / WIRE_IDS mapping).
/// Kinds with a null or absent `DebuffImmunitySets` entry answer `&[]`, like
/// the C# else-branch (`NPC.cs:17823-17828`). The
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
        | NpcKind::MysterySnowman
        | NpcKind::SnowBalla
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
/// `NPCID.Sets.ShimmerImmunity` (`NPCID.cs:10467`) — the C# `NPC.type`
/// ids whose `SetDefaults` writes `buffImmune[353] = true` (`NPC.cs:17838`).
/// The set verbatim, compressed to ranges where the C# lists contiguous
/// runs (245-249, 381-421, 423-429, 516-523, 551-578, 657-660, 678-683).
/// Keyed on `cs_id` — the snail trio 359/360/655 is NOT in the set (their
/// aiStyle-67 probe owns the shimmer transform, `NPC.cs:34350-34360`),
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
/// pirate ship and the Dungeon Guardian (W4-d34) are on the ported roster —
/// the whip tag gate
/// (`WhipTagEffect.CanApplyTagToNPC`) reads this.
    // MERGE-SIDE (367 s1): the union keeps d34's DungeonGuardian row and
    // W4-g4/d22's BlazingWheel + DD2LanePortal rows; d42's fairy critters
    // 583-585 drop with the d33-owned dups (d33 re-adds their
    // `ImmuneToWhips` rows at the small-lanes splice, `NPCID.cs:9420+`).
/// pirate ship and (W4-d33 wiring) the three fairy critters are on the
/// ported roster — the whip tag gate
/// (`WhipTagEffect.CanApplyTagToNPC`) reads this.
/// pirate ship and the lane portal (W4-d41) are on the ported roster — the
/// whip tag gate (`WhipTagEffect.CanApplyTagToNPC`) reads this.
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

/// `NPCDebuffImmunityData.ImmuneToAllBuffsThatAreNotWhips` (`NPCID.cs:6075+`)
/// — the 37 rows that mark every buff except the two NPC-whip debuffs
/// (`BuffID.Sets.IsAnNPCWhipDebuff` = 310/362, `BuffID.cs:46`). The C#
/// `ApplyToNPC` mask loop overwrites the whole `buffImmune` array; the
/// `SpecificallyImmuneTo` list is applied afterwards (`NPC.cs:17818-17833`).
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
    /// `SetDefaults`' immunity application (`NPC.cs:17823-17833`): the kind's
    /// `DebuffImmunitySets` entry, then the derived rules — immune 20 ⇒
    /// immune 30 + 375 (`NPC.cs:17828-17833`), immune 69 ⇒ immune 36
    /// (`:17834`-shaped second rule). The 69/36 rule is data-driven in the C#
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
        // `NPC.cs:17838` — `buffImmune[353] = NPCID.Sets.ShimmerImmunity
        // [this.type]`: the unconditional post-dictionary write, keyed on
        // the C# `NPC.type` (the roster's `cs_id`), NOT the debuff rows
        // above. The set (`NPCID.cs:10467`) is the range-compressed
        // `shimmer_immune` predicate. The Shimmerfly 677 (a set member)
        // rejects buff 353 so it never re-shimmers; the snail trio
        // (non-members) stays susceptible — the aiStyle-67 probe owns
        // their transform (`NPC.cs:34350-34360`).
        buffs.buff_immune[353] = shimmer_immune(kind.cs_id());
        buffs
    }

    /// `NPC.AddBuff` (`NPC.cs:89926-89983`): the immune guard, the same-id
    /// early-outs, then the evict loop — first non-debuff slot, first empty
    /// slot from there, evict and retry, otherwise reject. A bar of 20
    /// debuffs rejects everything. The net branches (`NPC.cs:89932-89935`
    /// client `53`, `:89979-89982` host `54`) queue role-tagged intents that
    /// the App drain sends by role; unlike `Player.AddBuff` there are no
    /// fed/pet/melee/reduce-time/`DetermineBuffTimeToAdd` stages.
    pub fn add_buff(&mut self, buff_type: i32, time: i32) {
        if self.buff_immune[buff_type as usize] {
            return; // NPC.cs:89928-89931
        }
        // W4 B7/F3 — the C# client `53` is sent HERE, right after the immune
        // guard and before the rejection returns (`NPC.cs:89932-89935`): a
        // same-id/longer-time or 20-debuff rejection still reports the
        // attempt. The host's `54` stays at the accepted write below
        // (`:89979-89982`), so the two role intents are queued separately.
        self.client_sends.push((buff_type, time));
        let mut num: i32 = -1;
        for i in 0..NPC_MAX_BUFFS {
            if self.buff_type[i] == buff_type {
                if self.buff_time[i] >= time {
                    return; // the longer existing time wins (NPC.cs:89941-89944)
                }
                num = i as i32; // refresh this slot below (NPC.cs:89945-89946)
                break;
            }
        }
        while num == -1 {
            // First slot that is not a debuff — an empty slot 0 qualifies,
            // `Main.debuff[0]` is false (NPC.cs:89952-89959).
            let mut num2: i32 = -1;
            for j in 0..NPC_MAX_BUFFS {
                if !buffs::is_debuff(self.buff_type[j]) {
                    num2 = j as i32;
                    break;
                }
            }
            if num2 == -1 {
                return; // 20 debuffs — nothing to evict (NPC.cs:89960-89963)
            }
            for k in num2 as usize..NPC_MAX_BUFFS {
                if self.buff_type[k] == 0 {
                    num = k as i32;
                    break;
                }
            }
            if num == -1 {
                self.del_buff(num2 as usize); // evict and retry (NPC.cs:89972-89975)
            }
        }
        self.buff_type[num as usize] = buff_type; // NPC.cs:89977-89978
        self.buff_time[num as usize] = time;
        // W4-c28/B7: the host `54` intent (`NPC.cs:89979-89982`) queues at
        // the accepted-write point; the client `53` already queued after the
        // immune guard above. The App-side drain sends one wire per role.
        self.net_sends.push((buff_type, time));
    }

    /// W4-c28: takes the queued `NPC.AddBuff` net intents
    /// (`NPC.cs:89932-89935`/`:89979-89982`) — the App-side drain owns the
    /// wire slot + the role gate.
    pub fn take_net_sends(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.net_sends)
    }

    /// W4 B7/F3: takes the queued client `53` intents
    /// (`NPC.cs:89932-89935`) — the drain's client arm owns the wire.
    pub fn take_client_sends(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.client_sends)
    }

    /// `NPC.FindBuffIndex` (`NPC.cs:89910-89924`): the immune table hides the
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

    /// `NPC.DelBuff` (`NPC.cs:90002-90023`), QUIET form (the C# `quiet: true`
    /// callers: the `AddBuff` eviction `:89974` and the expiry sweep `:91901`).
    /// Unlike `Player.DelBuff` (which compacts every non-empty slot to the
    /// front), the NPC version shifts the tail left by one per empty slot,
    /// scanned left to right without rescanning: `[empty, empty, C]` compacts
    /// to `[empty, C, 0]`, not `[C, 0, 0]`. The non-quiet default (the host
    /// `54`, `:90019-90022`) is [`Self::del_buff_loud`].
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

    /// `NPC.DelBuff(index)` with the default `quiet = false` (`NPC.cs:90019-90022`):
    /// the host queues one `54` list after the shift. The port cannot test
    /// `Main.netMode` here, so the intent latches on [`Self::expired_send`],
    /// which the App drain sends host-only (same list body as the expiry
    /// sweep, so a same-pass coalesce is wire-identical).
    fn del_buff_loud(&mut self, buff_index: usize) {
        self.del_buff(buff_index);
        self.expired_send = true;
    }

    /// The buff block of `UpdateNPC` (`NPC.cs:90373-90377`), once per fixed
    /// step before the AI: flags reset (implicit — the flags are derived
    /// fresh) → set flags with the timer decrement → clear expired → apply
    /// DOTs. `UpdateNPC_SoulDrainDebuff` (`:90375`) and the VFX pass
    /// (`:90378`) have no port systems yet. Returns the tick's flags — the
    /// caller stores `shimmering` (buff 353) for the transparency ramp
    /// (`NPC.cs:91514`, W4-f47).
    pub fn update_buffs_tick(&mut self, hp: &mut i32, max_hp: i32) -> NpcBuffFlags {
        self.update_buffs_tick_gated(hp, max_hp, false)
    }

    /// [`Self::update_buffs_tick`] with the C# `dontTakeDamage` gate
    /// (`NPC.cs:91596`): the whole `DOTTally` block is skipped for a
    /// shielded NPC, while the flag/timer passes still run. The old entry
    /// above stays for the tests and for callers that never hold the flag.
    pub fn update_buffs_tick_gated(
        &mut self,
        hp: &mut i32,
        max_hp: i32,
        dont_take_damage: bool,
    ) -> NpcBuffFlags {
        let flags = self.set_flags_tick();
        self.clear_expired_buffs();
        if !dont_take_damage {
            self.apply_dots(&flags, hp, max_hp);
        }
        flags
    }

    /// `NPC.TryAddingRepeatedBuff` (`NPC.cs:93303-93313`): not immune, and
    /// (absent OR `buffTime <= low_threshold`) → `AddBuff(id, time)`. The
    /// shimmer contact calls it with (353, 100, default 10) (`:93073`).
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
    /// shimmer arm runs (`NPC.cs:91586-91590`; the water strip calls the same
    /// pair at `:93286`/`:93298`), so the host queues the `54` list.
    pub fn remove_buff(&mut self, buff_type: i32) {
        if let Some(i) = self.find_buff_index(buff_type) {
            self.del_buff_loud(i);
        }
    }

    /// `UpdateNPC_BuffSetFlags` (`NPC.cs:91965-92149`): per non-empty slot
    /// with time left — decrement `buffTime`, then map the id to its flag
    /// (the port maps only the ids with ported effects; tipsy 25, midas 72,
    /// ichor 69, confused 31 and the scythe-whip mark 310 have none yet). The
    /// vampire-slime `buffTime = 60` clamps (buffs 24/44 when `type == 1 &&
    /// ai[1] == 9`, `NPC.cs:92009-92016`, `:92037-92044`) are NOT modelled:
    /// this pass receives no NPC `type`/`ai[1]`. They are a live gap — the
    /// port's spawner writes that `ai[1]` under vampirism (`npc_ai_slime.rs:626-632`),
    /// and closing it needs a signature change (`RISK:COMPILE`, W4 B4). The
    /// `dripping` tail (`TryRemovingWaterPerishableEffects`, `:92145-92148`)
    /// needs the unported NPC Wet source.
    fn set_flags_tick(&mut self) -> NpcBuffFlags {
        let mut flags = NpcBuffFlags::default();
        for i in 0..NPC_MAX_BUFFS {
            let t = self.buff_type[i];
            if t <= 0 || self.buff_time[i] <= 0 {
                continue; // NPC.cs:91969-91972
            }
            if t == 398 {
                flags.accelerate_poisons = true; // NPC.cs:91973-91976
            }
            self.buff_time[i] -= 1; // NPC.cs:91977-91980
            match t {
                20 => flags.poisoned = true,
                30 => flags.bleeding = true,
                375 => flags.hemorrhage = true,
                70 => flags.venom = true,
                395 => flags.potent_acid = true,
                397 => flags.chlorophyte_spore = true,
                24 => flags.on_fire = true,
                323 => flags.on_fire3 = true,
                44 => flags.on_frost_burn = true,
                324 => flags.on_frost_burn2 = true,
                39 => flags.on_fire2 = true,
                153 => flags.shadow_flame = true,
                // buff 169 `Javelined` (`NPC.cs:92077-92080`), 337
                // `TentacleSpiked` (`:92081-92084`), 344 `BloodButchered`
                // (`:92085-92088`), 183 `Celled` (`:92089-92092`), 189
                // `Daybreak` (`:92097-92100`) — the `AddStackedProjecitle`
                // rows applied in `apply_dots`. 186 `DryadBane`
                // (`:92093-92096`) has no flag yet: its row needs world
                // progression (see `apply_dots`).
                169 => flags.javelined = true,
                337 => flags.tentacle_spiked = true,
                344 => flags.blood_butchered = true,
                183 => flags.celled = true,
                189 => flags.daybreak = true,
                204 => flags.oiled = true,
                137 => flags.dripping_slime = true,
                // buff 362 `markedByEelWhip` (`NPC.cs:92113-92116`) — its
                // `Add(100, 50)` DoT row is applied in `apply_dots`.
                362 => flags.marked_by_eel_whip = true,
                353 => {
                    // `NPC.cs:92133-92143`: immune → DelBuff(i) MID-scan
                    // (the shift-left skips the shifted-in slot this tick,
                    // exactly like the C# — the index loop re-reads the
                    // arrays each pass); the C# call is NON-quiet, so it
                    // latches the host `54`; else the shimmering flag arms the
                    // transparency ramp (`:91514`).
                    if self.buff_immune[353] {
                        self.del_buff_loud(i);
                    } else {
                        flags.shimmering = true;
                    }
                }
                // buff 151 `SoulDrain` (`NPC.cs:91965+` — the flag the Spirit
                // Flame's NPC half reads, `UpdateNPC_SoulDrainDebuff`).
                151 => flags.soul_drain = true,
                _ => {}
            }
        }
        flags
    }

    /// `UpdateNPC_BuffClearExpiredBuffs` (`NPC.cs:91890-91909`). The C# head
    /// returns immediately on `netMode == 1` (`:91892-91895`), so a client
    /// keeps its expired slots until the server's `54` rewrites the list;
    /// [`Self::net_mode`] carries the App role. Like the C#, the loop does
    /// not rescan after `DelBuff`: an expired buff shifted into an
    /// already-passed slot is only removed on a later tick. The per-slot
    /// `DelBuff`s are QUIET (`:91901`); the sweep's `flag` (`:91896`/`:91902`)
    /// rides `expired_send` — the ONE host `54` (`:91905-91908`) fires at the
    /// App-side drain (the sweep itself runs with no netMode).
    fn clear_expired_buffs(&mut self) {
        if self.net_mode == 1 {
            return; // NPC.cs:91892-91895
        }
        for i in 0..NPC_MAX_BUFFS {
            if self.buff_type[i] > 0 && self.buff_time[i] <= 0 {
                self.del_buff(i);
                self.expired_send = true; // NPC.cs:91902 — flag = true
            }
        }
    }

    /// `UpdateNPC_BuffApplyDOTs` (`NPC.cs:91594-91756`): build the tick's
    /// `DOTTally` from the flags in the C# branch order, fold it into
    /// `lifeRegen`/`lifeRegenCount` and drain `hp` in chunks. The
    /// `dontTakeDamage` gate (`NPC.cs:91596`) is applied by
    /// [`Self::update_buffs_tick_gated`] (the caller threads the NPC flag).
    /// `markedByEelWhip` (362, `:91661-91663`) is ported, as are the
    /// stack-counted rows (`AddStackedProjecitle`: javelined 169,
    /// tentacleSpiked 337, bloodButchered 344, daybreak 189, celled 183,
    /// `:91653-91660`, `:91665-91676`) — with an EMPTY projectile census, so
    /// each takes the C# `:127-130` one-stack fallback while the multi-stack
    /// counts await the pool being threaded in. The
    /// progression-scaled `dryadBane` row (186, `GetDryadsBaneDamagePerSecond`,
    /// `:91677-91681`, `:91776-91841`) and the `soulDrain` damage half (151,
    /// gated on `realLife == -1`, `:91682-91685`) are still NOT modelled: this
    /// signature has no world-progression input resp. no `NPC.realLife` field
    /// (186 has no ported grant at all, and 151 rides
    /// `projectile.rs:26136` — so those two deal no DoT until the inputs are
    /// threaded; `RISK:COMPILE`, W4 B2/F5).
    /// `SuperNaturalLifeRegen` (`:91686-91700`, `:91712`) likewise needs the NPC
    /// `type`/`ai[1]`/`lavaWet` (B3) to be filled, but its `lifeRegen +=` is
    /// wired. The spore-particle tail (`:91758-91773`)
    /// is visual-only.
    fn apply_dots(&mut self, flags: &NpcBuffFlags, hp: &mut i32, max_hp: i32) {
        let mut tally = DotTally::default();
        if flags.poisoned {
            tally.add_poison(12, 0, flags.accelerate_poisons); // NPC.cs:91601-91604
        }
        if flags.bleeding {
            tally.add_blood_loss(24, 4, flags.accelerate_poisons); // NPC.cs:91605-91608
        }
        if flags.hemorrhage {
            tally.add_blood_loss(200, 40, flags.accelerate_poisons); // NPC.cs:91609-91612
        }
        // The getGood exclusion of the ai[1]==8 slime (`NPC.cs:91613-91614`)
        // cannot fire without a getGood world.
        if flags.on_fire {
            tally.add_flamable(8, 0, flags); // NPC.cs:91615-91616
        }
        if flags.on_fire3 {
            tally.add_flamable(30, 5, flags); // NPC.cs:91617-91620
        }
        if flags.on_frost_burn {
            tally.add_flamable(16, 2, flags); // NPC.cs:91621-91624
        }
        if flags.on_frost_burn2 {
            tally.add_flamable(50, 10, flags); // NPC.cs:91625-91628
        }
        if flags.on_fire2 {
            tally.add_flamable(48, 10, flags); // NPC.cs:91629-91632
        }
        if flags.venom {
            tally.add_poison(60, 15, flags.accelerate_poisons); // NPC.cs:91633-91636
        }
        if flags.potent_acid {
            tally.add_poison(180, 60, flags.accelerate_poisons); // NPC.cs:91637-91640
        }
        if flags.chlorophyte_spore {
            tally.add_poison(180, 60, flags.accelerate_poisons); // NPC.cs:91641-91644
        }
        if flags.shadow_flame {
            tally.add_flamable(30, 5, flags); // NPC.cs:91645-91648
        }
        if flags.oiled
            && (flags.on_fire
                || flags.on_fire2
                || flags.on_fire3
                || flags.on_frost_burn
                || flags.on_frost_burn2
                || flags.shadow_flame)
        {
            tally.add(50, 10); // NPC.cs:91649-91652 — a plain Add: not boostable
        }
        // The `AddStackedProjecitle` rows (`NPC.cs:91653-91660`,
        // `:91665-91676`). The C# census scans `Main.projectile[]` for active
        // projectiles of the row's type pinned to this NPC (`ai[0] == 1 &&
        // ai[1] == whoAmI`, `:120-126`); this signature carries no projectile
        // pool, so every census is 0 and the C# own `:127-130` fallback —
        // "no projectile found" → one stack — is what the tally sees. The
        // multi-stack counts stay a live gap (W4 B2/F5) until the pool is
        // threaded in.
        if flags.javelined {
            tally.add_stacked_projecitle(0, 3, 1); // NPC.cs:91653-91656
        }
        if flags.tentacle_spiked {
            tally.add_stacked_projecitle(0, 3, 1); // NPC.cs:91657-91660
        }
        // NPC.cs:91661-91663: `markedByEelWhip` → `Add(100, 50)`.
        if flags.marked_by_eel_whip {
            tally.add(100, 50); // NPC.cs:91661-91663
        }
        if flags.blood_butchered {
            tally.add_stacked_projecitle(0, 4, 1); // NPC.cs:91665-91668
        }
        if flags.daybreak {
            tally.add_stacked_projecitle(0, 100, 4); // NPC.cs:91669-91672
        }
        if flags.celled {
            tally.add_stacked_projecitle(0, 20, 1); // NPC.cs:91673-91676
        }
        // `dryadBane` (186, `:91677-91681`) still needs the 14 world-progression
        // flags + `Main.hardMode`/`Main.infectedSeed` and
        // `GetAttackDamage_ForTownNPC`'s difficulty multiplier (`:91776-91841`);
        // this signature has none of them, so the row stays absent (W4 B2/F5).
        // `soulDrain` (151) is gated on `realLife == -1` (`:91682-91685`); the
        // port has no `NPC.realLife` field, so applying `Add(50, 5)` here would
        // double-drain worm segments — left out until that field exists.

        // `NPC.lifeRegen` after `UpdateNPC_BuffFlagsReset` (`NPC.cs:92153`);
        // the port has no other NPC regen source yet, so it starts at 0.
        let mut life_regen = 0i32;
        if tally.block_natural_regeneration && life_regen > 0 {
            life_regen = 0; // NPC.cs:91701-91704
        }
        let mut num = -1i32;
        let mut regen_loss = tally.life_regen_loss;
        if flags.accelerate_poisons {
            let boosted = tally.life_regen_loss_that_can_be_boosted;
            // `loss - boosted + (int)((float)boosted * 2f)` — exact for the
            // ported values (NPC.cs:91705-91710).
            regen_loss = tally.life_regen_loss - boosted + (boosted as f32 * 2.0) as i32;
        }
        life_regen -= regen_loss; // NPC.cs:91711
        life_regen += tally.super_natural_life_regen; // NPC.cs:91712
        // The rows that fill `SuperNaturalLifeRegen` (`:91686-91700`) need the
        // NPC `type`/`ai[1]` (and `lavaWet` for the 59/174 row); this signature
        // has none of them, so the tally always carries 0 there (W4 B3).
        if tally.expected_damage_per_second != 0 {
            num = tally.expected_damage_per_second; // NPC.cs:91713-91716
        }
        self.life_regen_count += life_regen; // NPC.cs:91717
        if num == -1 {
            // Default chunk: grow with the accumulated deficit
            // (NPC.cs:91718-91725).
            let default_num = self.life_regen_count / -120;
            if default_num > 1 {
                num = default_num;
            }
        }
        // The heal half (`NPC.cs:91726-91740`): +1 hp per positive 120 count.
        // The `immortal` gate (`:91729`) has no port flag.
        while self.life_regen_count >= 120 {
            self.life_regen_count -= 120;
            if *hp < max_hp {
                *hp += 1;
            }
            if *hp > max_hp {
                *hp = max_hp;
            }
        }
        if num > 0 {
            while self.life_regen_count <= -120 * num {
                self.life_regen_count += 120 * num; // NPC.cs:91743-91746
                get_hurt_by_debuff(hp, num);
                if *hp <= 0 {
                    // Deviation: the C# keeps looping while the kill half of
                    // GetHurtByDebuff (`life = 1` + StrikeNPCNoInteraction(9999),
                    // `NPC.cs:91880-91887`) finishes the job; the port stops at
                    // hp <= 0 so the existing hp<=0 collect
                    // (world_sim/npcs.rs:30) drops coins/gel exactly once.
                    // ANALYSIS "NPC DoT drain" (Phase 4).
                    break;
                }
            }
        } else {
            while self.life_regen_count <= -120 {
                self.life_regen_count += 120; // NPC.cs:91751-91755
                get_hurt_by_debuff(hp, 1);
                if *hp <= 0 {
                    break; // see the deviation note above
                }
            }
        }
    }
}

/// `NPC.GetHurtByDebuff` (`NPC.cs:91864-91888`): the DoT drain bypasses
/// `StrikeNPC` — a direct `life -= amount` with no i-frames and no knockback.
/// The `NPCDamageTracker` (source 255, `:91868`) and the combat text (`:91879`)
/// have no port systems; `realLife`/`immortal` (`:91871-91878`) have no port
/// flags. The C# kill half (`life = 1` + `StrikeNPCNoInteraction(9999)`,
/// `:91880-91887`) is replaced by letting `hp` cross 0 — the existing hp<=0
/// collect (`world_sim/npcs.rs:30`) runs the normal coin/gel kill path.
fn get_hurt_by_debuff(hp: &mut i32, amount: i32) {
    *hp -= amount; // NPC.cs:91877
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
        // NPC.cs:89949-89978 — an empty bar places at slot 0, the next add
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
        // NPC.cs:89928-89931 — buffImmune is the first guard.
        let mut b = NpcBuffs::default();
        b.buff_immune[24] = true; // OnFire
        b.add_buff(24, 100);
        assert!(occupied(&b).is_empty());
    }

    #[test]
    fn dw_3_1_same_id_only_raises_the_time() {
        // NPC.cs:89937-89947 — an existing slot with time >= the new time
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
        // NPC.cs:89949-89976 — 19 debuffs plus one positive buff: the new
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
        // NPC.cs:89960-89963 — a full debuff bar finds no non-debuff slot to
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
        // NPC.cs:91613-91648 — each fire flag adds its own AddFlamable;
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
        // 120 ticks = 6 DPS = 12/2 (NPC.cs:91717-91756).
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
        // drain at -480 with 4 damage per chunk (NPC.cs:91605-91608,
        // :91713-91748): the same regenLoss/2 DPS, bigger chunks.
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
        // NPC.cs:91718-91725 — when no ExpectedDamagePerSecond row fired, the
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
        // NPC.cs:91741-91756 — the C# loop keeps chunking (its kill half
        // resets life to 1 and StrikeNPCNoInteraction(9999) deactivates the
        // NPC); the port breaks at hp <= 0 so at most one chunk lands past the
        // boundary. Bleeding(24) + Poisoned(12) = 36/tick with
        // ExpectedDamagePerSecond 4 → 4-damage chunks at -480; 480/36 = 13.33,
        // so the first chunk lands on tick 14 (-504, overshoot -24).
        let mut b = NpcBuffs::default();
        b.add_buff(30, 1000);
        b.add_buff(20, 1000);
        let mut hp = 2;
        for _ in 0..14 {
            b.update_buffs_tick(&mut hp, 45);
        }
        assert_eq!(hp, -2, "the death chunk takes 2 hp to -2 in one step");
        // Ten further ticks accumulate -360 (count -384, above the -480
        // threshold): no second chunk in the window where the collect
        // (world_sim/npcs.rs:30) would already have removed the NPC.
        for _ in 0..10 {
            b.update_buffs_tick(&mut hp, 45);
        }
        assert_eq!(hp, -2, "no death spiral once hp <= 0");
    }

    #[test]
    fn dw_3_3_buff_time_decrements_and_expires() {
        // NPC.cs:91977-91980 (decrement) + :91890-91909 (expiry). A 3-tick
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
        // Boundary NPC.cs:91969/91977 — a time-1 buff: the decrement lands on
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
        // NPC.cs:91969-91972 — a time-0 slot is skipped by SetFlags and swept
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
        // NPC.cs:91877 — GetHurtByDebuff subtracts life directly; StrikeNPC's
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
        // NPC.cs:91880-91887 kills via life = 1 + StrikeNPCNoInteraction(9999);
        // the port lets hp cross 0 once and stops draining — the existing
        // hp<=0 collect (world_sim/npcs.rs:30) then runs the normal coin/gel
        // drop path exactly once (the dead NPC is retained out in the same
        // update_npcs pass, so it never ticks again). A zombie: 45 hp, no
        // poison immunity.
        let w = flat_world();
        let mut npc = crate::npc::Npc::spawn_zombie(&w, 20).unwrap(); // 45 hp
        npc.buffs.add_buff(20, 1000); // Poisoned: 1 damage per 10 ticks
        for _ in 0..450 {
            npc.buffs.update_buffs_tick(&mut npc.hp, npc.max_hp);
        }
        assert_eq!(
            npc.hp, 0,
            "45 hp drained in 45 chunks; not clamped to 1 like the C# kill half"
        );
        // One more tick on the dead NPC: the count sits below the chunk
        // threshold, so nothing further drains within the tick.
        npc.buffs.update_buffs_tick(&mut npc.hp, npc.max_hp);
        assert_eq!(npc.hp, 0);
        // The world_sim collect predicate (world_sim/npcs.rs:30) picks it up —
        // the same filter a melee kill satisfies, so coins/gel drop once.
        let dead: Vec<&crate::npc::Npc> = std::iter::once(&npc).filter(|n| n.hp <= 0).collect();
        assert_eq!(dead.len(), 1);
    }

    /// W4-d6 residual 9 — `NPC.cs:17838`: `buffImmune[353] =
    /// NPCID.Sets.ShimmerImmunity[type]` (`NPCID.cs:10467`). The ShimmerGun's
    /// NPC contact (`Projectile.cs:29039` AddBuff(353, 100)) rides the
    /// immune guard: King Slime (50) and the whole martian family refuse,
    /// the plain slime/zombie accept. WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_d6_the_shimmer_immunity_set_gates_buff_353() {
        // The listed ids: King Slime 50, the ForceBubble 384, the walker
        // 520, the Hungry 115 — all in the :10467 set.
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
        // The set is EXACTLY the :10467 list — the 422 gap stays false
        // (the list jumps 421 → 423) and 550 is absent (549 → 551).
        assert!(!shimmer_immune(422));
        assert!(!shimmer_immune(550));
        assert!(shimmer_immune(421) && shimmer_immune(423));
        let set_len = (0..NpcKind::CS_ID_COUNT as u16)
            .filter(|&id| shimmer_immune(id))
            .count();
        assert_eq!(set_len, 131, "the :10467 list length");
    }

    #[test]
    fn dw_3_5_immune_kind_rejects_buffs_and_derives_30_375() {
        // NPCID.cs:6386-6392 (King Slime [20, 31]) + NPC.cs:17828-17833 —
        // poison immunity pulls Bleeding (30) and Hemorrhage (375) with it.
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
        // All slime variants share type 1 (`NPCID.cs:6079-6084`).
        let blue = NpcBuffs::for_kind(NpcKind::Slime);
        assert!(blue.buff_immune[20] && blue.buff_immune[30] && blue.buff_immune[375]);
        // Null dictionary entries: fully susceptible (`NPC.cs:17826-17832`).
        let zombie = NpcBuffs::for_kind(NpcKind::Zombie);
        assert!(!zombie.buff_immune[20] && !zombie.buff_immune[69]);
        let eye = NpcBuffs::for_kind(NpcKind::DemonEye);
        let wandering = NpcBuffs::for_kind(NpcKind::WanderingEye);
        assert!(!eye.buff_immune[20] && !wandering.buff_immune[20]);
    }

    /// W4-g4 P9 — the fighter-roster immunity census fix
    /// (`NPCID.Sets.DebuffImmunitySets`, `NPCID.cs:6075+`): the old
    /// table folded whole families to `&[]` where the C# carries rows.
    /// The Confused (31) half is the fighter lane's: every kind below
    /// that is [31]-carrying REJECTS the buff-31 add, so the P3/P6
    /// confused arms never fire for it — the null-row kinds keep the
    /// flip. The [20] rows derive 30/375 (`NPC.cs:17828-17833`).
    #[test]
    fn w4_g4_the_fighter_roster_immunity_rows_match_the_csharp_sets() {
        // The Confused-immune fighters: the add is rejected outright.
        for kind in [
            NpcKind::GoblinSummoner,      // 471 [31, 153] (:8767-8771)
            NpcKind::VortexHeadcrab,      // 428 [31] (:8555-8559)
            NpcKind::NebulaFloater,       // 420 [31] (:8529-8533)
            NpcKind::BrainSuckler,        // 421 [31] (:8536-8540)
            NpcKind::StardustCellBig,     // 405 [31] (:8466-8470)
            NpcKind::StardustCellSmall,   // 406 [31] (:8473-8477)
            NpcKind::StardustJellyfishBig, // 407 [31] (:8480-8484)
            NpcKind::StardustWormHead,    // 402 [31] (:8445-8449)
            NpcKind::SolarSpearman,       // 518 [31] (:9019-9023)
            NpcKind::SolarCrawltipedeHead, // 412 [31] (:8497-8501)
            NpcKind::SolarCorite,         // 418 [20, 24, 31, 323] (:8521)
            NpcKind::PirateCaptain,       // 216 [31] (:7331-7336)
            NpcKind::DD2GoblinT1,         // 552 [31] (:9212-9216)
            NpcKind::DD2SkeletonT1,       // 566 [20, 31] (:9310-9314)
            NpcKind::DD2Betsy,            // 551 [24, 31, 323] (:9205)
            NpcKind::DD2Bartender,        // 550 [31] (:9198-9202)
            NpcKind::DD2EterniaCrystal,   // 548 [31] (:9183-9187)
            NpcKind::DD2OgreT2,           // 576 [31] (:9380-9384)
            NpcKind::DD2KoboldFlyerT2,    // 574 [31] (:9366-9370)
        ] {
            let mut b = NpcBuffs::for_kind(kind);
            assert!(b.buff_immune[31], "{kind:?} Confused-immune");
            b.add_buff(31, 600);
            assert!(b.find_buff_index(31).is_none(), "{kind:?} rejects the add");
        }
        // The null-row fighters: Confused LANDS (the P3/P6 arms fire).
        for kind in [
            NpcKind::Zombie,              // 3 null (:6086)
            NpcKind::GoblinArcher,        // 111 null (:6756)
            NpcKind::VortexRifleman,      // 425 null (:8551)
            NpcKind::VortexSoldier,       // 429 null (:8561)
            NpcKind::MartianEngineer,     // 386 null (:8355)
            NpcKind::GigaZapper,          // 389 null (:8370)
            NpcKind::RayGunner,           // 382 null (:8345)
            NpcKind::Predictor,           // 424 null (:8550)
            NpcKind::StardustSoldier,     // 411 null (:8495)
            NpcKind::SolarDrakomire,      // 415 null (:8517)
            NpcKind::PirateDeckhand,      // 212 null (:7326)
            NpcKind::Scarecrow1,          // 305 null (:7934)
            NpcKind::Yeti,                // 343 [44, 324] — no 31 (:8091)
            NpcKind::Krampus,             // 351 [44, 324] — no 31 (:8129)
        ] {
            let mut b = NpcBuffs::for_kind(kind);
            assert!(!b.buff_immune[31], "{kind:?} Confused can land");
            b.add_buff(31, 600);
            assert!(b.find_buff_index(31).is_some(), "{kind:?} takes the add");
        }
        // The [20] rows and their derived 30/375 chain.
        for kind in [
            NpcKind::Skeleton,            // 21 [20] (:6207-6212)
            NpcKind::UndeadMiner,         // 44 [20] (:6357-6362)
            NpcKind::SnowmanGangsta,      // 143 [20, 44, 324] (:6970)
            NpcKind::SnowBalla,           // 144 [20, 44, 324] (:6977)
            NpcKind::MysterySnowman,      // 145 [20, 44, 324] (:6984)
            NpcKind::DD2SkeletonT3,       // 567 [20, 31] (:9317)
        ] {
            let b = NpcBuffs::for_kind(kind);
            assert!(b.buff_immune[20], "{kind:?} Poisoned-immune");
            assert!(b.buff_immune[30] && b.buff_immune[375], "{kind:?} derived");
        }
        // The whip rows: the wheel 72 + the lane portal 549 join the
        // saucer 392 + the Dutchman 491 (`NPCID.cs:6528`/`:9194`).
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
        // NPC.cs:17838 — `buffImmune[353] = ShimmerImmunity[type]` runs
        // AFTER the debuff dictionary for EVERY kind. NPCID.cs:10467:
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
        assert!(fly.buff_immune[353], "NPCID.cs:10467 lists 677");
        fly.add_buff(353, 100);
        assert!(occupied(&fly).is_empty(), "the immune guard rejects 353");
        // Set members on the landed roster: BlazingWheel 72, ForceBubble
        // 384 (NPCID.cs:10821/:11445), the butterfly-free zombie 3 is not.
        assert!(NpcBuffs::for_kind(NpcKind::BlazingWheel).buff_immune[353]);
        assert!(NpcBuffs::for_kind(NpcKind::ForceBubble).buff_immune[353]);
        assert!(!NpcBuffs::for_kind(NpcKind::Zombie).buff_immune[353]);
        // The full-set compare ran scripted against NPCID.cs:10467
        // (131 ids, zero drift) — the range compression is exact.
    }

    /// W4-g5 RETIRE — the caster/sphere family's `DebuffImmunitySets` rows
    /// (the base's "no debuff-immunity rows" comment was wrong): 29 {31}
    /// (`NPCID.cs:6244-6250`), 45/32 {20,31} (`:6364-6368`/`:6272-6278`),
    /// 24 {24,31,323} (`:6227-6233`), 533 the 14-row set (`:9085-9095`),
    /// 25/30/33 {31} (`:6234-6240`/`:6251-6257`/`:6279-6285`); the 665
    /// ChaosBallTim clone shares the 30's {31} (`:6258-6264`) — the R4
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

    #[test]
    fn dw_3_5_accelerate_poisons_doubles_the_boostable_part() {
        // NPC.cs:91705-91710 — num2 = loss - boosted + boosted*2; AddPoison,
        // AddBloodLoss and AddFlamable all feed SupportAcceleration
        // (NPC.cs:59-149), so the fire family doubles too; Oiled's plain Add
        // (:91649-91652) does not.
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
    }

    #[test]
    fn dot_table_rows_match_the_decompile() {
        // One tick per row (NPC.cs:91601-91652). Every row accumulates exactly
        // -regenLoss into lifeRegenCount; rows with an ExpectedDamagePerSecond
        // chunk at -120·expected (NPC.cs:91713-91716), far beyond one tick, so
        // no row changes hp in a single tick.
        let rows: [(i32, i32, i32, i32); 12] = [
            // (buff id, regenLoss, expected count, expected hp delta)
            (20, 12, -12, 0),    // Poisoned — expected 0, chunks at -120
            (70, 60, -60, 0),    // Venom — expected 15
            (395, 180, -180, 0), // PotentAcid — expected 60, chunks at -7200
            (397, 180, -180, 0), // ChlorophyteSpore — expected 60
            (30, 24, -24, 0),    // Bleeding — expected 4
            (375, 200, -200, 0), // Hemorrhage — expected 40, chunks at -4800
            (24, 8, -8, 0),      // OnFire — expected 0
            (323, 30, -30, 0),   // OnFire3 — expected 5
            (44, 16, -16, 0),    // Frostburn — expected 2
            (324, 50, -50, 0),   // Frostburn2 — expected 10
            (39, 48, -48, 0),    // CursedInferno — expected 10
            (153, 30, -30, 0),   // ShadowFlame — expected 5
        ];
        for (id, loss, count, hp_delta) in rows {
            let mut b = NpcBuffs::default();
            b.add_buff(id, 10);
            let mut hp = 10_000;
            b.update_buffs_tick(&mut hp, 10_000);
            assert_eq!(b.life_regen_count, count, "buff {id} regenLoss {loss}");
            assert_eq!(hp, 10_000 + hp_delta, "buff {id}");
        }
    }

    #[test]
    fn stacked_projectile_rows_take_the_one_stack_fallback() {
        // NPC.cs:91653-91676 — the AddStackedProjecitle rows. The tally is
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
    fn oiled_alone_adds_nothing() {
        // NPC.cs:91649-91652 — Oiled needs a fire flag in the same tick.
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
        // NPC.cs:91726-91740 — the heal half of the count loop (reachable by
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
        // NPC.cs:91897-91904 — the loop does not rescan after DelBuff: the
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
        // NPC.cs:90002-90023 — unlike Player.DelBuff's full compaction, the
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
    /// (`NPC.cs:91890-91909`): the per-slot `DelBuff`s are QUIET (`:91901`),
    /// and ONE `54` fires only when at least one buff expired AND the role is
    /// the host (`:91905-91908`). The port's `clear_expired_buffs` runs inside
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
        // Client: the sweep returns before the send (`:91892-91895`).
        let mut out = Vec::new();
        expired_buff_sweep(3, 1, true, &mut out);
        assert!(out.is_empty(), "the client never sends the 54");
        // Host + no expiry: nothing (`:91905`'s flag gate).
        let mut out = Vec::new();
        expired_buff_sweep(3, 2, false, &mut out);
        assert!(out.is_empty(), "no expiry, no 54");
        // SP: nothing (the netMode == 2 gate).
        let mut out = Vec::new();
        expired_buff_sweep(3, 0, true, &mut out);
        assert!(out.is_empty(), "single-player sends nothing");
    }

    /// W4-c28: the sweep's `flag` latch (`NPC.cs:91896`/`:91902`) — the quiet
    /// `DelBuff`s set `expired_send` when a slot expired; a sweep over a live
    /// bar leaves it false. The drain takes the latch (the App-side witness
    /// `an_expired_buff_sweep_sends_one_54_from_the_host` pins the wire).
    #[test]
    fn the_sweep_latches_expired_send_only_when_a_slot_expired() {
        let mut b = NpcBuffs::default();
        b.buff_type[0] = 31;
        b.buff_time[0] = 0; // expired: type > 0, time <= 0 (`:91899`)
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
        // NPC.cs:89910-89924 — the immune table hides the buff, then the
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
        // NPC.cs:92133-92143 — the non-immune branch sets shimmering.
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
        // NPC.cs:92135-92138 — buffImmune[353] → DelBuff(i) IN the scan:
        // the shift-left skips the shifted-in slot this tick.
        let mut b = NpcBuffs::default();
        b.buff_immune[353] = true;
        b.buff_type[0] = 353;
        b.buff_time[0] = 50;
        b.buff_type[1] = 20; // Poisoned shifts into slot 0, skipped this tick
        b.buff_time[1] = 50;
        let mut hp = 100;
        let flags = b.update_buffs_tick(&mut hp, 100);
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
        // NPC.cs:93303-93313 — absent → add; present with time <= 10 →
        // refresh; present above 10 → no-op; immune → never.
        let mut b = NpcBuffs::default();
        b.try_adding_repeated_buff(353, 100, 10);
        assert_eq!(b.buff_time_of(353), 100);
        // Above the threshold: no refresh.
        b.try_adding_repeated_buff(353, 100, 10);
        assert_eq!(b.buff_time_of(353), 100);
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
        // The town arm's FindBuffIndex(353) → DelBuff (NPC.cs:91586-91590).
        let mut b = NpcBuffs::default();
        b.add_buff(20, 60);
        b.add_buff(353, 100);
        b.remove_buff(353);
        assert_eq!(b.find_buff_index(353), None);
        assert_eq!(b.find_buff_index(20), Some(0), "the tail shifted left");
        // Absent → no-op.
        b.remove_buff(353);
        assert_eq!(b.find_buff_index(20), Some(0));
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
            assert!(immune(kind, 31), "{kind:?} is Confused-immune (NPCID.cs:6075+)");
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
}
