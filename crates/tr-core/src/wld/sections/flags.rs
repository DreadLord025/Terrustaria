//! Section 2 (pointer 1), flags half: the world header + flags block —
//! `SaveWorldFlags` (`WorldFile.cs:1255-1448`, write) and `LoadWorldFlags`
//! (`WorldFile.cs:2007-2545`, read).
//!
//! The writer runs unconditionally: C# writes its current format (v329 in
//! 1.4.6.2, `SaveFileFormatHeader:1191`), no version gates. The load half keeps the C# gates because the reader meets
//! any version, and it walks the block in the exact C# order — the port-owned
//! fields land in [`World`], everything else is skip-read ("unknowns keep
//! skipping", no state widening). Unowned mandatory fields are written as the
//! C# default; each such block carries its deviation line.

use anyhow::Result;

use crate::binio::Writer;
use crate::wld::Reader;
use crate::world::World;

/// `BannerSystem.MaxBannerTypes` (`BannerSystem.cs:124`): both banner arrays
/// are this long, so the section carries two `i16 293` counts.
const MAX_BANNER_TYPES: i16 = 293;
/// `TreeTopsInfo.AreaId.Count` (`TreeTopsInfo.cs:9-38`): the tree-top
/// variations array length.
const TREE_TOP_VARIATIONS: i32 = 13;

pub fn implemented() -> bool {
    true
}

/// Ports `SaveWorldFlags:1255-1448` field-by-field. The snapshot rule
/// (`WorldFile.cs:1056`, `SetTempToOngoing`) needs no separate step here: C#'s
/// `_temp*` writes exist because its loader fills the statics from them, while
/// the port writes the live [`World`] fields directly.
pub fn write(w: &mut Writer, world: &World) {
    write_world_flavour(w, world);
    write_times(w, world);
    // WorldFile.cs:1269-1286: the moon type, tree/cave backgrounds, the
    // ice/jungle/hell back styles. W4-g71 wiring: the tree/cave arrays and the
    // ice/jungle/hell back styles are owned now (the wired tail rolls them).
    // The g70 treeStyle×forest_bg_styles conflation is corrected here per the
    // f45 fix-hunk pair (research/279 §3.3): treeStyle writes the merged
    // `tree_style: [i32; 4]`; `forest_bg_styles` keeps ONLY the setBG seats.
    w.u8(world.moon_type);
    for x in world.tree_x {
        w.i32(x); // treeX (`:1270-1272`)
    }
    for s in world.tree_style {
        w.i32(s); // treeStyle (`:1273-1276`)
    }
    for &x in &world.cave_back_x[..3] {
        // caveBackX (:1277-1279, W4-g72) — [3] is never persisted
        w.i32(x);
    }
    for s in world.cave_back_style {
        w.i32(s); // caveBackStyle (`:1280-1283`)
    }
    w.i32(world.ice_back_style); // iceBackStyle (`:1284`, full int)
    w.i32(world.jungle_back_style); // jungleBackStyle (`:1285`, full int)
    w.i32(world.hell_back_style); // hellBackStyle (`:1286`, full int)
    // WorldFile.cs:1287-1298: spawn, layer heights, the time snapshot, the
    // moon phase, the blood moon/eclipse, the dungeon anchor. W4-f45 claims
    // the dungeon anchor + the evil flavour (the generator stamps them).
    w.i32(world.spawn_x);
    w.i32(world.spawn_y);
    w.f64(world.world_surface);
    w.f64(world.rock_layer);
    w.f64(world.time);
    w.boolean(world.day_time);
    w.i32(world.moon_phase); // _tempMoonPhase (`:1293`, full int)
    w.boolean(world.blood_moon);
    w.boolean(world.eclipse);
    // W4-c31 / W4-f45: the dungeon entrance anchor is live state. Keep ONE
    // row per C# field — the pre-merge placeholder rows were retired (the
    // duplicate live rows would double-book the flags block).
    w.i32(world.dungeon_x); // dungeonX (`Main.cs:1214`, W4-c31)
    w.i32(world.dungeon_y); // dungeonY
    w.boolean(world.crimson); // WorldGen.crimson (`WorldFile.cs:1298`) — W4-g69
    write_downed_flags(w, world);
    // WorldFile.cs:1317-1322: the orbs, the meteor, the altar count, the
    // hardmode switch and the post-plantera party.
    w.boolean(world.shadow_orb_smashed);
    w.boolean(world.spawn_meteor);
    w.u8(world.shadow_orb_count as u8); // C# truncates to a byte
    w.i32(world.altars_smashed);
    w.boolean(world.hard_mode);
    w.boolean(world.after_party_of_doom); // afterPartyOfDoom (W4-f45, `:1322`)
                      // WorldFile.cs:1323-1328: the invasion block.
    w.i32(world.invasion_delay);
    w.i32(world.invasion_size);
    w.i32(world.invasion_type);
    w.f64(world.invasion_x);
    w.f64(world.slime_rain_time);
    w.u8(world.sundial_cooldown);
    // WorldFile.cs:1329-1331: the rain snapshot. `SetTempToOngoing:1073-1075`
    // copies `Main.raining`/`rainTime`/`maxRaining` into the three temps before
    // the write (the port syncs them from `App.rain`, S1-J-7), and
    // `SetOngoingToTemps:160-162` restores them on load — `Main.cloudAlpha`
    // comes back as `maxRaining`.
    w.boolean(world.raining); // _tempRaining
    w.i32(world.rain_time); // _tempRainTime
    w.f32(world.max_raining); // _tempMaxRain
    // WorldFile.cs:1332-1334: the hardmode ore tiers — `World.ore_tiers`
    // owns them (M5-HARDFORCE-ores / M5-ORES-1); the eight background styles
    // follow. W4-g71 wiring: all eight `setBG` 0..7 styles ride their byte slots
    // (0 treeBG1, 1 corrupt, 2 jungle, 3 snow, 4 hallow, 5 crimson, 6 desert,
    // 7 ocean) — the wired tail rolls them.
    w.i32(world.ore_tiers.cobalt); // Cobalt
    w.i32(world.ore_tiers.mythril); // Mythril
    w.i32(world.ore_tiers.adamantite); // Adamantite
    w.u8(world.forest_bg_styles[0]); // setBG(0) treeBG1
    w.u8(world.corrupt_bg_style); // setBG(1) corruptBG
    w.u8(world.jungle_bg_style); // setBG(2) jungleBG
    w.u8(world.snow_bg_style); // setBG(3) snowBG
    w.u8(world.hallow_bg_style); // setBG(4) hallowBG
    w.u8(world.crimson_bg_style); // setBG(5) crimsonBG
    w.u8(world.desert_bg_style); // setBG(6) desertBG
    w.u8(world.ocean_bg_style); // setBG(7) oceanBG
    // WorldFile.cs:1343-1345: clouds and wind — W4-f45 claims the cloud pair
    // (the g69 CloudField lane's consumers) beside the wind target
    // (`App.wind.speed_target` snapshots into `World.wind_speed_target`).
    w.i32(world.cloud_bg_active); // cloudBGActive (`:1343`)
    w.i16(world.num_clouds as i16); // numClouds (`:1344`, the C# short cast)
    w.f32(world.wind_speed_target); // windSpeedTarget (W4-f45)
    // WorldFile.cs:1346-1355: today's fisherman list — W4-f45 claims the name
    // list (`Main.anglerWhoFinishedToday`); the port's single player collapses
    // its MEANING to the bool `angler_quest_turned_in`, but the file carries
    // the real names. Then the saved-NPC flags and the quest index.
    w.i32(world.angler_who_finished_today.len() as i32); // anglerWhoFinishedToday.Count
    for name in &world.angler_who_finished_today {
        w.cs_string(name);
    }
    w.boolean(world.saved_angler); // savedAngler
    w.i32(world.angler_quest); // anglerQuest (the C# int, `WorldFile.cs:2192`)
    w.boolean(world.saved_stylist); // savedStylist
    w.boolean(world.saved_tax_collector); // savedTaxCollector
    w.boolean(world.saved_golfer); // savedGolfer
    w.i32(world.invasion_size_start);
    w.i32(world.cultist_delay); // _tempCultistDelay (W4-f45; App.world_events snapshots it)
    // WorldFile.cs:1358: `BannerSystem.Save` — `App.banners` densifies both
    // arrays into `World.banner_kill_counts` (i32) and `World.banner_claimable`
    // (u16) at save (`BannerSystem.cs:172-186`).
    w.i16(MAX_BANNER_TYPES);
    for i in 0..MAX_BANNER_TYPES as usize {
        w.i32(world.banner_kill_counts.get(i).copied().unwrap_or(0)); // killCount
    }
    w.i16(MAX_BANNER_TYPES);
    for i in 0..MAX_BANNER_TYPES as usize {
        w.u16(world.banner_claimable.get(i).copied().unwrap_or(0)); // claimableBanners
    }
    // WorldFile.cs:1359-1377: the dial fast-forward, the event bosses and
    // the lunar towers. `downedMartians`, the cultist/Moon Lord kills, the
    // four tower downeds/actives and the apocalypse phase are World-owned.
    // S1-D-3 W-9: `downedFishron` is World-owned now (the case-370 death
    // flag); W4-c39 exec: the five seasonal bosses are World-owned too
    // (the `NPC.cs:80162-80196` death arms, research/114 §0.2).
    w.boolean(world.fast_forward_to_dawn);
    w.boolean(world.downed_fishron); // downedFishron
    w.boolean(world.downed_martians);
    w.boolean(world.downed_ancient_cultist); // downedAncientCultist
    w.boolean(world.downed_moon_lord); // downedMoonlord
    // W4-f45: the five seasonal bosses — the moon-event-gated kills
    // (`NPC.cs:80162-80196`); the death arms raise them in world_sim/npcs.rs.
    w.boolean(world.downed_halloween_king); // downedHalloweenKing
    w.boolean(world.downed_halloween_tree); // downedHalloweenTree
    w.boolean(world.downed_christmas_ice_queen); // downedChristmasIceQueen
    w.boolean(world.downed_christmas_santank); // downedChristmasSantank
    w.boolean(world.downed_christmas_tree); // downedChristmasTree
    w.boolean(world.downed_tower_solar); // downedTowerSolar
    w.boolean(world.downed_tower_vortex); // downedTowerVortex
    w.boolean(world.downed_tower_nebula); // downedTowerNebula
    w.boolean(world.downed_tower_stardust); // downedTowerStardust
    w.boolean(world.tower_active_solar); // TowerActiveSolar
    w.boolean(world.tower_active_vortex); // TowerActiveVortex
    w.boolean(world.tower_active_nebula); // TowerActiveNebula
    w.boolean(world.tower_active_stardust); // TowerActiveStardust
    w.boolean(world.lunar_apocalypse_is_up); // LunarApocalypseIsUp
    // WorldFile.cs:1378-1385: the party snapshot — W4-f45 claims it: the
    // birthday party state (`App.world_events`) snapshots into the World
    // fields at save (`SetTempToOngoing:1064-1068`). The celebrant list
    // carries the C#'s stable `Main.npc` slots (the port's live list indexes
    // the compacted vec — the recorded `world_events.rs` deviation).
    w.boolean(world.party_manual); // _tempPartyManual
    w.boolean(world.party_genuine); // _tempPartyGenuine
    w.i32(world.party_cooldown); // _tempPartyCooldown
    w.i32(world.party_celebrants.len() as i32); // TempPartyCelebratingNPCs.Count
    for &slot in &world.party_celebrants {
        w.i32(slot);
    }
              // WorldFile.cs:1386-1389: the sandstorm snapshot. `SetTempToOngoing:1069-1072`
              // copies `Sandstorm.Happening`/`TimeLeft`/`Severity`/`IntendedSeverity`
              // in before the write and `SetOngoingToTemps:170-173` restores them.
    w.boolean(world.sandstorm_happening); // _tempSandstormHappening
    w.i32(world.sandstorm_time_left); // _tempSandstormTimeLeft
    w.f32(world.sandstorm_severity); // _tempSandstormSeverity
    w.f32(world.sandstorm_intended_severity); // _tempSandstormIntendedSeverity
    // WorldFile.cs:1390-1391: `NPC.savedBartender` + `DD2Event.Save`'s three
    // tier flags (`DD2Event.cs:152-157`). The tiers are `World::dd2_downed_t*`
    // (S1-E-12c: the victory latches persist); W4-f45 claims `savedBartender`
    // (the rescue path is unported, the file round-trips the latch);
    // `dd2_latches` is the wave-boss death latches (never saved by the C#
    // either), NOT the tiers.
    w.boolean(world.saved_bartender); // savedBartender (W4-f45)
    w.boolean(world.dd2_downed_t1); // DownedInvasionT1
    w.boolean(world.dd2_downed_t2); // DownedInvasionT2
    w.boolean(world.dd2_downed_t3); // DownedInvasionT3
                      // WorldFile.cs:1392-1397: the remaining background styles and the
                      // combat book. W4-g71 wiring: `setBG(8) mushroomBG`, `setBG(9)
                      // underworldBG` and `setBG(10..12) treeBG2..4` are port-owned now.
    w.u8(world.mushroom_bg_style); // mushroomBG
    w.u8(world.underworld_bg_style); // underworldBG
    w.u8(world.forest_bg_styles[1]); // treeBG2
    w.u8(world.forest_bg_styles[2]); // treeBG3
    w.u8(world.forest_bg_styles[3]); // treeBG4
    w.boolean(world.combat_book_was_used); // combatBookWasUsed
    // WorldFile.cs:1398-1401: the lantern night snapshot — W4-f45 claims it
    // (`App.world_events` snapshots into the World fields at save,
    // `SetTempToOngoing:1076-1079`).
    w.i32(world.lantern_night_cooldown); // _tempLanternNightCooldown
    w.boolean(world.lantern_night_genuine); // _tempLanternNightGenuine
    w.boolean(world.lantern_night_manual); // _tempLanternNightManual
    w.boolean(world.lantern_night_next_night_is_genuine); // _tempLanternNightNextNightIsGenuine
    // WorldFile.cs:1402: `WorldGen.TreeTops.Save` (`TreeTopsInfo.cs:42-49`) —
    // the 13 `_variations` `i32` entries. `World.tree_tops` is `[i32; 13]`
    // (C# `int[]`, `:40`), so the values are written unclamped.
    w.i32(TREE_TOP_VARIATIONS);
    for &variation in &world.tree_tops {
        w.i32(variation); // _variations
    }
    // WorldFile.cs:1403-1408: the forced seasonal events, the four
    // pre-hardmode ore tiers (`World.ore_tiers`, `:1405-1408`) and the pets
    // (unowned). W4-f39: the `*ForToday` pair is World-owned (the moon-event
    // temporary season, `Main.cs:11204-11240`); the C# saves it, so a `.wld`
    // round trip keeps it.
    w.boolean(world.force_halloween_for_today); // forceHalloweenForToday
    w.boolean(world.force_xmas_for_today); // forceXMasForToday
    w.i32(world.ore_tiers.copper); // Copper
    w.i32(world.ore_tiers.iron); // Iron
    w.i32(world.ore_tiers.silver); // Silver
    w.i32(world.ore_tiers.gold); // Gold
    w.boolean(world.bought_cat); // boughtCat (W4-g87 + W4-f45, `:1409`; the f43 license lane)
    w.boolean(world.bought_dog); // boughtDog (W4-g87 + W4-f45, `:1410`)
    w.boolean(world.bought_bunny); // boughtBunny (W4-g87 + W4-f45, `:1411`)
    // WorldFile.cs:1412-1414: the three post-1.4 bosses; all owned since
    // W4-d125 (the Empress's case-636 death flag, `NPC.cs:80308-80310`).
    // W4-f45 claims `downedEmpressOfLight` too (the HallowBoss kind is
    // unported, so the file round-trips the latch).
    w.boolean(world.downed_empress_of_light); // downedEmpressOfLight
    w.boolean(world.downed_queen_slime); // downedQueenSlime
    w.boolean(world.downed_deerclops);
    // WorldFile.cs:1415-1432: the unlocked town-NPC spawns — set on the NPC's
    // arrival (`WorldGen.cs:5486-5517`), read at the spawn gates
    // (`Main.cs:67632-67635` party girl, `:67790-67793` princess). All are
    // owned now (W4-f43b/W4-f45); the merge union had stacked four timeline
    // halves here, writing 22 extra bytes — this is the C# order, once each.
    w.boolean(world.unlocked_slime_blue_spawn); // unlockedSlimeBlueSpawn
    w.boolean(world.unlocked_merchant_spawn); // unlockedMerchantSpawn
    w.boolean(world.unlocked_demolitionist_spawn); // unlockedDemolitionistSpawn
    w.boolean(world.unlocked_party_girl); // unlockedPartyGirlSpawn
    w.boolean(world.unlocked_dye_trader_spawn); // unlockedDyeTraderSpawn
    w.boolean(world.unlocked_truffle_spawn); // unlockedTruffleSpawn
    w.boolean(world.unlocked_arms_dealer_spawn); // unlockedArmsDealerSpawn
    w.boolean(world.unlocked_nurse_spawn); // unlockedNurseSpawn
    w.boolean(world.unlocked_princess); // unlockedPrincessSpawn
    w.boolean(world.combat_book_volume_two_was_used); // combatBookVolumeTwoWasUsed (`:1424`)
    w.boolean(world.peddlers_satchel_was_used); // peddlersSatchelWasUsed (`:1425`)
    w.boolean(world.unlocked_slime_green_spawn); // unlockedSlimeGreenSpawn (`:1426`)
    w.boolean(world.unlocked_slime_old_spawn); // unlockedSlimeOldSpawn (`:1427`)
    w.boolean(world.unlocked_slime_purple_spawn); // unlockedSlimePurpleSpawn (`:1428`)
    w.boolean(world.unlocked_slime_rainbow_spawn); // unlockedSlimeRainbowSpawn (`:1429`)
    w.boolean(world.unlocked_slime_red_spawn); // unlockedSlimeRedSpawn (`:1430`)
    w.boolean(world.unlocked_slime_yellow_spawn); // unlockedSlimeYellowSpawn (`:1431`)
    w.boolean(world.unlocked_slime_copper_spawn); // unlockedSlimeCopperSpawn (`:1432`)
    // WorldFile.cs:1433-1440: the moondial, the forced seasons and the secret
    // seeds — W4-f45 claims the eight `Main.*` seed bytes: they are the
    // `InitializeSecretSeeds` mirrors of `World.micro_seeds` (`WorldGen.cs:
    // 536-574`), the same bits the `.trwld` v12 tail carries (`save.rs:388-390`).
    // W4-f45 also claims the two starfall counters (`:1439-1440`).
    w.boolean(world.fast_forward_to_dusk);
    w.u8(world.moondial_cooldown);
    w.boolean(world.micro_seeds.contains(crate::seeds::MicroSeedFlags::ENDLESS_HALLOWEEN)); // forceHalloweenForever (`WorldGen.cs:554-557`)
    w.boolean(world.micro_seeds.contains(crate::seeds::MicroSeedFlags::ENDLESS_CHRISTMAS)); // forceXMasForever (`:558-561`)
    w.boolean(world.micro_seeds.contains(crate::seeds::MicroSeedFlags::VAMPIRISM)); // vampireSeed (`:538-541`)
    w.boolean(world.micro_seeds.contains(crate::seeds::MicroSeedFlags::WORLD_IS_INFECTED)); // infectedSeed (`:542-545`)
    w.i32(world.meteor_shower_count); // _tempMeteorShowerCount (W4-f45, `:1439`)
    w.i32(world.coin_rain); // _tempCoinRain (W4-f45, `:1440`)
              // WorldFile.cs:1441-1442: team-based spawns plus the extra spawn point
              // list (`ExtraSpawnPointManager.Write`) — W4-f45 claims the list (the
              // c46 respawn lane); the seed byte is the micro-seed mirror.
    w.boolean(world.micro_seeds.contains(crate::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS)); // teamBasedSpawnsSeed (`:546-549`)
    // `ExtraSpawnPointManager.Write` (`ExtraSpawnPointManager.cs:449-457`): a
    // count byte then that many (i16 X, i16 Y) pairs (W4-f45, the c46 lane).
    w.u8(world.extra_spawn_points.len() as u8); // extraSpawnPoints.Length (`:1442`)
    for &(x, y) in &world.extra_spawn_points {
        w.i16(x);
        w.i16(y);
    }
             // WorldFile.cs:1443-1445: the remaining secret seeds.
    w.boolean(world.micro_seeds.contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS)); // dualDungeonsSeed (`:550-553`)
    w.boolean(world.micro_seeds.contains(crate::seeds::MicroSeedFlags::MORE_LIGHTNING)); // moreLightningSeed (`:562-565`)
    w.boolean(world.micro_seeds.contains(crate::seeds::MicroSeedFlags::NO_LIGHTNING)); // noLightningSeed (`:566-569`)
    // `WorldFile.cs:1446`: `writer.Write(Main.noSpidersSeed)` — SaveWorldFlags
    // writes the current 329 format unconditionally (the read side gates it
    // on `version >= 328`, `:2537`). `World::no_spiders_seed` is that mirror.
    w.boolean(world.no_spiders_seed);
    // WorldFile.cs:1447: `WorldGen.Manifest.Serialize()` (`WorldManifest.cs:
    // 50-53`) as a .NET string. A port-generated world has no manifest (empty
    // string); C# always serializes the JSON object, an empty manifest giving
    // `{"GenPassResults":[],"Version":null,"GitSHA":null,"FinalHash":null}`
    // (`WorldManifest.cs:11-32,50-53`), so an empty `manifest_json` emits that
    // canonical object (retail `.wld` JSON still survives verbatim via
    // `World.manifest_json`, D5-6). Fixes a20-109.
    const EMPTY_MANIFEST_JSON: &str =
        "{\"GenPassResults\":[],\"Version\":null,\"GitSHA\":null,\"FinalHash\":null}";
    w.cs_string(if world.manifest_json.is_empty() {
        EMPTY_MANIFEST_JSON
    } else {
        world.manifest_json.as_str()
    });
}

/// WorldFile.cs:1257-1266: the game mode and the nine world-flavour bools
/// (drunk / get-good / tenth anniversary / don't starve / not the bees / remix /
/// no traps / zenith / skyblock) — `World.seeds` owns them (M5-SEED), each at its
/// introduction version (`SaveWorldFlags:1257-1266` / `LoadWorldFlags:2011-2050`);
/// the pre-267 zenith back-compat inference is the reader's job (`:2040-2047`).
fn write_world_flavour(w: &mut Writer, world: &World) {
    w.i32(world.game_mode); // Main.GameMode (W4-f45; the e25 scaling lane reads it)
    for (min_version, flag) in [
        (222, crate::seeds::SeedFlags::DRUNK),
        (227, crate::seeds::SeedFlags::FOR_THE_WORTHY),
        (238, crate::seeds::SeedFlags::TENTH_ANNIVERSARY),
        (239, crate::seeds::SeedFlags::DONT_STARVE),
        (241, crate::seeds::SeedFlags::NOT_THE_BEES),
        (249, crate::seeds::SeedFlags::REMIX),
        (266, crate::seeds::SeedFlags::NO_TRAPS),
        (267, crate::seeds::SeedFlags::ZENITH),
        (302, crate::seeds::SeedFlags::SKYBLOCK),
    ] {
        // The writer always emits all nine (the modern file is v329); the flag's
        // own version gate is the reader's business.
        let _ = min_version;
        w.boolean(world.seeds.contains(flag));
    }
}

/// `SaveWorldFlags:1267-1268`: the creation time and the
/// last-played time as `DateTime.ToBinary` longs.
///
/// c3204 contract: C# writes `writer.Write(DateTime.UtcNow.ToBinary())` for
/// LastPlayed at save time (`WorldFile.cs:1268`); the port keeps this writer a
/// pure function of [`World`] for deterministic section bytes and requires
/// every save entry point to stamp `world.last_played =
/// crate::clock::utc_now_binary()` before `wld::to_bytes`/`wld::save` — the
/// App saveglue (`app/saveglue.rs`), the `.trwld` rename re-save
/// (`ui/save_list.rs`), world creation (`ui/world_creation.rs`) and the
/// worldgen job (`app/worldgen_job.rs`) all do. The field is therefore the
/// save-time `DateTime.UtcNow.ToBinary()` word, never a stale loaded stamp.
fn write_times(w: &mut Writer, world: &World) {
    w.u64(world.creation_time as u64); // CreationTime (`DateTime.ToBinary`)
    // LastPlayed (`DateTime.UtcNow.ToBinary`, pre-stamped by the save path).
    w.u64(world.last_played as u64);
}

/// `SaveWorldFlags:1299-1316`: the boss flags. `downedBoss1/2/3` are the Eye,
/// the Eater/Brain and Skeletron Prime's predecessor; `downedMechBossAny` is
/// the derived any-of-three (C# raises it with the individual kills).
fn write_downed_flags(w: &mut Writer, world: &World) {
    w.boolean(world.downed_eoc); // downedBoss1
    w.boolean(world.downed_eow); // downedBoss2
    w.boolean(world.downed_skeletron); // downedBoss3
    w.boolean(world.downed_queen_bee);
    w.boolean(world.downed_mech_boss1);
    w.boolean(world.downed_mech_boss2);
    w.boolean(world.downed_mech_boss3);
    w.boolean(world.downed_mech_boss_any); // downedMechBossAny (`:1306`) - stored (D5-8)
    w.boolean(world.downed_plant_boss);
    w.boolean(world.downed_golem);
    w.boolean(world.downed_slime_king);
    w.boolean(world.saved_goblin);
    w.boolean(world.saved_wizard); // savedWizard
    w.boolean(world.saved_mech); // savedMech
    w.boolean(world.downed_goblins);
    w.boolean(world.downed_clown); // downedClown (W4-f45; the kind is unported, the file round-trips)
    w.boolean(world.downed_frost);
    w.boolean(world.downed_pirates);
}

/// Ports `LoadWorldFlags:2007-2545` as the exact inverse walk: every field in
/// C# order, the C#'s version gates, the port-owned fields read into [`World`]
/// and the rest skip-read. The function returns early at the same points the
/// C# does (its `version < X` guards), so an old-version block ends where C#
/// would end it.
pub(crate) fn read(r: &mut Reader, world: &mut World, version: i32) -> Result<()> {
    // WorldFile.cs:2009-2052 — game mode and the nine flavour bools.
    if version >= 209 {
        world.game_mode = r.i32()?; // GameMode (W4-f45, `:2011`)
        for (min_version, flag) in [
            (222, crate::seeds::SeedFlags::DRUNK),
            (227, crate::seeds::SeedFlags::FOR_THE_WORTHY),
            (238, crate::seeds::SeedFlags::TENTH_ANNIVERSARY),
            (239, crate::seeds::SeedFlags::DONT_STARVE),
            (241, crate::seeds::SeedFlags::NOT_THE_BEES),
            (249, crate::seeds::SeedFlags::REMIX),
            (266, crate::seeds::SeedFlags::NO_TRAPS),
            (267, crate::seeds::SeedFlags::ZENITH),
            (302, crate::seeds::SeedFlags::SKYBLOCK),
        ] {
            // `LoadWorldFlags:2011-2050` reads the nine `Main.*` seed booleans in
            // `SaveWorldFlags` order, each gated on its introduction version — the
            // M5-SEED flags ride here (main's ANALYSIS "Persistence" entry).
            if version >= min_version && r.u8()? != 0 {
                world.seeds.insert(flag);
            }
        }
        // The pre-267 back-compat inference (`WorldFile.cs:2044-2047`): a world
        // that carries remix && drunk but has no zenith byte is a get-fixed-boi
        // world.
        if version < 267
            && world.seeds.contains(crate::seeds::SeedFlags::REMIX)
            && world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
        {
            // C# sets ONE bool — `Main.zenithWorld = Main.remixWorld &&
            // Main.drunkWorld` (`WorldFile.cs:2044-2047`); getGood/notTheBees/
            // dontStarve/... stay their own file bytes, so insert only ZENITH
            // here. The `SeedFlags::from_seed_text` EVERYTHING_DEPS fan-out is
            // the seed-UI option behaviour, not a file-load one.
            world.seeds.insert(crate::seeds::SeedFlags::ZENITH);
        }
    } else {
        // WorldFile.cs:2053-2067 — the pre-209 game mode: a bool (expert) from
        // 112, else classic; the v208 master byte upgrades it to 2.
        if version >= 112 {
            world.game_mode = if r.u8()? != 0 { 1 } else { 0 };
        } else {
            world.game_mode = 0;
        }
        if version == 208 && r.u8()? != 0 {
            world.game_mode = 2;
        }
    }
    // WorldFile.cs:2068-2075 — the two creation-time longs.
    if version >= 141 {
        world.creation_time = r.u64()? as i64; // CreationTime (`DateTime.FromBinary`)
    }
    if version >= 284 {
        world.last_played = r.u64()? as i64; // LastPlayed (`DateTime.ToBinary`)
    }
    // WorldFile.cs:2076-2093 — moon type, the tree/cave arrays, the back styles.
    // W4-g71 wiring: the moon type, the tree/cave arrays and the ice/jungle/hell
    // back styles are owned now (the wired tail rolls them). The g70
    // treeStyle×forest_bg_styles conflation corrected per the f45 fix-hunk
    // pair (research/279 §3.3): treeStyle reads the merged `tree_style`.
    world.moon_type = r.u8()?; // `:2076` stores the raw byte (D5-14)
    for x in &mut world.tree_x {
        *x = r.i32()?; // treeX (`:2077-2079`)
    }
    for s in &mut world.tree_style {
        *s = r.i32()?; // treeStyle (`:2080-2083`)
    }
    for x in &mut world.cave_back_x[..3] {
        *x = r.i32()?; // caveBackX (`:2084-2086` — [3] keeps its new int[4] zero)
    }
    for s in &mut world.cave_back_style {
        *s = r.i32()?; // caveBackStyle (`:2087-2090`)
    }
    // C# keeps these as full `int` (`WorldFile.cs:2091-2093`); the World fields
    // are `i32`, so the raw value round-trips unchanged (fixes c3207).
    world.ice_back_style = r.i32()?; // iceBackStyle (`:2091`)
    world.jungle_back_style = r.i32()?; // jungleBackStyle (`:2092`)
    world.hell_back_style = r.i32()?; // hellBackStyle (`:2093`)
    // WorldFile.cs:2094-2106 — spawn, layers, time snapshot, moon phase, blood moon,
    // eclipse, dungeon.
    world.spawn_x = r.i32()?;
    world.spawn_y = r.i32()?;
    world.world_surface = r.f64()?;
    world.rock_layer = r.f64()?;
    world.time = r.f64()?;
    world.day_time = r.u8()? != 0;
    // `_tempMoonPhase` follows `_tempDayTime` (`WorldFile.cs:2100`).
    // C# `_tempMoonPhase` is a full `int` (`:2100`); the World field is `i32`,
    // so the raw int is stored and re-written unchanged (fixes D5-14).
    world.moon_phase = r.i32()?; // `:2100` stores the raw int
    world.blood_moon = r.u8()? != 0;
    world.eclipse = r.u8()? != 0;
    world.dungeon_x = r.i32()?; // dungeonX (`Main.cs:1214`, W4-c31)
    world.dungeon_y = r.i32()?; // dungeonY
    world.crimson = r.bool()?; // WorldGen.crimson (`WorldFile.cs:2106`) — W4-g69
                // WorldFile.cs:2107-2127 — the boss flags (with `downedSlimeKing` gated at 118).
    world.downed_eoc = r.bool()?; // downedBoss1
    world.downed_eow = r.bool()?; // downedBoss2
    world.downed_skeletron = r.bool()?; // downedBoss3
    world.downed_queen_bee = r.bool()?;
    world.downed_mech_boss1 = r.bool()?;
    world.downed_mech_boss2 = r.bool()?;
    world.downed_mech_boss3 = r.bool()?;
    world.downed_mech_boss_any = r.bool()?; // downedMechBossAny (`:2114`, D5-8)
    world.downed_plant_boss = r.bool()?;
    world.downed_golem = r.bool()?;
    if version >= 118 {
        world.downed_slime_king = r.bool()?;
    }
    world.saved_goblin = r.bool()?;
    world.saved_wizard = r.bool()?; // savedWizard
    world.saved_mech = r.bool()?; // savedMech
    world.downed_goblins = r.bool()?;
    world.downed_clown = r.bool()?; // downedClown (W4-f45)
    world.downed_frost = r.bool()?;
    world.downed_pirates = r.bool()?;
    // WorldFile.cs:2128-2152 — orbs, meteor, altars, hardmode, invasion.
    world.shadow_orb_smashed = r.bool()?;
    world.spawn_meteor = r.bool()?;
    world.shadow_orb_count = r.u8()? as i32;
    world.altars_smashed = r.i32()?;
    world.hard_mode = r.bool()?;
    if version >= 257 {
        world.after_party_of_doom = r.bool()?; // afterPartyOfDoom (W4-f45, `:2135`)
    }
    world.invasion_delay = r.i32()?;
    world.invasion_size = r.i32()?;
    world.invasion_type = r.i32()?;
    world.invasion_goblins = world.invasion_type == 1;
    world.invasion_x = r.f64()?;
    if version >= 118 {
        world.slime_rain_time = r.f64()?;
    }
    if version >= 113 {
        world.sundial_cooldown = r.u8()?;
    }
    // WorldFile.cs:2153-2155: the rain snapshot, into `Main.raining` /
    // `rainTime` / `maxRaining` through `_temp*` (restored by
    // `SetOngoingToTemps:160-162`).
    world.raining = r.bool()?; // _tempRaining
    world.rain_time = r.i32()?; // _tempRainTime
    world.max_raining = r.f32()?; // _tempMaxRain
    // WorldFile.cs:2157-2159 — the hardmode ore tiers into `World.ore_tiers`.
    world.ore_tiers.cobalt = r.i32()?;
    world.ore_tiers.mythril = r.i32()?;
    world.ore_tiers.adamantite = r.i32()?;
    // `setBG` slots 0..7 (`WorldFile.cs:2160-2167`): W4-g71 wiring — all eight
    // styles are port-owned now (slot 0 treeBG1 included).
    world.forest_bg_styles[0] = r.u8()?; // setBG(0) treeBG1
    world.corrupt_bg_style = r.u8()?; // setBG(1) corruptBG
    world.jungle_bg_style = r.u8()?; // setBG(2) jungleBG
    world.snow_bg_style = r.u8()?; // setBG(3) snowBG
    world.hallow_bg_style = r.u8()?; // setBG(4) hallowBG
    world.crimson_bg_style = r.u8()?; // setBG(5) crimsonBG
    world.desert_bg_style = r.u8()?; // setBG(6) desertBG
    world.ocean_bg_style = r.u8()?; // setBG(7) oceanBG
    // `WorldFile.cs:2168-2173`: the C# reads the stored countdown (`:2168`),
    // derives `Main.cloudBGAlpha` from it (`:2169`) and then OVERWRITES the
    // countdown with `-WorldGen.genRand.Next(8640, 86400)` (`:2170`). This
    // reader keeps the raw stored value for the re-save round-trip; the
    // countdown re-roll lives in the App (`CloudField::load_from_world`,
    // `cloud.rs`) on the bare `Main.rand` stand-in `NamedRngs::global`
    // (`WorldGen.genRand => Main.rand`, A09-0072), and the alpha derivation
    // seeds `Rain::cloud_bg` from this value at install (`app/mod.rs`).
    // numClouds (`:2171`) restores as-is. [a15-sec02-6: the in-reader re-roll
    // needs the live `WorldGen.genRand` threaded into `read` — cross-file.]
    // [a20-112: the App's `CloudField::load_from_world` re-rolls and
    // `saveglue` syncs the countdown back into `World`; a reader-side re-roll
    // would need the RNG in `wld/mod.rs` and would break the stored-value
    // round-trip the `wld/mod.rs` witnesses pin.]
    world.cloud_bg_active = r.i32()?; // cloudBGActive (`:2168`)
    world.num_clouds = r.i16()? as i32; // numClouds (`:2171`)
    // W4-f45: the wind target lands; `:2173` copies it to `windSpeedCurrent`
    // (the App restores both from this one field, `app/mod.rs`).
    world.wind_speed_target = r.f32()?; // windSpeedTarget (`:2172`)
    if version < 95 {
        return Ok(());
    }
    // WorldFile.cs:2178-2182 — today's angler list: a count then that many
    // names (W4-f45 claims the list; the C# clears it first).
    let anglers = r.i32()?;
    world.angler_who_finished_today.clear();
    for _ in 0..anglers.max(0) {
        world.angler_who_finished_today.push(r.string()?);
    }
    if version < 99 {
        return Ok(());
    }
    world.saved_angler = r.bool()?; // savedAngler
    if version < 101 {
        return Ok(());
    }
    world.angler_quest = r.i32()?; // anglerQuest (`WorldFile.cs:2192`, a plain int)
    if version < 104 {
        return Ok(());
    }
    world.saved_stylist = r.bool()?; // savedStylist
    if version >= 129 {
        world.saved_tax_collector = r.bool()?; // savedTaxCollector
    }
    if version >= 201 {
        world.saved_golfer = r.bool()?; // savedGolfer
    }
    // WorldFile.cs:2206-2224 — the invasion-start + cultist-delay gates the
    // S1-J-3b walk flattened: below 107 `invasionSizeStart` is not read at
    // all (`FakeLoadInvasionStart` re-derives it from the invasion pair,
    // `Main.cs:66307-66333`); below 108 the cultist delay defaults to 86400
    // (`CultistRitual.delayStart`). W4-f45 restores both gates.
    if version < 107 {
        if world.invasion_type > 0 && world.invasion_size > 0 {
            fake_load_invasion_start(world);
        }
    } else {
        world.invasion_size_start = r.i32()?;
    }
    if version < 108 {
        world.cultist_delay = 86400; // `CultistRitual.delayStart` (`:2219`)
    } else {
        world.cultist_delay = r.i32()?; // _tempCultistDelay (`:2223`, W4-f45)
    }
    if version < 109 {
        return Ok(());
    }
    // WorldFile.cs:2229 — `BannerSystem.Load` (`BannerSystem.cs:188-212`):
    // both dense arrays land (only the entries the arrays carry, `i <
    // Length`); the claimable half is read from `version >= 289` on.
    let kill_counts = r.i16()? as i32;
    for i in 0..kill_counts.max(0) as usize {
        let count = r.i32()?;
        if i < world.banner_kill_counts.len() {
            world.banner_kill_counts[i] = count;
        }
    }
    if version >= 289 {
        let claimable = r.i16()? as i32;
        for j in 0..claimable.max(0) as usize {
            let count = r.u16()?;
            if j < world.banner_claimable.len() {
                world.banner_claimable[j] = count;
            }
        }
    }
    if version < 128 {
        return Ok(());
    }
    world.fast_forward_to_dawn = r.bool()?;
    if version < 131 {
        return Ok(());
    }
    world.downed_fishron = r.bool()?; // downedFishron (S1-D-3 W-9)
    world.downed_martians = r.bool()?;
    world.downed_ancient_cultist = r.bool()?; // downedAncientCultist
    world.downed_moon_lord = r.bool()?; // downedMoonlord
    // W4-c39 exec: the seasonal bosses are World-owned now (the death
    // arms landed, research/114 §0.2) — the five rows read back.
    // W4-f45: the five seasonal bosses (`LoadWorldFlags:2243-2247`, v131+).
    world.downed_halloween_king = r.bool()?; // downedHalloweenKing
    world.downed_halloween_tree = r.bool()?; // downedHalloweenTree
    world.downed_christmas_ice_queen = r.bool()?; // downedChristmasIceQueen
    world.downed_christmas_santank = r.bool()?; // downedChristmasSantank
    world.downed_christmas_tree = r.bool()?; // downedChristmasTree
    if version < 140 {
        return Ok(());
    }
    world.downed_tower_solar = r.bool()?;
    world.downed_tower_vortex = r.bool()?;
    world.downed_tower_nebula = r.bool()?;
    world.downed_tower_stardust = r.bool()?;
    world.tower_active_solar = r.bool()?;
    world.tower_active_vortex = r.bool()?;
    world.tower_active_nebula = r.bool()?;
    world.tower_active_stardust = r.bool()?;
    world.lunar_apocalypse_is_up = r.bool()?;
    // WorldFile.cs:2261-2276: an active tower comes back at full shield —
    // `ShieldStrengthTowerMax` (`NPC.cs:6826-6837`: the normal power, halved
    // once the Moon Lord is downed), the tr-app `tower_shield_max` twin.
    let shield_max = if world.downed_moon_lord {
        world.lunar_shield_power_normal / 2
    } else {
        world.lunar_shield_power_normal
    };
    if world.tower_active_solar {
        world.tower_shield_solar = shield_max;
    }
    if world.tower_active_vortex {
        world.tower_shield_vortex = shield_max;
    }
    if world.tower_active_nebula {
        world.tower_shield_nebula = shield_max;
    }
    if world.tower_active_stardust {
        world.tower_shield_stardust = shield_max;
    }
    // WorldFile.cs:2277-2295 — the party snapshot (W4-f45): below 170 the
    // four temps reset (`:2279-2282` — the World defaults already match),
    // else manual/genuine/cooldown + a counted i32 slot list.
    if version >= 170 {
        world.party_manual = r.bool()?; // _tempPartyManual
        world.party_genuine = r.bool()?; // _tempPartyGenuine
        world.party_cooldown = r.i32()?; // _tempPartyCooldown
        let celebrants = r.i32()?;
        world.party_celebrants.clear();
        for _ in 0..celebrants.max(0) {
            world.party_celebrants.push(r.i32()?);
        }
    }
    // WorldFile.cs:2296-2309 — the sandstorm snapshot: below 174 the four
    // temps are zeroed (`:2298-2301`), else read back.
    if version >= 174 {
        world.sandstorm_happening = r.bool()?; // happening
        world.sandstorm_time_left = r.i32()?; // timeLeft
        world.sandstorm_severity = r.f32()?; // severity
        world.sandstorm_intended_severity = r.f32()?; // intendedSeverity
    }
    // WorldFile.cs:2310 — `DD2Event.Load`: below 178 nothing is read at all
    // (the C# clears the tiers below the gate, `DD2Event.cs:159-171`, `ResetProgressEntirely` `:173-181` — the World
    // defaults already false).
    if version >= 178 {
        world.saved_bartender = r.bool()?; // savedBartender (W4-f45)
        world.dd2_downed_t1 = r.bool()?; // DownedInvasionT1
        world.dd2_downed_t2 = r.bool()?; // DownedInvasionT2
        world.dd2_downed_t3 = r.bool()?; // DownedInvasionT3
    }
    // WorldFile.cs:2311-2338 — the remaining background styles. W4-g71 wiring:
    // the underworld + treeBG2..4 styles are port-owned now.
    if version > 194 {
        world.mushroom_bg_style = r.u8()?; // setBG(8) mushroomBG
    }
    if version >= 215 {
        world.underworld_bg_style = r.u8()?; // setBG(9) underworldBG
    }
    if version > 195 {
        for s in &mut world.forest_bg_styles[1..] {
            *s = r.u8()?; // setBG(10..12) treeBG2..4
        }
    } else {
        // `WorldFile.cs:2333-2338`: a pre-196 file carries no treeBG2..4 bytes;
        // the C# copies treeBG1 into all three slots (D5-10).
        let tree_bg1 = world.forest_bg_styles[0];
        world.forest_bg_styles[1..].fill(tree_bg1);
    }
    if version >= 204 {
        world.combat_book_was_used = r.bool()?; // combatBookWasUsed
    }
    // WorldFile.cs:2343-2356 — the lantern night snapshot (W4-f45): below
    // 207 the four temps reset (`:2345-2348` — the World defaults match).
    if version >= 207 {
        world.lantern_night_cooldown = r.i32()?; // _tempLanternNightCooldown
        world.lantern_night_genuine = r.bool()?; // _tempLanternNightGenuine
        world.lantern_night_manual = r.bool()?; // _tempLanternNightManual
        world.lantern_night_next_night_is_genuine = r.bool()?; // _tempLanternNightNextNightIsGenuine
    }
    // WorldFile.cs:2357 / `TreeTops.Load` (`TreeTopsInfo.cs:51-63`): the
    // `>=211` arm reads `min(count, 13)` entries; the pre-211 arm seeds the 13
    // variations from the world's own styles (B1).
    if version >= 211 {
        // `TreeTopsInfo.Load` (`:51-63`): the count then `min(count, 13)`
        // i32 variations; a negative count reads none (D5-4/D5-5).
        let tops = r.i32()?;
        // `TreeTopsInfo.cs:58-62`: `for (i = 0; i < num && i < 13; i++)` — the
        // C# consumes only `min(count, 13)` ints; it does NOT skip an excess
        // count (D5-5), so the cursor must stay exactly here too.
        let count = tops.clamp(0, TREE_TOP_VARIATIONS) as usize;
        for i in 0..count {
            // The C# `_variations[i] = reader.ReadInt32()` (`TreeTopsInfo.cs:58-62`)
            // is an `int` (`_variations` is `int[13]`, `:40`) with no range
            // check; `World.tree_tops` is `[i32; 13]`, so the value is stored
            // unclamped and round-trips unchanged (c28798-c28806).
            world.tree_tops[i] = r.i32()?;
        }
    } else {
        // `TreeTopsInfo.cs:53-57` carries no tree-top block for a pre-211 file;
        // `CopyExistingWorldInfo` (`:217-232`) seeds the 13 variations from the
        // styles read just above — `Main.treeStyle[0..3]` then corrupt/jungle/
        // snow/hallow/crimson/desert/ocean/mushroom/underworld. Without this
        // the loader leaves zeros that a re-save would persist (B1).
        // c3207: the C# `_variations` is `int[]` and `World.tree_tops` is
        // `[i32; 13]`, so the int styles copy verbatim.
        for i in 0..world.tree_style.len() {
            world.tree_tops[i] = world.tree_style[i];
        }
        world.tree_tops[4] = i32::from(world.corrupt_bg_style);
        world.tree_tops[5] = i32::from(world.jungle_bg_style);
        world.tree_tops[6] = i32::from(world.snow_bg_style);
        world.tree_tops[7] = i32::from(world.hallow_bg_style);
        world.tree_tops[8] = i32::from(world.crimson_bg_style);
        world.tree_tops[9] = i32::from(world.desert_bg_style);
        world.tree_tops[10] = i32::from(world.ocean_bg_style);
        world.tree_tops[11] = i32::from(world.mushroom_bg_style);
        world.tree_tops[12] = i32::from(world.underworld_bg_style);
    }
    // WorldFile.cs:2358-2477 — forced seasons, ore tiers, pets, post-1.4 bosses, the
    // unlocked spawns and the combat books.
    if version >= 212 {
        // W4-f39: the moon-event temporary season (`Main.cs:11204-11240`).
        world.force_halloween_for_today = r.bool()?; // forceHalloweenForToday
        world.force_xmas_for_today = r.bool()?; // forceXMasForToday
    }
    if version >= 216 {
        // WorldFile.cs:2368-2374 — the pre-hardmode quartet.
        world.ore_tiers.copper = r.i32()?;
        world.ore_tiers.iron = r.i32()?;
        world.ore_tiers.silver = r.i32()?;
        world.ore_tiers.gold = r.i32()?;
    } else {
        // WorldFile.cs:2375-2381 — the pre-216 reset arm; the post-load
        // `CheckSavedOreTiers` (`:810`) then re-derives them from the tiles.
        world.ore_tiers.copper = -1;
        world.ore_tiers.iron = -1;
        world.ore_tiers.silver = -1;
        world.ore_tiers.gold = -1;
    }
    if version >= 217 {
        // WorldFile.cs:2382-2387 — the three town-pet licenses (a6/g87,
        // deduped at the batch-L merge).
        // WorldFile.cs:2382-2387 — the three town-pet licenses (W4-g87).
        // W4-f45: the pet-license trio lands (`:2382-2387`); the f43 lane's
        // `TailFlags.bought_*` consumers read them.
        world.bought_cat = r.bool()?; // boughtCat
        world.bought_dog = r.bool()?; // boughtDog
        world.bought_bunny = r.bool()?; // boughtBunny
    }
    if version >= 223 {
        world.downed_empress_of_light = r.bool()?; // downedEmpressOfLight (W4-d125 + W4-f45)
        world.downed_queen_slime = r.bool()?; // downedQueenSlime
    }
    if version >= 240 {
        world.downed_deerclops = r.bool()?;
    }
    if version >= 250 {
        // WorldFile.cs:2412-2419 — W4-f43b: owned for the blue slime's
        // arrival gate (`Main.cs:67753-67756`); W4-f45 keeps the same single
        // byte (the merge union had doubled it).
        world.unlocked_slime_blue_spawn = r.bool()?; // unlockedSlimeBlueSpawn
    }
    if version >= 251 {
        // WorldFile.cs:2420-2441 — the eight unlocks in write order; W4-f45
        // claims the six arrival unlocks beside the party girl/princess.
        world.unlocked_merchant_spawn = r.bool()?; // unlockedMerchantSpawn
        world.unlocked_demolitionist_spawn = r.bool()?; // unlockedDemolitionistSpawn
        world.unlocked_party_girl = r.bool()?; // unlockedPartyGirlSpawn
        world.unlocked_dye_trader_spawn = r.bool()?; // unlockedDyeTraderSpawn
        world.unlocked_truffle_spawn = r.bool()?; // unlockedTruffleSpawn
        world.unlocked_arms_dealer_spawn = r.bool()?; // unlockedArmsDealerSpawn
        world.unlocked_nurse_spawn = r.bool()?; // unlockedNurseSpawn
        world.unlocked_princess = r.bool()?; // unlockedPrincessSpawn
    }
    // WorldFile.cs:2442-2477 — the vol-two/satchel pair and the seven slime
    // unlocks, one byte each in the C# order. The merge union had stacked the
    // W4-g89e / W4-g90 / W4-f43b / W4-f45 halves on top of each other,
    // over-reading 15 bytes; this is the exact C# walk.
    if version >= 259 {
        world.combat_book_volume_two_was_used = r.bool()?; // combatBookVolumeTwoWasUsed
    }
    if version >= 260 {
        world.peddlers_satchel_was_used = r.bool()?; // peddlersSatchelWasUsed
    }
    if version >= 261 {
        world.unlocked_slime_green_spawn = r.bool()?; // unlockedSlimeGreenSpawn
        world.unlocked_slime_old_spawn = r.bool()?; // unlockedSlimeOldSpawn
        world.unlocked_slime_purple_spawn = r.bool()?; // unlockedSlimePurpleSpawn
        world.unlocked_slime_rainbow_spawn = r.bool()?; // unlockedSlimeRainbowSpawn
        world.unlocked_slime_red_spawn = r.bool()?; // unlockedSlimeRedSpawn
        world.unlocked_slime_yellow_spawn = r.bool()?; // unlockedSlimeYellowSpawn
        world.unlocked_slime_copper_spawn = r.bool()?; // unlockedSlimeCopperSpawn
    }
    // WorldFile.cs:2478-2533 — the moondial, the forced seasons, the secret seeds, the
    // meteor shower, the team spawns and the extra spawn points.
    if version >= 264 {
        world.fast_forward_to_dusk = r.bool()?;
        world.moondial_cooldown = r.u8()?;
    }
    if version >= 287 {
        // W4-f45: the two forced-season bytes are the endlessHalloween/
        // endlessChristmas micro-seed mirrors (`WorldGen.cs:554-561`).
        if r.bool()? {
            world.micro_seeds.insert(crate::seeds::MicroSeedFlags::ENDLESS_HALLOWEEN);
        }
        if r.bool()? {
            world.micro_seeds.insert(crate::seeds::MicroSeedFlags::ENDLESS_CHRISTMAS);
        }
    }
    if version >= 288 {
        if r.bool()? {
            world.micro_seeds.insert(crate::seeds::MicroSeedFlags::VAMPIRISM); // vampireSeed
        }
    }
    if version >= 296 {
        if r.bool()? {
            world.micro_seeds.insert(crate::seeds::MicroSeedFlags::WORLD_IS_INFECTED); // infectedSeed
        }
    }
    if version >= 291 {
        // W4-f45: the starfall pair lands (`SetOngoingToTemps:178-179` restores
        // them to `WorldGen.meteorShowerCount` / `Main.coinRain`).
        world.meteor_shower_count = r.i32()?; // _tempMeteorShowerCount (`:2516`)
        world.coin_rain = r.i32()?; // _tempCoinRain (`:2517`)
    }
    if version >= 297 {
        if r.bool()? {
            world.micro_seeds.insert(crate::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS); // teamBasedSpawnsSeed
        }
        // `ExtraSpawnPointManager.Read` (`ExtraSpawnPointManager.cs:437-447`):
        // a count byte then that many (i16 X, i16 Y) pairs (W4-f45).
        let extra = r.u8()? as i32;
        world.extra_spawn_points.clear();
        for _ in 0..extra.max(0) {
            world.extra_spawn_points.push((r.i16()?, r.i16()?));
        }
    }
    if version >= 304 {
        if r.bool()? {
            world.micro_seeds.insert(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS); // dualDungeonsSeed
        }
    }
    if version >= 323 {
        if r.bool()? {
            world.micro_seeds.insert(crate::seeds::MicroSeedFlags::MORE_LIGHTNING); // moreLightningSeed
        }
        if r.bool()? {
            world.micro_seeds.insert(crate::seeds::MicroSeedFlags::NO_LIGHTNING); // noLightningSeed
        }
    }
    // `:2537` - `Main.noSpidersSeed = version >= 328 && reader.ReadBoolean();`
    // (a15-sec02-1): the byte exists ONLY in 1.4.6.x files (the port now
    // writes FORMAT_VERSION 329, see the write-side note above), so it is
    // consumed here for a retail 328+ import and on every port save.
    if version >= 328 {
        world.no_spiders_seed = r.bool()?;
    }
    // `FixNoSpidersWorlds` (`WorldFile.cs:3342-3362`): the 1.4.6 migration
    // that runs right after the seed-flag block (`:2538`). A file written
    // BEFORE 329 whose seed text names `noSpiderCaves` either latches
    // `noSpidersSeed` (fewer than four seed tokens) or rewrites the text to
    // the `creepy crawlies` replacement and re-derives the seed number.
    if version <= 328 {
        fix_no_spiders_worlds(world);
    }
    // WorldFile.cs:2540-2543 — the legacy u32 only 299..312 read.
    if (299..313).contains(&version) {
        r.skip(4)?;
    }
    // WorldFile.cs:2544 — `WorldGen.Manifest = WorldManifest.Deserialize(
    // (version < 299) ? "" : reader.ReadString())`: `Deserialize("")` and the
    // catch fallback both return a fresh `WorldManifest` (`WorldManifest.cs:
    // 34-48`), whose `Serialize()` (`:50-53`) is the canonical empty object the
    // writer emits for an empty `manifest_json` (a20-109). A valid retail
    // manifest object survives verbatim (D5-6); a pre-299 file, an empty
    // string or a non-object/corrupt JSON lands the canonical empty manifest.
    const EMPTY_MANIFEST_JSON: &str =
        "{\"GenPassResults\":[],\"Version\":null,\"GitSHA\":null,\"FinalHash\":null}";
    if version >= 299 {
        // `.NET` string; the reader's `string()` already bails on a bad prefix.
        world.manifest_json = r.string()?;
    }
    let manifest_ok = match serde_json::from_str::<serde_json::Value>(&world.manifest_json) {
        Ok(value) => value.is_object(),
        Err(_) => false,
    };
    if !manifest_ok {
        world.manifest_json = EMPTY_MANIFEST_JSON.to_string();
    }
    Ok(())
}

/// `WorldFile.FixNoSpidersWorlds` (`WorldFile.cs:3342-3362`, called at
/// `:2538`): on a load of a file older than 329, a seed text naming
/// `noSpiderCaves` either latches `Main.noSpidersSeed` (when fewer than four
/// resolved secret-seed tokens are present) or rewrites that one token to
/// `creepy crawlies` and re-derives the seed number through
/// `WorldFileData.SetSeed` (text + `TranslateSeed`).
///
/// `ParseSecretSeedCodes` (`:3320-3330`) maps every `|`-token through
/// `WorldGen.SecretSeed.TryGet` (`WorldGen.cs:473-496`): the normalised text
/// (`Regex.Replace(ToLower(), "[^a-z0-9]+", "")`) is compared to the
/// registered `_code` through `Secrets.ToSecret` (`Secrets.cs:16-28`). On a
/// fresh load the `_plaintext` cache is empty, so the hash match is the whole
/// lookup; [`crate::seeds::micro_seed_for_text`] is that stateless resolver
/// (c3208 / a20-111).
fn fix_no_spiders_worlds(world: &mut World) {
    if world.seed_text.trim().is_empty() {
        return;
    }
    let tokens: Vec<&str> = world.seed_text.split('|').collect();
    let code_of = |token: &str| -> Option<&'static str> {
        crate::seeds::micro_seed_for_text(&crate::seeds::normalise_seed_text(token))
    };
    let codes: Vec<&str> = tokens.iter().filter_map(|t| code_of(*t)).collect();
    if !codes.contains(&"noSpiderCaves") {
        return;
    }
    if codes.len() < 4 {
        world.no_spiders_seed = true;
        return;
    }
    let rewritten: String = tokens
        .iter()
        .map(|t| {
            if code_of(*t) == Some("noSpiderCaves") {
                "creepy crawlies"
            } else {
                *t
            }
        })
        .collect::<Vec<_>>()
        .join("|");
    world.set_seed_text(rewritten.clone());
    // `WorldFileData.SetSeed` (`:383-387`): `_seed = TranslateSeed(text)`.
    // `World.seed` is the zero-extended u32 form the header reader stores
    // (`wld/mod.rs` `as u32 as u64`), matching `WorldFileData._seed`'s int.
    world.seed = crate::seeds::translate_seed(&rewritten) as u32 as u64;
}

/// `Main.FakeLoadInvasionStart` (`Main.cs:66307-66333`): the pre-107 load's
/// `invasionSizeStart` re-derivation from the invasion pair — the per-type
/// (base, step) ladder, then `base + ceil((size - base) / step) * step` when
/// the ceiling is positive. W4-f45 (the `LoadWorldFlags:2206-2216` gate).
fn fake_load_invasion_start(world: &mut World) {
    let (base, step) = match world.invasion_type {
        1 | 2 => (80, 40),
        3 => (120, 60),
        4 => (160, 40),
        _ => (0, 0),
    };
    // The C# divides by `num2` unconditionally; the port guards the unknown
    // type's zero step (the C# would throw there — an unreachable file shape).
    let waves = if step > 0 {
        ((world.invasion_size - base) as f32 / step as f32).ceil() as i32
    } else {
        0
    };
    world.invasion_size_start = base;
    if waves > 0 {
        world.invasion_size_start += waves * step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wld::{parse, to_bytes, sections::SectionData};

    /// Writes a v329 file with `seed_text` and parses it, optionally after
    /// stamping the header with an older version. v328 and v329 share the
    /// flags shape (both carry `noSpidersSeed`, `LoadWorldFlags:2537`); the
    /// only difference under test is `FixNoSpidersWorlds`'s `_versionNumber >
    /// 328` gate (`WorldFile.cs:3344`).
    fn parse_at_version(seed_text: &str, version: i32) -> World {
        let mut world = World::new("Spider".into(), 8, 6);
        world.set_seed_text(seed_text);
        let mut buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        buf[0..4].copy_from_slice(&version.to_le_bytes());
        parse(&buf).expect("the seeded file parses")
    }

    /// c3208 / a20-115: the v329 writer carries the `noSpidersSeed` byte
    /// (`SaveWorldFlags:1446`) and the v329 reader round-trips it
    /// (`LoadWorldFlags:2537`), while the `FixNoSpidersWorlds` migration only
    /// runs on files older than 329 (`WorldFile.cs:3344` `if (_versionNumber
    /// > 328) return;`).
    #[test]
    fn c3208_the_no_spiders_byte_round_trips_and_the_329_gate_skips_the_fix() {
        let mut world = World::new("SpiderByte".into(), 8, 6);
        world.no_spiders_seed = true;
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        assert_eq!(
            crate::wld::SectionTable::open(&buf).expect("opens").version(),
            329,
            "SaveFileFormatHeader:1191 writes 329"
        );
        let back = parse(&buf).expect("the byte parses");
        assert!(back.no_spiders_seed, "noSpidersSeed byte round-trips");

        // A v329 file is never migrated: `_versionNumber > 328` returns at
        // WorldFile.cs:3344 before ParseSecretSeedCodes runs.
        let w = parse_at_version("arachnophobia", 329);
        assert!(!w.no_spiders_seed, "v329 skips FixNoSpidersWorlds");
        assert_eq!(w.seed_text, "arachnophobia", "v329 keeps the seed text");
    }

    /// c3208 / a20-111: on a pre-329 file `FixNoSpidersWorlds` resolves each
    /// `|`-token through `WorldGen.SecretSeed.TryGet` (`WorldGen.cs:473-496`:
    /// `Regex.Replace(ToLower(), "[^a-z0-9]+", "")` then
    /// `Secrets.ToSecret` == `_code`). A single resolved `noSpiderCaves`
    /// token (< 4 resolved seeds) latches `Main.noSpidersSeed = true`
    /// (`WorldFile.cs:3353-3357`); the text is left untouched.
    #[test]
    fn c3208_fewer_than_four_resolved_seeds_latches_no_spiders() {
        // "arachnophobia" is the noSpiderCaves plaintext (its BCrypt code is
        // SPlOdka0fv8wUovao6u3VB7ZS+IbcPDu, WorldGen.cs:371). Non-secret
        // tokens do not count: ParseSecretSeedCodes filters TryGet nulls
        // (WorldFile.cs:3327-3329).
        let w = parse_at_version("arachnophobia|12345|not a seed|also not", 328);
        assert!(w.no_spiders_seed, "latch arm: Main.noSpidersSeed = true");
        assert_eq!(
            w.seed_text, "arachnophobia|12345|not a seed|also not",
            "the latch arm does not call SetSeed"
        );
        assert_eq!(
            w.seed,
            crate::seeds::translate_seed(&w.seed_text) as u32 as u64,
            "the load's TranslateSeed is unchanged"
        );
    }

    /// c3208 / a20-111: with four resolved secret-seed tokens
    /// (`list.Count >= 4`, `WorldFile.cs:3353-3361`) every token resolving to
    /// `noSpiderCaves` is rewritten to "creepy crawlies" and
    /// `WorldFileData.SetSeed(seedText)` re-derives `_seed` (`:383-387`);
    /// the other tokens — including their original casing — are preserved.
    #[test]
    fn c3208_four_resolved_seeds_rewrite_the_no_spider_token() {
        // "Arachnophobia" and "Pumpkin Season" normalise to the two verified
        // plaintexts (`seeds.rs` golden vectors); `ParseSecretSeedCodes` keeps
        // duplicates, so the list count is 4.
        let text = "Arachnophobia|Pumpkin Season|pumpkinseason|ARACHNOPHOBIA";
        let expected = "creepy crawlies|Pumpkin Season|pumpkinseason|creepy crawlies";
        let w = parse_at_version(text, 328);
        assert_eq!(w.seed_text, expected, "only the noSpiderCaves tokens are replaced");
        assert_eq!(
            w.seed,
            crate::seeds::translate_seed(expected) as u32 as u64,
            "SetSeed re-derives _seed = TranslateSeed(text)"
        );
        assert!(
            !w.no_spiders_seed,
            "the rewrite arm does not latch Main.noSpidersSeed"
        );
        // The same file at 329 is untouched by the migration.
        let w329 = parse_at_version(text, 329);
        assert_eq!(w329.seed_text, text, "v329 skips the migration");
    }

    /// c3208 / a20-111: the resolver must hash the normalised token, not
    /// compare it to the registry id. The old id-comparison accepted a
    /// literal "noSpiderCaves" token and rejected the real plaintext
    /// "arachnophobia" — the opposite of `SecretSeed.TryGet`
    /// (`WorldGen.cs:484-494`).
    #[test]
    fn c3208_the_literal_registry_id_is_not_a_secret_seed_plaintext() {
        let w = parse_at_version("noSpiderCaves|pumpkinseason|bring a towel|x", 328);
        assert!(
            !w.no_spiders_seed,
            "the id string does not hash to the registered code"
        );
        assert_eq!(
            w.seed_text, "noSpiderCaves|pumpkinseason|bring a towel|x",
            "no noSpiderCaves token resolved"
        );
    }

    /// c3204 (a20-110) — `SaveWorldFlags` writes LastPlayed as
    /// `DateTime.UtcNow.ToBinary()` at save time (`WorldFile.cs:1268`). The
    /// section writer is pure over `World`, so the save-time clock is the
    /// caller's pre-stamp (`crate::clock::utc_now_binary()`, the Utc
    /// `ToBinary` bit set — `clock.rs:42-50`); this pins the time block layout
    /// and the stamped-word round trip.
    #[test]
    fn c3204_last_played_writes_the_prestamped_utc_clock_contract() {
        let mut world = World::new("Clock".into(), 8, 6);
        world.creation_time = crate::clock::to_binary_utc(639_305_568_000_000_000);
        world.last_played = crate::clock::utc_now_binary();
        assert!(world.last_played > crate::clock::TICKS_AT_UNIX_EPOCH);
        assert_ne!(
            world.last_played & 0x4000_0000_0000_0000,
            0,
            "DateTime.UtcNow.ToBinary() carries the Utc kind bit (:1268)"
        );
        let mut w = crate::binio::Writer::new();
        write_times(&mut w, &world);
        let bytes = w.into_inner();
        assert_eq!(bytes.len(), 16, "two ToBinary longs");
        assert_eq!(&bytes[0..8], &(world.creation_time as u64).to_le_bytes());
        assert_eq!(
            &bytes[8..16],
            &(world.last_played as u64).to_le_bytes(),
            "the pre-stamped save-time clock is the LastPlayed word"
        );
        let buf = to_bytes(&world, &SectionData::default(), 1).expect("writes");
        let back = parse(&buf).expect("parses");
        assert_eq!(back.last_played, world.last_played);
    }

    /// c3207 / a20-114 / c28798-c28806: `TreeTopsInfo.Load` reads `int`
    /// variations into `int[13]` with no range check (`TreeTopsInfo.cs:40`,
    /// `:58-62`), so any i32 from the file must be preserved. `World::tree_tops`
    /// is `[i32; 13]`, so 300 and -5 round-trip unchanged.
    #[test]
    fn c3207_tree_top_variations_round_trip_any_i32() {
        let mut world = World::new("TreeTops".into(), 8, 6);
        world.tree_tops = std::array::from_fn(|i| i as i32 + 1);
        let mut w = crate::binio::Writer::new();
        write(&mut w, &world);
        let mut bytes = w.into_inner();
        let pattern: Vec<u8> = world
            .tree_tops
            .iter()
            .flat_map(|&v| v.to_le_bytes())
            .collect();
        let at = bytes
            .windows(pattern.len())
            .position(|b| b == pattern.as_slice())
            .expect("the 13-variation tree-top table");
        bytes[at..at + 4].copy_from_slice(&300i32.to_le_bytes());
        bytes[at + 4..at + 8].copy_from_slice(&(-5i32).to_le_bytes());
        let mut r = crate::wld::Reader::new(&bytes);
        let mut back = World::new("TreeTops".into(), 8, 6);
        read(&mut r, &mut back, 329).expect("out-of-range tree-top values do not fail the load");
        assert_eq!(back.tree_tops[0], 300, "C# keeps the full int32");
        assert_eq!(back.tree_tops[1], -5, "negative int32 is preserved");
        assert_eq!(&back.tree_tops[2..], &world.tree_tops[2..]);
    }

    /// c29790-c29797: `LoadWorldFlags`/`SaveWorldFlags` keep the ice/jungle/hell
    /// back styles and `moonPhase` as full `int` (`WorldFile.cs:2091-2093,2100`
    /// read / `:1284-1286,1293` write), not a truncated byte: out-of-byte values
    /// round-trip unchanged.
    #[test]
    fn c29790_back_styles_and_moon_phase_round_trip_any_i32() {
        let mut world = World::new("BackStyles".into(), 8, 6);
        world.ice_back_style = 300;
        world.jungle_back_style = -5;
        world.hell_back_style = 1000;
        world.moon_phase = -7;
        let mut w = crate::binio::Writer::new();
        write(&mut w, &world);
        let bytes = w.into_inner();
        let mut r = crate::wld::Reader::new(&bytes);
        let mut back = World::new("BackStyles".into(), 8, 6);
        read(&mut r, &mut back, 329).expect("out-of-byte style/moon values load");
        assert_eq!(back.ice_back_style, 300, "iceBackStyle keeps the full int32");
        assert_eq!(back.jungle_back_style, -5, "jungleBackStyle keeps the sign");
        assert_eq!(back.hell_back_style, 1000, "hellBackStyle keeps the full int32");
        assert_eq!(back.moon_phase, -7, "moonPhase keeps the full int32");
    }

    /// c3209 / a20-113: `WorldFileData.SetSeed` (`WorldFileData.cs:383-387`)
    /// stores `_seed = TranslateSeed(text)`, an `int` (`Crc32.Calculate`,
    /// `:389-400`, can be negative). The header parser zero-extends that int to
    /// `u64` (`wld/mod.rs` `as u32 as u64`), so the `FixNoSpidersWorlds` rewrite
    /// must zero-extend too: the old `as i64 as u64` sign-extended a negative
    /// CRC into `0xFFFF_FFFF_xxxxxxxx`.
    #[test]
    fn c3209_rewritten_seed_zero_extends_a_negative_crc() {
        let text = "Arachnophobia|Pumpkin Season|pumpkinseason|ARACHNOPHOBIA";
        let expected = "creepy crawlies|Pumpkin Season|pumpkinseason|creepy crawlies";
        let crc = crate::seeds::translate_seed(expected);
        assert!(crc < 0, "the rewritten seed text hashes to a negative i32 CRC");
        let w = parse_at_version(text, 328);
        assert_eq!(w.seed_text, expected, "FixNoSpidersWorlds rewrote the tokens");
        assert_eq!(
            w.seed,
            crc as u32 as u64,
            "SetSeed stores the int zero-extended like the header reader"
        );
        assert_eq!(w.seed >> 32, 0, "the high word stays zero (no sign extension)");
    }
}
