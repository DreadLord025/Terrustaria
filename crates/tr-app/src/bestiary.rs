// MERGE canary (d43 retire): fn w4_d43_the_owl_mimic_folds_its_credit_and_takes_no_grid_slot (the Owl/OwlMimic fold is in entry_for_npc).
//! The bestiary entry catalog — the port's NPC family as the
//! `BestiaryDatabase`'s rows (`BestiaryDatabaseNPCsPopulator.cs` builds one
//! entry per NPC net id; the port has the same twelve).

use tr_core::bestiary::{KillTracker, UnlockState, WorldBestiary, get_unlock_state_by_kill_count};

use crate::npc::{NpcKind, SlimeVariant};

/// One entry: the credit id (`ContentSamples.NpcBestiaryCreditIdsByNpcNetIds`
/// — `NPCID.Search.GetName(netId)`, `ContentSamples.cs:862-873`), the net id
/// the banner chain needs and the port-side kind/variant pair that renders
/// the portrait and reads the stats.
pub struct BestiaryEntryDef {
    pub credit_id: &'static str,
    pub net_id: i32,
    pub kind: NpcKind,
    pub variant: Option<SlimeVariant>,
    /// The boss providers pass `quickUnlock: true`
    /// (`BestiaryDatabaseNPCsPopulator.cs:679`'s shape) — one kill reveals
    /// tier 4 outright; `kills_needed_for` returns 0 for them.
    pub quick_unlock: bool,
    /// `Lang.GetNPCNameValue` — the `SlimeVariant::name` table
    /// (`Lang.cs:520-533`) plus the kind names.
    pub name: &'static str,
}

/// The `BestiaryDatabase.Entries` order — the populator walks the NPC ids
/// ascending, the slime variants ride their negative net ids right after
/// BlueSlime's 1; the list stays in that (net-id) order for the grid's
/// display indexes.
pub const ENTRIES: &[BestiaryEntryDef] = &[
    BestiaryEntryDef {
        credit_id: "BlueSlime",
        net_id: crate::loot_db::BLUE_SLIME,
        kind: NpcKind::Slime,
        variant: Some(SlimeVariant::Blue),
        quick_unlock: false,
        name: "Blue Slime",
    },
    BestiaryEntryDef {
        credit_id: "GreenSlime",
        net_id: crate::loot_db::GREEN_SLIME,
        kind: NpcKind::Slime,
        variant: Some(SlimeVariant::Green),
        quick_unlock: false,
        name: "Green Slime",
    },
    BestiaryEntryDef {
        credit_id: "Pinky",
        net_id: crate::loot_db::PINKY,
        kind: NpcKind::Slime,
        variant: Some(SlimeVariant::Pinky),
        quick_unlock: false,
        name: "Pinky",
    },
    BestiaryEntryDef {
        credit_id: "BabySlime",
        net_id: crate::loot_db::BABY_SLIME,
        kind: NpcKind::Slime,
        variant: Some(SlimeVariant::Baby),
        quick_unlock: false,
        name: "Baby Slime",
    },
    BestiaryEntryDef {
        credit_id: "BlackSlime",
        net_id: crate::loot_db::BLACK_SLIME,
        kind: NpcKind::Slime,
        variant: Some(SlimeVariant::Black),
        quick_unlock: false,
        name: "Black Slime",
    },
    BestiaryEntryDef {
        credit_id: "PurpleSlime",
        net_id: crate::loot_db::PURPLE_SLIME,
        kind: NpcKind::Slime,
        variant: Some(SlimeVariant::Purple),
        quick_unlock: false,
        name: "Purple Slime",
    },
    BestiaryEntryDef {
        credit_id: "RedSlime",
        net_id: crate::loot_db::RED_SLIME,
        kind: NpcKind::Slime,
        variant: Some(SlimeVariant::Red),
        quick_unlock: false,
        name: "Red Slime",
    },
    BestiaryEntryDef {
        credit_id: "YellowSlime",
        net_id: crate::loot_db::YELLOW_SLIME,
        kind: NpcKind::Slime,
        variant: Some(SlimeVariant::Yellow),
        quick_unlock: false,
        name: "Yellow Slime",
    },
    BestiaryEntryDef {
        credit_id: "DemonEye",
        net_id: 2,
        kind: NpcKind::DemonEye,
        variant: None,
        quick_unlock: false,
        name: "Demon Eye",
    },
    BestiaryEntryDef {
        credit_id: "Zombie",
        net_id: 3,
        kind: NpcKind::Zombie,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(16)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "MotherSlime",
        net_id: 16,
        kind: NpcKind::MotherSlime,
        variant: None,
        quick_unlock: false,
        name: "Mother Slime",
    },
    BestiaryEntryDef {
        credit_id: "KingSlime",
        net_id: 50,
        kind: NpcKind::KingSlime,
        variant: None,
        quick_unlock: true,
        name: "King Slime",
    },
    BestiaryEntryDef {
        credit_id: "EyeofCthulhu",
        net_id: 4,
        kind: NpcKind::EyeOfCthulhu,
        variant: None,
        quick_unlock: true,
        name: "Eye of Cthulhu",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(52)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "DoctorBones",
        net_id: 52,
        kind: NpcKind::DoctorBones,
        variant: None,
        quick_unlock: false,
        name: "Doctor Bones",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(53)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "TheGroom",
        net_id: 53,
        kind: NpcKind::TheGroom,
        variant: None,
        quick_unlock: false,
        name: "The Groom",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(59)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "LavaSlime",
        net_id: 59,
        kind: NpcKind::LavaSlime,
        variant: None,
        quick_unlock: false,
        name: "Lava Slime",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(71)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "DungeonSlime",
        net_id: 71,
        kind: NpcKind::DungeonSlime,
        variant: None,
        quick_unlock: false,
        name: "Dungeon Slime",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(81)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "CorruptSlime",
        net_id: 81,
        kind: NpcKind::CorruptSlime,
        variant: None,
        quick_unlock: false,
        name: "Corrupt Slime",
    },
    BestiaryEntryDef {
        credit_id: "TheHungry",
        net_id: 115,
        kind: NpcKind::Hungry,
        variant: None,
        quick_unlock: false,
        name: "The Hungry",
    },
    BestiaryEntryDef {
        credit_id: "LeechHead",
        net_id: 117,
        kind: NpcKind::LeechHead,
        variant: None,
        quick_unlock: false,
        name: "Leech",
    },
    BestiaryEntryDef {
        credit_id: "ServantofCthulhu",
        net_id: 5,
        kind: NpcKind::ServantOfCthulhu,
        variant: None,
        quick_unlock: false,
        name: "Servant of Cthulhu",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(132)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "BaldZombie",
        net_id: 132,
        kind: NpcKind::BaldZombie,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    BestiaryEntryDef {
        credit_id: "WanderingEye",
        net_id: 133,
        kind: NpcKind::WanderingEye,
        variant: None,
        quick_unlock: false,
        name: "Wandering Eye",
    },
    // The town NPCs unlock by chat/proximity (`TownNPCUICollectionInfoProvider`)
    // — the quick-unlock shape stands in for it.
    BestiaryEntryDef {
        credit_id: "Guide",
        net_id: 22,
        kind: NpcKind::Guide,
        variant: None,
        quick_unlock: false,
        name: "Guide",
    },
    BestiaryEntryDef {
        credit_id: "Skeleton",
        net_id: 21,
        kind: NpcKind::Skeleton,
        variant: None,
        quick_unlock: false,
        name: "Skeleton",
    },
    BestiaryEntryDef {
        credit_id: "UndeadMiner",
        net_id: 44,
        kind: NpcKind::UndeadMiner,
        variant: None,
        quick_unlock: false,
        name: "Undead Miner",
    },
    BestiaryEntryDef {
        credit_id: "CaveBat",
        net_id: 49,
        kind: NpcKind::CaveBat,
        variant: None,
        quick_unlock: false,
        name: "Cave Bat",
    },
    BestiaryEntryDef {
        credit_id: "JungleBat",
        net_id: 51,
        kind: NpcKind::JungleBat,
        variant: None,
        quick_unlock: false,
        name: "Jungle Bat",
    },
    BestiaryEntryDef {
        credit_id: "Hellbat",
        net_id: 60,
        kind: NpcKind::Hellbat,
        variant: None,
        quick_unlock: false,
        name: "Hellbat",
    },
    BestiaryEntryDef {
        credit_id: "VoodooDemon",
        net_id: 66,
        kind: NpcKind::VoodooDemon,
        variant: None,
        quick_unlock: false,
        name: "Voodoo Demon",
    },
    BestiaryEntryDef {
        credit_id: "EaterofSouls",
        net_id: 6,
        kind: NpcKind::EaterOfSouls,
        variant: None,
        quick_unlock: false,
        name: "Eater of Souls",
    },
    BestiaryEntryDef {
        credit_id: "Hornet",
        net_id: 42,
        kind: NpcKind::Hornet,
        variant: None,
        quick_unlock: false,
        name: "Hornet",
    },
    // The Queen Bee's volley minions (S1-D-3 W-3) — the automated
    // `BestiaryEntry.Enemy(210/211)` populator
    // (`BestiaryDatabaseNPCsPopulator.cs:851-868`); the credit ids ride
    // `ContentSamples.NpcBestiaryCreditIdsByNpcNetIds` (the persistent
    // names). Both display "Bee" (`en-US NPCs.json`'s Bee/BeeSmall rows).
    BestiaryEntryDef {
        credit_id: "Bee",
        net_id: 210,
        kind: NpcKind::Bee,
        variant: None,
        quick_unlock: false,
        name: "Bee",
    },
    BestiaryEntryDef {
        credit_id: "BeeSmall",
        net_id: 211,
        kind: NpcKind::BeeSmall,
        variant: None,
        quick_unlock: false,
        name: "Bee",
    },
    BestiaryEntryDef {
        credit_id: "MeteorHead",
        net_id: 23,
        kind: NpcKind::MeteorHead,
        variant: None,
        quick_unlock: false,
        name: "Meteor Head",
    },
    BestiaryEntryDef {
        credit_id: "GoblinSorcerer",
        net_id: 29,
        kind: NpcKind::GoblinSorcerer,
        variant: None,
        quick_unlock: false,
        name: "Goblin Sorcerer",
    },
    BestiaryEntryDef {
        credit_id: "Tim",
        net_id: 45,
        kind: NpcKind::Tim,
        variant: None,
        quick_unlock: false,
        name: "Tim",
    },
    BestiaryEntryDef {
        credit_id: "DarkCaster",
        net_id: 32,
        kind: NpcKind::DarkCaster,
        variant: None,
        quick_unlock: false,
        name: "Dark Caster",
    },
    BestiaryEntryDef {
        credit_id: "FireImp",
        net_id: 24,
        kind: NpcKind::FireImp,
        variant: None,
        quick_unlock: false,
        name: "Fire Imp",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(138)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "IlluminantSlime",
        net_id: 138,
        kind: NpcKind::IlluminantSlime,
        variant: None,
        quick_unlock: false,
        name: "Illuminant Slime",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(147)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "IceSlime",
        net_id: 147,
        kind: NpcKind::IceSlime,
        variant: None,
        quick_unlock: false,
        name: "Ice Slime",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(161)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "ZombieEskimo",
        net_id: 161,
        kind: NpcKind::ZombieEskimo,
        variant: None,
        quick_unlock: false,
        name: "Frozen Zombie",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(183)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "Crimslime",
        net_id: 183,
        kind: NpcKind::Crimslime,
        variant: None,
        quick_unlock: false,
        name: "Crimslime",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(184)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "SpikedIceSlime",
        net_id: 184,
        kind: NpcKind::SpikedIceSlime,
        variant: None,
        quick_unlock: false,
        name: "Spiked Ice Slime",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(186)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "PincushionZombie",
        net_id: 186,
        kind: NpcKind::PincushionZombie,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(187)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "SlimedZombie",
        net_id: 187,
        kind: NpcKind::SlimedZombie,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(188)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "SwampZombie",
        net_id: 188,
        kind: NpcKind::SwampZombie,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(189)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "TwiggyZombie",
        net_id: 189,
        kind: NpcKind::TwiggyZombie,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(190)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "CataractEye",
        net_id: 190,
        kind: NpcKind::CataractEye,
        variant: None,
        quick_unlock: false,
        name: "Demon Eye",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(191)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "SleepyEye",
        net_id: 191,
        kind: NpcKind::SleepyEye,
        variant: None,
        quick_unlock: false,
        name: "Demon Eye",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(192)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "DialatedEye",
        net_id: 192,
        kind: NpcKind::DialatedEye,
        variant: None,
        quick_unlock: false,
        name: "Demon Eye",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(193)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "GreenEye",
        net_id: 193,
        kind: NpcKind::GreenEye,
        variant: None,
        quick_unlock: false,
        name: "Demon Eye",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(194)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "PurpleEye",
        net_id: 194,
        kind: NpcKind::PurpleEye,
        variant: None,
        quick_unlock: false,
        name: "Demon Eye",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(200)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "FemaleZombie",
        net_id: 200,
        kind: NpcKind::FemaleZombie,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(223)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "ZombieRaincoat",
        net_id: 223,
        kind: NpcKind::ZombieRaincoat,
        variant: None,
        quick_unlock: false,
        name: "Raincoat Zombie",
    },
    // S1-D-3z — the five holiday zombies (`BestiaryEntry.Enemy(319-321/
    // 331-332)`, the automated populator `BestiaryDatabaseNPCsPopulator.cs:
    // 851-868`); the names ride `Lang.GetNPCName` (en-US NPCs.json — all
    // five resolve to "Zombie").
    BestiaryEntryDef {
        credit_id: "ZombieDoctor",
        net_id: 319,
        kind: NpcKind::ZombieDoctor,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    BestiaryEntryDef {
        credit_id: "ZombieSuperman",
        net_id: 320,
        kind: NpcKind::ZombieSuperman,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    BestiaryEntryDef {
        credit_id: "ZombiePixie",
        net_id: 321,
        kind: NpcKind::ZombiePixie,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    BestiaryEntryDef {
        credit_id: "ZombieXmas",
        net_id: 331,
        kind: NpcKind::ZombieXmas,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    BestiaryEntryDef {
        credit_id: "ZombieSweater",
        net_id: 332,
        kind: NpcKind::ZombieSweater,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    // S1-D-3z (zombie fighter audit) — the blood-moon pair
    // (`BestiaryDatabaseNPCsPopulator.cs:1310`/`:1336` tag both with the
    // BloodMoon spawn condition); the names ride `Lang.GetNPCName`
    // (en-US NPCs.json — `NPCID.cs:12524-12525`'s name map).
    BestiaryEntryDef {
        credit_id: "BloodZombie",
        net_id: 489,
        kind: NpcKind::BloodZombie,
        variant: None,
        quick_unlock: false,
        name: "Blood Zombie",
    },
    BestiaryEntryDef {
        credit_id: "Drippler",
        net_id: 490,
        kind: NpcKind::Drippler,
        variant: None,
        quick_unlock: false,
        name: "Drippler",
    },
    // W4-d11 DOC-SWEEP — the BloodSquid's entry (`NPCID.cs:11915`,
    // the en-US NPCs.json name; the bestiary draw modifiers
    // `NPCID.cs:5371-5379` ride the portrait arm).
    BestiaryEntryDef {
        credit_id: "BloodSquid",
        net_id: 619,
        kind: NpcKind::BloodSquid,
        variant: None,
        quick_unlock: false,
        name: "Blood Squid",
    },
    // S1-D-3ff wave A — `BestiaryEntry.Enemy(225)` (the automated
    // populator, `BestiaryDatabaseNPCsPopulator.cs:851-868`); the
    // name rides `Lang.GetNPCName` (en-US NPCs.json).
    BestiaryEntryDef {
        credit_id: "UmbrellaSlime",
        net_id: 225,
        kind: NpcKind::UmbrellaSlime,
        variant: None,
        quick_unlock: false,
        name: "Umbrella Slime",
    },
    BestiaryEntryDef {
        credit_id: "DesertDjinn",
        net_id: 533,
        kind: NpcKind::DesertDjinn,
        variant: None,
        quick_unlock: false,
        name: "Desert Djinn",
    },
    // The spheres: the Chaos Ball entry also covers Tim's ChaosBallTim
    // clone 665 (the port folds it — identical stats and name).
    BestiaryEntryDef {
        credit_id: "ChaosBall",
        net_id: 30,
        kind: NpcKind::ChaosBall,
        variant: None,
        quick_unlock: false,
        name: "Chaos Ball",
    },
    BestiaryEntryDef {
        credit_id: "BurningSphere",
        net_id: 25,
        kind: NpcKind::BurningSphere,
        variant: None,
        quick_unlock: false,
        name: "Burning Sphere",
    },
    BestiaryEntryDef {
        credit_id: "WaterSphere",
        net_id: 33,
        kind: NpcKind::WaterSphere,
        variant: None,
        quick_unlock: false,
        name: "Water Sphere",
    },
    BestiaryEntryDef {
        credit_id: "Goldfish",
        net_id: 55,
        kind: NpcKind::Goldfish,
        variant: None,
        quick_unlock: false,
        name: "Goldfish",
    },
    BestiaryEntryDef {
        credit_id: "Piranha",
        net_id: 58,
        kind: NpcKind::Piranha,
        variant: None,
        quick_unlock: false,
        name: "Piranha",
    },
    BestiaryEntryDef {
        credit_id: "Shark",
        net_id: 65,
        kind: NpcKind::Shark,
        variant: None,
        quick_unlock: false,
        name: "Shark",
    },
    BestiaryEntryDef {
        credit_id: "DevourerHead",
        net_id: 7,
        kind: NpcKind::DevourerHead,
        variant: None,
        quick_unlock: false,
        name: "Devourer",
    },
    BestiaryEntryDef {
        credit_id: "GiantWormHead",
        net_id: 10,
        kind: NpcKind::GiantWormHead,
        variant: None,
        quick_unlock: false,
        name: "Giant Worm",
    },
    // The wyvern family (`S1-D-3` wyvern): ONE entry on the head's id 87
    // — the segments' bestiary draw modifiers carry `Hide = true`
    // (`NPCID.cs:1821-1856`) and the kills credit the head (the
    // Devourer's fold below, `entry_for_npc`). The Sky spawn-condition
    // tag rides all six ids (`BestiaryDatabaseNPCsPopulator.cs:1713-1718`);
    // the name is the localization's `"WyvernHead": "Wyvern"` row
    // (`Terraria.Localization.Content.en-US.NPCs.json`).
    BestiaryEntryDef {
        credit_id: "WyvernHead",
        net_id: 87,
        kind: NpcKind::WyvernHead,
        variant: None,
        quick_unlock: false,
        name: "Wyvern",
    },
    // The worm segments fold onto the head's entry (`entry_for_npc`'s
    // mapping): the vanilla credits the whole worm to the head's bestiary
    // id — one entry per credit.
    BestiaryEntryDef {
        credit_id: "Merchant",
        net_id: 17,
        kind: NpcKind::Merchant,
        variant: None,
        quick_unlock: false,
        name: "Merchant",
    },
    BestiaryEntryDef {
        credit_id: "Dryad",
        net_id: 20,
        kind: NpcKind::Dryad,
        variant: None,
        quick_unlock: false,
        name: "Dryad",
    },
    BestiaryEntryDef {
        credit_id: "Nurse",
        net_id: 18,
        kind: NpcKind::Nurse,
        variant: None,
        quick_unlock: false,
        name: "Nurse",
    },
    BestiaryEntryDef {
        credit_id: "ArmsDealer",
        net_id: 19,
        kind: NpcKind::ArmsDealer,
        variant: None,
        quick_unlock: false,
        name: "Arms Dealer",
    },
    BestiaryEntryDef {
        credit_id: "Demolitionist",
        net_id: 38,
        kind: NpcKind::Demolitionist,
        variant: None,
        quick_unlock: false,
        name: "Demolitionist",
    },
    BestiaryEntryDef {
        credit_id: "Painter",
        net_id: 227,
        kind: NpcKind::Painter,
        variant: None,
        quick_unlock: false,
        name: "Painter",
    },
    BestiaryEntryDef {
        credit_id: "WitchDoctor",
        net_id: 228,
        kind: NpcKind::WitchDoctor,
        variant: None,
        quick_unlock: false,
        name: "Witch Doctor",
    },
    BestiaryEntryDef {
        credit_id: "Clothier",
        net_id: 54,
        kind: NpcKind::Clothier,
        variant: None,
        quick_unlock: false,
        name: "Clothier",
    },
    BestiaryEntryDef {
        credit_id: "TravellingMerchant",
        net_id: 368,
        kind: NpcKind::TravellingMerchant,
        variant: None,
        quick_unlock: false,
        name: "Travelling Merchant",
    },
    BestiaryEntryDef {
        credit_id: "Angler",
        net_id: 369,
        kind: NpcKind::Angler,
        variant: None,
        quick_unlock: false,
        name: "Angler",
    },
    BestiaryEntryDef {
        credit_id: "Wizard",
        net_id: 108,
        kind: NpcKind::Wizard,
        variant: None,
        quick_unlock: false,
        name: "Wizard",
    },
    BestiaryEntryDef {
        credit_id: "Mechanic",
        net_id: 124,
        kind: NpcKind::Mechanic,
        variant: None,
        quick_unlock: false,
        name: "Mechanic",
    },
    BestiaryEntryDef {
        credit_id: "Stylist",
        net_id: 353,
        kind: NpcKind::Stylist,
        variant: None,
        quick_unlock: false,
        name: "Stylist",
    },
    BestiaryEntryDef {
        credit_id: "TaxCollector",
        net_id: 441,
        kind: NpcKind::TaxCollector,
        variant: None,
        quick_unlock: false,
        name: "Tax Collector",
    },
    BestiaryEntryDef {
        credit_id: "Golfer",
        net_id: 588,
        kind: NpcKind::Golfer,
        variant: None,
        quick_unlock: false,
        name: "Golfer",
    },
    BestiaryEntryDef {
        credit_id: "BestiaryGirl",
        net_id: 633,
        kind: NpcKind::Zoologist,
        variant: None,
        quick_unlock: false,
        name: "Zoologist",
    },
    BestiaryEntryDef {
        credit_id: "Princess",
        net_id: 663,
        kind: NpcKind::Princess,
        variant: None,
        quick_unlock: false,
        name: "Princess",
    },
    BestiaryEntryDef {
        credit_id: "DyeTrader",
        net_id: 207,
        kind: NpcKind::DyeTrader,
        variant: None,
        quick_unlock: false,
        name: "Dye Trader",
    },
    BestiaryEntryDef {
        credit_id: "PartyGirl",
        net_id: 208,
        kind: NpcKind::PartyGirl,
        variant: None,
        quick_unlock: false,
        name: "Party Girl",
    },
    BestiaryEntryDef {
        credit_id: "QueenBee",
        net_id: 222,
        kind: NpcKind::QueenBee,
        variant: None,
        quick_unlock: true,
        name: "Queen Bee",
    },
    BestiaryEntryDef {
        credit_id: "SkeletronHead",
        net_id: 35,
        kind: NpcKind::SkeletronHead,
        variant: None,
        quick_unlock: true,
        name: "Skeletron",
    },
    BestiaryEntryDef {
        credit_id: "WallofFlesh",
        net_id: 113,
        kind: NpcKind::WallOfFlesh,
        variant: None,
        quick_unlock: true,
        name: "Wall of Flesh",
    },
    BestiaryEntryDef {
        credit_id: "TheDestroyer",
        net_id: 134,
        kind: NpcKind::TheDestroyer,
        variant: None,
        quick_unlock: true,
        name: "The Destroyer",
    },
    BestiaryEntryDef {
        credit_id: "SkeletronPrime",
        net_id: 127,
        kind: NpcKind::SkeletronPrime,
        variant: None,
        quick_unlock: true,
        name: "Skeletron Prime",
    },
    BestiaryEntryDef {
        credit_id: "Retinazer",
        net_id: 125,
        kind: NpcKind::Retinazer,
        variant: None,
        quick_unlock: true,
        name: "Retinazer",
    },
    BestiaryEntryDef {
        credit_id: "Spazmatism",
        net_id: 126,
        kind: NpcKind::Spazmatism,
        variant: None,
        quick_unlock: true,
        name: "Spazmatism",
    },
    BestiaryEntryDef {
        credit_id: "FungiSpore",
        net_id: 261,
        kind: NpcKind::FungiSpore,
        variant: None,
        quick_unlock: false,
        name: "Fungi Spore",
    },
    BestiaryEntryDef {
        credit_id: "Plantera",
        net_id: 262,
        kind: NpcKind::Plantera,
        variant: None,
        quick_unlock: true,
        name: "Plantera",
    },
    // The Plantera minions (S1-D-3-wire-plantera-minions): each rides its
    // OWN credit (`BestiaryDatabaseNPCsPopulator.cs:965`/`:1070`/`:1269`/
    // `:1396` attach info to 261/263/264/265) - no fold onto the boss.
    // None sets `boss` (`NPC.cs:12364-12437`), so quick_unlock is false.
    BestiaryEntryDef {
        credit_id: "PlanterasHook",
        net_id: 263,
        kind: NpcKind::PlanterasHook,
        variant: None,
        quick_unlock: false,
        name: "Plantera's Hook",
    },
    BestiaryEntryDef {
        credit_id: "PlanterasTentacle",
        net_id: 264,
        kind: NpcKind::PlanterasTentacle,
        variant: None,
        quick_unlock: false,
        name: "Plantera's Tentacle",
    },
    BestiaryEntryDef {
        credit_id: "Spore",
        net_id: 265,
        kind: NpcKind::Spore,
        variant: None,
        quick_unlock: false,
        name: "Spore",
    },
    BestiaryEntryDef {
        credit_id: "BrainofCthulhu",
        net_id: 266,
        kind: NpcKind::BrainOfCthulhu,
        variant: None,
        quick_unlock: true,
        name: "Brain of Cthulhu",
    },
    BestiaryEntryDef {
        credit_id: "Creeper",
        net_id: 267,
        kind: NpcKind::Creeper,
        variant: None,
        quick_unlock: false,
        name: "Brain of Cthulhu",
    },
    // The Pumpkin Moon wave family (`S1-F-13b`): one entry per kind — the
    // C#'s credit id is the NPC's own persistent name
    // (`ContentSamples.Initialize`, `ID/ContentSamples.cs:868`:
    // `NpcBestiaryCreditIdsByNpcNetIds[i] = NPCID.Search.GetName(netID)`), so
    // the ten Scarecrows each carry a row whose display name is the shared
    // "Scarecrow" (`en-US NPCs.json:260-270`); none of the sixteen sets `boss`
    // (`NPC.cs:12929-13203`), so the quickUnlock flag is false for all
    // (`Bestiary/BestiaryEntry.cs:38-44`).
    BestiaryEntryDef {
        credit_id: "Scarecrow1",
        net_id: 305,
        kind: NpcKind::Scarecrow1,
        variant: None,
        quick_unlock: false,
        name: "Scarecrow",
    },
    BestiaryEntryDef {
        credit_id: "Scarecrow2",
        net_id: 306,
        kind: NpcKind::Scarecrow2,
        variant: None,
        quick_unlock: false,
        name: "Scarecrow",
    },
    BestiaryEntryDef {
        credit_id: "Scarecrow3",
        net_id: 307,
        kind: NpcKind::Scarecrow3,
        variant: None,
        quick_unlock: false,
        name: "Scarecrow",
    },
    BestiaryEntryDef {
        credit_id: "Scarecrow4",
        net_id: 308,
        kind: NpcKind::Scarecrow4,
        variant: None,
        quick_unlock: false,
        name: "Scarecrow",
    },
    BestiaryEntryDef {
        credit_id: "Scarecrow5",
        net_id: 309,
        kind: NpcKind::Scarecrow5,
        variant: None,
        quick_unlock: false,
        name: "Scarecrow",
    },
    BestiaryEntryDef {
        credit_id: "Scarecrow6",
        net_id: 310,
        kind: NpcKind::Scarecrow6,
        variant: None,
        quick_unlock: false,
        name: "Scarecrow",
    },
    BestiaryEntryDef {
        credit_id: "Scarecrow7",
        net_id: 311,
        kind: NpcKind::Scarecrow7,
        variant: None,
        quick_unlock: false,
        name: "Scarecrow",
    },
    BestiaryEntryDef {
        credit_id: "Scarecrow8",
        net_id: 312,
        kind: NpcKind::Scarecrow8,
        variant: None,
        quick_unlock: false,
        name: "Scarecrow",
    },
    BestiaryEntryDef {
        credit_id: "Scarecrow9",
        net_id: 313,
        kind: NpcKind::Scarecrow9,
        variant: None,
        quick_unlock: false,
        name: "Scarecrow",
    },
    BestiaryEntryDef {
        credit_id: "Scarecrow10",
        net_id: 314,
        kind: NpcKind::Scarecrow10,
        variant: None,
        quick_unlock: false,
        name: "Scarecrow",
    },
    BestiaryEntryDef {
        credit_id: "HeadlessHorseman",
        net_id: 315,
        kind: NpcKind::HeadlessHorseman,
        variant: None,
        quick_unlock: false,
        name: "Headless Horseman",
    },
    BestiaryEntryDef {
        credit_id: "MourningWood",
        net_id: 325,
        kind: NpcKind::MourningWood,
        variant: None,
        quick_unlock: false,
        name: "Mourning Wood",
    },
    BestiaryEntryDef {
        credit_id: "Splinterling",
        net_id: 326,
        kind: NpcKind::Splinterling,
        variant: None,
        quick_unlock: false,
        name: "Splinterling",
    },
    BestiaryEntryDef {
        credit_id: "Pumpking",
        net_id: 327,
        kind: NpcKind::Pumpking,
        variant: None,
        quick_unlock: false,
        name: "Pumpking",
    },
    BestiaryEntryDef {
        credit_id: "Hellhound",
        net_id: 329,
        kind: NpcKind::Hellhound,
        variant: None,
        quick_unlock: false,
        name: "Hellhound",
    },
    BestiaryEntryDef {
        credit_id: "Poltergeist",
        net_id: 330,
        kind: NpcKind::Poltergeist,
        variant: None,
        quick_unlock: false,
        name: "Poltergeist",
    },
    // The Frost Moon family, slice A (`S1-F-13c`): the first 7 wave kinds
    // (`NPC.cs:13281-13368`). The Zombie Elf trio shares the display name
    // "Zombie Elf" (the en-US `NPCName` rows), like the Scarecrow pairs.
    BestiaryEntryDef {
        credit_id: "ZombieElf",
        net_id: 338,
        kind: NpcKind::ZombieElf,
        variant: None,
        quick_unlock: false,
        name: "Zombie Elf",
    },
    BestiaryEntryDef {
        credit_id: "ZombieElfBeard",
        net_id: 339,
        kind: NpcKind::ZombieElfBeard,
        variant: None,
        quick_unlock: false,
        name: "Zombie Elf",
    },
    BestiaryEntryDef {
        credit_id: "ZombieElfGirl",
        net_id: 340,
        kind: NpcKind::ZombieElfGirl,
        variant: None,
        quick_unlock: false,
        name: "Zombie Elf",
    },
    BestiaryEntryDef {
        credit_id: "PresentMimic",
        net_id: 341,
        kind: NpcKind::PresentMimic,
        variant: None,
        quick_unlock: false,
        name: "Present Mimic",
    },
    BestiaryEntryDef {
        credit_id: "GingerbreadMan",
        net_id: 342,
        kind: NpcKind::GingerbreadMan,
        variant: None,
        quick_unlock: false,
        name: "Gingerbread Man",
    },
    BestiaryEntryDef {
        credit_id: "Yeti",
        net_id: 343,
        kind: NpcKind::Yeti,
        variant: None,
        quick_unlock: false,
        name: "Yeti",
    },
    BestiaryEntryDef {
        credit_id: "Everscream",
        net_id: 344,
        kind: NpcKind::Everscream,
        variant: None,
        quick_unlock: false,
        name: "Everscream",
    },
    // The Frost Moon wave family (`S1-F-13c` slice B): the credit ids are
    // `NPCID.Search.GetName`'s persistent names (`ContentSamples.cs:868-870`;
    // `NPCID.cs:11367-11381`) — 348/349 carry DISTINCT credits despite the
    // shared "Nutcracker" display name (`NPCs.json`'s 349 row). None of the
    // eight rides the quick-unlock provider dict
    // (`BestiaryDatabaseNPCsPopulator.cs:683-701` — 345/346 included: the
    // event bosses unlock on the normal kill ladder), and each carries the
    // FrostMoon spawn-condition tag (`:1382`/`:1521`/`:1537`/`:1671-1672`/
    // `:1709`/`:1720`/`:1733`).
    BestiaryEntryDef {
        credit_id: "IceQueen",
        net_id: 345,
        kind: NpcKind::IceQueen,
        variant: None,
        quick_unlock: false,
        name: "Ice Queen",
    },
    BestiaryEntryDef {
        credit_id: "SantaNK1",
        net_id: 346,
        kind: NpcKind::SantaNK1,
        variant: None,
        quick_unlock: false,
        name: "Santa-NK1",
    },
    BestiaryEntryDef {
        credit_id: "ElfCopter",
        net_id: 347,
        kind: NpcKind::ElfCopter,
        variant: None,
        quick_unlock: false,
        name: "Elf Copter",
    },
    BestiaryEntryDef {
        credit_id: "Nutcracker",
        net_id: 348,
        kind: NpcKind::Nutcracker,
        variant: None,
        quick_unlock: false,
        name: "Nutcracker",
    },
    BestiaryEntryDef {
        credit_id: "NutcrackerSpinning",
        net_id: 349,
        kind: NpcKind::NutcrackerSpinning,
        variant: None,
        quick_unlock: false,
        name: "Nutcracker",
    },
    BestiaryEntryDef {
        credit_id: "ElfArcher",
        net_id: 350,
        kind: NpcKind::ElfArcher,
        variant: None,
        quick_unlock: false,
        name: "Elf Archer",
    },
    BestiaryEntryDef {
        credit_id: "Krampus",
        net_id: 351,
        kind: NpcKind::Krampus,
        variant: None,
        quick_unlock: false,
        name: "Krampus",
    },
    BestiaryEntryDef {
        credit_id: "Flocko",
        net_id: 352,
        kind: NpcKind::Flocko,
        variant: None,
        quick_unlock: false,
        name: "Flocko",
    },
    BestiaryEntryDef {
        credit_id: "GoblinThief",
        net_id: 27,
        kind: NpcKind::GoblinThief,
        variant: None,
        quick_unlock: false,
        name: "Goblin Thief",
    },
    BestiaryEntryDef {
        credit_id: "GoblinWarrior",
        net_id: 28,
        kind: NpcKind::GoblinWarrior,
        variant: None,
        quick_unlock: false,
        name: "Goblin Warrior",
    },
    BestiaryEntryDef {
        credit_id: "GoblinArcher",
        net_id: 111,
        kind: NpcKind::GoblinArcher,
        variant: None,
        quick_unlock: false,
        name: "Goblin Archer",
    },
    BestiaryEntryDef {
        credit_id: "GoblinPeon",
        net_id: 26,
        kind: NpcKind::GoblinPeon,
        variant: None,
        quick_unlock: false,
        name: "Goblin Peon",
    },
    BestiaryEntryDef {
        credit_id: "GoblinSummoner",
        net_id: 471,
        kind: NpcKind::GoblinSummoner,
        variant: None,
        quick_unlock: false,
        name: "Goblin Summoner",
    },
    BestiaryEntryDef {
        credit_id: "SnowmanGangsta",
        net_id: 143,
        kind: NpcKind::SnowmanGangsta,
        variant: None,
        quick_unlock: false,
        name: "Snowman Gangsta",
    },
    BestiaryEntryDef {
        // Net 144 = `NPCID.MisterStabby` (`NPCID.cs:10965`) — the credit
        // key and name follow the C#; the kind name `SnowBalla` is the
        // port's pre-existing roster label (S1-D-3 residuals).
        credit_id: "MisterStabby",
        net_id: 144,
        kind: NpcKind::SnowBalla,
        variant: None,
        quick_unlock: false,
        name: "Mister Stabby",
    },
    BestiaryEntryDef {
        // Net 145 = `NPCID.SnowBalla` (`NPCID.cs:10967`); the kind name
        // `MysterySnowman` is the port's pre-existing roster label.
        credit_id: "SnowBalla",
        net_id: 145,
        kind: NpcKind::MysterySnowman,
        variant: None,
        quick_unlock: false,
        name: "Snow Balla",
    },
    BestiaryEntryDef {
        credit_id: "MartianOfficer",
        net_id: 383,
        kind: NpcKind::MartianOfficer,
        variant: None,
        quick_unlock: false,
        name: "Martian Officer",
    },
    BestiaryEntryDef {
        credit_id: "GrayGrunt",
        net_id: 385,
        kind: NpcKind::GrayGrunt,
        variant: None,
        quick_unlock: false,
        name: "Gray Grunt",
    },
    BestiaryEntryDef {
        credit_id: "MartianEngineer",
        net_id: 386,
        kind: NpcKind::MartianEngineer,
        variant: None,
        quick_unlock: false,
        name: "Martian Engineer",
    },
    BestiaryEntryDef {
        credit_id: "GigaZapper",
        net_id: 389,
        kind: NpcKind::GigaZapper,
        variant: None,
        quick_unlock: false,
        name: "Giga Zapper",
    },
    BestiaryEntryDef {
        credit_id: "MartianWalker",
        net_id: 520,
        kind: NpcKind::MartianWalker,
        variant: None,
        quick_unlock: false,
        name: "Martian Walker",
    },
    BestiaryEntryDef {
        credit_id: "MartianProbe",
        net_id: 399,
        kind: NpcKind::MartianProbe,
        variant: None,
        quick_unlock: false,
        name: "Martian Probe",
    },
    BestiaryEntryDef {
        credit_id: "MartianDrone",
        net_id: 388,
        kind: NpcKind::MartianDrone,
        variant: None,
        quick_unlock: false,
        name: "Martian Drone",
    },
    BestiaryEntryDef {
        credit_id: "BrainScrambler",
        net_id: 381,
        kind: NpcKind::BrainScrambler,
        variant: None,
        quick_unlock: false,
        name: "Brain Scrambler",
    },
    BestiaryEntryDef {
        credit_id: "RayGunner",
        net_id: 382,
        kind: NpcKind::RayGunner,
        variant: None,
        quick_unlock: false,
        name: "Ray Gunner",
    },
    BestiaryEntryDef {
        credit_id: "ScutlixRider",
        net_id: 390,
        kind: NpcKind::ScutlixRider,
        variant: None,
        quick_unlock: false,
        name: "Scutlix Rider",
    },
    BestiaryEntryDef {
        credit_id: "Scutlix",
        net_id: 391,
        kind: NpcKind::Scutlix,
        variant: None,
        quick_unlock: false,
        name: "Scutlix",
    },
    BestiaryEntryDef {
        credit_id: "MartianSaucer",
        net_id: 392,
        kind: NpcKind::MartianSaucer,
        variant: None,
        quick_unlock: false,
        name: "Martian Saucer",
    },
    BestiaryEntryDef {
        credit_id: "MartianSaucerTurret",
        net_id: 393,
        kind: NpcKind::MartianSaucerTurret,
        variant: None,
        quick_unlock: false,
        name: "Martian Saucer Turret",
    },
    BestiaryEntryDef {
        credit_id: "MartianSaucerCannon",
        net_id: 394,
        kind: NpcKind::MartianSaucerCannon,
        variant: None,
        quick_unlock: false,
        name: "Martian Saucer Cannon",
    },
    BestiaryEntryDef {
        credit_id: "MartianSaucerCore",
        net_id: 395,
        kind: NpcKind::MartianSaucerCore,
        variant: None,
        quick_unlock: true,
        name: "Martian Saucer Core",
    },
    // The Tesla Turret (`S1-F-13d`): the Engineer's placed turret — the
    // C#'s name row is "Tesla Turret" (`NPCID.cs:12449`'s `NameToIdMap`),
    // the draw mods Position(2,0)/Velocity 3 (`NPCID.cs:3788-3794`). The
    // Force Bubble 384 has NO entry: its draw modifiers hide it
    // (`NPCID.cs:3766-3770`'s `Hide = true`) — it folds onto the Officer's
    // credit in `entry_for_npc` (the banner fold's precedent,
    // `BannerSystem.cs:777-779`: 383/384 share banner 141).
    BestiaryEntryDef {
        credit_id: "MartianTurret",
        net_id: 387,
        kind: NpcKind::MartianTurret,
        variant: None,
        quick_unlock: false,
        name: "Tesla Turret",
    },
    BestiaryEntryDef {
        credit_id: "FlyingDutchman",
        net_id: 491,
        kind: NpcKind::FlyingDutchman,
        variant: None,
        quick_unlock: false,
        name: "Flying Dutchman",
    },
    BestiaryEntryDef {
        credit_id: "FlyingDutchmanCannon",
        net_id: 492,
        kind: NpcKind::FlyingDutchmanCannon,
        variant: None,
        quick_unlock: false,
        name: "Flying Dutchman Cannon",
    },
    BestiaryEntryDef {
        credit_id: "DD2GoblinT1",
        net_id: 552,
        kind: NpcKind::DD2GoblinT1,
        variant: None,
        quick_unlock: false,
        name: "Etherian Goblin",
    },
    BestiaryEntryDef {
        credit_id: "DD2GoblinT2",
        net_id: 553,
        kind: NpcKind::DD2GoblinT2,
        variant: None,
        quick_unlock: false,
        name: "Etherian Goblin Warrior",
    },
    BestiaryEntryDef {
        credit_id: "DD2GoblinT3",
        net_id: 554,
        kind: NpcKind::DD2GoblinT3,
        variant: None,
        quick_unlock: false,
        name: "Etherian Goblin Elite",
    },
    BestiaryEntryDef {
        credit_id: "DD2GoblinBomberT1",
        net_id: 555,
        kind: NpcKind::DD2GoblinBomberT1,
        variant: None,
        quick_unlock: false,
        name: "Etherian Goblin Bomber",
    },
    BestiaryEntryDef {
        credit_id: "DD2GoblinBomberT2",
        net_id: 556,
        kind: NpcKind::DD2GoblinBomberT2,
        variant: None,
        quick_unlock: false,
        name: "Etherian Goblin Bomber Elite",
    },
    BestiaryEntryDef {
        credit_id: "DD2GoblinBomberT3",
        net_id: 557,
        kind: NpcKind::DD2GoblinBomberT3,
        variant: None,
        quick_unlock: false,
        name: "Etherian Goblin Bomber Captain",
    },
    BestiaryEntryDef {
        credit_id: "DD2JavelinstT1",
        net_id: 561,
        kind: NpcKind::DD2JavelinT1,
        variant: None,
        quick_unlock: false,
        name: "Etherian Javelin Thrower",
    },
    BestiaryEntryDef {
        credit_id: "DD2JavelinstT2",
        net_id: 562,
        kind: NpcKind::DD2JavelinT2,
        variant: None,
        quick_unlock: false,
        name: "Etherian Javelin Thrower Elite",
    },
    BestiaryEntryDef {
        credit_id: "DD2JavelinstT3",
        net_id: 563,
        kind: NpcKind::DD2JavelinT3,
        variant: None,
        quick_unlock: false,
        name: "Etherian Javelin Thrower Captain",
    },
    BestiaryEntryDef {
        credit_id: "DD2SkeletonT1",
        net_id: 566,
        kind: NpcKind::DD2SkeletonT1,
        variant: None,
        quick_unlock: false,
        name: "Etherian Skeleton",
    },
    BestiaryEntryDef {
        credit_id: "DD2SkeletonT3",
        net_id: 567,
        kind: NpcKind::DD2SkeletonT3,
        variant: None,
        quick_unlock: false,
        name: "Etherian Skeleton Captain",
    },
    BestiaryEntryDef {
        credit_id: "DD2DarkMageT1",
        net_id: 564,
        kind: NpcKind::DD2DarkMage,
        variant: None,
        quick_unlock: false,
        name: "Dark Mage",
    },
    BestiaryEntryDef {
        credit_id: "DD2Betsy",
        net_id: 551,
        kind: NpcKind::DD2Betsy,
        variant: None,
        quick_unlock: false,
        name: "Betsy",
    },
    BestiaryEntryDef {
        credit_id: "DD2WitherBeastT2",
        net_id: 568,
        kind: NpcKind::DD2WitherBeast,
        variant: None,
        quick_unlock: false,
        name: "Wither Beast",
    },
    BestiaryEntryDef {
        credit_id: "DD2Bartender",
        net_id: 550,
        kind: NpcKind::DD2Bartender,
        variant: None,
        quick_unlock: false,
        name: "Bartender",
    },
    BestiaryEntryDef {
        credit_id: "DD2EterniaCrystal",
        net_id: 548,
        kind: NpcKind::DD2EterniaCrystal,
        variant: None,
        quick_unlock: false,
        name: "Eternia Crystal",
    },
    BestiaryEntryDef {
        credit_id: "DD2LanePortal",
        net_id: 549,
        kind: NpcKind::DD2LanePortal,
        variant: None,
        quick_unlock: false,
        name: "Etherian Portal",
    },
    // The Old One's Army's tier-2/3 families (M4-EVENT-19): the
    // lane spawn table's unported members, in net-id order.
    BestiaryEntryDef {
        credit_id: "DD2WyvernT1",
        net_id: 558,
        kind: NpcKind::DD2WyvernT1,
        variant: None,
        quick_unlock: false,
        name: "Etherian Wyvern",
    },
    BestiaryEntryDef {
        credit_id: "DD2WyvernT2",
        net_id: 559,
        kind: NpcKind::DD2WyvernT2,
        variant: None,
        quick_unlock: false,
        name: "Etherian Wyvern",
    },
    BestiaryEntryDef {
        credit_id: "DD2WyvernT3",
        net_id: 560,
        kind: NpcKind::DD2WyvernT3,
        variant: None,
        quick_unlock: false,
        name: "Etherian Wyvern",
    },
    BestiaryEntryDef {
        credit_id: "DD2DarkMageT3",
        net_id: 565,
        kind: NpcKind::DD2DarkMageT3,
        variant: None,
        quick_unlock: false,
        name: "Dark Mage",
    },
    BestiaryEntryDef {
        credit_id: "DD2WitherBeastT3",
        net_id: 569,
        kind: NpcKind::DD2WitherBeastT3,
        variant: None,
        quick_unlock: false,
        name: "Wither Beast",
    },
    BestiaryEntryDef {
        credit_id: "DD2DrakinT2",
        net_id: 570,
        kind: NpcKind::DD2DrakinT2,
        variant: None,
        quick_unlock: false,
        name: "Drakin",
    },
    BestiaryEntryDef {
        credit_id: "DD2DrakinT3",
        net_id: 571,
        kind: NpcKind::DD2DrakinT3,
        variant: None,
        quick_unlock: false,
        name: "Drakin",
    },
    BestiaryEntryDef {
        credit_id: "DD2KoboldWalkerT2",
        net_id: 572,
        kind: NpcKind::DD2KoboldWalkerT2,
        variant: None,
        quick_unlock: false,
        name: "Kobold",
    },
    BestiaryEntryDef {
        credit_id: "DD2KoboldWalkerT3",
        net_id: 573,
        kind: NpcKind::DD2KoboldWalkerT3,
        variant: None,
        quick_unlock: false,
        name: "Kobold",
    },
    BestiaryEntryDef {
        credit_id: "DD2KoboldFlyerT2",
        net_id: 574,
        kind: NpcKind::DD2KoboldFlyerT2,
        variant: None,
        quick_unlock: false,
        name: "Kobold Glider",
    },
    BestiaryEntryDef {
        credit_id: "DD2KoboldFlyerT3",
        net_id: 575,
        kind: NpcKind::DD2KoboldFlyerT3,
        variant: None,
        quick_unlock: false,
        name: "Kobold Glider",
    },
    BestiaryEntryDef {
        credit_id: "DD2OgreT2",
        net_id: 576,
        kind: NpcKind::DD2OgreT2,
        variant: None,
        quick_unlock: false,
        name: "Ogre",
    },
    BestiaryEntryDef {
        credit_id: "DD2OgreT3",
        net_id: 577,
        kind: NpcKind::DD2OgreT3,
        variant: None,
        quick_unlock: false,
        name: "Ogre",
    },
    BestiaryEntryDef {
        credit_id: "AncientCultist",
        net_id: 439,
        kind: NpcKind::AncientCultist,
        variant: None,
        quick_unlock: true,
        name: "Ancient Cultist",
    },
    BestiaryEntryDef {
        credit_id: "StardustTower",
        net_id: 493,
        kind: NpcKind::StardustTower,
        variant: None,
        quick_unlock: true,
        name: "Stardust Pillar",
    },
    BestiaryEntryDef {
        credit_id: "NebulaTower",
        net_id: 507,
        kind: NpcKind::NebulaTower,
        variant: None,
        quick_unlock: true,
        name: "Nebula Pillar",
    },
    BestiaryEntryDef {
        credit_id: "SolarTower",
        net_id: 517,
        kind: NpcKind::SolarTower,
        variant: None,
        quick_unlock: true,
        name: "Solar Pillar",
    },
    BestiaryEntryDef {
        credit_id: "VortexTower",
        net_id: 422,
        kind: NpcKind::VortexTower,
        variant: None,
        quick_unlock: true,
        name: "Vortex Pillar",
    },
    BestiaryEntryDef {
        credit_id: "StardustCellBig",
        net_id: 405,
        kind: NpcKind::StardustCellBig,
        variant: None,
        quick_unlock: false,
        name: "Big Star Cell",
    },
    BestiaryEntryDef {
        credit_id: "StardustCellSmall",
        net_id: 406,
        kind: NpcKind::StardustCellSmall,
        variant: None,
        quick_unlock: false,
        name: "Small Star Cell",
    },
    BestiaryEntryDef {
        credit_id: "StardustJellyfishBig",
        net_id: 407,
        kind: NpcKind::StardustJellyfishBig,
        variant: None,
        quick_unlock: false,
        name: "Star Jellyfish",
    },
    BestiaryEntryDef {
        credit_id: "NebulaBeast",
        net_id: 423,
        kind: NpcKind::NebulaBeast,
        variant: None,
        quick_unlock: false,
        name: "Nebula Floater",
    },
    BestiaryEntryDef {
        credit_id: "VortexRifleman",
        net_id: 425,
        kind: NpcKind::VortexRifleman,
        variant: None,
        quick_unlock: false,
        name: "Vortex Rifleman",
    },
    BestiaryEntryDef {
        credit_id: "VortexSoldier",
        net_id: 429,
        kind: NpcKind::VortexSoldier,
        variant: None,
        quick_unlock: false,
        name: "Vortex Soldier",
    },
    BestiaryEntryDef {
        credit_id: "VortexHunter",
        net_id: 426,
        kind: NpcKind::VortexHunter,
        variant: None,
        quick_unlock: false,
        name: "Vortex Hunter",
    },
    BestiaryEntryDef {
        credit_id: "VortexAlien",
        net_id: 427,
        kind: NpcKind::VortexAlien,
        variant: None,
        quick_unlock: false,
        name: "Vortex Alien",
    },
    BestiaryEntryDef {
        credit_id: "NebulaFloater",
        net_id: 420,
        kind: NpcKind::NebulaFloater,
        variant: None,
        quick_unlock: false,
        name: "Nebula Floater",
    },
    BestiaryEntryDef {
        credit_id: "BrainSuckler",
        net_id: 421,
        kind: NpcKind::BrainSuckler,
        variant: None,
        quick_unlock: false,
        name: "Brain Suckler",
    },
    BestiaryEntryDef {
        credit_id: "StardustSpiderBig",
        net_id: 409,
        kind: NpcKind::StardustSpiderBig,
        variant: None,
        quick_unlock: false,
        name: "Stardust Spider",
    },
    BestiaryEntryDef {
        credit_id: "StardustSpiderSmall",
        net_id: 410,
        kind: NpcKind::StardustSpiderSmall,
        variant: None,
        quick_unlock: false,
        name: "Baby Spider",
    },
    BestiaryEntryDef {
        credit_id: "StardustSoldier",
        net_id: 411,
        kind: NpcKind::StardustSoldier,
        variant: None,
        quick_unlock: false,
        name: "Stardust Soldier",
    },
    BestiaryEntryDef {
        credit_id: "SolarDrakomire",
        net_id: 415,
        kind: NpcKind::SolarDrakomire,
        variant: None,
        quick_unlock: false,
        name: "Drakomire",
    },
    BestiaryEntryDef {
        credit_id: "SolarDrakomireRider",
        net_id: 416,
        kind: NpcKind::SolarDrakomireRider,
        variant: None,
        quick_unlock: false,
        name: "Drakomire Rider",
    },
    BestiaryEntryDef {
        credit_id: "SolarSroller",
        net_id: 417,
        kind: NpcKind::SolarSroller,
        variant: None,
        quick_unlock: false,
        name: "Sroller",
    },
    BestiaryEntryDef {
        credit_id: "SolarCorite",
        net_id: 418,
        kind: NpcKind::SolarCorite,
        variant: None,
        quick_unlock: false,
        name: "Corite",
    },
    BestiaryEntryDef {
        credit_id: "SolarCrawltipedeHead",
        net_id: 412,
        kind: NpcKind::SolarCrawltipedeHead,
        variant: None,
        quick_unlock: false,
        name: "Crawltipede Head",
    },
    BestiaryEntryDef {
        credit_id: "SolarCrawltipedeBody",
        net_id: 413,
        kind: NpcKind::SolarCrawltipedeBody,
        variant: None,
        quick_unlock: false,
        name: "Crawltipede Body",
    },
    BestiaryEntryDef {
        credit_id: "SolarCrawltipedeTail",
        net_id: 414,
        kind: NpcKind::SolarCrawltipedeTail,
        variant: None,
        quick_unlock: false,
        name: "Crawltipede Tail",
    },
    BestiaryEntryDef {
        credit_id: "StardustWormHead",
        net_id: 402,
        kind: NpcKind::StardustWormHead,
        variant: None,
        quick_unlock: false,
        name: "Stardust Worm",
    },
    BestiaryEntryDef {
        credit_id: "SolarSpearman",
        net_id: 518,
        kind: NpcKind::SolarSpearman,
        variant: None,
        quick_unlock: false,
        name: "Solar Spearman",
    },
    BestiaryEntryDef {
        credit_id: "SolarSelenian",
        net_id: 419,
        kind: NpcKind::SolarSelenian,
        variant: None,
        quick_unlock: false,
        name: "Selenian",
    },
    BestiaryEntryDef {
        credit_id: "Predictor",
        net_id: 424,
        kind: NpcKind::Predictor,
        variant: None,
        quick_unlock: false,
        name: "Predictor",
    },
    BestiaryEntryDef {
        credit_id: "VortexHeadcrab",
        net_id: 428,
        kind: NpcKind::VortexHeadcrab,
        variant: None,
        quick_unlock: false,
        name: "Vortex Headcrab",
    },
    BestiaryEntryDef {
        credit_id: "MoonLordHead",
        net_id: 396,
        kind: NpcKind::MoonLordHead,
        variant: None,
        quick_unlock: true,
        name: "Moon Lord",
    },
    BestiaryEntryDef {
        credit_id: "MoonLordHand",
        net_id: 397,
        kind: NpcKind::MoonLordHand,
        variant: None,
        quick_unlock: true,
        name: "Moon Lord's Hand",
    },
    BestiaryEntryDef {
        credit_id: "MoonLordCore",
        net_id: 398,
        kind: NpcKind::MoonLordCore,
        variant: None,
        quick_unlock: true,
        name: "Moon Lord's Core",
    },
    BestiaryEntryDef {
        credit_id: "MoonLordFreeEye",
        net_id: 400,
        kind: NpcKind::MoonLordFreeEye,
        variant: None,
        quick_unlock: false,
        name: "True Eye of Cthulhu",
    },
    BestiaryEntryDef {
        credit_id: "MoonLordLeechBlob",
        net_id: 401,
        kind: NpcKind::MoonLordLeechBlob,
        variant: None,
        quick_unlock: false,
        name: "Moon Leech Clot",
    },
    BestiaryEntryDef {
        credit_id: "PirateDeckhand",
        net_id: 212,
        kind: NpcKind::PirateDeckhand,
        variant: None,
        quick_unlock: false,
        name: "Pirate Deckhand",
    },
    BestiaryEntryDef {
        credit_id: "PirateCaptainsMate",
        net_id: 213,
        kind: NpcKind::PirateCaptainsMate,
        variant: None,
        quick_unlock: false,
        name: "Pirate Captains Mate",
    },
    BestiaryEntryDef {
        credit_id: "PirateArcher",
        net_id: 214,
        kind: NpcKind::PirateArcher,
        variant: None,
        quick_unlock: false,
        name: "Pirate Archer",
    },
    BestiaryEntryDef {
        credit_id: "PirateCorsair",
        net_id: 215,
        kind: NpcKind::PirateCorsair,
        variant: None,
        quick_unlock: false,
        name: "Pirate Corsair",
    },
    BestiaryEntryDef {
        credit_id: "PirateCaptain",
        net_id: 216,
        kind: NpcKind::PirateCaptain,
        variant: None,
        quick_unlock: false,
        name: "Pirate Captain",
    },
    BestiaryEntryDef {
        credit_id: "Golem",
        net_id: 245,
        kind: NpcKind::Golem,
        variant: None,
        quick_unlock: true,
        name: "Golem",
    },
    // S1-D-3 W-9 fishron wiring — the boss's entry (the vanilla
    // `NPCID.Search.GetName(370)` = "DukeFishron", the boss quick-unlock
    // rule) plus the Sharkron's own entry (372 has one; the C#'s
    // `BestiaryDatabaseNPCsPopulator.cs:691` maps its UI credit onto 370,
    // the kill credit stays "Sharkron"). 371/373 are Hide=true exclusions
    // (`NPCID.cs`'s NPCBestiaryDrawOffset rows) — no entries; the port's
    // `entry_for_npc` folds them onto the boss/Sharkron rows (the Golem
    // parts' precedent) so `net_id()` resolves; their DRAW sheet id rides
    // `texture_net_id`'s own rows, not the folded net id.
    BestiaryEntryDef {
        credit_id: "DukeFishron",
        net_id: 370,
        kind: NpcKind::DukeFishron,
        variant: None,
        quick_unlock: true,
        name: "Duke Fishron",
    },
    BestiaryEntryDef {
        credit_id: "Sharkron",
        net_id: 372,
        kind: NpcKind::Sharkron,
        variant: None,
        quick_unlock: false,
        name: "Sharkron",
    },
    BestiaryEntryDef {
        credit_id: "PrimeCannon",
        net_id: 128,
        kind: NpcKind::PrimeCannon,
        variant: None,
        quick_unlock: false,
        name: "Prime Cannon",
    },
    BestiaryEntryDef {
        credit_id: "PrimeSaw",
        net_id: 129,
        kind: NpcKind::PrimeSaw,
        variant: None,
        quick_unlock: false,
        name: "Prime Saw",
    },
    BestiaryEntryDef {
        credit_id: "PrimeVice",
        net_id: 130,
        kind: NpcKind::PrimeVice,
        variant: None,
        quick_unlock: false,
        name: "Prime Vice",
    },
    BestiaryEntryDef {
        credit_id: "PrimeLaser",
        net_id: 131,
        kind: NpcKind::PrimeLaser,
        variant: None,
        quick_unlock: false,
        name: "Prime Laser",
    },
    BestiaryEntryDef {
        credit_id: "WallofFleshEye",
        net_id: 114,
        kind: NpcKind::WallOfFleshEye,
        variant: None,
        quick_unlock: false,
        name: "Wall of Flesh Eye",
    },
    BestiaryEntryDef {
        credit_id: "SkeletronHand",
        net_id: 36,
        kind: NpcKind::SkeletronHand,
        variant: None,
        quick_unlock: false,
        name: "Skeletron Hand",
    },
    BestiaryEntryDef {
        credit_id: "Deerclops",
        net_id: 668,
        kind: NpcKind::Deerclops,
        variant: None,
        quick_unlock: true,
        name: "Deerclops",
    },
    BestiaryEntryDef {
        credit_id: "GoblinTinkerer",
        net_id: 107,
        kind: NpcKind::GoblinTinkerer,
        variant: None,
        quick_unlock: false,
        name: "Goblin Tinkerer",
    },
    BestiaryEntryDef {
        credit_id: "EaterofWorldsHead",
        net_id: 13,
        kind: NpcKind::EaterOfWorldsHead,
        variant: None,
        quick_unlock: true,
        name: "Eater of Worlds",
    },
    // The small-kinds wiring wave (S1-D-3-wire-smallkinds): the BlazingWheel
    // 72 has NO bestiary entry - `NPCBestiaryDrawOffset[72].Hide` is true
    // (`NPCID.cs:1718-1722`), so `GetExclusions`
    // (`BestiaryDatabaseNPCsPopulator.cs:869-885`) drops it from the
    // automated pass (`FindEntryByNPCID(72)` at `:1180` hits the trash
    // entry). The other wired kinds register by id (`:1282`/`:1413`).
    BestiaryEntryDef {
        credit_id: "AngryNimbus",
        net_id: 250,
        kind: NpcKind::AngryNimbus,
        variant: None,
        quick_unlock: false,
        name: "Angry Nimbus",
    },
    BestiaryEntryDef {
        credit_id: "DungeonSpirit",
        net_id: 288,
        kind: NpcKind::DungeonSpirit,
        variant: None,
        quick_unlock: false,
        name: "Dungeon Spirit",
    },
    // W4-d34 kinds 1-70 coverage wave: the populator registers each by its
    // vanilla net id (`BestiaryDatabaseNPCsPopulator.cs`'s automated pass).
    BestiaryEntryDef {
        credit_id: "AngryBones",
        net_id: 31,
        kind: NpcKind::AngryBones,
        variant: None,
        quick_unlock: false,
        name: "Angry Bones",
    },
    BestiaryEntryDef {
        credit_id: "CursedSkull",
        net_id: 34,
        kind: NpcKind::CursedSkull,
        variant: None,
        quick_unlock: false,
        name: "Cursed Skull",
    },
    BestiaryEntryDef {
        credit_id: "OldMan",
        net_id: 37,
        kind: NpcKind::OldMan,
        variant: None,
        quick_unlock: false,
        name: "Old Man",
    },
    BestiaryEntryDef {
        credit_id: "ManEater",
        net_id: 43,
        kind: NpcKind::ManEater,
        variant: None,
        quick_unlock: false,
        name: "Man Eater",
    },
    // W4-d34 kinds 1-70 (phase 2): the Bone Serpent's ONE entry on the head's
    // id 39 — the body/tail Hide=true (`NPCID.cs:1527-1539`) fold onto it (the
    // Devourer precedent). The CorruptBunny + Harpy register by their ids.
    BestiaryEntryDef {
        credit_id: "BoneSerpentHead",
        net_id: 39,
        kind: NpcKind::BoneSerpentHead,
        variant: None,
        quick_unlock: false,
        name: "Bone Serpent",
    },
    BestiaryEntryDef {
        credit_id: "CorruptBunny",
        net_id: 47,
        kind: NpcKind::CorruptBunny,
        variant: None,
        quick_unlock: false,
        name: "Corrupt Bunny",
    },
    BestiaryEntryDef {
        credit_id: "Harpy",
        net_id: 48,
        kind: NpcKind::Harpy,
        variant: None,
        quick_unlock: false,
        name: "Harpy",
    },
    // W4-d34 kinds 1-70 (phase 3): the five register by their vanilla ids
    // (the populator's automated pass).
    BestiaryEntryDef {
        credit_id: "Snatcher",
        net_id: 56,
        kind: NpcKind::Snatcher,
        variant: None,
        quick_unlock: false,
        name: "Snatcher",
    },
    BestiaryEntryDef {
        credit_id: "CorruptGoldfish",
        net_id: 57,
        kind: NpcKind::CorruptGoldfish,
        variant: None,
        quick_unlock: false,
        name: "Corrupt Goldfish",
    },
    BestiaryEntryDef {
        credit_id: "Vulture",
        net_id: 61,
        kind: NpcKind::Vulture,
        variant: None,
        quick_unlock: false,
        name: "Vulture",
    },
    BestiaryEntryDef {
        credit_id: "Demon",
        net_id: 62,
        kind: NpcKind::Demon,
        variant: None,
        quick_unlock: false,
        name: "Demon",
    },
    BestiaryEntryDef {
        credit_id: "BlueJellyfish",
        net_id: 63,
        kind: NpcKind::BlueJellyfish,
        variant: None,
        quick_unlock: false,
        name: "Blue Jellyfish",
    },
    // W4-d34 kinds 1-70 (phase 4, merge-side per 367 §1): the Crab and
    // Dungeon Guardian register by their vanilla ids (the populator's
    // automated pass). The Dungeon Guardian's provider is quickUnlock
    // (`BestiaryDatabaseNPCsPopulator.cs:676`). The PinkJellyfish/Antlion/
    // SpikeBall entries dropped with their dup kinds — g8 owns 745-747.
    BestiaryEntryDef {
        credit_id: "Crab",
        net_id: 67,
        kind: NpcKind::Crab,
        variant: None,
        quick_unlock: false,
        name: "Crab",
    },
    BestiaryEntryDef {
        credit_id: "DungeonGuardian",
        net_id: 68,
        kind: NpcKind::DungeonGuardian,
        variant: None,
        // `BestiaryEntry.Enemy(68)`'s factory flag: `NPC.cs:9652-9665`
        // never sets `boss` and 68 is absent from
        // `ShouldBeCountedAsBossForBestiary` (`NPCID.cs:10481`), so the
        // entry carries no Boss row and the factory provider is
        // quickUnlock:false. The populator's `:676` override supplies the
        // quick-unlock gate (ride `bestiary_data::gate`'s 68 arm).
        quick_unlock: false,
        name: "Dungeon Guardian",
    },
    BestiaryEntryDef {
        credit_id: "Bunny",
        net_id: 46,
        kind: NpcKind::Bunny,
        variant: None,
        quick_unlock: false,
        name: "Bunny",
    },
    // W4-d38 b7 — BestiaryEntry.Enemy(333)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "SlimeRibbonWhite",
        net_id: 333,
        kind: NpcKind::SlimeRibbonWhite,
        variant: None,
        quick_unlock: false,
        name: "Slime",
    },
    // W4-d38 b7 — BestiaryEntry.Enemy(334)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "SlimeRibbonYellow",
        net_id: 334,
        kind: NpcKind::SlimeRibbonYellow,
        variant: None,
        quick_unlock: false,
        name: "Slime",
    },
    // W4-d38 b7 — BestiaryEntry.Enemy(335)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "SlimeRibbonGreen",
        net_id: 335,
        kind: NpcKind::SlimeRibbonGreen,
        variant: None,
        quick_unlock: false,
        name: "Slime",
    },
    // W4-d38 b7 — BestiaryEntry.Enemy(336)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "SlimeRibbonRed",
        net_id: 336,
        kind: NpcKind::SlimeRibbonRed,
        variant: None,
        quick_unlock: false,
        name: "Slime",
    },
    // W4-d38 b7 — BestiaryEntry.Critter(337)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "BunnyXmas",
        net_id: 337,
        kind: NpcKind::BunnyXmas,
        variant: None,
        quick_unlock: false,
        name: "Bunny",
    },
    // W4-d38 b6 — BestiaryEntry.Enemy(318)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "DemonEyeSpaceship",
        net_id: 318,
        kind: NpcKind::DemonEyeSpaceship,
        variant: None,
        quick_unlock: false,
        name: "Demon Eye",
    },
    // W4-d38 b6 — BestiaryEntry.Enemy(322)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "SkeletonTopHat",
        net_id: 322,
        kind: NpcKind::SkeletonTopHat,
        variant: None,
        quick_unlock: false,
        name: "Skeleton",
    },
    // W4-d38 b6 — BestiaryEntry.Enemy(323)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "SkeletonAstonaut",
        net_id: 323,
        kind: NpcKind::SkeletonAstonaut,
        variant: None,
        quick_unlock: false,
        name: "Skeleton",
    },
    // W4-d38 b6 — BestiaryEntry.Enemy(324)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "SkeletonAlien",
        net_id: 324,
        kind: NpcKind::SkeletonAlien,
        variant: None,
        quick_unlock: false,
        name: "Skeleton",
    },
    // W4-d38 b6 — BestiaryEntry.Enemy(328)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "PumpkingBlade",
        net_id: 328,
        kind: NpcKind::PumpkingBlade,
        variant: None,
        quick_unlock: false,
        name: "Pumpking",
    },
    // W4-d38 b5 — BestiaryEntry.Enemy(302)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "SlimeMasked",
        net_id: 302,
        kind: NpcKind::SlimeMasked,
        variant: None,
        quick_unlock: false,
        name: "Slime",
    },
    // W4-d38 b5 — BestiaryEntry.Critter(303)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "BunnySlimed",
        net_id: 303,
        kind: NpcKind::BunnySlimed,
        variant: None,
        quick_unlock: false,
        name: "Bunny",
    },
    // W4-d38 b5 — BestiaryEntry.Enemy(304)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "HoppinJack",
        net_id: 304,
        kind: NpcKind::HoppinJack,
        variant: None,
        quick_unlock: false,
        name: "Hoppin' Jack",
    },
    // W4-d38 b5 — BestiaryEntry.Enemy(316)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "Ghost",
        net_id: 316,
        kind: NpcKind::Ghost,
        variant: None,
        quick_unlock: false,
        name: "Ghost",
    },
    // W4-d38 b5 — BestiaryEntry.Enemy(317)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "DemonEyeOwl",
        net_id: 317,
        kind: NpcKind::DemonEyeOwl,
        variant: None,
        quick_unlock: false,
        name: "Demon Eye",
    },
    // W4-d38 b4 — BestiaryEntry.Critter(297)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "BirdBlue",
        net_id: 297,
        kind: NpcKind::BirdBlue,
        variant: None,
        quick_unlock: false,
        name: "Blue Jay",
    },
    // W4-d38 b4 — BestiaryEntry.Critter(298)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "BirdRed",
        net_id: 298,
        kind: NpcKind::BirdRed,
        variant: None,
        quick_unlock: false,
        name: "Cardinal",
    },
    // W4-d38 b4 — BestiaryEntry.Critter(299)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "Squirrel",
        net_id: 299,
        kind: NpcKind::Squirrel,
        variant: None,
        quick_unlock: false,
        name: "Squirrel",
    },
    // W4-d38 b4 — BestiaryEntry.Critter(300)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "Mouse",
        net_id: 300,
        kind: NpcKind::Mouse,
        variant: None,
        quick_unlock: false,
        name: "Mouse",
    },
    // W4-d38 b4 — BestiaryEntry.Enemy(301)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "Raven",
        net_id: 301,
        kind: NpcKind::Raven,
        variant: None,
        quick_unlock: false,
        name: "Raven",
    },
    // W4-d38 b3 — BestiaryEntry.Enemy(292)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "TacticalSkeleton",
        net_id: 292,
        kind: NpcKind::TacticalSkeleton,
        variant: None,
        quick_unlock: false,
        name: "Tactical Skeleton",
    },
    // W4-d38 b3 — BestiaryEntry.Enemy(293)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "SkeletonCommando",
        net_id: 293,
        kind: NpcKind::SkeletonCommando,
        variant: None,
        quick_unlock: false,
        name: "Skeleton Commando",
    },
    // W4-d38 b3 — BestiaryEntry.Enemy(294)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "AngryBonesBig",
        net_id: 294,
        kind: NpcKind::AngryBonesBig,
        variant: None,
        quick_unlock: false,
        name: "Angry Bones",
    },
    // W4-d38 b3 — BestiaryEntry.Enemy(295)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "AngryBonesBigMuscle",
        net_id: 295,
        kind: NpcKind::AngryBonesBigMuscle,
        variant: None,
        quick_unlock: false,
        name: "Angry Bones",
    },
    // W4-d38 b3 — BestiaryEntry.Enemy(296)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "AngryBonesBigHelmet",
        net_id: 296,
        kind: NpcKind::AngryBonesBigHelmet,
        variant: None,
        quick_unlock: false,
        name: "Angry Bones",
    },
    // W4-d38 b2 — BestiaryEntry.Enemy(286)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "DiabolistWhite",
        net_id: 286,
        kind: NpcKind::DiabolistWhite,
        variant: None,
        quick_unlock: false,
        name: "Diabolist",
    },
    // W4-d38 b2 — BestiaryEntry.Enemy(287)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "BoneLee",
        net_id: 287,
        kind: NpcKind::BoneLee,
        variant: None,
        quick_unlock: false,
        name: "Bone Lee",
    },
    // W4-d38 b2 — BestiaryEntry.Enemy(289)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "GiantCursedSkull",
        net_id: 289,
        kind: NpcKind::GiantCursedSkull,
        variant: None,
        quick_unlock: false,
        name: "Giant Cursed Skull",
    },
    // W4-d38 b2 — BestiaryEntry.Enemy(290)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "Paladin",
        net_id: 290,
        kind: NpcKind::Paladin,
        variant: None,
        quick_unlock: false,
        name: "Paladin",
    },
    // W4-d38 b2 — BestiaryEntry.Enemy(291)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "SkeletonSniper",
        net_id: 291,
        kind: NpcKind::SkeletonSniper,
        variant: None,
        quick_unlock: false,
        name: "Skeleton Sniper",
    },
    // W4-d38 b1 — BestiaryEntry.Enemy(281)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "RaggedCaster",
        net_id: 281,
        kind: NpcKind::RaggedCaster,
        variant: None,
        quick_unlock: false,
        name: "Ragged Caster",
    },
    // W4-d38 b1 — BestiaryEntry.Enemy(282)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "RaggedCasterOpenCoat",
        net_id: 282,
        kind: NpcKind::RaggedCasterOpenCoat,
        variant: None,
        quick_unlock: false,
        name: "Ragged Caster",
    },
    // W4-d38 b1 — BestiaryEntry.Enemy(283)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "Necromancer",
        net_id: 283,
        kind: NpcKind::Necromancer,
        variant: None,
        quick_unlock: false,
        name: "Necromancer",
    },
    // W4-d38 b1 — BestiaryEntry.Enemy(284)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "NecromancerArmored",
        net_id: 284,
        kind: NpcKind::NecromancerArmored,
        variant: None,
        quick_unlock: false,
        name: "Necromancer",
    },
    // W4-d38 b1 — BestiaryEntry.Enemy(285)
    // (the automated populator, BestiaryDatabaseNPCsPopulator.cs:851-868).
    BestiaryEntryDef {
        credit_id: "DiabolistRed",
        net_id: 285,
        kind: NpcKind::DiabolistRed,
        variant: None,
        quick_unlock: false,
        name: "Diabolist",
    },
    // The Force Bubble 384 has NO entry: `NPCBestiaryDrawOffset[384].Hide`
    // is true (`NPCID.cs:3766-3770`), so `GetExclusions`
    // (`BestiaryDatabaseNPCsPopulator.cs:869-885`) drops it from the
    // automated pass; its kill credit folds onto the Martian Officer via
    // the provider map (`:688-702`).
    // W4-d37 — the NPCID 211-280 band's own bestiary entries (the automated
    // populator registers every non-Hide, non-town id; the names ride
    // `Lang.GetNPCName`, en-US NPCs.json). The three Hide=true ids (230 the
    // goldfish walker, 236 the jungle creeper, 239 the blood crawler) fold
    // onto their visible twin's credit in `entry_for_npc`/`try_entry_for_npc`
    // (the SleepingAngler precedent) — no own row here.
    BestiaryEntryDef { credit_id: "CochinealBeetle", net_id: 217, kind: NpcKind::CochinealBeetle, variant: None, quick_unlock: false, name: "Cochineal Beetle" },
    BestiaryEntryDef { credit_id: "CyanBeetle", net_id: 218, kind: NpcKind::CyanBeetle, variant: None, quick_unlock: false, name: "Cyan Beetle" },
    BestiaryEntryDef { credit_id: "LacBeetle", net_id: 219, kind: NpcKind::LacBeetle, variant: None, quick_unlock: false, name: "Lac Beetle" },
    BestiaryEntryDef { credit_id: "SeaSnail", net_id: 220, kind: NpcKind::SeaSnail, variant: None, quick_unlock: false, name: "Sea Snail" },
    BestiaryEntryDef { credit_id: "Squid", net_id: 221, kind: NpcKind::Squid, variant: None, quick_unlock: false, name: "Squid" },
    BestiaryEntryDef { credit_id: "FlyingFish", net_id: 224, kind: NpcKind::FlyingFish, variant: None, quick_unlock: false, name: "Flying Fish" },
    BestiaryEntryDef { credit_id: "FlyingSnake", net_id: 226, kind: NpcKind::FlyingSnake, variant: None, quick_unlock: false, name: "Flying Snake" },
    BestiaryEntryDef { credit_id: "Pirate", net_id: 229, kind: NpcKind::Pirate, variant: None, quick_unlock: false, name: "Pirate" },
    BestiaryEntryDef { credit_id: "HornetFatty", net_id: 231, kind: NpcKind::HornetFatty, variant: None, quick_unlock: false, name: "Hornet" },
    BestiaryEntryDef { credit_id: "HornetHoney", net_id: 232, kind: NpcKind::HornetHoney, variant: None, quick_unlock: false, name: "Hornet" },
    BestiaryEntryDef { credit_id: "HornetLeafy", net_id: 233, kind: NpcKind::HornetLeafy, variant: None, quick_unlock: false, name: "Hornet" },
    BestiaryEntryDef { credit_id: "HornetSpikey", net_id: 234, kind: NpcKind::HornetSpikey, variant: None, quick_unlock: false, name: "Hornet" },
    BestiaryEntryDef { credit_id: "HornetStingy", net_id: 235, kind: NpcKind::HornetStingy, variant: None, quick_unlock: false, name: "Hornet" },
    BestiaryEntryDef { credit_id: "JungleCreeperWall", net_id: 237, kind: NpcKind::JungleCreeperWall, variant: None, quick_unlock: false, name: "Jungle Creeper" },
    BestiaryEntryDef { credit_id: "BlackRecluseWall", net_id: 238, kind: NpcKind::BlackRecluseWall, variant: None, quick_unlock: false, name: "Black Recluse" },
    BestiaryEntryDef { credit_id: "BloodCrawlerWall", net_id: 240, kind: NpcKind::BloodCrawlerWall, variant: None, quick_unlock: false, name: "Blood Crawler" },
    BestiaryEntryDef { credit_id: "BloodFeeder", net_id: 241, kind: NpcKind::BloodFeeder, variant: None, quick_unlock: false, name: "Blood Feeder" },
    BestiaryEntryDef { credit_id: "BloodJelly", net_id: 242, kind: NpcKind::BloodJelly, variant: None, quick_unlock: false, name: "Blood Jelly" },
    BestiaryEntryDef { credit_id: "IceGolem", net_id: 243, kind: NpcKind::IceGolem, variant: None, quick_unlock: false, name: "Ice Golem" },
    BestiaryEntryDef { credit_id: "RainbowSlime", net_id: 244, kind: NpcKind::RainbowSlime, variant: None, quick_unlock: false, name: "Rainbow Slime" },
    BestiaryEntryDef { credit_id: "Eyezor", net_id: 251, kind: NpcKind::Eyezor, variant: None, quick_unlock: false, name: "Eyezor" },
    BestiaryEntryDef { credit_id: "Parrot", net_id: 252, kind: NpcKind::Parrot, variant: None, quick_unlock: false, name: "Parrot" },
    BestiaryEntryDef { credit_id: "Reaper", net_id: 253, kind: NpcKind::Reaper, variant: None, quick_unlock: false, name: "Reaper" },
    BestiaryEntryDef { credit_id: "ZombieMushroom", net_id: 254, kind: NpcKind::ZombieMushroom, variant: None, quick_unlock: false, name: "Spore Zombie" },
    BestiaryEntryDef { credit_id: "ZombieMushroomHat", net_id: 255, kind: NpcKind::ZombieMushroomHat, variant: None, quick_unlock: false, name: "Spore Zombie" },
    BestiaryEntryDef { credit_id: "FungoFish", net_id: 256, kind: NpcKind::FungoFish, variant: None, quick_unlock: false, name: "Fungo Fish" },
    BestiaryEntryDef { credit_id: "AnomuraFungus", net_id: 257, kind: NpcKind::AnomuraFungus, variant: None, quick_unlock: false, name: "Anomura Fungus" },
    BestiaryEntryDef { credit_id: "MushiLadybug", net_id: 258, kind: NpcKind::MushiLadybug, variant: None, quick_unlock: false, name: "Mushi Ladybug" },
    BestiaryEntryDef { credit_id: "FungiBulb", net_id: 259, kind: NpcKind::FungiBulb, variant: None, quick_unlock: false, name: "Fungi Bulb" },
    BestiaryEntryDef { credit_id: "GiantFungiBulb", net_id: 260, kind: NpcKind::GiantFungiBulb, variant: None, quick_unlock: false, name: "Giant Fungi Bulb" },
    BestiaryEntryDef { credit_id: "IchorSticker", net_id: 268, kind: NpcKind::IchorSticker, variant: None, quick_unlock: false, name: "Ichor Sticker" },
    BestiaryEntryDef { credit_id: "RustyArmoredBonesAxe", net_id: 269, kind: NpcKind::RustyArmoredBonesAxe, variant: None, quick_unlock: false, name: "Rusty Armored Bones" },
    BestiaryEntryDef { credit_id: "RustyArmoredBonesFlail", net_id: 270, kind: NpcKind::RustyArmoredBonesFlail, variant: None, quick_unlock: false, name: "Rusty Armored Bones" },
    BestiaryEntryDef { credit_id: "RustyArmoredBonesSword", net_id: 271, kind: NpcKind::RustyArmoredBonesSword, variant: None, quick_unlock: false, name: "Rusty Armored Bones" },
    BestiaryEntryDef { credit_id: "RustyArmoredBonesSwordNoArmor", net_id: 272, kind: NpcKind::RustyArmoredBonesSwordNoArmor, variant: None, quick_unlock: false, name: "Rusty Armored Bones" },
    BestiaryEntryDef { credit_id: "BlueArmoredBones", net_id: 273, kind: NpcKind::BlueArmoredBones, variant: None, quick_unlock: false, name: "Blue Armored Bones" },
    BestiaryEntryDef { credit_id: "BlueArmoredBonesMace", net_id: 274, kind: NpcKind::BlueArmoredBonesMace, variant: None, quick_unlock: false, name: "Blue Armored Bones" },
    BestiaryEntryDef { credit_id: "BlueArmoredBonesNoPants", net_id: 275, kind: NpcKind::BlueArmoredBonesNoPants, variant: None, quick_unlock: false, name: "Blue Armored Bones" },
    BestiaryEntryDef { credit_id: "BlueArmoredBonesSword", net_id: 276, kind: NpcKind::BlueArmoredBonesSword, variant: None, quick_unlock: false, name: "Blue Armored Bones" },
    BestiaryEntryDef { credit_id: "HellArmoredBones", net_id: 277, kind: NpcKind::HellArmoredBones, variant: None, quick_unlock: false, name: "Hell Armored Bones" },
    BestiaryEntryDef { credit_id: "HellArmoredBonesSpikeShield", net_id: 278, kind: NpcKind::HellArmoredBonesSpikeShield, variant: None, quick_unlock: false, name: "Hell Armored Bones" },
    BestiaryEntryDef { credit_id: "HellArmoredBonesMace", net_id: 279, kind: NpcKind::HellArmoredBonesMace, variant: None, quick_unlock: false, name: "Hell Armored Bones" },
    BestiaryEntryDef { credit_id: "HellArmoredBonesSword", net_id: 280, kind: NpcKind::HellArmoredBonesSword, variant: None, quick_unlock: false, name: "Hell Armored Bones" },
    // W4-d40: the new kinds' own bestiary entries (`BestiaryDatabaseNPCsPopulator`).
    BestiaryEntryDef {
        credit_id: "BlackDragonfly",
        net_id: 595,
        kind: NpcKind::BlackDragonfly,
        variant: None,
        quick_unlock: false,
        name: "Dragonfly",
    },
    BestiaryEntryDef {
        credit_id: "BlueDragonfly",
        net_id: 596,
        kind: NpcKind::BlueDragonfly,
        variant: None,
        quick_unlock: false,
        name: "Dragonfly",
    },
    BestiaryEntryDef {
        credit_id: "GreenDragonfly",
        net_id: 597,
        kind: NpcKind::GreenDragonfly,
        variant: None,
        quick_unlock: false,
        name: "Dragonfly",
    },
    BestiaryEntryDef {
        credit_id: "OrangeDragonfly",
        net_id: 598,
        kind: NpcKind::OrangeDragonfly,
        variant: None,
        quick_unlock: false,
        name: "Dragonfly",
    },
    BestiaryEntryDef {
        credit_id: "RedDragonfly",
        net_id: 599,
        kind: NpcKind::RedDragonfly,
        variant: None,
        quick_unlock: false,
        name: "Dragonfly",
    },
    // The Yellow 600 is Hide=true too (`NPCID.cs:538-543`) — its credit
    // folds onto 599; the Gold 601 keeps its OWN visible card
    // ("Gold Dragonfly", `NPCs.json:639` — no Hide row, no
    // `ContentSamples` fold, the GoldLadyBug precedent).
    BestiaryEntryDef {
        credit_id: "YellowDragonfly",
        net_id: 600,
        kind: NpcKind::YellowDragonfly,
        variant: None,
        quick_unlock: false,
        name: "Dragonfly",
    },
    BestiaryEntryDef {
        credit_id: "GoldDragonfly",
        net_id: 601,
        kind: NpcKind::GoldDragonfly,
        variant: None,
        quick_unlock: false,
        name: "Gold Dragonfly",
    },
    // The fairy critters + the windy balloon (W4-d33 wiring): all four
    // are VISIBLE cards — the `NPCID.cs:5148-5169` fairy draw modifiers
    // only shift Position/Direction (no Hide), the balloon's
    // `:5232-5239` row sets a CustomTexturePath + Scale 0.8 (no Hide);
    // no `ContentSamples` credit fold. The names ride
    // `Lang.GetNPCName` (en-US NPCs.json: "Pink Fairy" / "Green Fairy"
    // / "Blue Fairy" / "Windy Balloon"). d42 batch-2/3's rows,
    // constants-copy (keep-one d37c-E3).
    BestiaryEntryDef {
        credit_id: "FairyCritterPink",
        net_id: 583,
        kind: NpcKind::FairyCritterPink,
        variant: None,
        quick_unlock: false,
        name: "Pink Fairy",
    },
    BestiaryEntryDef {
        credit_id: "FairyCritterGreen",
        net_id: 584,
        kind: NpcKind::FairyCritterGreen,
        variant: None,
        quick_unlock: false,
        name: "Green Fairy",
    },
    BestiaryEntryDef {
        credit_id: "FairyCritterBlue",
        net_id: 585,
        kind: NpcKind::FairyCritterBlue,
        variant: None,
        quick_unlock: false,
        name: "Blue Fairy",
    },
    BestiaryEntryDef {
        credit_id: "WindyBalloon",
        net_id: 594,
        kind: NpcKind::WindyBalloon,
        variant: None,
        quick_unlock: false,
        name: "Windy Balloon",
    },
    BestiaryEntryDef {
        credit_id: "CultistTablet",
        net_id: 437,
        kind: NpcKind::CultistTablet,
        variant: None,
        quick_unlock: false,
        name: "Mysterious Tablet",
    },
    BestiaryEntryDef {
        credit_id: "CultistDevote",
        net_id: 438,
        kind: NpcKind::CultistDevote,
        variant: None,
        quick_unlock: false,
        name: "Lunatic Devotee",
    },
    BestiaryEntryDef {
        credit_id: "CultistBossClone",
        net_id: 440,
        kind: NpcKind::CultistBossClone,
        variant: None,
        quick_unlock: false,
        name: "Lunatic Cultist",
    },
    // W4-d40: the new kinds' own bestiary entries (`BestiaryDatabaseNPCsPopulator`).
    // The snail wall-crawler family + its shimmer target (W4-c9): the
    // populator registers all four (`BestiaryDatabaseNPCsPopulator.cs`'s
    // `AddEmptyEntries_CrittersAndEnemies_Automated` — the
    // `CountsAsACritter` set — plus the `FindEntryByNPCID(359)`/`(677)`
    // cavern-spawn info rows).
    BestiaryEntryDef {
        credit_id: "Snail",
        net_id: 359,
        kind: NpcKind::Snail,
        variant: None,
        quick_unlock: false,
        name: "Snail",
    },
    BestiaryEntryDef {
        credit_id: "GlowingSnail",
        net_id: 360,
        kind: NpcKind::GlowingSnail,
        variant: None,
        quick_unlock: false,
        name: "Glowing Snail",
    },
    BestiaryEntryDef {
        credit_id: "MagmaSnail",
        net_id: 655,
        kind: NpcKind::MagmaSnail,
        variant: None,
        quick_unlock: false,
        name: "Magma Snail",
    },
    // E8 merge: the Shimmerfly 677 entry is c7's above (the dup drop).
    // The gold critters (W4-c9): the populator registers each
    // (`BestiaryDatabaseNPCsPopulator.cs`'s
    // `AddEmptyEntries_CrittersAndEnemies_Automated` — the
    // `CountsAsACritter` set). The names ride the lang table
    // (`lang_tables.rs`'s 442/446/447 rows).
    // E8 merge: the GoldBird/GoldGrasshopper/GoldMouse/GoldBunny entries
    // are d40's above (the dup drops); the GoldButterfly 444 entry is d40's
    // own (it stays).
    BestiaryEntryDef {
        credit_id: "GoldButterfly",
        net_id: 444,
        kind: NpcKind::GoldButterfly,
        variant: None,
        quick_unlock: false,
        name: "Gold Butterfly",
    },
    // E8 merge: the GoldFrog 445 + the stray GoldGrasshopper 446 dups
    // dropped (d40's entries above own them).
    // W4-d40: the new kinds' own bestiary entries (`BestiaryDatabaseNPCsPopulator`).
    BestiaryEntryDef {
        credit_id: "GoldMouse",
        net_id: 447,
        kind: NpcKind::GoldMouse,
        variant: None,
        quick_unlock: false,
        name: "Gold Mouse",
    },
    // W4-c8 — the crawling-critter family's own entries (the populator
    // registers them all; `NPCID.Search.GetName` credits, the en-US
    // NPCs.json display names). The digger 375 is Hide=true
    // (`NPCID.cs:3714-3718`) — its entry exists (the ForceBubble
    // precedent) but `entry_for_npc` folds it onto the TruffleWorm.
    // W4-c10 — the waterfowl family's own entries (the populator
    // registers all eight: `FindEntryByNPCID(362/363/364/365/602/603/
    // 608/609).Info`, `BestiaryDatabaseNPCsPopulator.cs:1191-1266`;
    // `NPCID.Search.GetName` credits). The display names ride the
    // localization rows: Duck2/DuckWhite/DuckWhite2 all read "Duck",
    // Seagull2 "Seagull", Grebe2 "Grebe"
    // (`Terraria.Localization.Content.en-US.NPCs.json`).
    BestiaryEntryDef {
        credit_id: "Duck",
        net_id: 362,
        kind: NpcKind::Duck,
        variant: None,
        quick_unlock: false,
        name: "Duck",
    },
    BestiaryEntryDef {
        credit_id: "Duck2",
        net_id: 363,
        kind: NpcKind::Duck2,
        variant: None,
        quick_unlock: false,
        name: "Duck",
    },
    BestiaryEntryDef {
        credit_id: "DuckWhite",
        net_id: 364,
        kind: NpcKind::DuckWhite,
        variant: None,
        quick_unlock: false,
        name: "Duck",
    },
    BestiaryEntryDef {
        credit_id: "DuckWhite2",
        net_id: 365,
        kind: NpcKind::DuckWhite2,
        variant: None,
        quick_unlock: false,
        name: "Duck",
    },
    // W4-c10 roster tail — the twelve critters' own entries (the
    // populator registers all twelve: `FindEntryByNPCID(357/442-448/
    // 484-487).Info`, `BestiaryDatabaseNPCsPopulator.cs:890-1886`;
    // `NPCID.Search.GetName` credits). The display names ride the
    // en-US NPCs.json rows ("Gold Bird" … "Enchanted Nightcrawler").
    BestiaryEntryDef {
        credit_id: "Worm",
        net_id: 357,
        kind: NpcKind::Worm,
        variant: None,
        quick_unlock: false,
        name: "Worm",
    },
    BestiaryEntryDef {
        credit_id: "TruffleWorm",
        net_id: 374,
        kind: NpcKind::TruffleWorm,
        variant: None,
        quick_unlock: false,
        name: "Truffle Worm",
    },
    BestiaryEntryDef {
        credit_id: "TruffleWormDigger",
        net_id: 375,
        kind: NpcKind::TruffleWormDigger,
        variant: None,
        quick_unlock: false,
        name: "Truffle Worm",
    },
    // E8 merge: the GoldWorm 448 entry is d40's above (the dup drop).
    // W4-d40: the new kinds' own bestiary entries (`BestiaryDatabaseNPCsPopulator`).
    BestiaryEntryDef {
        credit_id: "SkeletonMerchant",
        net_id: 453,
        kind: NpcKind::SkeletonMerchant,
        variant: None,
        quick_unlock: false,
        name: "Skeleton Merchant",
    },
    BestiaryEntryDef {
        credit_id: "CultistDragonHead",
        net_id: 454,
        kind: NpcKind::CultistDragonHead,
        variant: None,
        quick_unlock: false,
        name: "Phantasm Dragon",
    },
    // W4-d40: the new kinds' own bestiary entries (`BestiaryDatabaseNPCsPopulator`).
    BestiaryEntryDef {
        credit_id: "Butcher",
        net_id: 460,
        kind: NpcKind::Butcher,
        variant: None,
        quick_unlock: false,
        name: "Butcher",
    },
    BestiaryEntryDef {
        credit_id: "CreatureFromTheDeep",
        net_id: 461,
        kind: NpcKind::CreatureFromTheDeep,
        variant: None,
        quick_unlock: false,
        name: "Creature from the Deep",
    },
    // W4-d40: the new kinds' own bestiary entries (`BestiaryDatabaseNPCsPopulator`).
    BestiaryEntryDef {
        credit_id: "Fritz",
        net_id: 462,
        kind: NpcKind::Fritz,
        variant: None,
        quick_unlock: false,
        name: "Fritz",
    },
    BestiaryEntryDef {
        credit_id: "Nailhead",
        net_id: 463,
        kind: NpcKind::Nailhead,
        variant: None,
        quick_unlock: false,
        name: "Nailhead",
    },
    BestiaryEntryDef {
        credit_id: "CrimsonBunny",
        net_id: 464,
        kind: NpcKind::CrimsonBunny,
        variant: None,
        quick_unlock: false,
        name: "Vicious Bunny",
    },
    // (merge-side drop, d37 tables: the CrimsonGoldfish 465 entry belongs to
    // c4's kept impl - its "Vicious Goldfish" row lands at the small-lanes
    // splice; d40's dup port dropped here.)
    BestiaryEntryDef {
        credit_id: "Psycho",
        net_id: 466,
        kind: NpcKind::Psycho,
        variant: None,
        quick_unlock: false,
        name: "Psycho",
    },
    // W4-d40: the new kinds' own bestiary entries (`BestiaryDatabaseNPCsPopulator`).
    BestiaryEntryDef {
        credit_id: "DeadlySphere",
        net_id: 467,
        kind: NpcKind::DeadlySphere,
        variant: None,
        quick_unlock: false,
        name: "Deadly Sphere",
    },
    BestiaryEntryDef {
        credit_id: "DrManFly",
        net_id: 468,
        kind: NpcKind::DrManFly,
        variant: None,
        quick_unlock: false,
        name: "Dr. Man Fly",
    },
    BestiaryEntryDef {
        credit_id: "ThePossessed",
        net_id: 469,
        kind: NpcKind::ThePossessed,
        variant: None,
        quick_unlock: false,
        name: "The Possessed",
    },
    BestiaryEntryDef {
        credit_id: "CrimsonPenguin",
        net_id: 470,
        kind: NpcKind::CrimsonPenguin,
        variant: None,
        quick_unlock: false,
        name: "Vicious Penguin",
    },
    BestiaryEntryDef {
        credit_id: "ShadowFlameApparition",
        net_id: 472,
        kind: NpcKind::ShadowFlameApparition,
        variant: None,
        quick_unlock: false,
        name: "Shadowflame Apparition",
    },
    // W4-d40: the new kinds' own bestiary entries (`BestiaryDatabaseNPCsPopulator`).
    BestiaryEntryDef {
        credit_id: "BigMimicCorruption",
        net_id: 473,
        kind: NpcKind::BigMimicCorruption,
        variant: None,
        quick_unlock: false,
        name: "Corrupt Mimic",
    },
    BestiaryEntryDef {
        credit_id: "BigMimicCrimson",
        net_id: 474,
        kind: NpcKind::BigMimicCrimson,
        variant: None,
        quick_unlock: false,
        name: "Crimson Mimic",
    },
    // W4-d40: the new kinds' own bestiary entries (`BestiaryDatabaseNPCsPopulator`).
    BestiaryEntryDef {
        credit_id: "Lavafly",
        net_id: 654,
        kind: NpcKind::Lavafly,
        variant: None,
        quick_unlock: false,
        name: "Lavafly",
    },
    // The snail wall-crawler family + its shimmer target (W4-c9): the
    // populator registers all four (`BestiaryDatabaseNPCsPopulator.cs`'s
    // `AddEmptyEntries_CrittersAndEnemies_Automated` — the
    // `CountsAsACritter` set — plus the `FindEntryByNPCID(359)`/`(677)`
    // cavern-spawn info rows).
    BestiaryEntryDef {
        credit_id: "BigMimicHallow",
        net_id: 475,
        kind: NpcKind::BigMimicHallow,
        variant: None,
        quick_unlock: false,
        name: "Hallowed Mimic",
    },
    BestiaryEntryDef {
        credit_id: "BigMimicJungle",
        net_id: 476,
        kind: NpcKind::BigMimicJungle,
        variant: None,
        quick_unlock: false,
        name: "Jungle Mimic",
    },
    BestiaryEntryDef {
        credit_id: "Mothron",
        net_id: 477,
        kind: NpcKind::Mothron,
        variant: None,
        quick_unlock: false,
        name: "Mothron",
    },
    // W4-d40 seal: the MothronEgg 478 is `Hide = true`
    // (`NPCID.cs:4405-4410`) so the populator's exclusion set skips it —
    // but `kind_from_net_id` still needs a row to resolve (the g8
    // VampireBat 158 precedent, its "still needs a row to resolve"
    // comment + own row; the g61 research/273 §3 478-resolution-gap fix
    // PUBLISHED FOR d40). The credit fold stays (`entry_for_npc`'s
    // `MothronEgg => Mothron` arm — the vanilla kills credit Mothron);
    // this row only makes the net id resolve, so a saved/remote egg
    // instantiates the egg, not the moth.
    BestiaryEntryDef {
        credit_id: "MothronEgg",
        net_id: 478,
        kind: NpcKind::MothronEgg,
        variant: None,
        quick_unlock: false,
        name: "Mothron Egg",
    },
    BestiaryEntryDef {
        credit_id: "MothronSpawn",
        net_id: 479,
        kind: NpcKind::MothronSpawn,
        variant: None,
        quick_unlock: false,
        name: "Baby Mothron",
    },
    BestiaryEntryDef {
        credit_id: "Medusa",
        net_id: 480,
        kind: NpcKind::Medusa,
        variant: None,
        quick_unlock: false,
        name: "Medusa",
    },
    BestiaryEntryDef {
        credit_id: "GreekSkeleton",
        net_id: 481,
        kind: NpcKind::GreekSkeleton,
        variant: None,
        quick_unlock: false,
        name: "Hoplite",
    },
    BestiaryEntryDef {
        credit_id: "GraniteGolem",
        net_id: 482,
        kind: NpcKind::GraniteGolem,
        variant: None,
        quick_unlock: false,
        name: "Granite Golem",
    },
    // W4-d40: the new kinds' own bestiary entries (`BestiaryDatabaseNPCsPopulator`).
    // W4-c8 — the crawling-critter family's own entries (the populator
    // registers them all; `NPCID.Search.GetName` credits, the en-US
    // NPCs.json display names). The digger 375 is Hide=true
    // (`NPCID.cs:3714-3718`) — its entry exists (the ForceBubble
    // precedent) but `entry_for_npc` folds it onto the TruffleWorm.
    // W4-c10 — the waterfowl family's own entries (the populator
    // registers all eight: `FindEntryByNPCID(362/363/364/365/602/603/
    // 608/609).Info`, `BestiaryDatabaseNPCsPopulator.cs:1191-1266`;
    // `NPCID.Search.GetName` credits). The display names ride the
    // localization rows: Duck2/DuckWhite/DuckWhite2 all read "Duck",
    // Seagull2 "Seagull", Grebe2 "Grebe"
    // (`Terraria.Localization.Content.en-US.NPCs.json`).
    BestiaryEntryDef {
        credit_id: "GraniteFlyer",
        net_id: 483,
        kind: NpcKind::GraniteFlyer,
        variant: None,
        quick_unlock: false,
        name: "Granite Elemental",
    },
    // W4-c10 merge: the gold entries RESTORED (the c8/c9 merges dropped
    // them thinking d40 owned them - but d40's were the same entries
    // already in main; the c10 insert re-lands the canonical rows).
    BestiaryEntryDef {
        credit_id: "GoldBird",
        net_id: 442,
        kind: NpcKind::GoldBird,
        variant: None,
        quick_unlock: false,
        name: "Gold Bird",
    },
    BestiaryEntryDef {
        credit_id: "GoldBunny",
        net_id: 443,
        kind: NpcKind::GoldBunny,
        variant: None,
        quick_unlock: false,
        name: "Gold Bunny",
    },
    BestiaryEntryDef {
        credit_id: "GoldFrog",
        net_id: 445,
        kind: NpcKind::GoldFrog,
        variant: None,
        quick_unlock: false,
        name: "Gold Frog",
    },
    BestiaryEntryDef {
        credit_id: "GoldGrasshopper",
        net_id: 446,
        kind: NpcKind::GoldGrasshopper,
        variant: None,
        quick_unlock: false,
        name: "Gold Grasshopper",
    },
    BestiaryEntryDef {
        credit_id: "GoldWorm",
        net_id: 448,
        kind: NpcKind::GoldWorm,
        variant: None,
        quick_unlock: false,
        name: "Gold Worm",
    },
    BestiaryEntryDef {
        credit_id: "EnchantedNightcrawler",
        net_id: 484,
        kind: NpcKind::EnchantedNightcrawler,
        variant: None,
        quick_unlock: false,
        name: "Enchanted Nightcrawler",
    },
    BestiaryEntryDef {
        credit_id: "Grubby",
        net_id: 485,
        kind: NpcKind::Grubby,
        variant: None,
        quick_unlock: false,
        name: "Grubby",
    },
    BestiaryEntryDef {
        credit_id: "Sluggy",
        net_id: 486,
        kind: NpcKind::Sluggy,
        variant: None,
        quick_unlock: false,
        name: "Sluggy",
    },
    BestiaryEntryDef {
        credit_id: "Buggy",
        net_id: 487,
        kind: NpcKind::Buggy,
        variant: None,
        quick_unlock: false,
        name: "Buggy",
    },
    // W4-d42 - the NPCID 578-582 roster's own credits (the
    // Hide=true kinds fold in `entry_for_npc` - the SleepingGolfer row).
    BestiaryEntryDef {
        credit_id: "DD2LightningBugT3",
        net_id: 578,
        kind: NpcKind::DD2LightningBug,
        variant: None,
        quick_unlock: false,
        name: "Etherian Lightning Bug",
    },
    BestiaryEntryDef {
        credit_id: "WalkingAntlion",
        net_id: 580,
        kind: NpcKind::WalkingAntlion,
        variant: None,
        quick_unlock: false,
        name: "Antlion Charger",
    },
    BestiaryEntryDef {
        credit_id: "LarvaeAntlion",
        net_id: 582,
        kind: NpcKind::LarvaeAntlion,
        variant: None,
        quick_unlock: false,
        name: "Antlion Larva",
    },
    // W4-d42 - the NPCID 583-587 roster's own credits (the
    // Hide=true kinds fold in `entry_for_npc` - the SleepingGolfer row).
    BestiaryEntryDef {
        credit_id: "ZombieMerman",
        net_id: 586,
        kind: NpcKind::ZombieMerman,
        variant: None,
        quick_unlock: false,
        name: "Zombie Merman",
    },
    // W4-d42 - the NPCID 590-594 roster's own credits (the
    // Hide=true kinds fold in `entry_for_npc` - the SleepingGolfer row).
    BestiaryEntryDef {
        credit_id: "TorchZombie",
        net_id: 590,
        kind: NpcKind::TorchZombie,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    // W4-c4 merge (148 item 5): the GoldGoldfishWalker's interim OWN
    // entry RETIRED - its vanilla credit folds onto the GoldGoldfish
    // (592, `ContentSamples.cs:1049`) now that c4's 592 entry landed;
    // both resolvers carry the fold arm below.
    // W4-c4 (the style-44 swimmers): the four kinds' own entries - the
    // W4-c4 (the style-44 swimmers): the four kinds' own entries — the
    // populator attaches info to all four
    // (`BestiaryDatabaseNPCsPopulator.cs:1133`/`:1523`/`:629`/`:1164`).
    // The display names ride `en-US NPCs.json` (581 is "Antlion
    // Swarmer", 509 "Giant Antlion Swarmer", 587 "Wandering Eye Fish" —
    // NOT the credit-id spellings).
    // E8 merge: the FlyingFish 224 entry is d37's row above (dup drop).
    BestiaryEntryDef {
        credit_id: "GiantFlyingAntlion",
        net_id: 509,
        kind: NpcKind::GiantFlyingAntlion,
        variant: None,
        quick_unlock: false,
        name: "Giant Antlion Swarmer",
    },
    BestiaryEntryDef {
        credit_id: "FlyingAntlion",
        net_id: 581,
        kind: NpcKind::FlyingAntlion,
        variant: None,
        quick_unlock: false,
        name: "Antlion Swarmer",
    },
    BestiaryEntryDef {
        credit_id: "EyeballFlyingFish",
        net_id: 587,
        kind: NpcKind::EyeballFlyingFish,
        variant: None,
        quick_unlock: false,
        name: "Wandering Eye Fish",
    },
    // W4-c4 (the style-16 swimmers): the nine kinds' own entries — the
    // populator attaches info to all of them
    // (`BestiaryDatabaseNPCsPopulator.cs:1088`/`:1095`/`:1119`/`:1105`/
    // `:1107`/`:1108`/`:1298`/`:2025`/`:1607`). The display names ride
    // `en-US NPCs.json` (465 is "Vicious Goldfish" — NOT the credit-id
    // spelling "CrimsonGoldfish"). The GoldGoldfish 592 keeps its OWN
    // entry (its kill credit is "GoldGoldfish"); only the UI provider
    // folds it onto the Goldfish 55 (`:706`'s GoldCritterUICollectionInfoProvider).
    // E8 merge: the CorruptGoldfish 57 entry is d34's row above.
    BestiaryEntryDef {
        credit_id: "Arapaima",
        net_id: 157,
        kind: NpcKind::Arapaima,
        variant: None,
        quick_unlock: false,
        name: "Arapaima",
    },
    // E8 merge: the BloodFeeder 241 entry is d37's row above.
    BestiaryEntryDef {
        credit_id: "CrimsonGoldfish",
        net_id: 465,
        kind: NpcKind::CrimsonGoldfish,
        variant: None,
        quick_unlock: false,
        name: "Vicious Goldfish",
    },
    BestiaryEntryDef {
        credit_id: "GoldGoldfish",
        net_id: 592,
        kind: NpcKind::GoldGoldfish,
        variant: None,
        quick_unlock: false,
        name: "Gold Goldfish",
    },
    // W4-d42 - the NPCID 595-599 roster's own credits (the
    // Hide=true kinds fold in `entry_for_npc` - the SleepingGolfer row).
    // W4-d42 - the NPCID 600-604 roster's own credits (the
    // Hide=true kinds fold in `entry_for_npc` - the SleepingGolfer row).
    BestiaryEntryDef {
        credit_id: "Seagull",
        net_id: 602,
        kind: NpcKind::Seagull,
        variant: None,
        quick_unlock: false,
        name: "Seagull",
    },
    // W4-d42 - the NPCID 605-609 roster's own credits (the
    // Hide=true kinds fold in `entry_for_npc` - the SleepingGolfer row).
    BestiaryEntryDef {
        credit_id: "Grebe",
        net_id: 608,
        kind: NpcKind::Grebe,
        variant: None,
        quick_unlock: false,
        name: "Grebe",
    },
    // W4-d42 - the NPCID 610-614 roster's own credits (the
    // Hide=true kinds fold in `entry_for_npc` - the SleepingGolfer row).
    BestiaryEntryDef {
        credit_id: "Rat",
        net_id: 610,
        kind: NpcKind::Rat,
        variant: None,
        quick_unlock: false,
        name: "Rat",
    },
    BestiaryEntryDef {
        credit_id: "Owl",
        net_id: 611,
        kind: NpcKind::Owl,
        variant: None,
        quick_unlock: false,
        name: "Owl",
    },
    BestiaryEntryDef {
        credit_id: "WaterStrider",
        net_id: 612,
        kind: NpcKind::WaterStrider,
        variant: None,
        quick_unlock: false,
        name: "Water Strider",
    },
    BestiaryEntryDef {
        credit_id: "GoldWaterStrider",
        net_id: 613,
        kind: NpcKind::GoldWaterStrider,
        variant: None,
        quick_unlock: false,
        name: "Gold Water Strider",
    },
    BestiaryEntryDef {
        credit_id: "ExplosiveBunny",
        net_id: 614,
        kind: NpcKind::ExplosiveBunny,
        variant: None,
        quick_unlock: false,
        name: "Explosive Bunny",
    },
    // W4-d42 - the NPCID 615-619 roster's own credits (the
    // Hide=true kinds fold in `entry_for_npc` - the SleepingGolfer row).
    BestiaryEntryDef {
        credit_id: "Turtle",
        net_id: 616,
        kind: NpcKind::Turtle,
        variant: None,
        quick_unlock: false,
        name: "Turtle",
    },
    BestiaryEntryDef {
        credit_id: "TurtleJungle",
        net_id: 617,
        kind: NpcKind::TurtleJungle,
        variant: None,
        quick_unlock: false,
        name: "Jungle Turtle",
    },
    BestiaryEntryDef {
        credit_id: "BloodNautilus",
        net_id: 618,
        kind: NpcKind::BloodNautilus,
        variant: None,
        quick_unlock: false,
        name: "Dreadnautilus",
    },
    // W4-d42 - the NPCID 620-624 roster's own credits (the
    // Hide=true kinds fold in `entry_for_npc` - the SleepingGolfer row).
    BestiaryEntryDef {
        credit_id: "GoblinShark",
        net_id: 620,
        kind: NpcKind::GoblinShark,
        variant: None,
        quick_unlock: false,
        name: "Hemogoblin Shark",
    },
    BestiaryEntryDef {
        credit_id: "BloodEelHead",
        net_id: 621,
        kind: NpcKind::BloodEelHead,
        variant: None,
        quick_unlock: false,
        name: "Blood Eel",
    },
    BestiaryEntryDef {
        credit_id: "Gnome",
        net_id: 624,
        kind: NpcKind::Gnome,
        variant: None,
        quick_unlock: false,
        name: "Gnome",
    },
    // W4-d42 - the NPCID 625-629 roster's own credits (the
    // Hide=true kinds fold in `entry_for_npc` - the SleepingGolfer row).
    BestiaryEntryDef {
        credit_id: "SeaTurtle",
        net_id: 625,
        kind: NpcKind::SeaTurtle,
        variant: None,
        quick_unlock: false,
        name: "Sea Turtle",
    },
    BestiaryEntryDef {
        credit_id: "Seahorse",
        net_id: 626,
        kind: NpcKind::Seahorse,
        variant: None,
        quick_unlock: false,
        name: "Seahorse",
    },
    BestiaryEntryDef {
        credit_id: "GoldSeahorse",
        net_id: 627,
        kind: NpcKind::GoldSeahorse,
        variant: None,
        quick_unlock: false,
        name: "Gold Seahorse",
    },
    BestiaryEntryDef {
        credit_id: "Dandelion",
        net_id: 628,
        kind: NpcKind::Dandelion,
        variant: None,
        quick_unlock: false,
        name: "Angry Dandelion",
    },
    BestiaryEntryDef {
        credit_id: "IceMimic",
        net_id: 629,
        kind: NpcKind::IceMimic,
        variant: None,
        quick_unlock: false,
        name: "Ice Mimic",
    },
    // W4-d42 - the NPCID 630-630 roster's own credits (the
    // Hide=true kinds fold in `entry_for_npc` - the SleepingGolfer row).
    BestiaryEntryDef {
        credit_id: "BloodMummy",
        net_id: 630,
        kind: NpcKind::BloodMummy,
        variant: None,
        quick_unlock: false,
        name: "Blood Mummy",
    },
    // W4-d35: the 33 data-wave kinds' entries (73..140), id order.
    // The Hide kinds (96/97/99/100/112) have NO own row - their
    // credit folds onto the head (try_entry_for_npc/entry_for_npc).
    BestiaryEntryDef {
        credit_id: "GoblinScout",
        net_id: 73,
        kind: NpcKind::GoblinScout,
        variant: None,
        quick_unlock: false,
        name: "Goblin Scout",
    },
    BestiaryEntryDef {
        credit_id: "Bird",
        net_id: 74,
        kind: NpcKind::Bird,
        variant: None,
        quick_unlock: false,
        name: "Bird",
    },
    BestiaryEntryDef {
        credit_id: "Pixie",
        net_id: 75,
        kind: NpcKind::Pixie,
        variant: None,
        quick_unlock: false,
        name: "Pixie",
    },
    BestiaryEntryDef {
        credit_id: "ArmoredSkeleton",
        net_id: 77,
        kind: NpcKind::ArmoredSkeleton,
        variant: None,
        quick_unlock: false,
        name: "Armored Skeleton",
    },
    BestiaryEntryDef {
        credit_id: "Mummy",
        net_id: 78,
        kind: NpcKind::Mummy,
        variant: None,
        quick_unlock: false,
        name: "Mummy",
    },
    BestiaryEntryDef {
        credit_id: "DarkMummy",
        net_id: 79,
        kind: NpcKind::DarkMummy,
        variant: None,
        quick_unlock: false,
        name: "Dark Mummy",
    },
    BestiaryEntryDef {
        credit_id: "LightMummy",
        net_id: 80,
        kind: NpcKind::LightMummy,
        variant: None,
        quick_unlock: false,
        name: "Light Mummy",
    },
    BestiaryEntryDef {
        credit_id: "Wraith",
        net_id: 82,
        kind: NpcKind::Wraith,
        variant: None,
        quick_unlock: false,
        name: "Wraith",
    },
    BestiaryEntryDef {
        credit_id: "CursedHammer",
        net_id: 83,
        kind: NpcKind::CursedHammer,
        variant: None,
        quick_unlock: false,
        name: "Cursed Hammer",
    },
    BestiaryEntryDef {
        credit_id: "EnchantedSword",
        net_id: 84,
        kind: NpcKind::EnchantedSword,
        variant: None,
        quick_unlock: false,
        name: "Enchanted Sword",
    },
    BestiaryEntryDef {
        credit_id: "Mimic",
        net_id: 85,
        kind: NpcKind::Mimic,
        variant: None,
        quick_unlock: false,
        name: "Mimic",
    },
    BestiaryEntryDef {
        credit_id: "Unicorn",
        net_id: 86,
        kind: NpcKind::Unicorn,
        variant: None,
        quick_unlock: false,
        name: "Unicorn",
    },
    BestiaryEntryDef {
        credit_id: "GiantBat",
        net_id: 93,
        kind: NpcKind::GiantBat,
        variant: None,
        quick_unlock: false,
        name: "Giant Bat",
    },
    BestiaryEntryDef {
        credit_id: "Corruptor",
        net_id: 94,
        kind: NpcKind::Corruptor,
        variant: None,
        quick_unlock: false,
        name: "Corruptor",
    },
    // The gold critters (W4-c9): the populator registers each
    // (`BestiaryDatabaseNPCsPopulator.cs`'s
    // `AddEmptyEntries_CrittersAndEnemies_Automated` — the
    // `CountsAsACritter` set). The names ride the lang table
    // (`lang_tables.rs`'s 442/446/447 rows).
    BestiaryEntryDef {
        credit_id: "DiggerHead",
        net_id: 95,
        kind: NpcKind::DiggerHead,
        variant: None,
        quick_unlock: false,
        name: "Digger",
    },
    BestiaryEntryDef {
        credit_id: "SeekerHead",
        net_id: 98,
        kind: NpcKind::SeekerHead,
        variant: None,
        quick_unlock: false,
        name: "World Feeder",
    },
    BestiaryEntryDef {
        credit_id: "Clinger",
        net_id: 101,
        kind: NpcKind::Clinger,
        variant: None,
        quick_unlock: false,
        name: "Clinger",
    },
    BestiaryEntryDef {
        credit_id: "AnglerFish",
        net_id: 102,
        kind: NpcKind::AnglerFish,
        variant: None,
        quick_unlock: false,
        name: "Angler Fish",
    },
    BestiaryEntryDef {
        credit_id: "GreenJellyfish",
        net_id: 103,
        kind: NpcKind::GreenJellyfish,
        variant: None,
        quick_unlock: false,
        name: "Green Jellyfish",
    },
    BestiaryEntryDef {
        credit_id: "Werewolf",
        net_id: 104,
        kind: NpcKind::Werewolf,
        variant: None,
        quick_unlock: false,
        name: "Werewolf",
    },
    BestiaryEntryDef {
        credit_id: "Clown",
        net_id: 109,
        kind: NpcKind::Clown,
        variant: None,
        quick_unlock: false,
        name: "Clown",
    },
    BestiaryEntryDef {
        credit_id: "SkeletonArcher",
        net_id: 110,
        kind: NpcKind::SkeletonArcher,
        variant: None,
        quick_unlock: false,
        name: "Skeleton Archer",
    },
    BestiaryEntryDef {
        credit_id: "TheHungryII",
        net_id: 116,
        kind: NpcKind::TheHungryII,
        variant: None,
        quick_unlock: false,
        name: "The Hungry",
    },
    BestiaryEntryDef {
        credit_id: "ChaosElemental",
        net_id: 120,
        kind: NpcKind::ChaosElemental,
        variant: None,
        quick_unlock: false,
        name: "Chaos Elemental",
    },
    BestiaryEntryDef {
        credit_id: "Slimer",
        net_id: 121,
        kind: NpcKind::Slimer,
        variant: None,
        quick_unlock: false,
        name: "Slimer",
    },
    BestiaryEntryDef {
        credit_id: "Gastropod",
        net_id: 122,
        kind: NpcKind::Gastropod,
        variant: None,
        quick_unlock: false,
        name: "Gastropod",
    },
    BestiaryEntryDef {
        credit_id: "IlluminantBat",
        net_id: 137,
        kind: NpcKind::IlluminantBat,
        variant: None,
        quick_unlock: false,
        name: "Illuminant Bat",
    },
    BestiaryEntryDef {
        credit_id: "PossessedArmor",
        net_id: 140,
        kind: NpcKind::PossessedArmor,
        variant: None,
        quick_unlock: false,
        name: "Possessed Armor",
    },
    // W4-c3 (the style-10 family): the WaterBoltMimic's own entry
    // (`BestiaryDatabaseNPCsPopulator.cs:1561` - the automated enemy
    // registration `:851-868`, not in the Hide exclusions; the credit id
    // is the vanilla `NPCID.Search.GetName` row, `NPCID.cs:12065`). The
    // CursedSkull 34 / GiantCursedSkull 289 defs dropped per the d37 E8
    // tables - d34/d38's rows above own them.
    BestiaryEntryDef {
        credit_id: "WaterBoltMimic",
        net_id: 694,
        kind: NpcKind::WaterBoltMimic,
        variant: None,
        quick_unlock: false,
        name: "Water Bolt Mimic",
    },
    BestiaryEntryDef {
        credit_id: "Pupfish",
        net_id: 607,
        kind: NpcKind::Pupfish,
        variant: None,
        quick_unlock: false,
        name: "Pupfish",
    },
    BestiaryEntryDef {
        credit_id: "Dolphin",
        net_id: 615,
        kind: NpcKind::Dolphin,
        variant: None,
        quick_unlock: false,
        name: "Dolphin",
    },
    // E8 merge: the Pufferfish 688 / Orca 692 entries drop with the
    // kinds (d43 rows them later - research/148's TRIGGERED conditional).
    // W4-c7 — the firefly family's own entries (the populator registers
    // all four; `NPCID.Search.GetName` credits).
    BestiaryEntryDef {
        credit_id: "Firefly",
        net_id: 355,
        kind: NpcKind::Firefly,
        variant: None,
        quick_unlock: false,
        name: "Firefly",
    },
    BestiaryEntryDef {
        credit_id: "LightningBug",
        net_id: 358,
        kind: NpcKind::LightningBug,
        variant: None,
        quick_unlock: false,
        name: "Lightning Bug",
    },
    // `NPCID.EmpressButterfly` (661, `NPCID.cs:11999`) IS the Prismatic
    // Lacewing (`NPC.cs:17351-17366`). The automated pass registers it as
    // a CRITTER (`CountsAsACritter`: 5 HP / 0 damage, `NPC.cs:6887-6897`;
    // `BestiaryDatabaseNPCsPopulator.cs:851-868`), and `FillNpcRarities`
    // overrides the 4-star formula row to 3 (`ContentSamples.cs:1153`).
    // Credit `NPCID.Search.GetName(661)` = "EmpressButterfly"
    // (`ContentSamples.cs:862-873`; no remap). The row's kind is the
    // d125 machine kind (the shared `kind_from_net_id(661)` resolution,
    // `npc/data.rs:11274`); the butterfly twin folds onto it.
    BestiaryEntryDef {
        credit_id: "EmpressButterfly",
        net_id: 661,
        kind: NpcKind::PrismaticLacewing,
        variant: None,
        quick_unlock: false,
        name: "Prismatic Lacewing",
    },
    // `NPCID.ShimmerSlime` (676, `NPCID.cs:12029`): the automated Enemy
    // pass (`BestiaryDatabaseNPCsPopulator.cs:851-868`; the 676 draw
    // offset is not Hide) reads the default credit "ShimmerSlime"
    // (`ContentSamples.cs:862-873`), `FillNpcRarities` pins it at 5
    // (`ContentSamples.cs:1180`), and the name is "Shimmer Slime"
    // (en-US NPCs.json:713).
    BestiaryEntryDef {
        credit_id: "ShimmerSlime",
        net_id: 676,
        kind: NpcKind::ShimmerSlime,
        variant: None,
        quick_unlock: false,
        name: "Shimmer Slime",
    },
    BestiaryEntryDef {
        credit_id: "Shimmerfly",
        net_id: 677,
        kind: NpcKind::Shimmerfly,
        variant: None,
        quick_unlock: false,
        name: "Shimmerfly",
    },
    BestiaryEntryDef {
        credit_id: "Maggot",
        net_id: 606,
        kind: NpcKind::Maggot,
        variant: None,
        quick_unlock: false,
        name: "Maggot",
    },
    // The man-eater family (W4-d23, aiStyle 13): the six wired kinds' own
    // entries — the populator registers all six by id (the normal-enemy
    // kill ladder, no quick-unlock).
    BestiaryEntryDef {
        credit_id: "AngryTrapper",
        net_id: 175,
        kind: NpcKind::AngryTrapper,
        variant: None,
        quick_unlock: false,
        name: "Angry Trapper",
    },
    // The aiStyle-9 spit/flare family (W4-d23): the three wired kinds' own
    // entries — the populator registers all three by id (112/666 the
    // Corruption spit, 516 the Solar Pillar flare; the normal-enemy kill
    // ladder, no quick-unlock).
    BestiaryEntryDef {
        credit_id: "VileSpit",
        net_id: 112,
        kind: NpcKind::VileSpit,
        variant: None,
        quick_unlock: false,
        name: "Vile Spit",
    },
    BestiaryEntryDef {
        credit_id: "VileSpitEaterOfWorlds",
        net_id: 666,
        kind: NpcKind::VileSpitEoW,
        variant: None,
        quick_unlock: false,
        name: "Vile Spit",
    },
    BestiaryEntryDef {
        credit_id: "SolarFlare",
        net_id: 516,
        kind: NpcKind::SolarFlare,
        variant: None,
        quick_unlock: false,
        name: "Solar Flare",
    },
    // The aiStyle-14 flyer family (W4-d23): the 13 wired kinds' own
    // entries — the populator attaches info to every id (48
    // `BestiaryDatabaseNPCsPopulator.cs:1653`, 62 `:1548`, 93 `:1129`,
    // 121 `:1271`, 137 `:1130`, 150 `:1352`, 151 `:1353`, 152 `:1317`,
    // 156 `:1673`, 158 `:1356`, 159 `:1465`, 226 `:1553`, 634 `:1950`);
    // 660's UI provider credits 657 (`:694`'s quick-unlock map) but its
    // entry + draw sheet ride its own id (the Sharkron precedent).
    BestiaryEntryDef {
        credit_id: "IceBat",
        net_id: 150,
        kind: NpcKind::IceBat,
        variant: None,
        quick_unlock: false,
        name: "Ice Bat",
    },
    BestiaryEntryDef {
        credit_id: "LavaBat",
        net_id: 151,
        kind: NpcKind::Lavabat,
        variant: None,
        quick_unlock: false,
        name: "Lava Bat",
    },
    BestiaryEntryDef {
        credit_id: "GiantFlyingFox",
        net_id: 152,
        kind: NpcKind::GiantFlyingFox,
        variant: None,
        quick_unlock: false,
        name: "Giant Flying Fox",
    },
    BestiaryEntryDef {
        credit_id: "RedDevil",
        net_id: 156,
        kind: NpcKind::RedDevil,
        variant: None,
        quick_unlock: false,
        name: "Red Devil",
    },
    BestiaryEntryDef {
        credit_id: "VampireBat",
        net_id: 158,
        kind: NpcKind::VampireBat,
        variant: None,
        quick_unlock: false,
        name: "Vampire Bat",
    },
    // The VampireBat's Transform(159) target (`NPC.cs:23353`) — aiStyle 3
    // (the fighter walker), NOT a style-14 member; it lands here because
    // the transform pair is one unit (the bat flees the surface by day,
    // the vampire walks it by night — `:58843-58851` transforms back).
    BestiaryEntryDef {
        credit_id: "Vampire",
        net_id: 159,
        kind: NpcKind::Vampire,
        variant: None,
        quick_unlock: false,
        name: "Vampire",
    },
    BestiaryEntryDef {
        credit_id: "SporeBat",
        net_id: 634,
        kind: NpcKind::SporeBat,
        variant: None,
        quick_unlock: false,
        name: "Spore Bat",
    },
    BestiaryEntryDef {
        credit_id: "QueenSlimeMinionPurple",
        net_id: 660,
        kind: NpcKind::QueenSlimeMinionPurple,
        variant: None,
        quick_unlock: false,
        name: "Queen Slime Minion",
    },
    // W4-f18 first-20 port — batch 1's five critters. The credit ids are
    // the vanilla `NPCID` names (`BestiaryDatabaseNPCsPopulator.cs`'s
    // `ContentSamples.NpcBestiaryCreditIdsByNpcNetIds` rows); the display
    // names ride `en-US.NPCs.json`'s NPCName rows.
    BestiaryEntryDef {
        credit_id: "Butterfly",
        net_id: 356,
        kind: NpcKind::Butterfly,
        variant: None,
        quick_unlock: false,
        name: "Butterfly",
    },
    // W4-f18 batch 2 — the GlowingSnail, the Frog and the two walker
    // ducks. The Duck2 363 is Hide=true (`NPCID.cs:3617-3622`) — it folds
    // onto the Duck 362's entry (no row of its own, the DetonatingBubble
    // precedent); the credit ids ride the vanilla NPCID names.
    BestiaryEntryDef {
        credit_id: "Frog",
        net_id: 361,
        kind: NpcKind::Frog,
        variant: None,
        quick_unlock: false,
        name: "Frog",
    },
    BestiaryEntryDef {
        credit_id: "ScorpionBlack",
        net_id: 366,
        kind: NpcKind::ScorpionBlack,
        variant: None,
        quick_unlock: false,
        name: "Scorpion",
    },
    BestiaryEntryDef {
        credit_id: "Scorpion",
        net_id: 367,
        kind: NpcKind::Scorpion,
        variant: None,
        quick_unlock: false,
        name: "Scorpion",
    },
    // W4-f18 batch 4 — the Grasshopper, the ChatteringTeethBomb, the
    // CultistArcherBlue and the ArmedZombie. The CultistArcherWhite 380
    // (Hide=true, `NPCID.cs:3734-3739`) folds onto the CultistArcherBlue
    // 379 — no row of its own (the DetonatingBubble precedent).
    BestiaryEntryDef {
        credit_id: "Grasshopper",
        net_id: 377,
        kind: NpcKind::Grasshopper,
        variant: None,
        quick_unlock: false,
        name: "Grasshopper",
    },
    BestiaryEntryDef {
        credit_id: "ChatteringTeethBomb",
        net_id: 378,
        kind: NpcKind::ChatteringTeethBomb,
        variant: None,
        quick_unlock: false,
        name: "Chattering Teeth Bomb",
    },
    BestiaryEntryDef {
        credit_id: "CultistArcherBlue",
        net_id: 379,
        kind: NpcKind::CultistArcherBlue,
        variant: None,
        quick_unlock: false,
        name: "Cultist Archer",
    },
    BestiaryEntryDef {
        credit_id: "ArmedZombie",
        net_id: 430,
        kind: NpcKind::ArmedZombie,
        variant: None,
        quick_unlock: false,
        name: "Zombie",
    },
    // (W4-f42's nine-entry block moved to the roster tail at the merge —
    // the c37 star census pins the base ENTRIES order; the FlyingAntlion
    // row deduped into the W4-c4 style-44 entry above.)
    // W4-f42 — the sandstorm debris + desert family (the `NPC.cs:3949-4018`
    // spawn arm's picks). The vanilla net ids are the bestiary credits.
    BestiaryEntryDef {
        credit_id: "Tumbleweed",
        net_id: 546,
        kind: NpcKind::Tumbleweed,
        variant: None,
        quick_unlock: false,
        name: "Tumbleweed",
    },
    BestiaryEntryDef {
        credit_id: "Antlion",
        net_id: 69,
        kind: NpcKind::Antlion,
        variant: None,
        quick_unlock: false,
        name: "Antlion",
    },
    // W4-d120 — AddTownNPCs_Manual (BestiaryDatabaseNPCsPopulator.cs:814-
    // 822): the four town kinds' TownNPC entries; the names ride the
    // en-US NPCs.json rows (`NPCName.<const>`).
    BestiaryEntryDef {
        credit_id: "SantaClaus",
        net_id: 142,
        kind: NpcKind::SantaClaus,
        variant: None,
        quick_unlock: false,
        name: "Santa Claus",
    },
    BestiaryEntryDef {
        credit_id: "Truffle",
        net_id: 160,
        kind: NpcKind::Truffle,
        variant: None,
        quick_unlock: false,
        name: "Truffle",
    },
    BestiaryEntryDef {
        credit_id: "Steampunker",
        net_id: 178,
        kind: NpcKind::Steampunker,
        variant: None,
        quick_unlock: false,
        name: "Steampunker",
    },
    BestiaryEntryDef {
        credit_id: "Cyborg",
        net_id: 209,
        kind: NpcKind::Cyborg,
        variant: None,
        quick_unlock: false,
        name: "Cyborg",
    },
    // `NPCID.HallowBoss` (636, `NPCID.cs:11949`) - the Empress of Light.
    // The automated pass registers `BestiaryEntry.Enemy(636)`
    // (`BestiaryDatabaseNPCsPopulator.cs:851-868`; no exclusion row - the
    // draw offset `NPCID.cs` 636 is not Hide). `boss = true`
    // (`NPC.cs:17202`), so the factory provider is quickUnlock:true
    // (`BestiaryEntry.cs:37-41`), and the credit id is the default
    // `NPCID.Search.GetName(636)` = "HallowBoss"
    // (`ContentSamples.cs:862-873`; no `ModifyNPCIds` remap). Name
    // `Lang.GetNPCName(636)` = "Empress of Light" (en-US NPCs.json:698).
    // Stars: the boss formula (`ContentSamples.cs:1245-1306`) on the
    // `NPC.cs:17190-17205` sample (70000 HP / 80 damage / 50 defense) ->
    // 1 + 0.5 + 3.5 = cap 5.
    BestiaryEntryDef {
        credit_id: "HallowBoss",
        net_id: 636,
        kind: NpcKind::EmpressOfLight,
        variant: None,
        quick_unlock: true,
        name: "Empress of Light",
    },
    // ---- The town PETS (the W4-g10 roster, `NPCID.Sets.IsTownPet`
    // `NPCID.cs:10118`: 637/638/656/670/678-684). The populator's
    // `AddTownNPCs_Manual` registers one `BestiaryEntry.TownNPC` row per
    // pet net id (`BestiaryDatabaseNPCsPopulator.cs:833-843`: 638, 637,
    // 656, then the eight `IsTownSlime` ids 670/678/679/680/681/682/683/
    // 684). `TownNPC` (`BestiaryEntry.cs:59-79`) takes the name from
    // `Lang.GetNPCName(npcNetId)` and installs the TownNPC (chat) provider;
    // the three 1.4.1 pets then get the `Friends.*` name overrides
    // (`BestiaryDatabaseNPCsPopulator.cs:646-648` → `Friends.TownCat` /
    // `.TownDog` / `.TownBunny`, en-US.json:839-841), while the town slimes
    // keep their NPC names (en-US NPCs.json:715-722). `FillNpcRarities`
    // pins all eleven at 3 stars (`ContentSamples.cs`; the port's override
    // row is `bestiary_data.rs:373`). The credit ids are
    // `NPCID.Search.GetName(netId)` (`ContentSamples.cs:868-870`), i.e.
    // the NPCID field names.
    BestiaryEntryDef {
        credit_id: "TownDog",
        net_id: 638,
        kind: NpcKind::TownDog,
        variant: None,
        quick_unlock: false,
        name: "Town Dog",
    },
    BestiaryEntryDef {
        credit_id: "TownCat",
        net_id: 637,
        kind: NpcKind::TownCat,
        variant: None,
        quick_unlock: false,
        name: "Town Cat",
    },
    BestiaryEntryDef {
        credit_id: "TownBunny",
        net_id: 656,
        kind: NpcKind::TownBunny,
        variant: None,
        quick_unlock: false,
        name: "Town Bunny",
    },
    BestiaryEntryDef {
        credit_id: "TownSlimeBlue",
        net_id: 670,
        kind: NpcKind::TownSlimeBlue,
        variant: None,
        quick_unlock: false,
        name: "Nerdy Slime",
    },
    BestiaryEntryDef {
        credit_id: "TownSlimeGreen",
        net_id: 678,
        kind: NpcKind::TownSlimeGreen,
        variant: None,
        quick_unlock: false,
        name: "Cool Slime",
    },
    BestiaryEntryDef {
        credit_id: "TownSlimeOld",
        net_id: 679,
        kind: NpcKind::TownSlimeOld,
        variant: None,
        quick_unlock: false,
        name: "Elder Slime",
    },
    BestiaryEntryDef {
        credit_id: "TownSlimePurple",
        net_id: 680,
        kind: NpcKind::TownSlimePurple,
        variant: None,
        quick_unlock: false,
        name: "Clumsy Slime",
    },
    BestiaryEntryDef {
        credit_id: "TownSlimeRainbow",
        net_id: 681,
        kind: NpcKind::TownSlimeRainbow,
        variant: None,
        quick_unlock: false,
        name: "Diva Slime",
    },
    BestiaryEntryDef {
        credit_id: "TownSlimeRed",
        net_id: 682,
        kind: NpcKind::TownSlimeRed,
        variant: None,
        quick_unlock: false,
        name: "Surly Slime",
    },
    BestiaryEntryDef {
        credit_id: "TownSlimeYellow",
        net_id: 683,
        kind: NpcKind::TownSlimeYellow,
        variant: None,
        quick_unlock: false,
        name: "Mystic Slime",
    },
    BestiaryEntryDef {
        credit_id: "TownSlimeCopper",
        net_id: 684,
        kind: NpcKind::TownSlimeCopper,
        variant: None,
        quick_unlock: false,
        name: "Squire Slime",
    },
    // `NPCID.LadyBug` (604, `NPCID.cs:11885`). `CountsAsACritter` holds
    // (lifeMax 5 / damage 0, `NPC.cs:16768-16770`), so the automated pass
    // registers it with the critter provider
    // (`BestiaryDatabaseNPCsPopulator.cs:851-868`) — the gold twin 605's
    // provider peer (`:711` `{605: [604]}`, `bestiary_data.rs:103`). Name
    // `Lang.GetNPCName(604)` = "Ladybug" (`en-US NPCs.json:642`); the
    // WindyDay tag is folded by `:973` (`bestiary_tags.rs:748`), and
    // `FillNpcRarities` pins 3 stars (`bestiary_data.rs:376`).
    BestiaryEntryDef {
        credit_id: "LadyBug",
        net_id: 604,
        kind: NpcKind::LadyBug,
        variant: None,
        quick_unlock: false,
        name: "Ladybug",
    },
    // `NPCID.GoldLadyBug` (605, `NPCID.cs:11887`). Same automated critter
    // pass (`BestiaryDatabaseNPCsPopulator.cs:851-868`), then the gold
    // provider override (`:703-720`; the dictionary row `:711` is
    // `{605: [604]}`, mirrored in `GOLD_PEER_TABLE` below). Name
    // `Lang.GetNPCName(605)` = "Gold Ladybug" (`en-US NPCs.json:643`); the
    // WindyDay tag rides `:974` (`bestiary_tags.rs:749`). No
    // `FillNpcRarities` override: `rarity = 3` (`NPC.cs:16775-16778`) lands
    // the formula's 1+3+2.0 → 5-star cap, so its census row is 5 stars.
    BestiaryEntryDef {
        credit_id: "GoldLadyBug",
        net_id: 605,
        kind: NpcKind::GoldLadyBug,
        variant: None,
        quick_unlock: false,
        name: "Gold Ladybug",
    },
    // `NPCID.Lihzahrd` (198, `NPCID.cs:11073`). A plain enemy (18x40,
    // aiStyle 3, dmg 38 / def 20 / 400 HP, `NPC.cs:11533-11545`), so the
    // automated pass registers `BestiaryEntry.Enemy(198)`
    // (`BestiaryDatabaseNPCsPopulator.cs:851-868`). `ContentSamples` folds
    // the CREDIT onto the crawler's name:
    // `NpcBestiaryCreditIdsByNpcNetIds[198] = [...[199]]` =
    // "LihzahrdCrawler" (`ContentSamples.cs:1052`), while the plate name is
    // `Lang.GetNPCName(198)` = "Lihzahrd" (`en-US NPCs.json:140`). The
    // crawler 199 is `Hide = true` (`NPCID.cs:2577-2582`), so it carries no
    // own row — the fold arms below resolve 199 onto this entry. Temple tag
    // at `:1468` (`bestiary_tags.rs:355`); no `FillNpcRarities` override,
    // so the formula lands 38+20+400/4 = 158 → 2 stars.
    BestiaryEntryDef {
        credit_id: "LihzahrdCrawler",
        net_id: 198,
        kind: NpcKind::Lihzahrd,
        variant: None,
        quick_unlock: false,
        name: "Lihzahrd",
    },
    // `NPCID.IcyMerman` (206, `NPCID.cs:11089`). A plain enemy (18x40,
    // aiStyle 3, dmg 60 / def 30 / 280 HP, coldDamage,
    // `NPC.cs:11640-11652`) → `BestiaryEntry.Enemy(206)` from the automated
    // pass (`BestiaryDatabaseNPCsPopulator.cs:851-868`); name
    // `Lang.GetNPCName(206)` = "Icy Merman" (`en-US NPCs.json:150`),
    // credit `NPCID.Search.GetName(206)` = "IcyMerman". Underground Snow
    // tag at `:1529` (`bestiary_tags.rs:363`); `FillNpcRarities` pins 3
    // stars (`ContentSamples.cs:1214`).
    BestiaryEntryDef {
        credit_id: "IcyMerman",
        net_id: 206,
        kind: NpcKind::IcyMerman,
        variant: None,
        quick_unlock: false,
        name: "Icy Merman",
    },
];

/// `CommonEnemyUICollectionInfoProvider.GetEntryUICollectionInfo`
/// (`CommonEnemyUICollectionInfoProvider.cs:39-46`): the entry's current
/// unlock tier from the kill tracker. The CRITTER entries never read
/// this — [`unlock_state_world`] dispatches them to the sight providers
/// (the W4-c8 sweep census).
pub fn unlock_state(entry: &BestiaryEntryDef, kills: &KillTracker) -> UnlockState {
    let full = tr_core::bestiary::kills_needed_for(entry.net_id);
    get_unlock_state_by_kill_count(
        kills.get_kill_count(entry.credit_id),
        entry.quick_unlock,
        full,
    )
}

/// W4-c8 final — `NPC.CountsAsACritter` (`NPC.cs:6887-6897`): the
/// GENERIC gate, not a kind list — `lifeMax <= 5 && damage == 0 &&
/// type != 594 && type != 686` (the WindyBalloon 594 / BoundTownSlimePurple
/// 686 exclusions, `NPCID.cs:11865`/`:12049`, both unported kinds). The
/// port reads the kind's `SetDefaults` rows (`max_hp`/`contact_damage`,
/// the same stand-ins [`scan_world_for_critter_sights`] uses on the live
/// NPC). This is the PROVIDER CONTRACT for every critter lane: a kind
/// rowed by c7 (fireflies 355/358/654/677), c9 (snails 359/360/655),
/// c10 (waterfowl 362-365/602/603/608/609), e26 (Frog 361 / LadyBug 604)
/// or c4 (Goldfish 55 / GoldGoldfish 592 / GoldGoldfishWalker 593) is
/// auto-covered the moment its `SetDefaults` rows land — all those C#
/// rows are lifeMax 5 / damage 0 (e.g. `NPC.cs:13601-13655` the
/// frog/duck block), so no per-lane provider wiring is needed.
fn counts_as_a_critter(kind: NpcKind) -> bool {
    kind.max_hp() <= 5
        && kind.contact_damage() == 0
        && kind.cs_id() != 594
        && kind.cs_id() != 686
}

/// W4-c8 sweep — `BestiaryEntry.Critter` (`BestiaryEntry.cs:82-101`):
/// every `CountsAsACritter` NPC registers with the
/// `CritterUICollectionInfoProvider`, NOT the kill-count provider
/// (`AddEmptyEntries_CrittersAndEnemies_Automated`,
/// `BestiaryDatabaseNPCsPopulator.cs:851-868`). W4-c8 final: the dispatch
/// is the GENERIC [`counts_as_a_critter`] gate (was the nine-kind list)
/// — the Goldfish 55's C# provider IS the critter one (`NPC.cs:9460-9473`
/// lifeMax 5 / damage 0), so the c4-wave freeze is lifted here (the c4
/// follow-up the sweep recorded). The one exclusion: the DD2 lane
/// portal 549 passes the raw gate (lifeMax 5 / damage 0,
/// `NPC.cs:16035-16037`) but is `Hide = true` (`NPCID.cs:4910-4915`) —
/// the populator's `GetExclusions` (`:870-886`) never registers an entry
/// for it, so the port's fold row keeps the kill provider (the
/// ForceBubble precedent). The digger 375 is Hide too but its own row
/// was landed WITH the sight provider by the sweep (the witness pins
/// it) — kept.
fn is_critter_entry(entry: &BestiaryEntryDef) -> bool {
    entry.kind != NpcKind::DD2LanePortal && counts_as_a_critter(entry.kind)
}

/// `BestiaryEntry.Enemy` adds an `NPCStatsReportInfoElement` (`BestiaryEntry.cs:
/// 24-31`); the `TownNPC` and `Critter` factories never do (`:59-103`). The
/// `ByStat` sorts push the null-card entries after the ones that have a card
/// (`SortingSteps.cs:149-166`) — K6-12. The Torch God 664's `HideStats`
/// (`BestiaryDatabaseNPCsPopulator.cs:643-675`) masks only its display; the
/// sort reads the real values. 664 is not in `ENTRIES` today (no ported kind).
pub fn entry_has_stats(entry: &BestiaryEntryDef) -> bool {
    !entry.kind.is_town_npc_like() && !is_critter_entry(entry)
}

/// W4-c8 sweep — `CritterUICollectionInfoProvider.GetEntryUICollectionInfo`
/// (`CritterUICollectionInfoProvider.cs:14-20`): the critter entry is
/// tier 4 (`CanShowDropsWithDropRates_4`) once the player has been NEAR
/// it (`Sights.GetWasNearbyBefore`), else tier 0. NOT caught, NOT
/// killed — the sight tracker (`NPCWasNearPlayerTracker.ScanWorldForFinds`,
/// `:102-130`, run from `Main.cs:17914` every update) is the credit.
fn critter_unlock_state(credit_id: &str, sights: &WorldBestiary) -> UnlockState {
    if sights.was_seen_near_player(credit_id) {
        UnlockState::CanShowDropsWithDropRates
    } else {
        UnlockState::NotKnownAtAll
    }
}

/// W4-c8 final — the gold-critter PEER table
/// (`BestiaryDatabaseNPCsPopulator.cs:703-716`): the 13
/// `GoldCritterUICollectionInfoProvider` registrations — gold net id →
/// its normal-critter peers' credit ids (`NPCID.Search.GetName` names).
/// 593 GoldGoldfishWalker is in the COLLECTION but NOT in this table —
/// it rides the plain critter provider (its own entry, `NPCID.cs:5227`
/// no Hide). The 539 squirrel is the one TWO-peer row (`{299, 538}`).
/// This is the cross-lane contract: e26's GoldLadyBug 605 → {604} and
/// c4's GoldGoldfish 592 → {55} auto-ride the gold provider once their
/// rows land; d40's 442-447 band and the unported 601/613/627/539 rows
/// are pinned here for their lanes.
const GOLD_PEER_TABLE: &[(u16, &[&str])] = &[
    (443, &["Bunny"]),                    // GoldBunny
    (442, &["Bird"]),                     // GoldBird
    (592, &["Goldfish"]),                 // GoldGoldfish
    (444, &["Butterfly"]),                // GoldButterfly
    (601, &["RedDragonfly"]),             // GoldDragonfly
    (445, &["Frog"]),                     // GoldFrog
    (446, &["Grasshopper"]),              // GoldGrasshopper
    (605, &["LadyBug"]),                  // GoldLadyBug
    (447, &["Mouse"]),                    // GoldMouse
    (627, &["Seahorse"]),                 // GoldSeahorse
    (613, &["WaterStrider"]),             // GoldWaterStrider
    (448, &["Worm"]),                     // GoldWorm
    (539, &["Squirrel", "SquirrelRed"]),  // SquirrelGold
];

/// W4-c8 sweep — `GoldCritterUICollectionInfoProvider`
/// (`GoldCritterUICollectionInfoProvider.cs:21-75`): the gold entry's
/// state is the MAX of its own sight and its normal-critter peers'
/// sights (the [`GOLD_PEER_TABLE`] row), BUT the whole entry stays
/// tier 0 until ANY gold critter in `NPCID.Sets.GoldCrittersCollection`
/// (`NPCID.cs:10121-10125`) has been seen (`:46-52`'s
/// `TryFindingOneGoldCritterThatIsAlreadyUnlocked`).
/// W4-c8 final: SET-COMPLETE census — the 14-member collection below
/// matches the C# list verbatim (443/442/592/593/444/601/445/446/605/
/// 447/627/613/448/539), the `IsGoldCritter` bool set (`:10126`) is the
/// SAME 14 ids (the sparkle arm's family — only 448 is ported on this
/// branch); d40's gold band 442-447 + the c4 592/593 + e26 605 rows
/// slot into the credit-id strings unchanged when they merge.
fn gold_critter_unlock_state(
    gold_credit: &str,
    peers: &[&str],
    sights: &WorldBestiary,
) -> UnlockState {
    // `:23-37` — max(own, the normal peers).
    let mut state = critter_unlock_state(gold_credit, sights);
    for peer in peers {
        let peer_state = critter_unlock_state(peer, sights);
        if peer_state > state {
            state = peer_state;
        }
    }
    if state == UnlockState::NotKnownAtAll {
        return state;
    }
    // `:56-66` — the collection gate: any gold critter seen unlocks the
    // gold entries' display. The credit ids are the NPCID names
    // (`ContentSamples.NpcBestiaryCreditIdsByNpcNetIds` —
    // `NPCID.Search.GetName`); 539 is SquirrelGold (`NPCID.cs:11755`).
    const GOLD_COLLECTION: [&str; 14] = [
        "GoldBunny",        // 443
        "GoldBird",         // 442
        "GoldGoldfish",     // 592
        "GoldGoldfishWalker", // 593
        "GoldButterfly",    // 444
        "GoldDragonfly",    // 601
        "GoldFrog",         // 445
        "GoldGrasshopper",  // 446
        "GoldLadyBug",      // 605
        "GoldMouse",        // 447
        "GoldSeahorse",     // 627
        "GoldWaterStrider", // 613
        "GoldWorm",         // 448
        "SquirrelGold",     // 539
    ];
    if GOLD_COLLECTION.iter().any(|id| sights.was_seen_near_player(id)) {
        state
    } else {
        UnlockState::NotKnownAtAll
    }
}

/// W4-c8 sweep — the WORLD-aware unlock dispatch (the C#
/// `UIInfoProvider` polymorphism): the gold-table entries ride the gold
/// provider, the other critter entries the sight provider, everything
/// else the kill-count provider unchanged. The kill-only
/// [`unlock_state`] stays for the kill-provider callers/tests. W4-c8
/// final: the gold arm is table-driven (`net_id` in
/// [`GOLD_PEER_TABLE`]) — a merged lane's gold row needs no dispatch
/// edit.
pub fn unlock_state_world(entry: &BestiaryEntryDef, bestiary: &WorldBestiary) -> UnlockState {
    if let Some((_, peers)) = GOLD_PEER_TABLE
        .iter()
        .find(|(net, _)| *net as i32 == entry.net_id)
    {
        return gold_critter_unlock_state(entry.credit_id, peers, bestiary);
    }
    if is_critter_entry(entry) {
        return critter_unlock_state(entry.credit_id, bestiary);
    }
    unlock_state(entry, &bestiary.kills)
}

/// The bestiary stat card's values, including the populator's per-entry
/// `OnRefreshStats` adjustments (`BestiaryDatabaseNPCsPopulator.cs:654-667`,
/// `:757-771`):
/// * Eater of Worlds (13): `LifeMax *= NPC.GetEaterOfWorldsSegmentsCount()`
///   (`NPC.cs:50927-50934`) — 65 normal / 70 expert. The port's UI state has
///   no `Main.expertMode` (the world tracker carries kills/sights/chats only),
///   so the normal-mode 65 is the documented default; expert worlds read 65x.
/// * Flying Dutchman (491): `LifeMax = 4 * NPC(492).lifeMax` (the cannon).
///
/// Bestiary-only: the NPC world-stat source ([`crate::npc::entry_stats`]) keeps
/// the raw per-kind values. The ByStat sorts and the info page both read this
/// (C# `RefreshStats` runs from `ProvideUIElement` and `UpdateBeforeSorting`).
pub fn bestiary_stats(entry: &BestiaryEntryDef) -> crate::npc::EntryStats {
    let mut stats = crate::npc::entry_stats(
        entry.kind,
        entry.variant.unwrap_or(SlimeVariant::Blue),
    );
    match entry.net_id {
        // `AdjustEaterOfWorldStats` (`BestiaryDatabaseNPCsPopulator.cs:757-760`).
        13 => stats.hp *= 65,
        // `AdjustPirateShipStats` (`:762-771`): `4 * NPC(492).lifeMax`.
        491 => {
            let cannon = crate::npc::entry_stats(
                NpcKind::FlyingDutchmanCannon,
                SlimeVariant::Blue,
            );
            stats.hp = 4 * cannon.hp;
        }
        _ => {}
    }
    stats
}

/// K6-26 — the C# completion denominator: `BestiaryDatabase.Entries.Count`
/// (`BestiaryUnlockProgressReport.EntriesTotal`; `UIBestiaryTest.GetUnlockProgress`
/// walks `_originalEntriesList`, a copy of `database.Entries`, `:56-57`/`:497-513`,
/// and `Main.GetBestiaryProgressReport` walks `Main.BestiaryDB.Entries`,
/// `Main.cs:65524-65539`). The vanilla 1.4.5.8 roster is the generated,
/// decompiled 546-row table (`BestiaryDatabaseNPCsPopulator.Populate` →
/// `GetSortedBestiaryEntriesList` with the `NPCBestiaryDrawOffset.Hide` rows
/// removed, `ContentSamples.cs:765-773`/`:1083-1092`), exposed as
/// [`crate::bestiary_sorting_ids::SORTING_IDS`]. The port's own `ENTRIES`
/// catalog is narrower (the I10/G roster waves); it feeds only the NUMERATOR.
pub fn vanilla_roster_len() -> usize {
    crate::bestiary_sorting_ids::SORTING_IDS.len()
}

/// `ContentSamples.NpcBestiarySortingId.ContainsKey(net_id)`: the id is a
/// real vanilla bestiary entry. The `Hide` rows (boss segments, DD2 tier
/// riders, projectiles-as-NPCs) are absent from the table; display indexes
/// start at 1 (`CreateBestiarySortingIds`, `ContentSamples.cs:1086`), so a
/// 0 lookup means "not in the roster". K6-26: the port's `ENTRIES` carries
/// both real entries and such hidden rows, so the numerator must drop the
/// hidden ones to match `database.Entries`.
fn in_vanilla_bestiary_roster(net_id: i32) -> bool {
    crate::bestiary_sorting_ids::sorting_id(net_id) != 0
}

/// `Main.GetBestiaryProgressReport()`'s completion fraction (the
/// `BestiaryUI` report): the known entries over the full vanilla roster.
/// The Zoologist's shop gates read it (`Chest.cs:3265`). The kill-only form
/// stays for the callers without a world tracker; [`completion_percent_world`]
/// is the W4-c8 sweep's sight-aware dispatch (the critter entries unlock on
/// proximity, not kills).
pub fn completion_percent(kills: &KillTracker) -> f32 {
    // `BestiaryUnlockProgressReport.CompletionPercent`
    // (`BestiaryUnlockProgressReport.cs:9-19`): 1 for an empty roster,
    // else the known share (`UIBestiaryTest.GetUnlockProgress`, `:497-513`,
    // counts `> NotKnownAtAll_0`). K6-26: `EntriesTotal` is the 546-row
    // vanilla roster, not the port's narrowed catalog (the simulated
    // `Main.GetBestiaryProgressReport`), so the denominator is fixed at
    // `SORTING_IDS.len()`; ids the port cannot represent stay locked.
    let total = vanilla_roster_len();
    if total == 0 {
        return 1.0;
    }
    let seen = ENTRIES
        .iter()
        .filter(|e| in_vanilla_bestiary_roster(e.net_id) && unlock_state(e, kills).known())
        .count();
    seen as f32 / total as f32
}

/// W4-c8 sweep — the sight-aware completion (the same fraction over
/// [`unlock_state_world`]'s dispatch).
pub fn completion_percent_world(bestiary: &WorldBestiary) -> f32 {
    let total = vanilla_roster_len();
    if total == 0 {
        return 1.0;
    }
    let seen = ENTRIES
        .iter()
        .filter(|e| in_vanilla_bestiary_roster(e.net_id) && unlock_state_gate(e, bestiary).known())
        .count();
    seen as f32 / total as f32
}

/// W4-c8 sweep — `NPCWasNearPlayerTracker.ScanWorldForFinds`
/// (`NPCWasNearPlayerTracker.cs:102-130`, called from `Main.cs:17914`
/// under `netMode != 1` every update, BEFORE the `UpdateNPC` loop):
/// every ACTIVE `CountsAsACritter` NPC whose hitbox intersects a
/// player's `HitboxForBestiaryNearbyCheck` (the player box inflated
/// 300×200, `Player.cs:3313-3321`) registers its credit id once
/// (`_wasSeenNearPlayerByNetId` dedups the scan; the port's BTreeSet
/// insert is idempotent — the same result). `CountsAsACritter`
/// (`NPC.cs:6887-6897`): `lifeMax <= 5 && damage == 0 && type != 594
/// && type != 686` — the port reads the kind's SetDefaults contact
/// damage + the live max_hp (the 594/686 exclusions are unported
/// kinds). The session player is the one hitbox (the S1-D-3p
/// convention); a dead player still counts (the C# scan has no dead
/// gate — only `player.active`). RNG-free.
/// W4-c8 final — the CROSS-LANE PROVIDER CONTRACT: the gate below is
/// GENERIC (no kind list), so a critter rowed by ANY lane is scanned
/// the moment its `SetDefaults` rows land — c7's Firefly 355 /
/// LightningBug 358 / Lavafly 654 / Shimmerfly 677, c9's Snail 359 /
/// GlowingSnail 360 / MagmaSnail 655, c10's Duck 362-365 / Seagull
/// 602/603 / Grebe 608/609, e26's Frog 361 / LadyBug 604 / GoldLadyBug
/// 605 and c4's Goldfish 55 / GoldGoldfish 592 / GoldGoldfishWalker
/// 593 are ALL lifeMax 5 / damage 0 in the C# (`NPC.cs:13601-13655`
/// the frog/duck block, `:9460-9473` the goldfish, `:16763+` the
/// ladybugs). Their `entry_for_npc` credit lands in the same sights
/// set the [`crate::bestiary::unlock_state_world`] dispatch reads —
/// the generic [`crate::bestiary::counts_as_a_critter`] gate + the
/// `GOLD_PEER_TABLE` gold arm cover the UI side. NO per-lane scan or
/// provider edit is needed. (The bestiary-entry Hide folds — 549 lane
/// portal — keep the kill provider; the digger 375 folds onto the
/// TruffleWorm credit here, its own row stands for the sweep witness.)
pub(crate) fn scan_world_for_critter_sights(app: &mut crate::app::App) {
    let Some(p) = app.player.as_ref() else {
        return;
    };
    // `HitboxForBestiaryNearbyCheck`: the box inflated 300 px per
    // horizontal side, 200 per vertical side.
    let (px, py) = (p.x as i32 - 300, p.y as i32 - 200);
    let (pw, ph) = (
        crate::player::WIDTH as i32 + 600,
        crate::player::HEIGHT as i32 + 400,
    );
    let mut found: Vec<&'static str> = Vec::new();
    for n in &app.npcs {
        if n.hp <= 0 {
            continue;
        }
        // `CountsAsACritter` — the live lifeMax + the kind's contact
        // damage (the SetDefaults row; no ported kind overrides damage).
        if n.max_hp > 5 || n.kind.contact_damage() != 0 {
            continue;
        }
        let (nw, nh) = n.size();
        let (nx, ny) = (n.x as i32, n.y as i32);
        // XNA `Rectangle.Intersects` — half-open on both axes.
        if !(nx < px + pw && nx + nw as i32 > px && ny < py + ph && ny + nh as i32 > py) {
            continue;
        }
        let entry = crate::bestiary::entry_for_npc(n.kind, n.slime);
        if !app.bestiary.was_seen_near_player(entry.credit_id) {
            found.push(entry.credit_id);
        }
    }
    for id in found {
        // `RegisterWasNearby` (`:32-41`) → `SetWasSeenDirectly`
        // (`:43-52`): the set insert + the 100 % achievement hook.
        app.bestiary.set_was_seen_directly(id);
        let _ = app.try_grant_bestiary_100_net();
    }
}

/// `Main.cs:65944`'s flag9: every other town NPC present — the C#'s 24
/// counters; the port folds them to its own town roster (the kinds the
/// port lacks sit in their own tasks), and the debug override
/// (`NPC.unlockedPrincessSpawn`) opens it without the roster.
pub(crate) fn all_town_kinds_present(npcs: &[crate::npc::Npc]) -> bool {
    let alive = |kind: crate::npc::NpcKind| npcs.iter().any(|n| n.kind == kind && n.hp > 0);
    use crate::npc::NpcKind as K;
    [
        K::Guide,
        K::Merchant,
        K::Nurse,
        K::Dryad,
        K::ArmsDealer,
        K::Demolitionist,
        K::Clothier,
        K::GoblinTinkerer,
        K::TravellingMerchant,
        K::Wizard,
        K::Mechanic,
        K::Stylist,
        K::TaxCollector,
        K::Golfer,
        K::Zoologist,
        K::Angler,
        K::Painter,
        K::WitchDoctor,
    ]
    .iter()
    .all(|kind| alive(*kind))
}

/// The entry an NPC death credits — the death hook's
/// `IsNPCValidForBestiaryKillCredit` stand-in (every ported kind has an
/// entry, so the lookup never fails).
/// Whether the bestiary carries a row for this kind/variant — the
/// non-panicking probe `entry_for_npc` needs for callers that must tolerate a
/// gap (the audit tests, the WIP kinds).
pub fn has_entry(kind: NpcKind, variant: SlimeVariant) -> bool {
    ENTRIES.iter().any(|e| {
        e.kind == kind
            && match (e.variant, kind) {
                (Some(v), NpcKind::Slime) => v == variant,
                _ => true,
            }
    })
}

/// `entry_for_npc`'s non-panicking twin (S1-F-3): the kinds the bestiary
/// does not list (the boss segments the credits fold, the critter twins the
/// roster skips) return `None`.
pub fn try_entry_for_npc(
    kind: NpcKind,
    variant: SlimeVariant,
) -> Option<&'static BestiaryEntryDef> {
    // The worm segments fold onto the head's entry (the vanilla credits the
    // whole worm to the head's bestiary id — one entry per credit).
    let kind = match kind {
        NpcKind::DevourerBody | NpcKind::DevourerTail => NpcKind::DevourerHead,
        NpcKind::GiantWormBody | NpcKind::GiantWormTail => NpcKind::GiantWormHead,
        NpcKind::BoneSerpentBody | NpcKind::BoneSerpentTail => NpcKind::BoneSerpentHead,
        NpcKind::EaterOfWorldsBody | NpcKind::EaterOfWorldsTail => NpcKind::EaterOfWorldsHead,
        // The Destroyer's segments + the Probe fold onto the head
        // (`BestiaryDatabaseNPCsPopulator.cs:688-690`: {135,134},{136,134},
        // {139,134}).
        NpcKind::TheDestroyerBody | NpcKind::TheDestroyerTail | NpcKind::Probe => {
            NpcKind::TheDestroyer
        }
        // W-A2-3: the leech links fold like every other worm family (the
        // vanilla credits the whole leech to 117).
        NpcKind::LeechBody | NpcKind::LeechTail => NpcKind::LeechHead,
        // The wyvern segments fold onto the head's entry (`NPCID.cs`:
        // 1821-1856's `Hide = true` draw modifiers — the whole serpent is
        // one bestiary credit, the Devourer precedent).
        NpcKind::WyvernLegs
        | NpcKind::WyvernBody
        | NpcKind::WyvernBody2
        | NpcKind::WyvernBody3
        | NpcKind::WyvernTail => NpcKind::WyvernHead,
        // W4-d35 (F): the 112 Hide=true kinds fold onto
        // the head's entry (NPCID.cs DrawOffset Hide; the populator's
        // GetExclusions skips them - the Wyvern-segment precedent).
        NpcKind::VileSpit => NpcKind::Corruptor,
        // W4-d35 (D): the 96/97/99/100 Hide=true kinds fold onto
        // the head's entry (NPCID.cs DrawOffset Hide; the populator's
        // GetExclusions skips them - the Wyvern-segment precedent).
        NpcKind::DiggerBody => NpcKind::DiggerHead,
        NpcKind::DiggerTail => NpcKind::DiggerHead,
        NpcKind::SeekerBody => NpcKind::SeekerHead,
        NpcKind::SeekerTail => NpcKind::SeekerHead,
        // The Golem's parts fold onto the body's entry (the Brain's
        // Creeper precedent — one credit per boss).
        NpcKind::GolemHead
        | NpcKind::GolemFistLeft
        | NpcKind::GolemFistRight
        | NpcKind::GolemHeadFree => NpcKind::Golem,
        // S1-D-3 W-9: the Hide=true hazards fold onto the boss (the Golem
        // parts' precedent); the Sharkron 372 keeps its OWN entry (its
        // kill credit is "Sharkron" — only the UI provider maps onto 370,
        // `BestiaryDatabaseNPCsPopulator.cs:691`).
        NpcKind::DetonatingBubble | NpcKind::Sharkron2 => NpcKind::DukeFishron,
        // W4-d37 — the NPCID 211-280 band's Hide=true exclusions
        // (`NPCID.cs`'s NPCBestiaryDrawOffset): the goldfish walker 230
        // (`:616-620`) folds onto the Goldfish (55) credit, the jungle
        // creeper 236 (`:2790-2794`) onto the JungleCreeperWall (237), the
        // blood crawler 239 (`:2813-2817`) onto the BloodCrawlerWall (240)
        // — the SleepingAngler precedent (no own bestiary entry).
        NpcKind::GoldfishWalker => NpcKind::Goldfish,
        NpcKind::JungleCreeper => NpcKind::JungleCreeperWall,
        NpcKind::BloodCrawler => NpcKind::BloodCrawlerWall,
        // W4-d40: the bestiary credit folds (`ContentSamples.cs`;
        // the Hide=true variants have no own entry).
        NpcKind::ArmedZombie => NpcKind::Zombie,
        NpcKind::ArmedZombieEskimo => NpcKind::ZombieEskimo,
        NpcKind::ArmedZombiePincussion => NpcKind::PincushionZombie,
        NpcKind::ArmedZombieSlimed => NpcKind::SlimedZombie,
        NpcKind::ArmedZombieSwamp => NpcKind::SwampZombie,
        // W4-d40: the bestiary credit folds (`ContentSamples.cs`;
        // the Hide=true variants have no own entry).
        NpcKind::ArmedZombieTwiggy => NpcKind::TwiggyZombie,
        NpcKind::ArmedZombieCenx => NpcKind::FemaleZombie,
        // W4-d40: the bestiary credit folds (`ContentSamples.cs`;
        // the Hide=true variants have no own entry).
        NpcKind::BoneThrowingSkeleton => NpcKind::Skeleton,
        // W4-d40: the bestiary credit folds (`ContentSamples.cs`;
        // the Hide=true variants have no own entry).
        NpcKind::CultistDragonBody1 => NpcKind::CultistDragonHead,
        NpcKind::CultistDragonBody2 => NpcKind::CultistDragonHead,
        // W4-d40: the bestiary credit folds (`ContentSamples.cs`;
        // the Hide=true variants have no own entry).
        NpcKind::CultistDragonBody3 => NpcKind::CultistDragonHead,
        NpcKind::CultistDragonBody4 => NpcKind::CultistDragonHead,
        NpcKind::CultistDragonTail => NpcKind::CultistDragonHead,
        // W4-d40: the bestiary credit folds (`ContentSamples.cs`;
        // the Hide=true variants have no own entry).
        NpcKind::MothronEgg => NpcKind::Mothron,
        // W4-d42 (merge-side mirror, 367 s1): the Hide=true folds ride BOTH
        // resolvers (the d37/d40 precedent) — d42's own commit wired only
        // `entry_for_npc`; `try_entry_for_npc` gets the same arms.
        NpcKind::BartenderUnconscious => NpcKind::DD2Bartender,
        NpcKind::ArmedTorchZombie => NpcKind::TorchZombie,
        // W4-c4 merge (148 item 5): the walker's 593 credit folds onto
        // the GoldGoldfish 592 (`ContentSamples.cs:1049`).
        NpcKind::GoldGoldfishWalker => NpcKind::GoldGoldfish,
        // (the fairy/balloon/dragonfly dups 583-585/594/595-601 dropped -
        // d33 owns them, d37 tables; their folds land with its splice.)
        NpcKind::Seagull2 => NpcKind::Seagull,
        NpcKind::Grebe2 => NpcKind::Grebe,
        NpcKind::BloodEelBody => NpcKind::BloodEelHead,
        NpcKind::BloodEelTail => NpcKind::BloodEelHead,
        // (W4-c8: the digger's fold is entry_for_npc-ONLY - it keeps its
        // OWN ENTRIES entry net 375 for the cs_id fallback, the
        // ForceBubble precedent; mirroring it here would break the
        // s1_f_3 cs_id==net gate.)
        // W4-c6 style-59 wiring: the blade's bestiary draw modifiers are
        // Hide=true (`NPCID.cs:3398-3403`) — the credit folds onto the
        // Pumpking (the fishron-hazard precedent). The DRAW sheet stays
        // NPC_328 through `texture_net_id`'s own row.
        // (no PumpkingBlade fold: the credit id is its OWN
        // `NPCID.Search.GetName(328)` and the port keeps the GAP-3 328
        // ENTRIES row - the d38 ladder witness pins entry_for_npc 328.)
        // W4-f18 batch 2 — the Duck2 363 is Hide=true (`NPCID.cs:3617-
        // 3622`): the swimming form folds onto the walker Duck 362's
        // entry (one credit per waterfowl, the DetonatingBubble precedent).
        NpcKind::Duck2 => NpcKind::Duck,
        // W4-f18 batch 3 — the DuckWhite2 365 folds onto the DuckWhite 364
        // (Hide=true, `NPCID.cs:3633-3638`); the TruffleWormDigger 375
        // folds onto the TruffleWorm 374 (Hide=true, `NPCID.cs:3713-3718`).
        NpcKind::DuckWhite2 => NpcKind::DuckWhite,
        NpcKind::TruffleWormDigger => NpcKind::TruffleWorm,
        // W4-f18 batch 4 — the CultistArcherWhite 380 folds onto the
        // CultistArcherBlue 379 (Hide=true, `NPCID.cs:3734-3739`).
        NpcKind::CultistArcherWhite => NpcKind::CultistArcherBlue,
        // W4-d36 E4: the Lihzahrd crawler 199 is Hide=true
        // (`NPCID.cs:2577-2582`) and its bestiary credit folds onto the 198
        // entry (`ContentSamples.cs:1052` — the 198 row is keyed on the 199
        // name) — one entry per family (the SleepingGolfer precedent).
        NpcKind::LihzahrdCrawler => NpcKind::Lihzahrd,
        other => other,
    };
    ENTRIES.iter().find(|e| {
        e.kind == kind
            && match (e.variant, kind) {
                (Some(v), NpcKind::Slime) => v == variant,
                _ => true,
            }
    })
}

pub fn entry_for_npc(kind: NpcKind, variant: SlimeVariant) -> &'static BestiaryEntryDef {
    // The worm segments fold onto the head's entry (the vanilla credits the
    // whole worm to the head's bestiary id — one entry per credit).
    let kind = match kind {
        NpcKind::DevourerBody | NpcKind::DevourerTail => NpcKind::DevourerHead,
        NpcKind::BoneSerpentBody | NpcKind::BoneSerpentTail => NpcKind::BoneSerpentHead,
        NpcKind::GiantWormBody | NpcKind::GiantWormTail => NpcKind::GiantWormHead,
        NpcKind::EaterOfWorldsBody | NpcKind::EaterOfWorldsTail => NpcKind::EaterOfWorldsHead,
        // The Destroyer's segments (Hide=true, `NPCID.cs:2192-2205`) and
        // the Probe (`BestiaryDatabaseNPCsPopulator.cs:690`: {139,134})
        // fold onto the head's entry.
        NpcKind::TheDestroyerBody | NpcKind::TheDestroyerTail | NpcKind::Probe => {
            NpcKind::TheDestroyer
        }
        // W-A2-3: the leech links fold onto 117 like every other worm.
        NpcKind::LeechBody | NpcKind::LeechTail => NpcKind::LeechHead,
        // The wyvern segments fold onto the head's entry (`NPCID.cs`:
        // 1821-1856's `Hide = true` draw modifiers — one credit for the
        // whole serpent).
        NpcKind::WyvernLegs
        | NpcKind::WyvernBody
        | NpcKind::WyvernBody2
        | NpcKind::WyvernBody3
        | NpcKind::WyvernTail => NpcKind::WyvernHead,
        // W4-d35 (F): the 112 Hide=true kinds fold onto
        // the head's entry (NPCID.cs DrawOffset Hide; the populator's
        // GetExclusions skips them - the Wyvern-segment precedent).
        NpcKind::VileSpit => NpcKind::Corruptor,
        // W4-d35 (D): the 96/97/99/100 Hide=true kinds fold onto
        // the head's entry (NPCID.cs DrawOffset Hide; the populator's
        // GetExclusions skips them - the Wyvern-segment precedent).
        NpcKind::DiggerBody => NpcKind::DiggerHead,
        NpcKind::DiggerTail => NpcKind::DiggerHead,
        NpcKind::SeekerBody => NpcKind::SeekerHead,
        NpcKind::SeekerTail => NpcKind::SeekerHead,
        // The Golem's parts fold onto the body's entry (the Brain's
        // Creeper precedent — one credit per boss).
        NpcKind::GolemHead
        | NpcKind::GolemFistLeft
        | NpcKind::GolemFistRight
        | NpcKind::GolemHeadFree => NpcKind::Golem,
        // The Sleeping Angler rides the Angler's row — the vanilla's
        // bestiary draw modifiers hide it (`NPCID.cs:3721-3725`), so it
        // never has an entry of its own.
        NpcKind::SleepingAngler => NpcKind::Angler,
        // The bound Wizard/Mechanic ride their freed rows (the C#'s
        // bestiary ids 106/123 have no entries of their own — the bound
        // Goblin 105 has none either).
        NpcKind::BoundWizard => NpcKind::Wizard,
        NpcKind::BoundMechanic => NpcKind::Mechanic,
        // The webbed Stylist rides the Stylist's row — the vanilla's
        // bestiary draw modifiers hide it (`NPCID.cs:3557-3561`), so it
        // never has an entry of its own.
        NpcKind::WebbedStylist => NpcKind::Stylist,
        // The sleeping Golfer rides the Golfer's row — the vanilla's
        // bestiary draw modifiers hide it (`NPCID.cs:6072-6075`), so it
        // never has an entry of its own.
        NpcKind::SleepingGolfer => NpcKind::Golfer,
        NpcKind::BoundGoblin => NpcKind::GoblinTinkerer,
        // S1-D-3 W-9 fishron wiring — the Hide=true exclusions (371 the
        // Detonating Bubble, 373 the Sharkron2 — `NPCID.cs`'s
        // NPCBestiaryDrawOffset rows) have no entries of their own; they
        // fold onto the boss / the plain Sharkron row (the Golem parts'
        // one-credit precedent). The DRAW sheet ids stay 371/373 through
        // `texture_net_id`'s own rows.
        NpcKind::DetonatingBubble => NpcKind::DukeFishron,
        NpcKind::Sharkron2 => NpcKind::Sharkron,
        // The Force Bubble rides the Officer's row — the vanilla's bestiary
        // draw modifiers hide it (`NPCID.cs:3766-3770`'s `Hide = true`), so
        // it never has an entry of its own (the Sleeping Angler precedent;
        // the banner fold agrees — `BannerSystem.cs:777-779` shares 141).
        NpcKind::ForceBubble => NpcKind::MartianOfficer,
        // W4-d37 — the NPCID 211-280 band's Hide=true exclusions (the
        // `try_entry_for_npc` folds above): 230 → Goldfish, 236 →
        // JungleCreeperWall, 239 → BloodCrawlerWall.
        NpcKind::GoldfishWalker => NpcKind::Goldfish,
        NpcKind::JungleCreeper => NpcKind::JungleCreeperWall,
        NpcKind::BloodCrawler => NpcKind::BloodCrawlerWall,
        // W4-d40: the bestiary credit folds (`ContentSamples.cs`;
        // the Hide=true variants have no own entry).
        NpcKind::ArmedZombie => NpcKind::Zombie,
        NpcKind::ArmedZombieEskimo => NpcKind::ZombieEskimo,
        NpcKind::ArmedZombiePincussion => NpcKind::PincushionZombie,
        NpcKind::ArmedZombieSlimed => NpcKind::SlimedZombie,
        NpcKind::ArmedZombieSwamp => NpcKind::SwampZombie,
        // W4-d40: the bestiary credit folds (`ContentSamples.cs`;
        // the Hide=true variants have no own entry).
        NpcKind::ArmedZombieTwiggy => NpcKind::TwiggyZombie,
        NpcKind::ArmedZombieCenx => NpcKind::FemaleZombie,
        // W4-d40: the bestiary credit folds (`ContentSamples.cs`;
        // the Hide=true variants have no own entry).
        NpcKind::BoneThrowingSkeleton => NpcKind::Skeleton,
        // W4-d40: the bestiary credit folds (`ContentSamples.cs`;
        // the Hide=true variants have no own entry).
        NpcKind::CultistDragonBody1 => NpcKind::CultistDragonHead,
        NpcKind::CultistDragonBody2 => NpcKind::CultistDragonHead,
        // W4-d40: the bestiary credit folds (`ContentSamples.cs`;
        // the Hide=true variants have no own entry).
        NpcKind::CultistDragonBody3 => NpcKind::CultistDragonHead,
        NpcKind::CultistDragonBody4 => NpcKind::CultistDragonHead,
        NpcKind::CultistDragonTail => NpcKind::CultistDragonHead,
        // W4-d40: the bestiary credit folds (`ContentSamples.cs`;
        // the Hide=true variants have no own entry).
        NpcKind::MothronEgg => NpcKind::Mothron,
        // W4-d42 - the Hide=true folds (`NPCID.cs`'s draw modifiers):
        // one credit per family (the SleepingGolfer precedent).
        NpcKind::BartenderUnconscious => NpcKind::DD2Bartender,
        // W4-d42 - the Hide=true folds (`NPCID.cs`'s draw modifiers):
        // one credit per family (the SleepingGolfer precedent).
        NpcKind::ArmedTorchZombie => NpcKind::TorchZombie,
        // W4-c4 merge (148 item 5): the walker's 593 credit folds onto
        // the GoldGoldfish 592 (`ContentSamples.cs:1049`) - c4's entry
        // landed, the interim own-row retired.
        NpcKind::GoldGoldfishWalker => NpcKind::GoldGoldfish,
        // W4-d42 - the Hide=true folds (`NPCID.cs`'s draw modifiers):
        // one credit per family (the SleepingGolfer precedent).
        // (merge-side drop, d37 tables: the fairy/balloon/dragonfly dups
        // 583-585/594/595-601 belong to d33 - their folds land with its
        // small-lanes splice; d42 keeps the waterfowl.)
        // W4-d42 - the Hide=true folds (`NPCID.cs`'s draw modifiers):
        // one credit per family (the SleepingGolfer precedent).
        NpcKind::Seagull2 => NpcKind::Seagull,
        // W4-d42 - the Hide=true folds (`NPCID.cs`'s draw modifiers):
        // one credit per family (the SleepingGolfer precedent).
        NpcKind::Grebe2 => NpcKind::Grebe,
        // W4-d42 - the Hide=true folds (`NPCID.cs`'s draw modifiers):
        // one credit per family (the SleepingGolfer precedent).
        NpcKind::BloodEelBody => NpcKind::BloodEelHead,
        NpcKind::BloodEelTail => NpcKind::BloodEelHead,
        // The dragonflies (W4-d33): the five Hide=true colours fold onto
        // the visible RedDragonfly 599 card — the kill credit
        // `ContentSamples.cs:1043-1047` (`NpcBestiaryCreditIdsByNpcNetIds`
        // [595/596/597/598/600] = [599]). The Gold 601 keeps its own card.
        NpcKind::BlackDragonfly
        | NpcKind::BlueDragonfly
        | NpcKind::GreenDragonfly
        | NpcKind::OrangeDragonfly
        | NpcKind::YellowDragonfly => NpcKind::RedDragonfly,
        // W4-c8 — the TruffleWormDigger rides the TruffleWorm's row — the
        // vanilla's bestiary draw modifiers hide it (`NPCID.cs:3714-3718`'s
        // `Hide = true`), so it folds onto the visible worm (the Force
        // Bubble precedent; its own ENTRIES entry + cs_id 375 stand for
        // the not-catchable friendly/immunity gate).
        NpcKind::TruffleWormDigger => NpcKind::TruffleWorm,
        // W4-c6 style-59 wiring: the blade's Hide=true draw modifiers
        // (`NPCID.cs:3398-3403`) — no entry of its own; the credit folds
        // onto the Pumpking (the ForceBubble/fishron-hazard precedent).
        // The populator DOES attach invasion-spawn info to entry 328
        // (`BestiaryDatabaseNPCsPopulator.cs:1655`) — the entry exists in
        // the vanilla DB but is hidden from the grid; the port's fold
        // keeps the credit on the boss row like every Hide=true rider.
        // (no PumpkingBlade fold: the credit id is its OWN 328 row;
        // `ContentSamples.cs:862-873` never remaps it and the port keeps
        // the GAP-3 ENTRIES 328 row for the d38 ladder witness.)
        // W4-f18 batch 2 — the Duck2 363 folds onto the Duck 362's row
        // (Hide=true, `NPCID.cs:3617-3622`; the try_entry twin above).
        NpcKind::Duck2 => NpcKind::Duck,
        // W4-f18 batch 3 — the DuckWhite2 365 / TruffleWormDigger 375 fold
        // onto their walker rows (the try_entry twin above).
        NpcKind::DuckWhite2 => NpcKind::DuckWhite,
        NpcKind::TruffleWormDigger => NpcKind::TruffleWorm,
        // W4-f18 batch 4 — the CultistArcherWhite 380 folds onto the
        // CultistArcherBlue 379 (the try_entry twin above).
        NpcKind::CultistArcherWhite => NpcKind::CultistArcherBlue,
        // W4-d36 E4: the Lihzahrd crawler 199 is Hide=true
        // (`NPCID.cs:2577-2582`) and its bestiary credit folds onto the 198
        // entry (`ContentSamples.cs:1052` — the 198 row is keyed on the 199
        // name) — one entry per family (the SleepingGolfer precedent).
        NpcKind::LihzahrdCrawler => NpcKind::Lihzahrd,
        other => other,
    };
    ENTRIES
        .iter()
        .find(|e| {
            e.kind == kind
                && match (e.variant, kind) {
                    (Some(v), NpcKind::Slime) => v == variant,
                    _ => true,
                }
        })
        .expect("every ported NPC kind has a bestiary entry")
}

/// `NPCKillsTracker`'s per-entry progress line — the kill count against the
/// full-unlock count (the `NPCKillCounterInfoElement` display data).
pub fn kill_progress(entry: &BestiaryEntryDef, kills: &KillTracker) -> (i32, i32) {
    (
        kills.get_kill_count(entry.credit_id),
        tr_core::bestiary::kills_needed_for(entry.net_id),
    )
}

/// One provider's evaluation. `entry_quick` is the entry factory's
/// boss-rule flag (`BestiaryEntry.cs:37-41`), ORed onto the Common
/// provider's own `quickUnlock` argument.
fn eval_gate(
    gate: crate::bestiary_data::Gate,
    entry_quick: bool,
    tracker: &WorldBestiary,
) -> UnlockState {
    use crate::bestiary_data::Gate;
    match gate {
        Gate::Common { credit_net, quick } => {
            // `CommonEnemyUICollectionInfoProvider.GetEntryUICollectionInfo`
            // (`:36-43`): the ladder over the CREDIT's kill count — the
            // fold rows read the boss's credit (`GetKillCountNeeded:21-34`
            // resolves the same credit's banner chain).
            let credit = credit_id_for_net(credit_net);
            let full = tr_core::bestiary::kills_needed_for(credit_net);
            get_unlock_state_by_kill_count(
                tracker.kills.get_kill_count(credit),
                entry_quick || quick,
                full,
            )
        }
        Gate::Town { credit_net } => {
            // `TownNPCUICollectionInfoProvider.cs:14-20`: chatted → 4.
            if tracker.was_chat_with(credit_id_for_net(credit_net)) {
                UnlockState::CanShowDropsWithDropRates
            } else {
                UnlockState::NotKnownAtAll
            }
        }
        Gate::Critter { credit_net } => {
            // `CritterUICollectionInfoProvider.cs:14-20`: sighted → 4.
            if tracker.was_seen_near_player(credit_id_for_net(credit_net)) {
                UnlockState::CanShowDropsWithDropRates
            } else {
                UnlockState::NotKnownAtAll
            }
        }
        Gate::GoldCritter { credit_net, peers } => {
            // `GoldCritterUICollectionInfoProvider.cs:21-75` (the W4-c8
            // census, folded onto the c37 gate table by the e23 compose):
            // max(own sight, the normal peers' sights) (`:23-37`), then
            // the any-gold-seen collection gate (`:42-52`).
            let sight = |net: i32| {
                // `GetUnlockStateForCritter` (`:68-75`).
                if tracker.was_seen_near_player(credit_id_for_net(net)) {
                    UnlockState::CanShowDropsWithDropRates
                } else {
                    UnlockState::NotKnownAtAll
                }
            };
            let mut state = sight(credit_net);
            for &peer in peers {
                state = state.max(sight(peer));
            }
            if state == UnlockState::NotKnownAtAll {
                return state; // `:42-45`
            }
            // `TryFindingOneGoldCritterThatIsAlreadyUnlocked` (`:56-66`):
            // any `NPCID.Sets.GoldCrittersCollection` member seen opens
            // the display; else the whole entry reads tier 0 (`:46-52`).
            let any_gold = crate::bestiary_data::GOLD_CRITTERS_COLLECTION
                .iter()
                .any(|&net| sight(net) > UnlockState::NotKnownAtAll);
            if any_gold {
                state
            } else {
                UnlockState::NotKnownAtAll
            }
        }
        Gate::Highest(gates) => {
            // `HighestOfMultipleUICollectionInfoProvider.cs:17-31`: the
            // max over the sub-providers (the entry flag rides each
            // Common half — the C# bakes it into the provider ctor).
            gates
                .iter()
                .map(|g| eval_gate(*g, entry_quick, tracker))
                .max()
                .unwrap_or(UnlockState::NotKnownAtAll)
        }
    }
}

/// `ContentSamples.NpcBestiaryCreditIdsByNpcNetIds[netId]`
/// (`ContentSamples.cs:862-873` + `ModifyNPCIds`): the port's roster rows
/// carry the credit ids verbatim; an id without a row (the unported
/// override targets) falls back to the raw net id's name lookup the same
/// way the roster does — `None` keeps the caller on the default ladder.
pub(crate) fn credit_id_for_net(net_id: i32) -> &'static str {
    ENTRIES
        .iter()
        .find(|e| e.net_id == net_id)
        .map(|e| e.credit_id)
        .unwrap_or("")
}

/// batch-J (e23/c37) gate-based provider dispatch, kept beside main's
/// kill-count [`unlock_state`] and the generic-sight [`unlock_state_world`]:
/// the data-driven `bestiary_data::gate` table is the C# populator's
/// override walk (`BestiaryDatabaseNPCsPopulator.cs:649-730`).
pub fn unlock_state_gate(entry: &BestiaryEntryDef, tracker: &WorldBestiary) -> UnlockState {
    let gate = crate::bestiary_data::gate(entry.net_id);
    // The generic sight provider covers critter rows the explicit gate table
    // routes as a plain `Common` ladder or does not list at all (e.g.
    // Maggot): the populator registers the `CountsAsACritter` sight provider
    // for those. Town/override/fold rows keep the dispatcher's provider (a
    // union with the kill ladder would wrongly unlock town rows on kills and
    // minions on their own credit).
    if let crate::bestiary_data::Gate::Common { credit_net, .. } = gate {
        if credit_net == entry.net_id && is_critter_entry(entry) {
            return critter_unlock_state(entry.credit_id, tracker);
        }
    }
    eval_gate(gate, entry.quick_unlock, tracker)
}

/// batch-J (e23/c37) completion over the gate providers (kept beside main's
/// kill-count [`completion_percent`] and [`completion_percent_world`]).
pub fn completion_percent_gate(tracker: &WorldBestiary) -> f32 {
    let total = vanilla_roster_len();
    if total == 0 {
        return 1.0;
    }
    let seen = ENTRIES
        .iter()
        .filter(|e| in_vanilla_bestiary_roster(e.net_id) && unlock_state_gate(e, tracker).known())
        .count();
    seen as f32 / total as f32
}

/// `Chest.BestiaryGirl_IsFairyTorchAvailable` (`Chest.cs:3544-3559`): the
/// Zoologist's Fairy Glowstick 4776 head row needs ALL THREE Fairy Critter
/// entries discovered — `DidDiscoverBestiaryEntry(585)` then `(584)` then
/// `(583)` (`:3561-3564`: `UnlockState > NotKnownAtAll_0`). The fairy
/// critters are `CountsAsACritter` (`NPC.cs:6887-6897` — lifeMax 5, damage
/// 0, `NPC.cs:16583-16607`), so the automated populator registers them
/// with the CRITTER provider (`BestiaryDatabaseNPCsPopulator.cs:851-860`)
/// whose unlock reads the SIGHTS tracker, not kills
/// (`CritterUICollectionInfoProvider.cs:15-21`:
/// `Sights.GetWasNearbyBefore(creditId)` → tier 4, else 0). The port has
/// no fairy-critter NPC kinds yet, so the three credit ids
/// (`NPCID.cs:11843-11847` = the `NPCID.Search` names) read the sights set
/// directly; the gate stays closed until the critter-sighting wiring
/// lands (the recorded deviation — the vanilla AI_112 nearby check,
/// `NPC.cs:48642-48646`, is unported).
pub(crate) fn fairy_torch_available(bestiary: &tr_core::bestiary::WorldBestiary) -> bool {
    ["FairyCritterBlue", "FairyCritterGreen", "FairyCritterPink"]
        .iter()
        .all(|id| bestiary.was_seen_near_player(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bestiary_stat_card_applies_the_populator_adjustments() {
        // `NPCStatsReportInfoElement.OnRefreshStats` (`BestiaryDatabaseNPCsPopulator.
        // cs:654-667`, `:757-771`): EoW HP × the normal 65 segments; the
        // Dutchman 4 × the cannon's HP. K6-13.
        let eow = ENTRIES
            .iter()
            .find(|e| e.net_id == 13)
            .expect("the Eater of Worlds entry");
        let raw = crate::npc::entry_stats(eow.kind, SlimeVariant::Blue);
        assert_eq!(bestiary_stats(eow).hp, raw.hp * 65);
        let dutch = ENTRIES
            .iter()
            .find(|e| e.net_id == 491)
            .expect("the Flying Dutchman entry");
        let raw = crate::npc::entry_stats(dutch.kind, SlimeVariant::Blue);
        let cannon = crate::npc::entry_stats(NpcKind::FlyingDutchmanCannon, SlimeVariant::Blue);
        assert_eq!(bestiary_stats(dutch).hp, 4 * cannon.hp);
        assert_ne!(bestiary_stats(dutch).hp, raw.hp);
        // Only HP moves; the other card rows stay the SetDefaults values.
        assert_eq!(bestiary_stats(dutch).damage, raw.damage);
        assert_eq!(bestiary_stats(dutch).defense, raw.defense);
        // A plain enemy keeps the raw rows byte-for-byte.
        let zombie = ENTRIES
            .iter()
            .find(|e| e.net_id == 3)
            .expect("the Zombie entry");
        let raw = crate::npc::entry_stats(zombie.kind, SlimeVariant::Blue);
        let card = bestiary_stats(zombie);
        assert_eq!((card.hp, card.damage, card.defense), (raw.hp, raw.damage, raw.defense));
        assert_eq!(card.value, raw.value);
    }

    /// W4-c8 sweep — the critter entries unlock on SIGHT, not kills
    /// (`CritterUICollectionInfoProvider.cs:14-20`): no sight → tier 0
    /// even with 50 kills; one sight → tier 4 outright with ZERO kills.
    /// W4-c8 final: the nine-kind slice stays pinned (the generic gate
    /// now also covers the Goldfish — its own witness below).
    /// WRITTEN, NOT RUN (code-only mode).
    #[test]
    fn w4_c8_the_critter_entries_unlock_on_sight_not_kills() {
        let mut bestiary = WorldBestiary::new();
        let crawler_entries: Vec<&BestiaryEntryDef> = ENTRIES
            .iter()
            .filter(|e| {
                is_critter_entry(e)
                    && matches!(
                        e.kind,
                        NpcKind::Worm
                            | NpcKind::TruffleWorm
                            | NpcKind::TruffleWormDigger
                            | NpcKind::GoldWorm
                            | NpcKind::EnchantedNightcrawler
                            | NpcKind::Grubby
                            | NpcKind::Sluggy
                            | NpcKind::Buggy
                            | NpcKind::Maggot
                    )
            })
            .collect();
        assert_eq!(crawler_entries.len(), 9, "the nine crawler rows");
        let crawler_entries: Vec<&BestiaryEntryDef> = crawler_entries
            .into_iter()
            .filter(|e| e.kind != NpcKind::GoldWorm)
            .collect();
        assert_eq!(crawler_entries.len(), 8, "the eight non-gold crawler rows");
        for e in &crawler_entries {
            // Kills alone never unlock a critter entry.
            for _ in 0..50 {
                bestiary.kills.register_kill(e.credit_id);
            }
            assert_eq!(
                unlock_state_world(e, &bestiary),
                UnlockState::NotKnownAtAll,
                "{} — kills do not unlock",
                e.credit_id
            );
        }
        // One sight unlocks tier 4 outright (no kill tiers).
        bestiary.set_was_seen_directly("Maggot");
        let maggot = crawler_entries.iter().find(|e| e.credit_id == "Maggot").unwrap();
        assert_eq!(
            unlock_state_world(maggot, &bestiary),
            UnlockState::CanShowDropsWithDropRates,
            "606 — one sight is tier 4 (:18)"
        );
        // The other entries stay locked (per-credit sights).
        let worm = crawler_entries.iter().find(|e| e.credit_id == "Worm").unwrap();
        assert_eq!(unlock_state_world(worm, &bestiary), UnlockState::NotKnownAtAll);
        // A non-critter entry keeps the kill provider (the BlueSlime row).
        let slime = &ENTRIES[0];
        bestiary.kills.register_kill(slime.credit_id);
        assert!(unlock_state_world(slime, &bestiary).known(), "the kill provider stands");
    }

    /// W4-c8 sweep — the GoldWorm's gold provider
    /// (`GoldCritterUICollectionInfoProvider.cs:21-75`): the state is
    /// max(own sight, the 357 peer's sight) — the populator's peer list
    /// `{448: [357]}` (`BestiaryDatabaseNPCsPopulator.cs:715`) — but the
    /// entry stays tier 0 until ANY gold-critter-collection member has
    /// been seen (`:46-52`). WRITTEN, NOT RUN.
    #[test]
    fn w4_c8_the_gold_worm_entry_gates_on_any_gold_critter_seen() {
        let mut bestiary = WorldBestiary::new();
        let gold = ENTRIES.iter().find(|e| e.kind == NpcKind::GoldWorm).unwrap();
        // Nothing seen: locked.
        assert_eq!(unlock_state_world(gold, &bestiary), UnlockState::NotKnownAtAll);
        // The NORMAL peer's sight alone is not enough — the collection
        // gate holds the entry at 0 (the C# :46-52 early return).
        bestiary.set_was_seen_directly("Worm");
        assert_eq!(
            unlock_state_world(gold, &bestiary),
            UnlockState::NotKnownAtAll,
            "357 seen but no gold critter — the gate holds"
        );
        // ANY gold-collection member seen opens the gate; the 357 peer
        // sight then carries the state to tier 4 (the max, :23-37).
        bestiary.set_was_seen_directly("GoldBunny");
        assert_eq!(
            unlock_state_world(gold, &bestiary),
            UnlockState::CanShowDropsWithDropRates,
            "the peer sight + any gold seen = tier 4"
        );
        // The own sight alone also unlocks (max picks it, gate passes).
        let mut b2 = WorldBestiary::new();
        b2.set_was_seen_directly("GoldWorm");
        assert_eq!(
            unlock_state_world(gold, &b2),
            UnlockState::CanShowDropsWithDropRates
        );
        // A non-peer gold member's sight does NOT carry the state — the
        // gate opens but max(own, 357) is still 0.
        let mut b3 = WorldBestiary::new();
        b3.set_was_seen_directly("GoldFrog");
        assert_eq!(
            unlock_state_world(gold, &b3),
            UnlockState::NotKnownAtAll,
            "the gate opens but neither 448 nor 357 was seen"
        );
    }

    /// W4-c8 sweep — the completion fraction rides the sight-aware
    /// dispatch: a critter sight moves the bar exactly like a kill of a
    /// non-critter entry. WRITTEN, NOT RUN.
    #[test]
    fn w4_c8_the_completion_counts_critter_sights() {
        let mut bestiary = WorldBestiary::new();
        assert_eq!(completion_percent_world(&bestiary), 0.0);
        bestiary.set_was_seen_directly("Maggot");
        assert_eq!(
            completion_percent_world(&bestiary),
            1.0 / vanilla_roster_len() as f32,
            "one critter sight moves the bar"
        );
        // The kill-only form does NOT see the sight (the two forms
        // differ exactly on the critter rows).
        assert_eq!(completion_percent(&bestiary.kills), 0.0);
    }

    /// K6-26 — the completion denominator is the full vanilla 546-row
    /// roster (`database.Entries`), and the numerator drops the port's
    /// hidden catalog rows. `ContentSamples.NpcBestiarySortingId` carries
    /// 546 keys (`bestiary_sorting_ids.rs`); the hidden boss-part ids
    /// (BurningSphere 25, ChaosBall 30, WallofFleshEye 114, …) are absent
    /// from it (`NPCBestiaryDrawOffset.Hide` → `GetSortedBestiaryEntriesList`
    /// removes them, `ContentSamples.cs:771`).
    #[test]
    fn k6_26_the_completion_denominator_is_the_full_vanilla_roster() {
        assert_eq!(
            vanilla_roster_len(),
            546,
            "the decompiled 1.4.5.8 bestiary roster"
        );
        // A hidden catalog row (BurningSphere 25) is NOT a vanilla entry:
        // killing it must not move the bar.
        let hidden = ENTRIES
            .iter()
            .find(|e| e.net_id == 25)
            .expect("the port catalog carries BurningSphere");
        assert!(!in_vanilla_bestiary_roster(hidden.net_id));
        let mut b = WorldBestiary::new();
        b.kills.register_kill(hidden.credit_id);
        assert_eq!(completion_percent_world(&b), 0.0, "hidden row excluded");
        assert_eq!(completion_percent(&b.kills), 0.0, "hidden row excluded");
        // A real roster row (BlueSlime 1) moves the bar by exactly 1/546.
        let slime = ENTRIES.iter().find(|e| e.net_id == 1).unwrap();
        assert!(in_vanilla_bestiary_roster(slime.net_id));
        b.kills.register_kill(slime.credit_id);
        assert_eq!(completion_percent(&b.kills), 1.0 / 546.0);
        // The narrowed catalog cannot cover the whole roster: some vanilla
        // rows are still unported (the I10/G data gap), so max < 1.
        let shared = ENTRIES
            .iter()
            .filter(|e| in_vanilla_bestiary_roster(e.net_id))
            .count();
        assert!(shared < vanilla_roster_len());
        assert!(shared < ENTRIES.len(), "hidden rows are filtered out");
    }

    /// W4-c8 final — the GENERIC critter gate
    /// (`NPC.CountsAsACritter`, `NPC.cs:6887-6897`): every ported
    /// 5-HP/0-dmg kind auto-rides the sight provider — the Goldfish 55
    /// (the c4 lane's row, the sweep's recorded follow-up) now unlocks
    /// on sight like the crawlers, and the DD2 lane portal 549 (raw
    /// gate passes but Hide=true → no C# entry, `NPCID.cs:4910-4915`)
    /// keeps the kill provider. The cross-lane contract: c7/c9/c10/e26
    /// kinds are 5-HP/0-dmg in the C# (`NPC.cs:13601-13655` etc.) —
    /// once rowed they pass this gate with NO provider wiring.
    /// WRITTEN, NOT RUN (code-only mode).
    #[test]
    fn w4_c8_final_the_generic_critter_gate_covers_the_goldfish() {
        // The raw gate: the nine crawlers + the Goldfish pass; the
        // hostile/bulky kinds never do.
        for kind in [
            NpcKind::Worm,
            NpcKind::TruffleWorm,
            NpcKind::TruffleWormDigger,
            NpcKind::GoldWorm,
            NpcKind::EnchantedNightcrawler,
            NpcKind::Grubby,
            NpcKind::Sluggy,
            NpcKind::Buggy,
            NpcKind::Maggot,
            NpcKind::Goldfish,
        ] {
            assert!(counts_as_a_critter(kind), "{kind:?} is a critter");
        }
        for kind in [
            NpcKind::Zombie,       // 45 HP / 14 dmg
            NpcKind::Piranha,      // 30 HP / 25 dmg
            NpcKind::ForceBubble,  // 1000 HP (0 dmg alone is not enough)
            NpcKind::DetonatingBubble, // 1 HP but 100 dmg
            NpcKind::FungiSpore,   // 1 HP but 80 dmg
        ] {
            assert!(!counts_as_a_critter(kind), "{kind:?} is NOT a critter");
        }
        // The Goldfish entry dispatches to the sight provider now.
        let fish = ENTRIES.iter().find(|e| e.kind == NpcKind::Goldfish).unwrap();
        assert!(is_critter_entry(fish));
        let mut bestiary = WorldBestiary::new();
        for _ in 0..50 {
            bestiary.kills.register_kill("Goldfish");
        }
        assert_eq!(
            unlock_state_world(fish, &bestiary),
            UnlockState::NotKnownAtAll,
            "55 — kills do not unlock the critter row"
        );
        bestiary.set_was_seen_directly("Goldfish");
        assert_eq!(
            unlock_state_world(fish, &bestiary),
            UnlockState::CanShowDropsWithDropRates,
            "55 — one sight is tier 4"
        );
        // The 549 lane portal: raw gate true, Hide exclusion — the kill
        // provider stands (the ForceBubble precedent).
        assert!(counts_as_a_critter(NpcKind::DD2LanePortal));
        let portal = ENTRIES
            .iter()
            .find(|e| e.kind == NpcKind::DD2LanePortal)
            .unwrap();
        assert!(!is_critter_entry(portal), "549 Hide — no critter entry");
        let mut b2 = WorldBestiary::new();
        b2.set_was_seen_directly("DD2LanePortal");
        assert_eq!(
            unlock_state_world(portal, &b2),
            UnlockState::NotKnownAtAll,
            "a sight does not unlock the kill-provider row"
        );
    }

    /// W4-c8 final — the gold set census: the 14-member collection
    /// matches `NPCID.cs:10121-10125` verbatim and every collection id
    /// opens the gate (the `TryFindingOneGoldCritterThatIsAlreadyUnlocked`
    /// loop `:56-66`); the peer table carries all 13 registrations
    /// (`BestiaryDatabaseNPCsPopulator.cs:703-716`) — 593 is collection-
    /// only (no gold provider, the plain critter row). Each member's
    /// sight + the GoldWorm's own sight unlocks 448 — proving the gate
    /// reads the WHOLE set, not just 448's own id. WRITTEN, NOT RUN.
    #[test]
    fn w4_c8_final_the_gold_collection_is_the_full_fourteen() {
        let gold = ENTRIES.iter().find(|e| e.kind == NpcKind::GoldWorm).unwrap();
        // The collection: the C# list order (443/442/592/593/444/601/
        // 445/446/605/447/627/613/448/539) as credit ids.
        let collection = [
            ("GoldBunny", 443u16),
            ("GoldBird", 442),
            ("GoldGoldfish", 592),
            ("GoldGoldfishWalker", 593),
            ("GoldButterfly", 444),
            ("GoldDragonfly", 601),
            ("GoldFrog", 445),
            ("GoldGrasshopper", 446),
            ("GoldLadyBug", 605),
            ("GoldMouse", 447),
            ("GoldSeahorse", 627),
            ("GoldWaterStrider", 613),
            ("GoldWorm", 448),
            ("SquirrelGold", 539),
        ];
        for (credit, _net) in collection {
            let mut b = WorldBestiary::new();
            // The member seen + the GoldWorm itself seen: gate opens,
            // max(own, 357) = tier 4.
            b.set_was_seen_directly(credit);
            b.set_was_seen_directly("GoldWorm");
            assert_eq!(
                unlock_state_world(gold, &b),
                UnlockState::CanShowDropsWithDropRates,
                "{credit} opens the collection gate"
            );
        }
        // The peer table: 13 rows, 593 absent (collection-only), the
        // 539 squirrel the one two-peer row.
        assert_eq!(GOLD_PEER_TABLE.len(), 13);
        assert!(!GOLD_PEER_TABLE.iter().any(|(net, _)| *net == 593));
        let squirrel = GOLD_PEER_TABLE.iter().find(|(net, _)| *net == 539).unwrap();
        assert_eq!(squirrel.1, &["Squirrel", "SquirrelRed"]);
        // The ported gold row (448) dispatches through the table; a
        // non-table critter (357) does not gate on the collection.
        let worm = ENTRIES.iter().find(|e| e.kind == NpcKind::Worm).unwrap();
        let mut b3 = WorldBestiary::new();
        b3.set_was_seen_directly("Worm");
        assert_eq!(
            unlock_state_world(worm, &b3),
            UnlockState::CanShowDropsWithDropRates,
            "357 is the plain critter provider — no gold gate"
        );
    }

    #[test]
    fn every_ported_kind_maps_to_its_entry() {
        for kind in [
            NpcKind::Slime,
            NpcKind::DemonEye,
            NpcKind::WanderingEye,
            NpcKind::Zombie,
            NpcKind::KingSlime,
        ] {
            for variant in [
                SlimeVariant::Blue,
                SlimeVariant::Green,
                SlimeVariant::Pinky,
                SlimeVariant::Baby,
                SlimeVariant::Black,
                SlimeVariant::Purple,
                SlimeVariant::Red,
                SlimeVariant::Yellow,
            ] {
                let entry = entry_for_npc(kind, variant);
                if kind == NpcKind::Slime {
                    assert_eq!(entry.variant, Some(variant));
                }
                assert_eq!(entry.kind, kind);
            }
        }
        // The credit ids are unique (`ContentSamples`' dictionary keys).
        let mut ids: Vec<_> = ENTRIES.iter().map(|e| e.credit_id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), ENTRIES.len());
    }

    /// The town pets (`NPCID.Sets.IsTownPet`, `NPCID.cs:10118`) resolve to
    /// their own rows — the populator's `AddTownNPCs_Manual` pass registers
    /// all eleven (`BestiaryDatabaseNPCsPopulator.cs:833-843`) and the credit
    /// id is `NPCID.Search.GetName(netId)` (`ContentSamples.cs:868-870`).
    #[test]
    fn the_town_pet_kinds_carry_their_bestiary_rows() {
        for (kind, net, credit, name) in [
            (NpcKind::TownDog, 638i32, "TownDog", "Town Dog"),
            (NpcKind::TownCat, 637, "TownCat", "Town Cat"),
            (NpcKind::TownBunny, 656, "TownBunny", "Town Bunny"),
            (NpcKind::TownSlimeBlue, 670, "TownSlimeBlue", "Nerdy Slime"),
            (NpcKind::TownSlimeGreen, 678, "TownSlimeGreen", "Cool Slime"),
            (NpcKind::TownSlimeOld, 679, "TownSlimeOld", "Elder Slime"),
            (
                NpcKind::TownSlimePurple,
                680,
                "TownSlimePurple",
                "Clumsy Slime",
            ),
            (
                NpcKind::TownSlimeRainbow,
                681,
                "TownSlimeRainbow",
                "Diva Slime",
            ),
            (NpcKind::TownSlimeRed, 682, "TownSlimeRed", "Surly Slime"),
            (
                NpcKind::TownSlimeYellow,
                683,
                "TownSlimeYellow",
                "Mystic Slime",
            ),
            (
                NpcKind::TownSlimeCopper,
                684,
                "TownSlimeCopper",
                "Squire Slime",
            ),
        ] {
            let entry = entry_for_npc(kind, SlimeVariant::Blue);
            assert_eq!(entry.kind, kind);
            assert_eq!(entry.net_id, net, "{kind:?} net id");
            assert_eq!(entry.credit_id, credit, "{kind:?} credit id");
            assert_eq!(entry.name, name, "{kind:?} name");
            assert!(!entry.quick_unlock, "{kind:?} is not a boss row");
            assert_eq!(crate::bestiary_data::rarity_stars(entry), 3);
        }
    }

    #[test]
    fn the_mothron_egg_resolves_through_its_own_row_but_credits_mothron() {
        // W4-d40 seal witness (WRITTEN NOT RUN — code-only): the g61
        // research/273 §3 478-resolution-gap fix — the Hide=true egg
        // (`NPCID.cs:4405-4410`) carries an own ENTRIES row so
        // `kind_from_net_id(478)` resolves (the g8 VampireBat precedent),
        // while the credit fold keeps `entry_for_npc` on Mothron's row.
        let (kind, _) = crate::npc::kind_from_net_id(478)
            .expect("the egg's own row resolves the net id");
        assert_eq!(kind, NpcKind::MothronEgg);
        let entry = entry_for_npc(NpcKind::MothronEgg, SlimeVariant::Blue);
        assert_eq!(entry.net_id, 477, "the credit folds onto Mothron");
        assert_eq!(entry.credit_id, "Mothron");
        // The spawn keeps its own row (the Transform(479) target).
        let (kind, _) = crate::npc::kind_from_net_id(479).expect("the spawn row");
        assert_eq!(kind, NpcKind::MothronSpawn);
    }

    #[test]
    fn the_frost_trio_credit_ids_follow_the_vanilla_npc_names() {
        // `ContentSamples.cs:868-870`: the bestiary credit id is
        // `NPCID.Search.GetName(netID)` — net 144 is `MisterStabby` and
        // net 145 is `SnowBalla` (`NPCID.cs:10965`/`:10967`), whatever
        // the port's kind names call them.
        let stabby = entry_for_npc(NpcKind::SnowBalla, SlimeVariant::Blue);
        assert_eq!(stabby.net_id, 144);
        assert_eq!(stabby.credit_id, "MisterStabby");
        assert_eq!(stabby.name, "Mister Stabby");
        let balla = entry_for_npc(NpcKind::MysterySnowman, SlimeVariant::Blue);
        assert_eq!(balla.net_id, 145);
        assert_eq!(balla.credit_id, "SnowBalla");
        assert_eq!(balla.name, "Snow Balla");
        let gangsta = entry_for_npc(NpcKind::SnowmanGangsta, SlimeVariant::Blue);
        assert_eq!(gangsta.net_id, 143);
        assert_eq!(gangsta.credit_id, "SnowmanGangsta");
    }

    #[test]
    fn the_tiers_climb_with_kills() {
        let mut kills = KillTracker::new();
        let blue = &ENTRIES[0];
        assert_eq!(unlock_state(blue, &kills), UnlockState::NotKnownAtAll);
        kills.register_kill("BlueSlime");
        assert_eq!(unlock_state(blue, &kills), UnlockState::CanShowPortraitOnly);
        for _ in 0..9 {
            kills.register_kill("BlueSlime");
        }
        assert_eq!(unlock_state(blue, &kills), UnlockState::CanShowStats);
        // Pinky needs only 25 for the full reveal.
        let pinky = &ENTRIES[2];
        for _ in 0..25 {
            kills.register_kill("Pinky");
        }
        assert_eq!(
            unlock_state(pinky, &kills),
            UnlockState::CanShowDropsWithDropRates
        );
        // The boss quick-unlocks on the first kill. (Index 11 since the
        // S1-D-3ff roster inserted MotherSlime at its vanilla-net-id slot.)
        let king = &ENTRIES[11];
        assert_eq!(king.quick_unlock, true);
        kills.register_kill("KingSlime");
        assert_eq!(
            unlock_state(king, &kills),
            UnlockState::CanShowDropsWithDropRates
        );
    }

    /// W4-d38 FINAL (research/293 §8) — the 35 kinds' unlock ladders match
    /// the C# banner chain: `GetKillCountNeeded`
    /// (`CommonEnemyUICollectionInfoProvider.cs:21-34`) =
    /// `KillsToBanner[BannerToItem(NPCtoBanner(BannerID()))]`
    /// (`BannerSystem.cs:341/:403`, `ItemID.cs:1303-1304`). Mechanically
    /// re-derived by `tools/_d38_final_unlock.py` (all 35 chains agree):
    /// 290 Paladin is the ONE non-default ladder (banner 149 → item 2958 →
    /// 25 kills, tiers 1/5/12/25); every other kind rides the default 50
    /// (tiers 1/10/25/50). The 6 critters' COMPUTED ladder is pinned here
    /// too — their vanilla provider is sight-based
    /// (`CritterUICollectionInfoProvider.cs:14-20`, GAP-1 in research/293
    /// §8, a pre-existing base-wide gap the wiring round owns), so this
    /// witness pins the port's CURRENT behavior, not the vanilla tier.
    /// W4-c37: the whole roster reads UNKNOWN on a fresh world — the
    /// research/30 #4 witness (the old default-0 denominator reported
    /// tier 4 for 164 of the entries with zero kills).
    #[test]
    fn w4_d38_final_the_unlock_ladders_match_the_banner_chain() {
        use crate::npc::NpcKind as K;
        let d38 = [
            K::RaggedCaster, K::RaggedCasterOpenCoat, K::Necromancer,
            K::NecromancerArmored, K::DiabolistRed, K::DiabolistWhite,
            K::BoneLee, K::GiantCursedSkull, K::Paladin, K::SkeletonSniper,
            K::TacticalSkeleton, K::SkeletonCommando, K::AngryBonesBig,
            K::AngryBonesBigMuscle, K::AngryBonesBigHelmet, K::BirdBlue,
            K::BirdRed, K::Squirrel, K::Mouse, K::Raven, K::SlimeMasked,
            K::BunnySlimed, K::HoppinJack, K::Ghost, K::DemonEyeOwl,
            K::DemonEyeSpaceship, K::SkeletonTopHat, K::SkeletonAstonaut,
            K::SkeletonAlien, K::PumpkingBlade, K::SlimeRibbonWhite,
            K::SlimeRibbonYellow, K::SlimeRibbonGreen, K::SlimeRibbonRed,
            K::BunnyXmas,
        ];
        assert_eq!(d38.len(), 35);
        for kind in d38 {
            let e = entry_for_npc(kind, SlimeVariant::Blue);
            // protocol == vanilla (research/293 §9, the 108 corridor).
            assert_eq!(e.net_id, kind.cs_id() as i32, "{kind:?}");
            // No boss / ShouldBeCountedAsBossForBestiary member in the band
            // (`NPCID.cs:10481` = {517,422,507,493,13,664}).
            assert!(!e.quick_unlock, "{kind:?}");
            let full = tr_core::bestiary::kills_needed_for(e.net_id);
            let want = if kind == K::Paladin { 25 } else { 50 };
            assert_eq!(full, want, "{kind:?} full kill count");
            // The tier ladder at the exact thresholds (the C#'s integer
            // half/fifth, `CommonEnemyUICollectionInfoProvider.cs:53-54`).
            let mut kills = KillTracker::new();
            assert_eq!(unlock_state(e, &kills), UnlockState::NotKnownAtAll);
            kills.set_kill_count_directly(e.credit_id, 1);
            assert_eq!(unlock_state(e, &kills), UnlockState::CanShowPortraitOnly);
            kills.set_kill_count_directly(e.credit_id, full / 5);
            assert_eq!(unlock_state(e, &kills), UnlockState::CanShowStats);
            kills.set_kill_count_directly(e.credit_id, full / 2);
            assert_eq!(unlock_state(e, &kills), UnlockState::CanShowDropsWithoutDropRates);
            kills.set_kill_count_directly(e.credit_id, full);
            assert_eq!(unlock_state(e, &kills), UnlockState::CanShowDropsWithDropRates);
        }
        // The 6 critters (`CountsAsACritter`, `NPC.cs:6887-6897`: lifeMax 5
        // + damage 0) — their entries exist on the kill ladder today
        // (GAP-1: vanilla's sight → tier 4 provider is unwired).
        for kind in [K::BirdBlue, K::BirdRed, K::Squirrel, K::Mouse,
                     K::BunnySlimed, K::BunnyXmas] {
            let e = entry_for_npc(kind, SlimeVariant::Blue);
            let kills = KillTracker::new();
            assert_eq!(unlock_state(e, &kills), UnlockState::NotKnownAtAll,
                "{kind:?}: the port needs kills where vanilla needs a sighting");
        }
        // 328 PumpkingBlade: the vanilla draw modifiers Hide it
        // (`NPCID.cs`'s row, ported verbatim) — the populator's
        // `GetExclusions` (`BestiaryDatabaseNPCsPopulator.cs:870-886`)
        // gives it NO entry; the port's extra row is GAP-3 (research/293
        // §8), pinned here so the wiring-round drop is a deliberate edit.
        assert!(crate::ui::bestiary_draw_offsets::get(328).unwrap().hide);
        assert!(ENTRIES.iter().any(|e| e.net_id == 328),
            "GAP-3: the port carries the Hide kind's entry (vanilla has none)");
    }

    /// W4-c37: the whole roster reads UNKNOWN on a fresh world — the
    /// research/30 #4 witness (the old default-0 denominator reported
    /// tier 4 for 164 of the entries with zero kills).
    #[test]
    fn w4_c37_a_fresh_world_knows_nothing() {
        let tracker = WorldBestiary::new();
        for e in ENTRIES {
            assert_eq!(
                unlock_state_gate(e, &tracker),
                UnlockState::NotKnownAtAll,
                "{} must start locked",
                e.credit_id
            );
        }
        assert_eq!(completion_percent_gate(&tracker), 0.0);
    }

    /// W4-c37: the Skeletron head's Highest-of-two
    /// (`BestiaryDatabaseNPCsPopulator.cs:677`): the Clothier's chat OR
    /// the head's own quick-unlock kill.
    #[test]
    fn w4_c37_skeletron_unlocks_by_chat_or_kill() {
        let head = ENTRIES.iter().find(|e| e.net_id == 35).unwrap();
        let mut by_chat = WorldBestiary::new();
        by_chat.set_was_chat_with_directly("Clothier");
        assert_eq!(
            unlock_state_gate(head, &by_chat),
            UnlockState::CanShowDropsWithDropRates
        );
        let mut by_kill = WorldBestiary::new();
        by_kill.kills.register_kill("SkeletronHead");
        assert_eq!(
            unlock_state_gate(head, &by_kill),
            UnlockState::CanShowDropsWithDropRates
        );
        assert_eq!(
            unlock_state_gate(head, &WorldBestiary::new()),
            UnlockState::NotKnownAtAll
        );
    }

    /// W4-c37: the boss-rule flag census — every `SetDefaults` boss and
    /// every `ShouldBeCountedAsBossForBestiary` id in the roster carries
    /// `quick_unlock: true`; the non-boss enemies carry false
    /// (`BestiaryEntry.cs:37-41`). The DD2 mini-boss overrides
    /// (`BestiaryDatabaseNPCsPopulator.cs:679-682`) ride the gate table,
    /// not the factory flag.
    #[test]
    fn w4_c37_the_boss_flag_matches_the_csharp_boss_rows() {
        for e in ENTRIES {
            let boss = crate::bestiary_data::set_defaults_boss(e.net_id)
                || crate::bestiary_data::counted_as_boss_for_bestiary(e.net_id);
            assert_eq!(e.quick_unlock, boss, "{} boss flag", e.credit_id);
        }
    }

    /// W4-c37: the critter rows ride the SIGHT provider
    /// (`CritterUICollectionInfoProvider.cs:14-20`) — the Goldfish 55 and
    /// the Etherian Portal 549 (`CountsAsACritter`, `NPC.cs:6887-6897`).
    #[test]
    fn w4_c37_the_critter_rows_unlock_by_sight() {
        let mut tracker = WorldBestiary::new();
        let fish = ENTRIES.iter().find(|e| e.net_id == 55).unwrap();
        tracker.kills.register_kill("Goldfish");
        assert_eq!(unlock_state_gate(fish, &tracker), UnlockState::NotKnownAtAll);
        tracker.set_was_seen_directly("Goldfish");
        assert_eq!(
            unlock_state_gate(fish, &tracker),
            UnlockState::CanShowDropsWithDropRates
        );
    }

    /// W4-c37: the minion folds read the BOSS's credit with quick-unlock
    /// (`BestiaryDatabaseNPCsPopulator.cs:683-702`) — one Creeper kill
    /// credits BrainofCthulhu, and the Creeper's own entry jumps to 4.
    #[test]
    fn w4_c37_the_minion_folds_read_the_boss_credit() {
        let mut tracker = WorldBestiary::new();
        let creeper = ENTRIES.iter().find(|e| e.net_id == 267).unwrap();
        let brain = ENTRIES.iter().find(|e| e.net_id == 266).unwrap();
        tracker.kills.register_kill("BrainofCthulhu");
        assert_eq!(
            unlock_state_gate(creeper, &tracker),
            UnlockState::CanShowDropsWithDropRates
        );
        assert_eq!(
            unlock_state_gate(brain, &tracker),
            UnlockState::CanShowDropsWithDropRates
        );
        // A kill under the minion's OWN credit does nothing (the C#
        // provider reads the boss's persistent id).
        let mut t2 = WorldBestiary::new();
        t2.kills.register_kill("Creeper");
        assert_eq!(unlock_state_gate(creeper, &t2), UnlockState::NotKnownAtAll);
    }

    /// W4-c37: the override table beats the formula - the Eater of Worlds
    /// head's bulk would read 5, the `FillNpcRarities` row pins 3
    /// (`ContentSamples.cs:1239`); the Eternia Crystal's fresh-Main sample
    /// (1000 HP / 14 defense / 0 damage, `NPC.cs:16000-16005`) reads
    /// 0+14+1000/4 = 264 -> +1.5 -> 2.5 truncates to 2. It rides NO
    /// `FillNpcRarities` override (`ContentSamples.cs:1106-1242` has no
    /// 548 row; the star census below pins (548, 2)).
    #[test]
    fn w4_c37_the_override_rows_beat_the_formula() {
        let eow = ENTRIES.iter().find(|e| e.net_id == 13).unwrap();
        assert_eq!(crate::bestiary_data::rarity_stars(eow), 3);
        let crystal = ENTRIES.iter().find(|e| e.net_id == 548).unwrap();
        assert_eq!(crate::bestiary_data::rarity_stars(crystal), 2);
        // The Lava Slime's sample keeps the non-remix 50/15/10 row
        // (`NPC.cs:9518-9523`) -> 1 star, same as the remix row's result.
        let lava = ENTRIES.iter().find(|e| e.net_id == 59).unwrap();
        assert_eq!(crate::bestiary_data::rarity_stars(lava), 1);
        // The 170/180/171 trio rides the 3-star row, not the 2-star one
        // (`ContentSamples.cs:1194-1196`).
        assert_eq!(crate::bestiary_data::stars_override(170), Some(3));
        assert_eq!(crate::bestiary_data::stars_override(180), Some(3));
        assert_eq!(crate::bestiary_data::stars_override(171), Some(3));
        // The seven rows the first data pass dropped are back.
        for id in [47, 57, 168, 464, 465, 470] {
            assert_eq!(crate::bestiary_data::stars_override(id), Some(3));
        }
        assert_eq!(crate::bestiary_data::stars_override(301), Some(2));
    }

    /// W4-c37: the whole-roster star census — every entry's
    /// `NpcBestiaryRarityStars` value, derived from the C# (`FillNpcRarities`
    /// override rows `ContentSamples.cs:1106-1242` first, else the
    /// `GetNPCBestiaryRarityStarsCount` formula over the Classic
    /// `SetDefaults` sample with the fresh-Main progression flags false).
    /// 341 rows: 79x1 / 162x2 / 66x3 / 23x4 / 11x5 (the merge appended the W4
    /// kinds' rows; the eleven town pets ride the manual town pass, the
    /// Ladybug pair the automated critter/gold passes, the Lihzahrd/Icy
    /// Merman the automated enemy pass).
    #[test]
    fn w4_c37_the_star_census() {
        const EXPECTED: &[(i32, i32)] = &[
            (1, 1), // BlueSlime
            (-3, 1), // GreenSlime
            (-4, 4), // Pinky
            (-5, 1), // BabySlime
            (-6, 1), // BlackSlime
            (-7, 1), // PurpleSlime
            (-8, 1), // RedSlime
            (-9, 3), // YellowSlime
            (2, 1), // DemonEye
            (3, 1), // Zombie
            (16, 2), // MotherSlime
            (50, 2), // KingSlime
            (4, 2), // EyeofCthulhu
            (52, 5), // DoctorBones
            (53, 5), // TheGroom
            (59, 1), // LavaSlime
            (71, 4), // DungeonSlime
            (81, 2), // CorruptSlime
            (115, 2), // TheHungry
            (117, 1), // LeechHead
            (5, 1), // ServantofCthulhu
            (132, 1), // BaldZombie
            (133, 2), // WanderingEye
            (22, 1), // Guide
            (21, 1), // Skeleton
            (44, 3), // UndeadMiner
            (49, 1), // CaveBat
            (51, 1), // JungleBat
            (60, 2), // Hellbat
            (66, 3), // VoodooDemon
            (6, 1), // EaterofSouls
            (42, 1), // Hornet
            (210, 1), // Bee
            (211, 1), // BeeSmall
            (23, 2), // MeteorHead
            (29, 2), // GoblinSorcerer
            (45, 5), // Tim
            (32, 1), // DarkCaster
            (24, 2), // FireImp
            (138, 2), // IlluminantSlime
            (147, 1), // IceSlime
            (161, 2), // ZombieEskimo
            (183, 2), // Crimslime
            (184, 2), // SpikedIceSlime
            (186, 1), // PincushionZombie
            (187, 1), // SlimedZombie
            (188, 1), // SwampZombie
            (189, 1), // TwiggyZombie
            (190, 1), // CataractEye
            (191, 1), // SleepyEye
            (192, 1), // DialatedEye
            (193, 1), // GreenEye
            (194, 1), // PurpleEye
            (200, 1), // FemaleZombie
            (223, 2), // ZombieRaincoat
            (319, 3), // ZombieDoctor
            (320, 3), // ZombieSuperman
            (321, 3), // ZombiePixie
            (331, 3), // ZombieXmas
            (332, 3), // ZombieSweater
            (489, 1), // BloodZombie
            (490, 2), // Drippler
            (619, 2), // BloodSquid
            (225, 2), // UmbrellaSlime
            (533, 2), // DesertDjinn
            (30, 1), // ChaosBall
            (25, 1), // BurningSphere
            (33, 1), // WaterSphere
            (55, 1), // Goldfish
            (58, 1), // Piranha
            (65, 2), // Shark
            (7, 2), // DevourerHead
            (10, 1), // GiantWormHead
            (87, 3), // WyvernHead
            (17, 1), // Merchant
            (20, 3), // Dryad
            (18, 1), // Nurse
            (19, 1), // ArmsDealer
            (38, 1), // Demolitionist
            (227, 2), // Painter
            (228, 2), // WitchDoctor
            (54, 2), // Clothier
            (368, 3), // TravellingMerchant
            (369, 2), // Angler
            (108, 3), // Wizard
            (124, 2), // Mechanic
            (353, 2), // Stylist
            (441, 5), // TaxCollector
            (588, 2), // Golfer
            (633, 5), // BestiaryGirl
            (663, 5), // Princess
            (207, 2), // DyeTrader
            (208, 4), // PartyGirl
            (222, 3), // QueenBee
            (35, 3), // SkeletronHead
            (113, 4), // WallofFlesh
            (134, 4), // TheDestroyer
            (127, 4), // SkeletronPrime
            (125, 4), // Retinazer
            (126, 4), // Spazmatism
            (261, 2), // FungiSpore
            (262, 4), // Plantera
            (263, 3), // PlanterasHook
            (264, 2), // PlanterasTentacle
            (265, 2), // Spore
            (266, 3), // BrainofCthulhu
            (267, 2), // Creeper
            (305, 2), // Scarecrow1
            (306, 2), // Scarecrow2
            (307, 2), // Scarecrow3
            (308, 2), // Scarecrow4
            (309, 2), // Scarecrow5
            (310, 2), // Scarecrow6
            (311, 2), // Scarecrow7
            (312, 2), // Scarecrow8
            (313, 2), // Scarecrow9
            (314, 2), // Scarecrow10
            (315, 3), // HeadlessHorseman
            (325, 3), // MourningWood
            (326, 2), // Splinterling
            (327, 4), // Pumpking
            (329, 3), // Hellhound
            (330, 2), // Poltergeist
            (338, 2), // ZombieElf
            (339, 2), // ZombieElfBeard
            (340, 2), // ZombieElfGirl
            (341, 2), // PresentMimic
            (342, 2), // GingerbreadMan
            (343, 3), // Yeti
            (344, 3), // Everscream
            (345, 4), // IceQueen
            (346, 3), // SantaNK1
            (347, 2), // ElfCopter
            (348, 3), // Nutcracker
            (349, 3), // NutcrackerSpinning
            (350, 2), // ElfArcher
            (351, 3), // Krampus
            (352, 2), // Flocko
            (27, 1), // GoblinThief
            (28, 2), // GoblinWarrior
            (111, 1), // GoblinArcher
            (26, 1), // GoblinPeon
            (471, 4), // GoblinSummoner
            (143, 2), // SnowmanGangsta
            (144, 2), // MisterStabby
            (145, 2), // SnowBalla
            (383, 2), // MartianOfficer
            (385, 2), // GrayGrunt
            (386, 2), // MartianEngineer
            (389, 2), // GigaZapper
            (520, 3), // MartianWalker
            (399, 4), // MartianProbe
            (388, 2), // MartianDrone
            (381, 2), // BrainScrambler
            (382, 2), // RayGunner
            (390, 2), // ScutlixRider
            (391, 2), // Scutlix
            (392, 2), // MartianSaucer
            (393, 3), // MartianSaucerTurret
            (394, 3), // MartianSaucerCannon
            (395, 4), // MartianSaucerCore
            (387, 2), // MartianTurret
            (491, 4), // FlyingDutchman
            (492, 3), // FlyingDutchmanCannon
            (552, 1), // DD2GoblinT1
            (553, 2), // DD2GoblinT2
            (554, 2), // DD2GoblinT3
            (555, 2), // DD2GoblinBomberT1
            (556, 2), // DD2GoblinBomberT2
            (557, 2), // DD2GoblinBomberT3
            (561, 2), // DD2JavelinstT1
            (562, 2), // DD2JavelinstT2
            (563, 2), // DD2JavelinstT3
            (566, 1), // DD2SkeletonT1
            (567, 2), // DD2SkeletonT3
            (564, 2), // DD2DarkMageT1
            (551, 4), // DD2Betsy
            (568, 2), // DD2WitherBeastT2
            (550, 2), // DD2Bartender
            (548, 2), // DD2EterniaCrystal
            (549, 1), // DD2LanePortal
            (558, 1), // DD2WyvernT1
            (559, 2), // DD2WyvernT2
            (560, 2), // DD2WyvernT3
            (565, 3), // DD2DarkMageT3
            (569, 2), // DD2WitherBeastT3
            (570, 2), // DD2DrakinT2
            (571, 3), // DD2DrakinT3
            (572, 2), // DD2KoboldWalkerT2
            (573, 2), // DD2KoboldWalkerT3
            (574, 2), // DD2KoboldFlyerT2
            (575, 2), // DD2KoboldFlyerT3
            (576, 3), // DD2OgreT2
            (577, 3), // DD2OgreT3
            (439, 4), // AncientCultist
            (493, 4), // StardustTower
            (507, 4), // NebulaTower
            (517, 4), // SolarTower
            (422, 4), // VortexTower
            (405, 2), // StardustCellBig
            (406, 2), // StardustCellSmall
            (407, 2), // StardustJellyfishBig
            (423, 2), // NebulaBeast
            (425, 2), // VortexRifleman
            (429, 2), // VortexSoldier
            (426, 2), // VortexHunter
            (427, 2), // VortexAlien
            (420, 2), // NebulaFloater
            (421, 2), // BrainSuckler
            (409, 2), // StardustSpiderBig
            (410, 2), // StardustSpiderSmall
            (411, 2), // StardustSoldier
            (415, 2), // SolarDrakomire
            (416, 2), // SolarDrakomireRider
            (417, 2), // SolarSroller
            (418, 2), // SolarCorite
            (412, 3), // SolarCrawltipedeHead
            (413, 3), // SolarCrawltipedeBody
            (414, 3), // SolarCrawltipedeTail
            (402, 2), // StardustWormHead
            (518, 2), // SolarSpearman
            (419, 2), // SolarSelenian
            (424, 2), // Predictor
            (428, 2), // VortexHeadcrab
            (396, 5), // MoonLordHead
            (397, 4), // MoonLordHand
            (398, 5), // MoonLordCore
            (400, 2), // MoonLordFreeEye
            (401, 2), // MoonLordLeechBlob
            (212, 2), // PirateDeckhand
            (213, 2), // PirateCaptainsMate
            (214, 2), // PirateArcher
            (215, 2), // PirateCorsair
            (216, 3), // PirateCaptain
            (245, 4), // Golem
            (370, 5), // DukeFishron
            (372, 2), // Sharkron
            (128, 3), // PrimeCannon
            (129, 3), // PrimeSaw
            (130, 3), // PrimeVice
            (131, 3), // PrimeLaser
            (114, 3), // WallofFleshEye
            (36, 2), // SkeletronHand
            (668, 3), // Deerclops
            (107, 3), // GoblinTinkerer
            (13, 3), // EaterofWorldsHead
            (250, 3), // AngryNimbus
            (288, 2), // DungeonSpirit
            (31, 2), // AngryBones
            (34, 2), // CursedSkull
            (37, 2), // OldMan
            (43, 2), // ManEater
            (39, 2), // BoneSerpentHead
            (47, 3), // CorruptBunny
            (48, 2), // Harpy
            (56, 1), // Snatcher
            (57, 3), // CorruptGoldfish
            (61, 1), // Vulture
            (62, 2), // Demon
            (63, 1), // BlueJellyfish
            (67, 1), // Crab
            (68, 4), // DungeonGuardian
            (46, 1), // Bunny
            (333, 3), // SlimeRibbonWhite
            (334, 3), // SlimeRibbonYellow
            (335, 3), // SlimeRibbonGreen
            (336, 3), // SlimeRibbonRed
            (337, 4), // BunnyXmas
            (318, 3), // DemonEyeSpaceship
            (322, 3), // SkeletonTopHat
            (323, 3), // SkeletonAstonaut
            (324, 3), // SkeletonAlien
            (328, 3), // PumpkingBlade
            (302, 3), // SlimeMasked
            (303, 4), // BunnySlimed
            (304, 2), // HoppinJack
            (316, 3), // Ghost
            (317, 3), // DemonEyeOwl
            (297, 1), // BirdBlue
            (298, 2), // BirdRed
            (299, 1), // Squirrel
            (300, 1), // Mouse
            (301, 2), // Raven
            (292, 4), // TacticalSkeleton
            (293, 4), // SkeletonCommando
            (294, 2), // AngryBonesBig
            (295, 2), // AngryBonesBigMuscle
            (296, 2), // AngryBonesBigHelmet
            (286, 2), // DiabolistWhite
            (287, 4), // BoneLee
            (289, 2), // GiantCursedSkull
            (290, 5), // Paladin
            (291, 2), // SkeletonSniper
            (281, 2), // RaggedCaster
            (282, 2), // RaggedCasterOpenCoat
            (283, 2), // Necromancer
            (284, 2), // NecromancerArmored
            (285, 2), // DiabolistRed
            (217, 3), // CochinealBeetle
            (218, 3), // CyanBeetle
            (219, 3), // LacBeetle
            (220, 4), // SeaSnail
            (221, 3), // Squid
            (224, 2), // FlyingFish
            (226, 2), // FlyingSnake
            (229, 2), // Pirate
            (231, 1), // HornetFatty
            (232, 1), // HornetHoney
            (233, 2), // HornetLeafy
            (234, 1), // HornetSpikey
            (235, 1), // HornetStingy
            (237, 2), // JungleCreeperWall
            (238, 2), // BlackRecluseWall
            (240, 2), // BloodCrawlerWall
            (241, 2), // BloodFeeder
            (242, 2), // BloodJelly
            (243, 5), // IceGolem
            (244, 4), // RainbowSlime
            (251, 5), // Eyezor
            (252, 2), // Parrot
            (253, 2), // Reaper
            (254, 2), // ZombieMushroom
            (255, 2), // ZombieMushroomHat
            (256, 2), // FungoFish
            (257, 2), // AnomuraFungus
            (258, 2), // MushiLadybug
            (259, 1), // FungiBulb
            (260, 2), // GiantFungiBulb
            (268, 2), // IchorSticker
            (269, 2), // RustyArmoredBonesAxe
            (270, 2), // RustyArmoredBonesFlail
            (271, 2), // RustyArmoredBonesSword
            (272, 2), // RustyArmoredBonesSwordNoArmor
            (273, 2), // BlueArmoredBones
            (274, 2), // BlueArmoredBonesMace
            (275, 2), // BlueArmoredBonesNoPants
            (276, 2), // BlueArmoredBonesSword
            (277, 2), // HellArmoredBones
            (278, 2), // HellArmoredBonesSpikeShield
            (279, 2), // HellArmoredBonesMace
            (280, 2), // HellArmoredBonesSword
            (595, 1), // BlackDragonfly
            (596, 1), // BlueDragonfly
            (597, 1), // GreenDragonfly
            (598, 1), // OrangeDragonfly
            (599, 3), // RedDragonfly
            (600, 1), // YellowDragonfly
            (601, 5), // GoldDragonfly
            (583, 4), // FairyCritterPink
            (584, 4), // FairyCritterGreen
            (585, 4), // FairyCritterBlue
            (594, 2), // WindyBalloon
            (437, 2), // CultistTablet
            (438, 2), // CultistDevote
            (440, 3), // CultistBossClone
            (359, 1), // Snail
            (360, 3), // GlowingSnail
            (655, 2), // MagmaSnail
            (444, 5), // GoldButterfly
            (447, 5), // GoldMouse
            (362, 2), // Duck
            (363, 1), // Duck2
            (364, 2), // DuckWhite
            (365, 1), // DuckWhite2
            (357, 1), // Worm
            (374, 3), // TruffleWorm
            (375, 5), // TruffleWormDigger
            (453, 4), // SkeletonMerchant
            (454, 3), // CultistDragonHead
            (460, 2), // Butcher
            (461, 2), // CreatureFromTheDeep
            (462, 2), // Fritz
            (463, 3), // Nailhead
            (464, 3), // CrimsonBunny
            (466, 2), // Psycho
            (467, 2), // DeadlySphere
            (468, 2), // DrManFly
            (469, 2), // ThePossessed
            (470, 3), // CrimsonPenguin
            (472, 2), // ShadowFlameApparition
            (473, 5), // BigMimicCorruption
            (474, 5), // BigMimicCrimson
            (654, 3), // Lavafly
            (475, 5), // BigMimicHallow
            (476, 5), // BigMimicJungle
            (477, 5), // Mothron
            (478, 2), // MothronEgg
            (479, 2), // MothronSpawn
            (480, 4), // Medusa
            (481, 2), // GreekSkeleton
            (482, 2), // GraniteGolem
            (483, 2), // GraniteFlyer
            (442, 5), // GoldBird
            (443, 5), // GoldBunny
            (445, 5), // GoldFrog
            (446, 5), // GoldGrasshopper
            (448, 5), // GoldWorm
            (484, 5), // EnchantedNightcrawler
            (485, 1), // Grubby
            (486, 2), // Sluggy
            (487, 3), // Buggy
            (578, 2), // DD2LightningBugT3
            (580, 2), // WalkingAntlion
            (582, 1), // LarvaeAntlion
            (586, 4), // ZombieMerman
            (590, 1), // TorchZombie
            (509, 2), // GiantFlyingAntlion
            (581, 2), // FlyingAntlion
            (587, 4), // EyeballFlyingFish
            (157, 2), // Arapaima
            (465, 3), // CrimsonGoldfish
            (592, 5), // GoldGoldfish
            (602, 1), // Seagull
            (608, 2), // Grebe
            (610, 1), // Rat
            (611, 3), // Owl
            (612, 2), // WaterStrider
            (613, 5), // GoldWaterStrider
            (614, 4), // ExplosiveBunny
            (616, 2), // Turtle
            (617, 1), // TurtleJungle
            (618, 5), // BloodNautilus
            (620, 5), // GoblinShark
            (621, 5), // BloodEelHead
            (624, 3), // Gnome
            (625, 1), // SeaTurtle
            (626, 2), // Seahorse
            (627, 5), // GoldSeahorse
            (628, 2), // Dandelion
            (629, 5), // IceMimic
            (630, 2), // BloodMummy
            (73, 3), // GoblinScout
            (74, 1), // Bird
            (75, 2), // Pixie
            (77, 2), // ArmoredSkeleton
            (78, 2), // Mummy
            (79, 2), // DarkMummy
            (80, 2), // LightMummy
            (82, 2), // Wraith
            (83, 2), // CursedHammer
            (84, 2), // EnchantedSword
            (85, 5), // Mimic
            (86, 2), // Unicorn
            (93, 2), // GiantBat
            (94, 2), // Corruptor
            (95, 2), // DiggerHead
            (98, 2), // SeekerHead
            (101, 2), // Clinger
            (102, 2), // AnglerFish
            (103, 2), // GreenJellyfish
            (104, 2), // Werewolf
            (109, 4), // Clown
            (110, 2), // SkeletonArcher
            (116, 2), // TheHungryII
            (120, 2), // ChaosElemental
            (121, 2), // Slimer
            (122, 2), // Gastropod
            (137, 2), // IlluminantBat
            (140, 2), // PossessedArmor
            (694, 1), // WaterBoltMimic
            (607, 2), // Pupfish
            (615, 3), // Dolphin
            (355, 2), // Firefly
            (358, 3), // LightningBug
            (661, 3), // EmpressButterfly
            (676, 5), // ShimmerSlime
            (677, 5), // Shimmerfly
            (606, 1), // Maggot
            (175, 2), // AngryTrapper
            (112, 2), // VileSpit
            (666, 2), // VileSpitEaterOfWorlds
            (516, 2), // SolarFlare
            (150, 1), // IceBat
            (151, 2), // LavaBat
            (152, 2), // GiantFlyingFox
            (156, 2), // RedDevil
            (158, 2), // VampireBat
            (159, 2), // Vampire
            (634, 1), // SporeBat
            (660, 2), // QueenSlimeMinionPurple
            (356, 1), // Butterfly
            (361, 1), // Frog
            (366, 2), // ScorpionBlack
            (367, 1), // Scorpion
            (377, 1), // Grasshopper
            (378, 2), // ChatteringTeethBomb
            (379, 2), // CultistArcherBlue
            (430, 1), // ArmedZombie
            (546, 2), // Tumbleweed
            (69, 1), // Antlion
            (142, 5), // SantaClaus
            (160, 5), // Truffle
            (178, 3), // Steampunker
            (209, 3), // Cyborg
            (636, 5), // HallowBoss
            (638, 3), // TownDog
            (637, 3), // TownCat
            (656, 3), // TownBunny
            (670, 3), // TownSlimeBlue
            (678, 3), // TownSlimeGreen
            (679, 3), // TownSlimeOld
            (680, 3), // TownSlimePurple
            (681, 3), // TownSlimeRainbow
            (682, 3), // TownSlimeRed
            (683, 3), // TownSlimeYellow
            (684, 3), // TownSlimeCopper
            (604, 3), // LadyBug
            (605, 5), // GoldLadyBug
            (198, 2), // LihzahrdCrawler
            (206, 3), // IcyMerman
        ];
        assert_eq!(EXPECTED.len(), ENTRIES.len());
        for (e, &(net, stars)) in ENTRIES.iter().zip(EXPECTED) {
            assert_eq!(e.net_id, net, "census order");
            assert_eq!(
                crate::bestiary_data::rarity_stars(e),
                stars,
                "{} stars",
                e.credit_id
            );
        }
    }

    /// W4-c37: the star formula (`ContentSamples.cs:1245-1306`) — the
    /// rarity bump, the boss +0.5, the `damage + defense + lifeMax/4`
    /// bulk ladder, the 5-cap and the int truncation.
    #[test]
    fn w4_c37_the_star_formula_pins() {
        use crate::bestiary_data::stars_from_stats;
        // A plain enemy: 1 + 0 bulk -> 1 star (BlueSlime 7+2+25/4 = 35).
        assert_eq!(stars_from_stats(0, false, 7, 2, 25), 1);
        // The >50 bulk step: DevourerHead 31+2+100/4 = 58 -> 2.
        assert_eq!(stars_from_stats(0, false, 31, 2, 100), 2);
        // Rarity 2 adds 1.5 on top of the base 2: Pinky 5+5+150/4 = 47
        // (no bulk step) -> 4.5 truncated to 4.
        assert_eq!(stars_from_stats(2, false, 5, 5, 150), 4);
        // The boss +0.5 lands before the cap: 1 + 0.5 + 3.5 (>10000 bulk)
        // = 5 (Duke Fishron 100+50+60000/4 = 15150).
        assert_eq!(stars_from_stats(0, true, 100, 50, 60000), 5);
        // Rarity 4 (Tim): 1+4+2.5 = 7.5 capped to 5 before the bulk.
        assert_eq!(stars_from_stats(4, false, 20, 4, 200), 5);
        // The >50 bulk step: CorruptSlime 55+20+170/4 = 117 -> 2;
        // FireImp 30+16+70/4 = 63 -> 2 as well.
        assert_eq!(stars_from_stats(0, false, 55, 20, 170), 2);
        assert_eq!(stars_from_stats(0, false, 30, 16, 70), 2);
    }

    /// W4-c37: the threshold pins — the ladder's full count is the banner
    /// chain's `KillsToBanner` (default 50, `ItemID.cs:1303-1304`), and
    /// the ½/⅕ steps land on the C#'s integer divisions.
    #[test]
    fn w4_c37_the_threshold_pins() {
        // BlueSlime: banner 69 -> item 1683 -> default 50; 1/10/25/50.
        assert_eq!(tr_core::bestiary::kills_needed_for(1), 50);
        // Tim: rarity-4 wizard, banner 177 -> item 2986 -> 10 kills;
        // the steps are 1 / 2 / 5 / 10 (`GetUnlockStateByKillCount:50-76`).
        assert_eq!(tr_core::bestiary::kills_needed_for(45), 10);
        let tim = ENTRIES.iter().find(|e| e.net_id == 45).unwrap();
        let mut t = WorldBestiary::new();
        for _ in 0..2 {
            t.kills.register_kill("Tim");
        }
        assert_eq!(unlock_state_gate(tim, &t), UnlockState::CanShowStats);
        for _ in 0..3 {
            t.kills.register_kill("Tim");
        }
        assert_eq!(
            unlock_state_gate(tim, &t),
            UnlockState::CanShowDropsWithoutDropRates
        );
        for _ in 0..5 {
            t.kills.register_kill("Tim");
        }
        assert_eq!(
            unlock_state_gate(tim, &t),
            UnlockState::CanShowDropsWithDropRates
        );
        // DD2GoblinT1: banner 258 -> item 3838 -> 1000 kills; the fifth
        // step is 200, the half 500.
        assert_eq!(tr_core::bestiary::kills_needed_for(552), 1000);
        // The DD2 Dark Mage T3 override (`:679`): quick-unlock on the
        // first kill even though the factory flag is false (not a boss).
        let mage = ENTRIES.iter().find(|e| e.net_id == 565).unwrap();
        assert!(!mage.quick_unlock);
        let mut t2 = WorldBestiary::new();
        t2.kills.register_kill("DD2DarkMageT3");
        assert_eq!(
            unlock_state_gate(mage, &t2),
            UnlockState::CanShowDropsWithDropRates
        );
    }

    /// W4-c37: the town rows ride the CHAT provider, not the kill ladder
    /// (`TownNPCUICollectionInfoProvider.cs:14-20`) — kills never unlock
    /// the Guide; one chat jumps straight to tier 4.
    #[test]
    fn w4_c37_the_town_rows_unlock_by_chat_not_kills() {
        let mut tracker = WorldBestiary::new();
        let guide = ENTRIES.iter().find(|e| e.credit_id == "Guide").unwrap();
        for _ in 0..100 {
            tracker.kills.register_kill("Guide");
        }
        assert_eq!(unlock_state_gate(guide, &tracker), UnlockState::NotKnownAtAll);
        tracker.set_was_chat_with_directly("Guide");
        assert_eq!(
            unlock_state_gate(guide, &tracker),
            UnlockState::CanShowDropsWithDropRates
        );
    }

    /// W4-e23 final 3 — the UI dispatch compose-verify: the screen's
    /// unlock reads (`unlock_state`) and the completion bar
    /// (`completion_percent`) both ride the WorldBestiary through the
    /// c37 gate dispatch, so a critter SIGHT moves the bar exactly like
    /// a kill of a non-critter entry (the c8 sweep's
    /// `completion_percent_world` semantics, already the port's shape).
    /// WRITTEN, NOT RUN.
    #[test]
    fn w4_e23_the_completion_counts_critter_sights() {
        let mut tracker = WorldBestiary::new();
        assert_eq!(completion_percent_gate(&tracker), 0.0);
        tracker.set_was_seen_directly("Goldfish");
        assert_eq!(
            completion_percent_gate(&tracker),
            1.0 / vanilla_roster_len() as f32,
            "one critter sight moves the bar"
        );
        // Kills of the critter credit do NOT move it (the sight provider).
        let mut t2 = WorldBestiary::new();
        for _ in 0..50 {
            t2.kills.register_kill("Goldfish");
        }
        assert_eq!(completion_percent_gate(&t2), 0.0);
    }

    /// W4-e23 final 3 (the W4-c8 census compose) — the GoldWorm's gold
    /// provider (`GoldCritterUICollectionInfoProvider.cs:21-75`) folded
    /// onto the c37 gate table: the state is max(own sight, the 357
    /// peer's sight) — the populator's peer list `{448: [357]}`
    /// (`BestiaryDatabaseNPCsPopulator.cs:715`) — but the entry stays
    /// tier 0 until ANY gold-critter-collection member has been seen
    /// (`:46-52`). The 448 row awaits the c8 roster wave; the gate eval
    /// is exercised directly. WRITTEN, NOT RUN (code-only mode).
    #[test]
    fn w4_e23_the_gold_worm_gate_gates_on_any_gold_critter_seen() {
        use crate::bestiary_data::Gate;
        let gate = crate::bestiary_data::gate(448);
        assert_eq!(
            gate,
            Gate::GoldCritter { credit_net: 448, peers: &[357] },
            "the populator's dictionary row"
        );
        let mut tracker = WorldBestiary::new();
        // Nothing seen: locked.
        assert_eq!(eval_gate(gate, false, &tracker), UnlockState::NotKnownAtAll);
        // The NORMAL peer's sight alone is not enough — the collection
        // gate holds the entry at 0 (the C# :46-52 early return). The
        // 357 credit resolves through ENTRIES once the c8 row lands;
        // today credit_id_for_net(357) is "" so the peer arm is inert —
        // the OWN sight carries the same max path.
        tracker.set_was_seen_directly("GoldWorm");
        assert_eq!(
            eval_gate(gate, false, &tracker),
            UnlockState::CanShowDropsWithDropRates,
            "the own sight + any gold seen (itself) = tier 4"
        );
        // A non-peer gold member's sight does NOT carry the state — the
        // gate opens but max(own, 357) is still 0.
        let mut t3 = WorldBestiary::new();
        t3.set_was_seen_directly("GoldFrog");
        assert_eq!(
            eval_gate(gate, false, &t3),
            UnlockState::NotKnownAtAll,
            "the gate opens but neither 448 nor 357 was seen"
        );
        // The collection table is the C#'s 14 ids in order.
        assert_eq!(
            crate::bestiary_data::GOLD_CRITTERS_COLLECTION,
            &[443, 442, 592, 593, 444, 601, 445, 446, 605, 447, 627, 613, 448, 539]
        );
        // The 539 row carries TWO peers (`:716`).
        assert_eq!(
            crate::bestiary_data::gate(539),
            Gate::GoldCritter { credit_net: 539, peers: &[299, 538] }
        );
        // The critter-twin folds read HighestOfMultiple over two sights.
        assert!(matches!(crate::bestiary_data::gate(362), Gate::Highest(_)));
    }


}

/// W4-c7 SEAL (research/350) — the critter-family cross-lane receipts,
/// pinned against the CURRENT tip's tables. The c8 generic gate +
/// GOLD_PEER_TABLE land with c8's merge; these witnesses pin the c7-side
/// facts that hold TODAY (the auto-cover inputs + the gold absence).
/// WRITTEN, NOT RUN (code-only mode — no compiler invoked).
#[cfg(test)]
mod w4_c7_seal_tests {
    use super::*;

    /// The c8 generalized `counts_as_a_critter` predicate (c8 tip
    /// `7c2de9c06`, bestiary.rs:2280-2285) — the C# property
    /// `NPC.CountsAsACritter` (`NPC.cs:6887-6897`: lifeMax <= 5 &&
    /// damage == 0 && type != 594 && type != 686). Mirrored here so the
    /// receipt compiles before c8's merge; the merge keeps c8's fn.
    fn counts_as_a_critter(kind: NpcKind) -> bool {
        kind.max_hp() <= 5
            && kind.contact_damage() == 0
            && kind.cs_id() != 594
            && kind.cs_id() != 686
    }

    /// research/350 §2 — the four c7 kinds auto-cover the sight provider
    /// with ZERO provider wiring: hp 5 (`npc/data.rs:3666`) / dmg 0
    /// (`:4034`) / cs_id ∉ {594, 686}. The 549 DD2LanePortal passes the
    /// RAW gate (hp 5 `:3470`, dmg 0 `:3835`) but is Hide
    /// (`NPCID.cs:4910-4915`) — the populator's `GetExclusions`
    /// (`BestiaryDatabaseNPCsPopulator.cs:870-886`) never registers it,
    /// so c8's fold row keeps the kill provider (the counter-case).
    #[test]
    fn w4_c7_seal_the_sight_gate_auto_covers_the_firefly_four() {
        for (kind, net) in [
            (NpcKind::Firefly, 355i32),
            (NpcKind::LightningBug, 358),
            (NpcKind::Lavafly, 654),
            (NpcKind::Shimmerfly, 677),
        ] {
            assert_eq!(kind.max_hp(), 5, "{kind:?} lifeMax (NPC.cs rows)");
            assert_eq!(kind.contact_damage(), 0, "{kind:?} damage");
            assert!(counts_as_a_critter(kind), "{kind:?} auto-covers");
            // The bestiary entry rides the vanilla net id (the sight
            // provider keys on the credit id, not the protocol id).
            let e = entry_for_npc(kind, SlimeVariant::Blue);
            assert_eq!(e.net_id, net, "{kind:?} entry net id");
            assert_eq!(e.kind, kind);
        }
        // The 549 counter-case: raw gate TRUE, Hide exclusion keeps it
        // off the critter provider (c8's fold row, research/262 §1).
        assert!(counts_as_a_critter(NpcKind::DD2LanePortal));
        assert_eq!(NpcKind::DD2LanePortal.cs_id(), 549);
    }

    /// research/350 §4 — c7's gold kinds: NONE. The 14-member
    /// `NPCID.Sets.GoldCrittersCollection` (`NPCID.cs:10121-10125`,
    /// verbatim) contains no firefly id; the 13-row provider dictionary
    /// (`BestiaryDatabaseNPCsPopulator.cs:703-716`, verbatim pairs) has
    /// no firefly key — 356 appears ONLY as the 444 GoldButterfly's
    /// peer (the row activates when the f18/d39 keep-one lands the
    /// canonical Butterfly, research/350 §3).
    #[test]
    fn w4_c7_seal_the_gold_table_has_no_firefly_row() {
        const GOLD_COLLECTION: [u16; 14] = [
            443, 442, 592, 593, 444, 601, 445, 446, 605, 447, 627, 613, 448, 539,
        ];
        // (gold id, peer ids) — the populator's 13 registrations; 593
        // is collection-only (its own entry rides the plain provider).
        const GOLD_PEERS: [(u16, &[u16]); 13] = [
            (443, &[46]),
            (442, &[74]),
            (592, &[55]),
            (444, &[356]),
            (601, &[599]),
            (445, &[361]),
            (446, &[377]),
            (605, &[604]),
            (447, &[300]),
            (627, &[626]),
            (613, &[612]),
            (448, &[357]),
            (539, &[299, 538]),
        ];
        for id in [355u16, 358, 654, 677] {
            assert!(!GOLD_COLLECTION.contains(&id), "{id} is not a gold critter");
            assert!(!GOLD_PEERS.iter().any(|(g, _)| *g == id), "{id} has no gold row");
        }
        assert!(!GOLD_PEERS.iter().any(|(g, _)| *g == 593), "593 collection-only");
        let butterfly = GOLD_PEERS.iter().find(|(g, _)| *g == 444).unwrap();
        assert_eq!(butterfly.1, &[356], "the GoldButterfly peer contract");
    }
    /// W4-d122 remainder census — `Chest.BestiaryGirl_IsFairyTorchAvailable`
    /// (`Chest.cs:3544-3559`): ALL THREE fairy-critter sightings needed,
    /// and the critter provider reads SIGHTS not kills
    /// (`CritterUICollectionInfoProvider.cs:15-21`). Written, not run.
    #[test]
    fn the_fairy_torch_needs_all_three_critter_sights() {
        let mut b = tr_core::bestiary::WorldBestiary::new();
        assert!(!fairy_torch_available(&b), "no sights, no torch");
        b.set_was_seen_directly("FairyCritterBlue");
        b.set_was_seen_directly("FairyCritterGreen");
        assert!(!fairy_torch_available(&b), "two of three is not enough");
        // Kills do NOT open a critter entry — the provider reads sights.
        b.kills.register_kill("FairyCritterPink");
        assert!(!fairy_torch_available(&b), "kills are not sights");
        b.set_was_seen_directly("FairyCritterPink");
        assert!(fairy_torch_available(&b), "all three sighted");
    }

    /// I10-1 — the completion percent reads the gate dispatcher: a town NPC
    /// entry counts after chatting (the old kill-only path could never reach
    /// 100 %, so the BOOK_WORM/Zoologist gates never fired).
    #[test]
    fn i10_1_completion_uses_the_gate_dispatcher() {
        let guide = ENTRIES
            .iter()
            .find(|e| e.credit_id == "Guide")
            .expect("the Guide entry");
        let mut tracker = tr_core::bestiary::WorldBestiary::new();
        assert_eq!(
            unlock_state_gate(guide, &tracker),
            UnlockState::NotKnownAtAll
        );
        let before = completion_percent_world(&tracker);
        tracker.set_was_chat_with_directly("Guide");
        assert_eq!(
            unlock_state_gate(guide, &tracker),
            UnlockState::CanShowDropsWithDropRates
        );
        assert!(
            completion_percent_world(&tracker) > before,
            "the town entry now counts toward completion"
        );
    }
}
