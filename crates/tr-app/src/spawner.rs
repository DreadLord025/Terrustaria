//! Port of the NPC spawning pipeline in `Terraria/NPC.cs` (`Spawner`):
//! `TrySpawnAnNPC` — spawn-rate modifiers, the spawn-area scan, the on-screen
//! and free-space checks, and the default surface day/night enemy selection
//! for the kinds implemented in `npc.rs`.
//!
//! Biome-specific spawn tables (corruption, jungle, hallow, dungeon, ...) are
//! part of the much larger `Spawner.SpawnAnNPC` switch and are out of scope
//! here; when a chosen C# type has no `NpcKind` equivalent the attempt simply
//! returns `None` (the original would spawn that type).

use tr_core::{UnifiedRandom, World, TILE_PX};

use crate::npc::{Npc, NpcKind, SlimeVariant};

/// `NPC.defaultSpawnRate` (set in `NPC.cs:6197`).
pub const DEFAULT_SPAWN_RATE: i32 = 600;
/// `NPC.defaultMaxSpawns` (set in `NPC.cs:6199`).
pub const DEFAULT_MAX_SPAWNS: i32 = 5;
/// `NPC.sWidth` / `NPC.sHeight` (NPC.cs:6798-6800).
pub const S_WIDTH: i32 = 1920;
pub const S_HEIGHT: i32 = 1200;
/// `Main.UnderworldLayer` (Main.cs:3000).
pub const UNDERWORLD_LAYER: fn(i32) -> i32 = |max_tiles_y| max_tiles_y - 200;
/// `Spawner.spawnSpaceX/Y` (NPC.cs:146-148): the clear-tile rect an NPC needs.
const SPAWN_SPACE_X: i32 = 2;
const SPAWN_SPACE_Y: i32 = 3;

/// `NPC.npcSlots` (`NPC.cs:6191`, the `SetDefaults` table). `CheckActive`
/// sums this weight into `player.nearbyActiveNPCs` (`NPC.cs:78874-78878`)
/// for the spawn-rate crowd gate. The extract covers the explicit
/// `npcSlots = X` rows and the `this.type >= a && this.type <= b` group
/// blocks in `SetDefaults` (`NPC.cs:8466+`); everything else keeps the
/// 1f default (`:6191`/`:8466+`). The negative-net-id slime variants -1..-10
/// call `SetDefaults_ForNetId(num, spawnparams, scale)` (`:7695-7790`)
/// WITHOUT any `npcSlots *= scale` row, so a slime keeps the 1f default too;
/// the scale multiply exists only in the non-slime size variants -11..-65
/// (`:7804`..`:8367`), which persist their final weight in `Npc::npc_slots`
/// ([`spawn_net_id_variant`]). A zero value is the `Npc::new` sentinel.
pub(crate) fn npc_slots(n: &Npc) -> f32 {
    if n.npc_slots > 0.0 {
        return n.npc_slots;
    }
    let base: f32 = match crate::npc::wire_net_id(n.kind) as i32 {
        4 => 5.0,
        7 => 3.5,
        13 => 5.0,
        16 => 2.0,
        24 => 3.0,
        32 => 2.0,
        34 => 0.75,
        35 => 6.0,
        39 => 6.0,
        49 => 0.5,
        50 => 5.0,
        51 => 0.5,
        58 => 0.5,
        60 => 0.5,
        62 => 2.0,
        66 => 2.0,
        70 => 0.3,
        71 => 2.0,
        72 => 0.3,
        74 => 0.4,
        87 => 5.0,
        93 => 0.5,
        98 => 3.5,
        102 => 0.5,
        113 => 10.0,
        125..=126 => 5.0,
        127 => 6.0,
        134..=136 => 5.0,
        150..=152 => 0.5,
        153 => 2.0,
        154 => 1.5,
        156 => 2.0,
        157 => 0.5,
        158..=159 => 2.0,
        163..=165 => 0.5,
        176 => 1.5,
        222 => 7.0,
        226 => 0.5,
        236..=237 => 0.75,
        238 => 0.5,
        241 => 0.5,
        245 => 5.0,
        252 => 0.5,
        256..=260 => 0.3,
        261 => 0.0,
        262 => 16.0,
        265 => 0.0,
        266 => 6.0,
        281..=286 => 2.0,
        289 => 0.75,
        297..=298 => 0.4,
        300 => 0.25,
        304 => 0.3,
        305..=314 => 0.5,
        325 => 3.0,
        327 => 5.0,
        328 => 0.0,
        338..=340 => 0.5,
        343 => 2.0,
        344 => 3.0,
        345 => 5.0,
        346 => 4.0,
        347..=349 => 1.5,
        351 => 1.75,
        352 => 2.0,
        355 => 0.2,
        356 => 0.25,
        357 => 0.1,
        358 => 0.2,
        359..=360 => 0.5,
        370 => 10.0,
        374..=375 => 0.15,
        377 => 0.1,
        379..=380 => 0.0,
        384 => 0.0,
        385 => 0.75,
        388 => 1.5,
        389..=391 => 0.5,
        392 => 0.0,
        395..=398 => 6.0,
        399..=401 => 0.0,
        405 => 2.0,
        407 => 3.0,
        409 => 3.0,
        410 => 0.5,
        412 => 2.0,
        413..=414 => 0.0,
        417 => 2.0,
        420 => 3.0,
        422 => 0.0,
        424 => 2.0,
        427 => 0.5,
        429 => 2.0,
        437..=438 => 0.0,
        439 => 10.0,
        440 => 0.0,
        442 => 0.4,
        444 => 0.25,
        446 => 0.1,
        447 => 0.25,
        448 => 0.1,
        453 => 7.0,
        454 => 5.0,
        462 => 0.5,
        472 => 0.1,
        478 => 0.0,
        479 => 0.1,
        483 => 0.5,
        484..=487 => 0.1,
        493 => 0.0,
        507 => 0.0,
        510 => 5.0,
        511..=512 => 0.0,
        513 => 4.0,
        514..=515 => 0.0,
        517 => 0.0,
        524..=527 => 0.5,
        532 => 0.75,
        533 => 2.0,
        537 => 2.0,
        548..=549 => 0.0,
        551..=578 => 0.0,
        580..=581 => 0.8,
        582 => 0.4,
        595..=601 => 0.25,
        604..=605 => 0.25,
        606 => 0.1,
        610 => 0.25,
        611 => 0.4,
        612..=613 => 0.25,
        620 => 0.0,
        621 => 5.0,
        622..=623 => 0.0,
        634 => 0.5,
        636 => 16.0,
        653 => 0.25,
        654 => 0.2,
        655 => 0.5,
        657 => 5.0,
        661 => 0.25,
        668 => 10.0,
        669 => 0.25,
        677 => 0.2,
        689 => 0.4,
        690 => 0.0,
        693 => 2.0,
        _ => 1.0,
    };
    // `NPC.cs:7695-7790` — the slime net ids -1..-10 never scale `npcSlots`
    // (`SetDefaults_ForNetId` sets only `scale` there). The non-slime net ids
    // -11..-65 (`:7804`..`:8367`) store their final weight on `n.npc_slots`.
    base
}

// The spawner's draws are `Main.rand.Next(...)` under the `SpawnNPC` swap —
// the persistent `UnifiedRandom` stream the npcs pass binds per tick
// (`world_sim/npcs.rs`).

/// Inputs to one spawn attempt, mirroring what `Spawner` reads off `Main` and
/// the `Player` in `SetSpawnFlags`.
/// The world/scene state `GetSpawnRate` reads (`NPC.cs:473-810`). Everything
/// the ported simulation cannot supply yet stays `false`/`0` — the chain
/// branches still run in the vanilla order so future systems only flip flags.
#[derive(Clone, Copy)]
pub struct SpawnFlags {
    pub hard_mode: bool,
    pub blood_moon: bool,
    pub eclipse: bool,
    /// `NPC.Spawner.fairyLog` (`NPC.cs:150`, `:5829`): a Mystic Log
    /// Fairy stump exists in the world (`MysticLogFairiesEvent.cs:135-166`).
    /// `CheckToSpawnUndergroundFairy` reads it. The port has no
    /// `MysticLogFairiesEvent` (kill.rs's scan note), so the feed stays
    /// constants-off — default false.
    pub fairy_log: bool,
    /// `Main.pumpkinMoon || Main.snowMoon`.
    pub moon_event: bool,
    /// `DD2Event.Ongoing` — the Old One's Army invasion is live. With
    /// `zone_old_one_army` it resets the moon-event pacing to the stock
    /// rate/cap (`NPC.cs:777-781`). Feed: `World.dd2_event_ongoing`.
    pub dd2_ongoing: bool,
    /// `Player.ZoneOldOneArmy` — near the Eternia Crystal portal. Gates the
    /// DD2 reset (`NPC.cs:777`) and the town-block exclusion (`:800`). Feed:
    /// `SceneMetrics.old_one_army` (`world_sim/npcs.rs` — cross-file,
    /// constants-off here until wired).
    pub zone_old_one_army: bool,
    /// `Main.dontStarveWorld` (`World.seeds` DONT_STARVE) — the spider
    /// band's depth-gate override (`NPC.cs:1149-1152`) and the Stylist
    /// arm's flag7 override (`:1663-1666`). W4-g41 spawn-pool port;
    /// default false (the classic path).
    pub dont_starve: bool,
    pub zone_dungeon: bool,
    /// `NPC.downedBoss3` (Skeletron defeated).
    pub downed_boss3: bool,
    /// `Spawner.hardDungeon` (`NPC.cs:380`): `NPC.downedPlantBoss &&
    /// Main.hardMode` — the hardmode-dungeon roster's gate (the 289 Giant
    /// Cursed Skull roll `:2683-2687` included). Plantera-gated, NOT just
    /// hardmode.
    pub hard_dungeon: bool,
    pub zone_sandstorm: bool,
    // Audit 4 c21345: `sandstorm_happening` (`Sandstorm.Happening`) and
    // `downed_boss1` (`NPC.downedBoss1`) used to be duplicated here and on
    // `SpawnContext` (consumers read different copies). They now live ONLY on
    // `SpawnContext` (single source, like the C# globals).
    pub zone_underground_desert: bool,
    pub zone_jungle: bool,
    pub zone_evil: bool,
    /// `Player.ZoneCorrupt` (`NPC.cs:382`): the Devourer arm tests it
    /// directly (`:3711`), independent of `zone_crimson` — `zone_evil` folds
    /// the pair (`ZoneCorrupt || ZoneCrimson`); the explicit field keeps the
    /// arm faithful when both zones are set.
    pub zone_corrupt: bool,
    /// `Player.ZoneCrimson` — the town gate's explicit `!ZoneCrimson` term
    /// (`NPC.cs:799`), which survives `Main.infectedSeed`'s clear of the
    /// corrupt/crimson `flag` (`:794-798`). W4-c41: split out of `zone_evil`
    /// so the infected-seed world opens the gate in corruption only.
    pub zone_crimson: bool,
    pub zone_meteor: bool,
    pub zone_temple: bool,
    /// `Spawner.ZoneHallow` (`NPC.cs:655`): the deep-hallow rate/cap
    /// modifier (`get_spawn_rate`) reads it. The name is historical (the
    /// pre-fix feed was the `:3799` deep non-hallow band) — the field now
    /// carries the true hallow flag (the seam fix in `world_sim/npcs.rs`).
    pub zone_hallow_deep: bool,
    pub zone_water_candle: bool,
    pub zone_peace_candle: bool,
    /// `Player.ZoneShadowCandle` (`NPC.cs:399`): standing near a placed Shadow
    /// Candle. `SetSpawnFlags` clears `noWorms`, `noGroundWorms` and `townNPCs`
    /// under it (`:419-424`) — I8-17. The reset lands on the spawner's
    /// carry-outs (`noWorms` here, `no_ground_worms` in the chosen-tile tail,
    /// `townNPCs` in `get_spawn_rate`).
    pub zone_shadow_candle: bool,
    /// `Player.ZoneGraveyard` — the town block's graveyard ladders read it
    /// (`NPC.cs:860/:883/:905`). No scene source yet (the graveyard scan is
    /// the M2-BUFF family's) — constants-off; the arms stay reachable from
    /// tests.
    pub zone_graveyard: bool,
    /// A03-0020 / `NPC.cs:393-409`: the four `Player.ZoneTower*` flags
    /// (`SceneMetrics.close_enough_to_solar/vortex/nebula/stardust_tower()` —
    /// a live Celestial Pillar within `NPCEventZoneRadius`). `SetSpawnFlags`
    /// ORs them into `invaders` + `ignoreSafeWalls`; `spawn_npc_at_raw` runs
    /// the matching pillar ladder ahead of the skyMob/invaders dispatch
    /// (`NPC.cs:1297-1382`).
    pub zone_tower_solar: bool,
    pub zone_tower_vortex: bool,
    pub zone_tower_nebula: bool,
    pub zone_tower_stardust: bool,
    /// `Spawner.ignoreSafeWalls` (`NPC.cs:408`): set by `SetSpawnFlags` under
    /// any `ZoneTower*`; `FindSpawnTile` (`:977`) then skips the
    /// `Main.wallHouse` refusal so pillar mobs can spawn inside house walls.
    pub ignore_safe_walls: bool,
    pub invis: bool,
    pub calmed: bool,
    pub sunflower: bool,
    pub angler_set: bool,
    /// `Spawner.offensiveToTim` (`NPC.cs:417-419`): the Tim arm's second
    /// gate — body effective armor 4256 or 1282..=1287 with head armor != 238.
    /// Fed in `world_sim/npcs.rs`; default false.
    pub offensive_to_tim: bool,
    /// `Player.enemySpawns` (the battle potion).
    pub enemy_spawns: bool,
    /// `Main.wofNPCIndex >= 0` (the Wall of Flesh is alive).
    pub wof_active: bool,
    /// `Main.IsJourneyMode` (`Main.cs:2634`: `GameMode == 3`) — the
    /// spawn-rate power's gates (`NPC.cs:350`/`:762`/`:5906`). The port's
    /// stand-in is the session difficulty (`App::active_player_difficulty`,
    /// the same one `journey_available` reads); a Journey character only
    /// joins a Journey world (`UIWorldSelect.cs:177-180`'s rejection).
    pub journey_mode: bool,
    /// `SpawnRateSliderPerPlayerPower.GetShouldDisableSpawnsFor`
    /// (`CreativePowers.cs:1584-1595`): the local player's exact-zero
    /// cache — `NPC.CanSpawnEnemiesNear` refuses the whole attempt
    /// (`NPC.cs:350-357`).
    pub journey_spawns_disabled: bool,
    /// `SpawnRateSliderPerPlayerPower.GetRemappedSliderValueFor`
    /// (`:222-231`): the local player's x0.1..10 factor — `GetSpawnRate`
    /// divides the rate and multiplies the cap by it (`NPC.cs:762-770`).
    /// The fresh default 0.5 remaps to 1.0 (inert).
    pub journey_spawn_rate: f32,
    /// W4-f39: `Main.halloween` / `Main.xMas` — the resolved season flags
    /// (`World.halloween`/`xmas`), gating the night zombie ladder's holiday
    /// arms (`NPC.cs:4727-4735`) and `GetBasicSlimeToSpawn`'s holiday slimes
    /// (`NPC.cs:5644-5651`). The endless micro seeds feed them through the
    /// force-forever flags; the Oct/Dec windows + the moon temporary season
    /// open them too.
    pub halloween: bool,
    pub xmas: bool,
    /// `Player.ZoneSnow` — `GetSpawnRate`'s surface-snow arm (`NPC.cs:582`):
    /// with `Main.cloudAlpha` it spreads the cap and thins the rate while it
    /// rains. I8-16: both modifiers were missing.
    pub zone_snow: bool,
    /// `Player.ZoneGlowshroom` (`NPC.cs:5117`/`:5216`, the deep-cavern
    /// SporeSkeleton / SporeBat arms). No live feed yet: the scene metrics'
    /// `enough_tiles_for_glowing_mushroom()` (`tr-core/src/scene.rs:813`) is
    /// wired in `world_sim/npcs.rs` cross-file; default false, tests flip
    /// the flag directly.
    pub zone_glowshroom: bool,
    /// `Main.cloudAlpha` (0..1) — the rain's cloud cover, the snow arm's
    /// other input (`NPC.cs:584-585`). The port's `Rain` state carries it.
    pub cloud_alpha: f32,
    /// `Main.raining` — the LIVE rain latch (`NPC.cs:372` `raining =
    /// Main.raining`, the `Main.cs:66545`/`:66468` writers = the port's
    /// `Rain::is_raining()`), NOT the save-time `World.raining` mirror.
    /// A03-0003: `set_spawn_flags_chosen_tile_tail` seeds the spawner's
    /// `raining` from this field.
    pub raining: bool,
    /// `player.isNearFairy()` (`Player.cs:53852-53864`): a fairy critter
    /// (583/584/585) within `NPC.sWidth` pacifies spawning (`NPC.cs:744-748`,
    /// I8-16). A pure player-state flag like `invis`/`calmed`.
    pub near_fairy: bool,
    /// `Main.infectedSeed` (`WorldGen.cs`'s `worldIsInfected` micro seed →
    /// `MicroSeedFlags::WORLD_IS_INFECTED`): clears the town gate's
    /// corrupt/crimson `flag` (`NPC.cs:795-798`) — the explicit
    /// `!ZoneCrimson` term (`:799`) still closes it in crimson. W4-c41.
    pub infected_seed: bool,
    /// `Main.drunkWorld` (`World.seeds` DRUNK): the dungeon-wall rate/cap arm
    /// (`NPC.cs:588-592`, a wall-86 tile triples the cap and cuts the rate once).
    /// `get_spawn_rate` reads the world's seed bit directly.
    pub drunk: bool,
    /// A03-0037 / `NPC.cs:4383-4384`: `Main.player[target].HasItem(5663)` /
    /// `HasItem(5664)` — the Palworld arm's `flag20` overrides (696 always with
    /// 5663, 695 always with 5664). Fed from the target player's 58 carry
    /// slots (`world_sim/npcs.rs`); default false.
    pub has_item_5663: bool,
    pub has_item_5664: bool,
    /// A03-0026 / `NPC.cs:401-403`, `:593-597`: `Spawner.inDualDungeon =
    /// Main.dualDungeonsSeed && player.insideUnbreakableWalls`. With
    /// `zone_dungeon` it picks the dungeon `×0.3` / `×1.8` rate/cap arm.
    pub in_dual_dungeon: bool,
    /// A03-0026 / `NPC.cs:403`, `:661-665`: `Spawner.tresspassingDualDungeon =
    /// inDualDungeon && DangerousDungeonCurse.GetProgressPlayerCanSafelyMatch()
    /// < GetProgressPlayerNeedsToMatch(player)` — the `×0.6` / `×1.3` arm.
    pub tresspassing_dual_dungeon: bool,
    /// A03-0094 / `NPC.cs:412`, `:1053-1056`: `noGroundWorms =
    /// player.afkCounter >= Player.AFKTimeNeededForNoWormSpawns` (300,
    /// `Player.cs:974`). The chosen-tile tail latches `noWorms = true` when
    /// `!skyMob && noGroundWorms` (cleared under the Shadow Candle, `:423`).
    /// Fed from the local `Player.afk_counter` in `world_sim/npcs.rs`;
    /// default false (peers have no synced afk counter).
    pub no_ground_worms: bool,
    /// A03-0097 / `NPC.AnyHelpfulFairies` (`NPC.cs:91109-91119`): a live
    /// 583-585 fairy with `ai[2] > 1f` (the helpful state `:3630` stamps 2f;
    /// AI_112 parks it at 1f/7f later). Precomputed from the live roster in
    /// `world_sim/npcs.rs`; default false.
    pub helpful_fairy_active: bool,
}

impl Default for SpawnFlags {
    fn default() -> Self {
        Self {
            hard_mode: false,
            blood_moon: false,
            eclipse: false,
            fairy_log: false,
            moon_event: false,
            dd2_ongoing: false,
            zone_old_one_army: false,
            zone_dungeon: false,
            downed_boss3: false,
            dont_starve: false,
            hard_dungeon: false,
            zone_crimson: false,
            zone_sandstorm: false,
            zone_underground_desert: false,
            zone_jungle: false,
            zone_evil: false,
            zone_corrupt: false,
            zone_meteor: false,
            zone_temple: false,
            zone_hallow_deep: false,
            zone_water_candle: false,
            zone_peace_candle: false,
            zone_shadow_candle: false,
            zone_graveyard: false,
            // A03-0020 / `NPC.cs:393-409`: SetSpawnFlags defaults.
            zone_tower_solar: false,
            zone_tower_vortex: false,
            zone_tower_nebula: false,
            zone_tower_stardust: false,
            ignore_safe_walls: false,
            invis: false,
            calmed: false,
            sunflower: false,
            angler_set: false,
            offensive_to_tim: false,
            enemy_spawns: false,
            wof_active: false,
            journey_mode: false,
            journey_spawns_disabled: false,
            // The power's fresh cache 0.5 (`_sliderDefaultValue`,
            // `CreativePowers.cs:1580`) remaps to x1 — inert.
            journey_spawn_rate: 1.0,
            halloween: false,
            xmas: false,
            zone_snow: false,
            zone_glowshroom: false,
            cloud_alpha: 0.0,
            raining: false,
            near_fairy: false,
            infected_seed: false,
            drunk: false,
            has_item_5663: false,
            has_item_5664: false,
            in_dual_dungeon: false,
            tresspassing_dual_dungeon: false,
            no_ground_worms: false,
            helpful_fairy_active: false,
        }
    }
}

/// W4-d127 chain item 4 — the style-24 birds' SPAWN gates, transcribed
/// verbatim from `NPC.SpawnAnNPC` (`NPC.cs:1282+`). UNWIRED helpers
/// (the census-ownership rule): the bird kinds land on the roster
/// co-lanes (74=d35, 297/298=d38, 442=d40, 611=d42, 671-675/689=d43)
/// and the spawner-ladder wiring is that merge step — these pure gates
/// pin the C#'s conditions + draw order so the merge has the census in
/// one place (the `moon_boss_slots` precedent). g61 owns spawn DUST
/// only (its tip touches npc_spawn_visuals.rs, not the pool ladder).
///
/// RNG census (the enclosing `case 2/109/477/492` block,
/// `NPC.cs:2377+`, `flag10 = surfaceSpawn`):
/// * the owl gate `(!raining && !dayTime && Next(5) == 0) & flag10`
///   (`:2447-2457`): ONE Next(5); on hit `RollBadLuckExtreme(100)`
///   (`GameContent/Luck.cs:40-51` — positive luck: NextFloat + Next(1000)
///   on hit; negative: NextFloat + Next(10) on hit; zero luck: Next(100)
///   only) picks 689 mimic on 0 else 611 owl;
/// * the day-bird gate `(dayTime && time < 18000.0 && Next(3) != 0)
///   & flag10` (`:2459-2480`): Next(3); on hit ONE Next(4) pick, then the
///   gold promotion `RollLuck(goldCritterChance=400)`
///   (`NPC.cs:6061`) → 442, else pick 0→297, 1→298, default→74
///   (`:2461-2478` — the Next(4) draws BEFORE the gold roll);
/// * the ANYTIME bird gate `(Next(2) == 0) & flag10` (`:2542-2563`): ONE
///   Next(2), day OR night, no time gate — but RAIN GATES IT: a surface
///   spawn in rain enters the rain-critter ladder (`:2388`) and `break`s
///   at `:2414`, so the band draws nothing while `g.raining`; on hit the
///   SAME Next(4) pick + gold RollLuck(400) → 442/297/298/74 (`:2544-2562`,
///   [`bird_spawn_anytime_pick`]) — the case-block's last bird band,
///   reached only when the owl/day/stinkbug/butterfly gates above miss;
/// * the jungle surface gate `surfaceSpawn && ZoneJungle &&
///   !ZoneCrimson && !ZoneCorrupt && Next(7) == 0` (`:3813-3840`): on hit
///   `dayTime && time < 43200.00064373016 && Next(3) != 0` (`:3815`) → ONE
///   Next(5) pick 671-675 (`:3817-3832`); else `SpawnFrog`
///   (`:5628-5642` — the 687/445/361 ladder, NOT a bird);
/// * the jungle MUD tile gate `tileType == 60 && dayTime &&
///   Next(3) != 0` (`:2346-2372`, the water-ladder mud-critter scan):
///   ONE Next(5) pick 671-675; else SpawnFrog.
#[derive(Clone, Copy)]
pub struct BirdSpawnGates {
    /// `this.surfaceSpawn` (`NPC.cs:1202`).
    pub surface: bool,
    /// `Main.dayTime`.
    pub day_time: bool,
    /// `Main.time` (the day clock, 0..54000 day / 0..32400 night).
    pub time: f64,
    /// `this.raining` (`Main.raining`).
    pub raining: bool,
    /// `this.ZoneJungle`.
    pub zone_jungle: bool,
    /// `this.ZoneCrimson || this.ZoneCorrupt` (the jungle gate's
    /// exclusion pair).
    pub zone_evil: bool,
    /// `Player.luck` — the RollLuck/RollBadLuckExtreme input.
    pub luck: f32,
}

/// The owl gate's pick (`NPC.cs:2447-2457`): `Some(true)` = the 689
/// mimic, `Some(false)` = the 611 owl, `None` = no spawn (the gate
/// missed). Draw order: Next(5) gate, then RollBadLuckExtreme(100).
pub fn bird_spawn_owl_pick(g: &BirdSpawnGates, rng: &mut UnifiedRandom) -> Option<bool> {
    // `:2447` — `(!this.raining && !Main.dayTime && Main.rand.Next(5)
    // == 0) & flag10`: the C# `&` evaluates BOTH sides, but the Next(5)
    // sits inside the parenthesised `&&` chain — it draws only when
    // !raining && !dayTime hold (the short-circuit), and flag10 gates
    // the SPAWN, not the draw. The port keeps the draw gated by the
    // weather/time pair and the spawn gated by surface (the vanilla
    // stream shape: a non-surface roll still consumes).
    if g.raining || g.day_time {
        return None;
    }
    if rng.next_max(5) != 0 {
        return None;
    }
    if !g.surface {
        return None;
    }
    // `:2449` — RollBadLuckExtreme(100) == 0 → 689, else 611.
    Some(roll_bad_luck_extreme(g.luck, 100, rng) == 0)
}

/// `Luck.RollBadLuckExtreme(float luck, int range)` (`GameContent/Luck.cs:40-51`):
/// positive luck rolls NextFloat() then Next(range*10) on a hit;
/// negative rolls NextFloat() then Next(range/10) on a hit; zero luck
/// draws Next(range) only. (The style-24 module's
/// `roll_only_bad_luck_extreme` is the ONLY-bad sibling, `:53-60`.)
pub fn roll_bad_luck_extreme(luck: f32, range: i32, rng: &mut UnifiedRandom) -> i32 {
    if luck > 0.0 && rng.next_float() < luck {
        return rng.next_max(range * 10);
    }
    if luck < 0.0 && rng.next_float() < 0.0 - luck {
        return rng.next_max(range / 10);
    }
    rng.next_max(range)
}

/// `Luck.RollLuck(float luck, int range)` (`GameContent/Luck.cs:5-16`): positive
/// luck NextFloat + Next(Next(range/2, range)) on hit; negative
/// NextFloat + Next(Next(range, range*2)) on hit; else Next(range).
pub fn roll_luck(luck: f32, range: i32, rng: &mut UnifiedRandom) -> i32 {
    if luck > 0.0 && rng.next_float() < luck {
        let pick = rng.next_range(range / 2, range);
        return rng.next_max(pick);
    }
    if luck < 0.0 && rng.next_float() < 0.0 - luck {
        let pick = rng.next_range(range, range * 2);
        return rng.next_max(pick);
    }
    rng.next_max(range)
}

/// The day-bird gate's pick (`NPC.cs:2459-2480`): the vanilla type
/// (74/297/298/442) or `None`. Draw order: Next(3) gate, Next(4) pick,
/// THEN the gold RollLuck(400) — the pick draws even when the gold
/// promotion wins (`num38 = Main.rand.Next(4)` precedes the roll).
pub fn bird_spawn_day_pick(g: &BirdSpawnGates, rng: &mut UnifiedRandom) -> Option<i32> {
    // `:2459` — `(Main.dayTime && Main.time < 18000.0 &&
    // Main.rand.Next(3) != 0) & flag10`.
    if !g.day_time || g.time >= 18000.0 {
        return None;
    }
    if rng.next_max(3) == 0 {
        return None;
    }
    if !g.surface {
        return None;
    }
    // `:2461` — the pick draws FIRST.
    let num38 = rng.next_max(4);
    // `:2462-2466` — the gold promotion (goldCritterChance = 400,
    // `NPC.cs:6061`).
    if roll_luck(g.luck, 400, rng) == 0 {
        return Some(442);
    }
    // `:2467-2478` — 0→297, 1→298, default→74.
    Some(match num38 {
        0 => 297,
        1 => 298,
        _ => 74,
    })
}

/// The jungle-surface gate's pick (`NPC.cs:3813-3840`): `Some(ty)` =
/// one of 671-675, `None` = no bird (the gate missed OR the SpawnFrog
/// fallback won — the frog ladder is NOT this lane's). Draw order:
/// Next(7) gate, Next(3) day gate, Next(5) pick.
///
/// CENSUS LINE FIX (W4-d127 final): the gate is `:3813` (NOT `:3811` —
/// that line is the PRECEDING `else if`'s 359 spawn); the inner day
/// gate is `:3815`, the Next(5) pick `:3817-3832`, the SpawnFrog
/// fallback `:3838`. The conditions/draw order below are unchanged.
pub fn bird_spawn_jungle_pick(g: &BirdSpawnGates, rng: &mut UnifiedRandom) -> Option<i32> {
    // `:3813` — `this.surfaceSpawn && this.ZoneJungle &&
    // !this.ZoneCrimson && !this.ZoneCorrupt && Main.rand.Next(7) == 0`.
    if !g.surface || !g.zone_jungle || g.zone_evil {
        return None;
    }
    if rng.next_max(7) != 0 {
        return None;
    }
    // `:3815` — `Main.dayTime && Main.time < 43200.00064373016 &&
    // Main.rand.Next(3) != 0` (the double literal kept verbatim).
    if !g.day_time || g.time >= 43200.00064373016 || rng.next_max(3) == 0 {
        return None; // the SpawnFrog fallback (`:3838`)
    }
    // `:3817-3832` — the Next(5) pick, case 0..4 → 671..675.
    Some(671 + rng.next_max(5))
}

/// The ANYTIME bird gate's pick (`NPC.cs:2542-2563`): the case-block's
/// FOURTH bird band, after the owl/day/stinkbug/butterfly gates. Unlike
/// [`bird_spawn_day_pick`] it has NO day/time gate — day OR night — but
/// RAIN GATES IT: for a surface spawn the C# rain branch (`:2388`,
/// `raining && spawnTileY <= Main.UnderworldLayer`) runs the rain-critter
/// ladder and `break`s at `:2414`, so the anytime band is unreachable and
/// draws nothing when `g.raining`. `Some(ty)` = 74/297/298/442, `None` =
/// the Next(2) gate missed (the C# falls through to the `flag11` depth
/// ladder, `:2564+`). Draw order: Next(2) gate, Next(4) pick, THEN the
/// gold RollLuck(400) — the pick draws even when the gold promotion
/// wins (`num39 = Main.rand.Next(4)` precedes the roll, `:2544`).
pub fn bird_spawn_anytime_pick(g: &BirdSpawnGates, rng: &mut UnifiedRandom) -> Option<i32> {
    // `:2388`/`:2414` — a surface spawn in rain (`spawnTileY <=
    // Main.UnderworldLayer`) enters the rain-critter ladder and `break`s out
    // of the case before `:2542`, so rain draws nothing here.
    if g.raining {
        return None;
    }
    // `:2542` — `(Main.rand.Next(2) == 0) & flag10`: the `Next(2)` draws
    // unconditionally (no `&&` short-circuit ahead of it). The C# `&`
    // evaluates both OPERANDS, but the BODY (the `Next(4)` pick + gold
    // roll) only runs on a hit AND `flag10`; a non-surface hit skips the
    // whole body (the pre-fix helper drew the two body rolls anyway).
    if rng.next_max(2) != 0 {
        return None;
    }
    if !g.surface {
        return None;
    }
    // `:2544` — the pick draws FIRST.
    let num39 = rng.next_max(4);
    // `:2545-2549` — the gold promotion (goldCritterChance = 400,
    // `NPC.cs:6061`).
    let gold = roll_luck(g.luck, 400, rng) == 0;
    if gold {
        return Some(442);
    }
    // `:2550-2561` — 0→297, 1→298, default→74.
    Some(match num39 {
        0 => 297,
        1 => 298,
        _ => 74,
    })
}

// =====================================================================
// W4-d127 FINAL — the bird-band ATTACH-CONTRACT (publish for the merger).
// =====================================================================
//
// CENSUS VERDICT: the g61 spawn-wiring tip (`task/W4-g61-npc-spawn-dust`,
// b4e40449 / origin a96289284) carries NO NPC-spawn ladder seam — its
// `spawner.rs` diff vs main is EMPTY (0 lines); its two wiring seams are
// the bug-net catch poof (`bug_net.rs`, NPC.cs:80855/:80884) and the
// play_sound caller-stream + teleport fields (`audio.rs`/`npc.rs`), both
// in `npc_spawn_visuals.rs`'s dust lane, NOT the `SpawnAnNPC` pool
// ladder. So there is no g61 seam to attach to; the bird bands wire into
// THIS lane's `spawn_npc_at` at the merge. The exact attach points:
//
// C# STRUCTURE (`NPC.SpawnAnNPC`, NPC.cs:1282+): the general surface
// chain is an else-if ladder. After the bound-NPC arms (:2094/:2098/
// :2102) the `else if (this.spawnFriendly)` block (:2106-2635) handles
// the town-friendly critters; its water arms return (:2331) and the
// dry-tile `switch (tileType)` (:2333-2635) follows INSIDE the same
// block — `case 2/109/477/492` (:2382-2633) is the grass/hallow tile
// block that carries the FOUR bird bands:
//
//   1. rain-underworld critter ladder (:2388-2415, `break`s out),
//   2. starfall 484 (:2416), firefly friendly (:2421),
//   3. OWL band      (:2447-2457) — `bird_spawn_owl_pick`,
//   4. DAY-BIRD band (:2459-2480) — `bird_spawn_day_pick`,
//   5. stinkbug 669 (:2481), butterfly 356/444 (:2494), windy 604/605
//      (:2514) — each `break`s on hit,
//   6. ANYTIME bird band (:2542-2563) — `bird_spawn_anytime_pick`,
//   7. flag11 depth ladder (:2564+) — the fall-through when every band
//      above misses.
//
// The jungle band is NOT in this switch: it is a LATER else-if arm of
// the general chain (`:3813`, `bird_spawn_jungle_pick`), reached only
// when the surfaceSpawn probe arm (:4165) and every zone arm before it
// miss. The mud-tile band (:2346-2372) is the `case 60` arm of the same
// tileType switch (wired with it, c21342/c21343).
//
// PORT ATTACH (WIRED, c21342/c21343): `spawn_npc_at_raw`'s
// `if spawn_friendly` block (`spawner.rs`, the dry-tile `match tile_kind`)
// now runs the whole `switch (tileType)` (NPC.cs:2333-2635): the tile
// arms (147/161/60/53) and the case-2 grass/hallow block in the C# order
// (rain ladder → starfall → firefly → owl → day-bird → stinkbug →
// butterfly → windy → anytime → flag11 tail). Each band's gate draws on
// the spawn stream EXACTLY where the C# draws it; a hit maps through
// `spawn_net_id` (`kind_from_net_id`).
//
// STREAM DEPENDENCIES the merger MUST land first (the bands' gates draw
// AFTER these in the C#; skipping them shifts the stream):
//   * `NPC.setFireFlyChance` (NPC.cs:94635-94681) — the per-world
//     fireFlyChance/fireFlyFriendly/fireFlyMultiple/butterflyChance/
//     stinkBugChance rolls (WorldGen.genRand gates + Main.rand picks).
//     The chances now live on `World` (`firefly_chance`,
//     `firefly_multiple`, `stink_bug_chance`, `butterfly_chance`) and
//     `too_windy_for_butterflies(world)` exists, so the stinkbug/butterfly/
//     windy bands (:2481/:2494/:2514) can read them directly.
//   * `tooWindyForButterflies` (NPC.TooWindyForButterflies) and `flag`
//     (|windSpeedTarget| > 0.45) — `too_windy_for_butterflies(world)`.
//   * the bird KINDS (74/297/298/442/611/671-675/689) are on the roster
//     (`NpcKind::Bird`, `BirdBlue`, `BirdRed`, `GoldBird`, `Owl`,
//     `OwlMimic`, `ScarletMacaw`..`GrayCockatiel`), so a hit maps through
//     `spawn_net_id`/`spawn_caster`.
//
// The helpers are live on the friendly spawn path (above); the
// `spawn_npc_at_raw` surface day/night arms (`NPC.cs:4209+`) are the
// natural-spawn chain and do not carry this case-2 block.

/// The wave-20 boss kinds the `Spawner` ctor weights (`NPC.cs:273-286`):
/// 315/325/327/328/344/345/346, each with its `SetDefaults` `npcSlots`
/// (the common reset is `npcSlots = 1f`, `NPC.cs:8510`; the per-type writes
/// are `NPC.cs:12978`/`:13115`/`:13142`/`:13158`/`:13355`/`:13369`/`:13386`).
pub const MOON_BOSS_SLOTS: [(u16, f32); 7] = [
    (315, 1.0),
    (325, 3.0),
    (327, 5.0),
    (328, 0.0),
    (344, 3.0),
    (345, 5.0),
    (346, 4.0),
];

/// A boss kind's weight in the ctor's sum — `None` for every other type.
pub fn moon_boss_slots(npc_type: u16) -> Option<f32> {
    MOON_BOSS_SLOTS
        .iter()
        .find(|(id, _)| *id == npc_type)
        .map(|(_, slots)| *slots)
}

/// `Spawner`'s ctor weighted sum over the live boss kinds
/// (`NPC.cs:274-283`) — the ctx's boss-cap input (the `invasion_saucer_alive`
/// pattern). `S1-F-13b` lands 315/325/327 as real kinds whose `to_u16` rides
/// the vanilla ids, so the count goes live for exactly those three (1.0/3.0/
/// 5.0 - their `SetDefaults` `npcSlots` rows); `S1-F-13c` slices A+B add the
/// Everscream (344, 3.0), the Ice Queen (345, 5.0) and Santa-NK1 (346, 4.0).
/// W4-c6 lands the blade kind (328): its row is live but `npcSlots = 0f`
/// (`NPC.cs:13172`), so a living blade still contributes nothing.
pub fn moon_boss_cap_count(npcs: &[Npc]) -> f32 {
    npcs.iter()
        .filter(|n| n.hp > 0)
        .filter_map(|n| moon_boss_slots(n.kind.to_u16()))
        .sum()
}

/// The ctor's threshold for the live player count (`NPC.cs:286-287`):
/// `num2 = (int)(defaultMaxSpawns × (2f + 0.3f × players))` in f32, then the
/// integer product `players × num2` — 11 for one player, 26 for two.
pub fn moon_boss_cap_bound_for(active_players: i32) -> i32 {
    // `(float)defaultMaxSpawns * (2f + 0.3f * (float)numberOfActivePlayers)`
    // — f32 arithmetic then the C# `(int)` truncation.
    let num2 = (DEFAULT_MAX_SPAWNS as f32 * (2.0f32 + 0.3f32 * active_players as f32)) as i32;
    // `reachedInvasionBossCap = num >= (float)(numberOfActivePlayers * num2)`
    active_players * num2
}

/// The single-player bound (`active_players = 1`) — the test/default seam.
pub fn moon_boss_cap_bound() -> i32 {
    moon_boss_cap_bound_for(1)
}

/// `Spawner.reachedInvasionBossCap` (`NPC.cs:286-287`): the C#'s `>=`
/// compare against `(float)(numberOfActivePlayers * num2)`.
pub fn moon_boss_cap_reached_for(count: f32, active_players: i32) -> bool {
    count >= moon_boss_cap_bound_for(active_players) as f32
}

/// The single-player `reachedInvasionBossCap` — the test/default seam.
pub fn moon_boss_cap_reached(count: f32) -> bool {
    moon_boss_cap_reached_for(count, 1)
}

/// `Main.wallLight` (`Main.cs:10864-10879`) — the wall list
/// `SetSpawnFlags`' `skyBehindPlayer` gate reads (plus wall 73's separate
/// `||` arm, `NPC.cs:412`).
pub(crate) const LIGHT_WALLS: [u16; 16] = [
    0, 21, 318, 106, 317, 107, 138, 140, 141, 139, 145, 150, 152, 245, 315, 168,
];

/// All fields are `Copy` (world/roster borrows + scalars) — the W4-f32
/// witnesses twin a ctx to compare luck 0 against a luck feed.
#[derive(Clone, Copy)]
pub struct SpawnContext<'a> {
    pub world: &'a World,
    /// Player centre in pixels (`player.Center`).
    pub player_center: (f32, f32),
    /// Player top-left in pixels (`player.position`), used by `GetSpawnArea`.
    pub player_pos: (f32, f32),
    /// `GetSpawnArea`'s extra player inputs (`NPC.cs:938-967`): the
    /// selected-item / `player.scope` range extension and the
    /// `dualDungeonsSeed` underground safe-area halving (Audit 4
    /// c21346-c21348). `Default` = the base no-scope overworld rects.
    pub area_inputs: SpawnAreaInputs,
    /// `player.nearbyActiveNPCs`: active enemy NPCs near the player (npcSlots).
    pub nearby_active_npcs: f32,
    /// `player.townNPCs`: town NPCs near the player.
    pub town_npcs: i32,
    /// `numberOfActivePlayers` (`NPC.cs:285`/`:774`/`:784`): the live player
    /// count the moon-event pacing and the boss cap scale by. Single-player is
    /// 1; a net host adds its `remote_players`.
    pub active_players: i32,
    /// `Main.player[0..255]`'s ACTIVE slots for `CheckNotSpawningOnScreen`
    /// (`NPC.cs:5456-5467`): each active player's centre and
    /// `insideUnbreakableWalls`. Empty = the minimal-`ctx` fallback to
    /// `player_center` alone.
    pub screen_players: &'a [ScreenPlayer],
    /// `Main.dayTime`.
    pub day_time: bool,
    /// `player.statLifeMax` — `playerHasStartingHealth`'s gate
    /// (`NPC.cs:415`: `<= 100`) halves the torch-zombie denominator.
    pub player_life_max: i32,
    /// `Spawner.luck` (`NPC.cs:369`: `this.luck = player.luck`) — the
    /// `RollLuck`/`RollOnlyBadLuck` consumers inside the spawn chain read
    /// it (W4-f32). No player (headless shots) reads the neutral 0.
    pub luck: f32,
    pub flags: SpawnFlags,
    /// The bound-Tinkerer roll gate: `downedGoblins && !savedGoblin &&
    /// !AnyNPCs(105/107)` — the world_sim pass computes it.
    pub bound_goblin_ok: bool,
    /// `NPC.cs:2088`'s guards for the tied Wizard: hardmode, the rescue
    /// not yet raised, nobody bound/freed on the map.
    pub bound_wizard_ok: bool,
    /// `NPC.cs:2653`'s guards for the tied Mechanic: Skeletron downed, the
    /// rescue not yet raised, nobody bound/freed on the map.
    pub bound_mech_ok: bool,
    /// `Spawner.invaders` (`NPC.cs:395`'s `ShouldSpawnInvasionEnemies`) —
    /// gates the skyMob detection (`FindSpawnTile`'s `!this.invaders`).
    pub invaders: bool,
    /// `NPC.downedGolemBoss` — the probe arms' gate.
    pub downed_golem: bool,
    /// `NPC.downedMartians` — the probe rolls' short-circuit.
    pub downed_martians: bool,
    /// `Main.invasionType` — the skyMob dispatch's drone arm.
    pub invasion_type: i32,
    /// The invasion pick's roster gates, read once per attempt (the C#
    /// reads `NPC.AnyNPCs(...)` live inside `SpawnAnNPC`'s invaders ladder):
    /// `!AnyNPCs(471)`'s Summoner gate (`:1430`), `!AnyNPCs(216)`'s Captain
    /// gate (`:1471`), `!AnyNPCs(520)`'s Walker walk-in gate (`:1517`) and
    /// `!AnyNPCs(395)`'s Saucer gate (`:1492`).
    pub invasion_summoner_alive: bool,
    pub invasion_captain_alive: bool,
    pub invasion_walker_alive: bool,
    pub invasion_saucer_alive: bool,
    /// `(invasionSizeStart - invasionSize) / invasionSizeStart >= 0.3f` —
    /// the martian table's Saucer window (`:1492`).
    pub invasion_progress_30: bool,
    /// `Main.invasionSize` / `Main.invasionSizeStart` (`NPC.cs:1472`): the
    /// pirate table's Flying Dutchman window is the INTEGER compare
    /// `invasionSize < invasionSizeStart / 2` (no upper bound), so the raw
    /// pair must reach the pick — a float fraction is off by one on odd
    /// `invasionSizeStart` values.
    pub invasion_size: i32,
    pub invasion_size_start: i32,
    /// `NPC.AnyDanger()` (`NPC.cs:80243`): an invasion, a moon event or
    /// any active boss NPC — the probe arms' edge-band gate.
    pub any_danger: bool,
    /// `NPC.AnyNPCs(399)`: the probe is unique.
    pub probe_exists: bool,
    /// `NPC.AnyNPCs(87)` (`NPC.cs:1407`): a live Wyvern head blocks the
    /// skyMob dispatch's Wyvern roll (the short-circuit skips the draw).
    pub wyvern_exists: bool,
    /// `Spawner.skyBehindPlayer` (`NPC.cs:412`): the wall behind the
    /// player's tile is light-passing (or wall 73) — the skyMob probe
    /// arm's open-sky gate.
    pub sky_behind_player: bool,
    /// The `Spawner` ctor's boss cap input (`NPC.cs:262-286`): the weighted
    /// `npcSlots` count over the live wave-20 boss kinds — the moon ladders
    /// compare it against [`moon_boss_cap_reached`]. Structurally 0 until the
    /// kinds land (F-13b/c).
    pub moon_boss_cap_count: f32,
    /// The live VANILLA `NPC.type` ids of the active roster — the C#'s
    /// `NPC.CountNPCS(id)` / `AnyNPCs(id)` scan source (`NPC.cs:7982-7995`):
    /// the moon ladders' `CountNPCS(id) < cap` gates read it per arm. Filled
    /// in `NpcKind::cs_id()` space (NOT the `to_u16` wire ids), so the
    /// vanilla literals in this file compare correctly (a05-S05-118-4).
    pub moon_npc_counts: &'a [u16],
    /// W4-f42 — `NPC.downedBoss1` (the EoC defeated): the sandstorm spawn
    /// arm's pre-hardmode gate (`NPC.cs:3951`). Single source (Audit 4
    /// c21345: removed the duplicate `SpawnFlags::downed_boss1`).
    pub downed_boss1: bool,
    /// W4-f42 — `Sandstorm.Happening`: the sandstorm spawn arm's event gate
    /// (`NPC.cs:3949`). Single source (Audit 4 c21345: removed the duplicate
    /// `SpawnFlags::sandstorm_happening`).
    pub sandstorm_happening: bool,
    /// Active type-820 (Chum Bucket) projectile rects `(x, y, w, h)` — the
    /// `NPC.SharkSpawnChance` scan (`NPC.cs:5565-5583`) tests them with
    /// `Collision.CanHit` and drops the denominator 10 → 2.
    pub chum_rects: &'a [(f32, f32, f32, f32)],
    /// Active aiStyle-20 (SpikeBall) anchors `(ai[1], ai[2])` — the
    /// `NPC.NearSpikeBall` scan source (`NPC.cs:91157-91172`): the dungeon
    /// band's 70 arm tests the 20x20 box at each anchor against the 600x600
    /// box around the spawn tile. Empty = no SpikeBall near.
    pub spike_ball_rects: &'a [(f32, f32)],
}

/// Result of `GetSpawnRate`: frames between spawn rolls and the concurrent cap,
/// plus the town block's carry-outs — the C# writes `noWorms`/`spawnFriendly`
/// onto the spawner instance and the same spawn attempt reads them downstream
/// (the skyMob gates, the water arms, the worm rolls), so the port threads
/// them through the return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnRate {
    pub spawn_rate: i32,
    pub max_spawns: i32,
    /// `NPC.noWorms` after the town block
    /// (`NPC.cs:809/:826/:842/:857/:882/:904`).
    pub no_worms: bool,
    /// `NPC.spawnFriendly` after the town block
    /// (`NPC.cs:813/:830/:846/:865/:871/:888/:894/:910/:918`).
    pub spawn_friendly: bool,
}

/// `GetSpawnArea`'s extra player inputs (`NPC.cs:938-967`) — the
/// selected-item / `player.scope` range extension (items 1254 Sniper Rifle and
/// 1299 Binoculars, `num3` = 1.25 / 1.5 / 2.0) and the `Main.dualDungeonsSeed`
/// underground safe-area halving (`!ZoneOverworldHeight && !ZoneSkyHeight`).
/// `Default` is the classic no-scope overworld state (the base rects).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpawnAreaInputs {
    /// `player.inventory[player.selectedItem].type` (`player.held_item_kind`).
    pub selected_item: u16,
    /// `player.scope`.
    pub scope: bool,
    /// `Main.dualDungeonsSeed` (`SeedFlags::DUAL_DUNGEONS`).
    pub dual_dungeons_seed: bool,
    /// `player.ZoneOverworldHeight`.
    pub zone_overworld_height: bool,
    /// `player.ZoneSkyHeight`.
    pub zone_sky_height: bool,
}

/// `NPC.GetSpawnArea` (`NPC.cs:932-968`): the tile rect candidates are drawn
/// from and the rect that must stay free of spawns, including the
/// selected-item 1254/1299 / `player.scope` enlargement (`:938-961`) and the
/// `dualDungeonsSeed` underground half-safe override (`:964-967`).
/// `Utils.CenteredRectangle(Point, Point)` (`Utils.cs:966-969`) is the INTEGER
/// `center - size/2` with size `(w, h)`; the spawn/safe sizes (`num*2`,
/// `safeRange*2`) are even, so the base form `px ± range` is that formula.
/// The `(sWidth/16 * 0.5 / num3, sHeight/16 * 0.5 / num3)` extension of
/// `NPC.GetSpawnArea` (`NPC.cs:938-961`) for the held 1254/1299 or scope.
fn spawn_scope_extra(area: SpawnAreaInputs) -> (i32, i32) {
    if area.selected_item == 1254 || area.selected_item == 1299 || area.scope {
        // `NPC.cs:940-956`: 1.25 (1254 + scope), 1.5 (1254 or 1299),
        // 2.0 (scope alone).
        let num3: f64 = if area.selected_item == 1254 && area.scope {
            1.25
        } else if area.selected_item == 1254 || area.selected_item == 1299 {
            1.5
        } else {
            2.0
        };
        let add_x = ((S_WIDTH / 16) as f64 * 0.5 / num3) as i32;
        let add_y = ((S_HEIGHT / 16) as f64 * 0.5 / num3) as i32;
        (add_x, add_y)
    } else {
        (0, 0)
    }
}

/// `NPC.safeRangeX/Y` as `GetSpawnArea` computes them for `area`
/// (`NPC.cs:936-937`, `:959-960`): the pixel padding
/// `CheckNotSpawningOnScreen` spends (`:5461`).
fn spawn_safe_ranges_for(area: SpawnAreaInputs) -> (i32, i32) {
    let (add_x, add_y) = spawn_scope_extra(area);
    (
        (S_WIDTH / 16 * 52) / 100 + add_x,
        (S_HEIGHT / 16 * 52) / 100 + add_y,
    )
}

pub fn spawn_area_rects_for(
    world: &World,
    player_pos: (f32, f32),
    area: SpawnAreaInputs,
) -> (SpawnArea, SpawnArea) {
    let (add_x, add_y) = spawn_scope_extra(area);
    let num = (S_WIDTH / 16 * 7) / 10 + add_x; // (int)(0.7 * (sWidth/16))
    let num2 = (S_HEIGHT / 16 * 7) / 10 + add_y;
    let (safe_range_x, safe_range_y) = spawn_safe_ranges_for(area);
    let px = (player_pos.0 / TILE_PX).floor() as i32;
    let py = (player_pos.1 / TILE_PX).floor() as i32;
    // `WorldUtils.ClampToWorld` (`WorldUtils.cs:9-13`): clamp to
    // `[0, Main.maxTilesX]` / `[0, Main.maxTilesY]`, not `width - 1`.
    let clamp_x = |x: i32| x.clamp(0, world.width);
    let clamp_y = |y: i32| y.clamp(0, world.height);
    let spawn = SpawnArea {
        left: clamp_x(px - num),
        right: clamp_x(px + num),
        top: clamp_y(py - num2),
        bottom: clamp_y(py + num2),
    };
    // `NPC.cs:964-967`: `Main.dualDungeonsSeed && !ZoneOverworldHeight &&
    // !ZoneSkyHeight` rebuilds the safe rect at size `(safeRangeX, safeRangeY)`
    // -> `left = px - safeRangeX / 2` (integer division) with width
    // `safeRangeX`, likewise the y axis.
    let safe = if area.dual_dungeons_seed && !area.zone_overworld_height && !area.zone_sky_height {
        let left = px - safe_range_x / 2;
        let top = py - safe_range_y / 2;
        SpawnArea {
            left: clamp_x(left),
            right: clamp_x(left + safe_range_x),
            top: clamp_y(top),
            bottom: clamp_y(top + safe_range_y),
        }
    } else {
        SpawnArea {
            left: clamp_x(px - safe_range_x),
            right: clamp_x(px + safe_range_x),
            top: clamp_y(py - safe_range_y),
            bottom: clamp_y(py + safe_range_y),
        }
    };
    (spawn, safe)
}

/// `NPC.GetSpawnArea` (NPC.cs:932-968) over the full context.
pub fn get_spawn_area(ctx: &SpawnContext) -> (SpawnArea, SpawnArea) {
    spawn_area_rects_for(ctx.world, ctx.player_pos, ctx.area_inputs)
}

#[cfg(test)]
mod spawn_area_inputs_tests {
    use super::*;

    #[test]
    fn get_spawn_area_widens_for_scope_and_halves_for_dual_dungeons() {
        let w = World::new("t".into(), 400, 700);
        let pos = (200.0 * TILE_PX, 300.0 * TILE_PX);
        // Base: num = 84, num2 = 52, safeRange = 62 x 39.
        let (spawn, safe) = spawn_area_rects_for(&w, pos, SpawnAreaInputs::default());
        assert_eq!((spawn.left, spawn.right, spawn.top, spawn.bottom), (116, 284, 248, 352));
        assert_eq!((safe.left, safe.right, safe.top, safe.bottom), (138, 262, 261, 339));
        // Sniper (1254) alone: num3 = 1.5 -> +40 / +25
        // (`(int)((1920/16)*0.5/1.5)=40`, `(int)((1200/16)*0.5/1.5)=25`).
        let sniper = SpawnAreaInputs { selected_item: 1254, ..Default::default() };
        let (spawn, safe) = spawn_area_rects_for(&w, pos, sniper);
        assert_eq!((spawn.left, spawn.right), (76, 324));
        assert_eq!((spawn.top, spawn.bottom), (223, 377));
        assert_eq!((safe.left, safe.right, safe.top, safe.bottom), (98, 302, 236, 364));
        // Sniper + scope: num3 = 1.25 -> +48 / +30.
        let both = SpawnAreaInputs { selected_item: 1254, scope: true, ..Default::default() };
        let (spawn, safe) = spawn_area_rects_for(&w, pos, both);
        assert_eq!((spawn.left, spawn.right), (68, 332));
        assert_eq!((safe.top, safe.bottom), (231, 369));
        // Binoculars (1299): num3 = 1.5 like the sniper alone.
        let binoc = SpawnAreaInputs { selected_item: 1299, ..Default::default() };
        let (b_spawn, b_safe) = spawn_area_rects_for(&w, pos, binoc);
        assert_eq!(
            (b_spawn.left, b_spawn.right, b_spawn.top, b_spawn.bottom),
            (76, 324, 223, 377)
        );
        assert_eq!(
            (b_safe.left, b_safe.right, b_safe.top, b_safe.bottom),
            (98, 302, 236, 364)
        );
        // Scope alone: num3 = 2.0 -> +30 / +18.
        let scoped = SpawnAreaInputs { scope: true, ..Default::default() };
        let (spawn, safe) = spawn_area_rects_for(&w, pos, scoped);
        assert_eq!((spawn.left, spawn.right, spawn.top, spawn.bottom), (86, 314, 230, 370));
        assert_eq!((safe.left, safe.right, safe.top, safe.bottom), (108, 292, 243, 357));
        // Dual dungeons underground (neither overworld nor sky): half safe
        // rect (62 x 39 -> left 169..231, top 281..320 with the int /2).
        let dual = SpawnAreaInputs {
            dual_dungeons_seed: true,
            ..Default::default()
        };
        let (_, safe) = spawn_area_rects_for(&w, pos, dual);
        assert_eq!((safe.left, safe.right, safe.top, safe.bottom), (169, 231, 281, 320));
        // Overworld or sky height keeps the full safe rect.
        for flag in [
            SpawnAreaInputs { dual_dungeons_seed: true, zone_overworld_height: true, ..Default::default() },
            SpawnAreaInputs { dual_dungeons_seed: true, zone_sky_height: true, ..Default::default() },
        ] {
            let (_, safe) = spawn_area_rects_for(&w, pos, flag);
            assert_eq!((safe.left, safe.right, safe.top, safe.bottom), (138, 262, 261, 339));
        }
    }

    /// A03-0025 / `NPC.cs:932-968`: the context-free `spawn_area_rects` (the
    /// `SpawnFaelings` `:5985` and `SpawnOnPlayer` `:81553` callers) accepts
    /// the player-derived `SpawnAreaInputs` and widens/halves exactly like
    /// `spawn_area_rects_for`.
    #[test]
    fn a03_0025_spawn_area_rects_uses_player_inputs() {
        let w = World::new("t".into(), 400, 700);
        let pos = (200.0 * TILE_PX, 300.0 * TILE_PX);
        // Base: 84/52 spawn, 62/39 safe.
        let (spawn, safe) = spawn_area_rects(&w, pos, SpawnAreaInputs::default());
        assert_eq!((spawn.left, spawn.right, spawn.top, spawn.bottom), (116, 284, 248, 352));
        assert_eq!((safe.left, safe.right, safe.top, safe.bottom), (138, 262, 261, 339));
        // Sniper 1254: num3 = 1.5 -> spawn 76..324 / 223..377, safe 98..302 / 236..364.
        let sniper = SpawnAreaInputs { selected_item: 1254, ..Default::default() };
        let (spawn, safe) = spawn_area_rects(&w, pos, sniper);
        assert_eq!((spawn.left, spawn.right, spawn.top, spawn.bottom), (76, 324, 223, 377));
        assert_eq!((safe.left, safe.right, safe.top, safe.bottom), (98, 302, 236, 364));
        // Scope alone: num3 = 2.0 -> +30 / +18.
        let scoped = SpawnAreaInputs { scope: true, ..Default::default() };
        let (spawn, _) = spawn_area_rects(&w, pos, scoped);
        assert_eq!((spawn.left, spawn.right, spawn.top, spawn.bottom), (86, 314, 230, 370));
        // Dual dungeons underground: half safe rect (169..231 / 281..320).
        let dual = SpawnAreaInputs { dual_dungeons_seed: true, ..Default::default() };
        let (_, safe) = spawn_area_rects(&w, pos, dual);
        assert_eq!((safe.left, safe.right, safe.top, safe.bottom), (169, 231, 281, 320));
    }
}

/// `NPC.safeRangeX/Y` (`NPC.cs:6179-6181`, rewritten inside `GetSpawnArea`
/// `NPC.cs:936-937`/`:959-960`): the C# statics `WorldGen.UnspawnTravelNPC`
/// (`WorldGen.cs:4925`) and `WorldGen.SpawnTravelNPC` (`:5278`) read — the
/// LAST pair `GetSpawnArea` computed, not a live recompute from the hotbar.
static SAFE_RANGE_X: std::sync::atomic::AtomicI32 =
    std::sync::atomic::AtomicI32::new((S_WIDTH / 16 * 52) / 100);
static SAFE_RANGE_Y: std::sync::atomic::AtomicI32 =
    std::sync::atomic::AtomicI32::new((S_HEIGHT / 16 * 52) / 100);

/// The `NPC.safeRangeX/Y` pair `GetSpawnArea(player)` computes
/// (`NPC.cs:934-961`): the base `(int)((sWidth/16)*0.52)` / `(int)((sHeight/16)*0.52)`
/// (62 × 39), inflated by `(int)((sWidth/16) * 0.5 / num3)` per axis while a
/// Sniper Rifle (1254) or Binoculars (1299) is held OR `player.scope`:
/// `num3` is 1.25 (1254 + scope), 1.5 (1254 or 1299), 2.0 (scope alone).
pub fn safe_range_for(player: Option<&crate::player::Player>) -> (i32, i32) {
    let mut safe_x = (S_WIDTH / 16 * 52) / 100;
    let mut safe_y = (S_HEIGHT / 16 * 52) / 100;
    if let Some(p) = player {
        let held = p.held_item_kind;
        // `NPC.cs:938`: `held == 1254 || held == 1299 || player.scope`.
        if held == 1254 || held == 1299 || p.scope {
            // `NPC.cs:940-956`: 1.25 (1254 + scope), 1.5 (1254 or 1299),
            // 2.0 (scope alone).
            let num3 = if held == 1254 && p.scope {
                1.25f64
            } else if held == 1254 || held == 1299 {
                1.5f64
            } else {
                2.0f64
            };
            // `NPC.cs:959-960`: `safeRangeX/Y += (int)((sWidth/16) * 0.5 / (double)num3)`.
            safe_x += ((S_WIDTH / 16) as f64 * 0.5 / num3) as i32;
            safe_y += ((S_HEIGHT / 16) as f64 * 0.5 / num3) as i32;
        }
    }
    (safe_x, safe_y)
}

/// Record the pair `GetSpawnArea` last computed (the C# static writes,
/// `NPC.cs:936-937`/`:959-960`).
pub fn note_safe_range(pair: (i32, i32)) {
    SAFE_RANGE_X.store(pair.0, std::sync::atomic::Ordering::Relaxed);
    SAFE_RANGE_Y.store(pair.1, std::sync::atomic::Ordering::Relaxed);
}

/// The last `GetSpawnArea` pair (the C# `NPC.safeRangeX/Y` statics,
/// `WorldGen.cs:4925`/`:5278`).
pub fn last_safe_range() -> (i32, i32) {
    (
        SAFE_RANGE_X.load(std::sync::atomic::Ordering::Relaxed),
        SAFE_RANGE_Y.load(std::sync::atomic::Ordering::Relaxed),
    )
}

/// The rect half of [`get_spawn_area`], free of the full context — the
/// `36 SyncPlayerZone` faeling edge calls it with a remote peer's snapshot
/// position (W4-g48, `NPC.Spawner.SpawnFaelings` `NPC.cs:5985`) and the
/// `SpawnOnPlayer` generic scans with the summoner's inputs
/// (`NPC.cs:81553`). A03-0025: one implementation with
/// [`spawn_area_rects_for`] — the selected item 1254/1299, `player.scope`,
/// the `dualDungeonsSeed` underground half-safe override and the
/// `ZoneOverworldHeight`/`ZoneSkyHeight` bands all come from `area`.
pub fn spawn_area_rects(
    world: &World,
    player_pos: (f32, f32),
    area: SpawnAreaInputs,
) -> (SpawnArea, SpawnArea) {
    spawn_area_rects_for(world, player_pos, area)
}

#[derive(Clone, Copy, Debug)]
pub struct SpawnArea {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

impl SpawnArea {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    /// The `Rectangle.Contains` read the faeling scan needs from outside
    /// this module (W4-g48).
    pub fn contains_tile(&self, x: i32, y: i32) -> bool {
        self.contains(x, y)
    }
}

/// `NPC.GetSpawnArea(Main.player[plr], ...)` inputs for the `SpawnOnPlayer`
/// King Slime scan (`NPC.cs:932-967`, `:81553`): the zone bands come from the
/// summoner's centre tile (`SceneMetrics.cs:672-673`: `Center.ToTileCoordinates()
/// .ClampedInWorld()`), `Main.dualDungeonsSeed` from the world's micro seeds.
fn king_slime_spawn_area_inputs(
    world: &World,
    player_center: (f32, f32),
    held_item: i32,
    scope: bool,
) -> SpawnAreaInputs {
    // `SceneMetrics.cs:334`, `:672-673`: `TileCenter = Center.ToTileCoordinates()
    // .ClampedInWorld()`; `ClampedInWorld` clamps both axes to `maxTilesX - 1`
    // (`Utils.cs:1951-1954`, mirrored by `world_sim::scene_scan`).
    let ty = ((player_center.1 as i32) >> 4).clamp(0, world.width - 1) as f64;
    let world_surface = world.world_surface;
    let zone_sky_height = ty <= world_surface * 0.349_999_994_039_535_5;
    let zone_overworld_height =
        ty <= world_surface && ty > world_surface * 0.349_999_994_039_535_5;
    SpawnAreaInputs {
        selected_item: held_item.clamp(0, u16::MAX as i32) as u16,
        scope,
        dual_dungeons_seed: world
            .micro_seeds
            .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS),
        zone_overworld_height,
        zone_sky_height,
    }
}

/// `NPC.SpawnOnPlayer(plr, 50)` (`NPC.cs:81451-81612`, the generic scan
/// arm the King Slime takes): `GetSpawnArea`'s 500×50 attempts, each
/// drawing a candidate tile (`Next(spawnArea.Left, Right)` +
/// `Next(Top, Bottom)`), refusing solid/house-wall cells (the King's own
/// `m < 250` wall quirk reads `tile[num16, num16]` — the C# typo, kept),
/// walking down to the first solid row, then the King-only
/// `Collision.CanHit` 20-tile headroom + player line-of-sight pair
/// (`:81581-81591`, `m < 400`), the `HasTileSpawnSpace` clear-rect
/// (`:81592`) and the `CheckNotSpawningOnScreen` off-screen gate
/// (`:81601`). The last attempt (`m == 499`) relaxes the safe-area and
/// spawn-space gates (`flag2`). On a hit `SpawnBoss` lands the King at
/// `(x*16+8, y*16)` bottom-centre (`NewNPC`'s anchor, `:81749`), targets
/// the player, arms `timeLeft *= 20` (`:81665`, 937*20) and broadcasts
/// `Announcement.HasAwoken` (`NewNPC`'s type-50 arm, `:81766-81769` —
/// the `SpawnBoss` switch's case-50 silence `:81684` is redundant).
/// Returns the King, or `None` when all 500×50 attempts refuse.
/// W4-f39 closeout: the kill-150 threshold arm calls THIS (the pre-fix
/// port's `spawn_king_slime` surface scan could silently refuse, leaving
/// the counter flipped with no King).
pub(crate) fn spawn_king_slime_on_player(
    world: &World,
    player_pos: (f32, f32),
    player_center: (f32, f32),
    held_item: i32,
    scope: bool,
    screen_players: &[ScreenPlayer],
    target: i32,
    rng: &mut UnifiedRandom,
) -> Option<Npc> {
    // `Spawner.GetSpawnArea` (`NPC.cs:931-967`): the scope/biome-gun
    // extension (`:938-961`) and the `dualDungeonsSeed` underground
    // half-safe override (`:964-967`) both live in `spawn_area_rects_for`;
    // the zone bands are the summoner's (`Main.player[plr]`, zone flags from
    // the centre tile) and the dual-dungeon bit is the world's micro seed.
    let area = king_slime_spawn_area_inputs(world, player_center, held_item, scope);
    let (spawn_area, safe_area) = spawn_area_rects_for(world, player_pos, area);
    // `CheckNotSpawningOnScreen` spends the same `NPC.safeRangeX/Y` pair
    // (`NPC.cs:5444`, `:5461`) raw as pixels.
    let (safe_range_x, safe_range_y) = spawn_safe_ranges_for(area);
    if spawn_area.right <= spawn_area.left || spawn_area.bottom <= spawn_area.top {
        return None;
    }
    let solid = |x: i32, y: i32| {
        world
            .tile(x, y)
            .is_some_and(|t| t.active() && !t.inactive() && tr_core::tiledata::TILE_SOLID.has(t.kind))
    };
    let num12 = 500; // `:81545` (the 316/82 200-attempt arm is not the King)
    let num13 = 50; // `:81546`
    let num14 = num12 / 2;
    // `flag`/`num10`/`num11` (`:81542-81544`) live OUTSIDE the m-loop: a
    // found-but-on-screen candidate survives into later attempts, gets
    // re-validated by their headroom/spawn-space checks (the down-walk
    // only ever SETS flag, never clears it), and the m == 499 `flag2`
    // break accepts it even on-screen. Kept verbatim.
    let mut flag = false;
    let mut num10 = 0;
    let mut num11 = 0;
    for m in 0..num12 {
        let flag2 = m == num12 - 1;
        // `WorldGen.Skyblock.lowTiles` midair arm (`:81558`) folds —
        // skyblock-only, the port's stand-in stays false.
        for _n in 0..num13 {
            let num15 = rng.next_range(spawn_area.left, spawn_area.right);
            let num16 = rng.next_range(spawn_area.top, spawn_area.bottom);
            // `:81566`: the solid refusal, the house-wall refusal
            // (`m < 499`) and the King's `m < 250` wall quirk — the C#
            // reads `Main.tile[num16, num16]` (both indices the Y roll),
            // kept verbatim.
            let house_wall = world
                .tile(num15, num16)
                .is_some_and(|t| tr_core::housing::is_house_wall(t.wall));
            let king_wall = world
                .tile(num16, num16)
                .is_some_and(|t| t.wall > 0);
            if solid(num15, num16) || (house_wall && m < num12 - 1) || (m < num14 && king_wall) {
                continue;
            }
            // `:81570-81580`: walk down to the first solid row; the
            // safe-area refusal applies until the last attempt. A miss
            // leaves flag/num10/num11 as they were (the stale-candidate
            // re-validation below reads them).
            for num17 in num16..spawn_area.bottom {
                if solid(num15, num17) && (flag2 || !safe_area.contains(num15, num16)) {
                    num10 = num15;
                    num11 = num17;
                    flag = true;
                    break;
                }
            }
            // `:81581-81591`: the King-only (`m < 400`) headroom pair —
            // CanHit from the tile above the ground 20 tiles up, then
            // from there to the player's centre. Runs whenever flag is
            // up (INCLUDING a stale candidate from an earlier m). A
            // refusal zeroes the candidate and clears flag.
            if flag && m < num12 - 100 {
                let a = ((num10 as f32) * TILE_PX, (num11 as f32 - 1.0) * TILE_PX);
                let b = ((num10 as f32) * TILE_PX, (num11 as f32 - 1.0 - 20.0) * TILE_PX);
                if !crate::projectile::can_hit(world, a.0, a.1, 16.0, 16.0, b.0, b.1, 16.0, 16.0)
                    || !crate::projectile::can_hit(
                        world,
                        b.0,
                        b.1,
                        16.0,
                        16.0,
                        player_center.0,
                        player_center.1,
                        0.0,
                        0.0,
                    )
                {
                    num10 = 0;
                    num11 = 0;
                    flag = false;
                    continue;
                }
            }
            // `:81592-81595`: the 2×3 clear rect (relaxed on the last m).
            // A refusal clears flag only — the candidate coords survive.
            if flag && !flag2 && !has_tile_spawn_space(world, num10, num11) {
                flag = false;
            }
            if flag {
                break;
            }
        }
        // `:81601-81604`: `(!flag || flag2 || CheckNotSpawningOnScreen)
        // && flag` — with a candidate up, break when the last attempt OR
        // the tile is off-screen. `Spawner.CheckNotSpawningOnScreen`
        // (`NPC.cs:5451-5469`) walks EVERY active player slot and truncates
        // the rect origin to `int` (`(int)(player.Center.X - num - safeRangeX)`,
        // `:5461`); an empty `screen_players` slice falls back to the
        // scanned player's centre. `safeRangeX`/`safeRangeY` are spent RAW
        // as pixel paddings (`:5444`), and a dual-dungeon seed skips a
        // player inside unbreakable walls (`:5459`).
        let hits_screen = |center: (f32, f32)| -> bool {
            let rect_x = (center.0 - (S_WIDTH / 2) as f32 - safe_range_x as f32) as i32;
            let rect_y = (center.1 - (S_HEIGHT / 2) as f32 - safe_range_y as f32) as i32;
            let tile_px = num10 * 16;
            let tile_py = num11 * 16;
            tile_px + 16 > rect_x
                && tile_px < rect_x + S_WIDTH + safe_range_x * 2
                && tile_py + 16 > rect_y
                && tile_py < rect_y + S_HEIGHT + safe_range_y * 2
        };
        if flag
            && (flag2 || {
                let dual_dungeons = world
                    .micro_seeds
                    .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
                if screen_players.is_empty() {
                    !hits_screen(player_center)
                } else {
                    screen_players.iter().all(|p| {
                        (dual_dungeons && p.inside_unbreakable_walls) || !hits_screen(p.center)
                    })
                }
            })
        {
            break;
        }
    }
    if !flag {
        return None;
    }
    let (x, y) = (num10, num11);
    // A03-0057 / `SpawnBoss` -> `NewNPC` (`NPC.cs:81731-81741`): the
    // getGoodWorld `Next(3)` on the caller's scan stream.
    crate::world_sim::npcs::ftw_new_npc_draw(
        rng,
        world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
    );
    // `SpawnBoss` (`:81655`, `:81661-81693`): `NewNPC` at the bottom-centre
    // anchor (`:81749` — position = (X - width/2, Y - height)), Start 1,
    // target the player, `timeLeft *= 20` (`:81665` — activeTime 750 *
    // 1.25 = 937, `:81751`/`:6195`).
    let (w, h) = NpcKind::KingSlime.size();
    let mut king = Npc::new(
        NpcKind::KingSlime,
        x as f32 * TILE_PX + 8.0 - w * 0.5,
        y as f32 * TILE_PX - h,
        // A03-0093 / `NPC.cs:8390-8394`, `:81729-81771`: the `NPC()` ctor
        // leaves `direction`/`oldDirection` 0 and `NewNPC`/`SetDefaults` never
        // write them (the `Start` parameter is the slot-search index).
        0,
        0.0,
    );
    king.hp = king.max_hp;
    king.boss = true;
    king.target = target;
    king.despawn_timer = 937 * 20;
    Some(king)
}

/// `Spawner.GetSpawnRate` (`NPC.cs:473-929`): the sequential multiplier
/// chain, in the vanilla order with the vanilla cast widths (`spawn_rate`
/// steps are `(double)`-then-`(int)`, `max_spawns` steps `(float)`-then-
/// `(int)`), through the town-NPC distribution block (`:799-923`) whose
/// `Main.rand` draws ride the caller's stream — the C#'s `Main.rand` inside
/// the SpawnNPC stage (the port's bridge stream until S1-A-11). The
/// seed/FTW/journey/skyblock branches are constants-off until those seed
/// systems land (M5-SEED-1, M6-CREATIVE-1); the remix arms (`:488-580`)
/// read the world's REMIX seed bit directly (the verifier's
/// `Main.remixWorld` source). The luck tail
/// (`:924-928`, `RollOnlyBadLuckExtreme(50)`) reads `ctx.luck`
/// (W4-f32): at luck >= 0 the roll returns -1 WITHOUT a draw, so the
/// classic stream is byte-identical; negative luck can shrink the rate
/// ×0.85 and grow the cap ×1.15.
pub fn get_spawn_rate(ctx: &SpawnContext, rng: &mut UnifiedRandom) -> SpawnRate {
    let f = &ctx.flags;
    // `NPC.cs:399`/`:419-424` — `SetSpawnFlags` writes `townNPCs =
    // player.townNPCs` (`:409`), then a nearby Shadow Candle clears it to 0.
    // Every town-block arm below reads the RESET value, so the effective
    // count is resolved once here (I8-17).
    let town_npcs = if f.zone_shadow_candle { 0 } else { ctx.town_npcs };
    let mut rate = SpawnRate {
        spawn_rate: DEFAULT_SPAWN_RATE,
        max_spawns: DEFAULT_MAX_SPAWNS,
        // `SetSpawnFlags`' per-attempt reset (`NPC.cs:373` — `spawnFriendly
        // = false`; `noWorms` takes the player-position wall-house write
        // `:410`). I8-17 — the port's `wallHouse` table already exists
        // (`tr_core::edit::wall_house`), so standing behind a player-built
        // wall now suppresses the worm rolls.
        no_worms: {
            // `NPC.cs:367-368` — `pX/pY` are `player.Center / 16`, not the
            // top-left (`player_pos`). I8-17 review P2.
            let ptx = (ctx.player_center.0 / TILE_PX).floor() as i32;
            let pty = (ctx.player_center.1 / TILE_PX).floor() as i32;
            let wall_house = ctx.world.in_bounds(ptx, pty)
                && ctx
                    .world
                    .tile(ptx, pty)
                    .is_some_and(|t| tr_core::edit::wall_house(t.wall));
            // `NPC.cs:419-424` — the Shadow Candle clears `noWorms` (and
            // `noGroundWorms`, cleared in `chosen_tile_no_worms`) after the
            // wall-house write.
            wall_house && !f.zone_shadow_candle
        },
        spawn_friendly: false,
    };
    let underworld = UNDERWORLD_LAYER(ctx.world.height) as f64 * 16.0;
    let rock_px = ctx.world.rock_layer * 16.0 + S_HEIGHT as f64;
    let surface_px = ctx.world.world_surface * 16.0 + S_HEIGHT as f64;
    let pos_y = ctx.player_pos.1 as f64;
    let tile_y = pos_y / TILE_PX as f64;
    // `Main.remixWorld` (`NPC.cs:488-580`): the verifier's source is the
    // world's REMIX seed bit (`World.seeds` — the same value
    // `app.world.seeds.contains(SeedFlags::REMIX)` hands the spawn
    // context). The spawner reads it straight off the context's world so
    // the seed chain stays inside this file.
    let remix = ctx.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);

    // `Main.hardMode` (`:478-483`).
    if f.hard_mode {
        rate.spawn_rate = (DEFAULT_SPAWN_RATE as f64 * 0.9) as i32;
        rate.max_spawns = DEFAULT_MAX_SPAWNS + 1;
    }
    // The depth ladder — underworld / deep / below-surface / night / eclipse,
    // each an else-if of the previous (`:484-558`).
    if pos_y > underworld {
        rate.max_spawns = (rate.max_spawns as f32 * 2.0) as i32;
    } else if pos_y > rock_px {
        // `NPC.cs:486-506`: the below-rock arm splits on remix first
        // (`:488-500`: hardmode ×0.45/×1.8, classic ×0.5/×1.7) vs the
        // non-remix ×0.4/×1.9 (`:501-505`). spawner_1090.
        if remix {
            if f.hard_mode {
                rate.spawn_rate = (rate.spawn_rate as f64 * 0.45) as i32;
                rate.max_spawns = (rate.max_spawns as f32 * 1.8) as i32;
            } else {
                rate.spawn_rate = (rate.spawn_rate as f64 * 0.5) as i32;
                rate.max_spawns = (rate.max_spawns as f32 * 1.7) as i32;
            }
        } else {
            rate.spawn_rate = (rate.spawn_rate as f64 * 0.4) as i32;
            rate.max_spawns = (rate.max_spawns as f32 * 1.9) as i32;
        }
    } else if pos_y > surface_px {
        // `NPC.cs:507-524`: the below-surface arm splits on remix
        // (`:509-513` ×0.4/×1.9) ahead of hardmode (`:514-518` ×0.45/×1.8)
        // and classic (`:519-523` ×0.5/×1.7). spawner_1090.
        if remix {
            rate.spawn_rate = (rate.spawn_rate as f64 * 0.4) as i32;
            rate.max_spawns = (rate.max_spawns as f32 * 1.9) as i32;
        } else if f.hard_mode {
            rate.spawn_rate = (rate.spawn_rate as f64 * 0.45) as i32;
            rate.max_spawns = (rate.max_spawns as f32 * 1.8) as i32;
        } else {
            rate.spawn_rate = (rate.spawn_rate as f64 * 0.5) as i32;
            rate.max_spawns = (rate.max_spawns as f32 * 1.7) as i32;
        }
    } else if remix {
        // `NPC.cs:525-532` — the remix night arm ahead of the classic one:
        // only the night ×0.6/×1.3; the blood-moon/moon-event sub-rolls
        // moved to the post-chain remix block below (`:553-581`).
        if !ctx.day_time {
            rate.spawn_rate = (rate.spawn_rate as f64 * 0.6) as i32;
            rate.max_spawns = (rate.max_spawns as f32 * 1.3) as i32;
        }
    } else if !ctx.day_time {
        rate.spawn_rate = (rate.spawn_rate as f64 * 0.6) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 1.3) as i32;
        if f.blood_moon {
            rate.spawn_rate = (rate.spawn_rate as f64 * 0.3) as i32;
            rate.max_spawns = (rate.max_spawns as f32 * 1.8) as i32;
        }
        if f.moon_event && (pos_y / 16.0) < ctx.world.world_surface {
            rate.spawn_rate = (rate.spawn_rate as f64 * 0.2) as i32;
            rate.max_spawns *= 2;
        }
    } else if ctx.day_time && f.eclipse {
        rate.spawn_rate = (rate.spawn_rate as f64 * 0.2) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 1.9) as i32;
    }
    // `NPC.cs:553-581` — the remix post-chain (NOT an else-if of the depth
    // ladder): the night blood-moon and moon-event rolls with their
    // below-rock ×0.6, and the day eclipse arm, applied on top of the
    // ladder's result. spawner_1090.
    if remix {
        if !ctx.day_time {
            if f.blood_moon {
                rate.spawn_rate = (rate.spawn_rate as f64 * 0.3) as i32;
                rate.max_spawns = (rate.max_spawns as f32 * 1.8) as i32;
                if pos_y > rock_px {
                    rate.spawn_rate = (rate.spawn_rate as f64 * 0.6) as i32;
                }
            }
            if f.moon_event {
                rate.spawn_rate = (rate.spawn_rate as f64 * 0.2) as i32;
                rate.max_spawns *= 2;
                if pos_y > rock_px {
                    rate.spawn_rate = (rate.spawn_rate as f64 * 0.6) as i32;
                }
            }
        } else if ctx.day_time && f.eclipse {
            rate.spawn_rate = (rate.spawn_rate as f64 * 0.2) as i32;
            rate.max_spawns = (rate.max_spawns as f32 * 1.9) as i32;
        }
    }
    // `NPC.cs:582-586` — surface snow under rain cover: the cap grows by
    // `cloudAlpha` of itself, the rate thins by `(1 - cloudAlpha + 1)/2`.
    // I8-16 wired the two missing modifiers.
    if f.zone_snow && (ctx.player_pos.1 as f64 / 16.0) < ctx.world.world_surface {
        rate.max_spawns =
            (rate.max_spawns as f32 + rate.max_spawns as f32 * f.cloud_alpha) as i32;
        rate.spawn_rate =
            (rate.spawn_rate as f32 * (1.0 - f.cloud_alpha + 1.0) / 2.0) as i32;
    }
    // `Main.drunkWorld && Main.tile[pX, pY].wall == 86` (`NPC.cs:588-592`):
    // the ancient dungeon brick wall under the player thins the rate ×0.3 and
    // grows the cap ×1.8, AHEAD of the dungeon group. `pX/pY` are the player
    // center / 16 (`:368`). The seed bit is the world's DRUNK flag.
    if ctx.world.seeds.contains(tr_core::seeds::SeedFlags::DRUNK) {
        let ptx = (ctx.player_center.0 as i32) / 16;
        let pty = (ctx.player_center.1 as i32) / 16;
        if ctx.world.tile(ptx, pty).is_some_and(|t| t.wall == 86) {
            rate.spawn_rate = (rate.spawn_rate as f64 * 0.3) as i32;
            rate.max_spawns = (rate.max_spawns as f32 * 1.8) as i32;
        }
    }
    // The biome/zone branches — the dungeon group is an if, the desert family
    // an else-if ladder, jungle by the town count, then the rest
    // (`:573-657`).
    // A03-0026 / `NPC.cs:593-597`: `if (inDualDungeon || ZoneDungeon)` —
    // the dungeon `×0.3` / `×1.8` arm also fires for a dual-dungeons player
    // inside unbreakable walls.
    if f.zone_dungeon || f.in_dual_dungeon {
        rate.spawn_rate = (rate.spawn_rate as f64 * 0.3) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 1.8) as i32;
    } else if f.zone_sandstorm {
        rate.spawn_rate = (rate.spawn_rate as f32 * if f.hard_mode { 0.4 } else { 0.9 }) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * if f.hard_mode { 1.5 } else { 1.2 }) as i32;
    } else if f.zone_underground_desert {
        rate.spawn_rate = (rate.spawn_rate as f32 * 0.2) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 3.0) as i32;
    } else if f.zone_jungle {
        // The town-pressure tiers (`:604-621`).
        match town_npcs {
            0 => {
                rate.spawn_rate = (rate.spawn_rate as f64 * 0.4) as i32;
                rate.max_spawns = (rate.max_spawns as f32 * 1.5) as i32;
            }
            1 => {
                rate.spawn_rate = (rate.spawn_rate as f64 * 0.55) as i32;
                rate.max_spawns = (rate.max_spawns as f64 * 1.4) as i32;
            }
            2 => {
                rate.spawn_rate = (rate.spawn_rate as f64 * 0.7) as i32;
                rate.max_spawns = (rate.max_spawns as f32 * 1.3) as i32;
            }
            _ => {
                rate.spawn_rate = (rate.spawn_rate as f64 * 0.85) as i32;
                rate.max_spawns = (rate.max_spawns as f32 * 1.2) as i32;
            }
        }
    } else if f.zone_evil {
        rate.spawn_rate = (rate.spawn_rate as f64 * 0.65) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 1.3) as i32;
    } else if f.zone_meteor {
        rate.spawn_rate = (rate.spawn_rate as f64 * 0.4) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 1.1) as i32;
    }
    if f.zone_temple {
        rate.spawn_rate = (rate.spawn_rate as f32 * 0.8) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 1.2) as i32;
        // `NPC.cs:645-649` — the remix temple: an additional ×0.4/×1.5.
        if remix {
            rate.spawn_rate = (rate.spawn_rate as f64 * 0.4) as i32;
            rate.max_spawns = (rate.max_spawns as f32 * 1.5) as i32;
        }
    }
    // `NPC.cs:651-655` — remix + corrupt/crimson above the surface:
    // ×0.5/×2 (`player.position.Y / 16f < Main.worldSurface`).
    if remix && f.zone_evil && (ctx.player_pos.1 as f64 / 16.0) < ctx.world.world_surface {
        rate.spawn_rate = (rate.spawn_rate as f64 * 0.5) as i32;
        rate.max_spawns *= 2;
    }
    if f.zone_hallow_deep && pos_y > rock_px {
        rate.spawn_rate = (rate.spawn_rate as f64 * 0.65) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 1.3) as i32;
    }
    // A03-0026 / `NPC.cs:661-665`: `tresspassingDualDungeon` — f32
    // `×0.6` / `×1.3`, after the hallow block and ahead of the WoF override.
    if f.tresspassing_dual_dungeon {
        rate.spawn_rate = (rate.spawn_rate as f32 * 0.6) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 1.3) as i32;
    }
    // The Wall of Flesh underworld override (`:667-672`).
    if f.wof_active && pos_y > underworld {
        rate.max_spawns = (rate.max_spawns as f32 * 0.3) as i32;
        rate.spawn_rate *= 3;
    }
    // The nearby-NPC ramps — the always pass (`:673-690`), then the extra
    // deep/evil pass (`:691-701`).
    let nearby = ctx.nearby_active_npcs as f64;
    let max_f = rate.max_spawns as f64;
    if nearby < max_f * 0.2 {
        rate.spawn_rate = (rate.spawn_rate as f32 * 0.6) as i32;
    } else if nearby < max_f * 0.4 {
        rate.spawn_rate = (rate.spawn_rate as f32 * 0.7) as i32;
    } else if nearby < max_f * 0.6 {
        rate.spawn_rate = (rate.spawn_rate as f32 * 0.8) as i32;
    } else if nearby < max_f * 0.8 {
        rate.spawn_rate = (rate.spawn_rate as f32 * 0.9) as i32;
    }
    if tile_y > (ctx.world.world_surface + ctx.world.rock_layer) / 2.0 || f.zone_evil {
        if nearby < max_f * 0.2 {
            rate.spawn_rate = (rate.spawn_rate as f32 * 0.7) as i32;
        } else if nearby < max_f * 0.4 {
            rate.spawn_rate = (rate.spawn_rate as f32 * 0.9) as i32;
        }
    }
    // `NPC.cs:698-702` — remix + shallow (below the surface) evil:
    // ×0.8/×2, after the nearby pass and before the player-state block.
    if remix && f.zone_evil && (ctx.player_pos.1 as f64 / 16.0) < ctx.world.world_surface {
        rate.spawn_rate = (rate.spawn_rate as f64 * 0.8) as i32;
        rate.max_spawns *= 2;
    }
    // The player-state and candle modifiers (`:702-740`).
    if f.invis {
        rate.spawn_rate = (rate.spawn_rate as f32 * 1.2) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 0.8) as i32;
    }
    if f.calmed {
        rate.spawn_rate = (rate.spawn_rate as f32 * 1.65) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 0.6) as i32;
    }
    if f.sunflower {
        rate.spawn_rate = (rate.spawn_rate as f32 * 1.2) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 0.8) as i32;
    }
    if f.angler_set {
        rate.spawn_rate = (rate.spawn_rate as f32 * 1.3) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 0.7) as i32;
    }
    if f.enemy_spawns {
        rate.spawn_rate = (rate.spawn_rate as f64 * 0.5) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 2.0) as i32;
    }
    if f.zone_water_candle {
        if !f.zone_peace_candle {
            rate.spawn_rate = (rate.spawn_rate as f64 * 0.75) as i32;
            rate.max_spawns = (rate.max_spawns as f32 * 1.5) as i32;
        }
    } else if f.zone_peace_candle {
        rate.spawn_rate = (rate.spawn_rate as f64 * 1.3) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 0.7) as i32;
    }
    if f.zone_water_candle && tile_y < ctx.world.world_surface * 0.3499999940395355 {
        rate.spawn_rate = (rate.spawn_rate as f64 * 0.5) as i32;
    }
    // `NPC.cs:744-748` — `player.isNearFairy()`: rate ×1.2, cap ×0.8 (I8-16).
    if f.near_fairy {
        rate.spawn_rate = (rate.spawn_rate as f32 * 1.2) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 0.8) as i32;
    }
    // The caps (`:741-751`): the rate floors at 10 % of the default, the cap
    // at 3x the default.
    if (rate.spawn_rate as f64) < DEFAULT_SPAWN_RATE as f64 * 0.1 {
        rate.spawn_rate = (DEFAULT_SPAWN_RATE as f64 * 0.1) as i32;
    }
    if rate.max_spawns > DEFAULT_MAX_SPAWNS * 3 {
        rate.max_spawns = DEFAULT_MAX_SPAWNS * 3;
    }
    // `NPC.cs:758-762` — `Main.getGoodWorld` (the For-the-Worthy seed):
    // rate ×0.8, cap ×1.2, between the caps and the Journey block.
    let ftw = ctx
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    if ftw {
        rate.spawn_rate = (rate.spawn_rate as f32 * 0.8) as i32;
        rate.max_spawns = (rate.max_spawns as f32 * 1.2) as i32;
    }
    // `Main.IsJourneyMode` (`:762-770`): the spawn-rate power divides the
    // rate and multiplies the cap by the remapped x0.1..10 factor — the
    // `(int)` casts truncate, the factor is the raw float (no rounding).
    if f.journey_mode {
        let value = f.journey_spawn_rate;
        rate.spawn_rate = (rate.spawn_rate as f32 / value) as i32; // `:767`
        rate.max_spawns = (rate.max_spawns as f32 * value) as i32; // `:768`
    }
    // The moon-event raid pacing (`NPC.cs:771-775`): `(pumpkinMoon ||
    // snowMoon) && (remixWorld || player.position.Y < worldSurface * 16)` —
    // the remix term paces a remix player at ANY depth, the classic term only
    // above the surface line (research 24, errata).
    if f.moon_event && (remix || pos_y < ctx.world.world_surface * 16.0) {
        rate.max_spawns =
            (DEFAULT_MAX_SPAWNS as f64 * (2.0 + 0.3 * ctx.active_players as f64)) as i32;
        rate.spawn_rate = 20;
    }
    // `NPC.cs:777-781` — `DD2Event.Ongoing && ZoneOldOneArmy` resets the
    // moon-event pacing back to the stock defaults (`defaultMaxSpawns` /
    // `defaultSpawnRate`), BEFORE the invaders override below.
    if f.dd2_ongoing && f.zone_old_one_army {
        rate.max_spawns = DEFAULT_MAX_SPAWNS;
        rate.spawn_rate = DEFAULT_SPAWN_RATE;
    }
    // The invaders override (`NPC.cs:781-785`), after the rate floor/cap and
    // moon pacing but before the pre-Skeletron dungeon override (`:786-789`).
    if ctx.invaders {
        rate.max_spawns =
            (DEFAULT_MAX_SPAWNS as f64 * (2.0 + 0.3 * ctx.active_players as f64)) as i32;
        rate.spawn_rate = 20;
    }
    if f.zone_dungeon && !f.downed_boss3 {
        rate.spawn_rate = 10;
    }
    // `NPC.cs:791-794` — the Skyblock low-tile worlds halve the spawn rate
    // (integer division), after the pre-Skeletron dungeon override and
    // ahead of the town-NPC block.
    if ctx.world.skyblock_low_tiles {
        rate.spawn_rate /= 2;
    }
    // The town-NPC distribution block (`NPC.cs:799-923`): with no invasion,
    // no event window (blood/pumpkin/snow — unless it is day), no eclipse
    // (unless it is night), no evil/crimson zone, no meteor zone and no
    // Old-One-army zone, the town count picks a ladder and draws `Main.rand`
    // for the `noWorms` latch and the `spawnFriendly`/spawnRate rescale.
    // `flag = ZoneCorrupt || ZoneCrimson` (`:794`), cleared by
    // `Main.infectedSeed` (`:795-798`, W4-c41) — but the gate's explicit
    // `!this.ZoneCrimson` term (`:799`) survives the clear, so an infected
    // world opens the gate in corruption and stays closed in crimson.
    // `ZoneOldOneArmy` rides `SpawnFlags::zone_old_one_army` (feed
    // `SceneMetrics.old_one_army` pending in `world_sim/npcs.rs`). The remix
    // `inRemixStartingArea` (`SetSpawnFlags` `:415`, read by the `:802`
    // gate) is live now. `WorldGen.Skyblock.lowTiles` guards the town-NPC
    // `townNPCs == 1` arms (`:806`/`:859`) through the world's
    // `skyblock_low_tiles` field; the shadow candle's `townNPCs = 0` (`:419-424`)
    // is live too. The draws ride the caller's stream in the C#'s order;
    // `townNPCs == 0` matches no arm and draws nothing.
    let flag = f.zone_evil && !f.infected_seed; // `:794-798`
    // `NPC.cs:415`: `Main.remixWorld && player.Center.X / 16f >
    // maxTilesX * 0.39 + 50 && < maxTilesX * 0.61` — the remix starting
    // area never runs the town ladder (`:802`).
    let center_x_tiles = ctx.player_center.0 as f64 / 16.0;
    let in_remix_starting_area = remix
        && center_x_tiles > ctx.world.width as f64 * 0.39 + 50.0
        && center_x_tiles < ctx.world.width as f64 * 0.61;
    if !ctx.invaders
        && ((!f.blood_moon && !f.moon_event) || ctx.day_time)
        && (!f.eclipse || !ctx.day_time)
        && !flag
        && !f.zone_crimson
        && !f.zone_meteor
        && !f.zone_old_one_army
    {
        // `player.Center.Y / 16f > (float)Main.UnderworldLayer &&
        // !inRemixStartingArea` (`:802`).
        if ctx.player_center.1 / 16.0 > UNDERWORLD_LAYER(ctx.world.height) as f32
            && !in_remix_starting_area
        {
            if town_npcs == 1 {
                // `NPC.cs:806` — the low-tile worlds skip the whole
                // townNPCs == 1 underworld arm (no draws, no rescale).
                if !ctx.world.skyblock_low_tiles {
                    if rng.next_max(2) == 0 {
                        rate.no_worms = true; // `:809`
                    }
                    if rng.next_max(10) == 0 {
                        rate.spawn_friendly = true; // `:813`
                        rate.max_spawns = (rate.max_spawns as f32 as f64 * 0.5) as i32;
                    // `:814`
                    } else {
                        rate.spawn_rate = (rate.spawn_rate as f32 as f64 * 1.25) as i32;
                        // `:818`
                    }
                }
            } else if town_npcs == 2 {
                if rng.next_max(4) != 0 {
                    rate.no_worms = true; // `:826`
                }
                if rng.next_max(5) == 0 {
                    rate.spawn_friendly = true; // `:830`
                    rate.max_spawns = (rate.max_spawns as f32 as f64 * 0.5) as i32;
                // `:831`
                } else {
                    rate.spawn_rate = (rate.spawn_rate as f32 as f64 * 1.5) as i32;
                    // `:835`
                }
            } else if town_npcs >= 3 {
                if rng.next_max(10) != 0 {
                    rate.no_worms = true; // `:842`
                }
                if rng.next_max(3) == 0 {
                    rate.spawn_friendly = true; // `:846`
                    rate.max_spawns = (rate.max_spawns as f32 as f64 * 0.5) as i32;
                // `:847`
                } else {
                    rate.spawn_rate = (rate.spawn_rate as f32 * 2.0) as i32; // `:851` — `(float)spawnRate * 2f`
                }
            }
        } else if town_npcs == 1 {
            rate.no_worms = true; // `:857` (unconditional)
            // `NPC.cs:859` — the low-tile worlds skip the graveyard/friendly
            // ladder below (no `Next(3)`/`Next(9)` draws).
            if !ctx.world.skyblock_low_tiles {
                if f.zone_graveyard && (!f.zone_peace_candle || rng.next_max(3) == 0) {
                    // `:860`
                    rate.spawn_rate = (rate.spawn_rate as f32 as f64 * 1.66) as i32; // `:862`
                    if rng.next_max(9) == 1 {
                        // `:863`
                        rate.spawn_friendly = true; // `:865`
                        rate.max_spawns = (rate.max_spawns as f32 as f64 * 0.6) as i32;
                        // `:866`
                    }
                } else if rng.next_max(3) == 1 {
                    // `:869`
                    rate.spawn_friendly = true; // `:871`
                    rate.max_spawns = (rate.max_spawns as f32 as f64 * 0.6) as i32; // `:872`
                } else {
                    rate.spawn_rate = (rate.spawn_rate as f32 * 2.0) as i32; // `:876`
                }
            }
        } else if town_npcs == 2 {
            rate.no_worms = true; // `:882`
            if f.zone_graveyard && (!f.zone_peace_candle || rng.next_max(3) == 0) {
                // `:883`
                rate.spawn_rate = (rate.spawn_rate as f32 as f64 * 2.33) as i32; // `:885`
                if rng.next_max(6) == 1 {
                    // `:886`
                    rate.spawn_friendly = true; // `:888`
                    rate.max_spawns = (rate.max_spawns as f32 as f64 * 0.6) as i32;
                    // `:889`
                }
            } else if rng.next_max(3) != 0 {
                // `:892`
                rate.spawn_friendly = true; // `:894`
                rate.max_spawns = (rate.max_spawns as f32 as f64 * 0.6) as i32; // `:895`
            } else {
                rate.spawn_rate = (rate.spawn_rate as f32 * 3.0) as i32; // `:899`
            }
        } else if town_npcs >= 3 {
            rate.no_worms = true; // `:904`
            if f.zone_graveyard && (!f.zone_peace_candle || rng.next_max(3) == 0) {
                // `:905`
                rate.spawn_rate = (rate.spawn_rate as f32 * 3.0) as i32; // `:907`
                if rng.next_max(3) == 1 {
                    // `:908`
                    rate.spawn_friendly = true; // `:910`
                    rate.max_spawns = (rate.max_spawns as f32 as f64 * 0.6) as i32;
                    // `:911`
                }
            } else {
                // `!Main.expertMode || Main.rand.Next(30) != 0` (`:917`):
                // `Main.expertMode` is `Main.Difficulty >= Expert`
                // (`Main.cs:2899`); `Main.Difficulty` (`Main.cs:2901-2926`)
                // reads the Journey slider override (`_gameModeDifficultyOverride`,
                // mirrored as `World::difficulty_override`, synced by the
                // growth tick) FIRST, else GameMode 1/2 (Expert/Master), then
                // adds the For-the-Worthy `getGoodWorld` bump (Classic+FTW is
                // Expert; Journey without the slider stays Classic). An expert
                // world draws the `Next(30)` and only a zero keeps
                // `spawnFriendly`; Classic short-circuits BEFORE the draw, as
                // the C# `||` does.
                let expert_mode = crate::npc_ai_town::difficulty_with_override(
                    ctx.world,
                    ctx.world.difficulty_override,
                ) >= crate::npc_scaling::EXPERT;
                if !expert_mode || rng.next_max(30) != 0 {
                    rate.spawn_friendly = true; // `:919`
                }
                rate.max_spawns = (rate.max_spawns as f32 as f64 * 0.6) as i32; // `:921`
            }
        }
    }
    // The luck tail (`NPC.cs:924-928`): `!spawnFriendly &&
    // RollOnlyBadLuckExtreme(50) == 0` shrinks the rate ×0.85 and
    // grows the cap ×1.15. It sits AFTER the town-NPC gate closes
    // (`:924`), so it runs on every tick, including invasions and moon
    // events. `Luck.cs:53-60`: only NEGATIVE luck draws (the
    // `NextFloat` gate, then `Next(50 / 10)` = `Next(5)`); luck >= 0
    // returns -1 without touching the stream, so the classic world
    // consumes exactly what it did before (W4-f32).
    if !rate.spawn_friendly
        && tr_core::loot::roll_only_bad_luck_extreme(rng, ctx.luck, 50) == 0
    {
        rate.spawn_rate = (rate.spawn_rate as f32 * 0.85) as i32; // `:927`
        rate.max_spawns = (rate.max_spawns as f32 * 1.15) as i32; // `:928`
    }
    rate
}

/// `Spawner.HasTileSpawnSpace` + `CanSpawnInTiles` + `CanSpawnInTile`
/// (NPC.cs:5413-5449): the
/// 2×3-tile rect above the ground tile must be free of solid tiles and lava.
pub(crate) fn has_tile_spawn_space(world: &World, x: i32, y: i32) -> bool {
    let left = x - SPAWN_SPACE_X / 2;
    let top = y - SPAWN_SPACE_Y;
    // `WorldGen.InWorld(rect)` (`WorldGen.cs:9649-9657`): the rect test rejects
    // the far edge too (`rect.X + rect.Width >= maxTilesX`), one tile tighter
    // than a per-tile `in_bounds` walk.
    if left < 0
        || left + SPAWN_SPACE_X >= world.width
        || top < 0
        || top + SPAWN_SPACE_Y >= world.height
    {
        return false;
    }
    for i in left..left + SPAWN_SPACE_X {
        for j in top..top + SPAWN_SPACE_Y {
            if !world.in_bounds(i, j) {
                return false;
            }
            let t = world.tile(i, j);
            let Some(t) = t else {
                continue;
            };
            let solid = t.active() && !t.inactive() && tr_core::tiledata::TILE_SOLID.has(t.kind);
            let lava = t.liquid > 0 && t.liquid_kind() == tr_core::tile::LiquidKind::Lava;
            if solid || lava {
                return false;
            }
        }
    }
    true
}

/// `Spawner.CheckNotSpawningOnScreen` (NPC.cs:5451-5469): the tile must lie
/// outside every active player's spawn-screen rect. `NPC.cs:5456-5467`
/// walks `Main.player[0..255]`, skips `!active` slots (the context carries
/// only the active players) and, on a dual-dungeon seed, skips players
/// inside unbreakable walls (`:5459`). An empty `screen_players` slice is
/// the minimal-`ctx` fallback to the single local centre.
fn check_not_spawning_on_screen(ctx: &SpawnContext, _safe: &SpawnArea, x: i32, y: i32) -> bool {
    // `NPC.cs:5461` spends the `safeRangeX/Y` `GetSpawnArea` computed for the
    // local player (1254/1299/scope widened), not the base 62/39 pair.
    let (safe_range_x, safe_range_y) = spawn_safe_ranges_for(ctx.area_inputs);
    if ctx.screen_players.is_empty() {
        return not_on_player_screen_with_safe(
            ctx.player_center,
            x,
            y,
            safe_range_x,
            safe_range_y,
        );
    }
    let dual_dungeons = ctx
        .world
        .micro_seeds
        .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    ctx.screen_players.iter().all(|p| {
        (dual_dungeons && p.inside_unbreakable_walls)
            || not_on_player_screen_with_safe(p.center, x, y, safe_range_x, safe_range_y)
    })
}

/// One active player for [`check_not_spawning_on_screen`]:
/// `Main.player[i].Center` (pixels) and `insideUnbreakableWalls`
/// (`NPC.cs:5458-5461`).
#[derive(Clone, Copy, Debug)]
pub struct ScreenPlayer {
    pub center: (f32, f32),
    pub inside_unbreakable_walls: bool,
}

/// One player's screen-rect half of [`check_not_spawning_on_screen`] (the
/// C# loop body, `NPC.cs:5461-5465`): `true` when the 16×16 tile lies
/// outside the inflated screen rect. Free of the context for the faeling
/// edge's caller (W4-g48).
pub fn not_on_player_screen(player_center: (f32, f32), x: i32, y: i32) -> bool {
    let (safe_range_x, safe_range_y) = spawn_safe_ranges_for(SpawnAreaInputs::default());
    not_on_player_screen_with_safe(player_center, x, y, safe_range_x, safe_range_y)
}

/// [`not_on_player_screen`] with the explicit `NPC.cs:5461` pixel paddings
/// (`safeRangeX/Y` from `GetSpawnArea`, widened by the held 1254/1299/scope).
fn not_on_player_screen_with_safe(
    player_center: (f32, f32),
    x: i32,
    y: i32,
    safe_range_x: i32,
    safe_range_y: i32,
) -> bool {
    let num = S_WIDTH / 2;
    let num2 = S_HEIGHT / 2;
    let (cx, cy) = player_center;
    // I7-6 - `safeRangeX`/`safeRangeY` are PIXEL paddings even though they
    // are derived from `sWidth/sHeight / 16` (`NPC.cs:935-936` yields
    // 62/39): `:5461` spends them raw. Multiplying by 16 here inflated the
    // "on screen" rect from 2044x1278 px to 3904x2448 px.
    // `:5461` truncates the rect ORIGIN to `int` (`(int)(player.Center.X …)`)
    // before `Rectangle.Intersects`; the pre-fix f32 origin kept the
    // fractional player centre (up to a 1-px edge shift).
    let rect_x = (cx - num as f32 - safe_range_x as f32) as i32;
    let rect_y = (cy - num2 as f32 - safe_range_y as f32) as i32;
    let tile_px = x * 16;
    let tile_py = y * 16;
    // Rectangle.Intersects between the 16×16 tile and the inflated screen rect.
    !(tile_px + 16 > rect_x
        && tile_px < rect_x + S_WIDTH + safe_range_x * 2
        && tile_py + 16 > rect_y
        && tile_py < rect_y + S_HEIGHT + safe_range_y * 2)
}

/// `Spawner.Spawning_SandstoneCheck` (`NPC.cs:5471-5510`): the sandstorm
/// desert ladder's floor gate — count the connected sand mass below and
/// beside the spawn tile: 8 rows down, each row the centre cell + up to 4
/// right + up to 4 left, every side breaking on the first non-sand cell.
/// `>= 40` passes (the remix `>= 10` arm reads the world's REMIX seed bit).
/// `WorldGen.InWorld(x, y, 10)` refuses the border.
/// W4-c40.
pub(crate) fn spawning_sandstone_check(world: &World, x: i32, y: i32) -> bool {
    // `WorldGen.InWorld(x, y, 10)` (`WorldGen.cs:9640-9647`).
    if x < 10 || x >= world.width - 10 || y < 10 || y >= world.height - 10 {
        return false;
    }
    let is_sand = |tx: i32, ty: i32| {
        world
            .tile(tx, ty)
            .is_some_and(|t| t.active() && tr_core::tiledata::SET_CONVERSION_SAND.has(t.kind))
    };
    let mut num = 0;
    for i in 0..8 {
        // `:5480-5485`: the centre cell — a break ends the WHOLE scan.
        if !is_sand(x, y + i) {
            break;
        }
        num += 1;
        // `:5486-5494`: up to 4 right.
        for j in 1..=4 {
            if !is_sand(x + j, y + i) {
                break;
            }
            num += 1;
        }
        // `:5495-5503`: up to 4 left.
        for k in 1..=4 {
            if !is_sand(x - k, y + i) {
                break;
            }
            num += 1;
        }
    }
    // `:5505-5509`: the remix arm passes at 10 connected cells, the classic
    // one needs 40.
    if world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) {
        return num >= 10;
    }
    num >= 40
}

/// `Spawner.FindGroundTile` (NPC.cs:5886-5905): walk down at most 30 tiles to
/// the first `SolidTile3` ground tile (`nactive && tileSolid &&
/// !tileSolidTop`, `WorldGen.cs:71235-71246`), with the
/// `InheritTypeOfTileBelowForNPCSpawning` step for tiles 421/422
/// (`TileID.cs:590`) — the pre-fix version used plain solid (solid-top
/// tiles qualified) and skipped the inherit step.
fn find_ground_tile(world: &World, x: i32, y: i32) -> i32 {
    let solid = |x: i32, y: i32| {
        // `WorldGen.SolidTile3(i, j)` (`WorldGen.cs:71226-71233`) starts
        // with `InWorld(i, j, 1)` (`WorldGen.cs:9640-9647`), which rejects
        // the 1-tile border ring (x/y = 0 or max-1) before the tile read.
        x >= 1
            && x < world.width - 1
            && y >= 1
            && y < world.height - 1
            && world.tile(x, y).is_some_and(|t| {
                t.active()
                    && !t.inactive()
                    && tr_core::tiledata::TILE_SOLID.has(t.kind)
                    && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
            })
    };
    let mut ground_y = y;
    // `:5889-5892`: a 421/422 tile inherits the first valid ground below.
    if world
        .tile(x, y)
        .is_some_and(|t| matches!(t.kind, 421 | 422))
        && solid(x, y + 1)
    {
        ground_y = y + 1;
    }
    if solid(x, ground_y) {
        return ground_y;
    }
    for i in y + 1..y + 30 {
        if solid(x, i) {
            return i;
        }
    }
    ground_y
}

/// `Main.tileDungeon` (`Main.cs:7992-7997`): the six dungeon bricks.
fn main_tile_dungeon(kind: u16) -> bool {
    matches!(kind, 41 | 43 | 44 | 677..=679)
}

/// `Spawner.GetSpawnWallType` (`NPC.cs:1012-1020`): the wall above the spawn
/// tile, with the 244 (living-tree) override from the cell above it or the
/// spawn tile itself.
fn get_spawn_wall_type(world: &World, x: i32, y: i32) -> u16 {
    let mut result = world.tile(x, y - 1).map(|t| t.wall).unwrap_or(0);
    if world.tile(x, y - 2).is_some_and(|t| t.wall == 244)
        || world.tile(x, y).is_some_and(|t| t.wall == 244)
    {
        result = 244;
    }
    result
}

/// `Spawner.PostCheckChosenSpawnTile` (`NPC.cs:1022-1048`): I8-15 lands the
/// dungeon-tile/wall gate (`:1024-1027`), A03-0027 the dual-dungeon tile-48
/// refusal (`:1029-1032`), then the liquid pair and the 477/492 10 %
/// rejection (`:1043-1046`, including its `Next(100)` draw so the spawn
/// stream matches).
fn post_check_chosen_spawn_tile(
    ctx: &SpawnContext,
    x: i32,
    y: i32,
    ground_y: i32,
    rng: &mut UnifiedRandom,
) -> bool {
    let world = ctx.world;
    // `:329-330`: `tileType` is the GROUND tile's type, `wallType` the
    // `GetSpawnWallType` probe around the spawn tile.
    let tile_type = world.tile(x, ground_y).map(|t| t.kind).unwrap_or(0);
    let wall_type = get_spawn_wall_type(world, x, y);
    // `:1024-1027`: a Dungeon-zone spawn needs a dungeon ground brick AND a
    // wall.
    if ctx.flags.zone_dungeon && (!main_tile_dungeon(tile_type) || wall_type == 0) {
        return false;
    }
    // A03-0027 / `NPC.cs:1029-1032`: `Main.dualDungeonsSeed &&
    // Main.tile[spawnTileX, spawnTileY].type == 48` refuses the chosen tile.
    if world
        .micro_seeds
        .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS)
        && world.tile(x, y).is_some_and(|t| t.kind == 48)
    {
        return false;
    }
    // `PostCheckChosenSpawnTile` (`NPC.cs:1032-1042`): the two liquid tiles
    // above the ground reject SHIMMER and HONEY only — plain water passes
    // (the water spawns ride it: `waterTile` in `SetSpawnFlagsForChosenTile`
    // `:1057`). Liquid lives in INACTIVE tiles, so the pre-fix `t.active()`
    // guard made the rejection unreachable.
    let liquid_at = |dy: i32| world.tile(x, y + dy).is_some_and(|t| t.liquid > 0);
    if liquid_at(-1) && liquid_at(-2) {
        let kind = world
            .tile(x, y - 1)
            .map(|t| t.liquid_kind())
            .unwrap_or(tr_core::tile::LiquidKind::Water);
        if matches!(
            kind,
            tr_core::tile::LiquidKind::Shimmer | tr_core::tile::LiquidKind::Honey
        ) {
            return false;
        }
    }
    // `:1043-1046`: the 477/492 (marble/granite) 10 % rejection; the draw
    // runs only when every event gate is clear (`:1043`'s short-circuit).
    if (tile_type == 477 || tile_type == 492)
        && !ctx.flags.blood_moon
        && !ctx.flags.eclipse
        && ctx.invasion_type <= 0
        && !ctx.flags.moon_event
        && !world.slime_rain
        && rng.next_max(100) < 10
    {
        return false;
    }
    true
}

/// `Spawner.SetSpawnFlagsForChosenTile`'s marble/granite scan
/// (`NPC.cs:1058-1142`; the DRAW-bearing branch is `:1076-1141`). The chosen
/// tile's own type (367 marble / 368 granite), then the PLAYER's tile
/// short-circuit the scan without a draw; only the `else` runs the two rings
/// — `Next(20,31)` radius + `Next(1,4)` x-stride around the spawn tile with a
/// `Next(1,4)` row-stride drawn per column, then `Next(30,61)` + `Next(3,7)`
/// around `pX/pY` (the player CENTRE tile, `:367-368`) with a `Next(3,7)`
/// row-stride per column. Every column draws its row-stride even when the
/// ring is empty (the C# `for` head). No downstream consumer exists yet —
/// `nearMarble`/`nearGranite` gate the granite/marble roster arms, unported
/// (research/24) — so the scan's contract here is the vanilla draw order the
/// pre-fix port skipped (spawner_2657).
fn set_spawn_marble_granite_flags(
    ctx: &SpawnContext,
    x: i32,
    y_tile: i32,
    rng: &mut UnifiedRandom,
) -> (bool, bool) {
    let kind_at = |tx: i32, ty: i32| ctx.world.tile(tx, ty).map(|t| t.kind).unwrap_or(0);
    // `:1058-1073` — the four no-draw short-circuits, in the C# order.
    let spawn_kind = kind_at(x, y_tile);
    if spawn_kind == 367 {
        return (true, false);
    }
    if spawn_kind == 368 {
        return (false, true);
    }
    // `:367-368` — `pX/pY` are the player CENTRE tile.
    let px = (ctx.player_center.0 / TILE_PX).floor() as i32;
    let py = (ctx.player_center.1 / TILE_PX).floor() as i32;
    let player_kind = kind_at(px, py);
    if player_kind == 367 {
        return (true, false);
    }
    if player_kind == 368 {
        return (false, true);
    }
    let mut near_marble = false;
    let mut near_granite = false;
    // `:1076-1108` — the spawn-tile ring: the two head draws, then the
    // bounds clamps (each later clamp reads the UPDATED radius, the C#
    // order), then the column scan's per-column row-stride.
    let mut radius = rng.next_range(20, 31);
    let step = rng.next_range(1, 4);
    if x - radius < 0 {
        radius = x;
    }
    if y_tile - radius < 0 {
        radius = y_tile;
    }
    if x + radius >= ctx.world.width {
        radius = ctx.world.width - x - 1;
    }
    if y_tile + radius >= ctx.world.height {
        radius = ctx.world.height - y_tile - 1;
    }
    let mut i = x - radius;
    while i <= x + radius {
        let row_step = rng.next_range(1, 4);
        let mut j = y_tile - radius;
        while j <= y_tile + radius {
            let k = kind_at(i, j);
            if k == 367 {
                near_marble = true;
            }
            if k == 368 {
                near_granite = true;
            }
            j += row_step;
        }
        i += step;
    }
    // `:1109-1141` — the player-centre ring (upper clamps end at `-2`, the
    // C# asymmetry with the spawn-tile ring's `-1`).
    let mut radius = rng.next_range(30, 61);
    let step = rng.next_range(3, 7);
    if px - radius < 0 {
        radius = px;
    }
    if py - radius < 0 {
        radius = py;
    }
    if px + radius >= ctx.world.width {
        radius = ctx.world.width - px - 2;
    }
    if py + radius >= ctx.world.height {
        radius = ctx.world.height - py - 2;
    }
    let mut kx = px - radius;
    while kx <= px + radius {
        let row_step = rng.next_range(3, 7);
        let mut ly = py - radius;
        while ly <= py + radius {
            let k = kind_at(kx, ly);
            if k == 367 {
                near_marble = true;
            }
            if k == 368 {
                near_granite = true;
            }
            ly += row_step;
        }
        kx += step;
    }
    (near_marble, near_granite)
}

/// `Spawner.SetSpawnFlagsForChosenTile`'s spider band (`NPC.cs:1148-1176`):
/// the per-chosen-tile `spawnSpider` latch the `:1660` pool arm reads. The
/// depth gate is `spawnTileY > rockLayer && spawnTileY < UnderworldLayer`
/// (DST drops the rock floor, `:1149-1152`); behind `!ZoneDungeon &&
/// !invaders` a `Next(3)` picks the scan arm (hit → `Next(5,15)` radius +
/// the ±radius wall-62 box scan, x-bounds-guarded, NO break on a hit) vs
/// the else arm (the PLAYER's own tile wall, `pX/pY` = the centre tile,
/// `:367-368`). The marble/granite scan ahead of this block is
/// [`set_spawn_marble_granite_flags`] (`:1058-1142`); both run at the head
/// of `spawn_npc_at` BEFORE the `GetZombieSettings` style draw (the C# call
/// order). W4-g41 spawn pool.
fn set_spawn_spider_flag(ctx: &SpawnContext, x: i32, y_tile: i32, rng: &mut UnifiedRandom) -> bool {
    let underworld = UNDERWORLD_LAYER(ctx.world.height);
    let mut depth_ok = (y_tile as f64) > ctx.world.rock_layer && y_tile < underworld;
    if ctx.flags.dont_starve {
        depth_ok = y_tile < underworld; // `:1151`
    }
    if !depth_ok || ctx.flags.zone_dungeon || ctx.invaders {
        return false; // `:1153` — the whole block (and its Next(3)) is gated
    }
    if rng.next_max(3) == 0 {
        // `:1155-1170` — the scan arm. The radius draw runs even when the
        // x-bounds guard then skips the scan (the C# draws before checking).
        let r = rng.next_range(5, 15);
        if x - r >= 0 && x + r < ctx.world.width {
            for m in (x - r)..(x + r) {
                for n in (y_tile - r)..(y_tile + r) {
                    if ctx.world.tile(m, n).is_some_and(|t| t.wall == 62) {
                        return true; // a hit latches; the C# keeps scanning
                        // but the flag is already true — same result, and
                        // the scan draws NOTHING, so the early return is
                        // stream-identical.
                    }
                }
            }
        }
        false
    } else {
        // `:1172-1175` — the else arm reads the PLAYER's tile wall.
        let px = (ctx.player_center.0 / 16.0) as i32;
        let py = (ctx.player_center.1 / 16.0) as i32;
        ctx.world.tile(px, py).is_some_and(|t| t.wall == 62)
    }
}

/// `Spawner.SetSpawnFlagsForChosenTile`'s tail (`NPC.cs:1178-1281`), run
/// right after the spider band and BEFORE `SpawnAnNPC`'s
/// `GetZombieSettings` `Next(7)` (`NPC.cs:1286`): the underground-desert
/// wall scan (`:1178-1201`), the remix flag overrides with their
/// `Next(2)`/`Next(2)`/`Next(3)`/`Next(2)` draws (`:1207-1255`) and the
/// dual-dungeon `Next(7)` switch (`:1256-1281`). The draws sit on the
/// spawn stream, so skipping them shifted the style roll and every later
/// pool draw. Returns the `spawnUndergroundDesert` latch (`:1191`/`:1199`);
/// its consumer arm (`NPC.cs:1689-1772`) is not ported yet (the zone
/// chain's underground-desert arm stays unmodelled).
/// The chosen-tile flags `SetSpawnFlagsForChosenTile` (`NPC.cs:1203-1255`)
/// leaves for `SpawnAnNPC`'s zone chain (plus the `spawnUndergroundDesert`
/// latch).
#[allow(dead_code)]
struct ChosenTileFlags {
    spawn_underground_desert: bool,
    surface: bool,
    /// A03-0027 / `NPC.cs:1144-1148`, `:1263`/`:1268`/`:1276`:
    /// `Spawner.underGround` after the dual-dungeon `Next(7)` switch.
    under_ground: bool,
    deeper_than_rock_layer: bool,
    is_ocean: bool,
    is_beach: bool,
    day_time: bool,
    raining: bool,
}

fn set_spawn_flags_chosen_tile_tail(
    ctx: &SpawnContext,
    x: i32,
    y_tile: i32,
    ground_y: i32,
    rng: &mut UnifiedRandom,
) -> ChosenTileFlags {
    let world = ctx.world;
    // `NPC.cs:329-337` — `tileType` is the `FindGroundTile` ground tile's
    // type (not the spawn row's own tile).
    let tile_kind = world.tile(x, ground_y).map(|t| t.kind).unwrap_or(0);
    let is_sand = matches!(tile_kind, 53 | 112 | 116 | 234);
    // `NPC.cs:1203-1206` — the base chosen-tile flags.
    let mut surface = (y_tile as f64) <= world.world_surface;
    let mut deeper = (y_tile as f64) >= world.rock_layer;
    // A03-0027 / `NPC.cs:1144-1148`: `underGround = spawnTileY <= rockLayer`,
    // and on remix `spawnTileY > rockLayer && spawnTileY <= maxTilesY - 190`.
    let mut under_ground = if world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) {
        (y_tile as f64) > world.rock_layer && y_tile <= world.height - 190
    } else {
        (y_tile as f64) <= world.rock_layer
    };
    let mut is_ocean = ((x < 250 || x > world.width - 250)
        && is_sand
        && (y_tile as f64) < world.rock_layer)
        || (tile_kind == 53
            && tr_core::scene::ocean_depths(
                world.world_surface,
                world.rock_layer,
                x,
                world.width,
                y_tile,
            ));
    let mut is_beach = (y_tile as f64) <= world.world_surface
        && (x < 380 || x > world.width - 380);
    let mut day_time = ctx.day_time;
    // A03-0003 / `NPC.cs:372`: `raining = Main.raining;` — the live latch
    // (`ctx.flags.raining`), not the stale save-time `World.raining` mirror.
    let mut raining = ctx.flags.raining;
    // `WallID.Sets.AllowsUndergroundDesertEnemiesToSpawn` (`WallID.cs:42`).
    let desert_wall =
        |wall: u16| matches!(wall, 187 | 220 | 222 | 221 | 216 | 217 | 219 | 218 | 223);
    // `pX/pY` = `(int)player.Center.X / 16` (`NPC.cs:368-369`).
    let px = (ctx.player_center.0 as i32) / 16;
    let py = (ctx.player_center.1 as i32) / 16;
    let mut spawn_underground_desert = false;
    // `:1178-1201` — the underground-desert scan. `Next(3) == 0` scans the
    // ±`Next(5,15)` box walls (x-bounds-guarded; a hit latches and the scan
    // draws nothing, so the early break is stream-identical); otherwise the
    // PLAYER tile wall.
    if (y_tile as f64) < world.rock_layer
        && y_tile > 200
        && !ctx.flags.zone_dungeon
        && !ctx.invaders
    {
        if rng.next_max(3) == 0 {
            let r = rng.next_range(5, 15);
            if x - r >= 0 && x + r < world.width {
                'scan: for m in (x - r)..(x + r) {
                    for n in (y_tile - r)..(y_tile + r) {
                        if world.tile(m, n).is_some_and(|t| desert_wall(t.wall)) {
                            spawn_underground_desert = true;
                            break 'scan;
                        }
                    }
                }
            }
        } else if world.tile(px, py).is_some_and(|t| desert_wall(t.wall)) {
            spawn_underground_desert = true;
        }
    }
    // `:1207-1255` — the remix flag block: the depth, weather/time, evil
    // ocean/beach and the numbered RNG overrides in exact C# order
    // (`Next(2)`, `Next(2)`, `Next(3)`, `Next(2)`).
    if world.seeds.contains(tr_core::seeds::SeedFlags::REMIX) {
        let max_x = world.width;
        let max_y = world.height;
        if (y_tile as f64) > world.world_surface && (y_tile as f64) < world.rock_layer {
            deeper = true;
        } else {
            deeper = false;
        }
        let flag2 = (y_tile as f64) < world.world_surface + 5.0;
        let flag3 = y_tile > max_y - 200;
        if flag2 | flag3 {
            raining = false;
        }
        if flag2 {
            day_time = false;
        }
        if ctx.flags.zone_evil || ctx.flags.zone_crimson {
            is_ocean = false;
            is_beach = false;
        }
        // `:1232-1242` — the x-edge arm, two independent `Next(2)` rolls:
        // `:1234` sets `isOcean`, `:1238` sets `isBeach`.
        if (x as f64) < (max_x as f64) * 0.43 || (x as f64) > (max_x as f64) * 0.57 {
            if (y_tile as f64) > world.rock_layer - 200.0 && y_tile < max_y - 200 {
                if rng.next_max(2) == 0 {
                    is_ocean = true; // `:1234`
                }
                if rng.next_max(2) == 0 {
                    is_beach = true; // `:1238`
                }
            }
        }
        // `:1243-1254` — `:1245`'s `Next(3)` and, on a non-zero, `:1248`'s
        // `Next(2)` (`dayTime = Next(2) == 0`); the `else if` arm draws
        // nothing.
        if (y_tile as f64) > world.rock_layer - 20.0 {
            if y_tile <= max_y - 190 && rng.next_max(3) != 0 {
                surface = true;
                day_time = rng.next_max(2) == 0; // `:1248`
            } else if (ctx.flags.blood_moon || (ctx.flags.eclipse && ctx.day_time))
                && (x as f64) > (max_x as f64) * 0.38 + 50.0
                && (x as f64) < (max_x as f64) * 0.62
            {
                surface = true;
            }
        }
    }
    // `:1256-1281` — the dual-dungeon `Next(7)` switch
    // (`dualDungeonsSpawnRules = Main.dualDungeonsSeed`, `:401`). The
    // `SetSpawnFlagsForChosenTile_ForDualDungeon` zone rescan (`:428-441`)
    // stays constants-off (the port has no dual-dungeon zone scan), but the
    // switch's flag outcomes + draw sit on the spawn stream here.
    if world.micro_seeds.contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS)
        && (y_tile as f64) > world.world_surface
        && y_tile < UNDERWORLD_LAYER(world.height)
    {
        match rng.next_max(7) {
            0 | 1 => {
                surface = true;
                under_ground = false;
                deeper = false;
            }
            2 => {
                surface = false;
                under_ground = true;
                deeper = false;
            }
            _ => {
                surface = false;
                under_ground = false;
                deeper = true;
            }
        }
    }
    ChosenTileFlags {
        spawn_underground_desert,
        surface,
        under_ground,
        deeper_than_rock_layer: deeper,
        is_ocean,
        is_beach,
        day_time,
        raining,
    }
}

/// A03-0094 / `NPC.cs:1053-1056`, `:412`, `:423`: `SetSpawnFlagsForChosenTile`'s
/// head `if (!skyMob && noGroundWorms) { noWorms = true; }`. `noGroundWorms` is
/// `player.afkCounter >= Player.AFKTimeNeededForNoWormSpawns` (300) and the
/// Shadow Candle clears it (`:423`).
fn chosen_tile_no_worms(
    sky_mob: bool,
    no_ground_worms: bool,
    zone_shadow_candle: bool,
    no_worms: bool,
) -> bool {
    no_worms || (!sky_mob && no_ground_worms && !zone_shadow_candle)
}

/// `Spawner.CheckToSpawnSpider` (`NPC.cs:5797-5808`): the NTB+FTW
/// (non-anniversary) underworld veto — at/below `UnderworldLayer` a
/// `Next(5) == 0` gate, above it (and on every other seed) unconditional
/// true. The draw rides the spawn stream exactly where the C# makes it.
fn check_to_spawn_spider(ctx: &SpawnContext, y_tile: i32, rng: &mut UnifiedRandom) -> bool {
    let seeds = ctx.world.seeds;
    let combo = seeds.contains(tr_core::seeds::SeedFlags::NOT_THE_BEES)
        && seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
        && !seeds.contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
    if combo && y_tile >= UNDERWORLD_LAYER(ctx.world.height) {
        return rng.next_max(5) == 0; // `:5803`
    }
    true
}

/// One `Spawner.TrySpawnAnNPC` attempt (NPC.cs:308-342). Returns the spawned
/// NPC, or `None` when any gate rejects the attempt.
/// One `NPC.SpawnNPC` call (`NPC.cs:80170-80176`): the `noSpawnCycle` latch
/// consumes the whole call (one suppressed attempt, then the flag clears) and
/// the `CanSpawnEnemiesNear` gates (`NPC.cs:349-360` — a dead player blocks
/// the attempt; the journey and Moon Lord gates have no sources yet) run
/// before the pipeline. `ctx` is `None` when there is no eligible player.
/// Returns the spawn (if any) and whether the latch consumed the call. The
/// caller owns the named `Main.SwapRandom("SpawnNPC")` stream state
/// (`Main.cs:17886`) and advances it once per call regardless of the outcome.
pub fn spawn_npc_call(
    ctx: Option<SpawnContext<'_>>,
    rng: &mut UnifiedRandom,
    no_cycle: bool,
) -> (Option<Npc>, bool) {
    let mut extras = Vec::new();
    spawn_npc_call_extras(ctx, rng, no_cycle, &mut extras)
}

/// [`spawn_npc_call`] that also collects the C# multi-spawn extras a selecting
/// arm emits before its returned NPC (the `SpawnLavaBaitCritters` night
/// Lavafly extras, `NPC.cs:5857-5884`): every `SpawnNPC` call that is not the
/// arm's `return` lands in `extras`, in C# spawn order, ahead of the primary.
pub fn spawn_npc_call_extras(
    ctx: Option<SpawnContext<'_>>,
    rng: &mut UnifiedRandom,
    no_cycle: bool,
    extras: &mut Vec<Npc>,
) -> (Option<Npc>, bool) {
    if no_cycle {
        return (None, true);
    }
    match ctx {
        Some(ctx) => (try_spawn_an_npc_extras(&ctx, rng, extras).0, false),
        None => (None, false),
    }
}

/// `NPC.SpawnAllowed_Merchant` (`NPC.cs:7175-7219`): the players'
/// inventories' copper total reaches 5000 (50 silver — the copper x1, the
/// silver x100, the gold x10000, the platinum x1000000). The port reads the
/// local player's inventory (id, stack) pairs.
pub fn spawn_allowed_merchant(inventory: &[(u16, u32)]) -> bool {
    let mut total = 0u64;
    for &(id, stack) in inventory {
        match id {
            71 => total += stack as u64,
            72 => total += stack as u64 * 100,
            73 => total += stack as u64 * 10000,
            74 => total += stack as u64 * 1000000,
            _ => {}
        }
        if total >= 5000 {
            return true;
        }
    }
    false
}

/// The Dryad's arrival gate: the vanilla sets `townNPCCanSpawn[20]` on
/// `(infectedSeed || NPC.downedBoss1 || NPC.downedBoss2 || NPC.downedBoss3)`
/// (`Main.cs:67657-67660`; the priority ladder repeats the three downed
/// flags at `:67831-67834`). The port's boss-downed tracking is
/// constants-off, so the flags pass in and the town pass feeds them until
/// the boss work lands.
pub fn spawn_allowed_dryad(
    infected_seed: bool,
    downed_boss1: bool,
    downed_boss2: bool,
    downed_boss3: bool,
) -> bool {
    infected_seed || downed_boss1 || downed_boss2 || downed_boss3
}

/// `NPC.SpawnAllowed_Nurse` (`NPC.cs:7158-7171`): any player's
/// `statLifeMax / 20 > 5` — the life maximum grew past the base 100 (the
/// first Life Crystal).
pub fn spawn_allowed_nurse(life_max: i32) -> bool {
    life_max / 20 > 5
}

/// `NPC.SpawnAllowed_ArmsDealer` (`NPC.cs:7092-7116`): any inventory item
/// whose `ammo == Bullet(97)` or `useAmmo == Bullet` — the itemdata's
/// `ammo`/`use_ammo` rows answer.
pub fn spawn_allowed_arms_dealer(inventory_ids: &[u16]) -> bool {
    inventory_ids.iter().any(|id| {
        crate::itemdata::ITEMS
            .get(*id as usize)
            .is_some_and(|d| d.ammo == 97 || d.use_ammo == 97)
    })
}

/// `NPC.SpawnAllowed_Demolitionist` (`NPC.cs:7067-7091`): any inventory
/// item in `ItemID.Sets.ItemsThatCountAsBombsForDemolitionistToSpawn`
/// (`ItemID.cs:343`, 21 rows). The pre-fix set had six hand-picked ids,
/// three of which (157 Explosives, 2897 Sticky Dynamite, 2350 Bomb Fish)
/// are NOT in the vanilla set and Dynamite (167) was missing.
pub fn spawn_allowed_demolitionist(inventory_ids: &[u16]) -> bool {
    const BOMBS: [u16; 21] = [
        168, 2586, 3116, 166, 235, 3115, 167, 2896, 3547, 3196, 4423, 1130, 1168, 4824, 4825,
        4826, 4827, 4908, 4909, 5594, 5595,
    ];
    inventory_ids.iter().any(|id| BOMBS.contains(id))
}

/// The Painter's arrival: the vanilla `CheckForNPCsToSpawn`'s town-count
/// rule — `num40 >= 8 && num19 < 1` (`Main.cs:67721-67724`; the ladder arm
/// `:67875-67878` repeats it), where `num40` counts every active `townNPC`
/// (`Main.cs:67450`/`:67608`) and `num19` counts the Painter (227). The
/// pre-fix threshold was 2 (a misread wiki count).
pub fn spawn_allowed_painter(town_count_excluding: usize) -> bool {
    town_count_excluding >= 8
}

/// The Witch Doctor's arrival gate: the vanilla rides `NPC.downedQueenBee`
/// — the port's boss-downed tracking is constants-off (the boss work).
pub fn spawn_allowed_witch_doctor(downed_queen_bee: bool) -> bool {
    downed_queen_bee
}

/// The Clothier's arrival gate: the vanilla rides `NPC.downedSkeletron` —
/// the port's boss-downed tracking is constants-off.
pub fn spawn_allowed_clothier(downed_skeletron: bool) -> bool {
    downed_skeletron
}

/// The world-spawn town-NPC pick — the `AddPasses` town pass's else-if
/// ladder (`WorldGen.cs:19985-20060`), in the C#'s precedence order:
/// `SecretSeed.worldIsInfected` → the Dryad (20, `:19985-19997`),
/// `Main.vampireSeed` → the Zoologist (633, `:19998-20005`), `remixWorldGen`
/// → the Tax Collector (441, `:20006-20014`), `drunk && dontStarve` → the
/// Mechanic (124, `:20015-20023`), `notTheBees && !dontStarve` → the Angler
/// (17, `:20024-20032`), `getGoodWorldGen` → the Demolitionist (38,
/// `:20033-20041`), `drunk` → the Party Girl (208, `:20042-20050`), else
/// the Guide (22, `:20051-20060`). `Main.vampireSeed` is
/// `InitializeSecretSeeds`'s write for the micro seed (`WorldGen.cs:555-558`);
/// the port's worldgen mirror of this ladder is
/// `tr_core::worldgen::starter_npcs::pass_starter_npcs`.
pub fn town_npc_at_spawn(
    seeds: tr_core::seeds::SeedFlags,
    micro_seeds: tr_core::seeds::MicroSeedFlags,
) -> u16 {
    use tr_core::seeds::SeedFlags;
    if micro_seeds.contains(tr_core::seeds::MicroSeedFlags::WORLD_IS_INFECTED) {
        20 // the Dryad (`WorldGen.cs:19985-19997`)
    } else if micro_seeds.contains(tr_core::seeds::MicroSeedFlags::VAMPIRISM) {
        633 // the Zoologist (`WorldGen.cs:19998-20005`)
    } else if seeds.contains(SeedFlags::REMIX) {
        441 // the Tax Collector (`WorldGen.cs:20006-20014`)
    } else if seeds.contains(SeedFlags::DRUNK) && seeds.contains(SeedFlags::DONT_STARVE) {
        124 // the Mechanic (`WorldGen.cs:20015-20023`)
    } else if seeds.contains(SeedFlags::NOT_THE_BEES) && !seeds.contains(SeedFlags::DONT_STARVE) {
        17 // the Angler (`WorldGen.cs:20024-20032`)
    } else if seeds.contains(SeedFlags::FOR_THE_WORTHY) {
        38 // the Demolitionist (`WorldGen.cs:20033-20041`)
    } else if seeds.contains(SeedFlags::DRUNK) {
        208 // the Party Girl (`WorldGen.cs:20042-20050`)
    } else {
        22 // the Guide (`WorldGen.cs:20051-20060`)
    }
}

/// The `SpawnOnPlayer` scan budget (`NPC.cs:81545-81551`): 500×50 for the
/// generic arm, narrowed to 200×30 when `npcType == 316` (Ghost) or
/// `npcType == 82` (Wraith). I7-7: the port hardcoded 500×50 for every
/// kind, over-spending the `Main.rand` stream at the altar-smash wraith
/// site (`world_sim/editing.rs`, `SpawnOnPlayer(plr, 82)`).
pub fn spawn_on_player_attempts(npc_type: i32) -> (i32, i32) {
    if matches!(npc_type, 82 | 316) {
        (200, 30) // `NPC.cs:81549-81550`.
    } else {
        (500, 50) // `NPC.cs:81545-81546`.
    }
}

/// `NPC.SpawnOnPlayer`'s generic ground scan (`NPC.cs:81542-81612`) — the
/// default arm the Plantera bulb's `SpawnOnPlayer(plr, 262)` rides (the
/// per-type arms 245/370/398/… are their own ports: the Golem altar's
/// `doors.rs::spawn_golem_on_altar`, the Duke's bobber scan). The budget is
/// [`spawn_on_player_attempts`] (500×50, or 200×30 for 82/316): a random
/// tile in the spawn area, refused when `nactive && tileSolid` or
/// `wallHouse && m < num12 - 1` (I8-14: `Main.wallHouse`, the
/// `edit::wall_house` table) or the type-50 King Slime arm
/// `npcType == 50 && m < num14 && Main.tile[num16, num16].wall > 0`
/// (`:81566`, keeping the vanilla `[num16, num16]` index quirk); descend to
/// the first `nactive && tileSolid` cell; a found King Slime candidate in the
/// first `num12 - 100` rounds must pass the two 20-tile `Collision.CanHit`
/// probes (`:81581-81591`: the column above the tile, then the player
/// centre), clearing `flag` and continuing the inner loop on failure; the
/// LAST attempt (`flag2`) bypasses the safe-area + spawn-space gates, every
/// other attempt needs `!safeArea.Contains` + `HasTileSpawnSpace` +
/// `CheckNotSpawningOnScreen`. Returns the chosen ground tile — the caller
/// runs `SpawnBoss(num10 * 16 + 8, num11 * 16, …)` (`:81608-81610`).
///
/// I7-13: the C# declares `flag`/`num10`/`num11` OUTSIDE the `m` loop
/// (`:81542-81544`), so a candidate that fails the on-screen test survives
/// into the next `m`; the inner loop's `if (flag) break` (`:81596-81599`)
/// makes the held candidate short-circuit later attempts, and the final
/// `flag2` attempt accepts it even when its own scan finds nothing. The
/// port used to reset `found` per `m` and re-roll all 50 pairs.
///
/// Deviation (the `try_spawn_an_npc` precedent): the `nactive`
/// actuated-bit refinement follows the port's spawner convention (`active()`
/// — the actuated-spawn edge is unmodelled). The skyblock midair arm
/// (`WorldGen.Skyblock.lowTiles`, `NPC.cs:81557-81561`, `:81572`) is live
/// through `World.skyblock_low_tiles` and the
/// `NPCID.Sets.SpawnOnPlayerCanSpawnInMidairOnSkyblock` table
/// (`NPCID.cs:4438`: 4/266/222/125/126/127/262/551).
pub fn spawn_on_player_tile(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    npc_type: i32,
) -> Option<(i32, i32)> {
    let (spawn_area, safe_area) = get_spawn_area(ctx);
    let (num12, num13) = spawn_on_player_attempts(npc_type);
    // `num14 = num12 / 2` (`:81552`) gates the skyblock midair arm.
    let num14 = num12 / 2;
    // `NPCID.Sets.SpawnOnPlayerCanSpawnInMidairOnSkyblock` (`NPCID.cs:4438`).
    let can_spawn_midair = matches!(npc_type, 4 | 266 | 222 | 125 | 126 | 127 | 262 | 551);
    let solid = |x: i32, y: i32| {
        ctx.world
            .tile(x, y)
            .is_some_and(|t| t.active() && !t.inactive() && tr_core::tiledata::TILE_SOLID.has(t.kind))
    };
    let mut found: Option<(i32, i32)> = None;
    for m in 0..num12 {
        let flag2 = m == num12 - 1; // `:81556`.
        // `:81557-81561` — the low-tile midair arm: after half the scan
        // budget, a listed boss may land on an open air tile.
        let flag3 = m >= num14
            && ctx.world.skyblock_low_tiles
            && npc_type >= 0
            && can_spawn_midair;
        for _ in 0..num13 {
            let num15 = rng.next_range(spawn_area.left, spawn_area.right); // `:81564`.
            let num16 = rng.next_range(spawn_area.top, spawn_area.bottom); // `:81565`.
            // `:81566` — the solid / house-wall / type-50 wall refusal. The
            // house-wall arm refuses every non-final round (I8-14:
            // `Main.wallHouse`, the `edit::wall_house` table); the type-50
            // (King Slime) arm keeps the vanilla `Main.tile[num16, num16]`
            // index quirk and refuses the first half of the budget when that
            // cell's wall is nonzero.
            let house_wall = ctx
                .world
                .tile(num15, num16)
                .is_some_and(|t| tr_core::edit::wall_house(t.wall));
            let type50_wall = npc_type == 50
                && m < num14
                && ctx.world.tile(num16, num16).is_some_and(|t| t.wall > 0);
            if solid(num15, num16) || (house_wall && !flag2) || type50_wall {
                continue;
            }
            // `:81570-81580` — descend to the first solid cell (or the
            // candidate cell itself when the low-tile midair arm is armed).
            // When the descend finds nothing, the C# leaves
            // `flag`/`num10`/`num11` untouched: a candidate held from an
            // earlier `m` stays (`:81575` updates only inside the `if`).
            for num17 in num16..spawn_area.bottom {
                if (flag3 || solid(num15, num17))
                    && (flag2 || !safe_area.contains(num15, num16))
                {
                    found = Some((num15, num17));
                    break;
                }
            }
            // `:81581-81591` — the type-50 (King Slime) clearance probe: a
            // held candidate in the first `num12 - 100` rounds must pass both
            // `Collision.CanHit` probes (`num18 = 20`: the 20-tile column
            // above the tile, then the player centre); on failure the C#
            // clears `flag` and continues the inner loop.
            if let Some((x, y)) = found {
                if npc_type == 50 && m < num12 - 100 {
                    let num18 = 20;
                    let hit_column = crate::projectile::can_hit(
                        ctx.world,
                        x as f32 * 16.0,
                        (y - 1) as f32 * 16.0,
                        16.0,
                        16.0,
                        x as f32 * 16.0,
                        (y - 1 - num18) as f32 * 16.0,
                        16.0,
                        16.0,
                    );
                    let hit_player = crate::projectile::can_hit(
                        ctx.world,
                        x as f32 * 16.0,
                        (y - 1 - num18) as f32 * 16.0,
                        16.0,
                        16.0,
                        ctx.player_center.0,
                        ctx.player_center.1,
                        0.0,
                        0.0,
                    );
                    if !hit_column || !hit_player {
                        found = None;
                        continue;
                    }
                }
            }
            // `:81592-81595` — the non-final attempts need the spawn space
            // for the held candidate (stale or fresh).
            if let Some((x, y)) = found {
                if !flag2 && !has_tile_spawn_space(ctx.world, x, y) {
                    found = None;
                }
            }
            // `:81596-81599` — `if (flag) break` exits on a held candidate.
            if found.is_some() {
                break;
            }
        }
        // `:81601-81604` — `(!flag || flag2 || CheckNotSpawningOnScreen) &&
        // flag`: the final attempt spawns anywhere, the others must lie
        // off-screen. A rejected on-screen candidate is NOT cleared: the C#
        // carries it into the next `m` (I7-13).
        if let Some((x, y)) = found {
            if flag2 || check_not_spawning_on_screen(ctx, &safe_area, x, y) {
                return Some((x, y));
            }
        }
    }
    None
}

/// `NPC.SpawnBoss`'s announcement switch (`NPC.cs:81676-81692`). Returns the
/// `(text, colour)` to broadcast, or `None` for the silent list. Type 125
/// (Retinazer) uses `Lang.misc[48]`; 50/82/126/316/398/551/662 broadcast
/// nothing; every other type gets `Announcement.HasAwoken` over
/// `GetTypeNetName()` in `ChatColors.BossOrEvent`.
pub fn boss_awoken_text(npc_type: i32) -> Option<(String, [u8; 3])> {
    match npc_type {
        125 => Some((
            crate::lang::misc(48),
            crate::chat::COLOR_BOSS_OR_EVENT,
        )),
        50 | 82 | 126 | 316 | 398 | 551 | 662 => None,
        _ => Some((
            crate::lang::text_args("Announcement.HasAwoken", &[crate::lang::npc_name(npc_type)]),
            crate::chat::COLOR_BOSS_OR_EVENT,
        )),
    }
}

/// `NPC.SpawnBoss`'s post-spawn stamp (`NPC.cs:81640-81693`) for the port's
/// single-player roster: `NewNPC` seeds `timeLeft = activeTime * 1.25` = 937
/// (`NPC.cs:81751`, `activeTime = 750` `:6195`), `SpawnBoss` multiplies it
/// ×20 (`:81665`) → 18740, then the announcement mirrors both C# sites: the
/// `NewNPC` type-50 arm (`:81766-81769`) and the [`boss_awoken_text`]
/// switch (`:81676-81692`, where 50 is silent). The caller places the NPC
/// by `Bottom = (X, Y)` (`NewNPC` `:81749`) and pushes it.
pub fn stamp_boss_spawn(n: &mut Npc, chat: &mut crate::chat::ChatMonitor, npc_type: i32) {
    n.despawn_timer = 937 * 20; // `NPC.cs:81751` × `:81665`.
    // `NPC.NewNPC`'s type-50 arm (`:81766-81769`) announces the King BEFORE
    // the `SpawnBoss` switch, which is why the switch lists 50 as silent
    // (`:81684`). Together they produce exactly one localized line.
    if npc_type == 50 {
        let text =
            crate::lang::text_args("Announcement.HasAwoken", &[crate::lang::npc_name(npc_type)]);
        crate::chat::broadcast_death_text(chat, &text, crate::chat::COLOR_BOSS_OR_EVENT);
    }
    if let Some((text, color)) = boss_awoken_text(npc_type) {
        crate::chat::broadcast_death_text(chat, &text, color);
    }
}

pub fn try_spawn_an_npc(ctx: &SpawnContext, rng: &mut UnifiedRandom) -> Option<Npc> {
    let mut extras = Vec::new();
    try_spawn_an_npc_extras(ctx, rng, &mut extras).0
}

/// [`try_spawn_an_npc`] that collects the C# multi-spawn extras (see
/// [`spawn_npc_call_extras`]) into `extras` and returns `(spawn, passed)`:
/// A03-0028 / `NPC.cs:337-342` — `TrySpawnAnNPC` returns `true` once the gates
/// reach `SpawnAnNPC`, even when the chosen arm emits no NPC (`spawn` is
/// `None`); `Spawner.SpawnNPC` breaks its player-slot loop on that bool
/// (`NPC.cs:301-304`). `false` = one of the gates refused the attempt.
pub fn try_spawn_an_npc_extras(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    extras: &mut Vec<Npc>,
) -> (Option<Npc>, bool) {
    let (spawn_area, safe_area) = get_spawn_area(ctx);

    // `GetSpawnRate` + the two hard gates in `TrySpawnAnNPC`.
    let rate = get_spawn_rate(ctx, rng);
    let (no_worms, spawn_friendly) = (rate.no_worms, rate.spawn_friendly);
    if ctx.nearby_active_npcs >= rate.max_spawns as f32 {
        return (None, false);
    }
    if rng.next_max(rate.spawn_rate) != 0 {
        return (None, false);
    }

    // `FindSpawnTile` (NPC.cs:969-1010): 50 random candidates. The per-
    // attempt `skyMob` latch (`SetSpawnFlags`' reset, `NPC.cs:372`) rides
    // the loop — the skyMob candidates skip the ground descent (the spawn
    // tile stays the random air tile).
    let mut sky_mob = false;
    for _ in 0..50 {
        let num = rng.next_max(spawn_area.right - spawn_area.left) + spawn_area.left;
        let mut j = rng.next_max(spawn_area.bottom - spawn_area.top) + spawn_area.top;
        if !ctx.world.in_bounds(num, j) {
            continue;
        }
        // Skip solid ground and (indoor) house walls (`NPC.cs:976`: the
        // `nactive && tileSolid` cell OR a `Main.wallHouse` wall — I8-14 now
        // refuses player-built house cells, so enemies cannot spawn indoors).
        // A03-0020 / `NPC.cs:977`: the house-wall half is gated on
        // `!ignoreSafeWalls` (set by a live Celestial Pillar zone, `:405-409`).
        let solid = ctx
            .world
            .tile(num, j)
            .is_some_and(|t| t.active() && !t.inactive() && tr_core::tiledata::TILE_SOLID.has(t.kind));
        let house_wall = ctx
            .world
            .tile(num, j)
            .is_some_and(|t| tr_core::edit::wall_house(t.wall));
        if solid || (!ctx.flags.ignore_safe_walls && house_wall) {
            continue;
        }
        // The skyMob detection (`:981-987`): the deep-sky band
        // (`j < worldSurface*0.35`, the 45%/55% middle cut or hardmode),
        // else the 0.45-band's hardmode Next(10) roll — both behind
        // `!invaders && !spawnFriendly` (`:980/:984`, the town block's
        // carry-out); the roll consumes only where the vanilla's
        // short-circuit reaches it.
        if !ctx.invaders
            && (j as f64) < ctx.world.world_surface * 0.3499999940395355
            && !spawn_friendly
            && ((num as f64) < ctx.world.width as f64 * 0.45
                || (num as f64) > ctx.world.width as f64 * 0.55
                || ctx.flags.hard_mode)
        {
            sky_mob = true;
        } else if !ctx.invaders
            && (j as f64) < ctx.world.world_surface * 0.44999998807907104
            && !spawn_friendly
            && ctx.flags.hard_mode
            && rng.next_max(10) == 0
        {
            sky_mob = true;
        } else {
            // Descend to the first solid tile (NPC.cs:990-996).
            while j < ctx.world.height
                && j < spawn_area.bottom
                && !ctx
                    .world
                    .tile(num, j)
                    .is_some_and(|t| t.active() && !t.inactive() && tr_core::tiledata::TILE_SOLID.has(t.kind))
            {
                j += 1;
            }
            if j >= spawn_area.bottom {
                continue;
            }
        }
        if safe_area.contains(num, j) {
            continue;
        }
        if !has_tile_spawn_space(ctx.world, num, j) {
            continue;
        }
        // `CheckNotSpawningOnScreen` (`NPC.cs:324-327`): `TrySpawnAnNPC`
        // calls it ONCE on the chosen tile and ABORTS the whole attempt
        // (`return false`), it is not a per-candidate filter. The pre-fix
        // `continue` drew another candidate instead (higher spawn rate +
        // shifted stream in the on-screen band).
        if !check_not_spawning_on_screen(ctx, &safe_area, num, j) {
            return (None, false);
        }
        // `PostCheckChosenSpawnTile` (`NPC.cs:331-334`) is the same abort
        // shape as the on-screen check directly above: `TrySpawnAnNPC`
        // `return false` on a refusal, it does NOT draw another candidate.
        // The pre-fix `continue` kept the 50-candidate loop alive (higher
        // spawn rate + a shifted stream on the refused band).
        let ground_y = find_ground_tile(ctx.world, num, j);
        if !post_check_chosen_spawn_tile(ctx, num, j, ground_y, rng) {
            return (None, false);
        }
        // `SpawnAnNPC` default selection for the implemented kinds. `y`
        // converts to pixels at the boundary (`spawn_npc_at`'s `y` is
        // pixels — the `Main.worldSurface` comparisons run on the tile
        // coordinate through `y / 16`). A03-0028 / `NPC.cs:337-342`: the
        // gates passed -> `TrySpawnAnNPC` returns true whether or not the arm
        // emitted an NPC.
        return (
            spawn_npc_at_extras(ctx, rng, num, j * 16, sky_mob, no_worms, spawn_friendly, extras),
            true,
        );
    }
    (None, false)
}

/// `NPC.SpawnAnNPC`'s terminal `this.SpawnNPC(x, y, type)` (`NPC.cs:1282`,
/// the `:5255` wrapper): every successful selection arm returns a `NewNPC`
/// product, which leaves with `timeLeft = (int)(activeTime * 1.25)` = 937
/// (`NPC.cs:81751`, `activeTime = 750` `:6195`). Stamping here — at the
/// natural spawner's return — matches `NewNPC` and keeps the C# order.
///
/// The `NewNPC` For-the-Worthy block (`NPC.cs:81731-81741`) also rides this
/// point: on a `Main.getGoodWorld` world every `NewNPC` draws
/// `Main.rand.Next(3)` and, when it is nonzero, remaps Type 46 (Bunny) →
/// 614 (ExplosiveBunny) and 62 (Demon) → 66 (VoodooDemon) before
/// `SetDefaults`. The draw rides the spawner stream after the selection
/// ladder (the C# order), and the remap re-creates the NPC from the swapped
/// kind at the same bottom-centre anchor (`NewNPC`'s `Bottom = (X, Y)`).
///
/// Bosses (`SpawnBoss`, `NPC.cs:81640-81693`) and the AI's internal parts
/// never reach this path: the boss caller multiplies the window by 20 via
/// `stamp_boss_spawn`, and internal parts keep the raw `Npc::new` `-1`
/// sentinel (`DoesntDespawnToInactivity`, `:77788-77892`). I5-7.
fn spawn_npc_at(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    sky_mob: bool,
    no_worms: bool,
    spawn_friendly: bool,
) -> Option<Npc> {
    let mut extras = Vec::new();
    spawn_npc_at_extras(ctx, rng, x, y, sky_mob, no_worms, spawn_friendly, &mut extras)
}

/// `NPC.NewNPC`'s For-the-Worthy block (`NPC.cs:81731-81741`):
/// `if (Main.getGoodWorld && Main.rand.Next(3) != 0) { if (Type == 46)
/// Type = 614; if (Type == 62) Type = 66; }` — the draw runs for every
/// NewNPC on a getGoodWorld world, even when the kind is not remapped.
/// A03-0004: every `SpawnNPC` call (primary AND each extra) runs this at its
/// own spawn, in C# call order.
fn new_npc_for_the_worthy(ctx: &SpawnContext, rng: &mut UnifiedRandom, n: Npc) -> Npc {
    if ctx
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
        && rng.next_max(3) != 0
    {
        let target = match n.kind {
            NpcKind::Bunny => Some(NpcKind::ExplosiveBunny),
            NpcKind::Demon => Some(NpcKind::VoodooDemon),
            _ => None,
        };
        if let Some(kind) = target {
            let (ow, oh) = n.kind.size();
            let (nw, nh) = kind.size();
            let bottom_x = n.x + ow * 0.5;
            let bottom_y = n.y + oh;
            return Npc::new(
                kind,
                bottom_x - nw * 0.5,
                bottom_y - nh,
                n.facing,
                0.0,
            );
        }
    }
    n
}

/// `SpawnNPC(x, y, net_id)` for a multi-spawn arm's PRIMARY (A03-0004): the
/// `NewNPC` For-the-Worthy draw/remap (`NPC.cs:81731-81741`) runs at the
/// primary spawn, BEFORE the arm's extras gate draws (`NPC.cs:2217-2224`
/// cattail, `:2428-2444` firefly, `:2483-2491` stinkbug, `:2498-2511`
/// butterfly, `:2518-2539` ladybug) — the C# primary `SpawnNPC` is called
/// first. `*primary_ftw_done` tells [`spawn_npc_at_extras`] the post-map must
/// not draw a second time.
fn spawn_primary_with_ftw(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y_tile: i32,
    net_id: i32,
    primary_ftw_done: &mut bool,
) -> Option<Npc> {
    let n = spawn_net_id(ctx, x, y_tile, net_id)?;
    let n = new_npc_for_the_worthy(ctx, rng, n);
    *primary_ftw_done = true;
    Some(n)
}

fn push_extra_new_npc(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    extras: &mut Vec<Npc>,
    extra: Option<Npc>,
) {
    if let Some(extra) = extra {
        if ctx
            .world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
        {
            let _ = rng.next_max(3);
        }
        extras.push(extra);
    }
}

/// `NPC.cs:4227-4236`: day Stinkbug (669) primary + two `Next(4)` extra gates.
fn spawn_stinkbug_arm(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    spawn_ty: i32,
    extras: &mut Vec<Npc>,
    primary_ftw_done: &mut bool,
) -> Option<Npc> {
    let primary = spawn_primary_with_ftw(ctx, rng, x, spawn_ty, 669, primary_ftw_done);
    for dx in [-1, 1] {
        if rng.next_max(4) == 0 {
            let extra = spawn_net_id(ctx, x + dx, spawn_ty, 669);
            push_extra_new_npc(ctx, rng, extras, extra);
        }
    }
    primary
}

/// `NPC.cs:4238-4255`: day butterfly (444/356) primary + two `Next(4)` 356
/// extra gates.
fn spawn_butterfly_arm(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    spawn_ty: i32,
    extras: &mut Vec<Npc>,
    primary_ftw_done: &mut bool,
) -> Option<Npc> {
    let first = if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
        444 // GoldButterfly
    } else {
        356 // Butterfly
    };
    let primary = spawn_primary_with_ftw(ctx, rng, x, spawn_ty, first, primary_ftw_done);
    for dx in [-1, 1] {
        if rng.next_max(4) == 0 {
            let extra = spawn_net_id(ctx, x + dx, spawn_ty, 356);
            push_extra_new_npc(ctx, rng, extras, extra);
        }
    }
    primary
}

/// `NPC.cs:4257-4282`: windy-day ladybug (605/604) primary + four flavour
/// extra gates (all 604 at the spawn tile).
fn spawn_ladybug_arm(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    spawn_ty: i32,
    extras: &mut Vec<Npc>,
    primary_ftw_done: &mut bool,
) -> Option<Npc> {
    let first = if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
        605 // GoldLadyBug
    } else {
        604 // LadyBug
    };
    let primary = spawn_primary_with_ftw(ctx, rng, x, spawn_ty, first, primary_ftw_done);
    if rng.next_max(3) != 0 {
        let extra = spawn_net_id(ctx, x, spawn_ty, 604);
        push_extra_new_npc(ctx, rng, extras, extra);
    }
    if rng.next_max(2) == 0 {
        let extra = spawn_net_id(ctx, x, spawn_ty, 604);
        push_extra_new_npc(ctx, rng, extras, extra);
    }
    if rng.next_max(3) == 0 {
        let extra = spawn_net_id(ctx, x, spawn_ty, 604);
        push_extra_new_npc(ctx, rng, extras, extra);
    }
    if rng.next_max(4) == 0 {
        let extra = spawn_net_id(ctx, x, spawn_ty, 604);
        push_extra_new_npc(ctx, rng, extras, extra);
    }
    primary
}

/// `NPC.cs:4318-4333`: the day cattail dragonfly primary (601 or
/// `RollDragonflyType`) + two `Next(3)` extra gates at cattail ± 1.
fn spawn_cattail_dragonfly_arm(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    cattail_x: i32,
    cattail_y: i32,
    tile_kind: u16,
    extras: &mut Vec<Npc>,
    primary_ftw_done: &mut bool,
) -> Option<Npc> {
    let first = if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
        NpcKind::GoldDragonfly // 601
    } else {
        roll_dragonfly_type(rng, tile_kind)
    };
    let primary = Npc::spawn_caster(ctx.world, cattail_x, cattail_y, first)
        .map(|n| new_npc_for_the_worthy(ctx, rng, n));
    *primary_ftw_done = primary.is_some();
    if rng.next_max(3) == 0 {
        let kind = roll_dragonfly_type(rng, tile_kind);
        let extra = Npc::spawn_caster(ctx.world, cattail_x - 1, cattail_y, kind);
        push_extra_new_npc(ctx, rng, extras, extra);
    }
    if rng.next_max(3) == 0 {
        let kind = roll_dragonfly_type(rng, tile_kind);
        let extra = Npc::spawn_caster(ctx.world, cattail_x + 1, cattail_y, kind);
        push_extra_new_npc(ctx, rng, extras, extra);
    }
    primary
}

/// `NPC.cs:4527-4544`: night firefly/lightning-bug (355/358) primary + four
/// `Next(fireFlyMultiple)` extra gates at ±16 px (primary's FTW draw first).
fn spawn_night_firefly_arm(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    ty: i32,
    net_id: i32,
    extras: &mut Vec<Npc>,
    primary_ftw_done: &mut bool,
) -> Option<Npc> {
    let primary = spawn_primary_with_ftw(ctx, rng, x, ty, net_id, primary_ftw_done);
    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        if rng.next_max(ctx.world.firefly_multiple) == 0 {
            let extra = spawn_net_id(ctx, x + dx, ty + dy, net_id);
            push_extra_new_npc(ctx, rng, extras, extra);
        }
    }
    primary
}

fn spawn_npc_at_extras(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    sky_mob: bool,
    no_worms: bool,
    spawn_friendly: bool,
    extras: &mut Vec<Npc>,
) -> Option<Npc> {
    // A03-0004: the multi-spawn arms that run the primary's `NewNPC`
    // For-the-Worthy roll at the primary spawn (ahead of the extras' gate
    // draws) set this latch so the post-map skips a second draw.
    let mut primary_ftw_done = false;
    let extras_before = extras.len();
    let primary = spawn_npc_at_raw(
        ctx,
        rng,
        x,
        y,
        sky_mob,
        no_worms,
        spawn_friendly,
        extras,
        &mut primary_ftw_done,
    );
    // A03-0034 / `NPC.cs:81751`: each extra is its own `SpawnNPC` ->
    // `NewNPC`, so it leaves with `timeLeft = (int)(activeTime * 1.25)` = 937
    // (`Npc::NEW_NPC_TIME_LEFT`); stamp every extra this attempt pushed.
    for extra in &mut extras[extras_before..] {
        extra.stamp_new_npc_window();
    }
    primary.map(|mut n| {
        if !primary_ftw_done {
            n = new_npc_for_the_worthy(ctx, rng, n);
        }
        n.stamp_new_npc_window();
        // A03-0029 / `NPC.cs:1634`: `SpawnNPC(...624).timeLeft *= 10` is only
        // the wall-244 living-tree critter arm's gnome (`:1593-1664`); the
        // living-tree (`:3634`) and underground (`:3638`) gnome arms keep the
        // stock 937. With `wallType == 244 && !remix` that arm is terminal and
        // sits ahead of both, so a returned Gnome came from it.
        if n.kind == NpcKind::Gnome
            && get_spawn_wall_type(ctx.world, x, y / 16) == 244
            && !ctx
                .world
                .seeds
                .contains(tr_core::seeds::SeedFlags::REMIX)
        {
            n.despawn_timer *= 10;
        }
        // A03-0036 / `NPC.cs:4379`, `:81665`: the natural King Slime arm's
        // `SpawnOnPlayer(target, 50)` runs `SpawnBoss`, which multiplies the
        // `NewNPC` 937 window by 20 (18740). The target slot, targetSetFrame
        // and the `NewNPC` type-50 `Announcement.HasAwoken` broadcast
        // (`:81760`, `:81766-81769`) are stamped by the spawn caller
        // (`world_sim/npcs.rs` via `stamp_boss_spawn`).
        if n.kind == NpcKind::KingSlime {
            n.despawn_timer *= 20;
        }
        n
    })
}

/// `NPC.SpawnAnNPC`'s wall-244 living-tree critter ladder (`NPC.cs:1593-1664`).
/// `Some(...)` = the arm was taken (terminal); `None` = the gate missed.
fn spawn_wall244_critter(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    wall_type: u16,
    water_tile: bool,
) -> Option<Option<Npc>> {
    let remix = ctx.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    if wall_type != 244 || remix {
        return None;
    }
    let y_tile = y / 16;
    let critter = |kind: NpcKind| Npc::spawn_caster(ctx.world, x, y_tile, kind);
    let gold = 400; // `goldCritterChance` (`NPC.cs:6061`)
    if water_tile {
        return Some(if tr_core::loot::roll_luck(rng, ctx.luck, gold) == 0 {
            critter(NpcKind::GoldGoldfish)
        } else {
            critter(NpcKind::Goldfish)
        });
    }
    if (y_tile as f64) > ctx.world.world_surface {
        let out = if rng.next_max(3) == 0 {
            if tr_core::loot::roll_luck(rng, ctx.luck, gold) == 0 {
                critter(NpcKind::GoldMouse)
            } else {
                critter(NpcKind::Mouse)
            }
        } else if rng.next_max(2) == 0 {
            critter(NpcKind::Snail)
        } else if tr_core::loot::roll_luck(rng, ctx.luck, gold) == 0 {
            critter(NpcKind::GoldWorm)
        } else if rng.next_max(3) != 0 {
            critter(NpcKind::Worm)
        } else {
            None
        };
        return Some(out);
    }
    // `GetGnomeChance` (`NPC.cs:5388-5411`).
    let mut gnome_chance = 10;
    if ctx.world.skyblock_low_tiles {
        if remix {
            gnome_chance = 20;
        } else {
            gnome_chance *= 20;
            if ctx.moon_npc_counts.contains(&NpcKind::Gnome.cs_id()) {
                gnome_chance *= 20;
            }
        }
    }
    if remix {
        gnome_chance /= 2;
    }
    let out = if tr_core::loot::roll_luck(rng, ctx.luck, 1 + gnome_chance / 10) == 0 {
        critter(NpcKind::Gnome)
    } else if tr_core::loot::roll_luck(rng, ctx.luck, gold) == 0 {
        critter(NpcKind::GoldBunny)
    } else if tr_core::loot::roll_luck(rng, ctx.luck, gold) == 0 {
        critter(NpcKind::SquirrelGold)
    } else if ctx.flags.halloween && rng.next_max(3) != 0 {
        critter(NpcKind::BunnySlimed)
    } else if ctx.flags.xmas && rng.next_max(3) != 0 {
        critter(NpcKind::BunnyXmas)
    // A03-0030 / `NPC.cs:1652-1655`: `BirthdayParty.PartyIsUp && Next(3) != 0`
    // → PartyBunny (540).
    } else if (ctx.world.party_genuine || ctx.world.party_manual) && rng.next_max(3) != 0 {
        critter(NpcKind::PartyBunny)
    } else if rng.next_max(3) == 0 {
        // `Utils.SelectRandom(Main.rand, 299, 538)` (`:1658`).
        let pick = rng.next_max(2);
        critter(if pick == 0 {
            NpcKind::Squirrel
        } else {
            NpcKind::SquirrelRed
        })
    } else {
        critter(NpcKind::Bunny)
    };
    Some(out)
}

/// `NPC.SpawnAnNPC`'s bartender arm (`NPC.cs:1665-1668`):
/// `!savedBartender && DD2Event.ReadyToFindBartender (= NPC.downedBoss2) &&
/// !AnyNPCs(579) && Next(80) == 0 && !waterTile`. `Some(...)` = arm taken
/// (terminal); `None` = the gate missed.
fn spawn_bartender_arm(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    water_tile: bool,
) -> Option<Option<Npc>> {
    if ctx.world.saved_bartender
        || !ctx.world.downed_eow
        || ctx
            .moon_npc_counts
            .contains(&NpcKind::BartenderUnconscious.cs_id())
    {
        return None;
    }
    if rng.next_max(80) != 0 {
        return None;
    }
    if water_tile {
        return None; // `&& !waterTile` fails -> the next else-if is evaluated
    }
    Some(Npc::spawn_caster(
        ctx.world,
        x,
        y / 16,
        NpcKind::BartenderUnconscious,
    ))
}

/// `NPC.SpawnAnNPC`'s underground-desert arm (`NPC.cs:1689-1772`).
/// `Some(...)` = the arm was taken (terminal); `None` = the gate missed.
fn spawn_underground_desert_arm(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    water_tile: bool,
    spawn_underground_desert: bool,
    no_worms: bool,
) -> Option<Option<Npc>> {
    let world = ctx.world;
    let y_tile = y / 16;
    let desert_wall = |wy: i32| {
        world
            .tile(x, wy)
            .is_some_and(|t| matches!(t.wall, 187 | 220 | 222 | 221 | 216 | 217 | 219 | 218 | 223))
    };
    // `SpawnTileOrAboveHasAnyWallInSet` (`NPC.cs:5542-5563`): the tile and
    // the tile above it.
    if !(desert_wall(y_tile) || desert_wall(y_tile - 1) || spawn_underground_desert) {
        return None;
    }
    if !crate::world_sim::npcs::check_underground(world, x, y_tile) {
        return None;
    }
    let critter = |kind: NpcKind| Npc::spawn_caster(world, x, y_tile, kind);
    let mut num10: f32 = 1.3;
    if (y_tile as f64) > (world.rock_layer * 2.0 + world.height as f64) / 3.0 {
        num10 *= 0.5;
    } else if (y_tile as f64) > world.rock_layer {
        num10 *= 0.85;
    }
    if rng.next_max(20) == 0
        && !water_tile
        && !world.saved_golfer
        && !ctx
            .moon_npc_counts
            .contains(&NpcKind::SleepingGolfer.cs_id())
    {
        return Some(critter(NpcKind::SleepingGolfer));
    }
    if ctx.flags.hard_mode
        && rng.next_max((50.0f32 * num10) as i32) == 0
        && !no_worms
        && (y_tile as f64) > world.world_surface + 100.0
    {
        return Some(critter(NpcKind::DuneSplicerHead));
    }
    if rng.next_max((50.0f32 * num10) as i32) == 0
        && !no_worms
        && (y_tile as f64) > world.world_surface + 100.0
        && !ctx
            .moon_npc_counts
            .contains(&NpcKind::TombCrawlerHead.cs_id())
    {
        return Some(critter(NpcKind::TombCrawlerHead));
    }
    if ctx.flags.hard_mode && rng.next_max(5) != 0 {
        // A03-0033 / `NPC.cs:1718-1742`: `ZoneCorrupt` / `ZoneCrimson` are
        // read directly (both can be true; corrupt wins the 525 pair).
        let zone_corrupt = ctx.flags.zone_corrupt;
        let zone_crimson = ctx.flags.zone_crimson;
        let zone_hallow = ctx.flags.zone_hallow_deep;
        let mut list: Vec<NpcKind> = Vec::new();
        if zone_corrupt {
            list.push(NpcKind::DesertGhoulCorruption);
            list.push(NpcKind::DesertGhoulCorruption);
        }
        if zone_crimson {
            list.push(NpcKind::DesertGhoulCrimson);
            list.push(NpcKind::DesertGhoulCrimson);
        }
        if zone_hallow {
            list.push(NpcKind::DesertGhoulHallow);
            list.push(NpcKind::DesertGhoulHallow);
        }
        if list.is_empty() {
            list.push(NpcKind::DesertGhoul);
            list.push(NpcKind::DesertGhoul);
        }
        if zone_corrupt || zone_crimson {
            list.push(NpcKind::DesertDjinn);
            list.push(NpcKind::DesertLamiaDark);
        } else {
            list.push(NpcKind::DesertScorpionWalk);
            list.push(NpcKind::DesertLamiaLight);
        }
        list.push(NpcKind::DesertBeast);
        let pick = rng.next_max(list.len() as i32) as usize;
        return Some(critter(list[pick]));
    }
    // `Utils.SelectRandom<int>(Main.rand, 69, 580, 580, 580, 581)` (`:1754`).
    let mut num11 = match rng.next_max(5) {
        0 => NpcKind::Antlion,
        4 => NpcKind::FlyingAntlion,
        _ => NpcKind::WalkingAntlion,
    };
    if rng.next_max(15) == 0 {
        num11 = NpcKind::SandSlime;
    } else if rng.next_max(10) == 0 {
        match num11 {
            NpcKind::WalkingAntlion => num11 = NpcKind::GiantWalkingAntlion,
            NpcKind::FlyingAntlion => num11 = NpcKind::GiantFlyingAntlion,
            _ => {}
        }
    }
    Some(critter(num11))
}

/// `NPC.SpawnAnNPC`'s hardmode water jungle/crimson arms (`NPC.cs:1773-1784`).
/// `Some(...)` = the arm was taken (terminal); `None` = the gate missed.
fn spawn_hardmode_water_arm(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    water_tile: bool,
) -> Option<Option<Npc>> {
    if !ctx.flags.hard_mode || !water_tile {
        return None;
    }
    if ctx.flags.zone_jungle && rng.next_max(3) != 0 {
        return Some(Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::Arapaima));
    }
    if ctx.flags.zone_crimson && rng.next_max(3) != 0 {
        return Some(Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::BloodJelly));
    }
    if ctx.flags.zone_crimson && rng.next_max(3) != 0 {
        return Some(Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::BloodFeeder));
    }
    None
}

/// `NPC.SpawnAnNPC`'s pre-ocean water Angler pocket arm (`NPC.cs:1785-1804`):
/// `!remix && !isThereAWorldSurface && !savedAngler && !AnyNPCs(376) &&
/// waterTile && Next(20) == 0` -> the air pocket above the tile. `Some(...)`
/// = the arm was taken (terminal); `None` = the gate missed.
fn spawn_water_angler_arm(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    water_tile: bool,
) -> Option<Option<Npc>> {
    let world = ctx.world;
    if world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
        || world.world_surface > 50.0
        || world.saved_angler
        || ctx
            .moon_npc_counts
            .contains(&NpcKind::SleepingAngler.cs_id())
        || !water_tile
    {
        return None;
    }
    if rng.next_max(20) != 0 {
        return None;
    }
    let y_tile = y / 16;
    let solid = |ty: i32| {
        world.tile(x, ty).is_some_and(|t| {
            t.active()
                && !t.inactive()
                && tr_core::tiledata::TILE_SOLID.has(t.kind)
                && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
                && !t.half_brick()
                && t.slope() == 0
        })
    };
    let mut num12 = -1;
    let mut num13 = y_tile - 1;
    while num13 > y_tile - 50 {
        if world.tile(x, num13).is_some_and(|t| t.liquid == 0)
            && !solid(num13)
            && !solid(num13 + 1)
            && !solid(num13 + 2)
        {
            num12 = num13 + 2;
            break;
        }
        num13 -= 1;
    }
    if num12 > y_tile {
        num12 = y_tile;
    }
    let (_, safe_area) = get_spawn_area(ctx);
    let x_range = x >= safe_area.left && x < safe_area.right;
    if num12 > 0 && !x_range {
        Some(Npc::spawn_caster(world, x, num12, NpcKind::SleepingAngler))
    } else {
        Some(None)
    }
}

/// `NPC.SharkSpawnChance` (`NPC.cs:5565-5583`): 2 when an active Chum Bucket
/// projectile (type 820) can hit the water-surface tile above the spawn row,
/// else 10.
fn shark_spawn_chance(
    world: &World,
    chum_rects: &[(f32, f32, f32, f32)],
    x: i32,
    y_tile: i32,
) -> i32 {
    let solid_tile3 = |yy: i32| {
        world.tile(x, yy).is_some_and(|t| {
            t.active()
                && !t.inactive()
                && tr_core::tiledata::TILE_SOLID.has(t.kind)
                && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
        })
    };
    let mut yy = y_tile - 1;
    while !solid_tile3(yy) && world.tile(x, yy).is_some_and(|t| t.liquid > 0) {
        yy -= 1;
    }
    yy += 1;
    for &(px, py, pw, ph) in chum_rects {
        if crate::projectile::can_hit(
            world,
            (x * 16 + 8) as f32,
            (yy * 16) as f32,
            1.0,
            1.0,
            px,
            py,
            pw,
            ph,
        ) {
            return 2;
        }
    }
    10
}

/// `NPC.cs:3711-3721` — the corruption Devourer arm. Its C# chain position
/// is the outer `else if` at `:3711`, ahead of the `surfaceSpawn` (`:4175`)
/// and `underGround`/underworld/cavern (`:4825`/`:4878`/`:4928`) ladders.
/// `maxValue` is 65, or 25 on a remix world with the player's tile above
/// `Main.worldSurface` (`:1288-1292`). The draw precedes `!noWorms` and
/// `CanSpawnDevourer` (`:3711`); hardmode splits `Next(4) != 0` → the
/// Seeker head (98) else the Devourer head (7).
fn try_spawn_devourer(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    no_worms: bool,
) -> Option<Npc> {
    // `NPC.cs:3711` — the arm tests the player's `ZoneCorrupt` directly
    // (not `ZoneEvil`, and independent of `ZoneCrimson`).
    if !ctx.flags.zone_corrupt {
        return None;
    }
    let remix = ctx.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    // `pY = (int)player.Center.Y / 16` (`NPC.cs:369`), compared to
    // `Main.worldSurface`; the width arm's zone test is `ZoneCorrupt ||
    // ZoneCrimson` = the ctx's `zone_evil`.
    let p_y = (ctx.player_center.1 as i32) / 16;
    let max_value = if remix && (p_y as f64) < ctx.world.world_surface && ctx.flags.zone_evil {
        25
    } else {
        65
    };
    if rng.next_max(max_value) != 0 {
        return None;
    }
    if no_worms {
        return None;
    }
    // `CanSpawnDevourer` (`NPC.cs:5585-5600`).
    let can_spawn = if !ctx.flags.infected_seed {
        true
    } else if ctx
        .world
        .micro_seeds
        .contains(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS)
        && !ctx.world.downed_eow
    {
        false
    } else {
        (x - ctx.world.spawn_x).abs() as f64 > ctx.world.width as f64 * 0.08
    };
    if !can_spawn {
        return None;
    }
    if ctx.flags.hard_mode && rng.next_max(4) != 0 {
        return Some(Npc::spawn_worm_head(
            ctx.world,
            x,
            y / 16,
            NpcKind::SeekerHead,
        ));
    }
    Some(Npc::spawn_worm_head(
        ctx.world,
        x,
        y / 16,
        NpcKind::DevourerHead,
    ))
}

/// `NPC.cs:1294`: `bool flag = (double)Main.windSpeedTarget < -0.45 ||
/// (double)Main.windSpeedTarget > 0.45;` — the high-wind gate the mud
/// water-strider arm (`:1965`) and the sand beach-striders arm (`:2039`)
/// read. Reads `World.wind_speed_target` (`Main.windSpeedTarget`'s world
/// mirror, `tr-core/src/world.rs:1119`; F465 report notes the live feed).
fn wind_flag(world: &World) -> bool {
    let wind = world.wind_speed_target as f64;
    wind < -0.45 || wind > 0.45
}

/// `NPC.TooWindyForButterflies` (`NPC.cs:6916`):
/// `Math.Abs(Main.windSpeedTarget) >= 0.4f` — the f32 threshold the night
/// firefly arm reads (`:4520`).
fn too_windy_for_butterflies(world: &World) -> bool {
    world.wind_speed_target.abs() >= 0.4
}

/// `NPC.FindCattailTop` (`NPC.cs:81155-81182`): scans the ±30 x / ±20 y
/// window around the land tile for an active cattail (tile 519,
/// `frameX >= 180`) and reservoir-samples one — each hit draws
/// `Next(num) == 0` with `num` starting at 1 and incrementing per hit.
fn find_cattail_top(
    world: &World,
    rng: &mut UnifiedRandom,
    land_x: i32,
    land_y: i32,
) -> Option<(i32, i32)> {
    // `WorldGen.InWorld(landX, landY, 31)`: the 31-tile margin.
    if land_x < 31
        || land_x >= world.width - 31
        || land_y < 31
        || land_y >= world.height - 31
    {
        return None;
    }
    let (mut cattail_x, mut cattail_y) = (land_x, land_y);
    let mut num = 1;
    for i in land_x - 30..=land_x + 30 {
        for j in land_y - 20..=land_y + 20 {
            let is_cattail = world
                .tile(i, j)
                .is_some_and(|t| t.active() && t.kind == 519 && t.frame_x >= 180);
            if is_cattail && rng.next_max(num) == 0 {
                cattail_x = i;
                cattail_y = j;
                num += 1;
            }
        }
    }
    (cattail_x != land_x || cattail_y != land_y).then_some((cattail_x, cattail_y))
}

/// `NPC.RollDragonflyType` (`NPC.cs:5533-5540`): sand (tile 53) draws from
/// `{595, 598, 600}`, grass/hallow from `{596, 597, 599}` via `NextFromList`.
fn roll_dragonfly_type(rng: &mut UnifiedRandom, tile_kind: u16) -> NpcKind {
    if tile_kind == 53 {
        rng.next_from_slice(&[
            NpcKind::BlackDragonfly,  // 595
            NpcKind::OrangeDragonfly, // 598
            NpcKind::YellowDragonfly, // 600
        ])
    } else {
        rng.next_from_slice(&[
            NpcKind::BlueDragonfly,  // 596
            NpcKind::GreenDragonfly, // 597
            NpcKind::RedDragonfly,   // 599
        ])
    }
}

/// `setFireFlyChance`'s per-dusk `fireFlyChance` / `fireFlyMultiple`
/// (`NPC.cs:94641-94681`) are persisted on `World::firefly_chance` /
/// `World::firefly_multiple` by `clock::set_firefly_chances`; the night
/// firefly arm (`:4520-4545`) and `SpawnLavaBaitCritters` (`:5857-5884`)
/// read them there. (The old 999999 constants-off stand-in is retired.)

/// `NPC.DownedAnyPreHardmodeBoss` (`NPC.cs:6814-6824`):
/// `(!downedSlimeKing && !downedBoss1 && !downedBoss2 && !downedBoss3 &&
/// !downedQueenBee && !downedDeerclops) ? Main.hardMode : true`.
fn downed_any_pre_hardmode_boss(ctx: &SpawnContext) -> bool {
    let w = ctx.world;
    if !w.downed_slime_king
        && !w.downed_eoc
        && !w.downed_eow
        && !w.downed_skeletron
        && !w.downed_queen_bee
        && !w.downed_deerclops
    {
        ctx.flags.hard_mode
    } else {
        true
    }
}

/// `Spawner.GetZombieSettings`' `spawnArmedZombies` carry-out
/// (`NPC.cs:5605`/`:5622-5625`): true unless a Skyblock low-tiles world has
/// no pre-hardmode boss downed.
fn spawn_armed_zombies(ctx: &SpawnContext) -> bool {
    !(ctx.world.skyblock_low_tiles && !downed_any_pre_hardmode_boss(ctx))
}

/// `SpawnNPC`'s water-strider loop (`NPC.cs:1968-1979`, `:2041-2052`,
/// `:2251-2262`, `:2272-2283`): `Next(1, 4)` critters, each one a
/// `RollLuck(goldCritterChance)` pick (`GoldWaterStrider` 613 / `WaterStrider`
/// 612) at `spawnTileX * 16 + 8 + Next(-16, 17)`, `ground_y * 16 - 16`. The
/// earlier critters land in `extras` in spawn order (each `SpawnNPC` consumes
/// `NewNPC`'s For-the-Worthy `Next(3)`), the last one is returned.
fn spawn_water_strider_pack(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    ground_y: i32,
    extras: &mut Vec<Npc>,
) -> Option<Npc> {
    let count = rng.next_max(3) + 1; // `Next(1, 4)`
    let mut last: Option<Npc> = None;
    for i in 0..count {
        let kind = if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
            NpcKind::GoldWaterStrider // 613
        } else {
            NpcKind::WaterStrider // 612
        };
        let dx = rng.next_max(33) - 16; // `Next(-16, 17)`
        // `SpawnNPC(spawnTileX * 16 + 8 + dx, ground_y * 16 - 16, ...)`:
        // `NewNPC` anchors Bottom = (X, Y), so the body top is `Y - h`.
        let mut n = Npc::spawn_caster(ctx.world, x, ground_y - 1, kind)?;
        n.x += dx as f32;
        n.old_x = n.x;
        if let Some(prev) = last.replace(n) {
            extras.push(prev);
        }
        if i + 1 < count
            && ctx
                .world
                .seeds
                .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
        {
            let _ = rng.next_max(3);
        }
    }
    last
}

/// `Spawner.SpawnAnNPC`'s selection ladders (`NPC.cs:4348-5249`) for the
/// port's enemy set. The roll ORDER is vanilla — every conditional roll the
/// source makes consumes the stream exactly where it does, including the
/// unmodelled outcomes (multi-spawn arms keep their exact draws and the
/// returns places the first kind); only the firefly per-dusk chance values
/// stand behind unported `World` slots. The
/// graveyard / rain / skyblock / halloween / xmas / expert-armed gates read
/// the live flags (`SpawnFlags`, `flags.raining`, `world.game_mode` /
/// `npc_expert_mode`).
/// M5-SEED-2 replaces the halloween/xmas placeholders with the real
/// `endlessHalloween`/`endlessChristmas` gates (`Main.forceHalloweenForever`
/// /`forceXMasForever` ← `WorldGen.cs:556`/`:560`, read at `Main.cs:11222`/`:11226`) in the night zombie ladder
/// (`spawn_npc_at`, `NPC.cs:4728-4735`) and in `GetBasicSlimeToSpawn`'s
/// holiday arm (`spawn_basic_slime`, `NPC.cs:5663-5670`).
///
/// Deviations (documented):
/// - the shallow `underGround` band (`spawnTileY <= rockLayer`, `NPC.cs:1144`;
///   remix `> rockLayer && <= maxTilesY - 190`, `:1145-1148`) is gated as a
///   whole and terminates at its `GetBasicSlimeToSpawn` (`:4872-4876`); the
///   deep-cavern ladder (`:4928-5249`, the `:5012` `Next(2)` gate included)
///   and the underworld chain (`:4878-4926`) are ported verbatim;
/// - the eye family's `case 0..4` double-spawn (`SpawnNPC(-3X)` AND
///   `SpawnNPC(19X)`, NPC.cs:4584-4605) draws its `Next(3)` but returns one
///   NPC — the multi-spawn returns land with the pool work;
/// - `RollOnlyBadLuck`/`RollLuck` now ride `ctx.luck` (W4-f32): the
///   `GetSpawnRate` tail `:924-928`, the Pinky promotion `:5242`, the
///   bound Goblin/Wizard `:2084`/`:2088` and the blood-moon 300 pair
///   `:4618`/`:4623` — at luck 0 every roll degenerates to the same plain
///   `Next(n)` (byte-identical stream); the goldCritterChance arms stay
///   constants-off with their unported kinds;
/// - `GetZombieSettings`' skyblock style-forcing (`:5609-5612`) and the
///   armed cut (`:5622-5625`, [`spawn_armed_zombies`]) are live; the
///   `torchZombieChance` `numberOfActivePlayers / 2` subtraction reads
///   `ctx.active_players` (`(5 - active_players / 2).max(2)`, `:5613-5620`);
/// - the skyMob dispatch (`NPC.cs:1354-1412`): the Drone arm consumes the
///   dispatch position (the port's invasion path short-circuits the
///   ladder), the probe arm is verbatim (`:1399-1402`), the Wyvern arm
///   (`:1409-1416`) spawns 87 on its `Next(10)` hit, the town-slime arm
///   (`:1417-1420`) spawns 686 on its `RollLuck(25)` hit, and the Harpy
///   default (`:1421-1424`) is terminal — a sky candidate NEVER falls
///   through to the ground ladders (W4-g44).
/// A03-0020 / `NPC.cs:1297-1382` — the four Celestial Pillar spawn ladders'
/// vanilla `NPC.type` ids to port kinds (Nebula 424/423/421/420, Vortex
/// 429/427/425/426, Stardust 411/409/407/402/405, Solar 518/419/418/412/
/// 417/416/415).
fn pillar_kind_by_cs_id(id: u16) -> Option<NpcKind> {
    Some(match id {
        424 => NpcKind::Predictor,
        423 => NpcKind::NebulaBeast,
        421 => NpcKind::BrainSuckler,
        420 => NpcKind::NebulaFloater,
        429 => NpcKind::VortexSoldier,
        427 => NpcKind::VortexAlien,
        425 => NpcKind::VortexRifleman,
        426 => NpcKind::VortexHunter,
        411 => NpcKind::StardustSoldier,
        409 => NpcKind::StardustSpiderBig,
        407 => NpcKind::StardustJellyfishBig,
        402 => NpcKind::StardustWormHead,
        405 => NpcKind::StardustCellBig,
        518 => NpcKind::SolarSpearman,
        419 => NpcKind::SolarSelenian,
        418 => NpcKind::SolarCorite,
        412 => NpcKind::SolarCrawltipedeHead,
        417 => NpcKind::SolarSroller,
        416 => NpcKind::SolarDrakomireRider,
        415 => NpcKind::SolarDrakomire,
        _ => return None,
    })
}

fn spawn_npc_at_raw(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    sky_mob: bool,
    // The town block's carry-outs (`NPC.noWorms`/`NPC.spawnFriendly`,
    // `NPC.cs:799-923`): the worm rolls (`:3701`/`:4816`) and the water
    // arms (`:1929`) read them.
    no_worms: bool,
    spawn_friendly: bool,
    // The C# multi-spawn extras a selecting arm emits before its returned
    // NPC (`SpawnLavaBaitCritters` night Lavafly, `NPC.cs:5857-5884`): each
    // non-return `SpawnNPC` call lands here in C# spawn order.
    extras: &mut Vec<Npc>,
    // A03-0004: set by the arms that already ran the primary's `NewNPC`
    // For-the-Worthy draw/remap at the primary spawn (ahead of the extras
    // gates); `spawn_npc_at_extras`' post-map skips its own draw then.
    primary_ftw_done: &mut bool,
) -> Option<Npc> {
    // A03-0094 / `NPC.cs:1053-1056`: `if (!skyMob && noGroundWorms) { noWorms = true; }`
    // — the AFK latch (`noGroundWorms = player.afkCounter >= 300`, `:412`,
    // cleared by the Shadow Candle `:423`) runs BEFORE the marble/granite scan.
    let no_worms = chosen_tile_no_worms(
        sky_mob,
        ctx.flags.no_ground_worms,
        ctx.flags.zone_shadow_candle,
        no_worms,
    );
    // `SetSpawnFlagsForChosenTile` runs BEFORE `SpawnAnNPC` (the caller
    // order): the marble/granite scan (`NPC.cs:1058-1142`) first, then the
    // spider band (`:1148-1176`) — both draw sequences precede the
    // GetZombieSettings style draw below. W4-g41 spawn pool + spawner_2657;
    // the marble/granite latches are consumed by the deep-cavern arms
    // (`:5034`/`:5046`).
    let (near_marble, near_granite) = set_spawn_marble_granite_flags(ctx, x, y / 16, rng);
    let spawn_spider = set_spawn_spider_flag(ctx, x, y / 16, rng);
    // `SetSpawnFlagsForChosenTile`'s tail (`NPC.cs:1178-1281`): the
    // underground-desert scan, the base chosen-tile flags + remix overrides
    // and the dual-dungeon `Next(7)` — on the stream before
    // `GetZombieSettings`' `Next(7)`. `ground_y` is the `FindGroundTile`
    // row (`NPC.cs:329`), whose tile type drives the sand/ocean flags.
    let ground_y = find_ground_tile(ctx.world, x, y / 16);
    let chosen = set_spawn_flags_chosen_tile_tail(ctx, x, y / 16, ground_y, rng);
    let spawn_underground_desert = chosen.spawn_underground_desert;
    let deeper_than_rock_layer = chosen.deeper_than_rock_layer;
    // A03-0027 / `NPC.cs:1144-1148`, `:1263`/`:1268`/`:1276`: the chosen
    // tile's `underGround` (dual-dungeon `Next(7)` switch included).
    let under_ground = chosen.under_ground;
    // A03-0031 / `NPC.cs:1942` et al.: every day/night gate in `SpawnAnNPC`
    // reads `Main.dayTime` (`ctx.day_time`), NOT the `Spawner.dayTime` field
    // that `SetSpawnFlagsForChosenTile` writes (and remix overwrites,
    // `:1225`/`:1248` — never read in NPC.cs; the `Next(2)` draw in
    // `set_spawn_flags_chosen_tile_tail` stays).
    let day_time = ctx.day_time;
    let raining = chosen.raining;
    // `GetZombieSettings` (`NPC.cs:5583-5612`) is `SpawnAnNPC`'s FIRST
    // statement (`NPC.cs:1284`) — the style roll happens for every spawn,
    // day or night, surface or underground. `:5609-5612`: a Skyblock
    // low-tiles world with no pre-hardmode boss downed re-rolls the style
    // (4/5) on the `Next(3)` gate.
    let mut zombie_style = rng.next_max(7);
    if ctx.world.skyblock_low_tiles
        && !downed_any_pre_hardmode_boss(ctx)
        && zombie_style != 4
        && zombie_style != 5
        && rng.next_max(3) == 0
    {
        zombie_style = if rng.next_max(3) == 0 { 4 } else { 5 };
    }
    // `playerHasStartingHealth` (`NPC.cs:415`): `statLifeMax <= 100` drops
    // torchZombieChance 12 → `5 - players/2` (single player: 5).
    let torch_zombie_chance = if ctx.player_life_max <= 100 {
        // `NPC.cs:5613-5620`: `5 - numberOfActivePlayers / 2`, floor 2.
        (5 - ctx.active_players / 2).max(2)
    } else {
        12
    };

    // ---- the Celestial Pillar ladders (`NPC.cs:1297-1382`, the zone chain's
    // leading `if (ZoneTowerNebula) ... else if (ZoneTowerSolar)` arms) ----
    // A03-0020: `SetSpawnFlags` ORs any `Player.ZoneTower*` into `invaders` +
    // `ignoreSafeWalls` (`:405-409`); the pillar arm precedes skyMob/invaders
    // and always picks a nonzero id (`Utils.SelectRandom<T>(Main.rand, ...)`
    // = one `Next(choices.Length)` draw, `Utils.cs:2620-2623`). `CountNPCS`
    // reads the live vanilla-id census (`ctx.moon_npc_counts`).
    if ctx.flags.zone_tower_nebula
        || ctx.flags.zone_tower_vortex
        || ctx.flags.zone_tower_stardust
        || ctx.flags.zone_tower_solar
    {
        let count_npcs = |id: u16| ctx.moon_npc_counts.iter().filter(|&&t| t == id).count() as i32;
        let id = if ctx.flags.zone_tower_nebula {
            const CHOICES: [u16; 11] = [424, 424, 424, 423, 423, 423, 421, 421, 421, 420, 420];
            loop {
                let id = CHOICES[rng.next_max(CHOICES.len() as i32) as usize];
                let capped = (id == 424 && count_npcs(424) >= 3)
                    || (id == 423 && count_npcs(423) >= 3)
                    || (id == 420 && count_npcs(420) >= 3);
                if !capped {
                    break id;
                }
            }
        } else if ctx.flags.zone_tower_vortex {
            const CHOICES: [u16; 9] = [429, 429, 429, 429, 427, 427, 425, 425, 426];
            loop {
                let id = CHOICES[rng.next_max(CHOICES.len() as i32) as usize];
                let capped = (id == 425 && count_npcs(425) >= 3)
                    || (id == 426 && count_npcs(426) >= 3)
                    || (id == 429 && count_npcs(429) >= 4);
                if !capped {
                    break id;
                }
            }
        } else if ctx.flags.zone_tower_stardust {
            const CHOICES: [u16; 8] = [411, 411, 411, 409, 409, 407, 402, 405];
            CHOICES[rng.next_max(CHOICES.len() as i32) as usize]
        } else {
            const CHOICES: [u16; 7] = [518, 419, 418, 412, 417, 416, 415];
            const RETRY: [u16; 4] = [415, 416, 419, 417];
            loop {
                let mut id = CHOICES[rng.next_max(CHOICES.len() as i32) as usize];
                if id == 418 && rng.next_max(2) == 0 {
                    id = RETRY[rng.next_max(RETRY.len() as i32) as usize];
                }
                let capped = (id == 518 && count_npcs(518) >= 2)
                    || (id == 412 && count_npcs(412) >= 1);
                if !capped {
                    break id;
                }
            }
        };
        if let Some(kind) = pillar_kind_by_cs_id(id) {
            let (nw, nh) = kind.size();
            // `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, num, 1)` →
            // `NewNPC`'s Bottom anchor (`NPC.cs:81749`).
            let mut n = Npc::new(
                kind,
                x as f32 * TILE_PX + 8.0 - nw * 0.5,
                y as f32 - nh,
                0,
                0.0,
            );
            n.hp = n.max_hp;
            return Some(n);
        }
    }

    // ---- the skyMob dispatch (`NPC.cs:1354-1412`, the zone chain's
    // `else if (this.skyMob)` arm) ---- the pillar-zone branches ahead of
    // it sit behind the lunar pillar flags (constants-off, consume
    // nothing — post-Lunar).
    if sky_mob {
        // The drone arm (`this.invaders && Main.invasionType == 4` → 388,
        // `:1395-1398`): the vanilla's sky-mob dispatch spawns the Drone
        // here — verbatim through the spawner (`SpawnNPC(spawnTileX * 16 +
        // 8, spawnTileY * 16, 388)`). The ground-table's num8 >= 4 arm (the
        // `invasion_spawn_pick` side) is the second channel.
        if ctx.invaders && ctx.invasion_type == 4 {
            // `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, 388)` →
            // `NewNPC`'s `Bottom = (X, Y)` (`NPC.cs:81749`): the 40×30
            // Drone's top-left is centred on the tile and raised by h.
            let (nw, nh) = NpcKind::MartianDrone.size();
            let mut n = Npc::new(
                NpcKind::MartianDrone,
                x as f32 * TILE_PX + 8.0 - nw * 0.5,
                y as f32 - nh,
                0,
                0.0,
            );
            n.hp = n.max_hp;
            return Some(n);
        }
        // The probe arm (`:1399-1402`): `flag5` — the 33% edge band +
        // `skyBehindPlayer`, then `AnyDanger`'s refusal (`:1385-1389`).
        let mut flag5 =
            (x as f32 - ctx.world.width as f32 / 2.0).abs() / (ctx.world.width as f32 / 2.0) > 0.33
                && ctx.sky_behind_player;
        if ctx.any_danger {
            flag5 = false;
        }
        // The water-candle table (`:1387-1392`).
        let (mv2, mv3) = if ctx.flags.zone_water_candle {
            (3, 10)
        } else {
            (8, 30)
        };
        // The martians' short-circuit rolls — `&&` is left-to-right and the
        // `Next` calls are side-effecting, so C# draws them ONLY after
        // `flag5 && hardMode && downedGolemBoss`; `!AnyNPCs(399)` is the
        // LAST operand. The duplicated arm (`:1403-1406`) re-rolls when the
        // first missed (it is NOT dead — a fresh `Next` pair, and the
        // `ZoneWaterCandle` term sits after the rolls).
        if flag5 && ctx.flags.hard_mode && ctx.downed_golem {
            let probe_hit = if !ctx.downed_martians && rng.next_max(mv2) == 0 {
                true
            } else {
                rng.next_max(mv3) == 0
            };
            if probe_hit && !ctx.probe_exists {
                return spawn_martian_probe(x, y);
            }
            let probe_hit2 = if !ctx.downed_martians && rng.next_max(mv2) == 0 {
                true
            } else {
                rng.next_max(mv3) == 0
            };
            if probe_hit2 && !ctx.probe_exists && ctx.flags.zone_water_candle {
                return spawn_martian_probe(x, y);
            }
        }
        // The Wyvern arm (`:1407-1410`): `hardMode && !AnyNPCs(87) &&
        // !noWorms && Next(10) == 0` — the roster gates short-circuit
        // BEFORE the draw. The duplicated arm (`:1411-1413`) re-rolls the
        // same `Next(10)` and adds `ZoneWaterCandle` as its LAST operand
        // (the pre-fix "dead in the source" comment was false: a miss in
        // the first arm consumes a second draw in the second).
        if ctx.flags.hard_mode && !ctx.wyvern_exists && !no_worms {
            // `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, 87)` → the
            // Wyvern head at `NewNPC`'s Bottom anchor, direction 0 (the
            // ctor default); its chain assembles on the first sim pass.
            let sky_wyvern = || {
                let (ww, wh) = NpcKind::WyvernHead.size();
                let mut n = Npc::new(
                    NpcKind::WyvernHead,
                    x as f32 * TILE_PX + 8.0 - ww * 0.5,
                    y as f32 - wh,
                    0,
                    0.0,
                );
                n.hp = n.max_hp;
                n
            };
            if rng.next_max(10) == 0 {
                return Some(sky_wyvern());
            }
            if rng.next_max(10) == 0 && ctx.flags.zone_water_candle {
                return Some(sky_wyvern());
            }
        }
        // The town-slime-purple arm (`:1417`): `!unlockedSlimePurpleSpawn &&
        // RollLuck(25) == 0 && !AnyNPCs(686)`. `World::unlocked_slime_purple_spawn`
        // is the live unlock flag — once set, the C# `&&` short-circuits
        // BEFORE the draw, so no `RollLuck` is consumed. The 686 roster gate
        // reads the census in vanilla-id space (`cs_id`).
        if !ctx.world.unlocked_slime_purple_spawn
            && tr_core::loot::roll_luck(rng, ctx.luck, 25) == 0
            && !ctx
                .moon_npc_counts
                .contains(&NpcKind::BoundTownSlimePurple.cs_id())
        {
            // `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, 686)` → the
            // purple town slime at `NewNPC`'s Bottom anchor, direction 0.
            let (tw, th) = NpcKind::BoundTownSlimePurple.size();
            let mut n = Npc::new(
                NpcKind::BoundTownSlimePurple,
                x as f32 * TILE_PX + 8.0 - tw * 0.5,
                y as f32 - th,
                0,
                0.0,
            );
            n.hp = n.max_hp;
            return Some(n);
        }
        // The Harpy default (`:1419-1422`): `SpawnNPC(spawnTileX * 16 + 8,
        // spawnTileY * 16, 48)` — the skyMob arm's TERMINAL else. The
        // Harpy kind (48, aiStyle 14) is fully wired (`NpcKind::Harpy`), so
        // spawn it at `NewNPC`'s `Bottom = (X, Y)` anchor.
        let (hw, hh) = NpcKind::Harpy.size();
        let mut n = Npc::new(
            NpcKind::Harpy,
            x as f32 * TILE_PX + 8.0 - hw * 0.5,
            y as f32 - hh,
            0,
            0.0,
        );
        n.hp = n.max_hp;
        return Some(n);
    }

    // ---- the invasion ladder (`NPC.cs:1424-1541`, the zone chain's
    // `else if (this.invaders)` arm) ---- the kind comes from the invasion
    // pick on the spawner stream (the vanilla ladder's rolls ride
    // `Main.rand`, the same stream as the gates around them — S1-A-10), the
    // spawn lands on the machinery-found tile. Per-tile exclusivity with
    // the skyMob dispatch above is the C#'s else-if chain: a skyMob
    // candidate returns inside the dispatch, the ground descent never
    // co-fires (`FindSpawnTile`'s skyMob latches are all `!invaders`-gated,
    // `:981/:985`, so an invasion attempt never latches skyMob at all).
    if ctx.invaders {
        let Some(kind) = invasion_spawn_pick(ctx, rng, x, y / 16) else {
            return None;
        };
        let (nw, nh) = kind.size();
        // `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, kind)` (`:1425+`)
        // → `NewNPC`'s `Bottom = (X, Y)` (`:81749`): feet on the found
        // tile's top edge, X centred on the tile. The Flying Dutchman
        // (`:1473`) is the exception — it spawns 10 tiles higher.
        let placement_y = if kind == NpcKind::FlyingDutchman {
            y.saturating_sub(10 * 16)
        } else {
            y
        };
        let mut n = Npc::new(
            kind,
            x as f32 * TILE_PX + 8.0 - nw * 0.5,
            placement_y as f32 - nh,
            // `NewNPC` leaves `direction` 0 (`NPC.cs:8390-8394`: the ctor
            // sets `direction = 0`; `SpawnNPC` → `NewNPC` `:81729-81771`
            // never calls `TargetClosest` and `SetDefaults` writes no
            // `direction`) — the invader spawns with facing 0.
            0,
            0.0,
        );
        n.hp = n.max_hp;
        return Some(n);
    }

    // `world_surface` is in tiles; `surfaceSpawn`/`deeperThanRockLayer` are
    // the chosen-tile flags from `SetSpawnFlagsForChosenTile` (`NPC.cs:1203-1255`,
    // including the remix overrides) computed above.
    let surface = chosen.surface;
    // `SpawnAnNPC`'s `tileType` (`NPC.cs:329-337`): `FindGroundTile(spawnTileX,
    // spawnTileY, out groundTileY); int type = Main.tile[spawnTileX,
    // groundTileY].type;` — the GROUND tile's kind, not the spawn row's own
    // tile (they differ on solid-top tiles, 421/422 inheritance and sky
    // candidates).
    let tile_kind = ctx.world.tile(x, ground_y).map(|t| t.kind).unwrap_or(0);
    // ---- the water ladder (`NPC.cs:1795-2082`'s arms in the vanilla
    // order) ----
    // `waterTile` (`NPC.cs:1057-1058`): liquid on both tiles above the ground
    // tile, and the tile DIRECTLY above must be water — tile -2's liquid type
    // is never tested (a water-over-lava column is still `waterTile`).
    let liquid_above = |dy: i32| {
        ctx.world
            .tile(x, y / 16 + dy)
            .is_some_and(|t| t.liquid > 0)
    };
    let water_tile_probe = || {
        liquid_above(-1)
            && liquid_above(-2)
            && ctx
                .world
                .tile(x, y / 16 - 1)
                .is_some_and(|t| t.liquid_kind() == tr_core::tile::LiquidKind::Water)
    };
    let water_tile_now = water_tile_probe();
    // A03-0032 / `NPC.cs:1578-1581`: the graveyard Statue Mimic arm (690):
    // `downedBoss3 && ZoneGraveyard && !noWorms && RollBadLuckExtreme(25) == 0
    // && !AnyNPCs(690) && IsThisAGoodPlaceForAStatueMimic(spawnTileX,
    // spawnTileY)` → `SpawnNPC(spawnTileX * 16 + 2, spawnTileY * 16, 690)`
    // (the +2 px X anchor, not the usual +8).
    if ctx.flags.downed_boss3
        && ctx.flags.zone_graveyard
        && !no_worms
        && tr_core::loot::roll_bad_luck_extreme(rng, ctx.luck, 25) == 0
        && !ctx.moon_npc_counts.contains(&NpcKind::StatueMimic.cs_id())
        && crate::npc_ai_style126::is_good_place_for_statue_mimic(ctx.world, x, y / 16)
    {
        let mut n = Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::StatueMimic)?;
        n.x -= 6.0; // `spawnTileX * 16 + 2` vs the stock `+ 8`
        n.old_x = n.x;
        return Some(n);
    }
    // `:1582-1592` — the tresspassing dual-dungeon arm. It follows the Statue
    // Mimic as an `else if` (a missed Statue Mimic condition still reaches the
    // roll; a spawned one returns above): `tresspassingDualDungeon &&
    // RollBadLuck(15) == 0` → Wraith (82, hardmode) or Ghost (316) at
    // `spawnTileX * 16 + 2` (the stock +8 anchor shifted 6 px left).
    if ctx.flags.tresspassing_dual_dungeon
        && tr_core::loot::roll_bad_luck(rng, ctx.luck, 15) == 0
    {
        let kind = if ctx.flags.hard_mode {
            NpcKind::Wraith // 82
        } else {
            NpcKind::Ghost // 316
        };
        let mut n = Npc::spawn_caster(ctx.world, x, y / 16, kind)?;
        n.x -= 6.0;
        n.old_x = n.x;
        return Some(n);
    }
    let wall_type = get_spawn_wall_type(ctx.world, x, y / 16);
    // ---- the wall-244 living-tree critter ladder (`NPC.cs:1593-1664`) ----
    if let Some(out) = spawn_wall244_critter(ctx, rng, x, y, wall_type, water_tile_now) {
        return out;
    }
    // ---- the bartender arm (`NPC.cs:1665-1668`) ----
    if let Some(out) = spawn_bartender_arm(ctx, rng, x, y, water_tile_now) {
        return out;
    }
    // ---- the spider-cave pool (`NPC.cs:1669-1688`) ---- the zone chain's
    // `(tile.wall == 62 || spawnSpider) && CheckToSpawnSpider` arm.
    let spider_wall = ctx.world.tile(x, y / 16).is_some_and(|t| t.wall == 62);
    if (spider_wall || spawn_spider) && check_to_spawn_spider(ctx, y / 16, rng) {
        // `:1671-1675` — flag7: the chosen-tile `deeperThanRockLayer` (remix
        // override included) && spawnTileY < maxTilesY - 210; DST drops the
        // rock floor.
        let mut flag7 = deeper_than_rock_layer && (y / 16) < ctx.world.height - 210;
        if ctx.flags.dont_starve {
            flag7 = (y / 16) < ctx.world.height - 210;
        }
        // `:1676-1679` — the webbed Stylist: the spawn tile's OWN wall 62
        // (not the flag), `Next(8) == 0` (the draw runs whenever the wall
        // gate passes — the C# `&` is NON-short-circuit on flag7 but the
        // `&&` chain still gates the draw on the wall), no water, flag7,
        // unsaved + none alive (`AnyNPCs(354)`). The census is filled in
        // `cs_id()` (vanilla `NPC.type`) space, so the alive check reads
        // WebbedStylist's vanilla 354 (a05-S05-118-4).
        // The waterTile read is the two-tiles-above WATER probe (`:1057`).
        let water_tile = water_tile_probe();
        if spider_wall
            && rng.next_max(8) == 0
            && !water_tile
            && flag7
            && !ctx.world.saved_stylist
            && !ctx
                .moon_npc_counts
                .contains(&NpcKind::WebbedStylist.cs_id())
        {
            // `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, 354)` —
            // the Bottom placement on the found tile (the caster ctor).
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::WebbedStylist);
        }
        // `:1680-1687` — the spider pool: hardmode `Next(10) != 0` → the
        // Black Recluse 163, else the Wall Creeper 164 whenever the
        // noSpiders seed is clear (`Main.noSpidersSeed` ←
        // `MicroSeedFlags::no_spiders()`: no `Next(10)` draw and no spawn).
        // The C# arm is TERMINAL either way — it never falls through to the
        // water/natural ladders.
        if !ctx.world.micro_seeds.no_spiders() {
            if ctx.flags.hard_mode && rng.next_max(10) != 0 {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::BlackRecluse);
            }
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::WallCreeper);
        }
        return None;
    }
    // ---- the underground-desert arm (`NPC.cs:1689-1772`) ----
    if let Some(out) = spawn_underground_desert_arm(
        ctx,
        rng,
        x,
        y,
        water_tile_now,
        spawn_underground_desert,
        no_worms,
    ) {
        return out;
    }
    // ---- the hardmode water jungle/crimson arms (`NPC.cs:1773-1784`) ----
    if let Some(out) = spawn_hardmode_water_arm(ctx, rng, x, y, water_tile_now) {
        return out;
    }
    // ---- the pre-ocean water Angler pocket arm (`NPC.cs:1785-1804`) ----
    if let Some(out) = spawn_water_angler_arm(ctx, rng, x, y, water_tile_now) {
        return out;
    }
    if water_tile_now {
        // The ocean arm (`:1805-1934`): `isOcean` is the chosen-tile flag
        // (`NPC.cs:1205`, remix overrides included; sand = {53, 112, 116, 234}).
        // `SharkSpawnChance` (`:5565-5583`) is 2 when an active Chum Bucket
        // projectile (type 820) has `Collision.CanHit` to the water-surface
        // tile above the spawn row, else 10.
        let shark_spawn_chance =
            shark_spawn_chance(ctx.world, ctx.chum_rects, x, y / 16);
        // `Main.remixWorld` (`World.seeds` REMIX) — the ocean arm's depth
        // terms (`NPC.cs:1808`/`:1835`) inherit the remix override.
        let remix = ctx
            .world
            .seeds
            .contains(tr_core::seeds::SeedFlags::REMIX);
        if chosen.is_ocean
            && (!spawn_friendly
                || (!ctx.world.saved_angler
                    && !ctx
                        .moon_npc_counts
                        .contains(&NpcKind::SleepingAngler.cs_id())))
        {
            let spawn_ty = y / 16;
            let solid = |ty: i32| {
                ctx.world.tile(x, ty).is_some_and(|t| {
                    t.active()
                        && !t.inactive()
                        && tr_core::tiledata::TILE_SOLID.has(t.kind)
                        && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
                        && !t.half_brick()
                        && t.slope() == 0
                })
            };
            // `:1003` — `xRange`: the column inside the player's safe X band
            // (the `FindSpawnTile` out-param the C# threads into the arm).
            let (_, safe_area) = get_spawn_area(ctx);
            let x_range = x >= safe_area.left && x < safe_area.right;
            // `:1808-1832` — the sleeping-angler rescue: the first air
            // pocket in the 50 rows above, above `worldSurface - 10` (or
            // any remix depth).
            let mut flag8 = false;
            if !ctx.world.saved_angler
                && !ctx
                    .moon_npc_counts
                    .contains(&NpcKind::SleepingAngler.cs_id())
                && ((spawn_ty as f64) < ctx.world.world_surface - 10.0 || remix)
            {
                let mut num14 = -1;
                let mut num15 = spawn_ty - 1;
                while num15 > spawn_ty - 50 {
                    let no_liquid = ctx.world.tile(x, num15).is_some_and(|t| t.liquid == 0);
                    if no_liquid && !solid(num15) && !solid(num15 + 1) && !solid(num15 + 2) {
                        num14 = num15 + 2;
                        break;
                    }
                    num15 -= 1;
                }
                if num14 > spawn_ty {
                    num14 = spawn_ty;
                }
                if num14 > 0 && !x_range {
                    flag8 = true;
                    if let Some(n) =
                        Npc::spawn_caster(ctx.world, x, num14, NpcKind::SleepingAngler)
                    {
                        return Some(n);
                    }
                }
            }
            if flag8 || x_range {
                return None;
            }
            // `:1833-1861` — the second air-pocket scan (num16 / num17).
            let mut num16 = -1;
            let mut num17 = -1;
            if ((spawn_ty as f64) < ctx.world.world_surface || remix) && spawn_ty > 50 {
                let mut num18 = spawn_ty - 1;
                while num18 > spawn_ty - 50 {
                    let no_liquid = ctx.world.tile(x, num18).is_some_and(|t| t.liquid == 0);
                    if no_liquid && !solid(num18) && !solid(num18 + 1) && !solid(num18 + 2) {
                        num16 = num18 + 2;
                        // `:1842-1845`: the deeper pocket needs free rows and
                        // no player-built wall two tiles below.
                        if !solid(num16 + 1)
                            && !solid(num16 + 2)
                            && !ctx
                                .world
                                .tile(x, num16 + 2)
                                .is_some_and(|t| tr_core::edit::wall_house(t.wall))
                        {
                            num17 = num16 + 2;
                        }
                        // `:1846-1849`: a house wall at the pocket row voids it.
                        if ctx
                            .world
                            .tile(x, num16)
                            .is_some_and(|t| tr_core::edit::wall_house(t.wall))
                        {
                            num16 = -1;
                        }
                        break;
                    }
                    num18 -= 1;
                }
                if num16 > spawn_ty {
                    num16 = spawn_ty;
                }
                if num17 > spawn_ty {
                    num17 = spawn_ty;
                }
            }
            // `:1862-1865` — the Seagull (602).
            if num16 > 0 && !x_range && rng.next_max(10) == 0 {
                return Npc::spawn_caster(ctx.world, x, num16, NpcKind::Seagull);
            }
            // `:1866-1872` — the Shark (65), then hardmode's Orca (692).
            if rng.next_max(shark_spawn_chance) == 0 {
                return Npc::spawn_swimmer(ctx.world, x, spawn_ty, NpcKind::Shark);
            }
            if ctx.flags.hard_mode && rng.next_max(shark_spawn_chance) == 0 {
                return Npc::spawn_swimmer(ctx.world, x, spawn_ty, NpcKind::Orca);
            }
            // `:1874-1917` — the ocean-critter branch: `Next(4)` picks
            // 625 / 615 / (627|626) / 688; only the first two need the
            // pocket row, the last two fall back to the spawn row.
            if rng.next_max(10) == 0 {
                let num19 = rng.next_max(4);
                if num19 == 0 && num16 > 0 {
                    return Npc::spawn_caster(ctx.world, x, num16, NpcKind::SeaTurtle);
                }
                if num19 == 1 && num17 > 0 {
                    return Npc::spawn_caster(ctx.world, x, num17, NpcKind::Dolphin);
                }
                match num19 {
                    2 => {
                        let num21 = if num17 > 0 { num17 } else { spawn_ty };
                        let kind = if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
                            NpcKind::GoldSeahorse // `goldCritterChance` = 400 (`:6061`)
                        } else {
                            NpcKind::Seahorse
                        };
                        return Npc::spawn_caster(ctx.world, x, num21, kind);
                    }
                    3 => {
                        let num20 = if num17 > 0 { num17 } else { spawn_ty };
                        return Npc::spawn_caster(ctx.world, x, num20, NpcKind::Pufferfish);
                    }
                    // `case 0`/`case 1` with a void pocket spawn nothing and
                    // end the arm (the C# switch has no default body).
                    _ => return None,
                }
            }
            // `:1918-1933` — the SeaSnail/Squid/Crab/PinkJellyfish tail.
            if rng.next_max(40) == 0 {
                return Npc::spawn_swimmer(ctx.world, x, spawn_ty, NpcKind::SeaSnail);
            }
            if rng.next_max(18) == 0 {
                return Npc::spawn_swimmer(ctx.world, x, spawn_ty, NpcKind::Squid);
            }
            if rng.next_max(3) == 0 {
                return Npc::spawn_swimmer(ctx.world, x, spawn_ty, NpcKind::Crab);
            }
            return Npc::spawn_swimmer(ctx.world, x, spawn_ty, NpcKind::PinkJellyfish);
        }
        // The Piranha arm (`:1929`): `!spawnFriendly && waterTile &&
        // ((deeperThanRockLayer && Next(2) == 0) || mud floor 60)` — the
        // `waterTile` gate is the enclosing water ladder; the town block's
        // `spawnFriendly` carry-out short-circuits before the draw.
        if !spawn_friendly
            && ((deeper_than_rock_layer && rng.next_max(2) == 0) || tile_kind == 60)
        {
            // The mud-critter post-gate (`:1942-1979`): the tile-60 surface
            // day hit opens the air-pocket scan and its own spawn ladder; when
            // that ladder's gate passes (`flag9`) the jellyfish/piranha tail
            // below is skipped.
            if tile_kind == 60 && surface && y / 16 > 50 && rng.next_max(3) == 0 && day_time {
                let spawn_ty = y / 16;
                let solid = |ty: i32| {
                    ctx.world.tile(x, ty).is_some_and(|t| {
                        t.active()
                            && !t.inactive()
                            && tr_core::tiledata::TILE_SOLID.has(t.kind)
                            && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
                            && !t.half_brick()
                            && t.slope() == 0
                    })
                };
                // `:1944-1961`: the first air pocket within 50 tiles above.
                let mut num22 = -1;
                let mut num23 = spawn_ty - 1;
                while num23 > spawn_ty - 50 {
                    let no_liquid = ctx.world.tile(x, num23).is_some_and(|t| t.liquid == 0);
                    if no_liquid && !solid(num23) && !solid(num23 + 1) && !solid(num23 + 2) {
                        num22 = num23 + 2;
                        break;
                    }
                    num23 -= 1;
                }
                if num22 > spawn_ty {
                    num22 = spawn_ty;
                }
                // `xRange` = inside the player's safe area (`:1003`).
                let (_, safe_area) = get_spawn_area(ctx);
                let x_range = x >= safe_area.left && x < safe_area.right;
                if num22 > 0 && !x_range {
                    // `:1964-1968`: the Bug Net critter 617 (TurtleJungle).
                    if rng.next_max(4) == 0 {
                        return Npc::spawn_caster(ctx.world, x, num22, NpcKind::TurtleJungle);
                    }
                    // `:1965-1979`: `!flag && !raining` (`flag` is the wind
                    // gate, `:1294`) spawns `Next(1, 4)` gold/plain water
                    // striders (1..3: 613/612) at `num22 * 16 - 16`.
                    if !wind_flag(ctx.world) && !raining {
                        return spawn_water_strider_pack(ctx, rng, x, num22, extras);
                    }
                    // `flag9` owns the attempt — no jellyfish/piranha spawn.
                    return None;
                }
            }
            // `:1983-1993` (`!flag9`): the hardmode `Next(3) > 0` Angler Fish
            // (102), else the Piranha (58). The pre-fix port returned the
            // Green Jellyfish (103), which belongs to the `:1997-1999` arm.
            if ctx.flags.hard_mode && rng.next_max(3) > 0 {
                return Npc::spawn_swimmer(ctx.world, x, y / 16, NpcKind::AnglerFish);
            }
            return Npc::spawn_swimmer(ctx.world, x, y / 16, NpcKind::Piranha);
        }
        // The underground fish (`:1995-2004`): `!spawnFriendly && waterTile &&
        // spawnTileY > worldSurface && Next(3) == 0`; the hit splits
        // `hardMode && Next(3) > 0` → the Green Jellyfish (103), else the
        // Blue Jellyfish (63). The pre-fix port dropped the `!spawnFriendly`
        // gate and both jellyfish kinds (mapped everything to Goldfish).
        if !spawn_friendly
            && (y as f64 / 16.0) > ctx.world.world_surface
            && rng.next_max(3) == 0
        {
            if ctx.flags.hard_mode && rng.next_max(3) > 0 {
                return Npc::spawn_swimmer(ctx.world, x, y / 16, NpcKind::GreenJellyfish);
            }
            return Npc::spawn_swimmer(ctx.world, x, y / 16, NpcKind::BlueJellyfish);
        }
        // The water critter arm (`NPC.cs:2006-2092`): `waterTile &&
        // Next(4) == 0 && (inland x || y > worldSurface + 50)`; then corrupt
        // 57 / crimson 465, the surface critter ladder (`:2016-2080` —
        // `Next(3) != 0` BEFORE the `Main.dayTime` term, the air-pocket scan
        // and the 616 / 613|612 / 608 / 362|364 branches) and the
        // `:2068-2092` fallback chain (beach 607 / `RollLuck(goldCritterChance)`
        // 592 else 55). The pre-fix port tested dayTime before Next(3), drew
        // only Next(2) for the ducks and never spawned the Gold Goldfish (592).
        if rng.next_max(4) == 0
            && ((x > 250 && x < ctx.world.width - 250)
                || (y as f64 / 16.0) > ctx.world.world_surface + 50.0)
        {
            // A03-0033 / `NPC.cs:2008-2015`: `if (ZoneCorrupt) 57; else if
            // (ZoneCrimson) 465;` — the explicit flag, not the `zone_evil`
            // fold (both zones can be true; corrupt wins).
            if ctx.flags.zone_corrupt {
                return Npc::spawn_swimmer(ctx.world, x, y / 16, NpcKind::CorruptGoldfish);
            }
            if ctx.flags.zone_crimson {
                return Npc::spawn_swimmer(ctx.world, x, y / 16, NpcKind::CrimsonGoldfish);
            }
            let spawn_ty = y / 16;
            // `:2016`: the `Next(3)` draw sits BEFORE the `Main.dayTime`
            // operand (the C# short-circuit order; a night surface water
            // tile still consumes the draw).
            if (spawn_ty as f64) < ctx.world.world_surface
                && spawn_ty > 50
                && rng.next_max(3) != 0
                && day_time
            {
                let solid = |ty: i32| {
                    ctx.world.tile(x, ty).is_some_and(|t| {
                        t.active()
                            && !t.inactive()
                            && tr_core::tiledata::TILE_SOLID.has(t.kind)
                            && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
                            && !t.half_brick()
                            && t.slope() == 0
                    })
                };
                // `:2018-2030`: the first air pocket within 50 tiles above.
                let mut num25 = -1;
                let mut num26 = spawn_ty - 1;
                while num26 > spawn_ty - 50 {
                    let no_liquid = ctx.world.tile(x, num26).is_some_and(|t| t.liquid == 0);
                    if no_liquid && !solid(num26) && !solid(num26 + 1) && !solid(num26 + 2) {
                        num25 = num26 + 2;
                        break;
                    }
                    num26 -= 1;
                }
                if num25 > spawn_ty {
                    num25 = spawn_ty;
                }
                let (_, safe_area) = get_spawn_area(ctx);
                let x_range = x >= safe_area.left && x < safe_area.right;
                if num25 > 0 && !x_range {
                    // `:2033-2036`: `Next(5)` then the grass/hallow tile pair.
                    if rng.next_max(5) == 0 && matches!(tile_kind, 2 | 477) {
                        return Npc::spawn_caster(ctx.world, x, num25, NpcKind::Turtle);
                    }
                    if tile_kind == 53 {
                        // `:2037-2058`: the beach sand arm — `Next(2) == 0`
                        // with the wind/rain gate spawns the 1..3 striders
                        // (`GoldWaterStrider` 613 / `WaterStrider` 612), else
                        // the Grebe (608).
                        if rng.next_max(2) == 0
                            && !wind_flag(ctx.world)
                            && !raining
                        {
                            return spawn_water_strider_pack(ctx, rng, x, num25, extras);
                        }
                        return Npc::spawn_caster(ctx.world, x, num25, NpcKind::Grebe);
                    }
                    // `:2059-2066`: the 362/364 waterfowl pick.
                    if rng.next_max(2) == 0 {
                        return Npc::spawn_swimmer(ctx.world, x, num25, NpcKind::Duck);
                    }
                    return Npc::spawn_swimmer(ctx.world, x, num25, NpcKind::DuckWhite);
                }
                // `:2068-2079`: the fallback chain (void pocket / xRange).
                // `SpawnNPC(spawnTileX * 16 + 8, num25 * 16, 607)`: the row is
                // the scanned air-pocket row `num25` (literally, even when
                // the pocket stayed -1), not `spawnTileY`.
                if tile_kind == 53 && x > 380 && x < ctx.world.width - 380 {
                    return Npc::spawn_swimmer(ctx.world, x, num25, NpcKind::Pupfish);
                }
                if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
                    return Npc::spawn_swimmer(ctx.world, x, spawn_ty, NpcKind::GoldGoldfish);
                }
                return Npc::spawn_swimmer(ctx.world, x, spawn_ty, NpcKind::Goldfish);
            }
            // `:2081-2092`: the non-critter tail.
            if tile_kind == 53 && x > 380 && x < ctx.world.width - 380 {
                return Npc::spawn_swimmer(ctx.world, x, spawn_ty, NpcKind::Pupfish);
            }
            if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
                return Npc::spawn_swimmer(ctx.world, x, spawn_ty, NpcKind::GoldGoldfish);
            }
            return Npc::spawn_swimmer(ctx.world, x, spawn_ty, NpcKind::Goldfish);
        }
        // The missed water rolls fall through to the dry ladder (the
        // vanilla's remaining water arms — the sand-crab/beach chains —
        // map to the port's closest kinds there).
    }
    // `NPC.cs:1935-1938` — the dry-beach Sleeping Angler rescue: a sibling
    // else-if between the ocean arm (`:1805-1934`) and the Piranha arm
    // (`:1939`): `!waterTile && !savedAngler && !AnyNPCs(376) && (x <
    // beachDistance || x > maxTilesX - beachDistance) && tileSand[tileType] &&
    // (spawnTileY < worldSurface || remixWorld)` → 376 at the spawn tile.
    if !water_tile_now
        && !ctx.world.saved_angler
        && !ctx
            .moon_npc_counts
            .contains(&NpcKind::SleepingAngler.cs_id())
        && (x < 380 || x > ctx.world.width - 380)
        && matches!(tile_kind, 53 | 112 | 116 | 234)
        && (((y / 16) as f64) < ctx.world.world_surface
            || ctx
                .world
                .seeds
                .contains(tr_core::seeds::SeedFlags::REMIX))
    {
        return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::SleepingAngler);
    }
    // ---- the bound-NPC rolls (`NPC.cs:2094-2105`) ---- the C# `else if`
    // siblings AFTER the water ladder (`:2093`) and BEFORE the
    // `spawnFriendly` block (`:2106`), the ZoneDungeon arm (`:2636`) and
    // the depth chain: they draw on any dry `deeperThanRockLayer` tile,
    // whatever the following ladder would pick. The pre-fix port kept them
    // in the deep-cavern tail, so the draws only ran after the
    // worm/piranha/digger ladder.
    let underworld_depth = (y as f64 / 16.0) > ctx.world.height as f64 - 190.0;
    // The bound Goblin Tinkerer (`NPC.cs:2094`): the draw is
    // `NPC.downedGoblins && RollLuck(20) == 0`; the `!savedGoblin` /
    // `!AnyNPCs(105)` gates follow it. The pre-fix port gated the DRAW on
    // `bound_goblin_ok` (which folds those gates), so a save that already
    // had the Tinkerer consumed no draw. W4-f32: the real `Luck.RollLuck`.
    if ctx.world.downed_goblins {
        let goblin_hit = tr_core::loot::roll_luck(rng, ctx.luck, 20) == 0;
        if goblin_hit
            && !ctx.world.saved_goblin
            && ctx.bound_goblin_ok
            && !underworld_depth
            && deeper_than_rock_layer
            && (y as f64 / 16.0) < ctx.world.height as f64 - 210.0
            && !(water_tile_probe())
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::BoundGoblin);
        }
    }
    // The bound Wizard (`NPC.cs:2098`): `hardMode && RollLuck(20) == 0`
    // then `!savedWizard` / `!AnyNPCs(106)` / the depth gates.
    if ctx.flags.hard_mode {
        let wizard_hit = tr_core::loot::roll_luck(rng, ctx.luck, 20) == 0;
        if wizard_hit
            && !ctx.world.saved_wizard
            && ctx.bound_wizard_ok
            && !underworld_depth
            && deeper_than_rock_layer
            && (y as f64 / 16.0) < ctx.world.height as f64 - 210.0
            && !(water_tile_probe())
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::BoundWizard);
        }
    }
    // `:2102-2104`: the bound Town Slime (685) — `downedBoss3 &&
    // RollLuck(20) == 0` then `!waterTile`, the deeper-than-rock and
    // `< maxTilesY - 210` depth gates, `!unlockedSlimeOldSpawn` and
    // `!AnyNPCs(685)`. The pre-fix port duplicated the Dungeon Mechanic
    // here instead (its C# arm is the ZoneDungeon band above) and dropped
    // the unlock/roster gates.
    if ctx.flags.downed_boss3 {
        let slime_hit = tr_core::loot::roll_luck(rng, ctx.luck, 20) == 0;
        if slime_hit
            && !underworld_depth
            && deeper_than_rock_layer
            && (y as f64 / 16.0) < ctx.world.height as f64 - 210.0
            && !(water_tile_probe())
            && !ctx.world.unlocked_slime_old_spawn
            && !ctx
                .moon_npc_counts
                .contains(&NpcKind::BoundTownSlimeOld.cs_id())
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::BoundTownSlimeOld);
        }
    }
    // The `else if (this.spawnFriendly)` block (`NPC.cs:2106-2635`): the
    // town-friendly critter arms spawn their critters and RETURN — they
    // never reach the dungeon/surface/underground ladders. c2338 ports the
    // `:2106-2331` head (graveyard, beach, cattail and water critter arms);
    // the dry-tile `switch (tileType)` (`:2333-2635`) below carries the
    // grass/hallow critter/bird bands (c21342/c21343), the mud-tile frog
    // arm and the tile-switch fallbacks.
    if spawn_friendly {
        let spawn_ty = y / 16;
        let (_, safe_area) = get_spawn_area(ctx);
        let x_range = x >= safe_area.left && x < safe_area.right;
        let water_tile = water_tile_probe();
        let remix = ctx.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
        let solid = |ty: i32| {
            ctx.world.tile(x, ty).is_some_and(|t| {
                t.active()
                    && !t.inactive()
                    && tr_core::tiledata::TILE_SOLID.has(t.kind)
                    && !tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
                    && !t.half_brick()
                    && t.slope() == 0
            })
        };
        // `:2108-2122`: the graveyard critter pair (`!waterTile`): Maggot
        // (606) / Rat (610) on `Next(2)`; a water tile skips the pair and
        // returns.
        if ctx.flags.zone_graveyard {
            if water_tile {
                return None;
            }
            let kind = if rng.next_max(2) == 0 {
                NpcKind::Maggot // 606
            } else {
                NpcKind::Rat // 610
            };
            return Npc::spawn_caster(ctx.world, x, spawn_ty, kind);
        }
        // `:2123-2206`: the beach arm (`!xRange && isBeach`).
        // `isBeach` = `spawnTileY <= worldSurface && (x < beachDistance ||
        // x > maxTilesX - beachDistance)`, `beachDistance` = 380
        // (`WorldGen.cs:86914`).
        let is_beach = chosen.is_beach;
        if !x_range && is_beach {
            if !water_tile {
                return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Seagull); // 602
            }
            // `:2127-2151`: the two air pockets above the water tile.
            let mut num28 = -1;
            let mut num29 = -1;
            if ((spawn_ty as f64) < ctx.world.world_surface || remix) && spawn_ty > 50 {
                let mut num30 = spawn_ty - 1;
                while num30 > spawn_ty - 50 {
                    let no_liquid = ctx.world.tile(x, num30).is_some_and(|t| t.liquid == 0);
                    if no_liquid && !solid(num30) && !solid(num30 + 1) && !solid(num30 + 2) {
                        num28 = num30 + 2;
                        if !solid(num28 + 1) && !solid(num28 + 2) {
                            num29 = num28 + 2;
                        }
                        break;
                    }
                    num30 -= 1;
                }
                if num28 > spawn_ty {
                    num28 = spawn_ty;
                }
                if num29 > spawn_ty {
                    num29 = spawn_ty;
                }
            }
            if rng.next_max(2) == 0 {
                let num31 = rng.next_max(4);
                if num31 == 0 && num28 > 0 {
                    return Npc::spawn_caster(ctx.world, x, num28, NpcKind::SeaTurtle); // 625
                }
                if num31 == 1 && num29 > 0 {
                    return Npc::spawn_caster(ctx.world, x, num29, NpcKind::Dolphin); // 615
                }
                match num31 {
                    2 => {
                        let num33 = if num29 > 0 { num29 } else { spawn_ty };
                        let kind = if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
                            NpcKind::GoldSeahorse // 627
                        } else {
                            NpcKind::Seahorse // 626
                        };
                        return Npc::spawn_caster(ctx.world, x, num33, kind);
                    }
                    3 => {
                        let num32 = if num29 > 0 { num29 } else { spawn_ty };
                        return Npc::spawn_caster(ctx.world, x, num32, NpcKind::Pufferfish); // 688
                    }
                    _ => return None,
                }
            } else if num28 > 0 && !x_range {
                return Npc::spawn_caster(ctx.world, x, num28, NpcKind::Seagull); // 602
            }
            return None;
        }
        // `:2207-2226`: the cattail arm (surface water-edge tiles, windy/rain
        // gates, then `FindCattailTop`'s reservoir scan). The single-`Npc`
        // return spawns the first dragonfly and consumes the two `Next(3)`
        // extra gates (plus their `RollDragonflyType` picks) in order.
        let cattail = if matches!(tile_kind, 2 | 477 | 53)
            && !too_windy_for_butterflies(ctx.world)
            && raining
            && day_time
            && rng.next_max(2) == 0
            && ((spawn_ty as f64) <= ctx.world.world_surface || remix)
        {
            find_cattail_top(ctx.world, rng, x, spawn_ty)
        } else {
            None
        };
        if let Some((cattail_x, cattail_y)) = cattail {
            let first = if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
                NpcKind::GoldDragonfly // 601
            } else {
                roll_dragonfly_type(rng, tile_kind)
            };
            // A03-0004 / `NPC.cs:2209-2224`: the primary `SpawnNPC` runs its
            // `NewNPC` For-the-Worthy `Next(3)` BEFORE the two extra gates.
            let spawned = Npc::spawn_caster(ctx.world, cattail_x, cattail_y, first)
                .map(|n| new_npc_for_the_worthy(ctx, rng, n));
            *primary_ftw_done = spawned.is_some();
            // `:2217-2224`: the two extra dragonflies: `cattailX * 16 + 8 -/+ 16`
            // (tile `cattail_x -/+ 1`), `cattailY * 16`; each SpawnNPC also
            // consumes `NewNPC`'s For-the-Worthy `Next(3)`.
            if rng.next_max(3) == 0 {
                let kind = roll_dragonfly_type(rng, tile_kind);
                if let Some(extra) = Npc::spawn_caster(ctx.world, cattail_x - 1, cattail_y, kind) {
                    if ctx
                        .world
                        .seeds
                        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
                    {
                        let _ = rng.next_max(3);
                    }
                    extras.push(extra);
                }
            }
            if rng.next_max(3) == 0 {
                let kind = roll_dragonfly_type(rng, tile_kind);
                if let Some(extra) = Npc::spawn_caster(ctx.world, cattail_x + 1, cattail_y, kind) {
                    if ctx
                        .world
                        .seeds
                        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
                    {
                        let _ = rng.next_max(3);
                    }
                    extras.push(extra);
                }
            }
            return spawned;
        }
        // `:2227-2332`: the water arm (`surfaceSpawn && spawnTileY > 50 &&
        // Next(3) != 0 && dayTime` then the air pocket, else the tile-53 /
        // gold-critter / Goldfish fallback).
        if water_tile {
            if surface && spawn_ty > 50 && rng.next_max(3) != 0 && day_time {
                // `:2231-2243`: the first air pocket within 50 tiles above.
                let mut num34 = -1;
                let mut num35 = spawn_ty - 1;
                while num35 > spawn_ty - 50 {
                    let no_liquid = ctx.world.tile(x, num35).is_some_and(|t| t.liquid == 0);
                    if no_liquid && !solid(num35) && !solid(num35 + 1) && !solid(num35 + 2) {
                        num34 = num35 + 2;
                        break;
                    }
                    num35 -= 1;
                }
                if num34 > spawn_ty {
                    num34 = spawn_ty;
                }
                if num34 > 0 && !x_range {
                    match tile_kind {
                        60 => {
                            if rng.next_max(3) != 0 && !wind_flag(ctx.world) && !raining {
                                // `:2249-2262`: 1..3 striders (Gold 613 /
                                // Water 612) at `num34 * 16 - 16`.
                                return spawn_water_strider_pack(ctx, rng, x, num34, extras);
                            }
                            return Npc::spawn_caster(ctx.world, x, num34, NpcKind::TurtleJungle); // 617
                        }
                        53 => {
                            if rng.next_max(3) != 0 && !wind_flag(ctx.world) && !raining {
                                // `:2270-2283`: the sand striders loop.
                                return spawn_water_strider_pack(ctx, rng, x, num34, extras);
                            }
                            return Npc::spawn_caster(ctx.world, x, num34, NpcKind::Grebe); // 608
                        }
                        _ => {
                            // `:2290-2302`: `Next(5) == 0 && (tileType == 2 ||
                            // 477)` → Turtle (616), else `Next(2)` → Duck
                            // (362) / DuckWhite (364).
                            if rng.next_max(5) == 0 && matches!(tile_kind, 2 | 477) {
                                return Npc::spawn_caster(ctx.world, x, num34, NpcKind::Turtle); // 616
                            }
                            if rng.next_max(2) == 0 {
                                return Npc::spawn_caster(ctx.world, x, num34, NpcKind::Duck); // 362
                            }
                            return Npc::spawn_caster(ctx.world, x, num34, NpcKind::DuckWhite); // 364
                        }
                    }
                } else if tile_kind == 53 && x > 380 && x < ctx.world.width - 380 {
                    return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Pupfish); // 607
                } else if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
                    return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::GoldGoldfish); // 592
                }
                return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Goldfish); // 55
            }
            if tile_kind == 53 && x > 380 && x < ctx.world.width - 380 {
                return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Pupfish); // 607
            }
            if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
                return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::GoldGoldfish); // 592
            }
            return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Goldfish); // 55
        }
        // `:2333-2635`: the dry-tile friendly `switch (tileType)` (c21342 /
        // c21343). Every arm SPAWNS via `SpawnNPC(spawnTileX*16+8,
        // spawnTileY*16, id)`; the C# `break` ends the switch and the block
        // returns the spawn in C# order (`extras` ahead of the primary) —
        // the terminal `None` keeps a friendly attempt from falling through
        // into the enemy ladders.
        match tile_kind {
            147 | 161 => {
                // `:2335-2345`: `Next(2) == 0` → 148 Penguin / 149 PenguinBlack.
                let id = if rng.next_max(2) == 0 { 148 } else { 149 };
                return spawn_net_id(ctx, x, spawn_ty, id);
            }
            60 => {
                // `:2346-2372`: `dayTime && Next(3) != 0` → `Next(5)` →
                // 671-675 (the macaw/cockatiel pick), else `SpawnFrog`.
                if day_time && rng.next_max(3) != 0 {
                    let id = 671 + rng.next_max(5);
                    return spawn_net_id(ctx, x, spawn_ty, id);
                }
                return spawn_frog(ctx, rng, x, spawn_ty);
            }
            53 => {
                // `:2373-2375`: `Next(366, 368)` → 366/367 (scorpions).
                let id = rng.next_range(366, 368);
                return spawn_net_id(ctx, x, spawn_ty, id);
            }
            _ => {}
        }
        // `:2376-2381`: `default: if (!((double)spawnTileY >
        // Main.worldSurface)) break; goto case 2;` — the grass/hallow tile
        // kinds run the case-2 block directly; the other types only when
        // below the surface line.
        if !matches!(tile_kind, 2 | 109 | 477 | 492)
            && !((spawn_ty as f64) > ctx.world.world_surface)
        {
            return None;
        }
        // `case 2: case 109: case 477: case 492:` (`:2382-2633`).
        {
            // `:2387`: `bool flag10 = surfaceSpawn;` — gates the SPAWN of
            // each band, not its gate draw (the C# `&` checks both sides).
            let flag10 = surface;
            let gold_chance = 400; // `goldCritterChance` (`NPC.cs:6061`)
            let too_windy = too_windy_for_butterflies(ctx.world);
            // `:2388-2415`: the rain ladder (`raining && spawnTileY <=
            // Main.UnderworldLayer`) — every branch breaks out of the case.
            if raining && spawn_ty <= UNDERWORLD_LAYER(ctx.world.height) {
                if deeper_than_rock_layer && rng.next_max(5) == 0 {
                    let id = gem_squirrel_to_spawn(rng);
                    return spawn_net_id(ctx, x, spawn_ty, id);
                }
                if deeper_than_rock_layer && rng.next_max(5) == 0 {
                    let id = gem_bunny_to_spawn(rng);
                    return spawn_net_id(ctx, x, spawn_ty, id);
                }
                if tr_core::loot::roll_luck(rng, ctx.luck, gold_chance) == 0 {
                    return spawn_net_id(ctx, x, spawn_ty, 448); // GoldWorm
                }
                if rng.next_max(3) != 0 {
                    return spawn_net_id(ctx, x, spawn_ty, 357); // Worm
                }
                if tr_core::loot::roll_luck(rng, ctx.luck, gold_chance) == 0 {
                    return spawn_net_id(ctx, x, spawn_ty, 593); // GoldGoldfishWalker
                }
                return spawn_net_id(ctx, x, spawn_ty, 230); // GoldfishWalker
            }
            // `:2416-2420`: `((!dayTime && numClouds <= 55 && cloudBGActive
            // == 0f && starfallBoost > 3f) & flag10) && RollLuck(2) == 0` →
            // 484 EnchantedNightcrawler.
            if !day_time
                && ctx.world.num_clouds <= 55
                && ctx.world.cloud_bg_active == 0
                && ctx.world.starfall_boost > 3.0
                && flag10
                && tr_core::loot::roll_luck(rng, ctx.luck, 2) == 0
            {
                return spawn_net_id(ctx, x, spawn_ty, 484);
            }
            // `:2421-2446`: `(!tooWindyForButterflies && !dayTime &&
            // Next(fireFlyFriendly) == 0) & flag10` → 355 Firefly (358
            // LightningBug on tile 109) + four `Next(fireFlyMultiple)` extras
            // at the ±16 px neighbours.
            if !too_windy
                && !day_time
                && rng.next_max(ctx.world.firefly_friendly) == 0
                && flag10
            {
                let id = if tile_kind == 109 { 358 } else { 355 };
                // A03-0004 / `NPC.cs:2428-2444`: the primary `SpawnNPC` (and
                // its `NewNPC` For-the-Worthy `Next(3)`) runs BEFORE the four
                // `Next(fireFlyMultiple)` extra gates.
                let primary = spawn_primary_with_ftw(ctx, rng, x, spawn_ty, id, primary_ftw_done);
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    if rng.next_max(ctx.world.firefly_multiple) == 0 {
                        if let Some(extra) = spawn_net_id(ctx, x + dx, spawn_ty + dy, id) {
                            if ctx
                                .world
                                .seeds
                                .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
                            {
                                let _ = rng.next_max(3);
                            }
                            extras.push(extra);
                        }
                    }
                }
                return primary;
            }
            // The bird bands + stinkbug/butterfly/windy, in C# order
            // (`:2447-2563`). The `BirdSpawnGates` helpers carry the exact
            // gate/pick draw order for the owl (689/611), day-bird
            // (442/297/298/74) and anytime (442/297/298/74) bands.
            let bird_gates = BirdSpawnGates {
                surface: flag10,
                day_time,
                time: ctx.world.time,
                raining,
                zone_jungle: ctx.flags.zone_jungle,
                zone_evil: ctx.flags.zone_crimson || ctx.flags.zone_corrupt,
                luck: ctx.luck,
            };
            // `:2447-2457`: the owl band — `(!raining && !dayTime &&
            // Next(5) == 0) & flag10` → RollBadLuckExtreme(100) → 689 mimic /
            // 611 owl.
            if let Some(mimic) = bird_spawn_owl_pick(&bird_gates, rng) {
                let id = if mimic { 689 } else { 611 };
                return spawn_net_id(ctx, x, spawn_ty, id);
            }
            // `:2459-2480`: the day-bird band — `(dayTime && time < 18000.0
            // && Next(3) != 0) & flag10` → Next(4) + RollLuck(400) → 442 /
            // 297 / 298 / 74.
            if let Some(id) = bird_spawn_day_pick(&bird_gates, rng) {
                return spawn_net_id(ctx, x, spawn_ty, id);
            }
            // `:2481-2492`: `(!tooWindyForButterflies && !raining && dayTime
            // && Next(stinkBugChance) == 0) & flag10` → 669 Stinkbug + two
            // `Next(4)` neighbours at `±16` px.
            if !too_windy
                && !raining
                && day_time
                && rng.next_max(ctx.world.stink_bug_chance) == 0
                && flag10
            {
                // A03-0004 / `NPC.cs:2483-2491`: the primary 669 `SpawnNPC`
                // (with its `NewNPC` For-the-Worthy `Next(3)`) runs BEFORE the
                // two `Next(4)` extra gates.
                let primary = spawn_primary_with_ftw(ctx, rng, x, spawn_ty, 669, primary_ftw_done);
                for dx in [-1, 1] {
                    if rng.next_max(4) == 0 {
                        if let Some(extra) = spawn_net_id(ctx, x + dx, spawn_ty, 669) {
                            if ctx
                                .world
                                .seeds
                                .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
                            {
                                let _ = rng.next_max(3);
                            }
                            extras.push(extra);
                        }
                    }
                }
                return primary;
            }
            // `:2494-2512`: `(!tooWindyForButterflies && !raining &&
            // dayTime && Next(butterflyChance) == 0) & flag10` →
            // RollLuck(400) → 444 GoldButterfly / 356 Butterfly + two
            // `Next(4)` 356 neighbours.
            if !too_windy
                && !raining
                && day_time
                && rng.next_max(ctx.world.butterfly_chance) == 0
                && flag10
            {
                let first = if tr_core::loot::roll_luck(rng, ctx.luck, gold_chance) == 0 {
                    444
                } else {
                    356
                };
                // A03-0004 / `NPC.cs:2496-2511`: the primary 444/356 `SpawnNPC`
                // (with its `NewNPC` For-the-Worthy `Next(3)`) runs BEFORE the
                // two `Next(4)` 356 extra gates.
                let primary =
                    spawn_primary_with_ftw(ctx, rng, x, spawn_ty, first, primary_ftw_done);
                for dx in [-1, 1] {
                    if rng.next_max(4) == 0 {
                        if let Some(extra) = spawn_net_id(ctx, x + dx, spawn_ty, 356) {
                            if ctx
                                .world
                                .seeds
                                .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
                            {
                                let _ = rng.next_max(3);
                            }
                            extras.push(extra);
                        }
                    }
                }
                return primary;
            }
            // `:2514-2540`: `(tooWindyForButterflies && !raining && dayTime
            // && Next(butterflyChance / 2) == 0) & flag10` → RollLuck(400) →
            // 605 GoldLadyBug / 604 LadyBug, then four `Next(3)!=0` /
            // `Next(2)==0` / `Next(3)==0` / `Next(4)==0` 604 extras at the
            // spawn tile.
            if too_windy
                && !raining
                && day_time
                && rng.next_max(ctx.world.butterfly_chance / 2) == 0
                && flag10
            {
                let first = if tr_core::loot::roll_luck(rng, ctx.luck, gold_chance) == 0 {
                    605
                } else {
                    604
                };
                // A03-0004 / `NPC.cs:2516-2539`: the primary 605/604 `SpawnNPC`
                // (with its `NewNPC` For-the-Worthy `Next(3)`) runs BEFORE the
                // four extra gates.
                let primary =
                    spawn_primary_with_ftw(ctx, rng, x, spawn_ty, first, primary_ftw_done);
                let ladybug_extra = |rng: &mut UnifiedRandom, extras: &mut Vec<Npc>| {
                    if let Some(extra) = spawn_net_id(ctx, x, spawn_ty, 604) {
                        if ctx
                            .world
                            .seeds
                            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
                        {
                            let _ = rng.next_max(3);
                        }
                        extras.push(extra);
                    }
                };
                if rng.next_max(3) != 0 {
                    ladybug_extra(rng, extras);
                }
                if rng.next_max(2) == 0 {
                    ladybug_extra(rng, extras);
                }
                if rng.next_max(3) == 0 {
                    ladybug_extra(rng, extras);
                }
                if rng.next_max(4) == 0 {
                    ladybug_extra(rng, extras);
                }
                return primary;
            }
            // `:2542-2563`: the anytime bird band — `(Next(2) == 0) & flag10`
            // → Next(4) + RollLuck(400) → 442 / 297 / 298 / 74. The rain
            // break (`:2388`/`:2414`) already returned above, so the helper's
            // rain early-out is fed `raining: false` — C# draws this band
            // regardless of rain when `spawnTileY > UnderworldLayer`.
            let anytime_gates = BirdSpawnGates {
                raining: false,
                ..bird_gates
            };
            if let Some(id) = bird_spawn_anytime_pick(&anytime_gates, rng) {
                return spawn_net_id(ctx, x, spawn_ty, id);
            }
            // `:2564-2632`: the flag11 depth tail.
            let flag11 = if remix {
                (spawn_ty as f64) > ctx.world.world_surface
                    && (spawn_ty as f64) < ctx.world.rock_layer
            } else {
                (spawn_ty as f64) >= ctx.world.rock_layer
                    && spawn_ty <= UNDERWORLD_LAYER(ctx.world.height)
            };
            if spawn_ty > UNDERWORLD_LAYER(ctx.world.height) {
                // `NPC.cs:415`: the remix starting-area band (player center
                // 0.39..0.61 of the world width).
                let center_x_tiles = ctx.player_center.0 as f64 / 16.0;
                let in_remix_starting_area = remix
                    && center_x_tiles > ctx.world.width as f64 * 0.39 + 50.0
                    && center_x_tiles < ctx.world.width as f64 * 0.61;
                if in_remix_starting_area && rng.next_max(2) == 0 {
                    let id = if rng.next_max(2) == 0 {
                        gem_squirrel_to_spawn(rng)
                    } else {
                        gem_bunny_to_spawn(rng)
                    };
                    return spawn_net_id(ctx, x, spawn_ty, id);
                }
                return spawn_lava_bait_critters(ctx, rng, x, spawn_ty, extras);
            }
            if tr_core::loot::roll_luck(rng, ctx.luck, gold_chance) == 0 {
                return spawn_net_id(ctx, x, spawn_ty, 443); // GoldBunny
            }
            if tr_core::loot::roll_luck(rng, ctx.luck, gold_chance) == 0 && flag10 {
                return spawn_net_id(ctx, x, spawn_ty, 539); // SquirrelGold
            }
            if !flag11 && ctx.flags.halloween && rng.next_max(3) != 0 {
                return spawn_net_id(ctx, x, spawn_ty, 303); // BunnySlimed
            }
            if !flag11 && ctx.flags.xmas && rng.next_max(3) != 0 {
                return spawn_net_id(ctx, x, spawn_ty, 337); // BunnyXmas
            }
            if !flag11
                && (ctx.world.party_genuine || ctx.world.party_manual)
                && rng.next_max(3) != 0
            {
                return spawn_net_id(ctx, x, spawn_ty, 540); // PartyBunny
            }
            if rng.next_max(3) == 0 {
                if flag11 {
                    if rng.next_max(5) == 0 {
                        let id = gem_squirrel_to_spawn(rng);
                        return spawn_net_id(ctx, x, spawn_ty, id);
                    }
                } else if flag10 {
                    // `Utils.SelectRandom(Main.rand, 299, 538)` — Next(2).
                    let id = if rng.next_max(2) == 0 { 299 } else { 538 };
                    return spawn_net_id(ctx, x, spawn_ty, id);
                }
                return None;
            }
            if flag11 {
                if rng.next_max(5) == 0 {
                    let id = gem_bunny_to_spawn(rng);
                    return spawn_net_id(ctx, x, spawn_ty, id);
                }
                return None;
            }
            return spawn_net_id(ctx, x, spawn_ty, 46); // Bunny
        }
    }
    // ---- the dungeon band (`NPC.cs:2636-2803`, the zone chain's
    // `else if (this.ZoneDungeon)` arm) ---- W4-c3 gaps 2+3: the 694
    // Water Bolt Mimic's book-find spawn + the 289 Giant Cursed Skull's
    // hardmode roll + the 34 Cursed Skull's 1/7 roll. The arm sits AFTER
    // the water ladder (`:2217-2322`'s terminal water block) and the
    // bound-NPC rolls (`:2094-2105`, now evaluated above in their vanilla
    // slot) and BEFORE the surface/moon ladders. The pre-dungeon arms it
    // follows (the wall-244 spider/gnome/critter chain `:1584-1655`, the
    // bartender/spider/underground-desert/golfer specials `:1656-1695`, the
    // evil-water hardmode arms `:1763-1784`, the water/beach/angler chains
    // `:1785-1938`) now run above in their vanilla order; the remaining
    // unmodelled pre-dungeon arms (the granite/marble scan's two
    // `SetSpawnFlagsForChosenTile` draws `:1076-1077` and the surface
    // tile-switch critter arms `:2323-2624`) are the documented consume-skip
    // deviation: on a dungeon spawn tile they consume nothing here, exactly
    // as the port's other unmodelled branches do (ANALYSIS "the dungeon band").
    if ctx.flags.zone_dungeon {
        // `NPC.cs:2636-2803`'s `waterTile` gates (`:2663`, the bound Mechanic)
        // read the SetSpawnFlagsForChosenTile probe (`:1058`, `water_tile_now`).
        return spawn_dungeon_band(ctx, rng, x, y / 16, water_tile_now);
    }
    // `NPC.cs:2804-2807` — `else if (ZoneMeteor) { SpawnNPC(spawnTileX * 16 +
    // 8, spawnTileY * 16, 23); }` (A03-0005): the Meteor Head arm sits
    // between the dungeon arm and the final `else` (DD2 / surface /
    // underground ladders). No gate/draw beyond `NewNPC`'s own roll.
    if ctx.flags.zone_meteor {
        return spawn_net_id(ctx, x, y / 16, 23); // MeteorHead (23)
    }
    // `NPC.cs:2810-2813` — the head of SpawnAnNPC's final `else`: while
    // the Old One's Army event is ongoing inside its zone no ambient
    // ladder (moon, eclipse, sandstorm, mummies, day/night) may run.
    if ctx.flags.dd2_ongoing && ctx.flags.zone_old_one_army {
        return None;
    }
    // A03-0035 / `NPC.cs:2814`, `:3234`: the moon-event arms gate on
    // `(Main.remixWorld || spawnTileY <= Main.worldSurface) && !Main.dayTime`
    // — the raw spawn depth and the global day flag, NOT the chosen-tile
    // `surfaceSpawn`/`dayTime` overrides (`NPC.cs:1243-1254`). On Remix the
    // ladder therefore runs at every depth at night; when the gate hits the
    // arm is terminal (it always returns), so it rides the `if surface ||`
    // term instead of being enclosed by `if surface` alone.
    let moon_ladder = (ctx.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX)
        || (y / 16) as f64 <= ctx.world.world_surface)
        && !ctx.day_time
        && (ctx.world.snow_moon || ctx.world.pumpkin_moon);
    if surface || moon_ladder {
        // ---- the moon-event roster ladders (`NPC.cs:2804-3548`) ---- the
        // C#'s `!Main.dayTime && (snowMoon || pumpkinMoon)` arms sit in the
        // zone chain's `else` after ZoneMeteor (`:2798`) — after every water
        // arm above (`:1763-2079`) and ahead of the `surfaceSpawn` probe arm
        // and the natural ladders (`:4164`+), and matching an arm skips the
        // chain's remaining branches, so the port's arm is terminal: it draws
        // the vanilla rolls and returns. The events are mutually exclusive
        // (each start clears the other, `Main.cs:10979-11017`), so which flag
        // is alive picks the ladder.
        if moon_ladder {
            let (lead, pick) = if ctx.world.snow_moon {
                (None, frost_moon_ladder(ctx, rng))
            } else {
                pumpkin_moon_ladder(ctx, rng)
            };
            // `S1-F-13b` Phase 2 / `S1-F-13c` slice A: the 16 Pumpkin Moon
            // wave kinds and the first 7 Frost Moon kinds (338-344) are
            // ported, so the ladder's vanilla `NPC.type` maps to the kind
            // and spawns at the found tile — `SpawnNPC(spawnTileX * 16 + 8,
            // spawnTileY * 16, type)` (`NPC.cs:3234-3558`'s moon arms) →
            // `NewNPC`'s `Bottom = (X, Y)` (`:81749`): the feet on the found
            // tile's top edge, X centred 8 px into the tile, facing 0 — the
            // `NewNPC` `direction` ctor default (`NPC.cs:8390-8394`; the
            // spawner never runs `TargetClosest`) — the placement the
            // invaders arm rides.
            // Every other pick (the pumpkin wave-20 unported bosses) still
            // consumes its draw and spawns nothing - the Wyvern arm's
            // consume-and-return-None shape (`spawner.rs:989-994`).
            // `S1-F-13c` slices A+B land all 15 frost kinds (338-352), so
            // every frost pick spawns through the same map.
            // `NPC.cs:3273-3288` (cases 18/17/15/14): the standalone 327 `if`
            // and the `else if` chain are independent statements — on a double
            // hit C# spawns BOTH, 327 first. `lead` is that 327 pick, `pick`
            // the chain's; the extra lands in `extras` (C# spawn order, ahead
            // of the primary) with the per-NewNPC For-the-Worthy draw.
            let moon_npc = |kind: NpcKind| {
                let (nw, nh) = kind.size();
                let mut n = Npc::new(
                    kind,
                    x as f32 * TILE_PX + 8.0 - nw * 0.5,
                    y as f32 - nh,
                    // `NewNPC` leaves `direction = 0` (`NPC.cs:8390-8394`,
                    // `:81729-81771`); `TargetClosest` runs on the first AI
                    // tick, not at spawn.
                    0,
                    0.0,
                );
                n.hp = n.max_hp;
                n
            };
            if let Some(kind) = lead.and_then(crate::npc::NpcKind::moon_wave_kind) {
                // `pumpkin_327_chain` already paid the lead's FTW `Next(3)`
                // before the chain rolls; the post-map pays the chain pick.
                extras.push(moon_npc(kind));
            }
            if let Some(kind) = pick.and_then(crate::npc::NpcKind::moon_wave_kind) {
                return Some(moon_npc(kind));
            }
            return None;
        }
        // `NPC.cs:3559-3710` — the eclipse / underground-fairy / gnome /
        // tile-70 mushroom arms between the moon ladders and the Devourer.
        if let Some(out) = pre_devourer_arms(ctx, rng, x, y / 16, tile_kind, water_tile_probe())
        {
            return out;
        }
        // `NPC.cs:3711-3721` — the outer corrupt Devourer arm sits after
        // the moon arms and ahead of the sandstorm/surface ladders.
        if let Some(n) = try_spawn_devourer(ctx, rng, x, y, no_worms) {
            return Some(n);
        }
        // `NPC.cs:3722-3958` — the remix/skyblock rolls, the tile-60 jungle
        // rows, the deep critters, the 225/226/198/wall-86 arms and the
        // Sandstorm override (`:3959-4029`) + post-sandstorm mummy rows
        // (`:4030-4045`). The C# chain evaluates these for every spawn tile
        // ahead of the surfaceSpawn/underGround split, so the deep path
        // calls the same helper below the `if surface` block.
        if let Some(out) = post_devourer_arms(
            ctx,
            rng,
            x,
            y / 16,
            tile_kind,
            no_worms,
            water_tile_probe(),
            deeper_than_rock_layer,
            day_time,
            raining,
            under_ground,
            surface,
        ) {
            return out;
        }
        // The surface probe arm (`NPC.cs:4175-4208`, the `surfaceSpawn`
        // branch): `flag17` is the 33% edge band with the `AnyDanger`
        // refusal (`:4177-4181`), then the three special arms (`:4182-4203`)
        // and the martian probe (`:4204-4208`).
        let mut flag17 =
            (x as f32 - ctx.world.width as f32 / 2.0).abs() / (ctx.world.width as f32 / 2.0) > 0.33;
        if ctx.any_danger {
            flag17 = false;
        }
        // `NPC.cs:4182-4203` — the three surface-special arms ahead of the
        // martian probe: the graveyard pair (`:4182-4193`), the snow-rain
        // Ice Golem (`:4194-4198`) and the non-snow rain Angry Nimbus
        // (`:4199-4203`). Each is terminal (the C# `return;`) and draws its
        // gate rolls only when the short-circuited `&&` chain reaches them.
        let probe_water_tile = water_tile_probe();
        if ctx.flags.zone_graveyard
            && !probe_water_tile
            && matches!(tile_kind, 2 | 477)
            && rng.next_max(10) == 0
        {
            let kind = if rng.next_max(2) == 0 {
                NpcKind::Maggot // 606
            } else {
                NpcKind::Rat // 610
            };
            return Npc::spawn_caster(ctx.world, x, y / 16, kind);
        }
        if ctx.flags.zone_snow
            && ctx.flags.hard_mode
            && raining
            && !ctx.moon_npc_counts.contains(&243)
            && tr_core::loot::roll_luck(rng, ctx.luck, 20) == 0
        {
            return spawn_net_id(ctx, x, y / 16, 243); // Ice Golem
        }
        if !ctx.flags.zone_snow
            && ctx.flags.hard_mode
            && raining
            && (ctx.moon_npc_counts.iter().filter(|&&t| t == 250).count() as i32) < 2
            && rng.next_max(10) == 0
        {
            return spawn_net_id(ctx, x, y / 16, 250); // Angry Nimbus
        }
        // The martians' short-circuit rolls (100/400 — `:4204`). `&&` is
        // left-to-right: the draws fire ONLY when `flag17 && hardMode &&
        // downedGolemBoss`; `!AnyNPCs(399)` is the LAST operand (an
        // existing probe does not stop them). The pre-fix `probe_roll` was
        // evaluated before the gate, burning ~1.99 draws on every surface
        // attempt in the pre-hardmode/pre-Golem game.
        if flag17 && ctx.flags.hard_mode && ctx.downed_golem {
            let probe_hit = if !ctx.downed_martians && rng.next_max(100) == 0 {
                true
            } else {
                rng.next_max(400) == 0
            };
            if probe_hit && !ctx.probe_exists {
                return spawn_martian_probe(x, y);
            }
        }
        if day_time && !ctx.flags.zone_graveyard {
            // `NPC.cs:4209-4515` — the `!ZoneGraveyard && Main.dayTime`
            // critter chain, ported in source order. Every arm is terminal
            // (the chain's shared `return;` at `:4514`), and the basic-slime
            // tail (`:4509-4513`) fires only when the whole chain falls
            // through with `!waterTile`. Non-return multi-spawn extras land in
            // `extras` in C# spawn order; the primary is the returned NPC.
            let water_tile = water_tile_probe();
            let spawn_ty = y / 16;
            let num45 = (x - ctx.world.spawn_x).abs();
            let world_w = ctx.world.width;
            let remix = ctx.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
            let wall_type = get_spawn_wall_type(ctx.world, x, spawn_ty);
            let (_, safe_area) = get_spawn_area(ctx);
            let x_range = x >= safe_area.left && x < safe_area.right;
            let too_windy = too_windy_for_butterflies(ctx.world);
            let surface_spawn = (spawn_ty as f64) <= ctx.world.world_surface;
            let gold_chance = 400; // `goldCritterChance` (`NPC.cs:6061`)
            let count_npcs =
                |id: u16| ctx.moon_npc_counts.iter().filter(|&&t| t == id).count() as i32;
            let any_npcs = |id: u16| ctx.moon_npc_counts.contains(&id);
            // `Main.IsItAHappyWindyDay` (`Main.cs:3115` ← `_shouldUseWindyDayMusic`,
            // `UpdateWindyDayState` `:13257-13295`): the port has no `cloudAlpha`
            // in `World`, so the cloudless arm is approximated by `!raining`
            // and the `_maxWind = 0.4f` threshold (documented deviation).
            let happy_windy_day = !raining
                && ctx.day_time
                && ctx.world.time >= 10800.0
                && ctx.world.time <= 43200.0
                && ctx.world.wind_speed_target.abs() >= 0.4;
            // `isSpawningInWindDirection` (`NPC.cs:1202`): `pX` is
            // `(int)player.Center.X / 16` (`:368`).
            let px_tile = (ctx.player_center.0 as i32) / 16;
            let spawn_in_wind = ((px_tile - x) as f32) * ctx.world.wind_speed_target > 0.0;
            // `:4212`: `!waterTile && num45 < maxTilesX/2 && Next(15) == 0
            // && tileType ∈ {2,477,109,492,147,161}` — the tile test is
            // LAST, so the draw fires on any dry inland tile.
            if !water_tile
                && num45 < world_w / 2
                && rng.next_max(15) == 0
                && matches!(tile_kind, 2 | 477 | 109 | 492 | 147 | 161)
            {
                // `:4214-4310`: the body of the first arm.
                if matches!(tile_kind, 147 | 161) {
                    // `:4216-4223`: `Next(2) == 0` → Penguin 148, else 149.
                    let kind = if rng.next_max(2) == 0 {
                        NpcKind::Penguin // 148
                    } else {
                        NpcKind::PenguinBlack // 149
                    };
                    return Npc::spawn_caster(ctx.world, x, spawn_ty, kind);
                }
                if !too_windy
                    && !raining
                    && ctx.day_time
                    && rng.next_max(ctx.world.stink_bug_chance) == 0
                    && surface
                {
                    // `:4225-4236`: Stinkbug 669 + two `Next(4)` neighbours;
                    // the primary's NewNPC FTW Next(3) runs first (`:4227`).
                    return spawn_stinkbug_arm(
                        ctx,
                        rng,
                        x,
                        spawn_ty,
                        extras,
                        primary_ftw_done,
                    );
                }
                if !too_windy
                    && !raining
                    && ctx.day_time
                    && rng.next_max(ctx.world.butterfly_chance) == 0
                    && surface
                {
                    // `:4237-4255`: RollLuck(400) → GoldButterfly 444, else
                    // Butterfly 356 + two `Next(4)` neighbours (356); the
                    // primary's NewNPC FTW Next(3) runs first.
                    return spawn_butterfly_arm(
                        ctx,
                        rng,
                        x,
                        spawn_ty,
                        extras,
                        primary_ftw_done,
                    );
                }
                if too_windy
                    && !raining
                    && ctx.day_time
                    && rng.next_max(ctx.world.butterfly_chance / 2) == 0
                    && surface
                {
                    // `:4256-4282`: windy-day ladybugs — RollLuck(400) →
                    // GoldLadyBug 605, else LadyBug 604, then the four
                    // `Next(3)!=0` / `Next(2)==0` / `Next(3)==0` / `Next(4)==0`
                    // flavour extras (all 604); primary's FTW draw first.
                    return spawn_ladybug_arm(
                        ctx,
                        rng,
                        x,
                        spawn_ty,
                        extras,
                        primary_ftw_done,
                    );
                }
                // `:4283-4310`: the critter fallback ladder.
                if tr_core::loot::roll_luck(rng, ctx.luck, gold_chance) == 0 {
                    return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::GoldBunny); // 443
                }
                if tr_core::loot::roll_luck(rng, ctx.luck, gold_chance) == 0 && surface_spawn {
                    return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::SquirrelGold); // 539
                }
                if ctx.flags.halloween && rng.next_max(3) != 0 {
                    return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::BunnySlimed); // 303
                }
                if ctx.flags.xmas && rng.next_max(3) != 0 {
                    return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::BunnyXmas); // 337
                }
                if (ctx.world.party_genuine || ctx.world.party_manual)
                    && rng.next_max(3) != 0
                {
                    return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::PartyBunny); // 540
                }
                if rng.next_max(3) == 0 && surface_spawn {
                    // `:4305`: `Utils.SelectRandom(Main.rand, new short[2]
                    // { 299, 538 })` — `Next(2)`.
                    let kind = if rng.next_max(2) == 0 {
                        NpcKind::Squirrel // 299
                    } else {
                        NpcKind::SquirrelRed // 538
                    };
                    return Npc::spawn_caster(ctx.world, x, spawn_ty, kind);
                }
                return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Bunny); // 46
            }
            // `:4312-4314`: the beach-scorpion arm — `!waterTile &&
            // 380 < spawnTileX < maxTilesX - 380 && Next(12) == 0 &&
            // tileType == 53` → `Next(366, 368)` (366/367).
            if !water_tile
                && x > 380
                && x < world_w - 380
                && rng.next_max(12) == 0
                && tile_kind == 53
            {
                let kind = if rng.next_max(2) == 0 {
                    NpcKind::ScorpionBlack // 366
                } else {
                    NpcKind::Scorpion // 367
                };
                return Npc::spawn_caster(ctx.world, x, spawn_ty, kind);
            }
            // `:4316-4333`: the cattail / dragonfly arm.
            if matches!(tile_kind, 2 | 477 | 53)
                && !too_windy
                && !raining
                && ctx.day_time
                && rng.next_max(3) != 0
                && (surface_spawn || remix)
            {
                if let Some((cattail_x, cattail_y)) =
                    find_cattail_top(ctx.world, rng, x, spawn_ty)
                {
                    // `:4318-4333`: the primary 601/dragonfly SpawnNPC (with
                    // its NewNPC For-the-Worthy Next(3)) runs BEFORE the two
                    // Next(3) extra gates.
                    return spawn_cattail_dragonfly_arm(
                        ctx,
                        rng,
                        cattail_x,
                        cattail_y,
                        tile_kind,
                        extras,
                        primary_ftw_done,
                    );
                }
            }
            // `:4335-4355`: the daytime bird arm (near-half).
            if !water_tile
                && num45 < world_w / 3
                && ctx.day_time
                && ctx.world.time < 18000.0
                && matches!(tile_kind, 2 | 477 | 109 | 492)
                && rng.next_max(4) == 0
                && surface_spawn
                && count_npcs(74) + count_npcs(297) + count_npcs(298) < 6
            {
                let num46 = rng.next_max(4);
                if tr_core::loot::roll_luck(rng, ctx.luck, gold_chance) == 0 {
                    return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::GoldBird); // 442
                }
                let kind = match num46 {
                    0 => NpcKind::BirdBlue, // 297
                    1 => NpcKind::BirdRed,  // 298
                    _ => NpcKind::Bird,     // 74
                };
                return Npc::spawn_caster(ctx.world, x, spawn_ty, kind);
            }
            // `:4356-4376`: the second bird arm (`Next(15) == 0`).
            if !water_tile
                && num45 < world_w / 3
                && rng.next_max(15) == 0
                && matches!(tile_kind, 2 | 477 | 109 | 492 | 147)
            {
                let num47 = rng.next_max(4);
                if tr_core::loot::roll_luck(rng, ctx.luck, gold_chance) == 0 {
                    return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::GoldBird); // 442
                }
                let kind = match num47 {
                    0 => NpcKind::BirdBlue, // 297
                    1 => NpcKind::BirdRed,  // 298
                    _ => NpcKind::Bird,     // 74
                };
                return Npc::spawn_caster(ctx.world, x, spawn_ty, kind);
            }
            // `:4377-4380`: `Next(300) == 0 && !AnyNPCs(50)` → King Slime via
            // `SpawnOnPlayer(target, 50)` (the generic spawn-on-player scan).
            // A03-0036: the SpawnBoss tail (window ×20 `:81665`, target slot
            // `:81760`, `Announcement.HasAwoken` `:81766-81769`) is stamped at
            // `spawn_npc_at_extras`' return and by the spawn caller
            // (`world_sim/npcs.rs`, `stamp_boss_spawn`).
            if !water_tile
                && num45 > world_w / 3
                && tile_kind == 2
                && rng.next_max(300) == 0
                && !any_npcs(50)
            {
                if let Some((sx, sy)) = spawn_on_player_tile(ctx, rng, 50) {
                    let (kw, kh) = NpcKind::KingSlime.size();
                    let mut n = Npc::new(
                        NpcKind::KingSlime,
                        sx as f32 * TILE_PX + 8.0 - kw * 0.5,
                        sy as f32 * TILE_PX - kh,
                        0,
                        0.0,
                    );
                    n.hp = n.max_hp;
                    return Some(n);
                }
                return None;
            }
            // `:4381-4396`: `Next(160) == 0 && !AnyNPCs(696) && !AnyNPCs(695)`
            // → `RollLuck(100) < 40 ? 696 : 695`. A03-0037 / `NPC.cs:4383-4393`:
            // `HasItem(5663)` alone forces 696 (`flag20 = true`) and
            // `HasItem(5664)` alone forces 695 (`flag20 = false`); the pair
            // (`world_sim/npcs.rs` flags) draws nothing.
            if !water_tile
                && num45 > world_w / 8
                && matches!(tile_kind, 2 | 147 | 60 | 161)
                && rng.next_max(160) == 0
                && !any_npcs(696)
                && !any_npcs(695)
            {
                let mut flag20 = tr_core::loot::roll_luck(rng, ctx.luck, 100) < 40;
                if !ctx.flags.has_item_5664 && ctx.flags.has_item_5663 {
                    flag20 = true;
                }
                if !ctx.flags.has_item_5663 && ctx.flags.has_item_5664 {
                    flag20 = false;
                }
                let kind = if flag20 {
                    NpcKind::PalworldFoxsparksDistressed // 696
                } else {
                    NpcKind::PalworldCattivaDistressed // 695
                };
                return Npc::spawn_caster(ctx.world, x, spawn_ty, kind);
            }
            // `:4397-4479`: the beach sand-critter arm (`!xRange &&
            // tileType == 53 && beach edge`).
            if !x_range && tile_kind == 53 && (x < 380 || x > world_w - 380) {
                if !water_tile && rng.next_max(10) == 0 {
                    return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Seagull); // 602
                }
                if !water_tile {
                    return None;
                }
                let mut num48 = -1;
                let mut num49 = -1;
                if (spawn_ty as f64) < ctx.world.world_surface && spawn_ty > 50 {
                    // A03-0095 / `NPC.cs:4415`: `WorldGen.SolidTile(spawnTileX,
                    // row)` — active, non-actuated, solid, non-solidTop,
                    // non-halfBrick, slopeless (`tr_core::edit::solid_tile`).
                    let solid = |ty: i32| tr_core::edit::solid_tile(ctx.world, x, ty);
                    let mut num50 = spawn_ty - 1;
                    while num50 > spawn_ty - 50 {
                        let no_liquid = ctx.world.tile(x, num50).is_some_and(|t| t.liquid == 0);
                        if no_liquid && !solid(num50) && !solid(num50 + 1) && !solid(num50 + 2) {
                            num48 = num50 + 2;
                            if !solid(num48 + 1) && !solid(num48 + 2) {
                                num49 = num48 + 2;
                            }
                            break;
                        }
                        num50 -= 1;
                    }
                    if num48 > spawn_ty {
                        num48 = spawn_ty;
                    }
                    if num49 > spawn_ty {
                        num49 = spawn_ty;
                    }
                }
                if rng.next_max(10) != 0 {
                    return None;
                }
                let num51 = rng.next_max(4);
                if num51 == 0 && num48 > 0 {
                    return Npc::spawn_caster(ctx.world, x, num48, NpcKind::SeaTurtle); // 625
                }
                if num51 == 1 && num49 > 0 {
                    return Npc::spawn_caster(ctx.world, x, num49, NpcKind::Dolphin); // 615
                }
                match num51 {
                    2 => {
                        let num53 = if num49 > 0 { num49 } else { spawn_ty };
                        let kind =
                            if tr_core::loot::roll_luck(rng, ctx.luck, gold_chance) == 0 {
                                NpcKind::GoldSeahorse // 627
                            } else {
                                NpcKind::Seahorse // 626
                            };
                        return Npc::spawn_caster(ctx.world, x, num53, kind);
                    }
                    3 => {
                        let num52 = if num49 > 0 { num49 } else { spawn_ty };
                        return Npc::spawn_caster(ctx.world, x, num52, NpcKind::Pufferfish); // 688
                    }
                    _ => return None,
                }
            }
            // `:4481-4484`: `tileType == 53 && Next(5) == 0 &&
            // Spawning_SandstoneCheck` → Antlion 69.
            if !water_tile
                && tile_kind == 53
                && rng.next_max(5) == 0
                && spawning_sandstone_check(ctx.world, x, spawn_ty)
            {
                return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Antlion); // 69
            }
            // `:4485-4488`: `tileType == 53 && !waterTile` → Vulture 61.
            if tile_kind == 53 && !water_tile {
                return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Vulture); // 61
            }
            // `:4489-4492`: `(num45 > maxTilesX/3 || remixWorld) &&
            // (Next(15) == 0 || (!downedGoblins && shadowOrbSmashed &&
            // Next(7) == 0))` → Goblin Scout 73.
            if !water_tile
                && (num45 > world_w / 3 || remix)
                && (rng.next_max(15) == 0
                    || (!ctx.world.downed_goblins
                        && ctx.world.shadow_orb_smashed
                        && rng.next_max(7) == 0))
            {
                return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::GoblinScout); // 73
            }
            // `:4493-4496`: the rain arm has NO `!waterTile` gate →
            // Flying Fish 224.
            if raining && rng.next_max(4) == 0 {
                return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::FlyingFish); // 224
            }
            // `:4497-4500`: `!waterTile && raining && Next(2) == 0` →
            // Umbrella Slime 225.
            if !water_tile && raining && rng.next_max(2) == 0 {
                return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::UmbrellaSlime); // 225
            }
            // `:4501-4504`: the windy-day balloon arm.
            if !water_tile
                && wall_type == 0
                && happy_windy_day
                && spawn_in_wind
                && rng.next_max(3) != 0
            {
                return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::WindyBalloon); // 594
            }
            // `:4505-4508`: the windy-day dandelion arm; the last test is the
            // spawn tile's OWN type equal to the ground `tileType`.
            if !water_tile
                && wall_type == 0
                && matches!(tile_kind, 2 | 477)
                && happy_windy_day
                && spawn_in_wind
                && rng.next_max(10) != 0
                && ctx.world.tile(x, spawn_ty).is_some_and(|t| t.kind == tile_kind)
            {
                return Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Dandelion); // 628
            }
            // `:4509-4513`: the terminal `else if (!waterTile)` slime tail.
            if !water_tile {
                return spawn_basic_slime_tile(ctx, rng, x, spawn_ty, true, tile_kind);
            }
            return None;
        }
        // ---- the night ladder (`NPC.cs:4516-4823`) ----
        // `:4516-4519`: the graveyard `defaultTarget = target` retarget
        // draws nothing and is a targeting-only write.
        //
        // `:4520-4545`: the night firefly arm — `!ZoneGraveyard &&
        // !tooWindyForButterflies && tileType ∈ {2, 477, 109, 492} &&
        // !raining && Next(fireFlyChance) == 0 && spawnTileY <= worldSurface`.
        // A hit spawns the Firefly (355) or, on tile 109, the LightningBug
        // (358) plus four `Next(fireFlyMultiple)` extras at `spawnTileX*16+8
        // ± 16` / `spawnTileY*16 ± 16` (the `:4528-4543` offsets, in roll
        // order) before the centre one. The per-dusk chances ride
        // `World::firefly_chance`/`firefly_multiple` (written by
        // `clock::set_firefly_chances`, `NPC.cs:94641-94681`). Note the
        // worldSurface test comes AFTER the draw (the `&&` order).
        if !ctx.flags.zone_graveyard
            && !too_windy_for_butterflies(ctx.world)
            && matches!(tile_kind, 2 | 477 | 109 | 492)
            && !raining
            && rng.next_max(ctx.world.firefly_chance) == 0
            && (y / 16) as f64 <= ctx.world.world_surface
        {
            let net_id = if tile_kind == 109 { 358 } else { 355 };
            let ty = y / 16;
            // `:4527` — the primary SpawnNPC (and its NewNPC For-the-Worthy
            // Next(3)) runs BEFORE the four Next(fireFlyMultiple) extra gates.
            return spawn_night_firefly_arm(
                ctx,
                rng,
                x,
                ty,
                net_id,
                extras,
                primary_ftw_done,
            );
        }
        // `:4546-4550`: `(halloween || ZoneGraveyard) && Next(12) == 0` →
        // the Raven (301).
        if (ctx.flags.halloween || ctx.flags.zone_graveyard) && rng.next_max(12) == 0 {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::Raven);
        }
        // `:4551-4555`: `ZoneGraveyard && Next(30) == 0` → the Ghost (316).
        if ctx.flags.zone_graveyard && rng.next_max(30) == 0 {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::Ghost);
        }
        // `:4556-4560`: `(halloween || ZoneGraveyard) && hardMode &&
        // Next(10) == 0` → Hoppin' Jack (304).
        if (ctx.flags.halloween || ctx.flags.zone_graveyard)
            && ctx.flags.hard_mode
            && rng.next_max(10) == 0
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::HoppinJack);
        }
        // `:4561`: `Next(6) == 0 || (moonPhase == 4 && Next(2) == 0)` — the
        // short-circuit leaves the second roll unconsumed on a first hit.
        let eyes = rng.next_max(6) == 0 || (ctx.world.moon_phase == 4 && rng.next_max(2) == 0);
        if eyes {
            // `:4563-4567`: hardmode takes the Wandering Eye 133 1/3 of the
            // time — a FRESH kind spawn (C# `SpawnNPC(..., 133)` →
            // `SetDefaults(133)`: 30×32, lifeMax 300, not the DemonEye's
            // 60): `spawn_caster`, never a kind mutation.
            if ctx.flags.hard_mode && rng.next_max(3) == 0 {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::WanderingEye);
            }
            // `:4568-4572`: the Halloween arm — `Main.halloween &&
            // Next(2) == 0` → `Next(317, 319)` = DemonEyeOwl (317) /
            // DemonEyeSpaceship (318), fresh kind spawns.
            if ctx.flags.halloween && rng.next_max(2) == 0 {
                let kind = if rng.next_max(2) == 0 {
                    NpcKind::DemonEyeOwl
                } else {
                    NpcKind::DemonEyeSpaceship
                };
                return Npc::spawn_caster(ctx.world, x, y / 16, kind);
            }
            if rng.next_max(2) == 0 {
                // A03-0038 / `:4573-4584`: `Next(4) == 0` → -43 Demon Eye 2
                // (1.15x `SetDefaultsFromNetId`, `NPC.cs:8140-8149`), else
                // type 2 — the variant rides `spawn_net_id_variant`, not the
                // folded base.
                let net_id: i16 = if rng.next_max(4) == 0 { -43 } else { 0 };
                return if net_id == 0 {
                    Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::DemonEye)
                } else {
                    spawn_net_id_variant(ctx.world, x, y / 16, NpcKind::DemonEye, net_id)
                };
            }
            // A03-0038 / `:4585-4623`: `switch (Next(5))` → 190..194
            // (CataractEye / SleepyEye / DialatedEye / GreenEye / PurpleEye);
            // each case's `Next(3)==0` spawns the -38..-42 size variant as a
            // SECOND NPC before the base one (`NPC.cs:8090-8139` scale rows),
            // so the scaled variant lands in `extras` with its own `NewNPC`
            // For-the-Worthy draw, then the base is returned.
            let (kind, variant_id): (NpcKind, i16) = match rng.next_max(5) {
                0 => (NpcKind::CataractEye, -38),
                1 => (NpcKind::SleepyEye, -39),
                2 => (NpcKind::DialatedEye, -40),
                3 => (NpcKind::GreenEye, -41),
                _ => (NpcKind::PurpleEye, -42),
            };
            if rng.next_max(3) == 0 {
                if let Some(extra) =
                    spawn_net_id_variant(ctx.world, x, y / 16, kind, variant_id)
                {
                    if ctx
                        .world
                        .seeds
                        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
                    {
                        let _ = rng.next_max(3);
                    }
                    extras.push(extra);
                }
            }
            return Npc::spawn_caster(ctx.world, x, y / 16, kind);
        }
        // `:4625-4629`: `hardMode && Next(50) == 0 && bloodMoon &&
        // !AnyNPCs(109)` → the Clown (109). The `Next(50)` fires whenever
        // `hardMode`; the pre-fix port gated the DRAW on the blood moon (one
        // draw lost on every hardmode non-blood-moon night). The kind was
        // also the plain Zombie (a11-010).
        if ctx.flags.hard_mode
            && rng.next_max(50) == 0
            && ctx.flags.blood_moon
            && !ctx.moon_npc_counts.contains(&109)
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::Clown);
        }
        // `:4630-4634`: `RollOnlyBadLuck(300) == 0 && (bloodMoon ||
        // ZoneGraveyard)` → The Groom (53) — the draw is unconditional.
        if tr_core::loot::roll_only_bad_luck(rng, ctx.luck, 300) == 0
            && (ctx.flags.blood_moon || ctx.flags.zone_graveyard)
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::TheGroom);
        }
        // `:4635-4639`: the same roll → The Bride (536).
        if tr_core::loot::roll_only_bad_luck(rng, ctx.luck, 300) == 0
            && (ctx.flags.blood_moon || ctx.flags.zone_graveyard)
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::TheBride);
        }
        // `:4640-4644`: `!dayTime && moonPhase == 0 && hardMode &&
        // Next(3) != 0` → the Werewolf (104).
        if !day_time
            && ctx.world.moon_phase == 0
            && ctx.flags.hard_mode
            && rng.next_max(3) != 0
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::Werewolf);
        }
        // `:4645-4649`: `!dayTime && hardMode && Next(3) == 0` → Possessed
        // Armor (140).
        if !day_time && ctx.flags.hard_mode && rng.next_max(3) == 0 {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::PossessedArmor);
        }
        // `:4650-4661`: blood moon 2/5 → 489/490 (the `Next(2)` picks).
        // S1-D-3z: the pick spawns the matching kind — 0 → the Blood Zombie
        // (489, the aiStyle-3 walker), 1 → the Drippler (490, the
        // aiStyle-22 flyer). Both via SpawnNPC's Bottom=(x*16+8, spawnTileY*16).
        if ctx.flags.blood_moon && rng.next_max(5) < 2 {
            if rng.next_max(2) == 0 {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::BloodZombie);
            }
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::Drippler);
        }
        // `:4662-4681`: the ice/snow tile arm — the C# `else if` chain:
        //   `!ZoneGraveyard && hardMode && Next(4) == 0` → IceElemental (169)
        //   `else if (... Next(3) == 0)` → Wolf (155)
        //   `else if (spawnArmedZombies && expertMode && Next(2) == 0)` →
        //       ArmedZombieEskimo (431)
        //   `else` → ZombieEskimo (161).
        // The armed-expert `Next(2)` is NOT drawn when `spawnArmedZombies &&
        // expertMode` is false (`NPC.cs:4672`) — the pre-fix port drew it
        // unconditionally and spawned the plain Zombie in every arm.
        if is_ices_snow(tile_kind) || tile_kind == 162 {
            if !ctx.flags.zone_graveyard && ctx.flags.hard_mode {
                if rng.next_max(4) == 0 {
                    return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::IceElemental);
                }
                if rng.next_max(3) == 0 {
                    return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::Wolf);
                }
            }
            if spawn_armed_zombies(ctx)
                && crate::npc::npc_expert_mode(ctx.world)
                && rng.next_max(2) == 0
            {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::ArmedZombieEskimo);
            }
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::ZombieEskimo);
        }
        // `:4682-4697`: the rain arm — `raining && Next(2) == 0`; on the hit
        // `Next(3) != 0` → ZombieRaincoat (223), else `Next(2)` picks the
        // -54 SmallRainZombie / -55 BigRainZombie size variants
        // (`NPCID.FromNetId(-54/-55)` = 223, scales 0.9/1.1 `NPC.cs:8250-8269`)
        // through `spawn_net_id_variant` (A03-0038).
        if raining && rng.next_max(2) == 0 {
            if rng.next_max(3) != 0 {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::ZombieRaincoat);
            }
            let net_id: i16 = if rng.next_max(2) == 0 { -54 } else { -55 };
            return spawn_net_id_variant(ctx.world, x, y / 16, NpcKind::ZombieRaincoat, net_id);
        }
        // `:4698-4718`: the skyblock low-tiles arm — `!ZoneGraveyard &&
        // !waterTile && WorldGen.Skyblock.lowTiles &&
        // !DownedAnyPreHardmodeBoss && Next(3) == 0`. `Next(2) == 0` → the
        // 590 TorchZombie (591 ArmedTorchZombie under the armed-expert
        // `Next(2)`); else `GetBasicSlimeToSpawn(surface: true, tileType,
        // spawnDist)`.
        if !ctx.flags.zone_graveyard
            && !water_tile_probe()
            && ctx.world.skyblock_low_tiles
            && !downed_any_pre_hardmode_boss(ctx)
            && rng.next_max(3) == 0
        {
            if rng.next_max(2) == 0 {
                let kind = if spawn_armed_zombies(ctx)
                    && crate::npc::npc_expert_mode(ctx.world)
                    && rng.next_max(2) == 0
                {
                    NpcKind::ArmedTorchZombie
                } else {
                    NpcKind::TorchZombie
                };
                return Npc::spawn_caster(ctx.world, x, y / 16, kind);
            }
            return spawn_basic_slime_tile(ctx, rng, x, y / 16, true, tile_kind);
        }
        // `:4719-4723`: `ZoneGraveyard && RollOnlyBadLuckExtreme(30) == 0`
        // → Moss Zombie (691). (At luck >= 0 the helper returns -1 without
        // drawing, `Luck.cs:53-60`.)
        if ctx.flags.zone_graveyard
            && tr_core::loot::roll_only_bad_luck_extreme(rng, ctx.luck, 30) == 0
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::MossZombie);
        }
        // `:4724-4728`: `ZoneGraveyard && Next(maggotZombieChance) == 0` →
        // Maggot Zombie (632); `GetZombieSettings` keeps the 20 default
        // (`NPC.cs:5607`).
        if ctx.flags.zone_graveyard && rng.next_max(20) == 0 {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::MaggotZombie);
        }
        // `:4729-4740`: the torch zombie arm — `Next(torchZombieChance) == 0`
        // → 590 TorchZombie (591 ArmedTorchZombie under the armed-expert
        // `Next(2)`), not the plain Zombie the pre-fix port spawned.
        if rng.next_max(torch_zombie_chance) == 0 {
            let kind = if spawn_armed_zombies(ctx)
                && crate::npc::npc_expert_mode(ctx.world)
                && rng.next_max(2) == 0
            {
                NpcKind::ArmedTorchZombie
            } else {
                NpcKind::TorchZombie
            };
            return Npc::spawn_caster(ctx.world, x, y / 16, kind);
        }
        // W4-f39: `:4741-4745`'s halloween arm — `Main.halloween &&
        // Main.rand.Next(2) == 0` → `Next(319, 322)` = the ZombieDoctor/
        // Superman/Pixie (319-321, `NPCID.cs`). `Main.halloween` is the
        // RESOLVED season flag (`ctx.flags.halloween` = `World.halloween`,
        // re-derived from the date window + the force flags — the
        // `endlessHalloween` micro seed feeds it through
        // `forceHalloweenForever`, `Main.cs:13168` ← `WorldGen.cs:572-574`),
        // so the roll — and only the roll — runs under the flag: the C# `&&`
        // short-circuits it on a classic world out of season.
        // S1-D-3z: the three halloween zombie types now have `NpcKind`
        // variants — the `Next(319, 322)` pick (0/1/2 → 319/320/321) spawns
        // the matching kind.
        if ctx.flags.halloween && rng.next_max(2) == 0 {
            let pick = rng.next_max(3); // `Next(319, 322)` — the type pick.
            let kind = match pick {
                0 => NpcKind::ZombieDoctor,
                1 => NpcKind::ZombieSuperman,
                _ => NpcKind::ZombiePixie,
            };
            return Npc::spawn_caster(ctx.world, x, y / 16, kind);
        }
        // `:4746-4750`'s xmas arm — `Main.xMas && Next(2) == 0` →
        // `Next(331, 333)` = ZombieXmas/ZombieSweater (331/332), the resolved
        // `ctx.flags.xmas` (= `World.xmas`, the `forceXMasForever` source
        // `Main.cs:13135` ← `WorldGen.cs:576-578` plus the Dec window).
        // S1-D-3z: the pick (0/1 → 331/332) spawns the matching kind.
        if ctx.flags.xmas && rng.next_max(2) == 0 {
            let pick = rng.next_max(2); // `Next(331, 333)` — the type pick.
            let kind = if pick == 0 {
                NpcKind::ZombieXmas
            } else {
                NpcKind::ZombieSweater
            };
            return Npc::spawn_caster(ctx.world, x, y / 16, kind);
        }
        // `:4751-4777`: the armed-expert zombie styles — `spawnArmedZombies
        // && zombieStyle != 1 && Main.expertMode && Next(3) == 0` → the
        // style's armed kind (0: 430 ArmedZombie, 2: 432
        // ArmedZombiePincussion, 3: 433 ArmedZombieSlimed, 4: 434
        // ArmedZombieSwamp, 5: 435 ArmedZombieTwiggy, 6: 436
        // ArmedZombieCenx); style 1 (BaldZombie) has no armed pair.
        if spawn_armed_zombies(ctx)
            && zombie_style != 1
            && crate::npc::npc_expert_mode(ctx.world)
            && rng.next_max(3) == 0
        {
            let kind = match zombie_style {
                0 => NpcKind::ArmedZombie,
                2 => NpcKind::ArmedZombiePincussion,
                3 => NpcKind::ArmedZombieSlimed,
                4 => NpcKind::ArmedZombieSwamp,
                5 => NpcKind::ArmedZombieTwiggy,
                _ => NpcKind::ArmedZombieCenx,
            };
            return Npc::spawn_caster(ctx.world, x, y / 16, kind);
        }
        // `:4778-4823`: the zombie style table — `zombieStyle` 0..6 selects
        // base 3/132/186/187/188/189/200 (Zombie/Bald/Pincushion/Slimed/
        // Swamp/Twiggy/Female) plus its big/small size-variant pair;
        // `Next(3)==0` then `Next(2) != 0 ? big : small` (`NPC.cs:4819-4823`).
        // A03-0038: the variant spawns scaled through `spawn_net_id_variant`
        // (`SetDefaultsFromNetId`, `NPC.cs:7970-8089`, `:8150-8169`), not the
        // folded base kind.
        let (base, small_id, big_id): (NpcKind, i16, i16) = match zombie_style {
            1 => (NpcKind::BaldZombie, -28, -29),
            2 => (NpcKind::PincushionZombie, -30, -31),
            3 => (NpcKind::SlimedZombie, -32, -33),
            4 => (NpcKind::SwampZombie, -34, -35),
            5 => (NpcKind::TwiggyZombie, -36, -37),
            6 => (NpcKind::FemaleZombie, -44, -45),
            _ => (NpcKind::Zombie, -26, -27),
        };
        if rng.next_max(3) == 0 {
            let net_id = if rng.next_max(2) != 0 { big_id } else { small_id };
            return spawn_net_id_variant(ctx.world, x, y / 16, base, net_id);
        }
        return Npc::spawn_caster(ctx.world, x, y / 16, base);
    }
    // `NPC.cs:3559-3710` — the eclipse / underground-fairy / gnome / tile-70
    // arms run ahead of the Devourer for the below-surface tiles too (the
    // C# else-if chain precedes the surfaceSpawn/underGround split).
    if let Some(out) = pre_devourer_arms(ctx, rng, x, y / 16, tile_kind, water_tile_probe()) {
        return out;
    }
    // ---- `NPC.cs:3711-3721` — the outer corrupt Devourer arm, ahead of
    // the underGround/underworld/cavern depth ladders. `maxValue` is 65
    // (25 on remix above the surface) and `CanSpawnDevourer` gates the arm;
    // `&&` is left-to-right, so the draw fires BEFORE `!noWorms`.
    if let Some(n) = try_spawn_devourer(ctx, rng, x, y, no_worms) {
        return Some(n);
    }
    // `NPC.cs:3722-4174` — the remix/skyblock/tile-60/critter/225/226/198/
    // wall-86 arms, the Sandstorm override, the post-sandstorm mummies and
    // the hallow/crimson/ebon tile ladders.
    if let Some(out) = post_devourer_arms(
        ctx,
        rng,
        x,
        y / 16,
        tile_kind,
        no_worms,
        water_tile_probe(),
        deeper_than_rock_layer,
        day_time,
        raining,
        under_ground,
        surface,
    ) {
        return out;
    }
    // A03-0027 / `NPC.cs:1144-1148`, `:1263`/`:1268`/`:1276` — the
    // shallow-underground band is the chosen tile's `underGround`, which the
    // dual-dungeon `Next(7)` switch overrides (not a rockLayer recompute).
    let remix_world = ctx.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    let spawn_tile_y = y / 16;
    // ---- the shallow-underground ladder (`NPC.cs:4825-4877`) ----
    if under_ground {
        // ONE `!noWorms && Next(50) == 0 && !ZoneSnow` arm (`:4827`): the
        // `!noWorms` test PRECEDES the draw, `!ZoneSnow` follows it.
        // Hardmode splits `Next(3) != 0` → Digger (95) else Giant Worm (10).
        let worm_rolled = !no_worms && rng.next_max(50) == 0;
        if worm_rolled && !ctx.flags.zone_snow {
            if ctx.flags.hard_mode {
                if rng.next_max(3) != 0 {
                    return Some(Npc::spawn_worm_head(
                        ctx.world,
                        x,
                        y / 16,
                        NpcKind::DiggerHead,
                    ));
                }
            }
            return Some(Npc::spawn_worm_head(
                ctx.world,
                x,
                y / 16,
                NpcKind::GiantWormHead,
            ));
        }
        // `NPC.cs:4845-4852`: hardmode 140 (Possessed Armor) / 141 (Toxic
        // Sludge). Both arms draw NOTHING after their gate and spawn their
        // FIXED kind.
        if ctx.flags.hard_mode && rng.next_max(3) == 0 {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::PossessedArmor);
        }
        if ctx.flags.hard_mode && rng.next_max(2) == 0 {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::ToxicSludge);
        }
        // `NPC.cs:4853-4867` — the remix-world arm: the snow/ice tile set
        // (147/161/162/163/164 or ZoneSnow) returns the Ice Slime (147) with
        // no draw; otherwise ONE `Next(3)` picks Yellow Slime (net -9) or
        // Red Slime (net -8). It is terminal: neither the classic snow arm
        // nor `GetBasicSlimeToSpawn` runs on remix worlds.
        if remix_world {
            if matches!(tile_kind, 147 | 161 | 162 | 163 | 164) || ctx.flags.zone_snow {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::IceSlime); // 147
            }
            // `SpawnNPC`'s promotion (`NPC.cs:5253-5265`): `FromNetId(-9)` /
            // `FromNetId(-8)` are both 1, so `RollLuck(180)` → Pinky (-4)
            // and the tenth-anniversary `RollLuck(180)` → 667 (Golden Slime) run.
            let variant = if rng.next_max(3) == 0 {
                SlimeVariant::Yellow // -9
            } else {
                SlimeVariant::Red // -8
            };
            let variant = if tr_core::loot::roll_luck(rng, ctx.luck, 180) == 0 {
                SlimeVariant::Pinky
            } else {
                variant
            };
            if ctx
                .world
                .seeds
                .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY)
                && tr_core::loot::roll_luck(rng, ctx.luck, 180) == 0
            {
                // `Type = 667` overrides Pinky and the base pick (`NPC.cs:5261-5264`).
                return slime_at_tile(
                    Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::GoldenSlime),
                    y / 16,
                );
            }
            // A03-0096 / `NPC.cs:4859-4866`: `SpawnNPC(..., -9/-8)` →
            // `NewNPC` seats the slime on the spawn row; no collision-checking
            // surface resolve (which could refuse the spawn after the rolls).
            return slime_row(ctx, x, y / 16, variant);
        }
        // `:4868-4871`: the classic snow-tile arm returns the Ice Slime (147)
        // with no draw (non-remix worlds only).
        if tile_kind == 147 || tile_kind == 161 || ctx.flags.zone_snow {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::IceSlime);
        }
        // `NPC.cs:4872-4876` — the band's TERMINAL `else` (non-remix only):
        // `GetBasicSlimeToSpawn(surface: false, tileType, -1)`.
        return spawn_basic_slime_tile(ctx, rng, x, y / 16, false, tile_kind);
    }
    // ---- the underworld / deep-cavern arms (`NPC.cs:4878-5249`) ----
    // `underworld_depth` is resolved with the bound-NPC rolls above
    // (`NPC.cs:2094-2105`); the underworld arm (`:4878-4926`) precedes the
    // cavern chain (`:4928-5249`) and the two are mutually exclusive.
    if underworld_depth {
        // ---- the underworld branch (`NPC.cs:4878-4926`) ---- the
        // `else if (spawnTileY > Main.maxTilesY - 190)` arm: a terminal
        // else-if chain. The pre-fix port kept only the Fire Imp roll and
        // let a miss fall through into the cavern tail.
        // `:4880-4883`: the remix central band → LavaSlime (59).
        if remix_world
            && (x as f64) > (ctx.world.width as f64) * 0.38 + 50.0
            && (x as f64) < (ctx.world.width as f64) * 0.62
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::LavaSlime);
        }
        // `:4884-4887`: `hardMode && !savedTaxCollector && Next(20) == 0 &&
        // !AnyNPCs(534)` → Demon Tax Collector (534); the hardMode /
        // savedTaxCollector gates short-circuit before the draw.
        if ctx.flags.hard_mode
            && !ctx.world.saved_tax_collector
            && rng.next_max(20) == 0
            && !ctx
                .moon_npc_counts
                .contains(&NpcKind::DemonTaxCollector.cs_id())
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::DemonTaxCollector);
        }
        // `:4888-4891`: `Next(8) == 0` → `SpawnLavaBaitCritters`
        // (`NPC.cs:5857-5884`): `Next(3) != 0` → the day HellButterfly (653),
        // else the night Lavafly (654) after four `Next(fireFlyMultiple)`
        // extras; `Next(3) == 0` → MagmaSnail (655).
        if rng.next_max(8) == 0 {
            if rng.next_max(3) != 0 {
                if day_time {
                    return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::HellButterfly);
                }
                // `NPC.cs:5865-5881`: each `Next(fireFlyMultiple) == 0` spawns
                // an extra Lavafly (654) at `spawnTileX*16+8 ± 16` /
                // `spawnTileY*16 ± 16` (the four pixel offsets, in roll order)
                // before the centre one; `NewNPC`'s For-the-Worthy draw
                // (`:81731-81741`) runs on every extra `SpawnNPC` call (Lavafly
                // has no remap arm, only the `Next(3)` draw).
                let ty = y / 16;
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    if rng.next_max(ctx.world.firefly_multiple) == 0 {
                        if let Some(extra) =
                            Npc::spawn_caster(ctx.world, x + dx, ty + dy, NpcKind::Lavafly)
                        {
                            if ctx
                                .world
                                .seeds
                                .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
                            {
                                let _ = rng.next_max(3);
                            }
                            extras.push(extra);
                        }
                    }
                }
                return Npc::spawn_caster(ctx.world, x, ty, NpcKind::Lavafly);
            }
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::MagmaSnail);
        }
        // `:4892-4895`: `Next(40) == 0 && !AnyNPCs(39)` → Bone Serpent head
        // (39); the draw precedes the roster gate.
        if rng.next_max(40) == 0
            && !ctx
                .moon_npc_counts
                .contains(&NpcKind::BoneSerpentHead.cs_id())
        {
            return Some(Npc::spawn_worm_head(
                ctx.world,
                x,
                y / 16,
                NpcKind::BoneSerpentHead,
            ));
        }
        // `:4896-4899`: `Next(14) == 0` → the Fire Imp (24).
        if rng.next_max(14) == 0 {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::FireImp);
        }
        // `:4900-4914`: `Next(7) == 0` → `Next(10) == 0` Voodoo Demon (66),
        // else hardmode + any mech boss + `Next(5) != 0` Red Devil (156),
        // else Demon (62).
        if rng.next_max(7) == 0 {
            let kind = if rng.next_max(10) == 0 {
                NpcKind::VoodooDemon
            } else if ctx.flags.hard_mode
                && ctx.world.downed_mech_boss_any()
                && rng.next_max(5) != 0
            {
                NpcKind::RedDevil
            } else {
                NpcKind::Demon
            };
            return Npc::spawn_caster(ctx.world, x, y / 16, kind);
        }
        // `:4915-4918`: `Next(3) == 0` → Lava Slime (59).
        if rng.next_max(3) == 0 {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::LavaSlime);
        }
        // `:4919-4922`: `hardMode && downedMechBossAny && Next(5) != 0` →
        // Lavabat (151).
        if ctx.flags.hard_mode
            && ctx.world.downed_mech_boss_any()
            && rng.next_max(5) != 0
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::Lavabat);
        }
        // `:4923-4926`: the terminal `else` → Hellbat (60).
        return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::Hellbat);
    } else {
        // ---- the deep-cavern leading arms (`NPC.cs:4928-5057`) ----
        // `CheckToSpawnRockGolem` (`NPC.cs:4928-4931`, `:5810-5825`):
        // hardmode && (tile 1 or Conversion.Moss) && !ZoneSnow, then
        // Next(50) == 0 and no solid tile at y-4 in x-1..x+1.
        if ctx.flags.hard_mode
            && (tile_kind == 1 || tr_core::tiledata::SET_CONVERSION_MOSS.has(tile_kind))
            && !ctx.flags.zone_snow
        {
            if rng.next_max(50) == 0 {
                // `WorldGen.SolidTile` (`WorldGen.cs:70872-70881`) via the
                // shared `tr_core::edit::solid_tile`: active, non-actuated,
                // TILE_SOLID, non-solidTop, non-halfBrick, slope == 0.
                if !tr_core::edit::solid_tile(ctx.world, x - 1, spawn_tile_y - 4)
                    && !tr_core::edit::solid_tile(ctx.world, x, spawn_tile_y - 4)
                    && !tr_core::edit::solid_tile(ctx.world, x + 1, spawn_tile_y - 4)
                {
                    return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::RockGolem);
                }
            }
        }
        // `NPC.cs:4932-4942`: Next(60) == 0 -> CyanBeetle (218) on snow,
        // else CochinealBeetle (217).
        if rng.next_max(60) == 0 {
            let kind = if ctx.flags.zone_snow {
                NpcKind::CyanBeetle
            } else {
                NpcKind::CochinealBeetle
            };
            return Npc::spawn_caster(ctx.world, x, y / 16, kind);
        }
        // `Player.ZoneCorrupt` directly (`NPC.cs:382`/`:4947`), independent of
        // crimson: the overlap case (both scene flags set) still enters the
        // PigronCorruption arm.
        let zone_corrupt = ctx.flags.zone_corrupt;
        let zone_hallow = ctx.flags.zone_hallow_deep;
        let corrupt_tile = matches!(tile_kind, 147 | 161 | 162 | 163 | 164 | 200);
        // `NPC.cs:4943-4946` — Chaos Elemental (120).
        if matches!(tile_kind, 116 | 117 | 164)
            && ctx.flags.hard_mode
            && !no_worms
            && rng.next_max(8) == 0
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::ChaosElemental);
        }
        // `NPC.cs:4947-4950` — PigronCorruption (170).
        if corrupt_tile
            && !no_worms
            && ctx.flags.hard_mode
            && zone_corrupt
            && rng.next_max(30) == 0
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::PigronCorruption);
        }
        // `NPC.cs:4951-4954` — PigronHallow (171).
        if corrupt_tile
            && !no_worms
            && ctx.flags.hard_mode
            && zone_hallow
            && rng.next_max(30) == 0
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::PigronHallow);
        }
        // `NPC.cs:4955-4958` — PigronCrimson (180).
        if corrupt_tile
            && !no_worms
            && ctx.flags.hard_mode
            && ctx.flags.zone_crimson
            && rng.next_max(30) == 0
        {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::PigronCrimson);
        }
        // `NPC.cs:4959-4962` — Ice Tortoise (154).
        if ctx.flags.hard_mode && ctx.flags.zone_snow && rng.next_max(10) == 0 {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::IceTortoise);
        }
        // `NPC.cs:4963-4977` — the deep-cavern worm roll: `!noWorms &&
        // Next(100) == 0 && !ZoneHallow` (the draw precedes `!ZoneHallow`);
        // hardmode Digger (95), snow SnowFlinx (185), else Giant Worm (10).
        if !no_worms && rng.next_max(100) == 0 && !zone_hallow {
            if ctx.flags.hard_mode {
                return Some(Npc::spawn_worm_head(
                    ctx.world,
                    x,
                    y / 16,
                    NpcKind::DiggerHead,
                ));
            }
            if ctx.flags.zone_snow {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::SnowFlinx);
            }
            return Some(Npc::spawn_worm_head(
                ctx.world,
                x,
                y / 16,
                NpcKind::GiantWormHead,
            ));
        }
        // `NPC.cs:4978-4981` — Snow Flinx (185).
        if ctx.flags.zone_snow && rng.next_max(20) == 0 {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::SnowFlinx);
        }
        // `NPC.cs:4982-4996`: `(!hardMode && Next(10) == 0) || (hardMode &&
        // Next(20) == 0)`; snow/tile 161/147 -> Spiked Ice Slime (184), else
        // Next(3) == 0 -> Black Slime (-6), else Mother Slime (16).
        let slime_roll = if ctx.flags.hard_mode {
            rng.next_max(20) == 0
        } else {
            rng.next_max(10) == 0
        };
        if slime_roll {
            if ctx.flags.zone_snow || matches!(tile_kind, 161 | 147) {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::SpikedIceSlime);
            }
            if rng.next_max(3) == 0 {
                return spawn_slime_row(ctx, rng, x, y / 16, SlimeVariant::Black);
            }
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::MotherSlime);
        }
        // `NPC.cs:4997-5011` — `(!hardMode || WorldGen.Skyblock.lowTiles) &&
        // Next(4) == 0`: jungle -10, snow/tile 161/147 184, else -6.
        if (!ctx.flags.hard_mode || ctx.world.skyblock_low_tiles) && rng.next_max(4) == 0 {
            if ctx.flags.zone_jungle {
                return spawn_slime_row(ctx, rng, x, y / 16, SlimeVariant::Jungle);
            }
            if ctx.flags.zone_snow || matches!(tile_kind, 161 | 147) {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::SpikedIceSlime);
            }
            return spawn_slime_row(ctx, rng, x, y / 16, SlimeVariant::Black);
        }
        // `NPC.cs:5012-5206` — the outer `else if (Main.rand.Next(2) == 0)`
        // block: the inner if-chain runs sequentially, each arm returning on
        // a hit, and the terminal `:5148` `switch (Next(4))` always spawns
        // one of the four skeleton families. The `:5208-5249` chain below
        // is the gate's `else if` sibling (the `Next(2) != 0` path).
        if rng.next_max(2) == 0 {
            // `:5014-5018` — Skeleton Merchant (453).
            if rng.next_max(35) == 0
                && !ctx.flags.zone_shadow_candle
                && !water_tile_probe()
                && !ctx
                    .moon_npc_counts
                    .contains(&NpcKind::SkeletonMerchant.cs_id())
            {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::SkeletonMerchant);
            }
            // `:5019-5023` — Lost Girl / Nymph (195).
            if rng.next_max(80) == 0 {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::LostGirl);
            }
            let deep_half = remix_world
                || (spawn_tile_y as f64) > (ctx.world.rock_layer + ctx.world.height as f64) / 2.0;
            // `:5024-5028` — Rune Wizard (172), hardmode deep.
            if ctx.flags.hard_mode && deep_half && rng.next_max(200) == 0 {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::RuneWizard);
            }
            // `:5029-5033` — Tim (45): `Next(200) == 0 || (offensiveToTim &&
            // Next(50) == 0)` — the `Next(50)` is drawn only when the 200
            // roll misses and `offensiveToTim` holds (`NPC.cs:417-419`: body
            // armor 4256 or 1282..=1287 with head armor != 238).
            if deep_half
                && (rng.next_max(200) == 0
                    || (ctx.flags.offensive_to_tim && rng.next_max(50) == 0))
            {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::Tim);
            }
            // `:5034-5045` — nearMarble: Next(4) != 0, then Next(6) != 0 &&
            // !AnyNPCs(480) && hardmode → Medusa (480) else Hoplite (481).
            if near_marble && rng.next_max(4) != 0 {
                let roll6 = rng.next_max(6) != 0;
                let kind = if roll6
                    && !ctx.moon_npc_counts.contains(&NpcKind::Medusa.cs_id())
                    && ctx.flags.hard_mode
                {
                    NpcKind::Medusa
                } else {
                    NpcKind::GreekSkeleton
                };
                return Npc::spawn_caster(ctx.world, x, y / 16, kind);
            }
            // `:5046-5057` — nearGranite: Next(5) != 0, then Next(6) != 0 &&
            // !AnyNPCs(483) → Granite Elemental (483) else Granite Golem (482).
            if near_granite && rng.next_max(5) != 0 {
                let roll6 = rng.next_max(6) != 0;
                let kind = if roll6
                    && !ctx.moon_npc_counts.contains(&NpcKind::GraniteFlyer.cs_id())
                {
                    NpcKind::GraniteFlyer
                } else {
                    NpcKind::GraniteGolem
                };
                return Npc::spawn_caster(ctx.world, x, y / 16, kind);
            }
            // `:5058-5084` — `hardMode && Next(10) != 0`: `Next(2) == 0` →
            // Armored Viking (197) on snow, the -15 HeavySkeleton
            // (ArmoredSkeleton, `NPCID.FromNetId(-15)` = 77, with the
            // `SetDefaultsFromNetId` 1.15x row) on the deep `Next(5) == 0`,
            // else ArmoredSkeleton (77); `Next(2) != 0` →
            // Icy Merman (206) on snow else Skeleton Archer (110).
            if ctx.flags.hard_mode && rng.next_max(10) != 0 {
                if rng.next_max(2) == 0 {
                    if ctx.flags.zone_snow {
                        return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::ArmoredViking);
                    }
                    if deep_half && rng.next_max(5) == 0 {
                        return spawn_net_id_variant(
                            ctx.world,
                            x,
                            y / 16,
                            NpcKind::ArmoredSkeleton,
                            -15,
                        );
                    }
                    return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::ArmoredSkeleton);
                }
                let kind = if ctx.flags.zone_snow {
                    NpcKind::IcyMerman
                } else {
                    NpcKind::SkeletonArcher
                };
                return Npc::spawn_caster(ctx.world, x, y / 16, kind);
            }
            // `:5085-5089` — `!noWorms && (halloween || ZoneGraveyard) &&
            // Next(30) == 0` → the Ghost (316).
            if !no_worms
                && (ctx.flags.halloween || ctx.flags.zone_graveyard)
                && rng.next_max(30) == 0
            {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::Ghost);
            }
            // `:5090-5094` — `Next(20) == 0` → Undead Miner (44).
            if rng.next_max(20) == 0 {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::UndeadMiner);
            }
            // `:5095-5106` — the snow-tile pair: `Next(15) == 0` →
            // SnowFlinx (185) else Undead Viking (167).
            if matches!(tile_kind, 147 | 161 | 162) {
                let kind = if rng.next_max(15) == 0 {
                    NpcKind::SnowFlinx
                } else {
                    NpcKind::UndeadViking
                };
                return Npc::spawn_caster(ctx.world, x, y / 16, kind);
            }
            // `:5107-5111` — `ZoneSnow` → SnowFlinx (185).
            if ctx.flags.zone_snow {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::SnowFlinx);
            }
            // `:5112-5116` — `Next(3) == 0` → `cavernMonsterType[Next(2),
            // Next(3)]` — the world-id roster (`World::set_world_specific_
            // monsters`, the `136` client store). The roll and BOTH index
            // draws consume exactly where the C#'s do; the grid kinds
            // (494-506) resolve through `kind_from_net_id` and spawn.
            if rng.next_max(3) == 0 {
                let row = rng.next_max(2) as usize;
                let col = rng.next_max(3) as usize;
                let ty = ctx.world.cavern_monster_type[row][col];
                if let Some((kind, _)) = crate::npc::kind_from_net_id(ty) {
                    // `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, ty)`
                    // (`NPC.cs:5112-5116`): Bottom on the spawn tile's top.
                    return Npc::spawn_caster(ctx.world, x, y / 16, kind);
                }
                // Unmodelled grid type: the C# spawns it; the port falls
                // through (documented roster gap, W4-g51 id-136).
            }
            // `:5117-5121` — `ZoneGlowshroom && (tileType == 70 || 190)` →
            // Spore Skeleton (635).
            if ctx.flags.zone_glowshroom && matches!(tile_kind, 70 | 190) {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::SporeSkeleton);
            }
            // `:5122-5126` — `halloween && Next(2) == 0` → `Next(322, 325)`
            // = SkeletonTopHat (322) / SkeletonAstonaut (323) / SkeletonAlien
            // (324).
            if ctx.flags.halloween && rng.next_max(2) == 0 {
                let kind = match rng.next_max(3) {
                    0 => NpcKind::SkeletonTopHat,
                    1 => NpcKind::SkeletonAstonaut,
                    _ => NpcKind::SkeletonAlien,
                };
                return Npc::spawn_caster(ctx.world, x, y / 16, kind);
            }
            // `:5127-5147` — `expertMode && Next(3) == 0` → `num56 =
            // Next(4)`; the C# `if / else if / else if / else` all test
            // `num56 == 0`, so only 0 picks BoneThrowingSkeleton (449) and
            // every other value falls to BoneThrowingSkeleton4 (452).
            if crate::npc::npc_expert_mode(ctx.world) && rng.next_max(3) == 0 {
                let num56 = rng.next_max(4);
                let kind = if num56 == 0 {
                    NpcKind::BoneThrowingSkeleton
                } else {
                    NpcKind::BoneThrowingSkeleton4
                };
                return Npc::spawn_caster(ctx.world, x, y / 16, kind);
            }
            // `:5148-5206` — `switch (Next(4))`: 21 Skeleton (case 0), 201
            // HeadacheSkeleton (1), 202 MisassembledSkeleton (2), 203
            // PantlessSkeleton (3); each then `Next(3) != 0` → the base kind,
            // else `Next(2)` → the big/small size variant: 0 picks the big
            // net id (-47/-49/-51/-53), 1 the small one (-46/-48/-50/-52),
            // each applied with the `SetDefaultsFromNetId` scale row
            // (`NPC.cs:8170-8249`).
            let (kind, net_id): (NpcKind, i16) = match rng.next_max(4) {
                0 => {
                    if rng.next_max(3) != 0 {
                        (NpcKind::Skeleton, 0)
                    } else {
                        (
                            NpcKind::Skeleton,
                            if rng.next_max(2) == 0 { -47 } else { -46 },
                        )
                    }
                }
                1 => {
                    if rng.next_max(3) != 0 {
                        (NpcKind::HeadacheSkeleton, 0)
                    } else {
                        (
                            NpcKind::HeadacheSkeleton,
                            if rng.next_max(2) == 0 { -49 } else { -48 },
                        )
                    }
                }
                2 => {
                    if rng.next_max(3) != 0 {
                        (NpcKind::MisassembledSkeleton, 0)
                    } else {
                        (
                            NpcKind::MisassembledSkeleton,
                            if rng.next_max(2) == 0 { -51 } else { -50 },
                        )
                    }
                }
                _ => {
                    if rng.next_max(3) != 0 {
                        (NpcKind::PantlessSkeleton, 0)
                    } else {
                        (
                            NpcKind::PantlessSkeleton,
                            if rng.next_max(2) == 0 { -53 } else { -52 },
                        )
                    }
                }
            };
            return if net_id == 0 {
                Npc::spawn_caster(ctx.world, x, y / 16, kind)
            } else {
                spawn_net_id_variant(ctx.world, x, y / 16, kind, net_id)
            };
        }
        // `:5208-5249` — the gate-miss `else if` chain (the `Next(2) == 0`
        // branch always returned at the switch, so only a non-zero gate
        // reaches here):
        // `:5208-5211`: `hardMode && (ZoneHallow & (Next(2) == 0))` — the
        // bitwise `&` draws `Next(2)` whenever hardMode holds (even when
        // ZoneHallow is false) → Illuminant Slime (138).
        if ctx.flags.hard_mode {
            let hallow_roll = rng.next_max(2) == 0;
            if zone_hallow && hallow_roll {
                return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::IlluminantSlime);
            }
        }
        // `:5212-5215`: `ZoneJungle` → Jungle Bat (51).
        if ctx.flags.zone_jungle {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::JungleBat);
        }
        // `:5216-5219`: `ZoneGlowshroom && (tileType == 70 || 190)` →
        // Spore Bat (634).
        if ctx.flags.zone_glowshroom && matches!(tile_kind, 70 | 190) {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::SporeBat);
        }
        // `:5220-5223`: `hardMode && ZoneHallow` → Illuminant Bat (137).
        if ctx.flags.hard_mode && zone_hallow {
            return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::IlluminantBat);
        }
        // `:5224-5234`: `hardMode && Next(6) > 0` → `Next(3) == 0` AND a
        // snow tile picks Ice Bat (150), else Giant Bat (93) (the `Next(3)`
        // draw precedes the tile operand).
        if ctx.flags.hard_mode && rng.next_max(6) > 0 {
            let roll = rng.next_max(3) == 0;
            let kind = if roll && matches!(tile_kind, 147 | 161 | 162) {
                NpcKind::IceBat
            } else {
                NpcKind::GiantBat
            };
            return Npc::spawn_caster(ctx.world, x, y / 16, kind);
        }
        // `:5235-5245`: the snow tiles → hardmode Ice Elemental (169) else
        // Ice Bat (150).
        if matches!(tile_kind, 147 | 161 | 162) {
            let kind = if ctx.flags.hard_mode {
                NpcKind::IceElemental
            } else {
                NpcKind::IceBat
            };
            return Npc::spawn_caster(ctx.world, x, y / 16, kind);
        }
        // `:5246-5249`: the terminal `else` → Cave Bat (49). The cavern
        // chain has no slime fallthrough in the C# (the pre-fix port's
        // trailing `GetBasicSlimeToSpawn` was an invention).
        return Npc::spawn_caster(ctx.world, x, y / 16, NpcKind::CaveBat);
    }
}

/// `NPC.SetDefaultsFromNetId`'s non-slime size-variant rows the spawner
/// passes as negative net ids -11..-65: Eater -11/-12 (`:7791-7824`), Angry
/// Bones -13/-14 (`:7825-7842`), Heavy Skeleton -15 (`:7843-7856`), Hornets
/// -16/-17 (`:7857-7876`), Moss Hornets -18..-21 (`:7877-7915`), Crimera
/// -22/-23 (`:7916-7949`), Crimslime -24/-25 (`:7950-7969`), zombies
/// -26..-37/-44/-45 (`:7970-8089`, `:8150-8169`), eyes -38..-43
/// (`:8090-8149`), skeletons -46..-53 (`:8170-8249`), rain zombie -54/-55
/// (`:8250-8269`) and hornets -56..-65 (`:8270-8369`).
///
/// `SetDefaults` first re-curves `sizeScaleOverride` to `(s + s*s) / 2f` on
/// For-the-Worthy (`NPC.cs:8468-8471`), then `SetDefaults_ForNetId` applies
/// the scaled box/stats (`:17836-17851`); the per-case rows also multiply
/// -11/-12/-22/-23 by 1.3 on remix (and -12 on getGood), give -14 a further
/// life/damage ×1.1 and npcSlots = 2, -15 a 1.5384616 life factor, height 44
/// and npcSlots = 2, and leave -13's npcSlots / knockBackResist unscaled.
fn spawn_net_id_variant(
    world: &World,
    x_tile: i32,
    ground_y: i32,
    kind: NpcKind,
    net_id: i16,
) -> Option<Npc> {
    let mut n = Npc::spawn_caster(world, x_tile, ground_y, kind)?;
    let base_scale: f32 = match net_id {
        -11 => 0.85,
        -12 => 1.15,
        -13 => 0.9,
        -14 => 1.15,
        -15 => 1.15,
        -16 => 0.85,
        -17 => 1.2,
        -18 => 0.8,
        -19 => 0.9,
        -20 => 1.1,
        -21 => 1.2,
        -22 => 0.85,
        -23 => 1.15,
        -24 => 0.85,
        -25 => 1.15,
        -26 => 0.9,
        -27 => 1.1,
        -28 => 0.85,
        -29 => 1.15,
        -30 => 0.93,
        -31 => 1.13,
        -32 => 0.89,
        -33 => 1.11,
        -34 => 0.87,
        -35 => 1.13,
        -36 => 0.92,
        -37 => 1.08,
        -38 => 1.15,
        -39 => 1.1,
        -40 => 0.9,
        -41 => 0.85,
        -42 => 1.1,
        -43 => 1.15,
        -44 => 0.87,
        -45 => 1.05,
        -46 => 0.9,
        -47 => 1.1,
        -48 => 0.93,
        -49 => 1.07,
        -50 => 0.87,
        -51 => 1.13,
        -52 => 0.85,
        -53 => 1.15,
        -54 => 0.9,
        -55 => 1.1,
        -56 => 0.85,
        -57 => 1.25,
        -58 => 0.8,
        -59 => 1.15,
        -60 => 0.92,
        -61 => 1.1,
        -62 => 0.78,
        -63 => 1.16,
        -64 => 0.87,
        -65 => 1.21,
        _ => return Some(n),
    };
    let remix = world
        .seeds
        .contains(tr_core::seeds::SeedFlags::REMIX);
    let good_world = world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    let mut scale = base_scale;
    // `NPC.cs:7793-7796`, `:7810-7813`, `:7919-7922`, `:7938-7941`.
    if (net_id == -11 && remix)
        || (net_id == -12 && (remix || good_world))
        || (matches!(net_id, -22 | -23) && remix)
    {
        scale *= 1.3;
    }
    // `NPC.cs:8468-8471`: For-the-Worthy re-curves the override before the
    // box and stats are baked.
    if good_world {
        scale = (scale + scale * scale) / 2.0;
    }
    let (bw, bh) = kind.size();
    let w = (bw * scale) as i32;
    let mut h = (bh * scale) as i32;
    if h == 16 || h == 32 {
        h += 1;
    }
    let is_heavy = net_id == -15;
    let is_big_bones = net_id == -14;
    let height = if is_heavy { 44.0 } else { h as f32 };
    let base_life = n.max_hp as f32;
    let base_damage = kind.contact_damage() as f32;
    let base_defense = n.defense() as f32;
    let base_value = n.value();
    let base_kb = n.knock_back_resist();
    let base_slots = npc_slots(&n);
    let life = if is_heavy {
        (base_life * 1.5384616f32) as i32
    } else if is_big_bones {
        ((base_life * scale) as f64 * 1.1) as i32
    } else {
        (base_life * scale) as i32
    };
    let damage = if is_heavy || is_big_bones {
        ((base_damage * scale) as f64 * 1.1) as i32
    } else {
        (base_damage * scale) as i32
    };
    n.x = x_tile as f32 * TILE_PX + 8.0 - w as f32 * 0.5;
    n.y = ground_y as f32 * TILE_PX - height;
    n.old_x = n.x;
    n.old_y = n.y;
    n.scale = scale;
    n.size_override = Some((w as f32, height));
    n.max_hp = life;
    n.hp = life;
    n.defense_override = Some((base_defense * scale) as i32);
    n.damage_override = Some(damage);
    n.value_override = Some((base_value * scale) as i32 as f32);
    n.npc_slots = if is_heavy || is_big_bones {
        2.0
    } else if net_id == -13 {
        base_slots
    } else {
        base_slots * scale
    };
    n.kb_resist_override = if net_id == -13 {
        None
    } else {
        Some(base_kb * (2.0 - scale))
    };
    Some(n)
}

/// `Spawner.SpawnAnNPC`'s `else if (this.invaders)` kind ladder
/// (`NPC.cs:1424-1541`) — the per-type tables in the vanilla roll order:
/// one `Main.rand.Next(n)` per arm exactly where the C# draws it (the
/// `rand01(&mut u64)` float-threshold stand-in that drew from the item
/// stream is retired — S1-A-10's one-stream contract), the kind per arm
/// resolved through the port's bestiary net id so the spawned net id is
/// the C#'s. (The port's kind *names* for a few ids are shifted vs
/// 1.4.5's `NPCID.cs` — net 26/27/28/111 and net 144/145 ride the
/// pre-existing bestiary mapping; the names are the roster pass's
/// concern, the ids are what loot/AI resolve.)
///
/// Deviations (documented): the Flying Dutchman arm's boss-minion follow-up
/// is out of scope — the window's `Next(20)` still consumes where the
/// vanilla's gate hits; `invasionSize < invasionSizeStart / 2` reads through
/// the raw integer pair the ctx carries. The `!Collision.SolidTiles` gate
/// (`NPC.cs:1472`) reads the spawn tile through `spawn_tx`/`spawn_ty`.
pub(crate) fn invasion_spawn_pick(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    spawn_tx: i32,
    spawn_ty: i32,
) -> Option<NpcKind> {
    // `invasionType == 1`, the goblin army (`:1426-1451`): the hardmode
    // Summoner 1/30 while none alive (471), then the Sorcerer 1/9 (29), the
    // Peon 1/5 (26), the Archer 1/3 (111), the Thief 1/3 (27), else the
    // Warrior (28). The kinds map by VANILLA type (review P1-1/P2).
    if ctx.invasion_type == 1 {
        if ctx.flags.hard_mode && !ctx.invasion_summoner_alive && rng.next_max(30) == 0 {
            return Some(NpcKind::GoblinSummoner); // 471
        }
        if rng.next_max(9) == 0 {
            return Some(NpcKind::GoblinSorcerer); // 29
        }
        if rng.next_max(5) == 0 {
            return Some(NpcKind::GoblinPeon); // 26
        }
        if rng.next_max(3) == 0 {
            return Some(NpcKind::GoblinArcher); // 111
        }
        if rng.next_max(3) == 0 {
            return Some(NpcKind::GoblinThief); // 27
        }
        return Some(NpcKind::GoblinWarrior); // 28
    }
    // `invasionType == 2`, the frost legion (`:1453-1466`): the Balla
    // 1/7 (145), the Snowman Gangsta 1/3 (143), else the Stabby (144) —
    // matching the vanilla NPCID names.
    if ctx.invasion_type == 2 {
        if rng.next_max(7) == 0 {
            return Some(NpcKind::SnowBalla); // 145
        }
        if rng.next_max(3) == 0 {
            return Some(NpcKind::SnowmanGangsta); // 143
        }
        return Some(NpcKind::MisterStabby); // 144
    }
    // `invasionType == 3`, the pirates (`:1460-1484`): the Flying Dutchman
    // window (`invasionSize < invasionSizeStart / 2`, the drained
    // fraction's second half) draws `Next(20)` (491), the Captain 1/30
    // while none alive (216), then the Crossbower's net 215 (1/11 — the
    // port's Corsair kind), the Parrot 252 (1/9), the Deadeye's net 214
    // (1/7 — the Archer kind), the Corsair's net 213 (1/3 — the
    // CaptainsMate kind), else the Deckhand (212).
    if ctx.invasion_type == 3 {
        // `:1472`: `invasionSize < invasionSizeStart / 2` — an INTEGER
        // divide with no upper bound (the pre-fix fraction read was off by
        // one on odd starts); `Main.rand.Next(20) == 0` is drawn BEFORE the
        // `!AnyNPCs(491)` gate, and the `!Collision.SolidTiles(spawnTileX -
        // 20, spawnTileX + 20, spawnTileY - 40, spawnTileY - 10)` scan
        // follows it (`NPC.cs:1472`).
        if ctx.invasion_size_start > 0
            && ctx.invasion_size < ctx.invasion_size_start / 2
            && rng.next_max(20) == 0
            && !ctx.moon_npc_counts.contains(&491)
            && !crate::npc_ai_town::solid_tiles(
                ctx.world,
                spawn_tx - 20,
                spawn_tx + 20,
                spawn_ty - 40,
                spawn_ty - 10,
            )
        {
            return Some(NpcKind::FlyingDutchman); // 491
        }
        if rng.next_max(30) == 0 && !ctx.invasion_captain_alive {
            return Some(NpcKind::PirateCaptain); // 216
        }
        if rng.next_max(11) == 0 {
            return Some(NpcKind::PirateCorsair); // 215
        }
        if rng.next_max(9) == 0 {
            return Some(NpcKind::Parrot); // 252
        }
        if rng.next_max(7) == 0 {
            return Some(NpcKind::PirateArcher); // 214
        }
        if rng.next_max(3) == 0 {
            return Some(NpcKind::PirateCaptainsMate); // 213
        }
        return Some(NpcKind::PirateDeckhand); // 212
    }
    // The martian madness table (`:1487-1540`); the C#'s
    // `if (Main.invasionType != 4) return;` guard — an unknown type spawns
    // nothing and consumes nothing.
    if ctx.invasion_type != 4 {
        return None;
    }
    // The roll order is vanilla: num6 (`Next(7)`), then the Saucer gate —
    // `(Next(45) == 0) & flag6` is a bitwise `&`: the draw fires even when
    // the 30%-progress window is closed (`:1494`, `:1500`).
    let num6 = rng.next_max(7);
    let flag6 = ctx.invasion_progress_30 && !ctx.invasion_saucer_alive;
    if rng.next_max(45) == 0 && flag6 {
        return Some(NpcKind::MartianSaucerCore); // 395
    }
    if num6 >= 6 {
        // The rider arm (`:1500-1513`): the Saucer gate again (`Next(20)`
        // `& flag6`), else `Next(2)` — the Scutlix Rider's net 390 (0) or
        // the Engineer (386).
        if rng.next_max(20) == 0 && flag6 {
            return Some(NpcKind::MartianSaucerCore); // 395
        }
        return if rng.next_max(2) == 0 {
            Some(NpcKind::ScutlixRider) // 390
        } else {
            Some(NpcKind::MartianEngineer) // 386
        };
    }
    if num6 >= 4 {
        // The ray arm (`:1514-1520`): `num8 = Next(5)` — <2 the RayGunner
        // (382), >=4 the Drone (388), else the BrainScrambler (381).
        let num8 = rng.next_max(5);
        return Some(match num8 {
            0 | 1 => NpcKind::RayGunner,      // 382
            2 | 3 => NpcKind::BrainScrambler, // 381
            _ => NpcKind::MartianDrone,       // 388
        });
    }
    // The ground chain (`:1521-1540`): `num9 = Next(4)`; the 3 arm walks
    // the Martian Walker in while none alive (520) and re-rolls `Next(3)`
    // otherwise; then 0 → the Gray Grunt (385), 1 → the Giga Zapper (389),
    // else the Officer (383).
    let mut num9 = rng.next_max(4);
    if num9 == 3 {
        if !ctx.invasion_walker_alive {
            return Some(NpcKind::MartianWalker); // 520
        }
        num9 = rng.next_max(3);
    }
    Some(match num9 {
        0 => NpcKind::GrayGrunt,      // 385
        1 => NpcKind::GigaZapper,     // 389
        _ => NpcKind::MartianOfficer, // 383
    })
}

// ---- S1-F-13: the moon-event roster ladders (`NPC.cs:2804-3548`) ----

/// One arm of a moon roster ladder: draws the arm's roll on the spawner stream
/// and, when it hits and the `CountNPCS(id) < cap` gate is open, records the
/// vanilla `NPC.type`. `cap` is `Some(c)` for the C#'s `CountNPCS(id) < c`
/// (`Some(1)` = `!AnyNPCs(id)`) and `None` for an ungated roll. Returns
/// whether the arm's whole condition held — the C#'s `else if` chain draws the
/// next roll only while the previous arm's did not.
fn moon_arm(
    ctx: &SpawnContext,
    picked: &mut Option<u16>,
    rng: &mut UnifiedRandom,
    n: i32,
    cap: Option<i32>,
    kind: u16,
) -> bool {
    let count = ctx.moon_npc_counts.iter().filter(|&&t| t == kind).count() as i32;
    moon_arm_count(picked, rng, n, cap, kind, count)
}

/// [`moon_arm`] with the live count explicit — the production path reads
/// the ctx's roster scan; the tests close a gate to prove the `CountNPCS`
/// cap actually gates the arm (a closed cap suppresses the pick and the C#'s
/// `else if` chain advances to the next arm).
fn moon_arm_count(
    picked: &mut Option<u16>,
    rng: &mut UnifiedRandom,
    n: i32,
    cap: Option<i32>,
    kind: u16,
    count: i32,
) -> bool {
    let hit = rng.next_max(n) == 0 && cap.map_or(true, |c| count < c);
    if hit && picked.is_none() {
        *picked = Some(kind);
    }
    hit
}

/// A C# `else if` chain in the vanilla arm order: each arm draws its roll while
/// no earlier arm fired (the `else if` short-circuit), and the chain falls
/// through to `fallback` — the C#'s final `else` type, or `None` for the snow
/// wave 14, whose chain has no `else` (`NPC.cs:2958`).
fn moon_chain<F>(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    arms: &[(i32, Option<i32>, u16)],
    fallback: F,
) -> Option<u16>
where
    F: FnOnce(&mut UnifiedRandom) -> Option<u16>,
{
    let mut picked: Option<u16> = None;
    for (n, cap, kind) in arms {
        if picked.is_some() {
            break;
        }
        moon_arm(ctx, &mut picked, rng, *n, *cap, *kind);
    }
    if picked.is_none() {
        fallback(rng)
    } else {
        picked
    }
}

/// The frost-moon roster ladder: `SpawnAnNPC`'s
/// `!Main.dayTime && Main.snowMoon` arm (`NPC.cs:2804-3222`), transcribed with
/// the vanilla branch order — the 341 head (`:2807`) at every wave, the
/// `waveNumber >= 20` boss trio (`:2812`), the `>= 19 … >= 15` ladder
/// (`:2832`), then the `switch (waveNumber)` cases (`:2956`).
///
/// Returns the `NPC.type` the arm would spawn. `None` is the C#'s only
/// no-spawn outcome: the wave-20 trio behind a reached boss cap (`:2815`).
/// `S1-F-13c` slices A+B port all 15 frost kinds (338-352) - every pick
/// decodes through [`crate::npc::NpcKind::moon_wave_kind`] and spawns.
fn frost_moon_ladder(ctx: &SpawnContext, rng: &mut UnifiedRandom) -> Option<u16> {
    let wave = ctx.world.wave_number;
    // The 341 head (`:2807-2811`) runs at every wave, before the `>= 20`
    // check, and is the block's only arm that returns on a hit.
    if rng.next_max(30) == 0
        && (ctx.moon_npc_counts.iter().filter(|&&t| t == 341).count() as i32) < 4
    {
        return Some(341);
    }
    if wave >= 20 {
        // `num44 = Next(3)` (`:2814`) is drawn BEFORE the boss-cap gate
        // (`:2815`): the stream consumes even when the cap is reached.
        let num44 = rng.next_max(3);
        if moon_boss_cap_reached_for(ctx.moon_boss_cap_count, ctx.active_players) {
            return None;
        }
        return Some(match num44 {
            0 => 345,
            1 => 346,
            _ => 344,
        });
    }
    // The `waveNumber >= 19 … >= 15` ladder (`NPC.cs:2832-2954`): the C#'s
    // sequential `if (waveNumber >= N) { … return; }` chain — a wave takes the
    // first branch it reaches, then the switch below.
    if wave >= 19 {
        return moon_chain(
            ctx,
            rng,
            &[(10, Some(4), 345), (10, Some(5), 346), (10, Some(7), 344)],
            |_| Some(343),
        );
    }
    if wave >= 18 {
        return moon_chain(
            ctx,
            rng,
            &[
                (10, Some(3), 345),
                (10, Some(4), 346),
                (10, Some(6), 344),
                (3, None, 348),
                (3, None, 351),
            ],
            |_| Some(343),
        );
    }
    if wave >= 17 {
        return moon_chain(
            ctx,
            rng,
            &[
                (10, Some(2), 345),
                (10, Some(3), 346),
                (10, Some(5), 344),
                (4, None, 347),
                (2, None, 351),
            ],
            |_| Some(343),
        );
    }
    if wave >= 16 {
        return moon_chain(
            ctx,
            rng,
            &[(10, Some(2), 345), (10, Some(2), 346), (10, Some(4), 344), (2, None, 352)],
            |_| Some(343),
        );
    }
    if wave >= 15 {
        return moon_chain(
            ctx,
            rng,
            &[(10, Some(1), 345), (10, Some(2), 346), (10, Some(3), 344), (3, None, 347)],
            |_| Some(343),
        );
    }
    // The `switch (waveNumber)` (`NPC.cs:2956-3222`): the C#'s cases 14 … 2
    // plus the default — wave 1 (and any out-of-range value) takes the default.
    match wave {
        // `NPC.cs:2958` — case 14's `else if` chain has NO final `else`: when
        // all four arms miss, the C# spawns nothing.
        14 => moon_chain(
            ctx,
            rng,
            &[(10, Some(1), 345), (10, Some(1), 346), (10, Some(1), 344), (3, None, 343)],
            |_| None,
        ),
        13 => moon_chain(
            ctx,
            rng,
            &[
                (10, Some(1), 345),
                (10, Some(1), 346),
                (3, None, 352),
                (6, None, 343),
                (3, None, 342),
            ],
            |_| Some(347),
        ),
        12 => moon_chain(
            ctx,
            rng,
            &[(10, Some(1), 345), (10, Some(1), 344), (8, None, 343), (3, None, 342)],
            // `Main.rand.Next(338, 341)` (`:3021`) IS the chosen type.
            |r| Some(338 + r.next_max(3) as u16),
        ),
        11 => moon_chain(ctx, rng, &[(10, Some(1), 345), (6, None, 352), (2, None, 342)], |r| {
            Some(338 + r.next_max(3) as u16)
        }),
        10 => moon_chain(
            ctx,
            rng,
            &[
                (10, Some(1), 346),
                (10, Some(2), 344),
                (6, None, 351),
                (3, None, 348),
                (3, None, 347),
            ],
            |r| Some(338 + r.next_max(3) as u16),
        ),
        9 => moon_chain(
            ctx,
            rng,
            &[(10, Some(1), 346), (10, Some(1), 344), (2, None, 348), (3, None, 347)],
            |_| Some(342),
        ),
        8 => moon_chain(
            ctx,
            rng,
            &[(10, Some(1), 346), (8, None, 351), (3, None, 348), (3, None, 347)],
            |_| Some(350),
        ),
        7 => moon_chain(ctx, rng, &[(10, Some(1), 346), (3, None, 342), (4, None, 350)], |r| {
            Some(338 + r.next_max(3) as u16)
        }),
        6 => moon_chain(ctx, rng, &[(10, Some(2), 344), (4, None, 347), (2, None, 348)], |_| Some(350)),
        5 => moon_chain(ctx, rng, &[(10, Some(1), 344), (4, None, 350), (8, None, 348)], |r| {
            Some(338 + r.next_max(3) as u16)
        }),
        4 => moon_chain(ctx, rng, &[(10, Some(1), 344), (4, None, 350), (3, None, 342)], |r| {
            Some(338 + r.next_max(3) as u16)
        }),
        3 => moon_chain(ctx, rng, &[(8, None, 348), (4, None, 350), (3, None, 342)], |r| {
            Some(338 + r.next_max(3) as u16)
        }),
        2 => moon_chain(ctx, rng, &[(3, None, 350)], |r| Some(338 + r.next_max(3) as u16)),
        _ => moon_chain(ctx, rng, &[(3, None, 342)], |r| Some(338 + r.next_max(3) as u16)),
    }
}

/// The 327-arm quirk of the pumpkin cases 18/17/15/14 (`NPC.cs:3273`/`:3291`/
/// `3335`/`:3357`): the leading 327 `if` is a SEPARATE statement from the
/// `else if` chain after it, so its roll always draws — and when both fire the
/// C# spawns BOTH NPCs in one attempt (the 327 first, then the chain's pick;
/// the stream stays 1:1). Returns `(lead, chain)`: the standalone 327 pick and
/// the `else if` chain's pick, spawned in that order.
fn pumpkin_327_chain<F>(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    n: i32,
    cap: Option<i32>,
    chain: &[(i32, Option<i32>, u16)],
    fallback: F,
) -> (Option<u16>, Option<u16>)
where
    F: FnOnce(&mut UnifiedRandom) -> Option<u16>,
{
    let mut picked = None;
    moon_arm(ctx, &mut picked, rng, n, cap, 327);
    // `NPC.cs:81731-81741`: the fired lead 327 `SpawnNPC` runs its NewNPC
    // For-the-Worthy `Next(3)` at its trigger slot, BEFORE the chain's
    // rolls (`:3277-3288` / `:3295-3305` / `:3339-3349` / `:3361-3379`).
    // The caller pushes the already-drawn lead without another FTW roll.
    if picked.is_some()
        && ctx
            .world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
    {
        let _ = rng.next_max(3);
    }
    (picked, moon_chain(ctx, rng, chain, fallback))
}

/// The pumpkin-moon roster ladder: `SpawnAnNPC`'s `!Main.dayTime &&
/// Main.pumpkinMoon` arm (`NPC.cs:3234-3558`) — the `waveNumber >= 20` boss
/// trio (`:3237`) and the `switch (waveNumber2)` cases (`:3256`). Returns
/// `(lead, chain)`: `lead` is the standalone leading 327 `if` of cases
/// 18/17/15/14 (`NPC.cs:3273`/`:3291`/`:3335`/`:3357`), `chain` the
/// `if`/`else if` chain's pick (the only pick — same slot as
/// [`frost_moon_ladder`]'s — for every other wave). Both spawn, in that order,
/// when both are `Some` (a double hit). Every pick is one of the 16 Pumpkin
/// Moon wave kinds (305-314/315/325/326/327/329/330), ported since `S1-F-13b`
/// Phase 2 — the moon arm maps it through
/// [`crate::npc::NpcKind::moon_wave_kind`] and spawns it at the found tile.
fn pumpkin_moon_ladder(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
) -> (Option<u16>, Option<u16>) {
    let wave = ctx.world.wave_number;
    if wave >= 20 {
        // The trio sits WHOLLY inside `!reachedInvasionBossCap` (`:3239`): a
        // reached cap draws nothing and spawns nothing.
        if moon_boss_cap_reached_for(ctx.moon_boss_cap_count, ctx.active_players) {
            return (None, None);
        }
        let mut picked = None;
        if moon_arm(ctx, &mut picked, rng, 2, Some(2), 327) {
            return (None, picked); // 327
        }
        // `Next(3) != 0 && CountNPCS(325) < 2` (`:3245`) — the inverted roll.
        if rng.next_max(3) != 0
            && (ctx.moon_npc_counts.iter().filter(|&&t| t == 325).count() as i32) < 2
        {
            return (None, Some(325));
        }
        // The 315 arm (`:3249`) draws no roll.
        if (ctx.moon_npc_counts.iter().filter(|&&t| t == 315).count() as i32) < 3 {
            return (None, Some(315));
        }
        return (None, None);
    }
    match wave {
        19 => {
            // `:3258-3271`: 327, 325, then the 315 arm whose gate ALSO carries
            // `!reachedInvasionBossCap`; the case has no final `else`.
            let mut picked = None;
            if !moon_arm(ctx, &mut picked, rng, 5, Some(2), 327)
                && !moon_arm(ctx, &mut picked, rng, 5, Some(2), 325)
                && !moon_boss_cap_reached_for(ctx.moon_boss_cap_count, ctx.active_players)
                && (ctx.moon_npc_counts.iter().filter(|&&t| t == 315).count() as i32) < 5
            {
                picked = Some(315);
            }
            (None, picked)
        }
        18 => pumpkin_327_chain(ctx, rng, 7, Some(2), &[(7, Some(2), 325), (7, Some(3), 315)], |_| Some(330)),
        17 => pumpkin_327_chain(
            ctx,
            rng,
            7,
            Some(2),
            &[(7, Some(2), 325), (7, Some(2), 315), (3, None, 330)],
            |_| Some(329),
        ),
        16 => (
            None,
            moon_chain(
                ctx,
                rng,
                &[(10, Some(2), 327), (10, Some(2), 315), (6, None, 330), (3, None, 329)],
                |_| Some(326),
            ),
        ),
        15 => pumpkin_327_chain(
            ctx,
            rng,
            10,
            Some(1),
            &[(7, Some(2), 325), (5, None, 330), (3, None, 326)],
            |r| Some(305 + r.next_max(10) as u16),
        ),
        14 => pumpkin_327_chain(
            ctx,
            rng,
            10,
            Some(1),
            &[
                (7, Some(2), 325),
                (10, Some(1), 315),
                (10, None, 330),
                (7, None, 329),
                (3, None, 326),
            ],
            |r| Some(305 + r.next_max(10) as u16),
        ),
        13 => (
            None,
            moon_chain(
                ctx,
                rng,
                &[(7, Some(2), 325), (10, Some(2), 315), (6, None, 330), (3, None, 329)],
                |_| Some(326),
            ),
        ),
        12 => (None, moon_chain(ctx, rng, &[(5, Some(1), 327)], |_| Some(330))),
        11 => (None, moon_chain(ctx, rng, &[(7, Some(2), 325), (3, None, 330)], |_| Some(326))),
        10 => (
            None,
            moon_chain(ctx, rng, &[(10, Some(1), 327), (3, None, 329)], |r| {
                Some(305 + r.next_max(10) as u16)
            }),
        ),
        9 => (
            None,
            moon_chain(
                ctx,
                rng,
                &[(10, Some(2), 325), (8, None, 330), (5, None, 329), (2, None, 326)],
                |r| Some(305 + r.next_max(10) as u16),
            ),
        ),
        8 => (None, moon_chain(ctx, rng, &[(8, Some(2), 315), (4, None, 330)], |_| Some(329))),
        7 => (None, moon_chain(ctx, rng, &[(7, Some(2), 325), (4, None, 330)], |_| Some(329))),
        6 => (
            None,
            moon_chain(ctx, rng, &[(7, Some(2), 325), (2, None, 326)], |r| {
                Some(305 + r.next_max(10) as u16)
            }),
        ),
        5 => (None, moon_chain(ctx, rng, &[(10, Some(1), 315)], |_| Some(329))),
        4 => {
            // Verbatim quirk (`NPC.cs:3521-3524`): the roll gates on
            // `!AnyNPCs(325)` but the arm spawns 330 — the cap must count the
            // GATE kind 325, not the spawned 330 (`moon_chain`'s generic
            // count-by-kind would count the wrong family).
            let mut picked = None;
            let gate_count = ctx.moon_npc_counts.iter().filter(|&&t| t == 325).count() as i32;
            moon_arm_count(&mut picked, rng, 8, Some(1), 330, gate_count);
            if picked.is_some() {
                return (None, picked);
            }
            (
                None,
                moon_chain(ctx, rng, &[(2, None, 326)], |r| Some(305 + r.next_max(10) as u16)),
            )
        }
        3 => (None, moon_chain(ctx, rng, &[(3, None, 329)], |_| Some(326))),
        2 => (
            None,
            moon_chain(ctx, rng, &[(3, None, 326)], |r| Some(305 + r.next_max(10) as u16)),
        ),
        // `:3554` — the C#'s default: no roll gate, the type is `Next(305, 315)`.
        _ => (None, Some(305 + rng.next_max(10) as u16)),
    }
}

/// `NPC.Spawner.GetGnomeChance` (`NPC.cs:5388-5411`): the gnome roll
/// denominator the two gnome arms (`:3632`/`:3636`) read.
fn gnome_chance(ctx: &SpawnContext) -> i32 {
    let remix = ctx.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    let mut num = 10;
    if ctx.world.skyblock_low_tiles {
        if remix {
            num = 20;
        } else {
            num *= 20;
            if ctx.moon_npc_counts.contains(&624) {
                num *= 20;
            }
        }
    }
    if remix {
        num /= 2;
    }
    num
}

/// `NPC.Spawner.SpawnHornet` (`NPC.cs:5296-5361`): the `Next(8)` family
/// pick, then the two short-circuited `Next(4)` variant rolls. Returns the
/// signed net id: -56..-65 for the five coloured `231..235` families, -16/-17
/// for the default `42` Hornet, else the base `231..235`/`42`.
fn spawn_hornet_pick(rng: &mut UnifiedRandom) -> i16 {
    let pick = rng.next_max(8);
    let (small, large, base) = match pick {
        0 => (-56i16, -57i16, 231i16),
        1 => (-58, -59, 232),
        2 => (-60, -61, 233),
        3 => (-62, -63, 234),
        4 => (-64, -65, 235),
        _ => (-16, -17, 42),
    };
    if rng.next_max(4) == 0 {
        return small;
    }
    if rng.next_max(4) == 0 {
        return large;
    }
    base
}

/// The four `Next(10) == 0` MossHornet variant branches (`NPC.cs:3845-3864`,
/// `:3898-3909`): the first hit picks -21/-20/-19/-18, all four misses 176.
fn roll_moss_hornet_variant(rng: &mut UnifiedRandom) -> i16 {
    for net_id in [-21i16, -20, -19, -18] {
        if rng.next_max(10) == 0 {
            return net_id;
        }
    }
    176
}

/// The `SpawnHornet(spawnTileX, spawnTileY)` call: resolves the selected
/// signed net id through `FromNetId` and spawns it with the variant scale/
/// stats for negative ids (base 42/231..235 for positive ones).
fn spawn_hornet_arm(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y_tile: i32,
) -> Option<Npc> {
    let net_id = spawn_hornet_pick(rng);
    if net_id < 0 {
        let (kind, _) = crate::npc::kind_from_net_id(net_id as i32)?;
        spawn_net_id_variant(ctx.world, x, y_tile, kind, net_id)
    } else {
        spawn_net_id(ctx, x, y_tile, net_id as i32)
    }
}

/// `NPC.Spawner.SpawnFrog` (`NPC.cs:5628-5642`): the bound-yellow-slime /
/// gold frog / frog ladder.
fn spawn_frog(ctx: &SpawnContext, rng: &mut UnifiedRandom, x: i32, y_tile: i32) -> Option<Npc> {
    if !ctx.world.unlocked_slime_yellow_spawn
        && tr_core::loot::roll_luck(rng, ctx.luck, 30) == 0
        && !ctx.moon_npc_counts.contains(&687)
    {
        return Npc::spawn_caster(ctx.world, x, y_tile, NpcKind::BoundTownSlimeYellow); // 687
    }
    if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
        return Npc::spawn_caster(ctx.world, x, y_tile, NpcKind::GoldFrog); // 445
    }
    Npc::spawn_caster(ctx.world, x, y_tile, NpcKind::Frog) // 361
}

/// `NPC.GetGemSquirrelToSpawn` (`NPC.cs:5724-5752`): `Next(100)` →
/// 644/645/643/642/641/640/639 (the gem-squirrel ladder).
fn gem_squirrel_to_spawn(rng: &mut UnifiedRandom) -> i32 {
    let num = rng.next_max(100);
    if num < 5 {
        644
    } else if num < 13 {
        645
    } else if num < 23 {
        643
    } else if num < 35 {
        642
    } else if num < 51 {
        641
    } else if num < 72 {
        640
    } else {
        639
    }
}

/// `NPC.GetGemBunnyToSpawn` (`NPC.cs:5694-5722`): `Next(100)` →
/// 651/652/650/649/648/647/646 (the gem-bunny ladder).
fn gem_bunny_to_spawn(rng: &mut UnifiedRandom) -> i32 {
    let num = rng.next_max(100);
    if num < 5 {
        651
    } else if num < 13 {
        652
    } else if num < 23 {
        650
    } else if num < 35 {
        649
    } else if num < 51 {
        648
    } else if num < 72 {
        647
    } else {
        646
    }
}

/// `NPC.SpawnLavaBaitCritters` (`NPC.cs:5857-5884`): `Next(3) != 0` →
/// HellButterfly (653) by day, else four `Next(fireFlyMultiple)` Lavafly
/// (654) extras at the ±16 px neighbours then the centre one; `Next(3) == 0`
/// → MagmaSnail (655). Extras land in `extras` in C# spawn order ahead of
/// the returned primary (each spawned extra consumes `NewNPC`'s
/// For-the-Worthy `Next(3)`, `NPC.cs:81731-81741`).
fn spawn_lava_bait_critters(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y_tile: i32,
    extras: &mut Vec<Npc>,
) -> Option<Npc> {
    if rng.next_max(3) != 0 {
        if ctx.day_time {
            return Npc::spawn_caster(ctx.world, x, y_tile, NpcKind::HellButterfly); // 653
        }
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            if rng.next_max(ctx.world.firefly_multiple) == 0 {
                if let Some(extra) =
                    Npc::spawn_caster(ctx.world, x + dx, y_tile + dy, NpcKind::Lavafly) // 654
                {
                    if ctx
                        .world
                        .seeds
                        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
                    {
                        let _ = rng.next_max(3);
                    }
                    extras.push(extra);
                }
            }
        }
        return Npc::spawn_caster(ctx.world, x, y_tile, NpcKind::Lavafly); // 654
    }
    Npc::spawn_caster(ctx.world, x, y_tile, NpcKind::MagmaSnail) // 655
}

/// The single session player as `NPC.TargetClosest` sees it, rebuilt from
/// the spawner's player feed: `player_pos` is `Player.position` and
/// `player_center` is `Player.Center`, so the box extents recover the live
/// (mount-resized) hitbox; a minimal test ctx whose corners coincide falls
/// back to the stock 20×42 player box. The fields the spawner does not
/// carry stay neutral (a fairy critter is never a `npcTypeNoAggro` kind).
fn spawner_player_candidate(ctx: &SpawnContext<'_>) -> crate::npc_target::TargetCandidate {
    let w = (ctx.player_center.0 - ctx.player_pos.0) * 2.0;
    let h = (ctx.player_center.1 - ctx.player_pos.1) * 2.0;
    crate::npc_target::TargetCandidate {
        active: true,
        dead: false,
        ghost: false,
        x: ctx.player_pos.0,
        y: ctx.player_pos.1,
        width: if w >= 2.0 { w.round() as i32 } else { crate::player::WIDTH as i32 },
        height: if h >= 2.0 { h.round() as i32 } else { crate::player::HEIGHT as i32 },
        aggro: 0,
        item_animation: 0,
        npc_type_no_aggro: false,
        tank_pet: None,
    }
}

/// The else-if arms between the moon-event ladders and the corrupt
/// Devourer arm (`NPC.cs:3559-3710`): the eclipse ladder (`:3559-3622`),
/// `CheckToSpawnUndergroundFairy` (`:3623-3631`), the two gnome arms
/// (`:3632-3639`) and the `tileType == 70` mushroom ladders (`:3640-3710`).
///
/// `None` = no arm matched (the C# `else if` chain falls through to the
/// next arm); `Some(outcome)` = an arm matched and its body ran (the body's
/// spawned NPC, or the unported-kind consume `None`).
fn pre_devourer_arms(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y_tile: i32,
    tile_kind: u16,
    water_tile: bool,
) -> Option<Option<Npc>> {
    let spawn_ty = y_tile;
    let surface = (spawn_ty as f64) <= ctx.world.world_surface;
    let remix = ctx.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    let tenth = ctx
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let good_world = ctx
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    let tile_wall = ctx.world.tile(x, spawn_ty).map(|t| t.wall).unwrap_or(0);
    let count = |id: u16| ctx.moon_npc_counts.iter().filter(|&&t| t == id).count() as i32;

    // `:3559-3622` — the solar-eclipse ladder (`tile.type == tileType` is
    // the spawn tile's own type, always true here).
    if (surface || (remix && (spawn_ty as f64) > ctx.world.rock_layer))
        && ctx.day_time
        && ctx.flags.eclipse
    {
        let flag14 = ctx.world.downed_mech_boss1
            && ctx.world.downed_mech_boss2
            && ctx.world.downed_mech_boss3;
        if ctx.world.downed_plant_boss
            && rng.next_max(80) == 0
            && !ctx.moon_npc_counts.contains(&477)
        {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Mothron)); // 477
        }
        // A03-0007 / `NPC.cs:3566-3620`: every eclipse arm spawns its ported
        // kind (all 14 resolve through `kind_from_net_id`).
        if rng.next_max(50) == 0 && !ctx.moon_npc_counts.contains(&251) {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Eyezor)); // 251
        }
        if ctx.world.downed_plant_boss
            && rng.next_max(5) == 0
            && !ctx.moon_npc_counts.contains(&466)
        {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Psycho)); // 466
        }
        if ctx.world.downed_plant_boss
            && rng.next_max(20) == 0
            && !ctx.moon_npc_counts.contains(&463)
        {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Nailhead)); // 463
        }
        if ctx.world.downed_plant_boss && rng.next_max(20) == 0 && count(467) < 2 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::DeadlySphere)); // 467
        }
        if rng.next_max(15) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Vampire)); // 159
        }
        if flag14 && rng.next_max(13) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Reaper)); // 253
        }
        if rng.next_max(8) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::ThePossessed)); // 469
        }
        if ctx.world.downed_plant_boss && rng.next_max(7) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::DrManFly)); // 468
        }
        if ctx.world.downed_plant_boss && rng.next_max(5) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Butcher)); // 460
        }
        if rng.next_max(4) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Frankenstein)); // 162
        }
        if rng.next_max(3) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::CreatureFromTheDeep)); // 461
        }
        if rng.next_max(2) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Fritz)); // 462
        }
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::SwampThing)); // 166
    }

    // `:3623-3631` — `CheckToSpawnUndergroundFairy` (`NPC.cs:5827-5855`).
    {
        let mut fairy_ok = ctx.flags.fairy_log;
        if fairy_ok {
            let mut num: i32 = if tenth && !good_world { 250 } else { 500 };
            if ctx.flags.hard_mode {
                num = (num as f32 * 1.66f32) as i32;
            }
            if tr_core::loot::roll_luck(rng, ctx.luck, num) != 0 {
                fairy_ok = false;
            }
        }
        if fairy_ok
            && ((spawn_ty as f64) < (ctx.world.world_surface + ctx.world.rock_layer) / 2.0
                || spawn_ty >= ctx.world.height - 300)
        {
            fairy_ok = false;
        }
        // A03-0097 / `AnyHelpfulFairies` (`NPC.cs:91109-91119`): an active
        // 583-585 fairy with `ai[2] > 1f` (the helpful state) blocks the
        // spawn; a fairy parked at <= 1f no longer counts. The roster scan is
        // precomputed in `world_sim/npcs.rs` (`flags.helpful_fairy_active`).
        if fairy_ok && ctx.flags.helpful_fairy_active {
            fairy_ok = false;
        }
        if fairy_ok {
            // `:3625-3630`: `Next(583, 586)` always draws first, then the
            // anniversary `Next(4) != 0` override pins 583.
            let base = 583 + rng.next_max(3) as u16;
            let type3 = if tenth && !good_world && rng.next_max(4) != 0 {
                583
            } else {
                base
            };
            let kind = match type3 {
                583 => NpcKind::FairyCritterPink,
                584 => NpcKind::FairyCritterGreen,
                _ => NpcKind::FairyCritterBlue,
            };
            // A02-0018 / `NPC.cs:3630`: `SpawnNPC(spawnTileX * 16 + 8,
            // spawnTileY * 16, type3, 0, 0f, 0f, 2f).TargetClosest()` — the
            // natural underground fairy starts in AI_112 state 2
            // (`ai[2] = 2f`, the follow / treasure-lead state; state 0 would
            // only drift near the spawn point) with `ai[3] = 0` and its
            // target already picked. `TargetClosest` draws no RNG.
            let mut npc = Npc::spawn_caster(ctx.world, x, spawn_ty, kind);
            if let Some(n) = npc.as_mut() {
                n.ai[2] = 2.0;
                n.ai[3] = 0.0;
                let cand = spawner_player_candidate(ctx);
                crate::npc_target::target_closest(n, ctx.world, &[cand], true, 112, 0);
            }
            return Some(npc);
        }
    }

    // `:3632-3635` — the living-tree gnome: `livingTree` is the PLAYER's
    // tile wall (`pX = (int)player.Center.X / 16`, `pY = (int)player.Center.Y
    // / 16`, `NPC.cs:368-369`, `:414`: InWorld && wall == 244), not the spawn
    // tile's wall; the spawn tile's wall only feeds `(!Main.dayTime ||
    // tile.wall > 0)` above it (A03-0039).
    let px_tile = (ctx.player_center.0 as i32) / 16;
    let py_tile = (ctx.player_center.1 as i32) / 16;
    let living_tree = ctx.world.in_bounds(px_tile, py_tile)
        && ctx
            .world
            .tile(px_tile, py_tile)
            .is_some_and(|t| t.wall == 244);
    let gnome = gnome_chance(ctx);
    if !remix
        && !water_tile
        && (!ctx.day_time || tile_wall > 0)
        && living_tree
        && !ctx.flags.eclipse
        && !ctx.flags.blood_moon
        && tr_core::loot::roll_luck(rng, ctx.luck, gnome * 3) == 0
        && count(624) <= rng.next_max(3)
    {
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Gnome)); // 624
    }

    // `:3636-3639` — `CheckToSpawnUndergroundGnomes` (`NPC.cs:5754-5795`).
    {
        let is_valid = !ctx.flags.zone_corrupt && !ctx.flags.zone_crimson && !water_tile;
        let mut gnome_ok = is_valid;
        if gnome_ok && (ctx.flags.eclipse || ctx.flags.blood_moon) {
            gnome_ok = false;
        }
        if gnome_ok && tr_core::loot::roll_luck(rng, ctx.luck, gnome) != 0 {
            gnome_ok = false;
        }
        if gnome_ok {
            let (mut num, mut num2) = (
                ctx.world.world_surface * 0.800000011920929,
                ctx.world.world_surface * 1.100000023841858,
            );
            if remix {
                num = (ctx.world.height as f32 * 0.6f32) as f64 * 0.949999988079071;
                num2 = ctx.world.height as f64 - 350.0;
            }
            if (spawn_ty as f64) < num || (spawn_ty as f64) > num2 {
                gnome_ok = false;
            }
        }
        if gnome_ok && count(624) > rng.next_max(3) {
            gnome_ok = false;
        }
        let wall = tile_wall;
        if gnome_ok && ctx.day_time && wall == 0 {
            gnome_ok = false;
        }
        if gnome_ok && wall != 2 && wall != 63 && wall.wrapping_sub(196) > 3 {
            gnome_ok = false;
        }
        if gnome_ok {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Gnome)); // 624
        }
    }

    // `:3640-3643` — hardmode mushroom water row: 256 FungoFish.
    if ctx.flags.hard_mode && tile_kind == 70 && water_tile {
        return Some(spawn_net_id(ctx, x, spawn_ty, 256));
    }
    // `:3644-3680` — the surface mushroom row (`Next(3) != 0`).
    if tile_kind == 70 && surface && rng.next_max(3) != 0 {
        let first = if !ctx.flags.hard_mode && rng.next_max(6) == 0 {
            true
        } else {
            rng.next_max(12) == 0
        };
        if first {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::GlowingSnail)); // 360
        }
        if rng.next_max(3) == 0 {
            // A03-0040 / `NPC.cs:3652`: the 260/259 arm also requires
            // `Main.tile[spawnTileX, spawnTileY].type == tileType` — on a miss
            // the chain falls to the `Next(2)` 257/258 arm.
            if rng.next_max(4) == 0
                && ctx.world.tile(x, spawn_ty).is_some_and(|t| t.kind == tile_kind)
            {
                // `:3654-3661`: hardmode `Next(3) != 0` → 260 GiantFungiBulb,
                // else 259 FungiBulb, both aiStyle-13 anchored on the spawn tile.
                let kind = if ctx.flags.hard_mode && rng.next_max(3) != 0 {
                    NpcKind::GiantFungiBulb // 260
                } else {
                    NpcKind::FungiBulb // 259
                };
                return Some(spawn_anchored(ctx, x, spawn_ty, kind));
            }
            let kind = if rng.next_max(2) == 0 {
                NpcKind::AnomuraFungus // 257
            } else {
                NpcKind::MushiLadybug // 258
            };
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, kind));
        }
        let kind = if rng.next_max(2) == 0 {
            NpcKind::ZombieMushroom // 254
        } else {
            NpcKind::ZombieMushroomHat // 255
        };
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, kind));
    }
    // `:3681-3710` — the hardmode deep mushroom row.
    if tile_kind == 70
        && ctx.flags.hard_mode
        && (spawn_ty as f64) >= ctx.world.world_surface
        && rng.next_max(3) != 0
        && (!remix || good_world || spawn_ty < ctx.world.height - 360)
    {
        // A03-0040 / `NPC.cs:3683,3691`: both the 374 TruffleWorm arm and the
        // 260/259 arm also require `Main.tile[spawnTileX, spawnTileY].type ==
        // tileType`; a miss falls through to the next `else if` (360 then the
        // `Next(2)` 257/258 arm).
        if tr_core::loot::roll_luck(rng, ctx.luck, 5) == 0
            && ctx.world.tile(x, spawn_ty).is_some_and(|t| t.kind == tile_kind)
        {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::TruffleWorm)); // 374
        }
        let second = if !ctx.flags.hard_mode && rng.next_max(4) == 0 {
            true
        } else {
            rng.next_max(8) == 0
        };
        if second {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::GlowingSnail)); // 360
        }
        if rng.next_max(4) == 0
            && ctx.world.tile(x, spawn_ty).is_some_and(|t| t.kind == tile_kind)
        {
            // `:3693-3700`: 260 / 259, anchored on the spawn tile.
            let kind = if ctx.flags.hard_mode && rng.next_max(3) != 0 {
                NpcKind::GiantFungiBulb // 260
            } else {
                NpcKind::FungiBulb // 259
            };
            return Some(spawn_anchored(ctx, x, spawn_ty, kind));
        }
        let kind = if rng.next_max(2) == 0 {
            NpcKind::AnomuraFungus // 257
        } else {
            NpcKind::MushiLadybug // 258
        };
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, kind));
    }

    None
}

/// `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, net_id)` — resolves the
/// vanilla net id to the port kind (`kind_from_net_id`; an unported id
/// consumes its draws and spawns nothing) and lays the feet on the tile.
fn spawn_net_id(ctx: &SpawnContext, x: i32, y_tile: i32, net_id: i32) -> Option<Npc> {
    let (kind, _) = crate::npc::kind_from_net_id(net_id)?;
    Npc::spawn_caster(ctx.world, x, y_tile, kind)
}

/// `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, net_id, 0, spawnTileX,
/// spawnTileY)` — `NewNPC` writes `ai[0] = ai0; ai[1] = ai1`
/// (`NPC.cs:81756-81757`), the aiStyle-13 anchor tile for the trappers
/// (43/56/101/175) and the mushroom bulbs (259/260).
fn spawn_anchored(ctx: &SpawnContext, x: i32, y_tile: i32, kind: NpcKind) -> Option<Npc> {
    let mut n = Npc::spawn_caster(ctx.world, x, y_tile, kind)?;
    n.ai[0] = x as f32;
    n.ai[1] = y_tile as f32;
    Some(n)
}

/// The else-if arms between the corrupt Devourer arm and the
/// surfaceSpawn/underGround split (`NPC.cs:3722-4174`): the remix/
/// Skyblock/hardmode-depth rolls (`:3722-3774`), the night 82 arm
/// (`:3775-3778`), the tile-60 night/mid rows (`:3779-3786`), the deep
/// critters (`:3787-3812`), the surface jungle critters (`:3813-3840`),
/// the tile-225 hornets (`:3841-3870`), the hardmode tile-60 row
/// (`:3871-3920`), the Lihzahrd temple (`:3921-3931`), the wall-86
/// hornets (`:3932-3935`), the mid-depth tile-60 row (`:3936-3950`), the
/// JungleBat/Snatcher rows (`:3951-3958`), the sandstorm desert override
/// (`:3959-4029`), the post-sandstorm mummy rows (`:4030-4045`) and the
/// hallow/worm/crimson/ebon tile ladders (`:4046-4174`).
///
/// `None` = no arm matched; `Some(outcome)` = an arm matched and ran.
fn post_devourer_arms(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y_tile: i32,
    tile_kind: u16,
    no_worms: bool,
    water_tile: bool,
    deeper_than_rock_layer: bool,
    day_time: bool,
    raining: bool,
    // A03-0027 / `NPC.cs:1144-1148`, `:1263`/`:1268`/`:1276`: the chosen
    // tile's `underGround` (`ChosenTileFlags`), dual-dungeon switch included.
    under_ground: bool,
    // A03-0041 / `NPC.cs:1203`, `:1243-1254`, `:1275-1277`: the chosen-tile
    // `surfaceSpawn` (`ChosenTileFlags.surface`, remix/dual-dungeon override
    // included). C# reads it for the Wraith (`:3775`), surface-jungle
    // (`:3813`), tile-60 (`:3873`/`:3877`) and Prismatic Lacewing (`:4048`)
    // arms, while `below` stays the raw `spawnTileY > worldSurface` test.
    surface_spawn: bool,
) -> Option<Option<Npc>> {
    let spawn_ty = y_tile;
    let y_px = y_tile * 16;
    let below = (spawn_ty as f64) > ctx.world.world_surface;
    let deep_band = below && spawn_ty < ctx.world.height - 210;
    let calm_biome = !ctx.flags.zone_snow
        && !ctx.flags.zone_crimson
        && !ctx.flags.zone_corrupt
        && !ctx.flags.zone_jungle
        && !ctx.flags.zone_hallow_deep;
    let remix = ctx.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    let tenth = ctx
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let tile_wall = ctx.world.tile(x, spawn_ty).map(|t| t.wall).unwrap_or(0);
    let wall_type = get_spawn_wall_type(ctx.world, x, spawn_ty);

    // `:3722-3732` — remix below-surface 629 / 85.
    if remix
        && !ctx.flags.hard_mode
        && below
        && tr_core::loot::roll_luck(rng, ctx.luck, 100) == 0
    {
        if ctx.flags.zone_snow {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::IceMimic)); // 629
        }
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Mimic)); // 85
    }
    // `:3733-3743` — Skyblock deep 629 / 85.
    if ctx.world.skyblock_low_tiles
        && !remix
        && !ctx.flags.hard_mode
        && (spawn_ty as f64) > ctx.world.rock_layer
        && tr_core::loot::roll_luck(rng, ctx.luck, 100) == 0
        && !ctx.moon_npc_counts.contains(&85)
        && !ctx.moon_npc_counts.contains(&629)
    {
        if ctx.flags.zone_snow {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::IceMimic)); // 629
        }
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Mimic)); // 85
    }
    // `:3744-3770` — the hardmode below-surface big-mimic roll.
    // A03-0008 / `NPC.cs:3744-3770`: all five Mimic rows are ported kinds.
    if ctx.flags.hard_mode
        && below
        && tr_core::loot::roll_luck(rng, ctx.luck, if tenth { 50 } else { 75 }) == 0
    {
        if rng.next_max(2) == 0 && ctx.flags.zone_corrupt && !ctx.moon_npc_counts.contains(&473) {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::BigMimicCorruption)); // 473
        }
        if rng.next_max(2) == 0 && ctx.flags.zone_crimson && !ctx.moon_npc_counts.contains(&474) {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::BigMimicCrimson)); // 474
        }
        if rng.next_max(2) == 0
            && ctx.flags.zone_hallow_deep
            && !ctx.moon_npc_counts.contains(&475)
        {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::BigMimicHallow)); // 475
        }
        if tenth
            && rng.next_max(2) == 0
            && ctx.flags.zone_jungle
            && !ctx.moon_npc_counts.contains(&476)
        {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::BigMimicJungle)); // 476
        }
        if ctx.flags.zone_snow {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::IceMimic)); // 629
        }
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Mimic)); // 85
    }
    // `:3771-3774` — hardmode wall-2 Mimic: 85.
    if ctx.flags.hard_mode && tile_wall == 2 && rng.next_max(20) == 0 {
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Mimic)); // 85
    }
    // `:3775-3778` — hardmode surface night Wraith: 82.
    if ctx.flags.hard_mode && surface_spawn && !ctx.day_time {
        let hit = rng.next_max(20) == 0
            || (rng.next_max(5) == 0 && ctx.world.moon_phase == 4);
        if hit {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Wraith)); // 82
        }
    }
    // `:3779-3782` — tile-60 jungle night DoctorBones: 52.
    if tile_kind == 60 && tr_core::loot::roll_luck(rng, ctx.luck, 500) == 0 && !ctx.day_time {
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::DoctorBones)); // 52
    }
    // `:3783-3786` — tile-60 below-surface LacBeetle: 219.
    if tile_kind == 60 && below && rng.next_max(60) == 0 {
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::LacBeetle)); // 219
    }
    // `:3787-3797` — the deep plain-biome critter: 448 GoldWorm / 357 Worm.
    if deep_band && calm_biome && rng.next_max(8) == 0 {
        if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::GoldWorm)); // 448
        }
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Worm)); // 357
    }
    // `:3798-3808` — the second deep critter: 447 GoldMouse / 300 Mouse.
    if deep_band && calm_biome && rng.next_max(13) == 0 {
        if tr_core::loot::roll_luck(rng, ctx.luck, 400) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::GoldMouse)); // 447
        }
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Mouse)); // 300
    }
    // `:3809-3812` — the shallow cave Snail: 359.
    if below
        && (spawn_ty as f64) < (ctx.world.rock_layer + ctx.world.height as f64) / 2.0
        && !ctx.flags.zone_snow
        && !ctx.flags.zone_crimson
        && !ctx.flags.zone_corrupt
        && !ctx.flags.zone_hallow_deep
        && rng.next_max(13) == 0
    {
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Snail)); // 359
    }
    // `:3813-3840` — the surface jungle critter: 671-675 or SpawnFrog.
    if surface_spawn
        && ctx.flags.zone_jungle
        && !ctx.flags.zone_crimson
        && !ctx.flags.zone_corrupt
        && rng.next_max(7) == 0
    {
        if ctx.day_time && ctx.world.time < 43200.00064373016 && rng.next_max(3) != 0 {
            let kind = match rng.next_max(5) {
                0 => NpcKind::ScarletMacaw,  // 671
                1 => NpcKind::BlueMacaw,     // 672
                2 => NpcKind::Toucan,        // 673
                3 => NpcKind::YellowCockatiel, // 674
                _ => NpcKind::GrayCockatiel, // 675
            };
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, kind));
        }
        return Some(spawn_frog(ctx, rng, x, spawn_ty));
    }
    // `:3841-3870` — the tile-225 hive: 176 MossHornet or SpawnHornet.
    if tile_kind == 225 && rng.next_max(2) == 0 {
        if ctx.flags.hard_mode && rng.next_max(4) != 0 {
            let net_id = roll_moss_hornet_variant(rng);
            return Some(spawn_net_id_variant(
                ctx.world,
                x,
                spawn_ty,
                NpcKind::MossHornet,
                net_id,
            )); // -21..-18 / 176
        }
        return Some(spawn_hornet_arm(ctx, rng, x, spawn_ty));
    }
    // `:3871-3920` — the hardmode tile-60 row.
    if tile_kind == 60 && ctx.flags.hard_mode && rng.next_max(3) != 0 {
        if surface_spawn && !ctx.day_time && rng.next_max(3) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::GiantFlyingFox)); // 152
        }
        if surface_spawn && ctx.day_time && rng.next_max(4) != 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Derpling)); // 177
        }
        if below && rng.next_max(100) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::Moth)); // 205
        }
        if !ctx.world.micro_seeds.no_spiders() && below && rng.next_max(5) == 0 {
            return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::JungleCreeper)); // 236
        }
        if below && rng.next_max(4) != 0 {
            let net_id = roll_moss_hornet_variant(rng);
            return Some(spawn_net_id_variant(
                ctx.world,
                x,
                spawn_ty,
                NpcKind::MossHornet,
                net_id,
            )); // -21..-18 / 176
        }
        // A03-0040 / `NPC.cs:3912`: the 175 AngryTrapper arm also requires
        // `Main.tile[spawnTileX, spawnTileY].type == tileType`; a miss falls to
        // the 153 GiantTortoise else arm.
        if rng.next_max(3) == 0
            && ctx.world.tile(x, spawn_ty).is_some_and(|t| t.kind == tile_kind)
        {
            return Some(spawn_anchored(ctx, x, spawn_ty, NpcKind::AngryTrapper)); // 175
        }
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::GiantTortoise)); // 153
    }
    // `:3921-3931` — the Lihzahrd temple: 226 FlyingSnake / 198 Lihzahrd.
    if ((tile_kind == 226 || tile_kind == 232) && ctx.flags.zone_temple)
        || (remix && ctx.flags.zone_temple)
    {
        let pick = if rng.next_max(3) == 0 { 226 } else { 198 };
        return Some(spawn_net_id(ctx, x, spawn_ty, pick));
    }
    // `:3932-3935` — the wall-86 hornet row.
    if wall_type == 86 && rng.next_max(8) != 0 {
        return Some(spawn_hornet_arm(ctx, rng, x, spawn_ty));
    }
    // `:3936-3950` — the mid-depth tile-60 row: 204 / 43 / SpawnHornet.
    if tile_kind == 60 {
        let hit = if !remix {
            (spawn_ty as f64) > (ctx.world.world_surface + ctx.world.rock_layer) / 2.0
        } else {
            (spawn_ty as f64) < ctx.world.rock_layer || rng.next_max(2) == 0
        };
        if hit {
            if rng.next_max(4) == 0 {
                return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::SpikedJungleSlime)); // 204
            }
            if rng.next_max(4) == 0
                && ctx.world.tile(x, spawn_ty).is_some_and(|t| t.kind == tile_kind)
            {
                return Some(spawn_anchored(ctx, x, spawn_ty, NpcKind::ManEater)); // 43
            }
            return Some(spawn_hornet_arm(ctx, rng, x, spawn_ty));
        }
    }
    // `:3951-3954` — tile-60 JungleBat: 51.
    if tile_kind == 60 && rng.next_max(4) == 0 {
        return Some(Npc::spawn_caster(ctx.world, x, spawn_ty, NpcKind::JungleBat)); // 51
    }
    // `:3955-3958` — tile-60 Snatcher: 56.
    if tile_kind == 60
        && rng.next_max(8) == 0
        && ctx.world.tile(x, spawn_ty).is_some_and(|t| t.kind == tile_kind)
    {
        return Some(spawn_anchored(ctx, x, spawn_ty, NpcKind::Snatcher)); // 56
    }
    // `:3959-4029` — the sandstorm desert override.
    if let Some((pick, spawn_y)) =
        sandstorm_desert_pick(ctx, rng, tile_kind, no_worms, x, y_px)
    {
        if let Some((kind, _)) = crate::npc::kind_from_net_id(pick as i32) {
            return Some(spawn_desert_ground(ctx, x, spawn_y, kind));
        }
        return Some(None);
    }
    // `:4030-4045` — the post-sandstorm mummy rows.
    if ctx.flags.hard_mode && tile_kind == 53 && rng.next_max(3) == 0 {
        return Some(spawn_desert_ground(ctx, x, y_px, NpcKind::Mummy)); // 78
    }
    if ctx.flags.hard_mode && tile_kind == 112 && rng.next_max(2) == 0 {
        return Some(spawn_desert_ground(ctx, x, y_px, NpcKind::DarkMummy)); // 79
    }
    if ctx.flags.hard_mode && tile_kind == 234 && rng.next_max(2) == 0 {
        return Some(spawn_desert_ground(ctx, x, y_px, NpcKind::BloodMummy)); // 630
    }
    if ctx.flags.hard_mode && tile_kind == 116 && rng.next_max(2) == 0 {
        return Some(spawn_desert_ground(ctx, x, y_px, NpcKind::LightMummy)); // 80
    }
    // `:4046-4068` — the hardmode underGround hallow/evil-spread arm
    // (remix: `Next(2) == 0`). A03-0027: `underGround` is the caller's
    // `ChosenTileFlags` value (`NPC.cs:1144-1148`, `:1263`/`:1268`/`:1276`).
    let hallow_gate = if ctx.flags.hard_mode && under_ground {
        true
    } else if remix {
        rng.next_max(2) == 0
    } else {
        false
    };
    if hallow_gate && !water_tile && matches!(tile_kind, 116 | 117 | 109 | 164) {
        if ctx.world.downed_plant_boss
            && (remix || (!day_time && ctx.world.time < 16200.0))
            && surface_spawn
            && tr_core::loot::roll_luck(rng, ctx.luck, 10) == 0
            && !ctx.moon_npc_counts.contains(&661)
        {
            return Some(spawn_net_id(ctx, x, spawn_ty, 661)); // Prismatic Lacewing
        }
        if raining
            && !ctx.moon_npc_counts.contains(&244)
            && tr_core::loot::roll_luck(rng, ctx.luck, 10) == 0
        {
            return Some(spawn_net_id(ctx, x, spawn_ty, 244)); // Rainbow Slime
        }
        if !day_time && rng.next_max(2) == 0 {
            return Some(spawn_net_id(ctx, x, spawn_ty, 122)); // Gastropod
        }
        if rng.next_max(10) == 0
            || (ctx.flags.zone_water_candle && rng.next_max(10) == 0)
        {
            return Some(spawn_net_id(ctx, x, spawn_ty, 86)); // Unicorn
        }
        return Some(spawn_net_id(ctx, x, spawn_ty, 75)); // Pixie
    }
    // `:4069-4072` — `!noWorms && hardMode && Next(50) == 0 && !waterTile &&
    // deeperThanRockLayer && tile in {116,117,109,164}` -> 84 (Enchanted Sword).
    if !no_worms
        && ctx.flags.hard_mode
        && rng.next_max(50) == 0
        && !water_tile
        && deeper_than_rock_layer
        && matches!(tile_kind, 116 | 117 | 109 | 164)
    {
        return Some(spawn_net_id(ctx, x, spawn_ty, 84));
    }
    // `:4073-4131` — the crimson tile ladder (204 crimson, 199/200/203/234/
    // 662, remix 195). `flag15`: at/below rockLayer (remix: <=).
    if (tile_kind == 204 && ctx.flags.zone_crimson)
        || matches!(tile_kind, 199 | 200 | 203 | 234 | 662)
        || (remix && tile_kind == 195)
    {
        let flag15 = if remix {
            (spawn_ty as f64) <= ctx.world.rock_layer
        } else {
            (spawn_ty as f64) >= ctx.world.rock_layer
        };
        let hard = ctx.flags.hard_mode;
        if hard && flag15 && rng.next_max(40) == 0 && !no_worms {
            return Some(spawn_net_id(ctx, x, spawn_ty, 179)); // Crimson Axe
        }
        if hard && flag15 && rng.next_max(5) == 0 && !no_worms {
            return Some(spawn_net_id(ctx, x, spawn_ty, 182)); // Floaty Gross
        }
        if hard && flag15 && rng.next_max(2) == 0 {
            return Some(spawn_net_id(ctx, x, spawn_ty, 268)); // Ichor Sticker
        }
        if hard && rng.next_max(3) == 0 {
            if rng.next_max(3) == 0 {
                return Some(spawn_net_id_variant(
                    ctx.world,
                    x,
                    spawn_ty,
                    NpcKind::Crimslime,
                    -24,
                ));
            }
            if rng.next_max(3) == 0 {
                return Some(spawn_net_id_variant(
                    ctx.world,
                    x,
                    spawn_ty,
                    NpcKind::Crimslime,
                    -25,
                ));
            }
            return Some(spawn_net_id(ctx, x, spawn_ty, 183)); // Crimslime
        }
        if hard
            && (rng.next_max(2) == 0
                || ((spawn_ty as f64) > ctx.world.world_surface && !remix))
        {
            return Some(spawn_net_id(ctx, x, spawn_ty, 174)); // Herpling
        }
        if !ctx.world.no_spiders_seed
            && ((ctx.world.tile(x, spawn_ty).is_some_and(|t| t.wall > 0)
                && rng.next_max(4) != 0)
                || rng.next_max(8) == 0)
        {
            return Some(spawn_net_id(ctx, x, spawn_ty, 239)); // Blood Crawler
        }
        if rng.next_max(2) == 0 {
            return Some(spawn_net_id(ctx, x, spawn_ty, 181)); // Face Monster
        }
        if rng.next_max(3) == 0 {
            return Some(spawn_net_id_variant(
                ctx.world,
                x,
                spawn_ty,
                NpcKind::Crimera,
                -22,
            ));
        }
        if rng.next_max(3) == 0 {
            return Some(spawn_net_id_variant(
                ctx.world,
                x,
                spawn_ty,
                NpcKind::Crimera,
                -23,
            ));
        }
        return Some(spawn_net_id(ctx, x, spawn_ty, 173)); // Crimera
    }
    // `:4132-4174` — the corrupt/ebon tile ladder (22 corrupt, 23/25/112/
    // 163/661, remix 474). `flag16`: at/below rockLayer (remix: <=).
    if (tile_kind == 22 && ctx.flags.zone_corrupt)
        || matches!(tile_kind, 23 | 25 | 112 | 163 | 661)
        || (remix && tile_kind == 474)
    {
        let flag16 = if remix {
            (spawn_ty as f64) <= ctx.world.rock_layer
        } else {
            (spawn_ty as f64) >= ctx.world.rock_layer
        };
        let hard = ctx.flags.hard_mode;
        if hard && flag16 && rng.next_max(40) == 0 && !no_worms {
            return Some(spawn_net_id(ctx, x, spawn_ty, 83)); // Cursed Hammer
        }
        if hard
            && flag16
            && rng.next_max(3) == 0
            && ctx.world.tile(x, spawn_ty).is_some_and(|t| t.kind == tile_kind)
        {
            return Some(spawn_anchored(ctx, x, spawn_ty, NpcKind::Clinger)); // 101
        }
        if hard && rng.next_max(3) == 0 {
            let pick = if rng.next_max(3) == 0 { 121 } else { 81 };
            return Some(spawn_net_id(ctx, x, spawn_ty, pick)); // Slimer / Corrupt Slime
        }
        if hard && ((rng.next_max(2) == 0) | flag16) {
            return Some(spawn_net_id(ctx, x, spawn_ty, 94)); // Corruptor
        }
        if rng.next_max(3) == 0 {
            return Some(spawn_net_id_variant(
                ctx.world,
                x,
                spawn_ty,
                NpcKind::EaterOfSouls,
                -11,
            ));
        }
        if rng.next_max(3) == 0 {
            return Some(spawn_net_id_variant(
                ctx.world,
                x,
                spawn_ty,
                NpcKind::EaterOfSouls,
                -12,
            ));
        }
        return Some(spawn_net_id(ctx, x, spawn_ty, 6)); // Eater of Souls
    }

    None
}

/// The sandstorm desert override's pick ladder (`NPC.cs:3949-4019`,
/// W4-c40). Returns `Some((vanilla_type, spawn_y_px))` when the arm's
/// gates pass — the gate itself (`Happening && ZoneSandstorm &&
/// Conversion.Sand[tileType] && Spawning_SandstoneCheck`) is checked here
/// so the witness can drive it directly; `None` means the chain advances
/// to the next arm (the C#'s `else if` miss). Every conditional roll
/// consumes exactly where the C# draws it, including the arms whose
/// kinds are unported (the roster-wave map is the caller's).
///
/// The roll order (the C# statement order):
/// - pre-hardmode + !downedBoss1 (`:3951-3965`): Next(2) → 546, else
///   Next(2) → 61, else 69.
/// - hardmode (`:3966-4018`): Next(20)==0 && !AnyNPCs(541) → 541;
///   !noWorms && Next(3)==0 && CountNPCS(510)<4 → 510 at +10 tiles;
///   !noWorms && Next(2)==0 → the 542-545 sandshark (the tile's
///   Corrupt/Crimson/Hallow swaps); the four mummy rows (53→78, 112→79,
///   234→630, 116→80, each Next(3)); Next(2)==0 → 546; Next(2)==0 → 580;
///   else 581.
/// - downedBoss1 && !hardmode: the pre-hardmode gate FAILS and every
///   hardmode arm's `Main.hardMode` term short-circuits — the chain falls
///   straight to the 546/580/581 tail (the C#'s own shape).
fn sandstorm_desert_pick(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    tile_kind: u16,
    no_worms: bool,
    x: i32,
    y: i32,
) -> Option<(u16, i32)> {
    if !(ctx.sandstorm_happening
        && ctx.flags.zone_sandstorm
        && tr_core::tiledata::SET_CONVERSION_SAND.has(tile_kind)
        && spawning_sandstone_check(ctx.world, x, y / 16))
    {
        return None;
    }
    let count = |id: u16| ctx.moon_npc_counts.iter().filter(|&&t| t == id).count() as i32;
    let pick = if !ctx.downed_boss1 && !ctx.flags.hard_mode {
        // `:3951-3965`: the pre-EoC ladder.
        if rng.next_max(2) == 0 {
            546 // Tumbleweed
        } else if rng.next_max(2) == 0 {
            61 // Vulture
        } else {
            69 // Antlion
        }
    } else if ctx.flags.hard_mode && rng.next_max(20) == 0 && count(541) == 0 {
        // `:3966-3969`: the Sand Elemental — unique.
        541
    } else if ctx.flags.hard_mode && !no_worms && rng.next_max(3) == 0 && count(510) < 4 {
        // `:3970-3973`: the Dune Splicer at `(spawnTileY + 10) * 16`.
        return Some((510, y + 10 * 16));
    } else if ctx.flags.hard_mode && !no_worms && rng.next_max(2) == 0 {
        // `:3974-3990`: the Sandshark — the conversion swaps in the C#'s
        // order (a hallowed corrupt tile takes the LAST write).
        let mut type3 = 542u16;
        if tr_core::tiledata::SET_CORRUPT.has(tile_kind) {
            type3 = 543;
        }
        if tr_core::tiledata::SET_CRIMSON.has(tile_kind) {
            type3 = 544;
        }
        if tr_core::tiledata::SET_HALLOW.has(tile_kind) {
            type3 = 545;
        }
        type3
    } else if ctx.flags.hard_mode && tile_kind == 53 && rng.next_max(3) == 0 {
        78 // Mummy (`:3991-3994`)
    } else if ctx.flags.hard_mode && tile_kind == 112 && rng.next_max(3) == 0 {
        79 // Dark Mummy (`:3995-3998`)
    } else if ctx.flags.hard_mode && tile_kind == 234 && rng.next_max(3) == 0 {
        630 // Blood Mummy (`:3999-4002`)
    } else if ctx.flags.hard_mode && tile_kind == 116 && rng.next_max(3) == 0 {
        80 // Light Mummy (`:4003-4006`)
    } else if rng.next_max(2) == 0 {
        546 // Tumbleweed (`:4007-4010`)
    } else if rng.next_max(2) == 0 {
        580 // Walking Antlion (`:4011-4014`)
    } else {
        581 // Flying Antlion (`:4015-4018`)
    };
    Some((pick, y))
}

/// `Spawner.GetBasicSlimeToSpawn` (`NPC.cs:5644-5683`) + the Pinky swap
/// (`:5253-5265`): the surface forest ladder (1/3 green or close, 1/10
/// purple far, else blue) and the underground ladder (1/5 yellow, ½
/// blue/red), then `RollLuck(180)` promotes the blue pick to Pinky.
/// `TileID.Sets.IcesSnow` (`TileID.cs:561`): 161, 200, 163, 164, 147 — the
/// night ladder's snow-tile gate (the generated `sets.rs` does not carry
/// this set yet; the generator grows it with the next data pass).
fn is_ices_snow(kind: u16) -> bool {
    matches!(kind, 147 | 161 | 163 | 164 | 200)
}

/// `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, 399)` (`NPC.cs:1401`/
/// `:4196`'s arms): `NewNPC` assigns `nPC.Bottom = new Vector2(X, Y)`
/// (`NPC.cs:81749`), so the probe's **bottom-centre** lands on the tile's
/// top-centre. The pre-fix port wrote `(X, Y)` into `Npc::new` (top-left),
/// placing the 42×72 probe 21 px right and 72 px down and embedding it in
/// the ground on the surface arm. `direction` arrives 0 (`NewNPC`'s zero
/// velocity) — the aiStyle-80 machine's `TargetClosest` arm resolves it.
fn spawn_martian_probe(x: i32, y: i32) -> Option<Npc> {
    let (w, h) = NpcKind::MartianProbe.size();
    let mut n = Npc::new(
        NpcKind::MartianProbe,
        x as f32 * TILE_PX + 8.0 - w * 0.5,
        y as f32 - h,
        0,
        0.0,
    );
    n.hp = n.max_hp;
    Some(n)
}

/// W4-c3 gaps 2+3 — the dungeon band (`Spawner.SpawnAnNPC`'s
/// `else if (this.ZoneDungeon)` arm, `NPC.cs:2636-2803`). The wall-colour
/// pick (`num40`), the pre-Skeletron Guardian, the bound Mechanic, the
/// hardmode roster (287 BoneLee, 293/291/292 the commando/sniper/tactical
/// skeletons, 290 Paladin, 289 Giant Cursed Skull, 281-286 the
/// ragged/necro/diabolist casters, 269-280 the armored bones), the
/// 71/70/72/34/32 rolls (70 SpikeBall gated on `!NearSpikeBall`), the
/// 694 Water Bolt Mimic / 693 Librarian Skeleton book-find, the 294-296
/// big angry bones and the -14/-13/31 (all 31 AngryBones) tail. Every arm
/// spawns at `SpawnNPC(x * 16 + 8, y * 16, type)` — `spawn_caster` /
/// `spawn_hover` anchor the Bottom at `y * 16` (`NPC.cs:81749`), the 693
/// at the found book tile. `RollLuck` runs as the plain `Next(n)` (the
/// spawner's documented luck fold).
fn spawn_dungeon_band(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    water_tile: bool,
) -> Option<Npc> {
    // `:2638-2652`: the wall-colour pick. The slab walls (94/96/98) set
    // num40 = 1, the tile walls (95/97/99) set num40 = 2 (the tile check
    // runs second and wins a mixed pair); the 1/7 RollLuck re-rolls it.
    let wall = ctx.world.tile(x, y).map(|t| t.wall).unwrap_or(0);
    let wall2 = ctx.world.tile(x, y - 1).map(|t| t.wall).unwrap_or(0);
    let mut num40 = 0;
    if matches!(wall, 94 | 96 | 98) || matches!(wall2, 94 | 96 | 98) {
        num40 = 1;
    }
    if matches!(wall, 95 | 97 | 99) || matches!(wall2, 95 | 97 | 99) {
        num40 = 2;
    }
    if tr_core::loot::roll_luck(rng, ctx.luck, 7) == 0 {
        num40 = rng.next_max(3);
    }
    // `:2653-2662`: the pre-Skeletron Dungeon Guardian (68).
    // `flag12 = !downedBoss3`, then `SpecialSeedFeatures.NoDungeonGuardian`
    // (`SpecialSeedFeatures.cs:77` = `Main.onlyShimmerOceanWorlds`,
    // `Main.cs:2873-2883` = drunk && tenthAnniversary && !remix && !zenith &&
    // !notTheBees) clears it — on a shimmer-ocean world the arm is skipped
    // and the bound-Mechanic / hardmode chain runs. The kind is fully wired
    // (`NpcKind::DungeonGuardian`, 80×102, 9999 HP).
    if !ctx.flags.downed_boss3 && !crate::audio::shimmer_ocean_generation(ctx.world.seeds) {
        return Npc::spawn_caster(
            ctx.world,
            x,
            y,
            NpcKind::DungeonGuardian,
        );
    }
    // `:2663-2667`: the bound Mechanic (123). C# order:
    // `downedBoss3 && !savedMech && Next(5) == 0 && !waterTile &&
    // !AnyNPCs(123) && spawnTileY > (worldSurface * 4 + rockLayer) / 5`.
    // `&&` short-circuits, so a saved Mechanic burns NO draw; the pre-fix
    // port rolled under `downedBoss3` alone (`bound_mech_ok` folds
    // `!savedMech` AFTER the draw) and read the depth off the PLAYER row
    // instead of the spawn tile. `!waterTile` (`:1058`: liquid at
    // `spawnTileY - 1` and `- 2`, water at `- 1`) sits between the roll and
    // the `!AnyNPCs(123)` / depth terms — the draw still fires under water.
    if ctx.flags.downed_boss3 && !ctx.world.saved_mech {
        let mech_hit = rng.next_max(5) == 0;
        if mech_hit
            && !water_tile
            && ctx.bound_mech_ok
            && (y as f64) > (ctx.world.world_surface * 4.0 + ctx.world.rock_layer) / 5.0
        {
            return Npc::spawn_caster(ctx.world, x, y, NpcKind::BoundMechanic);
        }
    }
    // `:2668-2729`: the hardmode roster (`hardDungeon = downedPlantBoss &&
    // hardMode`, `:380`). The rolls draw in the C#'s short-circuit order and
    // every arm spawns its vanilla net-id kind at `(x * 16 + 8, y * 16)`.
    if ctx.flags.hard_dungeon {
        if rng.next_max(30) == 0 {
            return Npc::spawn_caster(ctx.world, x, y, NpcKind::BoneLee); // 287
        }
        if num40 == 0 && rng.next_max(15) == 0 {
            return Npc::spawn_caster(ctx.world, x, y, NpcKind::SkeletonCommando); // 293
        }
        if num40 == 1 && rng.next_max(15) == 0 {
            return Npc::spawn_caster(ctx.world, x, y, NpcKind::SkeletonSniper); // 291
        }
        if num40 == 2 && rng.next_max(15) == 0 {
            return Npc::spawn_caster(ctx.world, x, y, NpcKind::TacticalSkeleton); // 292
        }
        if num40 == 0 && !ctx.moon_npc_counts.contains(&290) && rng.next_max(35) == 0 {
            // 290 Paladin — the `!AnyNPCs(290)` term PRECEDES the roll in
            // C# (`:2688`), so no draw fires while a Paladin is alive.
            return Npc::spawn_caster(ctx.world, x, y, NpcKind::Paladin);
        }
        // `:2693-2697`: the 289 Giant Cursed Skull — the slab/tile walls
        // (num40 1/2), the 1/30 roll. Plantera-gated via hard_dungeon.
        // `spawn_hover` anchors the Bottom at `y * 16` (the ground row),
        // matching `NewNPC`'s `Bottom = (X, spawnTileY * 16)`.
        if (num40 == 1 || num40 == 2) && rng.next_max(30) == 0 {
            return Npc::spawn_hover(ctx.world, x, y, NpcKind::GiantCursedSkull);
        }
        // `:2698-2715`: the 281-286 casters — `num41 = 281` (+2 on
        // num40 0, +4 on num40 2) `+ Next(2)`, spawned only when no NPC of
        // that type is alive (`AnyNPCs(num41)`); the arm returns either way.
        if rng.next_max(20) == 0 {
            let mut num41 = 281;
            if num40 == 0 {
                num41 += 2;
            }
            if num40 == 2 {
                num41 += 4;
            }
            num41 += rng.next_max(2);
            if !ctx.moon_npc_counts.contains(&(num41 as u16)) {
                if let Some((kind, _)) = crate::npc::kind_from_net_id(num41) {
                    return Npc::spawn_caster(ctx.world, x, y, kind);
                }
            }
            return None;
        }
        // `:2716-2729`: the 269-280 armored bones — `num42 = 269` (+4 on
        // num40 0, +8 on num40 2) `+ Next(4)`.
        if rng.next_max(3) != 0 {
            let mut num42 = 269;
            if num40 == 0 {
                num42 += 4;
            }
            if num40 == 2 {
                num42 += 8;
            }
            let id = num42 + rng.next_max(4);
            if let Some((kind, _)) = crate::npc::kind_from_net_id(id) {
                return Npc::spawn_caster(ctx.world, x, y, kind);
            }
            return None;
        }
    }
    // `:2730-2734`: the 71 Dungeon Slime (`RollLuck(35)`).
    if tr_core::loot::roll_luck(rng, ctx.luck, 35) == 0 {
        return Npc::spawn_caster(ctx.world, x, y, NpcKind::DungeonSlime);
    }
    // `:2735-2739`: the 70 SpikeBall (num40 1, 1/3) — `!NearSpikeBall`
    // (`NPC.cs:91157-91172`): a roll hit only spawns when no active
    // aiStyle-20 SpikeBall's 20x20 `(ai[1], ai[2])` box intersects the
    // 600x600 box around the spawn tile; otherwise the chain falls through
    // to the 72/34/32/book-find arms (as in C#).
    if num40 == 1
        && rng.next_max(3) == 0
        && !near_spike_ball(ctx.spike_ball_rects, x, y)
    {
        return Npc::spawn_caster(ctx.world, x, y, NpcKind::SpikeBall); // 70
    }
    // `:2740-2744`: the 72 BlazingWheel (num40 2, 1/5). `spawn_hover`
    // anchors the Bottom at `y * 16` (the ground row) like `NewNPC`.
    if num40 == 2 && rng.next_max(5) == 0 {
        return Npc::spawn_hover(ctx.world, x, y, NpcKind::BlazingWheel);
    }
    // `:2745-2749`: the 34 Cursed Skull (num40 0, 1/7) — same Bottom anchor.
    if num40 == 0 && rng.next_max(7) == 0 {
        return Npc::spawn_hover(ctx.world, x, y, NpcKind::CursedSkull);
    }
    // `:2750-2754`: the 32 Dark Caster (1/7).
    if rng.next_max(7) == 0 {
        return Npc::spawn_caster(ctx.world, x, y, NpcKind::DarkCaster);
    }
    // `:2755-2773`: the book-find. The 1/8 roll spawns the 694 Water Bolt
    // Mimic at the closest book (ai3 = 3, the closed book); the else 1/10
    // roll spawns the 693 Librarian Skeleton at that book. The num43 roll
    // (`:2774`) draws AFTER the book-find regardless.
    let mut flag13 = false;
    let mut flag13_spawn: Option<Npc> = None;
    if rng.next_max(8) == 0 {
        if let Some((bx, by)) = find_nearby_book(ctx, x, y) {
            // `SpawnNPC(bookPosition.X * 16 + 8, bookPosition.Y * 16, 694,
            // 0, 0f, 0f, 0f, 3f)` (`NPC.cs:2761`): the 4th argument is the
            // start slot, not direction — `NewNPC` leaves `direction` 0.
            let mut n = Npc::new(
                NpcKind::WaterBoltMimic,
                bx as f32 * TILE_PX + 8.0 - 22.0,
                by as f32 * TILE_PX - 44.0,
                0,
                0.0,
            );
            n.hp = n.max_hp;
            n.ai[3] = 3.0; // the closed book (`:2761`'s ai3 arg)
            // `:2774`: the unconditional `num43 = Next(5)` runs before the
            // `if (flag13) return;` (`:2775-2778`), so the 694 hit must still
            // consume it to keep the RNG stream in parity.
            let _ = rng.next_max(5);
            return Some(n);
        }
    } else if rng.next_max(10) == 0 {
        if let Some((bx, by)) = find_nearby_book(ctx, x, y) {
            // `:2770`: `SpawnNPC(bookPosition.X * 16 + 8, bookPosition.Y * 16, 693)`.
            flag13 = true;
            flag13_spawn = Npc::spawn_caster(ctx.world, bx, by, NpcKind::LibrarianSkeleton);
        }
    }
    let num43 = rng.next_max(5);
    if flag13 {
        return flag13_spawn;
    }
    // `:2779-2790`: the 294/295/296 big angry bones (`switch (num43)`).
    if num43 < 3 {
        let kind = match num43 {
            0 => NpcKind::AngryBonesBig,
            1 => NpcKind::AngryBonesBigMuscle,
            _ => NpcKind::AngryBonesBigHelmet,
        };
        return Npc::spawn_caster(ctx.world, x, y, kind);
    }
    // `:2791-2802`: the -14/-13/31 angry-bones tail — each branch applies
    // its own size-variant scale/stats (-14 Big Boned 1.15 + ×1.1 life/damage
    // + npcSlots 2; -13 Short Bones 0.9) instead of collapsing onto 31.
    if rng.next_max(4) == 0 {
        return spawn_net_id_variant(ctx.world, x, y, NpcKind::AngryBones, -14);
    }
    if rng.next_max(5) == 0 {
        return spawn_net_id_variant(ctx.world, x, y, NpcKind::AngryBones, -13);
    }
    Npc::spawn_caster(ctx.world, x, y, NpcKind::AngryBones) // 31
}

/// `NPC.NearSpikeBall` (`NPC.cs:91157-91172`): an active aiStyle-20
/// (SpikeBall) NPC whose `(int)ai[1], (int)ai[2]` 20x20 rect intersects the
/// 600x600 box `(x * 16 - 300, y * 16 - 300)` around the spawn tile. The
/// ctx carries the active anchors as `spike_ball_rects`.
fn near_spike_ball(anchors: &[(f32, f32)], x: i32, y: i32) -> bool {
    let left = x * 16 - 300;
    let top = y * 16 - 300;
    anchors.iter().any(|&(ax, ay)| {
        let ax = ax as i32;
        let ay = ay as i32;
        // `Rectangle.Intersects`: strict on the far edge.
        ax < left + 600 && ax + 20 > left && ay < top + 600 && ay + 20 > top
    })
}

/// `NPC.AI_FindNearbyBook` (`NPC.cs:63054-63110`) with `closestBook: true,
/// checkPlayerScreenRanges: true` — the 32x32 scan centred 16 tiles up-left
/// of the spawn tile, the closest active book tile (type 50) that passes
/// the on-screen check. The C#'s `closestBook` path keeps a running minimum
/// (no `_nearbyBooks` array write, no `Main.rand` draw); the distance is
/// `Vector2.Distance` from the scan's top-left corner. Returns the book's
/// tile coordinates, or None when no book qualifies.
fn find_nearby_book(ctx: &SpawnContext, x: i32, y: i32) -> Option<(i32, i32)> {
    let sx = x - 16;
    let sy = y - 16;
    let x0 = sx.max(0);
    let x1 = (sx + 32).min(ctx.world.width);
    let y0 = sy.max(0);
    let y1 = (sy + 32).min(ctx.world.height);
    let mut best: Option<(i32, i32)> = None;
    let mut best_d = f32::MAX;
    for ty in y0..y1 {
        for tx in x0..x1 {
            let Some(t) = ctx.world.tile(tx, ty) else {
                continue;
            };
            if !t.active() || t.kind != 50 {
                continue;
            }
            // `checkPlayerScreenRanges`: the book tile must pass the
            // on-screen check (the same rect the spawn scan uses).
            if !check_not_spawning_on_screen(ctx, &SpawnArea { left: 0, right: 0, top: 0, bottom: 0 }, tx, ty) {
                continue;
            }
            let dx = (tx - sx) as f32;
            let dy = (ty - sy) as f32;
            let d = (dx * dx + dy * dy).sqrt();
            if d < best_d {
                best_d = d;
                best = Some((tx, ty));
            }
        }
    }
    // `:63095-63103`: the closestBook return — `bookPosition = vector`,
    // then `if (vector.X == vector2.X) return vector.Y != vector2.Y;
    // return true`. A book exactly at the scan origin (or no book at
    // all, `vector` never moved) compares equal to the search position
    // and returns false.
    best.filter(|&(bx, by)| (bx, by) != (sx, sy))
}

fn spawn_basic_slime(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    surface: bool,
) -> Option<Npc> {
    // The test-only wrapper has no spawn tile row of its own: the column
    // surface is the row the placement resolves anyway.
    let y = ctx.world.surface_of(x);
    spawn_basic_slime_tile(ctx, rng, x, y, surface, 0)
}

/// `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, type)` (`NPC.cs:4875`) —
/// `NewNPC` anchors the slime's `Bottom` on the SPAWN tile row
/// (`:81749`). `Npc::spawn_slime_variant` resolves the COLUMN surface
/// instead, so the spawner re-seats the hit on the actual row here
/// (`spawnTileY * 16 - height`).
/// `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, type)` for a cavern-ladder
/// slime type (`NPC.cs:4990`, `:4994`, `:5001`, `:5009`): `NewNPC`'s
/// `Bottom = (X, Y)` (`:81749-81759`) seats the body on the SPAWN row - no
/// column-surface resolve and no collision refusal (`spawn_slime_variant` is
/// the surface helper and refuses a carved cave row whose column surface is
/// solid).
fn spawn_slime_row(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x_tile: i32,
    y_tile: i32,
    variant: SlimeVariant,
) -> Option<Npc> {
    // A03-0006 / `NPC.cs:4982-4997`, `:5255-5265`: the cavern arms pass net
    // -6 (Black) / -10 (Jungle); `NPCID.FromNetId(-6)` and
    // `NPCID.FromNetId(-10)` are both 1 (`NPCID.cs:10453`), so `SpawnNPC`
    // runs `RollLuck(180)` → Pinky (-4), then the tenth-anniversary
    // `RollLuck(180)` → Golden Slime (667). Both draws run even when the
    // first promoted (the gate read the ORIGINAL type).
    let variant = if tr_core::loot::roll_luck(rng, ctx.luck, 180) == 0 {
        SlimeVariant::Pinky
    } else {
        variant
    };
    if ctx
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY)
        && tr_core::loot::roll_luck(rng, ctx.luck, 180) == 0
    {
        // `Type = 667`: the Golden Slime replaces the pick (Pinky included).
        return Npc::spawn_caster(ctx.world, x_tile, y_tile, NpcKind::GoldenSlime);
    }
    slime_row(ctx, x_tile, y_tile, variant)
}

/// A03-0096 / `NPC.cs:4859-4866`, `:4874-4875`, `:81749`: `SpawnNPC(spawnTileX
/// * 16 + 8, spawnTileY * 16, type)` seats a slime variant on the SPAWN tile
/// row via `NewNPC`'s `Bottom = (X, Y)` — no column-surface resolve and no
/// collision / liquid refusal (`Npc::spawn_slime_variant` is the surface
/// helper and can return `None` on a carved cave row or a blocked surface
/// column after the arm's rolls were already spent).
fn slime_row(
    ctx: &SpawnContext,
    x_tile: i32,
    y_tile: i32,
    variant: SlimeVariant,
) -> Option<Npc> {
    // A03-0042 / `NPC.cs:8468-8471`, `:17836-17851`: on For-the-Worthy the
    // variant's `sizeScaleOverride` is re-curved `(s + s*s) / 2f` before the
    // integer box is baked (`hitbox_for`/`effective_scale`).
    let good_world = ctx
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    let (bw, bh) = variant.hitbox_for(good_world);
    let (w, h) = (bw as f32, bh as f32);
    let stats = variant.stats();
    let mut npc = Npc::new(
        NpcKind::Slime,
        x_tile as f32 * TILE_PX + 8.0 - w * 0.5,
        y_tile as f32 * TILE_PX - h,
        0,
        0.0,
    );
    npc.set_slime_variant(variant);
    if good_world {
        // `SetDefaults_ForNetId` (`:17842`) writes the re-curved scale and the
        // baked `width`/`height`; `size_override` pins that box for `size()`.
        npc.scale = variant.effective_scale(true);
        npc.size_override = Some((w, h));
    }
    npc.max_hp = stats.life;
    npc.hp = stats.life;
    Some(npc)
}

fn slime_at_tile(slime: Option<Npc>, y_tile: i32) -> Option<Npc> {
    slime.map(|mut npc| {
        npc.y = y_tile as f32 * TILE_PX - npc.size().1;
        npc
    })
}

/// `NPC.GetBasicSlimeToSpawn_ChanceToBeHolidaySlime` (`NPC.cs:5685-5692`):
/// a Skyblock low-tiles world draws `Next(4) == 0`, every other world
/// `Next(3) != 0`.
fn holiday_slime_chance(ctx: &SpawnContext, rng: &mut UnifiedRandom) -> bool {
    if ctx.world.skyblock_low_tiles {
        rng.next_max(4) == 0
    } else {
        rng.next_max(3) != 0
    }
}

/// `GetBasicSlimeToSpawn` with the surface `tileType` (`NPC.cs:5644-5683`).
/// The pre-fix caller passed no tile type, so the `case 60 → -10` (Jungle
/// Slime) and `147/161 → 147` (Ice Slime) fixed-kind arms were absent and
/// a snow/mud surface spawn wrongly ran the forest ladder (draws + wrong
/// kind). The 4-arg wrapper above keeps the test-only call sites intact.
fn spawn_basic_slime_tile(
    ctx: &SpawnContext,
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    surface: bool,
    tile_type: u16,
) -> Option<Npc> {
    // `:5653-5661` — the fixed tile switch runs BEFORE the holiday and
    // forest ladders and consumes NO roll. `case 60` returns -10, which the
    // caller's `SpawnNPC` still promotes through the `NPCID.FromNetId(Type)
    // == 1` Pinky / anniversary rolls below (`NPC.cs:5255-5259`;
    // `FromNetId(-10)` = `NetIdMap[9]` = 1, `NPCID.cs:10453`) — so the
    // Jungle slime skips the holiday/forest ladders but keeps the two
    // `RollLuck(180)` draws.
    let jungle = surface && tile_type == 60;
    if surface && !jungle {
        if matches!(tile_type, 147 | 161) {
            // 147 — the Ice Slime (`NpcKind::IceSlime`); `GetBasicSlimeToSpawn`
            // returns the vanilla type, the placement is `NewNPC`'s Bottom.
            return Npc::spawn_caster(ctx.world, x, y, NpcKind::IceSlime);
        }
    }
    // W4-f39/c2337: `GetBasicSlimeToSpawn`'s `default:` arm opens with the
    // two holiday slimes (`NPC.cs:5663-5670`): `Main.halloween &&
    // GetBasicSlimeToSpawn_ChanceToBeHolidaySlime()` → SlimeMasked (302);
    // `Main.xMas && ...` → `Main.rand.Next(333, 337)` = the four ribbon
    // slimes SlimeRibbonWhite..Red (333-336). The helper is
    // `GetBasicSlimeToSpawn_ChanceToBeHolidaySlime` (`:5685-5692`):
    // `Skyblock.lowTiles ? Next(4) == 0 : Next(3) != 0`; the miss falls
    // through to the forest ladder below. The flags are the RESOLVED season
    // statics (`ctx.flags.halloween`/`xmas` = `World.halloween`/`xmas`): the
    // endless micro seeds feed them through
    // `forceHalloweenForever`/`forceXMasForever` (`Main.cs:11222`/`:11226`,
    // also `:13437`/`:13404` ← `WorldGen.cs:556`/`:560`), and the Oct/Dec
    // windows open them too.
    //
    // Both holiday groups are real `NpcKind` rows (`SetDefaults` 24x18 /
    // aiStyle 1), spawned through the same `SpawnNPC(x * 16 + 8, y * 16,
    // type)` Bottom placement as the fixed Ice Slime arm above. The arm
    // returns before the forest ladder, so the Pinky `RollLuck(180)` does
    // not run for a holiday hit.
    if surface && !jungle {
        if ctx.flags.halloween && holiday_slime_chance(ctx, rng) {
            return Npc::spawn_caster(ctx.world, x, y, NpcKind::SlimeMasked); // 302
        }
        if ctx.flags.xmas && holiday_slime_chance(ctx, rng) {
            // `:5667-5670`: `Main.rand.Next(333, 337)` = 333 + Next(4).
            let kind = match rng.next_max(4) {
                0 => NpcKind::SlimeRibbonWhite,  // 333
                1 => NpcKind::SlimeRibbonYellow, // 334
                2 => NpcKind::SlimeRibbonGreen,  // 335
                _ => NpcKind::SlimeRibbonRed,    // 336
            };
            return Npc::spawn_caster(ctx.world, x, y, kind);
        }
    }
    let dist = (x - ctx.world.spawn_x).abs();
    let expert = crate::npc::npc_expert_mode(ctx.world);
    let variant = if jungle {
        // `GetBasicSlimeToSpawn`'s `case 60` = -10, promoted below.
        SlimeVariant::Jungle
    } else if surface {
        // `:5671-5678`: `Next(3) == 0 || (spawnDist < 200 && !expertMode)`
        // → Green (-3); else `Next(10) == 0 && (spawnDist > 400 ||
        // expertMode)` → Purple (-7); else Blue (-1). The pre-fix port
        // dropped the expertMode terms from both distance gates.
        if rng.next_max(3) == 0 || (dist < 200 && !expert) {
            SlimeVariant::Green
        } else if rng.next_max(10) == 0 && (dist > 400 || expert) {
            SlimeVariant::Purple
        } else {
            SlimeVariant::Blue
        }
    } else if rng.next_max(5) == 0 {
        SlimeVariant::Yellow
    } else if rng.next_max(2) == 0 {
        SlimeVariant::Blue
    } else {
        SlimeVariant::Red
    };
    // `Spawner.SpawnNPC`'s Blue-Slime promotion (`NPC.cs:5253-5265`):
    // the outer gate `NPCID.FromNetId(Type) == 1` is true for EVERY
    // ambient slime variant (green/purple/red/yellow/blue all FromNetId
    // to the Blue Slime 1; the pre-fix `variant == Blue` gate skipped
    // the luck draws and the promotion for the other four). `RollLuck(180)
    // == 0` → -4 (Pinky), THEN the anniversary `tenthAnniversaryWorld &&
    // RollLuck(180) == 0` → 667 (the Golden Slime — overrides Pinky and
    // the base pick). The second roll runs even
    // when the first promoted to Pinky (the gate read the ORIGINAL type).
    // Both rolls are the real `Luck.RollLuck` over `ctx.luck` (W4-f32).
    let variant = if tr_core::loot::roll_luck(rng, ctx.luck, 180) == 0 {
        SlimeVariant::Pinky
    } else {
        variant
    };
    if ctx
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY)
        && tr_core::loot::roll_luck(rng, ctx.luck, 180) == 0
    {
        // `Type = 667`: the Golden Slime replaces the pick (Pinky included).
        return slime_at_tile(Npc::spawn_caster(ctx.world, x, y, NpcKind::GoldenSlime), y);
    }
    // A03-0096 / `NPC.cs:4874-4875`: `SpawnNPC(..., GetBasicSlimeToSpawn(...))`
    // → `NewNPC`'s Bottom on the spawn row, no surface resolve/refusal.
    slime_row(ctx, x, y, variant)
}

// (W4-f42's duplicate spawning_sandstone_check deduped into the W4-c40
// definition above — the sand set {53,112,116,234} is SET_CONVERSION_SAND.)

/// W4-f42 — the sandstorm arm's ground spawn (`SpawnNPC(spawnTileX * 16 + 8,
/// spawnTileY * 16, kind)` → `NewNPC`'s `Bottom = (X, Y)`, `NPC.cs:81749`):
/// feet on the found tile's top edge, X centred 8 px into the tile.
/// `direction` arrives 0 — `SpawnNPC` → `NewNPC` never writes `direction`
/// (`NPC.cs:81729-81771`) and the ctor/set-defaults leave it 0 (the moon
/// and martian arms pass the same 0).
fn spawn_desert_ground(_ctx: &SpawnContext, x: i32, y: i32, kind: NpcKind) -> Option<Npc> {
    let (nw, nh) = kind.size();
    let mut n = Npc::new(
        kind,
        x as f32 * TILE_PX + 8.0 - nw * 0.5,
        y as f32 - nh,
        0,
        0.0,
    );
    n.hp = n.max_hp;
    Some(n)
}

/// `NPCID.Shimmerfly` (`NPCID.cs:12031`) — the faeling the `36
/// SyncPlayerZone` zone5[0] rising edge spawns (`NPC.Spawner.SpawnFaelings`,
/// `NPC.cs:5978-6016`). NOT 570 (`DD2DrakinT2`, `NPCID.cs:11817` — the
/// census correction, W4-g48).
pub const SHIMMERFLY_TYPE: i32 = 677;

/// `NPC.Spawner.SpawnFaelings(player)` (`NPC.cs:5978-6016`) — the shimmer
/// critter burst the `36` reader's faeling edge runs
/// (`MessageBuffer.cs:2195-2198`). `player_pos`/`player_center` are the
/// EDGE PEER's snapshot (the C# passes the zone sender's `Main.player`);
/// `screen_players` is every active player slot (`CheckNotSpawningOnScreen`,
/// `NPC.cs:5451-5469` — the local player plus every connected peer);
/// `rng` is the caller's stream (the message handler's bare global,
/// S1-E-21i). The `AnyNPCs(677)` uniqueness gate reads the live roster's
/// vanilla `cs_id`s.
///
/// The Shimmerfly kind is rowed (`kind_from_net_id(677)` resolves to
/// `Some(NpcKind::Shimmerfly)` via `npc/data.rs` / `bestiary_roster.rs`),
/// so the `NPC.NewNPC` spawn runs whenever a candidate passes the scan.
/// The scan draws are consumed exactly as the C# would. Returns the spawned
/// count.
pub fn spawn_faelings(
    world: &World,
    npcs: &mut Vec<Npc>,
    player_pos: (f32, f32),
    // A03-0025 / `NPC.cs:5985`: `GetSpawnArea(player, ...)` reads the zone
    // sender's held item / scope and dual-dungeon bands.
    area: SpawnAreaInputs,
    player_center: (f32, f32),
    screen_players: &[ScreenPlayer],
    rng: &mut UnifiedRandom,
) -> i32 {
    // `:5980-5983` — `NPC.AnyNPCs(677)`: one live Shimmerfly refuses.
    if npcs.iter().any(|n| n.hp > 0 && n.kind.cs_id() == 677) {
        return 0;
    }
    let num = rng.next_range(2, 6); // `:5984`
    let (spawn_area, safe_area) = spawn_area_rects_for(world, player_pos, area);
    let (safe_range_x, safe_range_y) = spawn_safe_ranges_for(area);
    // The Shimmerfly row (677 resolves to `Some(NpcKind::Shimmerfly)`).
    let row = crate::npc::kind_from_net_id(SHIMMERFLY_TYPE);
    let mut spawned = 0;
    for _ in 0..num {
        // `:5988-5989` — 1000 candidates per faeling.
        for _ in 0..1000 {
            // `:5991-5992` — Next(Left, Right)/Next(Top, Bottom). A
            // degenerate rect (an out-of-world snapshot clamps both bounds
            // together) still draws one Sample per axis and returns the
            // bound, like the C# `Next(x, x)` (`UnifiedRandom.cs:127-131`).
            let num3 = rng.next_range(spawn_area.left, spawn_area.right);
            let mut num4 = rng.next_range(spawn_area.top, spawn_area.bottom);
            // `:5993-5996` — the candidate must sit IN shimmer liquid.
            let shimmer = world.tile(num3, num4).is_some_and(|t| {
                t.liquid > 0 && t.liquid_kind() == tr_core::tile::LiquidKind::Shimmer
            });
            if !shimmer {
                continue;
            }
            // `:5997-6004` — walk up out of the liquid; above row 50 the
            // WHOLE call returns (not just this candidate).
            while world.tile(num3, num4).is_some_and(|t| t.liquid > 0) {
                if num4 < 50 {
                    return spawned;
                }
                num4 -= 1;
            }
            // `:6005-6013` — outside the safe rect AND off every active
            // player's screen (`CheckNotSpawningOnScreen`, `:5451-5469`;
            // an empty `screen_players` slice falls back to `player_center`).
            let off_screen = if screen_players.is_empty() {
                not_on_player_screen_with_safe(
                    player_center,
                    num3,
                    num4,
                    safe_range_x,
                    safe_range_y,
                )
            } else {
                let dual_dungeons = world
                    .micro_seeds
                    .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
                screen_players.iter().all(|p| {
                    (dual_dungeons && p.inside_unbreakable_walls)
                        || not_on_player_screen_with_safe(
                            p.center,
                            num3,
                            num4,
                            safe_range_x,
                            safe_range_y,
                        )
                })
            };
            if !safe_area.contains_tile(num3, num4) && off_screen {
                // A03-0043 / `NPC.cs:6007` → `:81731-81741`: `NewNPC` opens
                // with `Main.getGoodWorld && Main.rand.Next(3) != 0`, so the
                // For-the-Worthy draw runs once per spawned Shimmerfly on the
                // message-handler stream, ahead of the NPC build.
                if world
                    .seeds
                    .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
                {
                    let _ = rng.next_max(3);
                }
                if let Some((kind, slime)) = row {
                    // `NPC.NewNPC(source, num3*16+8, num4*16, 677)` — the
                    // spawn point is the NPC's Bottom centre
                    // (`NPC.cs:81749`); the port's `Npc::new` takes the
                    // top-left, so the box recentres (the
                    // `spawn_shimmer_release` convention). `NewNPC` leaves
                    // `direction` 0 (ctor default, `NPC.cs:8390-8394`).
                    let (w, h) = kind.size();
                    let mut npc = Npc::new(
                        kind,
                        num3 as f32 * TILE_PX + 8.0 - w * 0.5,
                        num4 as f32 * TILE_PX - h,
                        0,
                        0.0,
                    );
                    npc.slime = slime;
                    // `NPC.cs:6007` -> `NewNPC` (`:81751`): the stock
                    // `timeLeft = (int)(activeTime * 1.25)` = 937 window, so
                    // off-screen Shimmerflies expire instead of blocking the
                    // `AnyNPCs(677)` gate forever.
                    npc.stamp_new_npc_window();
                    // `NPC.cs:81762-81764` — the netMode==2 spawn latches
                    // spawnNeedsSyncing; the port's cadence arms it on the
                    // first sighting (`netglue`'s `first` branch) — the
                    // net_update flag nudges the same priority send.
                    npc.net_update = true;
                    npcs.push(npc);
                    spawned += 1;
                }
                break;
            }
        }
    }
    spawned
}

/// Test-only bridge for the `npcs.rs` invasion-table tests: the production
/// [`invasion_spawn_pick`] on a minimal `SpawnContext` (the real integer
/// `invasion_size`/`invasion_size_start`, the roster gates and `hard_mode`).
#[cfg(test)]
pub(crate) fn test_invasion_pick(
    world: &World,
    rng: &mut UnifiedRandom,
    hard_mode: bool,
    summoner_alive: bool,
    invasion_type: i32,
    walker_alive: bool,
    saucer_alive: bool,
    progress_30: bool,
    invasion_size: i32,
    invasion_size_start: i32,
) -> Option<NpcKind> {
    let ctx = SpawnContext {
        world,
        player_center: (0.0, 25.0 * 16.0),
        player_pos: (0.0, 25.0 * 16.0),
        nearby_active_npcs: 100.0,
        town_npcs: 0,
        active_players: 1,
        screen_players: &[],
        day_time: false,
        player_life_max: 100,
        luck: 0.0,
        flags: SpawnFlags {
            hard_mode,
            ..SpawnFlags::default()
        },
        bound_goblin_ok: false,
        bound_wizard_ok: false,
        bound_mech_ok: false,
        invaders: true,
        downed_golem: false,
        downed_martians: false,
        invasion_type,
        invasion_summoner_alive: summoner_alive,
        invasion_captain_alive: false,
        invasion_walker_alive: walker_alive,
        invasion_saucer_alive: saucer_alive,
        invasion_progress_30: progress_30,
        invasion_size,
        invasion_size_start,
        any_danger: false,
        probe_exists: false,
        wyvern_exists: false,
        sky_behind_player: false,
        moon_boss_cap_count: 0.0,
        moon_npc_counts: &[],
        downed_boss1: false,
        sandstorm_happening: false,
        area_inputs: SpawnAreaInputs::default(),
        chum_rects: &[],
        spike_ball_rects: &[],
    };
    invasion_spawn_pick(&ctx, rng, 32, 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W5-NPC-ACTIVE — `npc_slots` reads the `SetDefaults` table
    /// (`NPC.cs:6177`), including the `type >= a && type <= b` groups. The
    /// slime net ids -1..-10 keep the 1f default (`SetDefaultsFromNetId`
    /// `:7695-7790` has no `npcSlots *= scale` row; only -11..-65 do,
    /// `:7804`).
    #[test]
    fn w5_npc_active_npc_slots_reads_the_setdefaults_table() {
        let zombie = Npc::new(NpcKind::Zombie, 0.0, 0.0, 1, 0.0);
        assert_eq!(npc_slots(&zombie), 1.0, "the untouched 1f default");
        let eye = Npc::new(NpcKind::EyeOfCthulhu, 0.0, 0.0, 1, 0.0);
        assert_eq!(npc_slots(&eye), 5.0, "Eye of Cthulhu (`:8718`)");
        // The wire-id 7 row is the Devourer Head (`NPCID.cs` type 7), not the
        // Undead Miner (its real id is 44, which has no slot row → 1f).
        let worm = Npc::new(NpcKind::DevourerHead, 0.0, 0.0, 1, 0.0);
        assert_eq!(npc_slots(&worm), 3.5, "the wire-id 7 row (`:8765`)");
        let slime = Npc::new(NpcKind::Slime, 0.0, 0.0, 1, 0.0);
        assert_eq!(npc_slots(&slime), 1.0, "Blue slime keeps the 1f default");
        // A scaled variant (Pinky -4: SetDefaults_ForNetId 0.6f, `:7724`)
        // still weighs 1f — C# never scales npcSlots for -1..-10.
        let mut pinky = Npc::new(NpcKind::Slime, 0.0, 0.0, 1, 0.0);
        pinky.set_slime_variant(SlimeVariant::Pinky);
        assert_eq!(pinky.scale, 0.6, "Pinky's SetDefaults_ForNetId scale");
        assert_eq!(
            npc_slots(&pinky),
            1.0,
            "slime net id -4 never scales npcSlots (`NPC.cs:7695-7790`)"
        );
    }

    /// W4-f42 — `Spawner.Spawning_SandstoneCheck` (`NPC.cs:5471-5510`): the
    /// 8×9 sand scan counts ≥ 40 (5 full rows) — 4 rows (36) fail, and a
    /// non-sand centre breaks the row run early.
    #[test]
    fn sandstone_check_needs_forty_sand() {
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        let mut w = World::new("t".into(), 200, 200);
        let sand = |w: &mut World, x: i32, y: i32| {
            let i = w.index(x, y);
            w.tiles[i] = Tile { kind: 53, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        };
        // The InWorld(x, y, 10) margin refuses the edge.
        assert!(!spawning_sandstone_check(&w, 5, 50));
        // 4 full rows = 36 < 40.
        for y in 50..54 {
            for x in 26..=34 {
                sand(&mut w, x, y);
            }
        }
        assert!(!spawning_sandstone_check(&w, 30, 50));
        // The 5th row reaches 45 ≥ 40.
        for x in 26..=34 {
            sand(&mut w, x, 54);
        }
        assert!(spawning_sandstone_check(&w, 30, 50));
        // A non-sand centre on row 0 breaks the whole scan.
        let i = w.index(30, 50);
        w.tiles[i] = Tile { kind: 0, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert!(!spawning_sandstone_check(&w, 30, 50));
        // The conversion family (112/116/234) counts as sand too.
        let i = w.index(30, 50);
        w.tiles[i] = Tile { kind: 234, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert!(spawning_sandstone_check(&w, 30, 50));
    }

    /// W4-f42 — the sandstorm arm's pre-hardmode ladder (`NPC.cs:3951-3964`):
    /// the 546/61/69 picks over the found sand tile, the Bottom placement,
    /// and the event gate (no sandstorm → no desert pick).
    #[test]
    fn sandstorm_pre_hardmode_picks_the_desert_trio() {
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        // 1000 wide so the spawn column 500 is inland (outside the 380-tile
        // beach bands: the dry-beach Sleeping Angler arm, `NPC.cs:1935-1938`,
        // sits ahead of the sandstorm arm and would claim an edge column).
        let mut w = World::new("t".into(), 1000, 700);
        for x in 0..1000 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 53, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.compute_column_surface();
        // Night so the sandstorm-off gate arm lands in the night ladder
        // (the day surface ladder itself spawns Antlion/Vulture on tile 53).
        let mut c = ctx(&w, 290.0 * 16.0, false);
        c.sandstorm_happening = true;
        c.flags.zone_sandstorm = true;
        let mut seen = [false; 3];
        for seed in 0..300u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let Some(n) = spawn_npc_at(&c, &mut rng, 500, 300 * 16, false, false, false) else {
                continue;
            };
            let idx = match n.kind {
                NpcKind::Tumbleweed => 0,
                NpcKind::Vulture => 1,
                NpcKind::Antlion => 2,
                other => panic!("seed {seed}: the pre-hardmode arm picked {other:?}"),
            };
            seen[idx] = true;
            // `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, kind)` →
            // `NewNPC`'s `Bottom = (X, Y)` (`NPC.cs:81749`).
            let (nw, nh) = n.kind.size();
            assert_eq!(n.x, 500.0 * TILE_PX + 8.0 - nw * 0.5);
            assert_eq!(n.y, 300.0 * TILE_PX - nh);
            assert_eq!(n.hp, n.max_hp);
        }
        assert!(seen.iter().all(|&s| s), "all three pre-hardmode kinds spawn");
        // The event gate: no sandstorm → the arm never fires.
        c.sandstorm_happening = false;
        for seed in 0..50u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&c, &mut rng, 500, 300 * 16, false, false, false) {
                assert!(
                    !matches!(n.kind, NpcKind::Tumbleweed | NpcKind::Vulture | NpcKind::Antlion),
                    "seed {seed}: the desert arm fired without the event"
                );
            }
        }
    }

    /// W4-f42 — the sandstorm arm's hardmode ladder (`NPC.cs:3966-4018`):
    /// the mummy family rides the sand-type rows (53 → 78, 112 → 79,
    /// 234 → 630, 116 → 80), the unique 541 Sand Elemental, the 510 Dune
    /// Splicer Head and the 542-545 Sandsharks are mapped kinds now
    /// (`kind_from_net_id`), and the fallthrough picks 546/580/581.
    #[test]
    fn sandstorm_hardmode_picks_the_mummies_and_antlions() {
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        // 1000 wide with the spawn column 500 inland (the dry-beach Sleeping
        // Angler arm sits ahead of the sandstorm arm and claims edge columns).
        let mut w = World::new("t".into(), 1000, 700);
        for x in 0..1000 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 53, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.compute_column_surface();
        let mut c = ctx(&w, 290.0 * 16.0, true);
        c.sandstorm_happening = true;
        c.flags.zone_sandstorm = true;
        c.flags.hard_mode = true;
        let mut kinds = std::collections::HashSet::new();
        for seed in 0..600u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&c, &mut rng, 500, 300 * 16, false, false, false) {
                assert!(
                    matches!(
                        n.kind,
                        NpcKind::Mummy
                            | NpcKind::Tumbleweed
                            | NpcKind::WalkingAntlion
                            | NpcKind::FlyingAntlion
                            | NpcKind::SandElemental
                            | NpcKind::DuneSplicerHead
                            | NpcKind::SandShark
                            | NpcKind::SandsharkCorrupt
                            | NpcKind::SandsharkCrimson
                            | NpcKind::SandsharkHallow
                    ),
                    "seed {seed}: unexpected hardmode pick {:?}",
                    n.kind
                );
                kinds.insert(n.kind.to_u16());
            }
        }
        assert!(kinds.contains(&NpcKind::Mummy.to_u16()), "the 53 row spawns the Mummy");
        assert!(kinds.contains(&NpcKind::Tumbleweed.to_u16()));
        assert!(kinds.contains(&NpcKind::WalkingAntlion.to_u16()));
        assert!(kinds.contains(&NpcKind::FlyingAntlion.to_u16()));
        // The 112 row spawns the DarkMummy.
        for x in 496..=504 {
            for y in 300..308 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 112, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut c = ctx(&w, 290.0 * 16.0, true);
        c.sandstorm_happening = true;
        c.flags.zone_sandstorm = true;
        c.flags.hard_mode = true;
        let mut dark = false;
        for seed in 0..600u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&c, &mut rng, 500, 300 * 16, false, false, false) {
                if n.kind == NpcKind::DarkMummy {
                    dark = true;
                    break;
                }
            }
        }
        assert!(dark, "the 112 row spawns the DarkMummy");
    }

    /// W4-f42 — the post-sandstorm mummy arms (`NPC.cs:4020-4035`): with
    /// NO event (`Sandstorm.Happening` false) the hardmode conversion-sand
    /// rows still spawn their mummy — the 53 row on `Next(3)`, the
    /// 112/234/116 rows on `Next(2)`. The witness replays the exact draw
    /// order (`GetZombieSettings`' `Next(7)` first, `NPC.cs:1284`, then
    /// the arm's own roll — the tile-mismatched arms above draw nothing)
    /// and pins the spawn iff the replayed roll hits.
    #[test]
    fn post_sandstorm_mummy_arms_fire_without_the_event() {
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        for (tile, kind, denom) in [
            (53u16, NpcKind::Mummy, 3),
            (112, NpcKind::DarkMummy, 2),
            (234, NpcKind::BloodMummy, 2),
            (116, NpcKind::LightMummy, 2),
        ] {
            let mut w = World::new("t".into(), 1000, 700);
            for x in 0..1000 {
                for y in 300..700 {
                    let i = w.index(x, y);
                    w.tiles[i] = Tile { kind: tile, ..Default::default() };
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            w.world_surface = 310.0;
            w.rock_layer = 320.0;
            w.compute_column_surface();
            let mut c = ctx(&w, 290.0 * 16.0, true);
            c.flags.hard_mode = true;
            // The event gates stay OFF — the arms are the outside-event
            // desert spawns (`:4020`'s chain position after `:3949`).
            assert!(!c.sandstorm_happening && !c.flags.zone_sandstorm);
            let mut hits = 0;
            for seed in 0..400u64 {
                let mut replay = UnifiedRandom::new(seed as i32);
                replay_chosen_tile_head(&c, 500, 300, &mut replay);
                let _ = replay.next_max(7); // the zombie-style roll
                // `NPC.cs:2098` — the bound Wizard's `else if (Main.hardMode
                // && RollLuck(20) == 0 && ...)` is an arm of the SAME chain
                // that reaches the mummy rows (`:4020`), and `Main.hardMode`
                // is its FIRST operand, so the `RollLuck(20)` draw burns on
                // every hardmode attempt; the `deeperThanRockLayer` refusal
                // comes AFTER the roll. At luck 0 that is one `Next(20)`.
                let _ = replay.next_max(20);
                // `NPC.cs:3636-3639` — `CheckToSpawnUndergroundGnomes` sits
                // ahead of the mummy rows in the same chain: its
                // `RollLuck(gnomeChance = 10)` fires on every non-water,
                // non-corrupt/crimson tile, and on a hit the roster
                // `Next(3)` is drawn before the day/wall refusal.
                if replay.next_max(10) == 0 {
                    let _ = replay.next_max(3);
                }
                let expect = replay.next_max(denom) == 0;
                let mut rng = UnifiedRandom::new(seed as i32);
                let got = spawn_npc_at(&c, &mut rng, 500, 300 * 16, false, false, false);
                if expect {
                    let n = got.unwrap_or_else(|| panic!("tile {tile} seed {seed}: the arm's roll hit but nothing spawned"));
                    assert_eq!(n.kind, kind, "tile {tile} seed {seed}");
                    let (nw, nh) = kind.size();
                    assert_eq!(n.x, 500.0 * TILE_PX + 8.0 - nw * 0.5);
                    assert_eq!(n.y, 300.0 * TILE_PX - nh);
                    hits += 1;
                } else if let Some(n) = got {
                    assert_ne!(n.kind, kind, "tile {tile} seed {seed}: spawned on a missed roll");
                }
            }
            assert!(hits > 0, "tile {tile}: no mummy across the sweep");
            // The hardmode gate: pre-hardmode the arms never fire.
            c.flags.hard_mode = false;
            for seed in 0..100u64 {
                let mut rng = UnifiedRandom::new(seed as i32);
                if let Some(n) = spawn_npc_at(&c, &mut rng, 500, 300 * 16, false, false, false) {
                    assert_ne!(n.kind, kind, "tile {tile} seed {seed}: pre-hardmode mummy");
                }
            }
        }
    }

    fn ctx(world: &World, y_px: f32, day: bool) -> SpawnContext<'_> {
        SpawnContext {
            moon_npc_counts: &[],
            world,
            player_center: (0.0, y_px),
            player_pos: (0.0, y_px),
            // 100 nearby NPCs clears every nearby-ramp threshold
            // (NPC.cs:673-690), isolating these tests from the ramp.
            nearby_active_npcs: 100.0,
            town_npcs: 0,
            active_players: 1,
            screen_players: &[],
            day_time: day,
            player_life_max: 100,
            luck: 0.0,
            flags: SpawnFlags::default(),
            bound_goblin_ok: false,
            bound_wizard_ok: false,
            bound_mech_ok: false,
            invaders: false,
            downed_golem: false,
            downed_martians: false,
            invasion_type: 0,
            invasion_summoner_alive: false,
            invasion_captain_alive: false,
            invasion_walker_alive: false,
            invasion_saucer_alive: false,
            invasion_progress_30: false,
            invasion_size: 0, invasion_size_start: 0,
            any_danger: false,
            probe_exists: false,
            wyvern_exists: false,
            sky_behind_player: false,
            moon_boss_cap_count: 0.0,
            downed_boss1: false,
            sandstorm_happening: false,
            area_inputs: SpawnAreaInputs::default(),
            chum_rects: &[],
            spike_ball_rects: &[],
        }
    }

    /// Replay the `SetSpawnFlagsForChosenTile` head draws that
    /// `spawn_npc_at_raw` consumes before `GetZombieSettings`' style roll:
    /// the marble/granite scan (`NPC.cs:1058-1142`) and then the spider band
    /// (`:1148-1176`). The C# order is `SetSpawnFlagsForChosenTile` at
    /// `NPC.cs:336` immediately before `SpawnAnNPC` at `:337`; tests that
    /// hand-replay the spawner stream must consume these first to stay
    /// aligned with the port.
    fn replay_chosen_tile_head(
        c: &SpawnContext,
        x: i32,
        y_tile: i32,
        rng: &mut UnifiedRandom,
    ) {
        let _ = set_spawn_marble_granite_flags(c, x, y_tile, rng);
        let _ = set_spawn_spider_flag(c, x, y_tile, rng);
        let ground_y = find_ground_tile(c.world, x, y_tile);
        let _ = set_spawn_flags_chosen_tile_tail(c, x, y_tile, ground_y, rng);
    }

    fn ground() -> World {
        // 800 tiles tall so `UnderworldLayer` (= height - 200) sits below the
        // tested depth bands.
        let mut w = World::new("t".into(), 64, 800);
        w.world_surface = 30.0;
        w.rock_layer = 40.0;
        w
    }

    #[test]
    fn surface_day_is_the_plain_default() {
        // No branch applies on the surface at day: 600/5 verbatim.
        let w = ground();
        let r = get_spawn_rate(&ctx(&w, 25.0 * 16.0, true), &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (600, 5));
    }

    #[test]
    fn night_surface_multiplies() {
        // NPC.cs:534-537: rate x0.6 -> 360, max x1.3 -> (float)6.5 -> 6.
        let w = ground();
        let r = get_spawn_rate(&ctx(&w, 25.0 * 16.0, false), &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (360, 6));
    }

    /// I8-13 — `NPC.cs:508-525`: the below-surface band splits on hardmode
    /// (`×0.45/×1.8`) vs classic (`×0.5/×1.7`). The ground fixture puts the
    /// band at 1680..1840 px (`worldSurface*16 + sHeight` .. `rockLayer*16 +
    /// sHeight`), so 1750 px is inside it.
    #[test]
    fn hardmode_below_surface_uses_the_hardmode_arm() {
        let w = ground();
        let mut classic = ctx(&w, 1750.0, true);
        classic.flags.hard_mode = false;
        let rc = get_spawn_rate(&classic, &mut UnifiedRandom::new(1));
        assert_eq!((rc.spawn_rate, rc.max_spawns), (300, 8), "600×0.5 / 5×1.7");
        let mut hard = ctx(&w, 1750.0, true);
        hard.flags.hard_mode = true;
        let rh = get_spawn_rate(&hard, &mut UnifiedRandom::new(1));
        assert_eq!(
            (rh.spawn_rate, rh.max_spawns),
            (243, 10),
            "540×0.45 / 6×1.8 (I8-13)"
        );
    }

    /// I8-16 — `NPC.cs:583-587`: surface snow under rain cover grows the cap
    /// by `cloudAlpha` and thins the rate by `(1 - cloudAlpha + 1)/2`;
    /// `:745-749`: a nearby fairy calms spawning (×1.2 rate, ×0.8 cap).
    #[test]
    fn snow_cloud_alpha_and_fairy_modify_the_rate() {
        let w = ground();
        let mut snow = ctx(&w, 25.0 * 16.0, true);
        snow.flags.zone_snow = true;
        snow.flags.cloud_alpha = 0.5;
        let r = get_spawn_rate(&snow, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (450, 7), "600×1.5/2, 5+2.5");
        let mut fairy = ctx(&w, 25.0 * 16.0, true);
        fairy.flags.near_fairy = true;
        let r = get_spawn_rate(&fairy, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (720, 4), "600×1.2, 5×0.8");
    }

    /// I8-17 — `NPC.cs:400`/`:420-424`: a nearby Shadow Candle clears the
    /// `:411` wall-house `noWorms` write AND sets the effective `townNPCs` to
    /// 0 before every town-block arm reads it. With the candle both the
    /// surface `town ≥ 3` latch and the count-driven cap are skipped.
    #[test]
    fn the_shadow_candle_clears_no_worms_and_the_town_count() {
        let mut w = ground();
        // `player.Center / 16` = (0, 25); wall 1 is in `Main.wallHouse`
        // (`tr-core/src/edit/wall.rs:399`).
        let wall_i = w.index(0, 25);
        w.tiles[wall_i].wall = 1;
        // Baseline: the house-wall write latches `noWorms` (`:411`) and the
        // surface town ≥ 3 arm (`:903-922`) sets friendly + the ×0.6 cap.
        let mut base = ctx(&w, 25.0 * 16.0, true);
        base.town_npcs = 3;
        let r = get_spawn_rate(&base, &mut UnifiedRandom::new(1));
        assert!(r.no_worms, "the wall-house write latches noWorms");
        assert!(r.spawn_friendly, "the town ≥ 3 arm sets friendly");
        assert_eq!((r.spawn_rate, r.max_spawns), (600, 3));
        // A Shadow Candle sees the SAME player: noWorms cleared (`:422`) and
        // townNPCs = 0 (`:424`), so the town block leaves the plain defaults.
        let mut candle = ctx(&w, 25.0 * 16.0, true);
        candle.town_npcs = 3;
        candle.flags.zone_shadow_candle = true;
        let r = get_spawn_rate(&candle, &mut UnifiedRandom::new(1));
        assert!(!r.no_worms, "the candle clears the wall-house noWorms (`:422`)");
        assert!(!r.spawn_friendly, "townNPCs = 0 skips the town arms (`:424`)");
        assert_eq!((r.spawn_rate, r.max_spawns), (600, 5), "plain surface defaults");
        // Control: a candle with no house wall is inert (and the fixture below
        // proves the wall was the only `noWorms` source).
        let w2 = ground();
        let mut plain = ctx(&w2, 25.0 * 16.0, true);
        plain.flags.zone_shadow_candle = true;
        let r = get_spawn_rate(&plain, &mut UnifiedRandom::new(1));
        assert!(!r.no_worms && !r.spawn_friendly);
        assert_eq!((r.spawn_rate, r.max_spawns), (600, 5));
    }

    /// I8-15 — `NPC.cs:1024-1047`: a Dungeon-zone spawn needs a dungeon
    /// ground brick AND a wall; the 477/492 tiles draw `Next(100)` and reject
    /// under 10, but only while every event gate is clear.
    #[test]
    fn post_check_spawn_tile_dungeon_and_marble_gates() {
        let mut w = ground_tall();
        {
            let mut c = ctx(&w, 300.0 * 16.0, true);
            c.flags.zone_dungeon = true;
            let mut rng = UnifiedRandom::new(1);
            // Stone floor, no wall → the dungeon gate refuses.
            assert!(!post_check_chosen_spawn_tile(&c, 200, 300, 300, &mut rng));
        }
        // A dungeon brick floor + a non-zero wall passes (the wall is the
        // air cell above the ground tile, `GetSpawnWallType` `[x, y-1]`).
        let wall_i = w.index(200, 299);
        w.tiles[wall_i].wall = 1;
        let floor_i = w.index(200, 300);
        w.tiles[floor_i].kind = 41;
        {
            let mut c = ctx(&w, 300.0 * 16.0, true);
            c.flags.zone_dungeon = true;
            let mut rng = UnifiedRandom::new(1);
            assert!(post_check_chosen_spawn_tile(&c, 200, 300, 300, &mut rng));
        }

        // The 477/492 arm: the draw rejects some seeds and passes others.
        let mut w2 = ground_tall();
        let wall2 = w2.index(200, 299);
        w2.tiles[wall2].wall = 1;
        let floor2 = w2.index(200, 300);
        w2.tiles[floor2].kind = 477;
        let mut c2 = ctx(&w2, 300.0 * 16.0, true);
        c2.flags.zone_dungeon = false;
        let (mut rejected, mut passed) = (0, 0);
        for seed in 1..200 {
            if post_check_chosen_spawn_tile(&c2, 200, 300, 300, &mut UnifiedRandom::new(seed)) {
                passed += 1;
            } else {
                rejected += 1;
            }
        }
        assert!(rejected > 0 && passed > 0, "the 10% arm draws Next(100)");
        // A blood moon closes the arm BEFORE the draw — the stream is intact.
        let mut cm = ctx(&w2, 300.0 * 16.0, true);
        cm.flags.blood_moon = true;
        let mut stream = UnifiedRandom::new(7);
        let before = stream.clone();
        assert!(post_check_chosen_spawn_tile(&cm, 200, 300, 300, &mut stream));
        assert_eq!(stream, before, "no draw when the event gate is closed");
    }

    #[test]
    fn deep_rock_layer_multiplies() {
        // NPC.cs:487, 502-506: rate x0.4 -> 240, max x1.9 -> 9.5 -> 9. The position
        // must clear rock_layer*16 + sHeight (640 + 1200 = 1840 px = tile 115).
        let w = ground();
        let r = get_spawn_rate(&ctx(&w, 120.0 * 16.0, true), &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (240, 9));
    }

    #[test]
    fn the_nearby_ramp_speeds_up_empty_areas() {
        // NPC.cs:671-678: nearby < max x 0.2 multiplies the rate by 0.6 —
        // smaller = more frequent spawns. Day surface: 600 x 0.6 = 360.
        let w = ground();
        let mut c = ctx(&w, 25.0 * 16.0, true);
        c.nearby_active_npcs = 0.0;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(r.spawn_rate, 360);
    }

    #[test]
    fn blood_moon_night_compounds() {
        // NPC.cs:534-542: night x0.6/x1.3 then blood x0.3/x1.8 with per-step
        // (int) truncation: 600 -> 360 -> 108; max 5 -> (int)(5f*1.3f)=6 ->
        // (int)(6f*1.8f)=10.
        let w = ground();
        let mut c = ctx(&w, 25.0 * 16.0, false);
        c.flags.blood_moon = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (108, 10));
    }

    #[test]
    fn jungle_town_tiers() {
        // NPC.cs:608-629: town 0 x0.4/x1.5, town 1 x0.55/x1.4, town 2 x0.7/x1.3.
        // The town block rides AFTER the jungle arm (NPC.cs:800-924 — the
        // jungle zone is not one of its closures): town 1 draws `Next(3)`
        // — `== 1` → friendly + ×0.6, else ×2 (`:870-878`); town 2 draws
        // `Next(3)` — `!= 0` → friendly + ×0.6, else ×3 (`:893-901`).
        let w = ground();
        for (town, jrate, jmax) in [(0, 96, 13), (1, 132, 12), (2, 168, 11)] {
            let mut c = ctx(&w, 120.0 * 16.0, true);
            c.flags.zone_jungle = true;
            c.town_npcs = town;
            let mut ref_rng = UnifiedRandom::new(1);
            let (want_rate, want_max) = match town {
                0 => (96, 13),
                1 => {
                    let d = ref_rng.next_max(3); // `:870`
                    if d == 1 {
                        (jrate, (jmax as f32 as f64 * 0.6) as i32)
                    } else {
                        (jrate * 2, jmax) // `:877` — `(float)spawnRate * 2f`
                    }
                }
                _ => {
                    let d = ref_rng.next_max(3); // `:893`
                    if d != 0 {
                        (jrate, (jmax as f32 as f64 * 0.6) as i32)
                    } else {
                        (jrate * 3, jmax) // `:900`
                    }
                }
            };
            let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
            assert_eq!(r.spawn_rate, want_rate, "jungle town {town} rate");
            assert_eq!(r.max_spawns, want_max, "jungle town {town} max");
        }
    }

    // ---- S1-F-11: the town-NPC distribution block (`NPC.cs:800-924`) ----

    /// The stream fingerprint after `run` — equal to a fresh stream's draws
    /// iff `run` consumed nothing (the `Next(n)` widths differ, but any
    /// consumption shifts the whole tail).
    fn post_draws(seed: u64, run: impl FnOnce(&mut UnifiedRandom)) -> Vec<i32> {
        let mut rng = UnifiedRandom::new(seed as i32);
        run(&mut rng);
        (0..8).map(|_| rng.next_max(1000)).collect()
    }

    fn fresh_draws(seed: u64) -> Vec<i32> {
        let mut rng = UnifiedRandom::new(seed as i32);
        (0..8).map(|_| rng.next_max(1000)).collect()
    }

    #[test]
    fn the_town_block_consumes_no_rng_without_town_npcs() {
        // `NPC.cs:804-854`: `townNPCs == 0` matches no arm of the
        // underworld/surface ladders — the block draws nothing even with
        // every gate open (underworld included).
        let w = ground();
        for (y, day) in [(25.0 * 16.0, true), (620.0 * 16.0, true)] {
            let mut c = ctx(&w, y, day);
            c.town_npcs = 0;
            let seed = 7;
            let got = post_draws(seed, |rng| {
                let r = get_spawn_rate(&c, rng);
                assert!(!r.no_worms && !r.spawn_friendly, "no town NPCs, no flags");
            });
            assert_eq!(got, fresh_draws(seed), "the stream must be untouched");
        }
    }

    #[test]
    fn the_underworld_town_arms_draw_next2_then_next10_and_rescale() {
        // `NPC.cs:802-855`: the underworld ladders draw `Next(2)`/`Next(10)`
        // (town 1), `Next(4)`/`Next(5)` (town 2), `Next(10)`/`Next(3)`
        // (town ≥3) — in that order — latch `noWorms` from the first roll
        // (`:810/:827/:843`) and pick the friendly cap-halving
        // (`:814-816/:830-833/:846-849`) over the rate rescale
        // (×1.25/×1.5/×2, `:819/:836/:852`). The depth ladder doubles the
        // cap first (5 → 10), so the friendly arm halves it to 5.
        let w = ground();
        let y = 620.0 * 16.0; // tile 620 > UnderworldLayer 600
        for town in [1, 2, 3] {
            let mut c = ctx(&w, y, true);
            c.town_npcs = town;
            let mut ref_rng = UnifiedRandom::new(42);
            let (d1, d2, want_nw, want_fr, want_rate, want_max) = match town {
                1 => {
                    let a = ref_rng.next_max(2); // `:808`
                    let b = ref_rng.next_max(10); // `:812`
                    (a, b, a == 0, b == 0, 750, 5)
                }
                2 => {
                    let a = ref_rng.next_max(4); // `:825`
                    let b = ref_rng.next_max(5); // `:829`
                    (a, b, a != 0, b == 0, 900, 5)
                }
                _ => {
                    let a = ref_rng.next_max(10); // `:841`
                    let b = ref_rng.next_max(3); // `:845`
                    (a, b, a != 0, b == 0, 1200, 5)
                }
            };
            let r = get_spawn_rate(&c, &mut UnifiedRandom::new(42));
            assert_eq!(r.no_worms, want_nw, "town {town} noWorms (draws {d1},{d2})");
            assert_eq!(
                r.spawn_friendly, want_fr,
                "town {town} spawnFriendly (draws {d1},{d2})"
            );
            if r.spawn_friendly {
                assert_eq!(
                    r.max_spawns, want_max,
                    "town {town} the friendly cap halves"
                );
            } else {
                assert_eq!(r.spawn_rate, want_rate, "town {town} the rescale arm");
            }
        }
    }

    #[test]
    fn the_surface_town_arms_latch_no_worms_and_roll_the_ladders() {
        // `NPC.cs:856-923`: the surface latches `noWorms` unconditionally
        // (`:858/:883/:905`) and rolls the graveyard/peace-candle ladders —
        // no graveyard: town 1 `Next(3) == 1` → friendly + ×0.6 else ×2
        // (`:870-878`), town 2 `Next(3) != 0` → friendly + ×0.6 else ×3
        // (`:893-901`), town ≥3 classic sets friendly without a draw and
        // always ×0.6 (`:917-921`, `!Main.expertMode` = `!npc_expert_mode`).
        let w = ground();
        let y = 25.0 * 16.0; // surface, day
        for town in [1, 2, 3] {
            let mut c = ctx(&w, y, true);
            c.town_npcs = town;
            let mut ref_rng = UnifiedRandom::new(42);
            let (want_fr, want_rate, want_max) = match town {
                1 => {
                    let d = ref_rng.next_max(3); // `:870`
                    (
                        d == 1,
                        if d == 1 { 600 } else { 1200 },
                        if d == 1 { 3 } else { 5 },
                    )
                }
                2 => {
                    let d = ref_rng.next_max(3); // `:893`
                    (
                        d != 0,
                        if d != 0 { 600 } else { 1800 },
                        if d != 0 { 3 } else { 5 },
                    )
                }
                _ => (true, 600, 3),
            };
            let r = get_spawn_rate(&c, &mut UnifiedRandom::new(42));
            assert!(r.no_worms, "town {town} noWorms latches without a draw");
            assert_eq!(r.spawn_friendly, want_fr, "town {town} spawnFriendly");
            assert_eq!(r.spawn_rate, want_rate, "town {town} rate");
            assert_eq!(r.max_spawns, want_max, "town {town} max");
        }
    }

    #[test]
    fn the_graveyard_arms_rescale_and_roll_the_friendly_chance() {
        // `NPC.cs:861-869/:884-892/:906-914`: with `ZoneGraveyard` and no
        // peace candle the gate short-circuits without a draw, rescales
        // ×1.66/×2.33/×3 (`:863/:886/:908`), then rolls
        // `Next(9)/Next(6)/Next(3) == 1` (`:864/:887/:909`) for the friendly
        // ×0.6 halving.
        let w = ground();
        let y = 25.0 * 16.0;
        for town in [1, 2, 3] {
            let mut c = ctx(&w, y, true);
            c.town_npcs = town;
            c.flags.zone_graveyard = true;
            let mut ref_rng = UnifiedRandom::new(42);
            let (want_fr, want_max) = match town {
                1 => {
                    let e = ref_rng.next_max(9); // `:864`
                    (e == 1, if e == 1 { 3 } else { 5 })
                }
                2 => {
                    let e = ref_rng.next_max(6); // `:887`
                    (e == 1, if e == 1 { 3 } else { 5 })
                }
                _ => {
                    let e = ref_rng.next_max(3); // `:909`
                    (e == 1, if e == 1 { 3 } else { 5 })
                }
            };
            let r = get_spawn_rate(&c, &mut UnifiedRandom::new(42));
            assert!(r.no_worms, "town {town} noWorms");
            assert_eq!(
                r.spawn_rate,
                match town {
                    1 => 996,  // (int)((double)600 * 1.66)   `:863`
                    2 => 1398, // (int)((double)600 * 2.33)   `:886`
                    _ => 1800, // (int)((float)600 * 3f)      `:908`
                },
                "town {town} graveyard rescale"
            );
            assert_eq!(r.spawn_friendly, want_fr, "town {town} friendly roll");
            assert_eq!(r.max_spawns, want_max, "town {town} cap");
        }
    }

    #[test]
    fn the_graveyard_gate_draws_next3_against_a_peace_candle() {
        // `NPC.cs:861`: `ZoneGraveyard && (!ZonePeaceCandle || Next(3) == 0)`
        // — against a peace candle the gate draws `Next(3)`; a non-zero roll
        // falls to the `else if (Next(3) == 1)` arm, which draws AGAIN —
        // the double draw the C#'s short-circuit produces (`:870`).
        let w = ground();
        let mut c = ctx(&w, 25.0 * 16.0, true);
        c.town_npcs = 1;
        c.flags.zone_graveyard = true;
        c.flags.zone_peace_candle = true;
        let mut ref_rng = UnifiedRandom::new(42);
        let g = ref_rng.next_max(3); // the gate roll (`:861`)
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(42));
        // The peace-candle modifier already rescaled the rate to 780 and the
        // cap to 3 (`:738-739`, the candle block ahead of the town block).
        if g == 0 {
            let e = ref_rng.next_max(9); // `:864`
            assert_eq!(r.spawn_rate, 1294, "the graveyard rescale (780 × 1.66)");
            assert_eq!(r.spawn_friendly, e == 1, "the Next(9) friendly roll");
        } else {
            let d = ref_rng.next_max(3); // the else-if roll (`:870`) — a second draw
            assert_eq!(r.spawn_friendly, d == 1, "the second Next(3) decides");
            if r.spawn_friendly {
                assert_eq!(r.max_spawns, 1, "the friendly halving of the 3 cap");
            } else {
                assert_eq!(r.spawn_rate, 1560, "the ×2 tail (780 × 2)");
            }
        }
    }

    #[test]
    fn the_town_gate_closes_on_invasion_events_evil_and_meteor() {
        // `NPC.cs:800`: `!invaders && ((!bloodMoon && !pumpkinMoon &&
        // !snowMoon) || dayTime) && (!eclipse || !dayTime) && !flag &&
        // !ZoneCrimson && !ZoneMeteor && !ZoneOldOneArmy` — each closure
        // leaves the stream untouched and the flags false. The port reads
        // `flag = zone_evil && !infected_seed` (`:794-798`, W4-c41) plus the
        // explicit `!zone_crimson` term; on a classic world (`infected_seed`
        // false) `zone_evil` alone closes the gate as before.
        let w = ground();
        let mut cases: Vec<SpawnContext<'_>> = Vec::new();
        let mut night_blood = ctx(&w, 25.0 * 16.0, false);
        night_blood.flags.blood_moon = true;
        cases.push(night_blood);
        let mut night_moon = ctx(&w, 25.0 * 16.0, false);
        night_moon.flags.moon_event = true;
        cases.push(night_moon);
        let mut day_eclipse = ctx(&w, 25.0 * 16.0, true);
        day_eclipse.flags.eclipse = true;
        cases.push(day_eclipse);
        let mut evil = ctx(&w, 25.0 * 16.0, true);
        evil.flags.zone_evil = true;
        cases.push(evil);
        let mut meteor = ctx(&w, 25.0 * 16.0, true);
        meteor.flags.zone_meteor = true;
        cases.push(meteor);
        let mut raid = ctx(&w, 25.0 * 16.0, true);
        raid.invaders = true;
        cases.push(raid);
        for (i, mut c) in cases.into_iter().enumerate() {
            c.town_npcs = 2;
            let seed = 11;
            let got = post_draws(seed, |rng| {
                let r = get_spawn_rate(&c, rng);
                assert!(!r.no_worms && !r.spawn_friendly, "case {i} closed gate");
            });
            assert_eq!(
                got,
                fresh_draws(seed),
                "case {i} the stream must be untouched"
            );
        }
    }

    #[test]
    fn the_town_gate_follows_the_event_time_of_day_arms() {
        // `NPC.cs:800`: an event closes the gate only in its own half —
        // blood/pumpkin/snow at night (`|| Main.dayTime`), an eclipse at day
        // (`|| !Main.dayTime`). In the other half the ladders still draw.
        let w = ground();
        let mut c = ctx(&w, 25.0 * 16.0, true);
        c.flags.blood_moon = true; // blood moon at day — the `|| Main.dayTime` arm
        c.town_npcs = 1;
        let seed = 42;
        let got = post_draws(seed, |rng| {
            let r = get_spawn_rate(&c, rng);
            assert!(r.no_worms, "the surface latch always sets noWorms");
        });
        assert_ne!(got, fresh_draws(seed), "the gate opened — the ladder drew");
        let mut c = ctx(&w, 25.0 * 16.0, false);
        c.flags.eclipse = true; // eclipse at night — the `|| !Main.dayTime` arm
        c.town_npcs = 1;
        let got = post_draws(seed, |rng| {
            let _ = get_spawn_rate(&c, rng);
        });
        assert_ne!(got, fresh_draws(seed), "the gate opened — the ladder drew");
    }

    #[test]
    fn no_worms_gates_the_worm_arms() {
        // `NPC.cs:3711` (the Devourer) and `:4963` (the deep-cavern Giant
        // Worm): both rolls sit behind `!this.noWorms` — with the latch set
        // the draw short-circuits or the arm refuses, so no worm kind can
        // come out.
        let mut w = ground_tall();
        for x in 205..215 {
            for y in 335..352 {
                let i = w.index(x, y);
                w.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
            }
        }
        let mut c = ctx(&w, 350.0 * 16.0, true);
        c.flags.zone_evil = true;
        c.flags.zone_corrupt = true;
        let mut worm_seed = None;
        let mut devourer_seed = None;
        for seed in 1..8000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&c, &mut rng, 210, 350 * 16, false, false, false) {
                match n.kind {
                    NpcKind::GiantWormHead if worm_seed.is_none() => worm_seed = Some(seed),
                    NpcKind::DevourerHead if devourer_seed.is_none() => devourer_seed = Some(seed),
                    _ => {}
                }
                if worm_seed.is_some() && devourer_seed.is_some() {
                    break;
                }
            }
        }
        let ws = worm_seed.expect("a GiantWormHead seed in the sweep");
        let ds = devourer_seed.expect("a DevourerHead seed in the sweep");
        for (seed, kind) in [(ws, NpcKind::GiantWormHead), (ds, NpcKind::DevourerHead)] {
            let n = spawn_npc_at(
                &c,
                &mut UnifiedRandom::new(seed as i32),
                210,
                350 * 16,
                false,
                true,
                false,
            )
            .unwrap_or_else(|| panic!("the control spawn exists for seed {seed}"));
            assert_ne!(n.kind, kind, "no_worms must gate the worm roll");
        }
    }

    #[test]
    fn spawn_friendly_gates_the_piranha_arm() {
        // `NPC.cs:1939`/`:1995`: the Piranha and jellyfish water arms are
        // gated on `!spawnFriendly`; with the town latch set the chain
        // reaches the `else if (spawnFriendly)` block (`:2106-2331`), whose
        // `waterTile` arm (`:2319-2331`) spawns the `tileType == 53` Pupfish
        // (607) on a beach-bounded sand tile, else `RollLuck(goldCritterChance)
        // == 0` → Gold Goldfish (592), else Goldfish (55), at the spawn tile.
        // The pre-fix port returned `None` here (terminal refusal) and locked
        // that deviation in.
        let w = piranha_pool();
        let c = ctx(&w, 330.0 * 16.0, false);
        let mut piranha_seed = None;
        for seed in 1..500u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&c, &mut rng, 210, 340 * 16, false, false, false) {
                if n.kind == NpcKind::Piranha {
                    piranha_seed = Some(seed);
                    break;
                }
            }
        }
        let s = piranha_seed.expect("a Piranha seed in the sweep");
        let mut rng = UnifiedRandom::new(s as i32);
        let n = spawn_npc_at(&c, &mut rng, 210, 340 * 16, false, false, true)
            .expect("the friendly pool spawns the C# water critter, not None");
        assert!(
            matches!(n.kind, NpcKind::GoldGoldfish | NpcKind::Goldfish),
            "spawnFriendly must gate the piranha arm and take the :2319-2331 critter arm, got {:?}",
            n.kind
        );
        let (nw, nh) = n.kind.size();
        assert_eq!(n.x, 210.0 * TILE_PX + 8.0 - nw * 0.5);
        assert_eq!(n.y, 340.0 * TILE_PX - nh);
        // Both fallback arms fire across the seed sweep: `RollLuck(400)` →
        // Gold Goldfish (592), else Goldfish (55).
        let (mut gold, mut plain) = (false, false);
        for seed in 1..6000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let n = spawn_npc_at(&c, &mut rng, 210, 340 * 16, false, false, true)
                .unwrap_or_else(|| panic!("seed {seed}: the friendly pool returned None"));
            match n.kind {
                NpcKind::GoldGoldfish => gold = true,
                NpcKind::Goldfish => plain = true,
                other => panic!("seed {seed}: unexpected friendly kind {other:?}"),
            }
            if gold && plain {
                break;
            }
        }
        assert!(plain, "the :2329 Goldfish arm fires");
        assert!(gold, "the :2325 GoldGoldfish arm fires");
    }

    #[test]
    fn spawn_friendly_graveyard_arm_spawns_the_maggot_and_rat() {
        // `NPC.cs:2108-2122`: `ZoneGraveyard && !waterTile` → `Next(2) == 0`
        // ? Maggot (606) : Rat (610) at the spawn tile.
        let w = ground_tall();
        let mut c = ctx(&w, 300.0 * 16.0, true);
        c.flags.zone_graveyard = true;
        let (mut maggot, mut rat) = (false, false);
        for seed in 0..40u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let n = spawn_npc_at(&c, &mut rng, 210, 300 * 16, false, false, true)
                .expect("graveyard friendly spawn");
            match n.kind {
                NpcKind::Maggot => maggot = true,
                NpcKind::Rat => rat = true,
                other => panic!("seed {seed}: unexpected graveyard friendly kind {other:?}"),
            }
        }
        assert!(maggot && rat, "both graveyard friendly kinds fire");
    }

    #[test]
    fn spawn_friendly_beach_arm_spawns_the_seagull() {
        // `NPC.cs:2123-2206`: `!xRange && isBeach && !waterTile` → the
        // Seagull (602) at the spawn tile (no draw). ground_tall x=210 sits
        // inside `beachDistance` 380 and spawnTileY 300 <= worldSurface 310.
        let w = ground_tall();
        let c = ctx(&w, 300.0 * 16.0, true);
        let mut rng = UnifiedRandom::new(3);
        let n = spawn_npc_at(&c, &mut rng, 210, 300 * 16, false, false, true)
            .expect("beach friendly spawn");
        assert_eq!(n.kind, NpcKind::Seagull);
    }

    #[test]
    fn spawn_friendly_dry_grass_runs_the_case2_critter_bands() {
        // `NPC.cs:2333-2635` (c21342/c21343): the spawn-friendly dry-tile
        // `switch (tileType)` now runs its case-2 grass block
        // (`:2382-2633`) — night owl band (611/689), day-bird band
        // (74/297/298/442) and the anytime band instead of the pre-fix
        // terminal `None`.
        let mut w = World::new("t".into(), 800, 700);
        for x in 0..800 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: if y == 300 { 2 } else { 1 },
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.spawn_x = 400;
        w.spawn_y = 296;
        w.time = 0.0;
        // Keep the firefly / stinkbug / butterfly bands off the bird seeds;
        // the owl (`Next(5)`) and day/anytime (`Next(3)`/`Next(2)`) gates
        // still fire.
        w.firefly_friendly = 1_000_000;
        w.firefly_multiple = 1_000_000;
        w.stink_bug_chance = 1_000_000;
        w.butterfly_chance = 1_000_000;
        w.compute_column_surface();
        w.compute_chunks();

        // Night: `:2447-2457` owl band (`!raining && !dayTime &&
        // Next(5) == 0` → RollBadLuckExtreme(100) → 689 mimic / 611 owl).
        let night = ctx(&w, 300.0 * 16.0, false);
        let mut owl = false;
        for seed in 1..600u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&night, &mut rng, 400, 300 * 16, false, false, true) {
                if n.kind == NpcKind::Owl {
                    owl = true;
                    break;
                }
            }
        }
        assert!(owl, "the night grass spawn-friendly owl band spawns 611");

        // Day: `:2459-2480` day-bird band (`dayTime && time < 18000.0 &&
        // Next(3) != 0` → Next(4) + RollLuck(400) → 442 / 297 / 298 / 74).
        let day = ctx(&w, 300.0 * 16.0, true);
        let (mut blue, mut red, mut bird) = (false, false, false);
        for seed in 1..600u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&day, &mut rng, 400, 300 * 16, false, false, true) {
                match n.kind {
                    NpcKind::BirdBlue => blue = true, // 297
                    NpcKind::BirdRed => red = true,   // 298
                    NpcKind::Bird => bird = true,     // 74
                    _ => {}
                }
            }
        }
        assert!(
            blue && red && bird,
            "the day grass spawn-friendly bird band spawns 74/297/298 (blue={blue}, red={red}, bird={bird})"
        );
    }

    #[test]
    fn find_cattail_top_scans_the_window() {
        // `NPC.cs:81155-81182`: active tile 519 with `frameX >= 180` inside
        // ±30 x / ±20 y; a land tile inside the 31-tile world margin only.
        let mut w = ground_tall();
        let i = w.index(208, 297);
        w.tiles[i] = Tile {
            kind: 519,
            frame_x: 180,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut rng = UnifiedRandom::new(0);
        assert_eq!(find_cattail_top(&w, &mut rng, 210, 300), Some((208, 297)));
        let mut rng = UnifiedRandom::new(0);
        assert_eq!(find_cattail_top(&w, &mut rng, 10, 300), None);
    }

    #[test]
    fn roll_dragonfly_type_splits_sand_and_grass_lists() {
        // `NPC.cs:5533-5540`: tile 53 → {595, 598, 600}; else → {596, 597, 599}.
        let sand = [
            NpcKind::BlackDragonfly,
            NpcKind::OrangeDragonfly,
            NpcKind::YellowDragonfly,
        ];
        let grass = [
            NpcKind::BlueDragonfly,
            NpcKind::GreenDragonfly,
            NpcKind::RedDragonfly,
        ];
        let mut rng = UnifiedRandom::new(7);
        for _ in 0..30 {
            assert!(sand.contains(&roll_dragonfly_type(&mut rng, 53)));
            assert!(grass.contains(&roll_dragonfly_type(&mut rng, 2)));
        }
    }

    /// The mud-floor pool world (`world_surface` 310, `rock_layer` 320, the
    /// water rows 330..340 over the tile-60 floor) — the piranha arm's
    /// `tileType == 60` site (the water ladder's `water_tile_probe` gate runs
    /// first, `NPC.cs:1057`).
    fn piranha_pool() -> World {
        let mut w = World::new("t".into(), 400, 700);
        for x in 0..400 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.compute_column_surface();
        for cx in 205..216 {
            for y in 330..340 {
                let i = w.index(cx, y);
                w.tiles[i] = Tile::default();
                w.tiles[i].liquid = 255;
            }
            let i = w.index(cx, 340);
            w.tiles[i].kind = 60;
        }
        w
    }

    #[test]
    fn dungeon_pre_skeletron_is_rate_ten() {
        // NPC.cs:787-790: ZoneDungeon && !downedBoss3 -> spawnRate = 10 (the
        // chain multipliers run first; the override is last).
        let w = ground();
        let mut c = ctx(&w, 25.0 * 16.0, true);
        c.flags.zone_dungeon = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(r.spawn_rate, 10);
        // Post-Skeletron the override stops and the x0.3 branch stands.
        let mut c = ctx(&w, 25.0 * 16.0, true);
        c.flags.zone_dungeon = true;
        c.flags.downed_boss3 = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(r.spawn_rate, 180);
    }

    /// `NPC.cs:588-592` — the drunk-world wall-86 arm is applied ONCE
    /// (rate ×0.3, cap ×1.8). The pre-fix port also applied it a second
    /// time at `f.drunk` after the invaders override (×0.09 / ×3.24).
    #[test]
    fn the_drunk_wall_86_modifier_applies_once() {
        let mut w = ground();
        w.seeds.insert(tr_core::seeds::SeedFlags::DRUNK);
        // Player centre tile (0, 25) carries the ancient dungeon wall 86.
        w.tile_mut(0, 25).unwrap().wall = 86;
        let mut c = ctx(&w, 25.0 * 16.0, true);
        // Even with the flag also set, the duplicate arm is gone.
        c.flags.drunk = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(
            (r.spawn_rate, r.max_spawns),
            (180, 9),
            "600×0.3 / 5×1.8 applied once"
        );
        let mut c_noflag = ctx(&w, 25.0 * 16.0, true);
        c_noflag.flags.drunk = false;
        let r2 = get_spawn_rate(&c_noflag, &mut UnifiedRandom::new(1));
        assert_eq!(r, r2, "the arm rides the world DRUNK bit");
    }

    /// `NPC.cs:791-794` — Skyblock low tiles halve `spawnRate` (integer
    /// `/ 2`), and `:806`/`:859` skip the `townNPCs == 1` ladders (no
    /// draws). The pre-fix port had all three rows constants-off.
    #[test]
    fn the_skyblock_low_tiles_rate_halves_and_skips_the_town_one_arms() {
        let mut w = ground();
        w.skyblock_low_tiles = true;
        let c = ctx(&w, 25.0 * 16.0, true);
        let mut rng = UnifiedRandom::new(1);
        let r = get_spawn_rate(&c, &mut rng);
        assert_eq!(
            (r.spawn_rate, r.max_spawns),
            (300, 5),
            "600 / 2, cap untouched"
        );
        // Surface townNPCs == 1: noWorms latches, the graveyard/friendly
        // ladder is skipped and the stream is untouched.
        let mut c1 = ctx(&w, 25.0 * 16.0, true);
        c1.town_npcs = 1;
        let seed = 7;
        let got = post_draws(seed, |rng| {
            let r = get_spawn_rate(&c1, rng);
            assert_eq!((r.spawn_rate, r.max_spawns), (300, 5));
            assert!(r.no_worms, "noWorms still latches (`:857`)");
            assert!(!r.spawn_friendly);
        });
        assert_eq!(
            got,
            fresh_draws(seed),
            "the lowTiles guard skips the Next(3) ladder"
        );
        // Underworld townNPCs == 1: the whole `:806` arm is skipped: no
        // draws and no rescale. The underworld depth doubles the cap.
        let mut cu = ctx(&w, 650.0 * 16.0, true);
        cu.town_npcs = 1;
        let got = post_draws(seed, |rng| {
            let r = get_spawn_rate(&cu, rng);
            assert_eq!((r.spawn_rate, r.max_spawns), (300, 10));
            assert!(!r.no_worms && !r.spawn_friendly);
        });
        assert_eq!(
            got,
            fresh_draws(seed),
            "the lowTiles guard skips the Next(2)/Next(10) arm"
        );
    }

    /// W4-c3 gaps 2+3 — the dungeon band's spawn witnesses. The band is a
    /// pure roll ladder over the wall-colour pick; these pin the three
    /// style-10 kinds' arms (the 289 hardmode roll, the 34 1/7 roll, the
    /// 694 book-find) and the Plantera gate. WRITTEN, NOT RUN (code-only).
    /// A dungeon world: a solid blue-brick floor (tile 41) at row 340, the
    /// slab wall 94 behind the spawn column, the player far off-screen.
    fn dungeon_world() -> World {
        let mut w = World::new("t".into(), 400, 700);
        for x in 0..400 {
            for y in 340..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 41,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.compute_column_surface();
        // The slab wall behind the spawn column (num40 = 1).
        for y in 300..340 {
            let i = w.index(210, y);
            w.tiles[i].wall = 94;
        }
        w
    }

    fn dungeon_ctx(w: &World, hard: bool) -> SpawnContext<'_> {
        let mut c = ctx(w, 330.0 * 16.0, false);
        c.flags.zone_dungeon = true;
        c.flags.downed_boss3 = true;
        c.flags.hard_dungeon = hard;
        c.bound_mech_ok = false;
        c
    }

    #[test]
    fn w4_c3_the_giant_skull_needs_hard_dungeon_and_a_slab_wall() {
        // `NPC.cs:2693-2697`: hardDungeon && (num40 1/2) && Next(30) == 0.
        // Without hard_dungeon the 289 never comes out; with it, a sweep
        // finds it. The wall is the slab 94 (num40 = 1).
        let w = dungeon_world();
        let mut saw = false;
        for seed in 1..4000u64 {
            let c = dungeon_ctx(&w, true);
            if let Some(n) = spawn_npc_at(&c, &mut UnifiedRandom::new(seed as i32), 210, 330 * 16, false, false, false) {
                if n.kind == NpcKind::GiantCursedSkull {
                    saw = true;
                    break;
                }
            }
        }
        assert!(saw, "the hardmode dungeon sweep never rolled the 289");
        // The Plantera gate: hard_dungeon off -> no 289 however many rolls.
        let mut saw_off = false;
        for seed in 1..4000u64 {
            let c = dungeon_ctx(&w, false);
            if let Some(n) = spawn_npc_at(&c, &mut UnifiedRandom::new(seed as i32), 210, 330 * 16, false, false, false) {
                if n.kind == NpcKind::GiantCursedSkull {
                    saw_off = true;
                    break;
                }
            }
        }
        assert!(!saw_off, "no hard_dungeon, no 289 (the Plantera gate)");
    }

    #[test]
    fn w4_c3_the_cursed_skull_needs_the_default_wall() {
        // `NPC.cs:2745-2749`: num40 == 0 && Next(7) == 0. The default wall
        // (no slab/tile) keeps num40 = 0 unless the 1/7 re-roll hits.
        let mut w = dungeon_world();
        for y in 300..340 {
            let i = w.index(210, y);
            w.tiles[i].wall = 0; // the default wall -> num40 = 0
        }
        let mut saw = false;
        for seed in 1..4000u64 {
            let c = dungeon_ctx(&w, false);
            if let Some(n) = spawn_npc_at(&c, &mut UnifiedRandom::new(seed as i32), 210, 330 * 16, false, false, false) {
                if n.kind == NpcKind::CursedSkull {
                    saw = true;
                    break;
                }
            }
        }
        assert!(saw, "the default-wall dungeon sweep never rolled the 34");
    }

    #[test]
    fn w4_c3_the_water_bolt_mimic_spawns_at_the_closest_book_closed() {
        // `NPC.cs:2756-2764`: Next(8) == 0 -> AI_FindNearbyBook (closest,
        // on-screen-gated) -> SpawnNPC(bookX*16+8, bookY*16, 694, ai3=3).
        // A book tile (50) in the scan rect, off-screen; the mimic lands
        // at the book with ai[3] = 3 (the closed book).
        let mut w = dungeon_world();
        // The book at (215, 330): inside the 32x32 scan centred (194, 324),
        // off-screen (the player is at (0, 330*16), the book at x=215 is
        // far right). The scan's closest-book pick takes it.
        let i = w.index(215, 330);
        w.tiles[i] = Tile { kind: 50, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut found = None;
        for seed in 1..6000u64 {
            let mut c = dungeon_ctx(&w, false);
            // The player far left so the book at x=215 passes the off-screen
            // check (CheckNotSpawningOnScreen: the spawn-screen rect is
            // centred on the player).
            c.player_center = (0.0, 330.0 * 16.0);
            c.player_pos = (0.0, 330.0 * 16.0);
            if let Some(n) = spawn_npc_at(&c, &mut UnifiedRandom::new(seed as i32), 210, 340 * 16, false, false, false) {
                if n.kind == NpcKind::WaterBoltMimic {
                    found = Some(n);
                    break;
                }
            }
        }
        let n = found.expect("the book-find sweep never rolled the 694");
        assert_eq!(n.ai[3], 3.0, "the closed-book spawn arg (:2761)");
        assert_eq!(n.facing, 0, "NewNPC leaves direction 0 (`NPC.cs:8390-8394`)");
        // Bottom = (bookX*16+8, bookY*16): x = 215*16+8 - 44/2, y = 330*16 - 44.
        assert_eq!(n.x, 215.0 * 16.0 + 8.0 - 22.0);
        assert_eq!(n.y, 330.0 * 16.0 - 44.0);
    }

    #[test]
    fn w4_c3_the_dungeon_band_is_terminal_and_deterministic() {
        // The band returns inside every arm (the C#'s return-per-arm shape);
        // the same seed replays the same outcome. The pre-Skeletron Guardian
        // arm first draws the `RollLuck(7)` wall re-roll (`NPC.cs:2649`) and
        // then spawns the 68 Dungeon Guardian (`NPC.cs:2653-2662`).
        let w = dungeon_world();
        for seed in 1..200u64 {
            let c = dungeon_ctx(&w, true);
            let a = spawn_npc_at(&c, &mut UnifiedRandom::new(seed as i32), 210, 340 * 16, false, false, false);
            let b = spawn_npc_at(&c, &mut UnifiedRandom::new(seed as i32), 210, 340 * 16, false, false, false);
            assert_eq!(a.map(|n| (n.kind, n.x.to_bits(), n.ai[3])), b.map(|n| (n.kind, n.x.to_bits(), n.ai[3])), "seed {seed}");
        }
        // Pre-Skeletron: the Guardian arm spawns the 68 Dungeon Guardian
        // (`NPC.cs:2653-2662`, c1156 F4). The arm is unconditional and
        // terminal, so every seed yields it.
        let mut c = dungeon_ctx(&w, false);
        c.flags.downed_boss3 = false;
        for seed in 1..200u64 {
            let n = spawn_npc_at(&c, &mut UnifiedRandom::new(seed as i32), 210, 340 * 16, false, false, false);
            assert_eq!(
                n.map(|n| n.kind),
                Some(NpcKind::DungeonGuardian),
                "the Guardian arm (seed {seed})"
            );
        }
    }

    /// `NPC.cs:2653-2662`: `flag12 = !downedBoss3` is cleared by
    /// `SpecialSeedFeatures.NoDungeonGuardian` (`Main.onlyShimmerOceanWorlds`:
    /// drunk && tenthAnniversary && !remix && !zenith && !notTheBees) — a
    /// shimmer-ocean world skips the pre-Skeletron Dungeon Guardian.
    #[test]
    fn the_dungeon_guardian_arm_skips_a_shimmer_ocean_world() {
        let mut w = dungeon_world();
        w.seeds.insert(tr_core::seeds::SeedFlags::DRUNK);
        w.seeds.insert(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        let mut c = dungeon_ctx(&w, false);
        c.flags.downed_boss3 = false;
        for seed in 1..200u64 {
            let n = spawn_npc_at(&c, &mut UnifiedRandom::new(seed as i32), 210, 340 * 16, false, false, false);
            assert_ne!(
                n.map(|n| n.kind),
                Some(NpcKind::DungeonGuardian),
                "the NoDungeonGuardian seed skips the Guardian (seed {seed})"
            );
        }
        // Control: without the seed pair the same ctx is the Guardian arm.
        let w_plain = dungeon_world();
        let mut c_plain = dungeon_ctx(&w_plain, false);
        c_plain.flags.downed_boss3 = false;
        let n = spawn_npc_at(&c_plain, &mut UnifiedRandom::new(1), 210, 340 * 16, false, false, false);
        assert_eq!(n.map(|n| n.kind), Some(NpcKind::DungeonGuardian));
    }

    /// `NPC.cs:2663`: the bound Mechanic gate carries `!waterTile` between
    /// `Next(5) == 0` and the `!AnyNPCs(123)` / depth terms — water two tiles
    /// above the spawn row (`NPC.cs:1058`) closes the arm.
    #[test]
    fn the_bound_mechanic_arm_skips_a_water_tile() {
        let w = dungeon_world();
        let mut dry_hits = 0;
        for seed in 1..=200u64 {
            let mut c = dungeon_ctx(&w, false);
            c.bound_mech_ok = true;
            let n = spawn_npc_at(&c, &mut UnifiedRandom::new(seed as i32), 210, 330 * 16, false, false, false);
            if n.is_some_and(|n| n.kind == NpcKind::BoundMechanic) {
                dry_hits += 1;
            }
        }
        assert!(dry_hits > 0, "the dry dungeon tile rolls the bound Mechanic");
        // The same world with water on rows 329 and 328 (waterTile: liquid on
        // both, water at spawnTileY - 1): the arm never spawns.
        let mut ww = dungeon_world();
        ww.tile_mut(210, 329).unwrap().liquid = 255;
        ww.tile_mut(210, 328).unwrap().liquid = 255;
        for seed in 1..=200u64 {
            let mut c = dungeon_ctx(&ww, false);
            c.bound_mech_ok = true;
            let n = spawn_npc_at(&c, &mut UnifiedRandom::new(seed as i32), 210, 330 * 16, false, false, false);
            assert_ne!(
                n.map(|n| n.kind),
                Some(NpcKind::BoundMechanic),
                "water two tiles above closes the bound Mechanic (seed {seed})"
            );
        }
    }

    #[test]
    fn the_rate_floor_and_cap_hold() {
        // NPC.cs:750-757: rate >= 60 (600x0.1), max <= 15 (5x3). The deepest
        // vanilla-compoundable stack here: underground desert x0.2/x3 capped.
        let w = ground();
        let mut c = ctx(&w, 120.0 * 16.0, true);
        c.flags.zone_underground_desert = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        // 600 x0.4 (deep) x0.2 (UD) = 48 -> floored at 60 (NPC.cs:750-753).
        assert_eq!(r.spawn_rate, 60);
        assert_eq!(r.max_spawns, 15, "x3 of 5 capped at 15");
    }

    #[test]
    fn moon_event_forces_the_raid_pacing() {
        // NPC.cs:772-776: maxSpawns = 5 x (2 + 0.3x1) = 11, spawnRate = 20 —
        // gated on the player above the surface line (25 < worldSurface 30).
        let w = ground();
        let mut c = ctx(&w, 25.0 * 16.0, false);
        c.flags.moon_event = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (20, 11));
    }

    #[test]
    fn the_moon_pacing_keeps_the_unpaced_rate_underground() {
        // `NPC.cs:772`: `(Main.pumpkinMoon || Main.snowMoon) &&
        // (Main.remixWorld || player.position.Y < Main.worldSurface * 16.0)`
        // — an UNDERGROUND player during a moon event keeps the un-paced
        // rate (research 24's errata; the port had applied it everywhere).
        // y = 600 px = tile 37.5 >= worldSurface 30, but below the depth
        // band's `worldSurface*16 + sHeight` = 1680 px, so the plain night
        // arm applies: 600 x0.6 = 360, (float)6.5 -> 6. The inner night
        // moon arm (`:543-547`) carries the same `< worldSurface*16` gate,
        // so neither the x0.2/x2 nor the 20/11 override fires.
        let w = ground();
        let mut c = ctx(&w, 600.0, false);
        c.flags.moon_event = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (360, 6));
        // The boundary is STRICT `<`: exactly on the line stays un-paced.
        let mut on_line = ctx(&w, 30.0 * 16.0, false);
        on_line.flags.moon_event = true;
        let r = get_spawn_rate(&on_line, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (360, 6));
    }

    #[test]
    fn invaders_override_forces_the_raid_pacing() {
        // NPC.cs:782-786: maxSpawns = 5 x (2 + 0.3x1) = 11, spawnRate = 20.
        let w = ground();
        let mut c = ctx(&w, 25.0 * 16.0, false);
        c.invaders = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (20, 11));
    }

    #[test]
    fn dd2_reset_restores_defaults_after_moon_pacing_and_closes_the_town_gate() {
        // `NPC.cs:777-781`: `if (DD2Event.Ongoing && ZoneOldOneArmy) {
        // maxSpawns = defaultMaxSpawns; spawnRate = defaultSpawnRate; }`
        // sits AFTER the moon-event pacing (`:772-776`) and BEFORE the
        // invaders override (`:782-786`).
        let w = ground();
        let mut c = ctx(&w, 25.0 * 16.0, false);
        c.flags.moon_event = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (20, 11), "moon pacing alone");
        // Both terms are required.
        c.flags.dd2_ongoing = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(
            (r.spawn_rate, r.max_spawns),
            (20, 11),
            "DD2 ongoing outside the Old One's Army zone does not reset"
        );
        c.flags.dd2_ongoing = false;
        c.flags.zone_old_one_army = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(
            (r.spawn_rate, r.max_spawns),
            (20, 11),
            "Old One's Army zone without the ongoing event does not reset"
        );
        // Both on: the moon pacing is reset to 600 / 5.
        c.flags.dd2_ongoing = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(
            (r.spawn_rate, r.max_spawns),
            (600, 5),
            "DD2 reset restores defaultSpawnRate/defaultMaxSpawns"
        );
        // The invaders override runs AFTER the reset and still wins.
        c.invaders = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(
            (r.spawn_rate, r.max_spawns),
            (20, 11),
            "invaders override follows the DD2 reset"
        );

        // `NPC.cs:800`: the town gate ends with `&& !ZoneOldOneArmy`, so
        // the zone alone closes it with no draws (town 2 rolls `Next(3)`).
        let w = ground();
        let mut open = ctx(&w, 25.0 * 16.0, true);
        open.town_npcs = 2;
        let mut closed = open;
        closed.flags.zone_old_one_army = true;
        let seed = 11;
        let opened = post_draws(seed, |rng| {
            let r = get_spawn_rate(&open, rng);
            assert!(r.no_worms, "the surface latch (`:905`)");
        });
        assert_ne!(opened, fresh_draws(seed), "the open gate draws");
        let shut = post_draws(seed, |rng| {
            let r = get_spawn_rate(&closed, rng);
            assert_eq!((r.spawn_rate, r.max_spawns), (600, 5));
            assert!(
                !r.no_worms && !r.spawn_friendly,
                "the zone closes the town gate"
            );
        });
        assert_eq!(
            shut,
            fresh_draws(seed),
            "the closed gate leaves the stream untouched"
        );
    }

    #[test]
    fn the_town_three_expert_gate_uses_the_real_expert_mode() {
        // `NPC.cs:917`: `if (!Main.expertMode || Main.rand.Next(30) != 0)
        // spawnFriendly = true;` — `Main.expertMode` = `Main.Difficulty >=
        // Expert` (`Main.cs:2899`, `npc_expert_mode`): Expert/Master draw
        // `Next(30)`, Classic and Journey short-circuit with no draw, and
        // For-the-Worthy (Classic + getGoodWorld `+1`, `:2920-2923`) is
        // Expert.
        let w = ground();
        let y = 25.0 * 16.0;
        // Classic: no draw, friendly is set unconditionally.
        let mut classic = ctx(&w, y, true);
        classic.town_npcs = 3;
        let seed = 42;
        let got = post_draws(seed, |rng| {
            let r = get_spawn_rate(&classic, rng);
            assert!(r.no_worms, "the surface latch (`:905`)");
            assert!(r.spawn_friendly, "classic short-circuits to friendly");
            assert_eq!(r.max_spawns, 3, "`(float)(5) * 0.6` (`:921`)");
        });
        assert_eq!(got, fresh_draws(seed), "classic draws nothing");
        // Journey (`game_mode == 3`) stays in the Classic bucket: no draw.
        let mut journey = ground();
        journey.game_mode = 3;
        let mut c = ctx(&journey, y, true);
        c.town_npcs = 3;
        let got = post_draws(seed, |rng| {
            let r = get_spawn_rate(&c, rng);
            assert!(r.spawn_friendly, "Journey is not expert (`Difficulty` 1.0)");
        });
        assert_eq!(got, fresh_draws(seed), "Journey draws nothing");
        // Expert and Classic+FTW: exactly one `Next(30)` decides the flag.
        let mut expert = ground();
        expert.game_mode = 1;
        let mut ftw = ground();
        ftw.seeds
            .insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let mut hits = 0;
        let mut misses = 0;
        for seed in 1..=60u64 {
            for (label, world) in [("expert", &expert), ("classic+ftw", &ftw)] {
                let mut c = ctx(world, y, true);
                c.town_npcs = 3;
                let mut rng = UnifiedRandom::new(seed as i32);
                let r = get_spawn_rate(&c, &mut rng);
                let mut want = UnifiedRandom::new(seed as i32);
                let roll = want.next_max(30);
                assert_eq!(
                    rng, want,
                    "{label} seed {seed}: the gate consumes exactly one Next(30)"
                );
                assert_eq!(
                    r.spawn_friendly,
                    roll != 0,
                    "{label} seed {seed}: friendly iff Next(30) != 0"
                );
                assert_eq!(r.max_spawns, 3, "{label} seed {seed}");
                if roll == 0 {
                    hits += 1;
                } else {
                    misses += 1;
                }
            }
        }
        assert!(hits > 0 && misses > 0, "both Next(30) outcomes observed");
    }

    // ---- W4-c41: the town-block + invaders re-verification census ----

    #[test]
    fn the_infected_seed_opens_the_town_gate_in_corruption_only() {
        // `NPC.cs:794-799`: `flag = ZoneCorrupt || ZoneCrimson`, cleared by
        // `Main.infectedSeed` (`:795-798`) — but the gate's explicit
        // `!this.ZoneCrimson` term survives the clear. The pre-fix port
        // folded both into `zone_evil` and closed the gate on an infected
        // corruption world (the dirty case below).
        let w = ground();
        let cases = [
            // (zone_evil, zone_crimson, infected_seed, gate_open)
            (true, false, false, false), // classic corruption closes
            (true, false, true, true),   // infected corruption OPENS (the fix)
            (true, true, true, false),   // infected crimson stays closed
            (false, true, false, false), // crimson alone closes
            (false, true, true, false),  // infected crimson alone still closes
        ];
        for (i, (evil, crimson, infected, open)) in cases.into_iter().enumerate() {
            let mut c = ctx(&w, 25.0 * 16.0, true);
            c.town_npcs = 2;
            c.flags.zone_evil = evil;
            c.flags.zone_crimson = crimson;
            c.flags.infected_seed = infected;
            let seed = 11;
            let got = post_draws(seed, |rng| {
                let r = get_spawn_rate(&c, rng);
                if open {
                    assert!(r.no_worms, "case {i}: the surface latch (`:883`)");
                } else {
                    assert!(!r.no_worms && !r.spawn_friendly, "case {i} closed");
                }
            });
            if open {
                assert_ne!(got, fresh_draws(seed), "case {i}: the ladder drew");
            } else {
                assert_eq!(got, fresh_draws(seed), "case {i}: stream untouched");
            }
        }
    }

    #[test]
    fn the_invaders_override_outranks_the_chain_but_yields_to_the_dungeon_ten() {
        // The override (`NPC.cs:782-786`) runs AFTER the floor/cap
        // (`:750-757`), so it overwrites whatever the chain produced; the
        // pre-Skeletron dungeon arm (`:787-790`) runs AFTER it and takes
        // the rate back to 10 while the override's max 11 stays.
        let w = ground();
        let mut c = ctx(&w, 25.0 * 16.0, false);
        c.flags.blood_moon = true; // the chain would give 108/10 (`:534-542`)
        c.invaders = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (20, 11));
        c.flags.zone_dungeon = true; // `:787-790` after the override
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (10, 11));
        c.flags.downed_boss3 = true; // Skeletron down — the dungeon arm off
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (20, 11));
    }

    #[test]
    fn the_invaders_rate_stage_draws_nothing() {
        // The override (`NPC.cs:782-786`) is pure arithmetic and the town
        // gate's `!invaders` term (`:800`) closes the block — the whole
        // rate stage consumes zero draws even with town NPCs and a
        // graveyard up (the invasion ladder's draws come later, in
        // `SpawnAnNPC`).
        let w = ground();
        let mut c = ctx(&w, 25.0 * 16.0, true);
        c.invaders = true;
        c.town_npcs = 3;
        c.flags.zone_graveyard = true;
        let seed = 7;
        let got = post_draws(seed, |rng| {
            let r = get_spawn_rate(&c, rng);
            assert_eq!((r.spawn_rate, r.max_spawns), (20, 11));
            assert!(!r.no_worms && !r.spawn_friendly);
        });
        assert_eq!(got, fresh_draws(seed), "the rate stage must draw nothing");
    }

    /// One C#-transcribed reference run of the town block (`NPC.cs:800-924`):
    /// consumes the arm's draws from `reference` in the vanilla order (the
    /// census — every width and condition re-derived from the source, not
    /// from the port) and returns the expected (rate, max, noWorms,
    /// spawnFriendly). `base` is the (rate, max) pair the chain handed the
    /// block (the candle modifiers already applied).
    fn town_block_reference(
        reference: &mut UnifiedRandom,
        underworld: bool,
        town: i32,
        graveyard: bool,
        peace_candle: bool,
        low_tiles: bool,
        expert_mode: bool,
        base: (i32, i32),
    ) -> (i32, i32, bool, bool) {
        let (mut rate, mut max) = base;
        let (mut nw, mut fr) = (false, false);
        if underworld {
            match town {
                1 => {
                    // `:806`: `!WorldGen.Skyblock.lowTiles` guards the whole arm.
                    if !low_tiles {
                        nw = reference.next_max(2) == 0; // `:808`
                        if reference.next_max(10) == 0 {
                            // `:812` — always drawn, the `if` is not an else-if
                            fr = true;
                            max = (max as f32 as f64 * 0.5) as i32; // `:815`
                        } else {
                            rate = (rate as f32 as f64 * 1.25) as i32; // `:819`
                        }
                    }
                }
                2 => {
                    nw = reference.next_max(4) != 0; // `:825`
                    if reference.next_max(5) == 0 {
                        // `:829`
                        fr = true;
                        max = (max as f32 as f64 * 0.5) as i32; // `:832`
                    } else {
                        rate = (rate as f32 as f64 * 1.5) as i32; // `:836`
                    }
                }
                3.. => {
                    nw = reference.next_max(10) != 0; // `:841`
                    if reference.next_max(3) == 0 {
                        // `:845`
                        fr = true;
                        max = (max as f32 as f64 * 0.5) as i32; // `:848`
                    } else {
                        rate = (rate as f32 * 2.0) as i32; // `:852` `(float)x * 2f`
                    }
                }
                _ => {}
            }
        } else if town >= 1 {
            nw = true; // `:858/:883/:905` — the unconditional surface latch
            if town == 1 && low_tiles {
                // `:859`: the low-tile worlds skip the townNPCs == 1 ladder.
            } else {
                // `:861/:884/:906`: `ZoneGraveyard && (!ZonePeaceCandle ||
                // Next(3) == 0)` — the gate draw fires only against a candle.
                let graveyard_arm =
                    graveyard && (!peace_candle || reference.next_max(3) == 0);
                match town {
                    1 => {
                        if graveyard_arm {
                            rate = (rate as f32 as f64 * 1.66) as i32; // `:863`
                            if reference.next_max(9) == 1 {
                                // `:864`
                                fr = true;
                                max = (max as f32 as f64 * 0.6) as i32; // `:867`
                            }
                        } else if reference.next_max(3) == 1 {
                            // `:870` — a SECOND Next(3) after a failed gate
                            fr = true;
                            max = (max as f32 as f64 * 0.6) as i32; // `:873`
                        } else {
                            rate = (rate as f32 * 2.0) as i32; // `:877`
                        }
                    }
                    2 => {
                        if graveyard_arm {
                            rate = (rate as f32 as f64 * 2.33) as i32; // `:886`
                            if reference.next_max(6) == 1 {
                                // `:887`
                                fr = true;
                                max = (max as f32 as f64 * 0.6) as i32; // `:890`
                            }
                        } else if reference.next_max(3) != 0 {
                            // `:893`
                            fr = true;
                            max = (max as f32 as f64 * 0.6) as i32; // `:896`
                        } else {
                            rate = (rate as f32 * 3.0) as i32; // `:900`
                        }
                    }
                    3.. => {
                        if graveyard_arm {
                            rate = (rate as f32 * 3.0) as i32; // `:908`
                            if reference.next_max(3) == 1 {
                                // `:909`
                                fr = true;
                                max = (max as f32 as f64 * 0.6) as i32; // `:912`
                            }
                        } else {
                            // `:917`: `if (!Main.expertMode || Main.rand.Next(30) != 0)`
                            if !expert_mode || reference.next_max(30) != 0 {
                                fr = true; // `:919`
                            }
                            max = (max as f32 as f64 * 0.6) as i32; // `:921`
                        }
                    }
                    _ => {}
                }
            }
        }
        (rate, max, nw, fr)
    }

    #[test]
    fn the_town_block_census_replays_the_c_draw_order_across_seeds() {
        // The CRITICAL census: every town arm (incl. 0) × depth ×
        // graveyard/candle × Skyblock.lowTiles × Main.expertMode, 63 seeds
        // each — the port's `SpawnRate` AND its whole stream tail must equal
        // the C#-transcribed reference (the draw widths, order and
        // short-circuits of `NPC.cs:800-924`).
        // The graveyard ladders are surface-only (`NPC.cs:856-923`); the
        // underworld arms (`:804-854`) never read the graveyard/candles.
        const UNDERWORLD_COMBOS: &[(bool, bool)] = &[(false, false)];
        const SURFACE_COMBOS: &[(bool, bool)] =
            &[(false, false), (true, false), (true, true)];
        for underworld in [false, true] {
            let y = if underworld { 620.0 * 16.0 } else { 25.0 * 16.0 };
            let combos = if underworld { UNDERWORLD_COMBOS } else { SURFACE_COMBOS };
            for low_tiles in [false, true] {
                for expert in [false, true] {
                    let mut w = ground();
                    w.skyblock_low_tiles = low_tiles;
                    if expert {
                        w.game_mode = 1; // Expert → `Main.expertMode`
                    }
                    for town in [0, 1, 2, 3] {
                        for &(graveyard, peace) in combos {
                            for seed in 1..64u64 {
                                let mut c = ctx(&w, y, true);
                                c.town_npcs = town;
                                c.flags.zone_graveyard = graveyard;
                                c.flags.zone_peace_candle = peace;
                                // The chain ahead of the block: the peace candle
                                // alone rescales 600→780 / 5→3 (`:738-739`); the
                                // underworld depth ladder doubles the cap 5→10
                                // (`:485`); `lowTiles` halves the rate (`:793`).
                                let base = if underworld {
                                    (if low_tiles { 300 } else { 600 }, 10)
                                } else if peace {
                                    (if low_tiles { 390 } else { 780 }, 3)
                                } else {
                                    (if low_tiles { 300 } else { 600 }, 5)
                                };
                                let mut reference = UnifiedRandom::new(seed as i32);
                                let want = town_block_reference(
                                    &mut reference,
                                    underworld,
                                    town,
                                    graveyard,
                                    peace,
                                    low_tiles,
                                    expert,
                                    base,
                                );
                                let mut rng = UnifiedRandom::new(seed as i32);
                                let r = get_spawn_rate(&c, &mut rng);
                                let got =
                                    (r.spawn_rate, r.max_spawns, r.no_worms, r.spawn_friendly);
                                assert_eq!(
                                    got, want,
                                    "underworld {underworld} low_tiles {low_tiles} expert {expert} town {town} graveyard {graveyard} peace {peace} seed {seed}"
                                );
                                assert_eq!(
                                    rng, reference,
                                    "the draw census: underworld {underworld} low_tiles {low_tiles} expert {expert} town {town} graveyard {graveyard} peace {peace} seed {seed}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    use super::*;
    use tr_core::tile::{Tile, FLAG_ACTIVE};

    fn ground_tall() -> World {
        // Tall enough that `UnderworldLayer = height - 200` sits well below the
        // play area, and with `world_surface` above the filled ground so that
        // spawns on it count as surface spawns.
        let mut w = World::new("t".into(), 400, 700);
        for x in 0..400 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.spawn_x = 200;
        w.spawn_y = 296;
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    // W4-f39 (was M5-SEED-2): the resolved season flags gate the night zombie
    // ladder's holiday arms (`NPC.cs:4728-4735`) and `GetBasicSlimeToSpawn`'s
    // holiday slimes (`NPC.cs:5663-5670`). The endless micro seeds feed
    // `World.halloween`/`xmas` through `forceHalloweenForever`/`forceXMasForever`
    // (`Main.cs:11222`/`:11226`, also `:13437`/`:13404` ← `WorldGen.cs:556`/`:560`); the spawner reads the
    // resolved flag (`ctx.flags.halloween`). Both C# arms sit behind
    // `Main.halloween`/`Main.xMas &&` short-circuits, so the flag's ONLY effect
    // on a classic out-of-season world is nothing — and in season it spends
    // the arm's own draw exactly where vanilla does.
    #[test]
    fn the_endless_holiday_flags_gate_the_spawner_holiday_arms() {
        let classic = ground_tall();
        let seeded = ground_tall();
        let night = night_ctx_flags(&classic, false, false);
        let mut holiday = night_ctx_flags(&seeded, false, false);
        // The resolved season flag the endless seed produces (`World.halloween`
        // = `check_halloween(.., force_forever=true)`).
        holiday.flags.halloween = true;
        // The stream fingerprint per seed (the `UnifiedRandom` state after
        // one surface-spawn call): the classic world skips the holiday
        // draws; the holiday flag consumes them (`:4546` Next(12) on every
        // attempt plus the conditional `:4741` Next(2) and its pick).
        let fingerprint = |c: &SpawnContext<'_>, seed: u64| -> (UnifiedRandom, Option<NpcKind>) {
            let mut rng = UnifiedRandom::new(seed as i32);
            let n = spawn_npc_at(c, &mut rng, 210, 295 * 16, false, false, false).map(|n| n.kind);
            (rng.clone(), n)
        };
        let mut shifted = 0usize;
        let mut compared = 0usize;
        for seed in 1..4000u64 {
            let a = fingerprint(&night, seed);
            let b = fingerprint(&holiday, seed);
            if a != b {
                shifted += 1;
                // S1-D-3z + F466/c2329: the holiday arms' GATE rolls shift
                // the stream even when they fail — the C# `&&` short-circuit
                // spends each draw either way: `:4546` `(halloween ||
                // ZoneGraveyard) && Next(12)` → Raven (301), then the eye
                // arm's `:4568` Halloween pick, then the torch roll's
                // TorchZombie (590, `:4729-4740`), then the `:4741`
                // halloween zombie arm `Next(2)` → Doctor/Superman/Pixie.
                // These are the valid holiday night outcomes on this fixture
                // (ground_tall: tile kind 0, classic difficulty, dry).
                assert!(
                    matches!(
                        b.1,
                        Some(NpcKind::Zombie)
                            | Some(NpcKind::TorchZombie)
                            | Some(NpcKind::Raven)
                            | Some(NpcKind::ZombieDoctor)
                            | Some(NpcKind::ZombieSuperman)
                            | Some(NpcKind::ZombiePixie)
                            | Some(NpcKind::DemonEye)
                            | Some(NpcKind::CataractEye)
                            | Some(NpcKind::SleepyEye)
                            | Some(NpcKind::DialatedEye)
                            | Some(NpcKind::GreenEye)
                            | Some(NpcKind::PurpleEye)
                            | Some(NpcKind::WanderingEye)
                            | Some(NpcKind::DemonEyeOwl)
                            | Some(NpcKind::DemonEyeSpaceship)
                            | Some(NpcKind::BaldZombie)
                            | Some(NpcKind::PincushionZombie)
                            | Some(NpcKind::SlimedZombie)
                            | Some(NpcKind::SwampZombie)
                            | Some(NpcKind::TwiggyZombie)
                            | Some(NpcKind::FemaleZombie)
                    ),
                    "the holiday arm's outcome kind, got {:?}",
                    b.1
                );
            } else {
                compared += 1;
                assert_eq!(a.1, b.1, "the classic outcome is unchanged");
            }
        }
        assert!(shifted > 0, "no seed took the holiday arm");
        // F466/c2329: with the `:4546` `(halloween || ZoneGraveyard) &&
        // Next(12)` arm ported, the holiday flag consumes that draw on
        // EVERY attempt (the C# `&&` gate) — the classic world draws none,
        // so the two streams diverge on every seed and `compared` stays 0.
        assert_eq!(
            compared, 0,
            "the :4546 Next(12) draw shifts every holiday attempt"
        );
        // The classic world itself: no flag, no draw, byte-identical ladder.
        let mut again = ground_tall();
        again.compute_column_surface();
        let plain = night_ctx_flags(&again, false, false);
        for seed in 1..500u64 {
            let mut a = UnifiedRandom::new(seed as i32);
            let mut b = UnifiedRandom::new(seed as i32);
            let _ = spawn_npc_at(&plain, &mut a, 210, 295 * 16, false, false, false);
            let _ = spawn_npc_at(&plain, &mut b, 210, 295 * 16, false, false, false);
            assert_eq!(a, b, "the classic ladder replays per seed");
        }
    }

    #[test]
    fn basic_slime_holiday_arms_spawn_the_csharp_kinds() {
        // `NPC.cs:5663-5670`: the default arm's holiday slimes are the
        // SlimeMasked (302) on halloween and `Main.rand.Next(333, 337)` =
        // the four ribbon slimes 333-336 on xmas. The pre-fix port spawned
        // the plain Blue slime in both arms. The chance helper
        // (`:5685-5692`) draws `Next(3) != 0` outside skyblock, and the miss
        // falls through to the forest ladder.
        let w = ground_tall();
        let mut c = ctx(&w, 300.0 * 16.0, true);
        c.flags.halloween = true;
        let mut masked = 0;
        for seed in 0..60u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let n = spawn_basic_slime_tile(&c, &mut rng, 210, 300, true, 1)
                .unwrap_or_else(|| panic!("seed {seed}: the slime arm returned None"));
            if n.kind == NpcKind::SlimeMasked {
                masked += 1;
                let (_, nh) = n.kind.size();
                assert_eq!(n.y, 300.0 * TILE_PX - nh, "seed {seed}: Bottom anchor");
            } else {
                assert_eq!(
                    n.kind,
                    NpcKind::Slime,
                    "seed {seed}: the holiday miss falls to the forest ladder"
                );
            }
        }
        assert!(masked > 0, "the halloween SlimeMasked arm fires");
        // Xmas: the `Next(333, 337)` pick spreads across all four ribbons.
        c.flags.halloween = false;
        c.flags.xmas = true;
        let mut ribbons = [0usize; 4];
        let mut misses = 0;
        for seed in 0..300u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let n = spawn_basic_slime_tile(&c, &mut rng, 210, 300, true, 1)
                .unwrap_or_else(|| panic!("seed {seed}: the xmas slime arm returned None"));
            match n.kind {
                NpcKind::SlimeRibbonWhite => ribbons[0] += 1,
                NpcKind::SlimeRibbonYellow => ribbons[1] += 1,
                NpcKind::SlimeRibbonGreen => ribbons[2] += 1,
                NpcKind::SlimeRibbonRed => ribbons[3] += 1,
                NpcKind::Slime => misses += 1,
                other => panic!("seed {seed}: unexpected xmas slime {other:?}"),
            }
        }
        assert!(
            ribbons.iter().all(|&hits| hits > 0),
            "all four ribbon slimes (333-336) fire, got {ribbons:?}"
        );
        assert!(misses > 0, "the 1/3 holiday miss reaches the forest ladder");
    }

    #[test]
    fn basic_slime_distance_gates_read_expert_mode() {
        // `NPC.cs:5671-5678`: `Next(3) == 0 || (spawnDist < 200 &&
        // !Main.expertMode)` → Green (-3); else `Next(10) == 0 &&
        // (spawnDist > 400 || Main.expertMode)` → Purple (-7); else Blue
        // (-1). The pre-fix port dropped the expertMode terms from both
        // gates.
        let mut wc = ground_tall();
        let mut we = ground_tall();
        we.game_mode = 1; // Expert (`npc_expert_mode` = true)
        let mut disagreements = 0;
        for dist in [10i32, 310, 450] {
            wc.spawn_x = 210 - dist;
            we.spawn_x = 210 - dist;
            let classic = ctx(&wc, 300.0 * 16.0, true);
            let expert = ctx(&we, 300.0 * 16.0, true);
            for seed in 0..60u64 {
                let want = |expert_mode: bool| -> SlimeVariant {
                    let mut r = UnifiedRandom::new(seed as i32);
                    let picked = if r.next_max(3) == 0 || (dist < 200 && !expert_mode) {
                        SlimeVariant::Green
                    } else if r.next_max(10) == 0 && (dist > 400 || expert_mode) {
                        SlimeVariant::Purple
                    } else {
                        SlimeVariant::Blue
                    };
                    if r.next_max(180) == 0 {
                        SlimeVariant::Pinky
                    } else {
                        picked
                    }
                };
                let mut rc = UnifiedRandom::new(seed as i32);
                let nc = spawn_basic_slime_tile(&classic, &mut rc, 210, 300, true, 1)
                    .unwrap_or_else(|| panic!("dist {dist} seed {seed}: classic None"));
                let mut re = UnifiedRandom::new(seed as i32);
                let ne = spawn_basic_slime_tile(&expert, &mut re, 210, 300, true, 1)
                    .unwrap_or_else(|| panic!("dist {dist} seed {seed}: expert None"));
                assert_eq!(nc.slime, want(false), "dist {dist} seed {seed}: classic");
                assert_eq!(ne.slime, want(true), "dist {dist} seed {seed}: expert");
                if nc.slime != ne.slime {
                    disagreements += 1;
                }
            }
        }
        assert!(disagreements > 0, "expertMode must change the distance gates");
    }

    // M5-SEED-2: the `vampirism` town-NPC pick (`WorldGen.cs:19998-20005`) —
    // the Zoologist (633) at the world spawn instead of the Guide (22,
    // `:20051-20058`), outranked by the `worldIsInfected` Dryad (20,
    // `:19985-19997`).
    #[test]
    fn the_vampirism_pick_places_the_zoologist_at_the_spawn() {
        use tr_core::seeds::{MicroSeedFlags, SeedFlags};
        assert_eq!(
            town_npc_at_spawn(SeedFlags::default(), MicroSeedFlags::default()),
            22,
            "the Guide"
        );
        assert_eq!(
            town_npc_at_spawn(
                SeedFlags::default(),
                MicroSeedFlags::from_sum(MicroSeedFlags::VAMPIRISM)
            ),
            633,
            "the Zoologist"
        );
        // `worldIsInfected` outranks `vampirism` in the C#'s else-if ladder.
        let both =
            MicroSeedFlags::from_sum(MicroSeedFlags::VAMPIRISM | MicroSeedFlags::WORLD_IS_INFECTED);
        assert_eq!(
            town_npc_at_spawn(SeedFlags::default(), both),
            20,
            "the Dryad"
        );
        // The seed arms (`WorldGen.cs:20006-20050`): remix → Tax Collector,
        // bees && !starve → Angler, getGood → Demolitionist, drunk → Party Girl.
        assert_eq!(
            town_npc_at_spawn(
                SeedFlags::from(SeedFlags::REMIX),
                MicroSeedFlags::default()
            ),
            441
        );
        assert_eq!(
            town_npc_at_spawn(
                SeedFlags::from(SeedFlags::NOT_THE_BEES),
                MicroSeedFlags::default()
            ),
            17
        );
        assert_eq!(
            town_npc_at_spawn(
                SeedFlags::from(SeedFlags::FOR_THE_WORTHY),
                MicroSeedFlags::default()
            ),
            38
        );
        assert_eq!(
            town_npc_at_spawn(
                SeedFlags::from(SeedFlags::DRUNK),
                MicroSeedFlags::default()
            ),
            208
        );
        assert_eq!(
            town_npc_at_spawn(
                SeedFlags::from(SeedFlags::DRUNK | SeedFlags::DONT_STARVE),
                MicroSeedFlags::default()
            ),
            124
        );
    }

    /// A03-0003 — `NPC.cs:372`: `raining = Main.raining` — the spawner's rain
    /// latch is the LIVE `Main.raining` (`ctx.flags.raining`, fed from
    /// `Rain::is_raining()` in `spawn_npcs`), never the stale save-time
    /// `World.raining` mirror. The night rain arm (`NPC.cs:4682-4697`,
    /// ZombieRaincoat 223) must fire on the flag alone, and the mirror alone
    /// must not switch it on.
    #[test]
    fn a03_0003_spawner_reads_live_raining_flag_not_world_mirror() {
        let mut mirror_only = ground_tall();
        mirror_only.raining = true; // save-time mirror only, flags stay false
        let c_mirror = night_ctx_flags(&mirror_only, false, false);
        let flags_world = ground_tall(); // world.raining stays false
        let mut c_flags = night_ctx_flags(&flags_world, false, false);
        c_flags.flags.raining = true;
        let count_raincoat = |c: &SpawnContext<'_>| {
            (1..=4000u64)
                .filter(|&seed| matches!(outcome(c, seed), Some((NpcKind::ZombieRaincoat, _))))
                .count()
        };
        assert_eq!(
            count_raincoat(&c_mirror),
            0,
            "World.raining mirror must not enable the spawner's rain arms"
        );
        assert!(
            count_raincoat(&c_flags) > 0,
            "flags.raining (Main.raining) must enable the night rain arm (223)"
        );
    }

    /// A03-0004 — `NewNPC`'s For-the-Worthy draw/remap (`NPC.cs:81731-81741`)
    /// runs at the primary `SpawnNPC`, BEFORE the multi-spawn arm's extra
    /// gates (`NPC.cs:2428-2444` firefly). Replay the exact C# draw order:
    /// chosen-tile head, style Next(7), firefly gate Next(1), PRIMARY FTW
    /// Next(3), then four × (gate Next(fireFlyMultiple), on-hit FTW Next(3)).
    #[test]
    fn a03_0004_firefly_primary_ftw_draw_precedes_extras_gates() {
        let mut w = World::new("t".into(), 800, 700);
        for x in 0..800 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: if y == 300 { 2 } else { 1 },
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.spawn_x = 400;
        w.spawn_y = 296;
        w.time = 0.0;
        w.firefly_friendly = 1; // the night firefly gate always hits
        w.firefly_multiple = 2; // extras roll Next(2): hits and misses
        w.stink_bug_chance = 1_000_000;
        w.butterfly_chance = 1_000_000;
        w.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        w.compute_column_surface();
        w.compute_chunks();
        let night = ctx(&w, 300.0 * 16.0, false);
        let mut extras_total = 0usize;
        let mut partial = 0usize;
        for seed in 1..=200u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut extras = Vec::new();
            let primary = spawn_npc_at_extras(
                &night, &mut rng, 400, 300 * 16, false, false, true, &mut extras,
            )
            .unwrap_or_else(|| panic!("seed {seed}: the firefly gate always hits at night"));
            assert_eq!(primary.kind, NpcKind::Firefly, "seed {seed}: primary 355");
            assert!(
                extras.iter().all(|e| e.kind == NpcKind::Firefly),
                "seed {seed}: extras are 355 fireflies"
            );
            extras_total += extras.len();
            if extras.len() < 4 {
                partial += 1;
            }
            let mut want = UnifiedRandom::new(seed as i32);
            replay_chosen_tile_head(&night, 400, 300, &mut want);
            let _style = want.next_max(7); // GetZombieSettings
            assert_eq!(want.next_max(1), 0, "seed {seed}: firefly gate (friendly=1)");
            let _primary_ftw = want.next_max(3); // primary NewNPC FTW draw FIRST
            let mut want_extras = 0usize;
            for _ in 0..4 {
                if want.next_max(2) == 0 {
                    let _extra_ftw = want.next_max(3);
                    want_extras += 1;
                }
            }
            assert_eq!(extras.len(), want_extras, "seed {seed}: extra count");
            assert_eq!(
                rng.peek(),
                want.peek(),
                "seed {seed}: primary FTW Next(3) must precede the extras gates"
            );
        }
        assert!(extras_total > 0, "the firefly extra gates never hit");
        assert!(partial > 0, "the firefly extra gates never missed");
    }

    /// A03-0005 — `NPC.cs:2804-2807`: the zone chain's `else if (ZoneMeteor)`
    /// arm spawns the Meteor Head (23) at the found tile ahead of the final
    /// `else` (DD2 / surface / underground ladders) and draws nothing past
    /// the shared chosen-tile head + style roll (classic seed).
    #[test]
    fn a03_0005_zone_meteor_spawns_the_meteor_head() {
        let w = ground_tall();
        let mut c = night_ctx_flags(&w, false, false);
        c.flags.zone_meteor = true;
        for seed in 1..=50u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let n = spawn_npc_at(&c, &mut rng, 210, 295 * 16, false, false, false)
                .unwrap_or_else(|| panic!("seed {seed}: the meteor arm must spawn"));
            assert_eq!(n.kind, NpcKind::MeteorHead, "seed {seed}");
        }
        let mut rng = UnifiedRandom::new(7);
        let n = spawn_npc_at(&c, &mut rng, 210, 295 * 16, false, false, false)
            .expect("the meteor arm spawns");
        assert_eq!(n.kind, NpcKind::MeteorHead);
        let mut want = UnifiedRandom::new(7);
        replay_chosen_tile_head(&c, 210, 295, &mut want);
        let _style = want.next_max(7); // GetZombieSettings
        assert_eq!(
            rng.peek(),
            want.peek(),
            "the meteor arm draws nothing past the style roll"
        );
    }

    fn night_ctx_at<'a>(w: &'a World) -> SpawnContext<'_> {
        let mut c = ctx(w, 295.0 * 16.0, false);
        c.player_center.1 = 295.0 * 16.0;
        c
    }

    fn night_ctx_flags<'a>(w: &'a World, hard: bool, blood: bool) -> SpawnContext<'a> {
        let mut c = night_ctx_at(w);
        c.flags.hard_mode = hard;
        c.flags.blood_moon = blood;
        c
    }

    /// Runs one spawn call at the surface tile column and classifies it.
    fn outcome(ctx: &SpawnContext<'_>, seed: u64) -> Option<(NpcKind, SlimeVariant)> {
        outcome_at(ctx, seed, 295 * 16)
    }

    /// The y-parameterized twin (pixels) — the underground tests spawn at
    /// their depth band.
    fn outcome_at(ctx: &SpawnContext<'_>, seed: u64, y_px: i32) -> Option<(NpcKind, SlimeVariant)> {
        outcome_at_x(ctx, seed, 210, y_px)
    }

    /// [`outcome_at`] at an explicit spawn column (the 205-215-column
    /// fixtures keep the default 210; the surface-water-pool fixtures sit at
    /// column 400).
    fn outcome_at_x(
        ctx: &SpawnContext<'_>,
        seed: u64,
        x: i32,
        y_px: i32,
    ) -> Option<(NpcKind, SlimeVariant)> {
        let mut rng = UnifiedRandom::new(seed as i32);
        spawn_npc_at(ctx, &mut rng, x, y_px, false, false, false).map(|n| (n.kind, n.slime))
    }

    #[test]
    fn the_night_ladder_produces_both_eyes_and_zombies() {
        // The 1/6 eye roll and the zombie fallthrough both hit across the
        // seed sweep (NPC.cs:4561 vs :4778+).
        let w = ground_tall();
        let c = night_ctx_flags(&w, false, false);
        let mut eyes = 0;
        let mut zombies = 0;
        let mut slimes = 0;
        for seed in 1..2000u64 {
            match outcome(&c, seed) {
                Some((NpcKind::DemonEye, _)) | Some((NpcKind::WanderingEye, _)) => eyes += 1,
                Some((NpcKind::Zombie, _)) => zombies += 1,
                Some((NpcKind::Slime, _)) => slimes += 1,
                _ => {}
            }
        }
        assert!(eyes > 0, "no eyes in the sweep");
        assert!(zombies > 0, "no zombies in the sweep");
        assert_eq!(slimes, 0, "the night surface never slimes");
    }

    #[test]
    fn the_new_moon_doubles_the_eye_roll() {
        // `Next(6) == 0 || (moonPhase == 4 && Next(2) == 0)` (`:4561`): the
        // phase-4 (New Moon, Main.cs:48195-48198) second roll can only fire
        // where the first missed, so the phase-4 sweep must see strictly more
        // eyes than the same seeds at phase 0 (Full Moon, Main.cs:48179-48182).
        let mut w0 = ground_tall();
        w0.moon_phase = 0;
        let c0 = night_ctx_flags(&w0, false, false);
        let mut w4 = ground_tall();
        w4.moon_phase = 4;
        let c4 = night_ctx_flags(&w4, false, false);
        let count = |c: &SpawnContext<'_>| -> usize {
            (1..2000u64)
                .filter(|seed| {
                    matches!(
                        outcome(c, *seed),
                        Some((NpcKind::DemonEye, _)) | Some((NpcKind::WanderingEye, _))
                    )
                })
                .count()
        };
        let (eyes0, eyes4) = (count(&c0), count(&c4));
        assert!(
            eyes0 > 0 && eyes4 > eyes0,
            "phase 0: {eyes0}, phase 4: {eyes4}"
        );
    }

    #[test]
    fn the_short_circuit_order_is_vanilla() {
        // A seed whose eye roll MISSES but whose moon roll HITS proves the
        // `||` order: the same seed is an eye at phase 4 and a zombie at
        // phase 0 (the moon roll never ran there).
        let mut w0 = ground_tall();
        w0.moon_phase = 0;
        let c0 = night_ctx_flags(&w0, false, false);
        let mut w4 = ground_tall();
        w4.moon_phase = 4;
        let c4 = night_ctx_flags(&w4, false, false);
        let mut found = false;
        for seed in 1..2000u64 {
            let at0 = outcome(&c0, seed);
            let at4 = outcome(&c4, seed);
            if matches!(at0, Some((NpcKind::Zombie, _)))
                && matches!(at4, Some((NpcKind::DemonEye, _)))
            {
                found = true;
                break;
            }
        }
        assert!(found, "no seed isolates the moon-phase arm");
    }

    #[test]
    fn hardmode_night_yields_the_wandering_eye() {
        // `:4563-4567`: hardmode eyes take 133 on the 1/3 roll.
        let w = ground_tall();
        let c = night_ctx_flags(&w, true, false);
        let mut wandering = 0;
        for seed in 1..3000u64 {
            if matches!(outcome(&c, seed), Some((NpcKind::WanderingEye, _))) {
                wandering += 1;
            }
        }
        assert!(wandering > 0, "no wandering eye in the hardmode sweep");
    }

    /// F466/c2329 — the night pre-ladder arms (`NPC.cs:4546-4560`) and the
    /// fresh Wandering Eye (133, `:4563-4567`).
    #[test]
    fn night_pre_ladder_arms_and_wandering_eye_stats() {
        // `:4546` `(halloween || ZoneGraveyard) && Next(12) == 0` → Raven
        // (301); `:4551` `ZoneGraveyard && Next(30) == 0` → Ghost (316);
        // `:4556` `(halloween || ZoneGraveyard) && hardMode && Next(10) == 0`
        // → Hoppin' Jack (304). The graveyard flag is live, so all three
        // fire in order before the eye roll.
        let w = ground_tall();
        let mut c = night_ctx_flags(&w, true, false);
        c.flags.zone_graveyard = true;
        let (mut ravens, mut ghosts, mut jacks) = (0, 0, 0);
        for seed in 1..=4000u64 {
            match outcome(&c, seed) {
                Some((NpcKind::Raven, _)) => ravens += 1,
                Some((NpcKind::Ghost, _)) => ghosts += 1,
                Some((NpcKind::HoppinJack, _)) => jacks += 1,
                _ => {}
            }
        }
        assert!(ravens > 0, "the :4546 Raven arm never fired");
        assert!(ghosts > 0, "the :4551 Ghost arm never fired");
        assert!(jacks > 0, "the :4556 Hoppin' Jack arm never fired");
        // `:4563-4567`: hardmode `Next(3) == 0` → a FRESH Wandering Eye
        // (C# `SpawnNPC(..., 133)` → `SetDefaults(133)`: lifeMax 300, not
        // the DemonEye's 60, `NPC.cs:10693`).
        let w2 = ground_tall();
        let c2 = night_ctx_flags(&w2, true, false);
        let mut seen = None;
        for seed in 1..=2000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&c2, &mut rng, 210, 295 * 16, false, false, false) {
                if n.kind == NpcKind::WanderingEye {
                    seen = Some(n);
                    break;
                }
            }
        }
        let n = seen.expect("the hardmode night rolls the Wandering Eye");
        assert_eq!(n.max_hp, 300, "NPC.cs:10693 SetDefaults(133) lifeMax");
        assert_eq!(n.max_hp, NpcKind::WanderingEye.max_hp());
        assert_ne!(n.max_hp, NpcKind::DemonEye.max_hp());
        assert_eq!(n.hp, n.max_hp, "fresh spawn at full life");
    }

    /// F466/c2330 — the night hardmode/blood-moon arms spawn the C# kinds
    /// (`NPC.cs:4625-4648`): 109 Clown, 53 The Groom, 536 The Bride, 104
    /// Werewolf, 140 Possessed Armor — not the plain Zombie.
    #[test]
    fn the_night_hardmode_arms_spawn_their_csharp_kinds() {
        // Hardmode night, liquid-free classic-difficulty world, blood moon
        // up, moonPhase 0 (the default): the `Next(50)` Clown roll draws on
        // every hardmode night; bloodMoon opens its hit and the
        // `RollOnlyBadLuck(300)` Groom/Bride pair; the full-moon Werewolf
        // (`moonPhase == 0`, `NPC.cs:4640`) and Possessed Armor (`Next(3) == 0`) split the
        // rest.
        let mut w = ground_tall();
        w.blood_moon = true;
        let c = night_ctx_flags(&w, true, true);
        let (mut clowns, mut grooms, mut brides, mut wolves, mut armors) = (0, 0, 0, 0, 0);
        for seed in 1..=20_000u64 {
            match outcome(&c, seed) {
                Some((NpcKind::Clown, _)) => clowns += 1,
                Some((NpcKind::TheGroom, _)) => grooms += 1,
                Some((NpcKind::TheBride, _)) => brides += 1,
                Some((NpcKind::Werewolf, _)) => wolves += 1,
                Some((NpcKind::PossessedArmor, _)) => armors += 1,
                _ => {}
            }
        }
        assert!(clowns > 0, "the :4627 Clown arm never fired");
        assert!(grooms > 0, "the :4632 The Groom arm never fired");
        assert!(brides > 0, "the :4637 The Bride arm never fired");
        assert!(wolves > 0, "the :4642 Werewolf arm never fired");
        assert!(armors > 0, "the :4647 Possessed Armor arm never fired");
    }

    /// F466/c2331 — the ice/snow night arm (`NPC.cs:4662-4681`): the
    /// armed-expert `Next(2)` is gated on `spawnArmedZombies && expertMode`
    /// and the arms spawn 169 / 155 / 431 / 161, not the plain Zombie.
    #[test]
    fn the_ice_snow_night_arm_gates_the_armed_split_and_spawns_the_kinds() {
        // Classic difficulty (game_mode 0, `expertMode` false): the arm
        // draws NO `Next(2)`; the expert world draws exactly one extra
        // `Next(2)` on the same seeds and only the armed split differs.
        let mut wc = ground_tall();
        // Active so `FindGroundTile` (`NPC.cs:5886-5905`) lands on the ice
        // tile itself; the spawn ladder reads `tileType` from that ground row
        // (`NPC.cs:329-337`).
        wc.tile_mut(210, 295).unwrap().kind = 147; // TileID.Sets.IcesSnow (NPC.cs:4662)
        wc.tile_mut(210, 295).unwrap().flags |= FLAG_ACTIVE;
        let mut we = ground_tall();
        we.tile_mut(210, 295).unwrap().kind = 147;
        we.tile_mut(210, 295).unwrap().flags |= FLAG_ACTIVE;
        we.game_mode = 1; // Expert (`npc_expert_mode` = true)
        let cc = night_ctx_flags(&wc, false, false);
        let ce = night_ctx_flags(&we, false, false);
        let (mut classic_eskimos, mut expert_armed, mut non_ice_agree) = (0, 0, 0);
        for seed in 1..=800u64 {
            let mut rc = UnifiedRandom::new(seed as i32);
            let nc = spawn_npc_at(&cc, &mut rc, 210, 295 * 16, false, false, false);
            let mut re = UnifiedRandom::new(seed as i32);
            let ne = spawn_npc_at(&ce, &mut re, 210, 295 * 16, false, false, false);
            if matches!(nc.as_ref().map(|n| n.kind), Some(NpcKind::ZombieEskimo)) {
                // Both reached the ice arm's else-if chain: classic did not
                // draw the armed `Next(2)`, expert did.
                let mut want = rc.clone();
                let roll = want.next_max(2);
                assert_eq!(
                    re.peek(),
                    want.peek(),
                    "seed {seed}: only the armed Next(2) differs"
                );
                let want_kind = if roll == 0 {
                    NpcKind::ArmedZombieEskimo
                } else {
                    NpcKind::ZombieEskimo
                };
                assert_eq!(
                    ne.as_ref().map(|n| n.kind),
                    Some(want_kind),
                    "seed {seed}: expert armed split"
                );
                classic_eskimos += 1;
                if want_kind == NpcKind::ArmedZombieEskimo {
                    expert_armed += 1;
                }
            } else {
                // Eye outcomes take the same stream on both difficulties.
                assert_eq!(
                    nc.as_ref().map(|n| n.kind),
                    ne.as_ref().map(|n| n.kind),
                    "seed {seed}: non-ice-arm outcomes agree"
                );
                assert_eq!(rc.peek(), re.peek(), "seed {seed}: no expert draw");
                non_ice_agree += 1;
            }
        }
        assert!(classic_eskimos > 0, "the ice arm never spawned on classic");
        assert!(expert_armed > 0, "the expert armed split never hit");
        assert!(non_ice_agree > 0, "the eye outcomes never ran");
        // Hardmode classic difficulty: 169 / 155 / 161 (no armed split).
        let mut wh = ground_tall();
        wh.tile_mut(210, 295).unwrap().kind = 147;
        wh.tile_mut(210, 295).unwrap().flags |= FLAG_ACTIVE;
        let ch = night_ctx_flags(&wh, true, false);
        let (mut ice, mut wolf, mut eski) = (0, 0, 0);
        for seed in 1..=3000u64 {
            match outcome(&ch, seed) {
                Some((NpcKind::IceElemental, _)) => ice += 1,
                Some((NpcKind::Wolf, _)) => wolf += 1,
                Some((NpcKind::ZombieEskimo, _)) => eski += 1,
                Some((NpcKind::ArmedZombieEskimo, _)) => {
                    panic!("classic difficulty must not roll the armed split")
                }
                _ => {}
            }
        }
        assert!(ice > 0, "the :4664 IceElemental arm never fired");
        assert!(wolf > 0, "the :4668 Wolf arm never fired");
        assert!(eski > 0, "the :4678 ZombieEskimo default never fired");
    }

    /// F466/c2331 — the night arms between the ice/snow block and the torch
    /// roll (`NPC.cs:4682-4729`): rain (ZombieRaincoat 223), skyblock
    /// (TorchZombie 590 / slime), graveyard extreme (691) and maggot (632).
    #[test]
    fn the_night_rain_skyblock_and_graveyard_arms_follow_the_csharp() {
        // `:4682-4697`: `raining && Next(2) == 0` → 223 on `Next(3) != 0`,
        // else the -54/-55 folded size variants (all 223).
        // A03-0003: the rain latch is `ctx.flags.raining` (`Main.raining`),
        // fed from `Rain::is_raining()`, not the `World.raining` save mirror.
        let w = ground_tall();
        let mut c = night_ctx_flags(&w, false, false);
        c.flags.raining = true;
        let seed = (1..5000u64)
            .find(|s| {
                let mut r = UnifiedRandom::new(*s as i32);
                replay_chosen_tile_head(&c, 210, 295, &mut r);
                let _style = r.next_max(7); // GetZombieSettings
                // `NPC.cs:3636-3639` — the underground-gnome roll precedes the
                // night ladder (a hit at y=295 in the surface band draws the
                // roster `Next(3)` too).
                if r.next_max(10) == 0 {
                    let _ = r.next_max(3);
                }
                if r.next_max(6) == 0 {
                    return false; // eye roll hit
                }
                let _ = r.next_max(300); // RollOnlyBadLuck(300) #1
                let _ = r.next_max(300); // RollOnlyBadLuck(300) #2
                r.next_max(2) == 0 // raining && Next(2) == 0
            })
            .expect("a rain-arm hit seed");
        let mut rng = UnifiedRandom::new(seed as i32);
        let n = spawn_npc_at(&c, &mut rng, 210, 295 * 16, false, false, false)
            .expect("the rain spawn places");
        assert_eq!(n.kind, NpcKind::ZombieRaincoat);
        let mut raincoats = 0;
        for seed in 1..=2000u64 {
            if matches!(outcome(&c, seed), Some((NpcKind::ZombieRaincoat, _))) {
                raincoats += 1;
            }
        }
        assert!(raincoats > 0, "the rain arm never fired");
        // `:4698-4718`: skyblock low-tiles (classic, no boss downed):
        // TorchZombie (590) on `Next(2) == 0`, else `GetBasicSlimeToSpawn`;
        // `spawnArmedZombies` is false there (`NPC.cs:5622-5625`).
        let mut ws = ground_tall();
        ws.skyblock_low_tiles = true;
        let cs = night_ctx_flags(&ws, false, false);
        let (mut torch, mut slimes, mut armed) = (0, 0, 0);
        for seed in 1..=4000u64 {
            match outcome(&cs, seed) {
                Some((NpcKind::TorchZombie, _)) => torch += 1,
                Some((NpcKind::Slime, _)) => slimes += 1,
                Some((NpcKind::ArmedTorchZombie, _)) => armed += 1,
                _ => {}
            }
        }
        assert!(torch > 0, "the :4702 TorchZombie arm never fired");
        assert!(slimes > 0, "the :4711 slime fallback never fired");
        assert_eq!(armed, 0, "spawnArmedZombies is false on boss-less skyblock");
        // `:4719-4728` graveyard: RollOnlyBadLuckExtreme(30) returns -1
        // without drawing at luck >= 0 (`GameContent/Luck.cs:53-60`), so 691 never
        // fires; the Maggot Zombie Next(20) (`:4724`) does.
        let wg = ground_tall();
        let mut cg = night_ctx_flags(&wg, false, false);
        cg.flags.zone_graveyard = true;
        let (mut maggots, mut moss) = (0, 0);
        for seed in 1..=4000u64 {
            match outcome(&cg, seed) {
                Some((NpcKind::MaggotZombie, _)) => maggots += 1,
                Some((NpcKind::MossZombie, _)) => moss += 1,
                _ => {}
            }
        }
        assert!(maggots > 0, "the :4724 Maggot Zombie arm never fired");
        assert_eq!(moss, 0, "RollOnlyBadLuckExtreme(30) cannot hit at luck 0");
    }

    #[test]
    fn the_deep_cavern_ladder_never_falls_to_a_surface_slime_tail() {
        // F466/c2335 — deep cavern (`y=350 > rockLayer 320`): the pre-fix
        // port ended the draped `NPC.cs:4928-5057` leading arms with an
        // invented Eater/Hornet/bat chain and a `GetBasicSlimeToSpawn` slime
        // tail (the test's Blue/Red/Yellow witnesses). The C# deep-cavern
        // chain (`NPC.cs:4928-5249`) has NO slime tail: the `:5012`
        // `Next(2) == 0` block's `:5058-5147` arms + `:5148-5206` skeleton
        // switch are terminal, and the gate-miss `:5208-5249` chain ends at
        // `:5246-5249` `else → 49` CaveBat. The only slimes in the cavern
        // chain are the leading `:4982` (`-6` Black / MotherSlime) and
        // `:4997` arms.
        let mut w = ground_tall();
        // A real cavern grid (494-506 Crawdads/Shellies/Salamanders): the
        // fresh `World::new` grid is all 0, which resolves to Slime (0) and
        // would leak a slime into this no-surface-slime-tail sweep.
        w.cavern_monster_type = [[494, 495, 494], [499, 502, 506]];
        // The C# spawn tile is a SCAN result: a solid ground row with open
        // air above (`NPC.cs:1086-1145`, `spawnTileY`). `ground_tall` is solid
        // from y=300 down, so a spawn at y=350 had no clearance and the
        // hardmode caster arms (`spawn_caster`'s collision gate) returned
        // None. Carve the cave the pick would have chosen.
        for x in 205..=215 {
            for y in 340..=349 {
                let i = w.index(x, y);
                w.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
            }
        }
        let mut c = ctx(&w, 350.0 * 16.0, true);
        c.flags.hard_mode = true;
        let mut variants: Vec<SlimeVariant> = Vec::new();
        let mut none_count = 0usize;
        let mut cave_kinds: Vec<NpcKind> = Vec::new();
        for seed in 1..4000u64 {
            match outcome_at(&c, seed, 350 * 16) {
                Some((NpcKind::Slime, v)) => variants.push(v),
                Some((k, _)) => cave_kinds.push(k),
                None => none_count += 1,
            }
        }
        // No-spawn seeds were the unported arms the C# spawns here through
        // `post_devourer_arms` (`:3798-3808` 300 Mouse, `:3744-3770` 85 Mimic),
        // now spawned (A03-0008). Their old combined share stays under 1/8;
        // the witness is that the cavern ladder never adds a surface slime tail.
        assert!(
            none_count * 8 < 4000,
            "{none_count} spawns failed to place in the deep-cavern ladder"
        );
        // `:5058-5084` hardmode arm + `:5148-5206` switch + `:5208-5249`
        // gate-miss bats are all present in the sweep.
        assert!(
            cave_kinds.contains(&NpcKind::ArmoredSkeleton),
            "the :5058 hardmode ArmoredSkeleton arm never fired"
        );
        assert!(
            cave_kinds.contains(&NpcKind::Skeleton),
            "the :5148 switch case 0 Skeleton never fired"
        );
        assert!(
            cave_kinds.iter().any(|k| matches!(
                k,
                NpcKind::HeadacheSkeleton
                    | NpcKind::MisassembledSkeleton
                    | NpcKind::PantlessSkeleton
            )),
            "the :5148 switch cases 1-3 never fired: {cave_kinds:?}"
        );
        assert!(
            cave_kinds.contains(&NpcKind::GiantBat) || cave_kinds.contains(&NpcKind::CaveBat),
            "the :5224/:5246 bat terminals never fired"
        );
        // Only the leading `:4982` Black Slime variant (or its `SpawnNPC`
        // Pinky promotion, A03-0006 / `NPC.cs:5257`) may appear — no
        // Blue/Red/Yellow surface slime tail (`:5246-5249` is CaveBat).
        assert!(
            variants
                .iter()
                .all(|v| matches!(v, SlimeVariant::Black | SlimeVariant::Pinky)),
            "the removed surface slime tail leaked: {variants:?}"
        );
    }

    #[test]
    fn the_shallow_underground_band_always_spawns_a_slime_or_the_worm() {
        // `NPC.cs:4825-4877`: `underGround = spawnTileY <= rockLayer`
        // (`:1144`) is a TERMINAL band — the worm roll, the hardmode 140/141
        // arms and the snow arm, then `else GetBasicSlimeToSpawn`. The
        // pre-fix port fell through into the deep-cavern ladder (miner/
        // skeleton/bat) there and never spawned the terminal slime.
        let mut w = ground_tall(); // world_surface 310, rock_layer 320
        for x in 205..215 {
            for y in 302..320 {
                let i = w.index(x, y);
                w.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
            }
        }
        let c = ctx(&w, 315.0 * 16.0, true);
        let mut slimes = 0usize;
        let mut kinds: Vec<NpcKind> = Vec::new();
        for seed in 1..2000u64 {
            if let Some((kind, _)) = outcome_at(&c, seed, 315 * 16) {
                kinds.push(kind);
                if kind == NpcKind::Slime {
                    slimes += 1;
                }
            }
        }
        assert!(slimes > 0, "the band's terminal slime never spawned");
        // The pre-split arms (`NPC.cs:3787-3812`) legitimately precede the
        // `underGround` band on every `spawnTileY > worldSurface` column:
        // the deep-critter 357 Worm / 448 GoldWorm and 447 GoldMouse /
        // 300 Mouse (`:3787-3808`) and the shallow-cave 359 Snail rows.
        // The shallow band itself only adds its terminal slime or the worm
        // head; the deep-cavern ladder (`:4928+`: beetles, Rock Golem,
        // skeletons, bats) never runs here.
        assert!(
            kinds.iter().all(|k| matches!(
                k,
                NpcKind::Slime
                    | NpcKind::GiantWormHead
                    | NpcKind::Worm
                    | NpcKind::GoldWorm
                    | NpcKind::GoldMouse
                    | NpcKind::Mouse
                    | NpcKind::Snail
            )),
            "the shallow band reached a cavern kind: {kinds:?}"
        );
    }

    /// `NPC.cs:1144-1148` / `:4825` — the shallow band is `spawnTileY <=
    /// rockLayer` (remix: `> rockLayer && <= maxTilesY - 190`); below it the
    /// `NPC.cs:4928-5057` deep-cavern leading arms run instead of the
    /// shallow worm/140/141/147 draws.
    #[test]
    fn the_shallow_band_is_depth_gated_and_the_remix_band_keeps_it() {
        let mut w = ground_tall(); // world_surface 310, rock_layer 320, height 700
        for x in 205..215 {
            for y in 335..352 {
                let i = w.index(x, y);
                w.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
            }
        }
        // Deep cavern y=350: hardmode must never roll the shallow 140/141/
        // 147 arms; the deep-cavern chain yields its own leading kinds.
        let mut c = ctx(&w, 350.0 * 16.0, false);
        c.flags.hard_mode = true;
        let mut saw_deep_leading = false;
        for seed in 1..4000u64 {
            if let Some((kind, _)) = outcome_at(&c, seed, 350 * 16) {
                assert!(
                    !matches!(
                        kind,
                        NpcKind::PossessedArmor | NpcKind::ToxicSludge | NpcKind::IceSlime
                    ),
                    "seed {seed}: shallow arm fired at deep-cavern depth: {kind:?}"
                );
                if matches!(
                    kind,
                    NpcKind::CochinealBeetle | NpcKind::CyanBeetle | NpcKind::RockGolem
                ) {
                    saw_deep_leading = true;
                }
            }
        }
        assert!(
            saw_deep_leading,
            "the deep-cavern leading arms never spawned"
        );
        // Remix override (`NPC.cs:1243-1249`): y=350 sits above
        // rockLayer - 20 (300) and not past maxTilesY - 190 (510), so the
        // `Next(3)` draw runs; on a non-zero (2/3 of seeds) it sets
        // `surfaceSpawn = true` and re-rolls `dayTime = Next(2) == 0`, which
        // routes the candidate into the surface ladder (`:4175`), ahead of
        // the shallow `underGround` band (`:4825`). Replay the chosen-tile
        // head (including the remix Next(3)/Next(2) draws) per seed and
        // assert both branches: the surface ladder yields surface kinds and
        // the remaining `underGround` band stays Slime/GiantWormHead.
        let mut wr = ground_tall();
        wr.seeds.insert(tr_core::seeds::SeedFlags::REMIX);
        for x in 205..215 {
            for y in 335..352 {
                let i = wr.index(x, y);
                wr.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
            }
        }
        let cr = ctx(&wr, 350.0 * 16.0, false);
        let (mut surface_seeds, mut band_seeds) = (0usize, 0usize);
        let mut surface_kinds: Vec<NpcKind> = Vec::new();
        let mut band_kinds: Vec<NpcKind> = Vec::new();
        for seed in 1..1000u64 {
            let mut reference = UnifiedRandom::new(seed as i32);
            let _ = set_spawn_marble_granite_flags(&cr, 210, 350, &mut reference);
            let _ = set_spawn_spider_flag(&cr, 210, 350, &mut reference);
            let gy = find_ground_tile(cr.world, 210, 350);
            let flags = set_spawn_flags_chosen_tile_tail(&cr, 210, 350, gy, &mut reference);
            if flags.surface {
                surface_seeds += 1;
            } else {
                band_seeds += 1;
            }
            if let Some((kind, _)) = outcome_at(&cr, seed, 350 * 16) {
                // The pre-split arms (`post_devourer_arms`, `NPC.cs:3722-4045`)
                // run for both branches and include the shallow critters.
                assert!(
                    !matches!(
                        kind,
                        NpcKind::CochinealBeetle | NpcKind::CyanBeetle | NpcKind::RockGolem
                    ),
                    "seed {seed}: the remix override reached the deep-cavern ladder: {kind:?}"
                );
                if flags.surface {
                    surface_kinds.push(kind);
                } else {
                    band_kinds.push(kind);
                }
            }
        }
        // The Next(3) non-zero arm is 2/3 of the seeds; the zero arm (and
        // the misses) keep the shallow band.
        assert!(
            surface_seeds > band_seeds && band_seeds > 0,
            "remix surfaceSpawn split: {surface_seeds} surface vs {band_seeds} band"
        );
        // `surfaceSpawn` routes into the surface ladder (`:4175`): surface-only
        // kinds (the day GoblinScout/slime, the night eyes/zombies) appear.
        assert!(
            surface_kinds.iter().any(|k| !matches!(
                k,
                NpcKind::Slime
                    | NpcKind::GiantWormHead
                    | NpcKind::Snail
                    | NpcKind::Worm
                    | NpcKind::GoldWorm
                    | NpcKind::GoldMouse
            )),
            "the remix surfaceSpawn override never reached the surface ladder: {surface_kinds:?}"
        );
        // `underGround` keeps the shallow band (`:4825`): its slime/worm tail
        // still spawns there.
        assert!(
            band_kinds
                .iter()
                .any(|k| matches!(k, NpcKind::Slime | NpcKind::GiantWormHead)),
            "the remix underGround band never spawned its slime/worm: {band_kinds:?}"
        );
    }

    #[test]
    fn the_deep_cavern_spawns_the_skeleton_family_and_the_bat() {
        // The deep-cavern chain (`NPC.cs:4928-5249`): the leading arms'
        // miner `Next(20)` (`:5090`), the `:5148` `switch Next(4)` skeleton
        // family (21/201/202/203) and the `:5246-5249` terminal CaveBat
        // (49) — no invented `Next(30)` bat roll or slime tail. The
        // underworld bit (`spawnTileY > maxTilesY - 190`) is the separate
        // `:4878-4926` chain whose terminal `else` is the Hellbat (60).
        let mut w = ground_tall();
        // Carve the cave air pocket at the spawn column: the real worlds'
        // caves have open air; the synthetic fill is solid.
        for x in 205..215 {
            for y in 335..352 {
                let i = w.index(x, y);
                w.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
            }
        }
        let mut c = ctx(&w, 350.0 * 16.0, true);
        let mut kinds: Vec<NpcKind> = Vec::new();
        for seed in 1..4000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&c, &mut rng, 210, 350 * 16, false, false, false) {
                kinds.push(n.kind);
            }
        }
        assert!(
            kinds.contains(&NpcKind::Skeleton),
            "no skeleton in the sweep"
        );
        assert!(
            kinds.contains(&NpcKind::UndeadMiner),
            "no miner in the sweep"
        );
        assert!(kinds.contains(&NpcKind::CaveBat), "no bat in the sweep");
        // The other three switch cases (`:5164-5205`).
        assert!(
            kinds.contains(&NpcKind::HeadacheSkeleton)
                && kinds.contains(&NpcKind::MisassembledSkeleton)
                && kinds.contains(&NpcKind::PantlessSkeleton),
            "the switch cases 1-3 never fired: {kinds:?}"
        );
        // The underworld depth (`:4878-4926`): its terminal else is the
        // Hellbat (60, `NPC.cs:4923-4926`) — a different chain from the
        // deep cavern's CaveBat (`:5246-5249`).
        let mut wu = ground_tall(); // height 700 → the underworld line is 510
        carve_pocket(&mut wu, 520);
        let cu = ctx(&wu, 520.0 * 16.0, true);
        let mut hellbats = 0;
        for seed in 1..6000u64 {
            if matches!(
                outcome_at(&cu, seed, 520 * 16),
                Some((NpcKind::Hellbat, _))
            ) {
                hellbats += 1;
            }
        }
        assert!(
            hellbats > 0,
            "the underworld branch's terminal else never spawned the Hellbat"
        );
    }

    /// F466/c2334 — the underworld branch (`NPC.cs:4878-4926`): the Tax
    /// Collector `Next(20)` / lava-bait `Next(8)` / Bone Serpent `Next(40)`
    /// draws precede the Fire Imp `Next(14)`; the chain is terminal.
    #[test]
    fn the_underworld_branch_draws_the_vanilla_chain() {
        let mut w = ground_tall(); // height 700 → the underworld line is 510
        carve_pocket(&mut w, 520);
        let c = ctx(&w, 520.0 * 16.0, true);
        let (mut imps, mut bats, mut butterflies, mut bones) = (0, 0, 0, 0);
        for seed in 1..=4000u64 {
            match outcome_at(&c, seed, 520 * 16) {
                Some((NpcKind::FireImp, _)) => imps += 1,
                Some((NpcKind::Hellbat, _)) => bats += 1,
                Some((NpcKind::HellButterfly, _)) => butterflies += 1,
                Some((NpcKind::BoneSerpentHead, _)) => bones += 1,
                _ => {}
            }
        }
        assert!(imps > 0, "the :4896 Fire Imp arm never fired");
        assert!(bats > 0, "the :4926 Hellbat terminal never fired");
        assert!(butterflies > 0, "the :4888 lava-bait day critter never fired");
        assert!(bones > 0, "the :4892 Bone Serpent arm never fired");
        // Exact stream replay on an Imp seed: head, style 7, `Next(8)` miss,
        // `Next(40)` miss, `Next(14)` hit → spawn and return (no hardmode
        // Tax Collector draw without hardmode, `:4884` short-circuits).
        let seed = (1..20_000u64)
            .find(|s| {
                let mut r = UnifiedRandom::new(*s as i32);
                replay_chosen_tile_head(&c, 210, 520, &mut r);
                let _style = r.next_max(7);
                let _gnome = r.next_max(10); // `:3636` — depth 520 is above the 33 band top
                r.next_max(8) != 0 && r.next_max(40) != 0 && r.next_max(14) == 0
            })
            .expect("an imp seed");
        let mut rng = UnifiedRandom::new(seed as i32);
        let n = spawn_npc_at(&c, &mut rng, 210, 520 * 16, false, false, false)
            .expect("the Fire Imp spawns in the pocket");
        assert_eq!(n.kind, NpcKind::FireImp);
        let mut want = UnifiedRandom::new(seed as i32);
        replay_chosen_tile_head(&c, 210, 520, &mut want);
        let _style = want.next_max(7);
        let _gnome = want.next_max(10); // `:3636` CheckToSpawnUndergroundGnomes
        let _n8 = want.next_max(8);
        let _n40 = want.next_max(40);
        let _n14 = want.next_max(14);
        assert_eq!(rng.peek(), want.peek(), "the underworld chain's stream tail");
    }

    /// F466/c2335 — the deep-cavern tail's gate-miss chain
    /// (`NPC.cs:5208-5249`): hallow (bitwise `&` Next(2) → Illuminant Slime
    /// 138 / Illuminant Bat 137), jungle (Jungle Bat 51), glowshroom (Spore
    /// Bat 634) and the Cave Bat terminal.
    #[test]
    fn the_deep_cavern_hallow_jungle_and_glowshroom_arms_follow_the_csharp() {
        let carve_cavern = |w: &mut World| {
            for x in 205..=215 {
                for y in 340..=349 {
                    let i = w.index(x, y);
                    w.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
                }
            }
        };
        // Hardmode + hallow: `hardMode && (ZoneHallow & (Next(2) == 0))` →
        // 138; the Next(2) miss falls through 5212/5216 to 5220 `hardMode &&
        // ZoneHallow` → 137.
        let mut wh = ground_tall();
        carve_cavern(&mut wh);
        let mut ch = ctx(&wh, 350.0 * 16.0, true);
        ch.flags.hard_mode = true;
        ch.flags.zone_hallow_deep = true;
        let (mut slimes, mut bats) = (0, 0);
        for seed in 1..=4000u64 {
            match outcome_at(&ch, seed, 350 * 16) {
                Some((NpcKind::IlluminantSlime, _)) => slimes += 1,
                Some((NpcKind::IlluminantBat, _)) => bats += 1,
                _ => {}
            }
        }
        assert!(slimes > 0, "the :5210 Illuminant Slime arm never fired");
        assert!(bats > 0, "the :5222 Illuminant Bat arm never fired");
        // ZoneJungle → 51 Jungle Bat on the gate miss (`:5212-5215`).
        let mut wj = ground_tall();
        carve_cavern(&mut wj);
        let mut cj = ctx(&wj, 350.0 * 16.0, true);
        cj.flags.zone_jungle = true;
        let mut jungle = 0;
        for seed in 1..=4000u64 {
            if matches!(outcome_at(&cj, seed, 350 * 16), Some((NpcKind::JungleBat, _))) {
                jungle += 1;
            }
        }
        assert!(jungle > 0, "the :5214 Jungle Bat arm never fired");
        // ZoneGlowshroom + tile 70: the gate hit reaches `:5117-5121` (635
        // SporeSkeleton) and the gate miss `:5216-5219` (634 SporeBat).
        let mut wg = ground_tall();
        carve_cavern(&mut wg);
        wg.tile_mut(210, 350).unwrap().kind = 70;
        let mut cg = ctx(&wg, 350.0 * 16.0, true);
        cg.flags.zone_glowshroom = true;
        let (mut spore_skeleton, mut spore_bat) = (0, 0);
        for seed in 1..=4000u64 {
            match outcome_at(&cg, seed, 350 * 16) {
                Some((NpcKind::SporeSkeleton, _)) => spore_skeleton += 1,
                Some((NpcKind::SporeBat, _)) => spore_bat += 1,
                _ => {}
            }
        }
        assert!(spore_skeleton > 0, "the :5119 Spore Skeleton arm never fired");
        assert!(spore_bat > 0, "the :5218 Spore Bat arm never fired");
    }

    /// W4-g51 id-136: the cavern-grid arm (`NPC.cs:5112-5116`) consumes
    /// `Next(3)` + (on a hit) `Next(2)` + `Next(3)` exactly where the C#
    /// draws them. The grid kinds (494-506) are now ported
    /// (`kind_from_net_id` maps them), so a hit RETURNS the spawn and the
    /// skeleton arm never runs. The DRAWS are the contract — the post-call
    /// stream equals the hand-replayed vanilla chain: the chosen-tile head +
    /// style 7, then the `NPC.cs:4928-5057` deep-cavern leading arms (at
    /// y=350 hardmode/biome/Tim-depth/marble/granite are all off, tile air),
    /// the `:5012` `Next(2)` gate, then miner `Next(20)` and grid
    /// `Next(3)`/`Next(2)`/`Next(3)`.
    #[test]
    fn w4_g51_the_cavern_grid_arm_consumes_the_vanilla_draws() {
        let mut w = ground_tall();
        w.cavern_monster_type = [[494, 495, 494], [499, 502, 506]];
        for x in 205..215 {
            for y in 335..352 {
                let i = w.index(x, y);
                w.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
            }
        }
        let c = ctx(&w, 350.0 * 16.0, true);
        let mut hits = 0;
        for seed in 1..4000u64 {
            // Pre-roll the exact gate chain: the `SetSpawnFlagsForChosenTile`
            // head (`NPC.cs:335`) first — the marble/granite scan
            // (`:1076-1141`) then `set_spawn_spider_flag` (`NPC.cs:1153`'s
            // Next(3) + the radius draw on 0) — then the GetZombieSettings
            // style, then the `NPC.cs:4928-5057` leading deep-cavern chain
            // and the `:5012` gate through the grid hit.
            let mut probe = UnifiedRandom::new(seed as i32);
            replay_chosen_tile_head(&c, 210, 350, &mut probe);
            let _ = probe.next_max(7); // GetZombieSettings
            // `NPC.cs:3636-3639` — the underground-gnome roll (depth 350 is
            // above the 341 band top, so a hit draws nothing more);
            // `:3787`/`:3798`/`:3809` — the deep-critter / Snail rows ahead
            // of the deep-cavern ladder (a hit takes its own arm).
            let _ = probe.next_max(10);
            if probe.next_max(8) == 0 || probe.next_max(13) == 0 {
                continue;
            }
            if probe.next_max(13) == 0 {
                continue;
            }
            // `NPC.cs:4932` beetles, `:4963` deep worm, `:4982` slime
            // (non-hard `Next(10)` + body `Next(3)`), `:4997` low-tile slime.
            if probe.next_max(60) == 0 {
                continue;
            }
            if probe.next_max(100) == 0 {
                continue;
            }
            if probe.next_max(10) == 0 {
                let _ = probe.next_max(3);
                continue;
            }
            if probe.next_max(4) == 0 {
                continue;
            }
            // `NPC.cs:5012` outer gate; `:5014`/`:5019` inner arms (the
            // shadow-candle/water/AnyNPCs(453) gates are open in this
            // fixture). `:5024` needs hardmode, the Tim depth is off at
            // y=350 (`(320 + 700) / 2 = 510`), marble/granite are absent.
            // A MISS on the `Next(2)` gate takes the `:5208-5249` else-if
            // chain (Cave Bat here) — the miner `:5090` and the grid `:5112`
            // live INSIDE the `Next(2) == 0` branch, so a gate miss never
            // reaches them.
            if probe.next_max(2) != 0 {
                continue;
            }
            if probe.next_max(35) == 0 {
                continue;
            }
            if probe.next_max(80) == 0 {
                continue;
            }
            // `:5090` miner (old tail / F466 scope) and `:5112` grid.
            if probe.next_max(20) == 0 || probe.next_max(3) != 0 {
                continue; // miner hit / grid miss
            }
            let _ = probe.next_max(2);
            let _ = probe.next_max(3);
            hits += 1;
            let mut rng = UnifiedRandom::new(seed as i32);
            let _ = spawn_npc_at(&c, &mut rng, 210, 350 * 16, false, false, false);
            // (The spawn ctor may refuse the carved pocket's geometry —
            // the DRAWS are the contract, not the placement.)
            // The hand replay: the same chain; the grid hit is terminal, so
            // the skeleton's Next(4)/Next(3) must NOT be consumed.
            let mut want = UnifiedRandom::new(seed as i32);
            replay_chosen_tile_head(&c, 210, 350, &mut want);
            let _ = want.next_max(7);
            let _ = want.next_max(10); // the underground-gnome roll (`:3636`)
            let _ = want.next_max(8); // deep critter (`:3787`)
            let _ = want.next_max(13); // deep critter (`:3798`)
            let _ = want.next_max(13); // Snail (`:3809`)
            let _ = want.next_max(60);
            let _ = want.next_max(100);
            if want.next_max(10) == 0 {
                let _ = want.next_max(3);
            }
            let _ = want.next_max(4);
            if want.next_max(2) == 0 {
                let _ = want.next_max(35);
                let _ = want.next_max(80);
                let _ = want.next_max(20);
                let _ = want.next_max(3);
                let _ = want.next_max(2);
                let _ = want.next_max(3);
            }
            assert_eq!(
                rng.next_max(1000),
                want.next_max(1000),
                "seed {seed}: the post-ladder streams agree"
            );
            if hits >= 50 {
                break;
            }
        }
        assert!(hits >= 50, "the sweep found grid hits");
    }

    #[test]
    fn the_ladder_is_deterministic_per_seed() {
        // Same seed, same outcome — the GetZombieSettings style roll rides
        // the same stream, so the whole selection replays identically.
        let w = ground_tall();
        let c = night_ctx_flags(&w, false, false);
        for seed in 1..200u64 {
            assert_eq!(outcome(&c, seed), outcome(&c, seed), "seed {seed}");
        }
    }

    fn ctx_at<'a>(w: &'a World, day: bool) -> SpawnContext<'a> {
        SpawnContext {
            moon_npc_counts: &[],
            world: w,
            player_center: (200.0 * TILE_PX, 295.0 * TILE_PX),
            player_pos: (200.0 * TILE_PX, 295.0 * TILE_PX),
            nearby_active_npcs: 0.0,
            town_npcs: 0,
            active_players: 1,
            screen_players: &[],
            day_time: day,
            player_life_max: 100,
            luck: 0.0,
            flags: SpawnFlags::default(),
            bound_goblin_ok: false,
            bound_wizard_ok: false,
            bound_mech_ok: false,
            invaders: false,
            downed_golem: false,
            downed_martians: false,
            invasion_type: 0,
            invasion_summoner_alive: false,
            invasion_captain_alive: false,
            invasion_walker_alive: false,
            invasion_saucer_alive: false,
            invasion_progress_30: false,
            invasion_size: 0, invasion_size_start: 0,
            any_danger: false,
            probe_exists: false,
            wyvern_exists: false,
            sky_behind_player: false,
            moon_boss_cap_count: 0.0,
            downed_boss1: false,
            sandstorm_happening: false,
            area_inputs: SpawnAreaInputs::default(),
            chum_rects: &[],
            spike_ball_rects: &[],
        }
    }

    /// A03-0026 / `NPC.cs:593-597`, `:661-665`: the dual-dungeons rate terms —
    /// `inDualDungeon` joins the dungeon `×0.3` / `×1.8` arm (and its else-if
    /// ladder), `tresspassingDualDungeon` applies the f32 `×0.6` / `×1.3`
    /// arm after the hallow block.
    #[test]
    fn a03_0026_dual_dungeon_rate_terms() {
        let w = ground();
        let d = SpawnFlags::default();
        assert!(!d.in_dual_dungeon && !d.tresspassing_dual_dungeon);
        // `inDualDungeon` alone (no ZoneDungeon): dungeon ×0.3 / ×1.8.
        let mut c = ctx(&w, 25.0 * 16.0, true);
        c.flags.in_dual_dungeon = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (180, 9), "600×0.3 / 5×1.8");
        // Same if-branch: the sandstorm else-if does not also fire.
        c.flags.zone_sandstorm = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!((r.spawn_rate, r.max_spawns), (180, 9));
        // `tresspassingDualDungeon` alone: f32 ×0.6 / ×1.3.
        let mut c = ctx(&w, 25.0 * 16.0, true);
        c.flags.tresspassing_dual_dungeon = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(
            (r.spawn_rate, r.max_spawns),
            ((600.0f32 * 0.6) as i32, (5.0f32 * 1.3) as i32)
        );
        // Stacked with the dungeon arm (`downed_boss3` clears the pre-Skeletron
        // rate-10 override): 180×0.6 = 108, 9×1.3 = 11.
        let mut c = ctx(&w, 25.0 * 16.0, true);
        c.flags.zone_dungeon = true;
        c.flags.in_dual_dungeon = true;
        c.flags.tresspassing_dual_dungeon = true;
        c.flags.downed_boss3 = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(
            (r.spawn_rate, r.max_spawns),
            ((180.0f32 * 0.6) as i32, (9.0f32 * 1.3) as i32)
        );
    }

    /// A03-0027 / `NPC.cs:1029-1032`, `:1144-1148`, `:1260-1279`: the
    /// dual-dungeon tile-48 refusal and the `underGround` flag written by the
    /// `Next(7)` switch.
    #[test]
    fn a03_0027_dual_dungeon_tile48_and_under_ground() {
        // PostCheckChosenSpawnTile: tile 48 refused only on dualDungeonsSeed.
        let mut w = ground();
        let i1020 = w.index(10, 20);
        w.tiles[i1020].kind = 48;
        let c = ctx(&w, 20.0 * 16.0, true);
        let mut rng = UnifiedRandom::new(1);
        assert!(
            post_check_chosen_spawn_tile(&c, 10, 20, 20, &mut rng),
            "no dual-dungeon seed: tile 48 passes PostCheckChosenSpawnTile"
        );
        w.micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
        let c = ctx(&w, 20.0 * 16.0, true);
        let mut rng = UnifiedRandom::new(1);
        assert!(
            !post_check_chosen_spawn_tile(&c, 10, 20, 20, &mut rng),
            "dualDungeonsSeed: tile 48 is refused (NPC.cs:1029-1032)"
        );
        // Non-dual underGround: `spawnTileY <= rockLayer`.
        let mut w = ground_tall();
        let c = ctx(&w, 300.0 * 16.0, true);
        for y in [300, 350] {
            let mut rng = UnifiedRandom::new(1);
            let ground_y = find_ground_tile(&w, 210, y);
            let f = set_spawn_flags_chosen_tile_tail(&c, 210, y, ground_y, &mut rng);
            assert_eq!(f.under_ground, (y as f64) <= w.rock_layer, "y={y}");
        }
        // Dual-dungeon switch: the only draw at y=350 (below rockLayer, no
        // desert scan / remix block) is Next(7): 0..=1 surface, 2 underGround,
        // 3..=6 deeperThanRockLayer.
        w.micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
        let c = ctx(&w, 350.0 * 16.0, true);
        for seed in 0..64 {
            let mut probe = UnifiedRandom::new(seed);
            let roll = probe.next_max(7);
            let mut rng = UnifiedRandom::new(seed);
            let ground_y = find_ground_tile(&w, 210, 350);
            let f = set_spawn_flags_chosen_tile_tail(&c, 210, 350, ground_y, &mut rng);
            assert_eq!(f.under_ground, roll == 2, "seed {seed} roll {roll}");
            assert_eq!(f.surface, roll <= 1, "seed {seed} roll {roll}");
            assert_eq!(
                f.deeper_than_rock_layer,
                roll >= 3,
                "seed {seed} roll {roll}"
            );
            assert_eq!(rng, probe, "seed {seed}: only the Next(7) draw ran");
        }
    }

    /// A03-0028 / `NPC.cs:337-342`, `:301-304`: `TrySpawnAnNPC` returns true
    /// once the gates reach `SpawnAnNPC`, even when the terminal arm emits no
    /// NPC (the noSpiders spider arm, `:1680-1687`).
    #[test]
    fn a03_0028_terminal_no_spawn_arm_still_reports_passed() {
        let mut w = ground_tall();
        w.micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::NO_SPIDER_CAVES);
        for x in 0..w.width {
            let ix = w.index(x, 300);
            w.tiles[ix].wall = 62;
        }
        let mut c = ctx_at(&w, false);
        c.flags.moon_event = true; // rate 20 / max 11 at night (`NPC.cs:771-775`)
        let mut passed_without_spawn = 0usize;
        for seed in 0..2000 {
            let mut rng = UnifiedRandom::new(seed);
            let mut extras = Vec::new();
            let (spawned, passed) = try_spawn_an_npc_extras(&c, &mut rng, &mut extras);
            if passed {
                assert!(
                    spawned.is_none(),
                    "seed {seed}: only the terminal no-spiders spider arm is reachable"
                );
                assert!(
                    extras.is_empty(),
                    "seed {seed}: the no-spiders arm emits no extras"
                );
                passed_without_spawn += 1;
            }
        }
        assert!(
            passed_without_spawn > 0,
            "the terminal no-spawn spider arm must report passed = true"
        );
        // The hard gates still report false (no attempt reached SpawnAnNPC).
        let mut capped = ctx_at(&w, false);
        capped.flags.moon_event = true;
        capped.nearby_active_npcs = 100.0;
        let mut rng = UnifiedRandom::new(0);
        let mut extras = Vec::new();
        let (spawned, passed) = try_spawn_an_npc_extras(&capped, &mut rng, &mut extras);
        assert!(spawned.is_none() && !passed);
    }

    /// A03-0029 / `NPC.cs:1634`: the wall-244 surface gnome arm multiplies the
    /// `NewNPC` 937 by 10; the living-tree (`:3634`) / underground (`:3638`)
    /// gnome arms keep 937.
    #[test]
    fn a03_0029_gnome_time_left_x10_only_for_wall244_arm() {
        // Wall-244 arm: `GetSpawnWallType` sees tile[spawnY].wall == 244.
        let mut w = ground();
        let i1020w = w.index(10, 20);
        w.tiles[i1020w].wall = 244;
        let c = ctx(&w, 20.0 * 16.0, true);
        let mut wall244_gnome = None;
        for seed in 0..64 {
            let mut rng = UnifiedRandom::new(seed);
            if let Some(n) = spawn_npc_at(&c, &mut rng, 10, 20 * 16, false, false, false) {
                if n.kind == NpcKind::Gnome {
                    wall244_gnome = Some(n);
                    break;
                }
            }
        }
        let n = wall244_gnome.expect("the wall-244 arm spawns a Gnome within 64 seeds");
        assert_eq!(
            n.despawn_timer,
            Npc::NEW_NPC_TIME_LEFT * 10,
            "wall-244 gnome: timeLeft *= 10 (NPC.cs:1634)"
        );
        // Underground gnome arm (`CheckToSpawnUndergroundGnomes`): wall 2 at
        // the spawn tile, surface row inside [worldSurface*0.8, *1.1], day.
        let mut w = ground_tall();
        for (x, y) in [(210, 300), (210, 299)] {
            let ixy = w.index(x, y);
            w.tiles[ixy].wall = 2;
        }
        let c = ctx(&w, 300.0 * 16.0, true);
        let mut other_gnome = None;
        for seed in 0..5000 {
            let mut rng = UnifiedRandom::new(seed);
            if let Some(n) = spawn_npc_at(&c, &mut rng, 210, 300 * 16, false, false, false) {
                if n.kind == NpcKind::Gnome {
                    other_gnome = Some(n);
                    break;
                }
            }
        }
        let n = other_gnome.expect("the underground gnome arm spawns a Gnome within 5000 seeds");
        assert_eq!(
            n.despawn_timer,
            Npc::NEW_NPC_TIME_LEFT,
            "only the wall-244 gnome arm multiplies by 10; the other arms keep 937"
        );
    }

    #[test]
    fn spawn_rate_matches_the_c_modifiers() {
        let w = ground_tall();
        // With no NPCs nearby the <20% scaling (NPC.cs:670-673) always applies,
        // so the base 600 rate is ×0.6 = 360.
        // Day surface: 600 × 0.6.
        let r = get_spawn_rate(&ctx_at(&w, true), &mut UnifiedRandom::new(1));
        assert_eq!(r.spawn_rate, 360);
        assert_eq!(r.max_spawns, 5);

        // Night: ×0.6 / ×1.3, then ×0.6 again.
        let r = get_spawn_rate(&ctx_at(&w, false), &mut UnifiedRandom::new(1));
        assert_eq!(r.spawn_rate, 216);
        assert_eq!(r.max_spawns, 6);

        // Below the rock layer: ×0.4 / ×1.9, then both nearby ramps (the
        // x0.6 pass and the deep x0.7 extra pass; tile y 420 px 6720 is past
        // `rock_layer*16 + sHeight` (6320) and past the mid-depth line 315):
        // 600 -> 240 -> 144 -> 100.8 -> 100.
        let mut c = ctx_at(&w, true);
        c.player_pos = (200.0 * TILE_PX, 420.0 * TILE_PX);
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(r.spawn_rate, 100);
        assert_eq!(r.max_spawns, 9);

        // Underworld doubles the cap (tile y 505 > height - 200 = 500).
        let mut c = ctx_at(&w, true);
        c.player_pos = (200.0 * TILE_PX, 505.0 * TILE_PX);
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(r.max_spawns, 10);

        // The surface town-≥3 arm latches `noWorms` (`:905`), sets
        // `spawnFriendly` without a draw (classic `!Main.expertMode`,
        // `:917-919`) and halves the cap ×0.6 (`:921`) — the rate itself is
        // untouched (360, the nearby ramp; NPC.cs:673-690).
        let mut c = ctx_at(&w, true);
        c.town_npcs = 3;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(r.spawn_rate, 360);
        assert!(r.no_worms && r.spawn_friendly, "the town ≥3 latch arm");

        // The nearby scaling stops at ≥80% of the cap (4.0 ≥ 0.8·5): no
        // multiplier applies, the base 600 survives.
        let mut c = ctx_at(&w, true);
        c.nearby_active_npcs = 4.0;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(r.spawn_rate, 600);
    }

    #[test]
    fn s1_e_7a_invis_and_battle_flags_feed_the_spawn_modifiers() {
        // S1-E-7 wave A: the Invisibility (10) / Battle (13) buff arms
        // (`Player.cs:9991`/`:10003`) set `player.invis`/`enemySpawns`, which
        // `NPC.GetSpawnRate` reads (`NPC.cs:703-740`): invis ×1.2 rate / ×0.8
        // cap, battle ×0.5 rate / ×2 cap. Day surface base: 360 / 5.
        let w = ground_tall();
        let mut c = ctx_at(&w, true);
        c.flags.invis = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(r.spawn_rate, (360.0 * 1.2) as i32);
        assert_eq!(r.max_spawns, (5.0 * 0.8) as i32);
        let mut c = ctx_at(&w, true);
        c.flags.enemy_spawns = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(r.spawn_rate, (360.0 * 0.5) as i32);
        assert_eq!(r.max_spawns, (5.0 * 2.0) as i32);
    }

    #[test]
    fn w4_d105_the_sunflower_flag_feeds_the_spawn_modifiers() {
        // W4-d105 doc-sweep: the Sunflower (146) buff's `player.sunflower`
        // flag (`Player.cs:11003`, set by the wave-C slot chain) feeds
        // `NPC.GetSpawnRate` (`NPC.cs:713-717`): rate ×1.2, cap ×0.8 — the
        // same shape as invis, applied AFTER it (`:703` then `:713`).
        // Day surface base: 360 / 5 → 432 / 4.
        let w = ground_tall();
        let mut c = ctx_at(&w, true);
        c.flags.sunflower = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(r.spawn_rate, (360.0 * 1.2) as i32);
        assert_eq!(r.max_spawns, (5.0 * 0.8) as i32);
        // The stacked order: invis first (432/4), then sunflower
        // (432 × 1.2 = 518.4 → 518; 4 × 0.8 = 3.2 → 3).
        let mut c = ctx_at(&w, true);
        c.flags.invis = true;
        c.flags.sunflower = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        assert_eq!(r.spawn_rate, (432.0 * 1.2) as i32);
        assert_eq!(r.max_spawns, (4.0 * 0.8) as i32);
        // `anglerSetSpawnReduction` (`NPC.cs:718-722`) is a real flag:
        // `ArmorSetBonuses.Angler` sets it (`ArmorSetBonuses.cs:151`) and
        // `ResetEffects` clears it (`Player.cs:18830`). The arm is live:
        // rate ×1.3, cap ×0.7.
        let mut c = ctx_at(&w, true);
        c.flags.angler_set = true;
        let r = get_spawn_rate(&c, &mut UnifiedRandom::new(1));
        // `NPC.cs:718-722` casts the FLOAT: `(int)((float)spawnRate * 1.3f)`,
        // i.e. `f32` 360 * 1.3f = 467.99997 → 467 (a `f64` 1.3 would give 468).
        assert_eq!(r.spawn_rate, (360.0f32 * 1.3f32) as i32);
        assert_eq!(r.max_spawns, (5.0f32 * 0.7f32) as i32);
    }

    #[test]
    fn spawns_land_outside_the_safe_area() {
        let w = ground_tall();
        let mut rng = UnifiedRandom::new(0xDEAD_BEEFu32 as i32);
        let mut spawned_near = 0;
        for _ in 0..4000 {
            let mut c = ctx_at(&w, false);
            c.nearby_active_npcs = 0.0;
            let safe_area = get_spawn_area(&c).1;
            if let Some(n) = try_spawn_an_npc(&c, &mut rng) {
                let (cx, cy) = n.center();
                let tx = (cx / TILE_PX).floor() as i32;
                let ty = (cy / TILE_PX).floor() as i32;
                assert!(!safe_area.contains(tx, ty), "spawned inside safe area");
                spawned_near += 1;
            }
        }
        assert!(spawned_near > 0, "no spawns in 64 night attempts");
    }

    #[test]
    fn night_spawns_zombies_and_eyes_day_spawns_slimes() {
        let w = ground_tall();
        let mut rng = UnifiedRandom::new(42);
        let mut saw_zombie = false;
        let mut saw_eye = false;
        for _ in 0..4000 {
            let c = ctx_at(&w, false);
            if let Some(n) = try_spawn_an_npc(&c, &mut rng) {
                match n.kind {
                    NpcKind::Zombie => saw_zombie = true,
                    NpcKind::DemonEye => saw_eye = true,
                    _ => {}
                }
            }
        }
        assert!(saw_zombie && saw_eye, "night selection missed a kind");

        let mut saw_slime = false;
        for _ in 0..4000 {
            let c = ctx_at(&w, true);
            if let Some(n) = try_spawn_an_npc(&c, &mut rng) {
                if n.kind == NpcKind::Slime {
                    saw_slime = true;
                }
            }
        }
        assert!(saw_slime, "day selection never produced a slime");
    }

    /// I5-7 - `SpawnAnNPC`'s terminal `SpawnNPC` -> `NewNPC`
    /// (`NPC.cs:1284`, `:5253`, `:81751`): every natural spawn leaves the
    /// `(int)(activeTime * 1.25)` = 937 window, so `CheckActive`'s inactivity
    /// window runs. The old `Npc::new` `-1` default let wild NPCs live
    /// forever.
    #[test]
    fn i5_7_the_natural_spawner_stamps_the_new_npc_window() {
        let w = ground_tall();
        let mut rng = UnifiedRandom::new(42);
        let mut spawned = 0;
        for _ in 0..4000 {
            let c = ctx_at(&w, false);
            if let Some(n) = try_spawn_an_npc(&c, &mut rng) {
                assert_eq!(
                    n.despawn_timer,
                    Npc::NEW_NPC_TIME_LEFT,
                    "{:?} leaves the NewNPC window",
                    n.kind
                );
                spawned += 1;
            }
        }
        assert!(spawned > 0, "no spawn in 4000 night attempts");
    }

    /// I7-6 - `NPC.CheckNotSpawningOnScreen` (`NPC.cs:5451`) spends
    /// `safeRangeX`/`safeRangeY` (62/39) RAW as pixel paddings. The port
    /// multiplied them by 16, inflating the screen rect from 2044x1278 to
    /// 3904x2448 px.
    #[test]
    fn i7_6_safe_range_is_a_pixel_pad_not_tiles() {
        let (cx, cy) = (1000.0f32, 1000.0f32);
        // 1000 px right of centre: inside `sWidth/2 + 62` (1022) -> on screen.
        assert!(!not_on_player_screen((cx, cy), 125, 62));
        // 1096 px right of centre: outside 1022, inside the buggy 1952.
        assert!(
            not_on_player_screen((cx, cy), 131, 62),
            "the safe range is a raw 62-px pad, not 62 tiles"
        );
    }

    #[test]
    fn nearby_cap_blocks_spawns() {
        let w = ground_tall();
        let mut rng = UnifiedRandom::new(7);
        let mut c = ctx_at(&w, false);
        c.nearby_active_npcs = 100.0; // far above every max-spawns cap
        for _ in 0..2000 {
            assert!(try_spawn_an_npc(&c, &mut rng).is_none());
        }
    }

    /// W4-g84: the `SpawnOnPlayer` generic ground scan
    /// (`NPC.cs:81451-81612`) — the bulb's Plantera summon rides it. On the
    /// open `ground_tall` floor the scan finds a ground tile inside the
    /// spawn area, deterministically per seed; the chosen cell is solid
    /// with the 2×3 clear rect above it (the non-final attempts' gates).
    #[test]
    fn w4_g84_spawn_on_player_tile_finds_open_ground() {
        let w = ground_tall();
        let mut c = ctx_at(&w, true);
        c.nearby_active_npcs = 0.0;
        let (spawn_area, _) = get_spawn_area(&c);
        for seed in 1..40u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let (x, y) = spawn_on_player_tile(&c, &mut rng, 262)
                .unwrap_or_else(|| panic!("seed {seed} found no ground"));
            assert!(
                x >= spawn_area.left && x < spawn_area.right,
                "the column inside the spawn area"
            );
            assert!(
                y >= spawn_area.top && y <= spawn_area.bottom,
                "the ground row inside the area"
            );
            assert!(
                w.tile(x, y)
                    .is_some_and(|t| t.active() && !t.inactive() && tr_core::tiledata::TILE_SOLID.has(t.kind)),
                "the chosen cell is solid ground"
            );
            // Determinism: the same seed replays the same tile.
            let mut rng2 = UnifiedRandom::new(seed as i32);
            assert_eq!(spawn_on_player_tile(&c, &mut rng2, 262), Some((x, y)));
        }
    }

    /// `NPC.cs:81557-81561` / `:81572` — on a Skyblock low-tile world the
    /// second half of the `SpawnOnPlayer` scan accepts an open AIR tile for
    /// the listed boss types (`NPCID.Sets.SpawnOnPlayerCanSpawnInMidairOnSkyblock`,
    /// `NPCID.cs:4438`: 4/266/222/125/126/127/262/551). On an empty world
    /// only the low-tile arm can find a cell, and only for a listed type.
    #[test]
    fn spawn_on_player_low_tiles_allows_the_midair_boss_arm() {
        let mut w = World::new("t".into(), 400, 700);
        w.world_surface = 300.0;
        w.rock_layer = 310.0;
        w.compute_column_surface();
        w.compute_chunks();
        let c = ctx_at(&w, true);
        let mut rng_off = UnifiedRandom::new(3);
        assert_eq!(
            spawn_on_player_tile(&c, &mut rng_off, 262),
            None,
            "no midair arm without low tiles"
        );
        let mut wl = w.clone();
        wl.skyblock_low_tiles = true;
        let cl = ctx_at(&wl, true);
        let mut rng_on = UnifiedRandom::new(3);
        let tile = spawn_on_player_tile(&cl, &mut rng_on, 262);
        assert!(tile.is_some(), "262 is in the midair table on low tiles");
        // Type 82 (Wraith) is not in the table, so the empty world still
        // finds nothing.
        let mut rng_82 = UnifiedRandom::new(3);
        assert_eq!(spawn_on_player_tile(&cl, &mut rng_82, 82), None);
    }

    /// I7-7 — `SpawnOnPlayer`'s budget arm (`NPC.cs:81545-81551`): the
    /// wraith (82) and Ghost (316) scans narrow to 200×30; every other kind
    /// keeps 500×50.
    #[test]
    fn i7_7_spawn_on_player_scan_budget_matches_the_csharp_arm() {
        assert_eq!(spawn_on_player_attempts(82), (200, 30));
        assert_eq!(spawn_on_player_attempts(316), (200, 30));
        assert_eq!(spawn_on_player_attempts(262), (500, 50));
        assert_eq!(spawn_on_player_attempts(50), (500, 50));

        // The budget is observable in the stream: on a world with no valid
        // ground both scans fail, but 200×30 spends fewer draws, so the
        // next draw differs from the 500×50 arm's.
        let mut w = World::new("t".into(), 400, 700);
        w.world_surface = 300.0;
        w.rock_layer = 310.0;
        w.compute_column_surface();
        w.compute_chunks();
        let c = ctx_at(&w, true);
        let mut rng82 = UnifiedRandom::new(99);
        let mut rng262 = UnifiedRandom::new(99);
        assert_eq!(spawn_on_player_tile(&c, &mut rng82, 82), None);
        assert_eq!(spawn_on_player_tile(&c, &mut rng262, 262), None);
        assert_ne!(
            rng82.next(),
            rng262.next(),
            "the 200x30 wraith arm must consume a different number of pairs"
        );
    }

    /// I7-13 — the C# holds `flag`/`num10`/`num11` ACROSS the `m` loop
    /// (`NPC.cs:81542-81544`, `:81596-81605`): an on-screen candidate found
    /// in an early attempt is not discarded, and the final `flag2` attempt
    /// accepts it even when that attempt's own scan finds nothing. The
    /// world below has ground ONLY in the 3-column ring that is outside the
    /// safe area but still on screen (x 136/137/263 at y 300), so every
    /// non-final find is rejected on-screen yet must survive.
    #[test]
    fn i7_13_the_stale_candidate_survives_into_the_final_attempt() {
        let mut w = World::new("t".into(), 400, 700);
        for x in [136, 137, 263] {
            let i = w.index(x, 300);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.spawn_x = 200;
        w.spawn_y = 296;
        w.compute_column_surface();
        w.compute_chunks();
        let c = ctx_at(&w, true);
        for seed in 1..40u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let got = spawn_on_player_tile(&c, &mut rng, 262);
            let (x, y) = got.unwrap_or_else(|| {
                panic!("seed {seed}: the final attempt must accept the held on-screen candidate")
            });
            assert!(matches!(x, 136 | 137 | 263) && y == 300, "seed {seed}: {x},{y}");
        }
    }

    /// W4-g84 + l8-assets LOC-3: `stamp_boss_spawn` — the `NewNPC` 937 window
    /// × the `SpawnBoss` ×20 (`NPC.cs:81751`/`:81665`) and the
    /// `Announcement.HasAwoken` broadcast in `ChatColors.BossOrEvent`
    /// (`:81679-81682`), with the C# 125 → `misc[48]` and silent list.
    #[test]
    fn w4_g84_stamp_boss_spawn_window_and_broadcast() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut n = Npc::new(NpcKind::Plantera, 0.0, 0.0, 1, 0.0);
        let mut chat = crate::chat::ChatMonitor::default();
        stamp_boss_spawn(&mut n, &mut chat, NpcKind::Plantera.net_id());
        assert_eq!(n.despawn_timer, 18740);
        assert_eq!(chat.messages.len(), 1);
        let want = crate::lang::text_args(
            "Announcement.HasAwoken",
            &[crate::lang::npc_name(NpcKind::Plantera.net_id())],
        );
        assert_eq!(chat.messages[0].text, want);
        assert_eq!(chat.messages[0].color, crate::chat::COLOR_BOSS_OR_EVENT);
        // The `NewNPC` type-50 arm announces King Slime once, even though
        // the `SpawnBoss` switch below lists 50 as silent (`:81684`).
        let mut king = Npc::new(NpcKind::KingSlime, 0.0, 0.0, 1, 0.0);
        let mut king_chat = crate::chat::ChatMonitor::default();
        stamp_boss_spawn(&mut king, &mut king_chat, NpcKind::KingSlime.net_id());
        assert_eq!(king_chat.messages.len(), 1, "one NewNPC type-50 line");
        assert_eq!(
            king_chat.messages[0].color,
            crate::chat::COLOR_BOSS_OR_EVENT
        );
    }

    /// l8-assets LOC-3 — the `SpawnBoss` switch is the C# one: Retinazer 125
    /// is `Lang.misc[48]`, the seven silent types broadcast nothing, and the
    /// rest use `Announcement.HasAwoken` in `ChatColors.BossOrEvent`
    /// (`NPC.cs:81676-81692`). King Slime is type 50, so THIS switch is
    /// silent; its line comes from the `NewNPC` type-50 arm (`:81766-81769`).
    #[test]
    fn loc_3_the_has_awoken_switch_matches_the_csharp() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        for npc_type in [50, 82, 126, 316, 398, 551, 662] {
            assert!(
                boss_awoken_text(npc_type).is_none(),
                "type {npc_type} must stay silent"
            );
        }
        let (text, color) = boss_awoken_text(125).expect("Retinazer 125 uses misc[48]");
        assert_eq!(text, crate::lang::misc(48));
        assert_eq!(color, crate::chat::COLOR_BOSS_OR_EVENT);
        let (text, color) = boss_awoken_text(262).expect("Plantera announces");
        assert_eq!(
            text,
            crate::lang::text_args("Announcement.HasAwoken", &[crate::lang::npc_name(262)])
        );
        assert_eq!(color, crate::chat::COLOR_BOSS_OR_EVENT);
    }

    #[test]
    fn spawn_space_requires_clear_tiles() {
        let mut w = ground_tall();
        // Wall in the spawn rect (2 wide, 3 tall above the ground tile):
        // rows 297..=299.
        for dy in 1..=3 {
            let i = w.index(200, 300 - dy);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        assert!(!has_tile_spawn_space(&w, 200, 300));
        assert!(has_tile_spawn_space(&w, 205, 300));
    }
    #[test]
    fn the_latch_consumes_one_call_and_clears() {
        let w = ground();
        let mut rng = UnifiedRandom::new(0xDEAD_BEEFu32 as i32);
        // A latched call is fully suppressed — no rate roll, no spawn — and
        // reports that it was consumed (`NPC.cs:80171-80174`).
        let (spawned, suppressed) =
            spawn_npc_call(Some(ctx(&w, 20.0 * TILE_PX, true)), &mut rng, true);
        assert!(suppressed);
        assert!(spawned.is_none());
        // The next call runs the normal pipeline (the default rate 600 makes
        // a spawn vanishingly unlikely here, but the latch must be clear).
        let (spawned, suppressed) =
            spawn_npc_call(Some(ctx(&w, 20.0 * TILE_PX, true)), &mut rng, false);
        assert!(!suppressed);
        assert!(spawned.is_none());
    }

    #[test]
    fn a_missing_eligible_player_is_not_a_latched_call() {
        let w = ground();
        let mut rng = UnifiedRandom::new(7);
        // `ctx = None` (no living player) skips the pipeline without
        // consuming the latch — `CanSpawnEnemiesNear`, `NPC.cs:349-351`.
        let (spawned, suppressed) = spawn_npc_call(None, &mut rng, false);
        assert!(spawned.is_none());
        assert!(!suppressed);
    }

    #[test]
    fn the_named_stream_is_deterministic_per_seed() {
        // `Main.SwapRandom("SpawnNPC")` (`Main.cs:18167`): the same stream
        // state must produce the same spawn/no-spawn decisions, tick for
        // tick. A moon-event night (spawnRate 20) with a clear area makes the
        // rolls actually land, so the sequences carry spawns.
        let w = ground_tall();
        let run = |seed: u64| {
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut decisions = Vec::new();
            let mut state = seed;
            for _ in 0..900 {
                let ctx = SpawnContext {
                    moon_npc_counts: &[],
                    world: &w,
                    player_center: (200.0 * TILE_PX, 295.0 * TILE_PX),
                    player_pos: (200.0 * TILE_PX, 295.0 * TILE_PX),
                    nearby_active_npcs: 0.0,
                    town_npcs: 0,
                    active_players: 1,
                    screen_players: &[],
                    day_time: false,
                    player_life_max: 100,
                    luck: 0.0,
                    flags: SpawnFlags {
                        moon_event: true,
                        ..SpawnFlags::default()
                    },
                    bound_goblin_ok: false,
                    bound_wizard_ok: false,
                    bound_mech_ok: false,
                    invaders: false,
                    downed_golem: false,
                    downed_martians: false,
                    invasion_type: 0,
                    invasion_summoner_alive: false,
                    invasion_captain_alive: false,
                    invasion_walker_alive: false,
                    invasion_saucer_alive: false,
                    invasion_progress_30: false,
                    invasion_size: 0, invasion_size_start: 0,
                    any_danger: false,
                    probe_exists: false,
            wyvern_exists: false,
                    sky_behind_player: false,
                    moon_boss_cap_count: 0.0,
                    downed_boss1: false,
                    sandstorm_happening: false,
                    area_inputs: SpawnAreaInputs::default(),
                    chum_rects: &[],
                    spike_ball_rects: &[],
                };
                let (spawned, _) = spawn_npc_call(Some(ctx), &mut rng, false);
                decisions.push(spawned.map(|n| (n.kind as u8, n.x.to_bits())));
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                rng = UnifiedRandom::new(state as i32);
            }
            decisions
        };
        let a = run(0x1234_5678_9ABC_DEF0);
        let b = run(0x1234_5678_9ABC_DEF0);
        assert_eq!(a, b, "same seed → identical decision sequences");
        assert!(
            a.iter().any(|d| d.is_some()),
            "the moon-event pacing must land spawns in 900 ticks"
        );
        // And the seed changes the sequence (the stream is not constant).
        assert_ne!(a, run(0x0FED_CBA9_8765_4321));
    }
    /// Carves an air pocket (x 200..220) whose floor tile sits at
    /// `floor_y` — `spawn_caster` plants the feet on it, so the pocket
    /// must clear the 2.5-tile body above.
    fn carve_pocket(w: &mut World, floor_y: i32) {
        for x in 200..220 {
            for y in (floor_y - 6)..floor_y {
                let i = w.index(x, y);
                w.tiles[i] = Tile::default();
            }
        }
        w.compute_column_surface();
    }

    #[test]
    fn the_depth_bands_split_tim_and_fire_imp() {
        // The depth gates (`NPC.cs:4869`'s underworld branch vs `:5014`'s
        // cavern roll): the underworld depth never rolls Tim; the
        // deep-cavern depth (below the (rock+height)/2 gate, above the
        // underworld line) never rolls the imp; each rolls its own caster.
        // ground_tall's bands touch (both at 510), so a taller world
        // separates them: rock 320, height 900 → the Tim gate 610, the
        // underworld line 710.
        let mut w = World::new("t".into(), 400, 900);
        for x in 0..400 {
            for y in 300..900 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.spawn_x = 200;
        w.spawn_y = 296;
        // The underworld pocket: the floor at 720 (past the 710 line =
        // height 900 - 190).
        carve_pocket(&mut w, 720);
        let c_hell = ctx(&w, 720.0 * 16.0, false);
        let mut tims = 0;
        let mut imps = 0;
        for seed in 1..3000u64 {
            match outcome_at(&c_hell, seed, 720 * 16) {
                Some((NpcKind::Tim, _)) => tims += 1,
                Some((NpcKind::FireImp, _)) => imps += 1,
                _ => {}
            }
        }
        assert_eq!(tims, 0, "the underworld depth never rolls Tim");
        assert!(imps > 0, "the underworld pocket never rolled the Fire Imp");
        // The deep-cavern pocket: the floor at 640 (past the 610 gate,
        // above the 710 underworld line). Tim now rides the `NPC.cs:5012`
        // outer `Next(2)` gate plus the `:5014`/`:5019` inner misses, so
        // the sweep is widened to observe the rare hit.
        carve_pocket(&mut w, 640);
        let c_deep = ctx(&w, 640.0 * 16.0, false);
        let mut tims = 0;
        let mut imps = 0;
        for seed in 1..20000u64 {
            match outcome_at(&c_deep, seed, 640 * 16) {
                Some((NpcKind::Tim, _)) => tims += 1,
                Some((NpcKind::FireImp, _)) => imps += 1,
                _ => {}
            }
        }
        assert!(tims > 0, "the deep-cavern sweep never rolled Tim");
        assert_eq!(imps, 0, "the deep-cavern depth never rolls the Fire Imp");
    }

    #[test]
    fn the_water_ladder_rolls_the_fish() {
        // The water ladder (`NPC.cs:1795-2082`): a plain inland pool rolls
        // the Goldfish through the critter arm (`Next(4)`, x inside the
        // land window); the mud floor rolls the Piranha directly
        // (`tileType == 60`); the ocean sand rolls the Shark
        // (`Next(SharkSpawnChance) == 0`).
        let mut w = World::new("t".into(), 400, 700);
        for x in 0..400 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        // The water-critter gate (`NPC.cs:1996`) needs an inland column
        // (`x > 250`, impossible in this narrow world) OR
        // `spawnTileY > worldSurface + 50`; set the surface so the y=340
        // pool satisfies the second term and the Goldfish arm is reachable.
        w.world_surface = 280.0;
        w.rock_layer = 320.0;
        w.spawn_x = 200;
        w.spawn_y = 296;
        w.compute_column_surface();
        // The inland pool: the water rows 330..339 over the floor 340, the
        // columns 205..215 (the fish bodies span two tiles).
        for cx in 205..216 {
            for y in 330..340 {
                let i = w.index(cx, y);
                w.tiles[i] = Tile::default();
                w.tiles[i].liquid = 255;
            }
        }
        let c = ctx(&w, 330.0 * 16.0, false);
        let mut goldfish = 0;
        for seed in 1..3000u64 {
            if matches!(outcome_at(&c, seed, 340 * 16), Some((NpcKind::Goldfish, _))) {
                goldfish += 1;
            }
        }
        assert!(goldfish > 0, "the pool sweep never rolled the Goldfish");
        // The mud pool: the same shape with a mud floor (tile 60).
        let mut w2 = w.clone();
        for cx in 205..216 {
            let i = w2.index(cx, 340);
            w2.tiles[i].kind = 60;
        }
        let c2 = ctx(&w2, 330.0 * 16.0, false);
        let mut piranhas = 0;
        for seed in 1..3000u64 {
            if matches!(outcome_at(&c2, seed, 340 * 16), Some((NpcKind::Piranha, _))) {
                piranhas += 1;
            }
        }
        assert_eq!(piranhas, 3000 - 1, "the mud floor always rolls the Piranha");
        // The ocean: the sand floor (53) at the x-edge columns — the
        // isOcean gate needs the spawn ABOVE the rock layer (`:isOcean`'s
        // `spawnTileY < Main.rockLayer`), so the pool rides the surface
        // (the water rows 296..299 over the sand floor 300, above
        // world_surface 310 — the water ladder precedes the surface block).
        let mut w3 = w.clone();
        for cx in 5..16 {
            for y in 296..300 {
                let i = w3.index(cx, y);
                w3.tiles[i] = Tile::default();
                w3.tiles[i].liquid = 255;
            }
        }
        for cx in 5..16 {
            let i = w3.index(cx, 300);
            w3.tiles[i].kind = 53;
        }
        let mut c3 = ctx(&w3, 297.0 * 16.0, false);
        // The ocean arm's `xRange` gate (`NPC.cs:1829`) needs the spawn
        // column OUTSIDE the player's safe X band: the live scan never picks
        // an in-band tile (`safeArea.Contains` refuses it), so put the player
        // on the far side to keep the fixture an admissible ocean column.
        c3.player_center = (300.0 * 16.0, 297.0 * 16.0);
        c3.player_pos = (300.0 * 16.0, 297.0 * 16.0);
        let mut sharks = 0;
        let mut others = 0;
        for seed in 1..3000u64 {
            // The ocean column 10 — `outcome_at`'s x is the land 210.
            let mut rng = UnifiedRandom::new(seed as i32);
            match spawn_npc_at(&c3, &mut rng, 10, 300 * 16, false, false, false).map(|n| n.kind) {
                Some(NpcKind::Shark) => sharks += 1,
                _ => others += 1,
            }
        }
        assert!(sharks > 0, "the ocean sweep never rolled the Shark");
        assert!(sharks < 3000, "the ocean roll is gated");
    }

    #[test]
    fn the_cavern_rolls_worm_heads() {
        // The worm arms: the outer Devourer `ZoneCorrupt && Next(65) == 0`
        // (`NPC.cs:3711-3721`, ahead of the depth ladders), and the
        // deep-cavern Giant Worm `!noWorms && Next(100) == 0 && !ZoneHallow`
        // (`:4963-4976`) — the sweeps produce the heads, the non-evil dirt
        // never rolls the Devourer.
        let mut w = ground_tall();
        // The evil cavern pocket: the corruption zone + a carved air pocket
        // so the head lands.
        let mut c = ctx(&w, 350.0 * 16.0, false);
        c.flags.zone_evil = true;
        c.flags.zone_corrupt = true;
        let mut devourers = 0;
        for seed in 1..6000u64 {
            if matches!(
                outcome_at(&c, seed, 350 * 16),
                Some((NpcKind::DevourerHead, _))
            ) {
                devourers += 1;
            }
        }
        assert!(
            devourers > 0,
            "the corruption sweep never rolled the Devourer"
        );
        // The plain dirt never rolls the Devourer (the zone gate).
        let c_plain = ctx(&w, 350.0 * 16.0, false);
        let mut devourers = 0;
        for seed in 1..6000u64 {
            if matches!(
                outcome_at(&c_plain, seed, 350 * 16),
                Some((NpcKind::DevourerHead, _))
            ) {
                devourers += 1;
            }
        }
        assert_eq!(devourers, 0, "the plain cavern never rolls the Devourer");
        // The Giant Worm: the same depth without the corruption.
        let mut worms = 0;
        for seed in 1..6000u64 {
            if matches!(
                outcome_at(&c_plain, seed, 350 * 16),
                Some((NpcKind::GiantWormHead, _))
            ) {
                worms += 1;
            }
        }
        assert!(worms > 0, "the cavern sweep never rolled the Giant Worm");
    }

    /// `NPC.cs:3711-3721` / `:1288-1292` / `:5585-5600` — the moved
    /// Devourer arm: remix above-surface corrupt draws Next(25) instead of
    /// Next(65); `CanSpawnDevourer` closes an infected team-based world
    /// before downedBoss2 outright, and otherwise keeps the >8% spawn band
    /// open.
    #[test]
    fn deep_devourer_remix_width_and_can_spawn_devourer() {
        let mut w = ground_tall(); // world_surface 310, height 700, width 400
        w.seeds.insert(tr_core::seeds::SeedFlags::REMIX);
        w.micro_seeds = tr_core::seeds::MicroSeedFlags::from_sum(
            tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS,
        );
        w.downed_eow = false;
        // A seed whose Next(25) hits but Next(65) misses: only the remix
        // width can produce the Devourer.
        let seed = (1..5000u64)
            .find(|s| {
                let mut r = UnifiedRandom::new(*s as i32);
                r.next_max(25) == 0 && UnifiedRandom::new(*s as i32).next_max(65) != 0
            })
            .expect("a 1/25-only seed");
        {
            let mut c = ctx(&w, 25.0 * 16.0, false);
            c.flags.zone_evil = true;
            c.flags.zone_corrupt = true;
            assert!((c.player_center.1 as f64) / 16.0 < w.world_surface);
            let hit = try_spawn_devourer(
                &c,
                &mut UnifiedRandom::new(seed as i32),
                210,
                25 * 16,
                false,
            );
            assert!(
                matches!(hit.map(|n| n.kind), Some(NpcKind::DevourerHead)),
                "remix above surface uses Next(25)"
            );
        }
        let mut w_classic = w.clone();
        w_classic.seeds = tr_core::seeds::SeedFlags::none();
        {
            let mut c = ctx(&w_classic, 25.0 * 16.0, false);
            c.flags.zone_evil = true;
            c.flags.zone_corrupt = true;
            assert!(
                try_spawn_devourer(
                    &c,
                    &mut UnifiedRandom::new(seed as i32),
                    210,
                    25 * 16,
                    false
                )
                .is_none(),
                "classic width 65 misses on the same seed"
            );
        }
        // CanSpawnDevourer: infected + teamBasedSpawns + !downedBoss2 →
        // closed everywhere (`:5591-5594`), even beyond the 8% band.
        {
            let mut c = ctx(&w, 25.0 * 16.0, false);
            c.flags.zone_evil = true;
            c.flags.zone_corrupt = true;
            c.flags.infected_seed = true;
            assert!(
                try_spawn_devourer(
                    &c,
                    &mut UnifiedRandom::new(seed as i32),
                    210,
                    25 * 16,
                    false
                )
                .is_none(),
                "inside the 8% spawn band the infected team-based arm is closed"
            );
            assert!(
                try_spawn_devourer(
                    &c,
                    &mut UnifiedRandom::new(seed as i32),
                    150,
                    25 * 16,
                    false
                )
                .is_none(),
                "teamBasedSpawns + !downedBoss2 closes every distance"
            );
        }
        // downedBoss2 skips the team-based veto: the 8% band still closes
        // x=210 (|10| <= 32), while x=150 (|50| > 32) opens.
        w.downed_eow = true;
        let mut c = ctx(&w, 25.0 * 16.0, false);
        c.flags.zone_evil = true;
        c.flags.zone_corrupt = true;
        c.flags.infected_seed = true;
        assert!(
            try_spawn_devourer(
                &c,
                &mut UnifiedRandom::new(seed as i32),
                210,
                25 * 16,
                false
            )
            .is_none(),
            "inside the 8% spawn band stays closed after downedBoss2"
        );
        assert!(
            try_spawn_devourer(
                &c,
                &mut UnifiedRandom::new(seed as i32),
                150,
                25 * 16,
                false
            )
            .is_some(),
            "beyond 8% of the map the infected arm opens"
        );
        // `NPC.cs:3711` tests `ZoneCorrupt` directly (not the zone_evil fold):
        // with BOTH corrupt and crimson set the arm still enters and consumes
        // `Next(maxValue)`; crimson alone refuses without a draw.
        let mut both = ctx(&w, 25.0 * 16.0, false);
        both.flags.zone_evil = true;
        both.flags.zone_crimson = true;
        both.flags.zone_corrupt = true;
        assert!(
            matches!(
                try_spawn_devourer(
                    &both,
                    &mut UnifiedRandom::new(seed as i32),
                    210,
                    25 * 16,
                    false
                )
                .map(|n| n.kind),
                Some(NpcKind::DevourerHead)
            ),
            "ZoneCorrupt && ZoneCrimson still enters the Devourer arm"
        );
        let mut crimson_only = ctx(&w, 25.0 * 16.0, false);
        crimson_only.flags.zone_evil = true;
        crimson_only.flags.zone_crimson = true;
        let mut rng = UnifiedRandom::new(seed as i32);
        let before = rng.peek();
        assert!(try_spawn_devourer(&crimson_only, &mut rng, 210, 25 * 16, false).is_none());
        assert_eq!(rng.peek(), before, "crimson-only refuses without drawing");
    }

    // ---- the Martian Probe's spawn arms (M4-EVENT-4b) ----

    /// The post-Golem probe gates: hardmode + `downedGolemBoss`, the
    /// martians' short-circuit rolls, the uniqueness gate, the 33% edge
    /// band, and `AnyDanger`'s refusal (`NPC.cs:1385-1402`/`:4194-4198`).
    fn probe_ctx(world: &World) -> SpawnContext<'_> {
        SpawnContext {
            moon_npc_counts: &[],
            world,
            player_center: (world.width as f32 * TILE_PX / 2.0, 120.0 * TILE_PX),
            player_pos: (world.width as f32 * TILE_PX / 2.0, 120.0 * TILE_PX),
            nearby_active_npcs: 100.0,
            town_npcs: 0,
            active_players: 1,
            screen_players: &[],
            day_time: true,
            player_life_max: 100,
            luck: 0.0,
            flags: SpawnFlags {
                hard_mode: true,
                ..SpawnFlags::default()
            },
            bound_goblin_ok: false,
            bound_wizard_ok: false,
            bound_mech_ok: false,
            invaders: false,
            downed_golem: true,
            downed_martians: false,
            invasion_type: 0,
            invasion_summoner_alive: false,
            invasion_captain_alive: false,
            invasion_walker_alive: false,
            invasion_saucer_alive: false,
            invasion_progress_30: false,
            invasion_size: 0, invasion_size_start: 0,
            any_danger: false,
            probe_exists: false,
            wyvern_exists: false,
            sky_behind_player: true,
            moon_boss_cap_count: 0.0,
            downed_boss1: false,
            sandstorm_happening: false,
            area_inputs: SpawnAreaInputs::default(),
            chum_rects: &[],
            spike_ball_rects: &[],
        }
    }

    #[test]
    fn the_sky_probe_arm_spawns_the_probe() {
        let w = ground();
        let c = probe_ctx(&w);
        // The skyMob candidate: tile (2, 5) — under the 0.35 worldSurface
        // band, inside the edge band, air. The Harpy default now spawns on
        // every miss (c1160 F2), so sweep for the probe kind itself.
        let mut found = None;
        for seed in 0..400u64 {
            if let Some(n) = spawn_npc_at(
                &c,
                &mut UnifiedRandom::new(seed as i32),
                2,
                5 * 16,
                true,
                false,
                false,
            ) {
                if n.kind == NpcKind::MartianProbe {
                    found = Some(n);
                    break;
                }
            }
        }
        let n = found.expect("the probe roll lands within 400 seeds");
        assert_eq!(n.kind, NpcKind::MartianProbe);
        // `NewNPC` assigns `Bottom = (X, Y)` (`NPC.cs:81749`), so the 42x72
        // probe's top-left is `(x*16 + 8 - 21, y*16 - 72)` (c1160 F1).
        assert_eq!((n.x, n.y), (2.0 * TILE_PX + 8.0 - 21.0, 5.0 * 16.0 - 72.0));
        assert_eq!(n.facing, 0, "TargetClosest resolves on the first tick");
    }

    // ---- W4-g44 islands final 4/5: the skyMob dispatch's tail arms ----
    // (`NPC.cs:1407-1422` — the Wyvern gates, the town-slime draw, the
    // Harpy terminal default; the height-band latch itself is pinned by
    // `try_spawn_an_npc`'s 0.35/0.45 arms, `:980-987`).

    /// The Wyvern arm's short-circuit gates (`:1407`): `!AnyNPCs(87)` and
    /// `!noWorms` skip the `Next(10)` draw entirely — the stream tail
    /// after a refused arm is the town-slime `Next(25)` alone, not
    /// `Next(10)` + `Next(25)`.
    #[test]
    fn the_wyvern_gates_short_circuit_the_draw() {
        let w = ground();
        let mut c = probe_ctx(&w);
        c.probe_exists = true; // close the probe arm — isolate the tail
        c.flags.hard_mode = true;
        // The reference: hardmode, no wyvern, no worms-block → the C#
        // draws Next(10) then (on a miss) Next(25). Replay the stream.
        for seed in 1..80u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut reference = UnifiedRandom::new(seed as i32);
            // zombie_style Next(7) + the probe short-circuit draws ride
            // both streams identically (probe_exists closes the arm but
            // the rolls still draw — `:1399`'s condition order).
            let n = spawn_npc_at(&c, &mut rng, 2, 5 * 16, true, false, false);
            // Replay: the `SetSpawnFlagsForChosenTile` head (`NPC.cs:335`:
            // marble/granite scan `:1076-1141`, then the spider band
            // `:1148-1176` — its depth gate is closed in the sky), then the
            // zombie 7, the two duplicated probe pairs (c1153 F2:
            // `NPC.cs:1399-1406`, both pairs draw regardless of the hit),
            // then the Wyvern Next(10) pair (`:1407-1413`), then the
            // town-slime Next(25) on a double Wyvern miss.
            replay_chosen_tile_head(&c, 2, 5, &mut reference);
            reference.next_max(7);
            let _p1 = if reference.next_max(8) == 0 {
                true
            } else {
                reference.next_max(30) == 0
            };
            let _p2 = if reference.next_max(8) == 0 {
                true
            } else {
                reference.next_max(30) == 0
            };
            let wyvern_hit = reference.next_max(10) == 0;
            let mut town_hit = false;
            if !wyvern_hit {
                // The duplicated Wyvern arm re-rolls and only returns when
                // the draw hits AND `ZoneWaterCandle` holds (c1153 B1,
                // `NPC.cs:1411-1413`); with the candle off the ladder still
                // reaches the town-slime draw.
                let _wyvern_hit2 = reference.next_max(10) == 0;
                town_hit = reference.next_max(25) == 0;
            }
            assert_eq!(rng, reference, "seed {seed}: the open-gate stream tail");
            // Mapped 1:1 to the C# arms (`NPC.cs:1409-1423`): a Wyvern hit
            // spawns 87, a town-slime hit spawns 686 (the candle is off in
            // this rig so the duplicated Wyvern arm never returns), and
            // every miss lands on the Harpy terminal default.
            let expected = if wyvern_hit {
                NpcKind::WyvernHead
            } else if town_hit {
                NpcKind::BoundTownSlimePurple
            } else {
                NpcKind::Harpy
            };
            assert_eq!(n.map(|x| x.kind), Some(expected), "seed {seed}");
        }
        // A live wyvern (or the noWorms block) SKIPS the Next(10): the
        // tail is Next(25) directly after the probe rolls.
        for block in ["wyvern", "worms"] {
            let mut c2 = probe_ctx(&w);
            c2.probe_exists = true;
            c2.flags.hard_mode = true;
            let no_worms = block == "worms";
            if !no_worms {
                c2.wyvern_exists = true;
            }
            for seed in 1..80u64 {
                let mut rng = UnifiedRandom::new(seed as i32);
                let mut reference = UnifiedRandom::new(seed as i32);
                let _ = spawn_npc_at(&c2, &mut rng, 2, 5 * 16, true, no_worms, false);
                replay_chosen_tile_head(&c2, 2, 5, &mut reference);
                reference.next_max(7);
                // Both duplicated probe pairs draw before the roster gate.
                let _p1 = if reference.next_max(8) == 0 {
                    true
                } else {
                    reference.next_max(30) == 0
                };
                let _p2 = if reference.next_max(8) == 0 {
                    true
                } else {
                    reference.next_max(30) == 0
                };
                reference.next_max(25); // the town-slime draw, no Next(10)
                assert_eq!(rng, reference, "{block} seed {seed}: the skipped draw");
            }
        }
    }

    /// The Harpy default is TERMINAL (`:1419-1422`): a skyMob candidate
    /// that misses every dispatch arm spawns nothing — it NEVER falls
    /// through to the surface/underground ladders (the C#'s else-if
    /// chain; the old port dropped a forest slime into the sky here).
    #[test]
    fn the_sky_default_never_falls_through_to_the_ground_ladders() {
        let w = ground();
        let mut c = probe_ctx(&w);
        c.probe_exists = true;
        c.flags.hard_mode = false; // the Wyvern arm closed — every miss reaches the default
        for seed in 0..400u64 {
            let n = spawn_npc_at(
                &c,
                &mut UnifiedRandom::new(seed as i32),
                2,
                5 * 16,
                true,
                false,
                false,
            );
            // The Harpy default is the terminal sky arm (`NPC.cs:1419-1422`,
            // c1160 F2); the only other outcome is the town-slime (686) — a
            // latched candidate is never None and never a ground-ladder kind.
            assert!(
                matches!(
                    n.as_ref().map(|x| x.kind),
                    Some(NpcKind::Harpy) | Some(NpcKind::BoundTownSlimePurple)
                ),
                "seed {seed}: the sky default stays terminal, got {:?}",
                n.map(|x| x.kind)
            );
            if let Some(x) = n.as_ref() {
                assert_eq!(x.facing, 0, "seed {seed}: SpawnNPC->NewNPC leaves direction 0");
            }
        }
        // The same world WITHOUT the skyMob latch runs the ground ladder
        // (the control — the fallthrough the old port took). Give the rig
        // a real surface column so the day slime arm can land.
        let mut wg = ground();
        for x in 0..wg.width {
            let i = wg.index(x, 30);
            wg.tiles[i].kind = 1;
            wg.tiles[i].flags |= FLAG_ACTIVE;
        }
        wg.compute_column_surface();
        let mut cg = probe_ctx(&wg);
        cg.probe_exists = true;
        cg.flags.hard_mode = false;
        let mut saw_ground = false;
        for seed in 0..200u64 {
            if spawn_npc_at(
                &cg,
                &mut UnifiedRandom::new(seed as i32),
                2,
                5 * 16,
                false,
                false,
                false,
            )
            .is_some()
            {
                saw_ground = true;
                break;
            }
        }
        assert!(saw_ground, "the unlatched candidate still runs the ground ladder");
    }

    /// The height-band latch (`FindSpawnTile` `:980-987`): a candidate
    /// under `worldSurface * 0.35` outside the 45-55 % middle cut latches
    /// skyMob (no ground descent — the spawn tile stays the air row);
    /// the dispatch tail spawns nothing yet, so EVERY spawn that comes
    /// out of this world must be a non-sky candidate riding the ground
    /// descent (row ~400) — never an air-row spawn.
    #[test]
    fn the_sky_height_band_latches_without_the_ground_descent() {
        let mut w = World::new("skyband".into(), 400, 800);
        w.world_surface = 200.0; // 0.35 band: rows < 70; 0.45: rows < 90
        w.rock_layer = 300.0;
        // Ground at row 400 — far below the sky band.
        for x in 0..400 {
            for y in 400..800 {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut c = ctx(&w, 30.0 * 16.0, true);
        c.player_pos = (200.0 * 16.0, 30.0 * 16.0);
        c.player_center = c.player_pos;
        c.nearby_active_npcs = 0.0;
        // The spawn area spans rows 0..~77 (the player at row 30) — every
        // candidate is either a sky-band latch (j < 70 outside the middle
        // cut) or a descender that never reaches the ground (row 400 is
        // far below the area's bottom). A landed attempt runs the sky
        // dispatch tail (probe closed: no golem; wyvern closed: no hardmode;
        // the Harpy default is terminal), so every spawn is the Harpy or the
        // town-slime (686); an attempt can still fail before that at the
        // `GetSpawnRate` roll or exhaust the 50 `FindSpawnTile` candidates
        // (`NPC.cs:969-1010` -> false, no spawn). A latched sky candidate
        // never reaches the ground ladders.
        let mut saw_sky = 0usize;
        for seed in 0..10000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let n = try_spawn_an_npc(&c, &mut rng);
            // c1160 F2: the Harpy is the sky arm's terminal default and the
            // town-slime (686) the only other sky outcome.
            match n.as_ref().map(|x| x.kind) {
                Some(NpcKind::Harpy) | Some(NpcKind::BoundTownSlimePurple) => saw_sky += 1,
                None => {}
                other => panic!("seed {seed}: no sky fallthrough, got {other:?}"),
            }
        }
        assert!(saw_sky > 0, "the sky dispatch tail never spawned across the sweep");
    }

    #[test]
    fn the_probe_is_unique() {
        // `!NPC.AnyNPCs(399)`'s gate: while a probe exists no seed in the
        // sweep yields one.
        let w = ground();
        let mut c = probe_ctx(&w);
        c.probe_exists = true;
        for seed in 0..400u64 {
            if let Some(n) = spawn_npc_at(
                &c,
                &mut UnifiedRandom::new(seed as i32),
                2,
                5 * 16,
                true,
                false,
                false,
            ) {
                assert_ne!(n.kind, NpcKind::MartianProbe);
            }
        }
    }

    #[test]
    fn the_surface_probe_arm_spawns_at_the_edge_band() {
        let w = ground();
        let c = probe_ctx(&w);
        // The surface candidate: tile (2, 29) — under worldSurface 30, in
        // the 33% edge band (2 < 0.33 * 64 = 21.1); the 1% roll.
        let mut got = false;
        for seed in 0..4000u64 {
            if let Some(n) = spawn_npc_at(
                &c,
                &mut UnifiedRandom::new(seed as i32),
                2,
                29 * 16,
                false,
                false,
                false,
            ) {
                if n.kind == NpcKind::MartianProbe {
                    got = true;
                    break;
                }
            }
        }
        assert!(got, "the surface probe roll lands within 4000 seeds");
    }

    #[test]
    fn the_probe_arms_refuse_danger_and_the_golem_gate() {
        // `AnyDanger`'s refusal (`:1387-1389`/`:4168-4171`) and the
        // `downedGolemBoss` gate: no seed in the sweep yields the probe.
        let w = ground();
        let mut c = probe_ctx(&w);
        c.any_danger = true;
        for seed in 0..4000u64 {
            if let Some(n) = spawn_npc_at(
                &c,
                &mut UnifiedRandom::new(seed as i32),
                2,
                29 * 16,
                false,
                false,
                false,
            ) {
                assert_ne!(n.kind, NpcKind::MartianProbe);
            }
        }
        c.any_danger = false;
        c.downed_golem = false;
        for seed in 0..4000u64 {
            if let Some(n) = spawn_npc_at(
                &c,
                &mut UnifiedRandom::new(seed as i32),
                2,
                29 * 16,
                false,
                false,
                false,
            ) {
                assert_ne!(n.kind, NpcKind::MartianProbe);
            }
        }
    }

    #[test]
    fn the_skeleton_net_id_variants_apply_the_setdefaultsfromnetid_row() {
        // `NPC.cs:7843-7856` (-15 HeavySkeleton = base 77: scale 1.15, life
        // * 1.5384616, damage * 1.1, height 44, box 20x44) and
        // `NPC.cs:8170-8249` (-46..-53: scale 0.9/1.1, 0.93/1.07, 0.87/1.13,
        // 0.85/1.15 with defense/damage/life/value * scale and
        // knockBackResist * (2 - scale)).
        let w = ground();
        // -47 Big Skeleton: 1.1x of the 18x40 / 60 hp / 20 dmg / 8 def /
        // 100 value / 0.5 kb Skeleton row.
        let big = spawn_net_id_variant(&w, 32, 100, NpcKind::Skeleton, -47).unwrap();
        assert_eq!(big.kind, NpcKind::Skeleton);
        assert_eq!(big.scale, 1.1);
        assert_eq!(big.size(), (19.0, 44.0));
        assert_eq!(big.max_hp, 66);
        assert_eq!(big.hp, 66);
        assert_eq!(big.damage_override, Some(22));
        assert_eq!(big.defense(), 8);
        assert!((big.knock_back_resist() - 0.45).abs() < 1e-5);
        // -46 Small Skeleton: 0.9x -> 16x36 (`(int)(40f * 0.9f)` = 36 in
        // f32), life (int)(60 * 0.9f) = 54.
        let small = spawn_net_id_variant(&w, 32, 100, NpcKind::Skeleton, -46).unwrap();
        assert_eq!(small.scale, 0.9);
        assert_eq!(small.size(), (16.0, 36.0));
        assert_eq!(small.max_hp, (60.0f32 * 0.9f32) as i32);
        assert_eq!(small.max_hp, 54);
        // -15 Heavy Skeleton (base 77: 260 hp / 40 dmg / 28 def / 400 value /
        // 0.4 kb).
        let heavy = spawn_net_id_variant(&w, 32, 100, NpcKind::ArmoredSkeleton, -15).unwrap();
        assert_eq!(heavy.kind, NpcKind::ArmoredSkeleton);
        assert_eq!(heavy.scale, 1.15);
        assert_eq!(heavy.size(), (20.0, 44.0));
        assert_eq!(heavy.max_hp, 400);
        assert_eq!(heavy.hp, 400);
        assert_eq!(heavy.damage_override, Some(50));
        assert_eq!(heavy.defense(), 32);
    }

    // ---- S1-F-12: the invasion pick beside its ladder (`NPC.cs:1424-1541`)
    // ---- the moved table tests ride the spawner stream
    // (`UnifiedRandom`): the kind tables and thresholds are the moved ones;
    // the float-stand-in's `rand01(&mut u64)` draws are retired (S1-A-11).

    /// The pick's ctx: an active invasion with the roster gates open — the
    /// tests flip the fields they exercise.
    fn inv_pick_ctx(world: &World, invasion_type: i32, hard_mode: bool) -> SpawnContext<'_> {
        let mut c = ctx(world, 25.0 * 16.0, false);
        c.invaders = true;
        c.invasion_type = invasion_type;
        c.flags.hard_mode = hard_mode;
        c
    }

    /// The pick at spawn tile (32, 100) of the 64x800 `ground()` fixture: its
    /// SolidTiles box `12..52 x 60..90` is in bounds and empty there.
    fn inv_pick(ctx: &SpawnContext, rng: &mut UnifiedRandom) -> Option<NpcKind> {
        invasion_spawn_pick(ctx, rng, 32, 100)
    }

    #[test]
    fn the_goblin_table_picks_the_army() {
        // `invasionType == 1` (`NPC.cs:1430-1453`): the hardmode Summoner
        // 1/30 while none alive (471), then the Sorcerer 1/9 (29), the Peon
        // 1/5 (26), the Archer 1/3 (111), the Thief 1/3 (27), else the
        // Warrior (28) — the port's net-id kinds per arm.
        let w = ground();
        let c = inv_pick_ctx(&w, 1, false);
        let mut rng = UnifiedRandom::new(7);
        for _ in 0..60 {
            let kind = inv_pick(&c, &mut rng).expect("type 1 picks");
            assert!(matches!(
                kind,
                NpcKind::GoblinSorcerer
                    | NpcKind::GoblinThief
                    | NpcKind::GoblinPeon
                    | NpcKind::GoblinWarrior
                    | NpcKind::GoblinArcher
            ));
        }
        // The hardmode summoner: only when none alive.
        let mut c = inv_pick_ctx(&w, 1, true);
        let mut rng = UnifiedRandom::new(3);
        let mut saw_summoner = false;
        for _ in 0..400 {
            if matches!(
                inv_pick(&c, &mut rng),
                Some(NpcKind::GoblinSummoner)
            ) {
                saw_summoner = true;
                break;
            }
        }
        assert!(saw_summoner, "the hardmode summoner roll");
        c.invasion_summoner_alive = true;
        let mut rng = UnifiedRandom::new(7);
        for _ in 0..200 {
            assert!(
                !matches!(
                    inv_pick(&c, &mut rng),
                    Some(NpcKind::GoblinSummoner)
                ),
                "the alive summoner blocks the roll"
            );
        }
    }

    #[test]
    fn the_frost_spawn_table_picks_the_trio() {
        // `invasionType == 2` (`NPC.cs:1455-1469`): the Snow Balla's net 145
        // rides the 1/7 arm, the Snowman Gangsta 143 the 1/3 arm, Mister
        // Stabby 144 the else — always the frost trio by NET ID, with the
        // port's kind names matching NPCID (pinned by `WIRE_IDS` in
        // npc/data.rs and the bestiary roster).
        assert_eq!(
            (
                NpcKind::SnowmanGangsta.cs_id(),
                NpcKind::MisterStabby.cs_id(),
                NpcKind::SnowBalla.cs_id()
            ),
            (143, 144, 145),
            "NPCID: 143 SnowmanGangsta, 144 MisterStabby, 145 SnowBalla"
        );
        let w = ground();
        let c = inv_pick_ctx(&w, 2, false);
        let mut rng = UnifiedRandom::new(9);
        let (mut gangsta, mut stabby, mut balla) = (false, false, false);
        for _ in 0..120 {
            let kind = inv_pick(&c, &mut rng).expect("type 2 picks");
            assert!(matches!(
                kind,
                NpcKind::SnowmanGangsta | NpcKind::MisterStabby | NpcKind::SnowBalla
            ));
            gangsta |= kind == NpcKind::SnowmanGangsta; // net 143
            stabby |= kind == NpcKind::MisterStabby; // net 144 = C# MisterStabby
            balla |= kind == NpcKind::SnowBalla; // net 145 = C# SnowBalla
        }
        assert!(gangsta && stabby && balla, "the trio's three arms fire");
        // The roll order by net id: `Next(7) == 0` → 145, else
        // `Next(3) == 0` → 143, else → 144.
        for seed in 1..120i32 {
            let mut want = UnifiedRandom::new(seed);
            let id: u16 = if want.next_max(7) == 0 {
                145
            } else if want.next_max(3) == 0 {
                143
            } else {
                144
            };
            let mut rng = UnifiedRandom::new(seed);
            let got = inv_pick(&c, &mut rng).expect("type 2 picks");
            assert_eq!(got.cs_id(), id, "seed {seed}: the frost arm's net id");
            assert_eq!(rng, want, "seed {seed}: the frost roll order");
        }
        // The goblin table stays on type 1.
        let c = inv_pick_ctx(&w, 1, false);
        let mut rng = UnifiedRandom::new(9);
        for _ in 0..40 {
            assert!(matches!(
                inv_pick(&c, &mut rng).expect("type 1 picks"),
                NpcKind::GoblinSorcerer
                    | NpcKind::GoblinThief
                    | NpcKind::GoblinPeon
                    | NpcKind::GoblinWarrior
                    | NpcKind::GoblinArcher
            ));
        }
    }

    #[test]
    fn the_pirate_spawn_table_picks_the_crew() {
        // `invasionType == 3` (`NPC.cs:1470-1500`): the Captain 1/30 while
        // none alive (216), then the net-215 arm (the port's Corsair kind),
        // the Parrot 252 (1/9), the net-214 arm (the Archer kind), the
        // net-213 arm (the CaptainsMate kind), else the Deckhand (212).
        let w = ground();
        let mut c = inv_pick_ctx(&w, 3, false);
        let mut rng = UnifiedRandom::new(11);
        for _ in 0..200 {
            assert!(matches!(
                inv_pick(&c, &mut rng).expect("type 3 picks"),
                NpcKind::PirateDeckhand
                    | NpcKind::PirateCaptainsMate
                    | NpcKind::PirateArcher
                    | NpcKind::PirateCorsair
                    | NpcKind::PirateCaptain
                    | NpcKind::Parrot
            ));
        }
        // All seven arms by net id and roll order (`NPC.cs:1472-1499`): the
        // Next(20) Dutchman 491, the Next(30) Captain 216, Next(11) 215,
        // Next(9) Parrot 252, Next(7) 214, Next(3) 213, else 212.
        let mut cw = inv_pick_ctx(&w, 3, false);
        cw.invasion_size_start = 100;
        cw.invasion_size = 49;
        let mut seen = std::collections::BTreeSet::new();
        for seed in 1..400i32 {
            let mut want = UnifiedRandom::new(seed);
            let id: u16 = if want.next_max(20) == 0 {
                491
            } else if want.next_max(30) == 0 && !cw.invasion_captain_alive {
                216
            } else if want.next_max(11) == 0 {
                215
            } else if want.next_max(9) == 0 {
                252
            } else if want.next_max(7) == 0 {
                214
            } else if want.next_max(3) == 0 {
                213
            } else {
                212
            };
            let mut rng = UnifiedRandom::new(seed);
            let got = inv_pick(&cw, &mut rng).expect("type 3 picks");
            assert_eq!(got.cs_id(), id, "seed {seed}: the pirate arm's net id");
            assert_eq!(rng, want, "seed {seed}: the pirate roll order");
            seen.insert(id);
        }
        for id in [491u16, 216, 215, 252, 214, 213, 212] {
            assert!(seen.contains(&id), "arm net {id} fires within the sweep");
        }
        // The Captain roll fires within the 1/30 odds...
        let mut rng = UnifiedRandom::new(5);
        let mut saw_captain = false;
        for _ in 0..1200 {
            if matches!(
                inv_pick(&c, &mut rng),
                Some(NpcKind::PirateCaptain)
            ) {
                saw_captain = true;
                break;
            }
        }
        assert!(saw_captain, "the Captain roll fires");
        // ...and the `!AnyNPCs(216)` gate blocks it while one lives (the
        // roll itself still consumes — the C#'s `Next(30)` draws first).
        c.invasion_captain_alive = true;
        let mut rng = UnifiedRandom::new(5);
        for _ in 0..1200 {
            assert!(
                !matches!(
                    inv_pick(&c, &mut rng),
                    Some(NpcKind::PirateCaptain)
                ),
                "the alive Captain blocks the 1/30 arm"
            );
        }
    }

    #[test]
    fn the_type3_table_spawns_the_dutchman_in_the_half_window() {
        // `NPC.cs:1470-1500`: the half-points window draws `Next(20)` and
        // spawns the ship on the hit while the `SolidTiles(spawnTileX - 20 ..
        // +20, spawnTileY - 40 .. -10)` box is clear (`NPC.cs:1472`);
        // outside the window the pirate crew table runs and the ship never
        // comes.
        let w = ground();
        let mut c = inv_pick_ctx(&w, 3, false);
        c.invasion_size_start = 100;
        c.invasion_size = 49;
        let mut rng = UnifiedRandom::new(21);
        let mut saw_dutchman = false;
        for _ in 0..600 {
            match inv_pick(&c, &mut rng) {
                Some(NpcKind::FlyingDutchman) => saw_dutchman = true,
                Some(kind) => assert!(
                    matches!(
                        kind,
                        NpcKind::PirateCaptain
                            | NpcKind::PirateArcher
                            | NpcKind::PirateCorsair
                            | NpcKind::PirateCaptainsMate
                            | NpcKind::PirateDeckhand
                            | NpcKind::Parrot
                    ),
                    "the window's misses run the crew table"
                ),
                None => unreachable!("type 3 always picks"),
            }
        }
        assert!(
            saw_dutchman,
            "the 1/20 Dutchman roll fires inside the window"
        );
        c.invasion_size = 60;
        let mut rng = UnifiedRandom::new(21);
        for _ in 0..600 {
            assert_ne!(
                inv_pick(&c, &mut rng),
                Some(NpcKind::FlyingDutchman),
                "outside the window the ship never spawns"
            );
        }
        // The SolidTiles gate (`NPC.cs:1472`): a solid non-top tile inside
        // the 41x31 box (here one row of dirt at spawn_ty - 10) rejects the
        // ship — the Next(20) hit still burns and the crew ladder runs on the
        // exact same stream as the AnyNPCs(491) gate's miss.
        let mut ws = ground();
        for tx in 12..=52 {
            let i = ws.index(tx, 90);
            ws.tiles[i].kind = 0; // Dirt
            ws.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut cr = inv_pick_ctx(&ws, 3, false);
        cr.invasion_size_start = 100;
        cr.invasion_size = 49;
        let mut rng = UnifiedRandom::new(21);
        for _ in 0..600 {
            assert_ne!(
                inv_pick(&cr, &mut rng),
                Some(NpcKind::FlyingDutchman),
                "solid tiles above the column reject the ship"
            );
        }
        // A solid-top platform (19) is NOT a solid tile for the scan.
        let mut wp = ground();
        for tx in 12..=52 {
            let i = wp.index(tx, 90);
            wp.tiles[i].kind = 19; // Wood platform (tileSolidTop)
            wp.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut cp = inv_pick_ctx(&wp, 3, false);
        cp.invasion_size_start = 100;
        cp.invasion_size = 49;
        let mut rng = UnifiedRandom::new(21);
        let mut saw_platform_ship = false;
        for _ in 0..600 {
            if inv_pick(&cp, &mut rng) == Some(NpcKind::FlyingDutchman) {
                saw_platform_ship = true;
                break;
            }
        }
        assert!(
            saw_platform_ship,
            "a solid-top platform does not block the ship"
        );
    }

    #[test]
    fn the_dutchman_window_draws_next20_before_the_anynpcs_gate() {
        // `NPC.cs:1472`: `invasionSize < invasionSizeStart / 2 &&
        // Main.rand.Next(20) == 0 && !AnyNPCs(491) && ...` — the Next(20)
        // roll is drawn BEFORE the AnyNPCs(491) test. The pre-fix port tested
        // `!contains(491)` first and skipped the draw whenever a Dutchman was
        // alive, shifting the whole crew stream.
        let w = ground();
        let mut c = inv_pick_ctx(&w, 3, false);
        c.invasion_size_start = 100;
        c.invasion_size = 49;
        // A seed whose very first draw (`Next(20)`) is the 1/20 hit.
        let seed = (0..5000i32)
            .find(|&s| {
                let mut probe = UnifiedRandom::new(s);
                probe.next_max(20) == 0
            })
            .expect("a Next(20) == 0 seed");
        let alive: [u16; 1] = [491];
        let mut c_alive = c;
        c_alive.moon_npc_counts = &alive;
        // Manual C# replay: the Next(20) hit burns, the gate misses, and the
        // crew chain continues on the advanced stream.
        let mut want = UnifiedRandom::new(seed);
        assert_eq!(want.next_max(20), 0);
        let want_kind = if want.next_max(30) == 0 && !c_alive.invasion_captain_alive {
            NpcKind::PirateCaptain
        } else if want.next_max(11) == 0 {
            NpcKind::PirateCorsair
        } else if want.next_max(9) == 0 {
            NpcKind::Parrot
        } else if want.next_max(7) == 0 {
            NpcKind::PirateArcher
        } else if want.next_max(3) == 0 {
            NpcKind::PirateCaptainsMate
        } else {
            NpcKind::PirateDeckhand
        };
        let mut rng = UnifiedRandom::new(seed);
        assert_eq!(inv_pick(&c_alive, &mut rng), Some(want_kind));
        assert_eq!(rng, want, "the crew stream continues after the Next(20)");
        // Control: with no Dutchman alive the same seed takes the ship.
        let mut rng = UnifiedRandom::new(seed);
        assert_eq!(
            inv_pick(&c, &mut rng),
            Some(NpcKind::FlyingDutchman)
        );
    }

    #[test]
    fn the_martian_spawn_table_picks_the_ground_four() {
        // `invasionType == 4`'s ported table (`NPC.cs:1503-1575`): every
        // rolled kind is one of the ported ten — the ground four (the
        // GrayGrunt 385, the GigaZapper 389, the Officer 383, the Walker
        // 520's walk-in), the Engineer 386's rider arm and the Drone 388's
        // num8 >= 4 arm; the Saucer 395/Rider 390/RayGunner 382/Scrambler
        // 381 arms consume their rolls where the vanilla's gates hit.
        let w = ground();
        let c = inv_pick_ctx(&w, 4, false);
        let mut rng = UnifiedRandom::new(13);
        let mut seen_engineer = false;
        let mut seen_drone = false;
        let mut seen_walker = false;
        for _ in 0..600 {
            let kind = inv_pick(&c, &mut rng).expect("type 4 picks");
            assert!(
                matches!(
                    kind,
                    NpcKind::GrayGrunt
                        | NpcKind::GigaZapper
                        | NpcKind::MartianOfficer
                        | NpcKind::MartianWalker
                        | NpcKind::MartianEngineer
                        | NpcKind::MartianDrone
                        | NpcKind::RayGunner
                        | NpcKind::BrainScrambler
                        | NpcKind::ScutlixRider
                        | NpcKind::MartianSaucerCore
                ),
                "the unported kinds never surface: {kind:?}"
            );
            seen_engineer |= kind == NpcKind::MartianEngineer;
            seen_drone |= kind == NpcKind::MartianDrone;
            seen_walker |= kind == NpcKind::MartianWalker;
        }
        assert!(seen_engineer, "the num6 >= 6 arm's Engineer half");
        assert!(seen_drone, "the num8 >= 4 arm's Drone");
        assert!(seen_walker, "the walk-in gate's Walker");
        let mut rng = UnifiedRandom::new(3);
        let mut seen_ray = false;
        let mut seen_scrambler = false;
        let mut seen_rider = false;
        for _ in 0..1200 {
            match inv_pick(&c, &mut rng) {
                Some(NpcKind::RayGunner) => seen_ray = true,
                Some(NpcKind::BrainScrambler) => seen_scrambler = true,
                Some(NpcKind::ScutlixRider) => seen_rider = true,
                _ => {}
            }
        }
        assert!(seen_ray, "the num8 < 2 arm's RayGunner");
        assert!(seen_scrambler, "the num8 2|3 arm's BrainScrambler");
        assert!(seen_rider, "the num6 >= 6 arm's Rider half");
        // The walker's uniqueness: while one lives, the num9 == 3 arm
        // re-rolls the ground chain instead.
        let mut c = inv_pick_ctx(&w, 4, false);
        c.invasion_walker_alive = true;
        let mut rng = UnifiedRandom::new(5);
        for _ in 0..200 {
            assert!(matches!(
                inv_pick(&c, &mut rng).expect("type 4 picks"),
                NpcKind::GrayGrunt
                    | NpcKind::GigaZapper
                    | NpcKind::MartianOfficer
                    | NpcKind::MartianEngineer
                    | NpcKind::MartianDrone
                    | NpcKind::RayGunner
                    | NpcKind::BrainScrambler
                    | NpcKind::ScutlixRider
                    | NpcKind::MartianSaucerCore
            ));
        }
    }

    #[test]
    fn the_invasion_ladder_draws_the_spawner_stream_in_vanilla_order() {
        // DW-1.2: the whole path on one stream — `GetZombieSettings`'s
        // `Next(7)` first (`NPC.cs:5608`), then the goblin ladder's rolls
        // (`Next(9)/(5)/(3)/(3)`, `:1430-1453`) with the vanilla
        // thresholds. The reference replays that draw order on a fresh
        // stream: both the kind and the stream tail must match, so any
        // extra/missing draw (or an `item_rng` interleave) breaks it.
        let w = ground_tall();
        let mut c = ctx(&w, 295.0 * 16.0, true);
        c.invaders = true;
        c.invasion_type = 1;
        let mut spawned = 0usize;
        for seed in 1..500u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let n = spawn_npc_at(&c, &mut rng, 210, 295 * 16, false, false, false)
                .expect("the invasion arm spawns on the found tile");
            let mut ref_rng = UnifiedRandom::new(seed as i32);
            // The `SetSpawnFlagsForChosenTile` head (`NPC.cs:335`: the
            // marble/granite scan `:1076-1141`, the spider band `:1148-1176`)
            // draws before `GetZombieSettings` (`:5608`).
            replay_chosen_tile_head(&c, 210, 295, &mut ref_rng);
            let _style = ref_rng.next_max(7); // GetZombieSettings
            // `:1426-1451` — the C# kinds in draw order: 26 Peon, 111
            // Archer, 27 Thief, else 28 Warrior.
            let kind = if ref_rng.next_max(9) == 0 {
                NpcKind::GoblinSorcerer // 29
            } else if ref_rng.next_max(5) == 0 {
                NpcKind::GoblinPeon // 26
            } else if ref_rng.next_max(3) == 0 {
                NpcKind::GoblinArcher // 111
            } else if ref_rng.next_max(3) == 0 {
                NpcKind::GoblinThief // 27
            } else {
                NpcKind::GoblinWarrior // 28
            };
            assert_eq!(n.kind, kind, "seed {seed}: the ladder's kind");
            assert_eq!(
                rng, ref_rng,
                "seed {seed}: the stream tail is the vanilla draw order"
            );
            spawned += 1;
        }
        assert_eq!(spawned, 499);
    }

    #[test]
    fn the_type4_ladder_draws_in_vanilla_order() {
        // DW-1.2 (the martian table): `Next(7)` (num6), the always-drawn
        // `Next(45)` — `(Next(45) == 0) & flag6` is a bitwise `&` (`:1510`)
        // — then the num6 arms (`:1503-1575`). Two sweeps: the progress
        // gate closed (the Saucer draws consume, nothing spawns) and open.
        let w = ground_tall();
        let mut c = ctx(&w, 295.0 * 16.0, true);
        c.invaders = true;
        c.invasion_type = 4;
        let ray_arm = |rng: &mut UnifiedRandom| match rng.next_max(5) {
            0 | 1 => NpcKind::RayGunner,      // 382
            2 | 3 => NpcKind::BrainScrambler, // 381
            _ => NpcKind::MartianDrone,       // 388
        };
        let ground_chain = |rng: &mut UnifiedRandom, walker_alive: bool| -> NpcKind {
            let mut num9 = rng.next_max(4);
            if num9 == 3 {
                if !walker_alive {
                    return NpcKind::MartianWalker; // 520
                }
                num9 = rng.next_max(3);
            }
            match num9 {
                0 => NpcKind::GrayGrunt,      // 385
                1 => NpcKind::GigaZapper,     // 389
                _ => NpcKind::MartianOfficer, // 383
            }
        };
        // The gate closed (progress_30 false): the `Next(45)`/`Next(20)`
        // draws still consume (the C#'s `&`), the 395 arms never fire.
        for seed in 1..500u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let n = spawn_npc_at(&c, &mut rng, 210, 295 * 16, false, false, false)
                .expect("the type-4 ground arm spawns");
            let mut ref_rng = UnifiedRandom::new(seed as i32);
            // The `SetSpawnFlagsForChosenTile` head draws (`NPC.cs:335`)
            // precede `GetZombieSettings` (`:5608`).
            replay_chosen_tile_head(&c, 210, 295, &mut ref_rng);
            let _style = ref_rng.next_max(7);
            let num6 = ref_rng.next_max(7);
            let _saucer_gate = ref_rng.next_max(45); // always drawn
            let kind = if num6 >= 6 {
                let _rider_gate = ref_rng.next_max(20); // always drawn
                if ref_rng.next_max(2) == 0 {
                    NpcKind::ScutlixRider // 390
                } else {
                    NpcKind::MartianEngineer // 386
                }
            } else if num6 >= 4 {
                ray_arm(&mut ref_rng)
            } else {
                ground_chain(&mut ref_rng, false)
            };
            assert_eq!(n.kind, kind, "seed {seed}: the closed-gate kind");
            assert_eq!(rng, ref_rng, "seed {seed}: the closed-gate stream tail");
        }
        // The gate open (progress_30, no Saucer alive): the 395 arms fire
        // on their rolls.
        let mut c = ctx(&w, 295.0 * 16.0, true);
        c.invaders = true;
        c.invasion_type = 4;
        c.invasion_progress_30 = true;
        let mut saucers = 0u32;
        for seed in 1..500u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let n = spawn_npc_at(&c, &mut rng, 210, 295 * 16, false, false, false)
                .expect("the type-4 ground arm spawns");
            let mut ref_rng = UnifiedRandom::new(seed as i32);
            // The `SetSpawnFlagsForChosenTile` head draws (`NPC.cs:335`)
            // precede `GetZombieSettings` (`:5608`).
            replay_chosen_tile_head(&c, 210, 295, &mut ref_rng);
            let _style = ref_rng.next_max(7);
            let num6 = ref_rng.next_max(7);
            let kind = if ref_rng.next_max(45) == 0 {
                NpcKind::MartianSaucerCore // 395
            } else if num6 >= 6 {
                if ref_rng.next_max(20) == 0 {
                    NpcKind::MartianSaucerCore // 395
                } else if ref_rng.next_max(2) == 0 {
                    NpcKind::ScutlixRider // 390
                } else {
                    NpcKind::MartianEngineer // 386
                }
            } else if num6 >= 4 {
                ray_arm(&mut ref_rng)
            } else {
                ground_chain(&mut ref_rng, false)
            };
            assert_eq!(n.kind, kind, "seed {seed}: the open-gate kind");
            assert_eq!(rng, ref_rng, "seed {seed}: the open-gate stream tail");
            saucers += (kind == NpcKind::MartianSaucerCore) as u32;
        }
        assert!(saucers > 0, "the 395 arms fire with the gate open");
    }

    #[test]
    fn the_drone_channel_and_the_ground_ladder_are_mutually_exclusive() {
        // DW-1.3: the type-4 skyMob Drone channel (`NPC.cs:1395-1398`, the
        // port's drone arm) still fires — and per tile exactly one of the
        // two invasion arms runs: a skyMob candidate returns inside the
        // dispatch, the ground descent never co-fires (the C#'s else-if
        // chain; `FindSpawnTile`'s skyMob latches are `!invaders`-gated,
        // `:981/:985`, so an invasion attempt never latches skyMob at all).
        let w = ground_tall();
        let mut c = ctx(&w, 295.0 * 16.0, true);
        c.invaders = true;
        c.invasion_type = 4;
        // The skyMob-latched candidate: the Drone for every seed (the
        // dispatch returns at its type-4 arm — the probe/Wyvern riders
        // need hardmode, closed here).
        for seed in 1..100u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let n = spawn_npc_at(&c, &mut rng, 210, 295 * 16, true, false, false)
                .expect("the drone arm fires");
            assert_eq!(n.kind, NpcKind::MartianDrone, "seed {seed}");
            // `SpawnNPC(x*16+8, y*16, 388)` → `NewNPC`'s `Bottom = (X, Y)`
            // (`NPC.cs:1399`/`:81749`), not the pre-fix top-left anchor.
            let (dw, dh) = NpcKind::MartianDrone.size();
            assert_eq!(
                (n.x, n.y),
                (210.0 * TILE_PX + 8.0 - dw * 0.5, 295.0 * 16.0 - dh),
                "seed {seed}: the Drone rides the Bottom anchor"
            );
        }
        // The unlatched candidate: the ground ladder's kinds run (a ground
        // kind at least once across the sweep — the Drone itself can also
        // come out of the ground table's num8 >= 4 arm, which is that
        // ladder's own outcome, not the skyMob channel's).
        let mut saw_ground = false;
        for seed in 1..200u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let n = spawn_npc_at(&c, &mut rng, 210, 295 * 16, false, false, false)
                .expect("the ground arm fires");
            saw_ground |= n.kind != NpcKind::MartianDrone;
        }
        assert!(saw_ground, "the ground ladder ran on the unlatched tile");
    }

    // --- S1-F-13 Phase 1: the wave-20 boss cap (`Spawner`'s ctor) ---

    /// DW-1.4: the slots table, transcribed from each kind's `SetDefaults`
    /// (`NPC.cs:8550`'s common reset is 1; 315 writes nothing and keeps it —
    /// `:13018-13030`; the writes are `:13167` (325), `:13196` (327),
    /// `:13212` (328), `:13407` (344), `:13423` (345), `:13438` (346)).
    #[test]
    fn the_boss_cap_slots_table_matches_the_c_sharp() {
        for (id, slots) in [
            (315u16, 1.0f32),
            (325, 3.0),
            (327, 5.0),
            (328, 0.0),
            (344, 3.0),
            (345, 5.0),
            (346, 4.0),
        ] {
            assert_eq!(moon_boss_slots(id), Some(slots), "kind {id} weighs {slots}");
        }
        // Every other type is outside the ctor's switch.
        for id in [4u16, 50, 305, 338, 352, 1253, 6296] {
            assert_eq!(moon_boss_slots(id), None, "kind {id} is not a wave-20 boss");
        }
        assert_eq!(moon_boss_slots(0), None);
    }

    /// DW-1.4: the weighted count over the live NPCs — the non-boss kinds
    /// never move it. `S1-F-13c` slice B lands 345/346, so their `npcSlots`
    /// rows (5.0/4.0) weigh live too.
    #[test]
    fn the_boss_cap_counts_only_the_live_boss_kinds() {
        let npcs: Vec<Npc> = (0..24)
            .map(|i| Npc::new(NpcKind::Zombie, i as f32 * 32.0, 100.0, 1, 0.0))
            .collect();
        assert_eq!(moon_boss_cap_count(&npcs), 0.0);
        assert!(!moon_boss_cap_reached(0.0));
        assert_eq!(moon_boss_cap_count(&[]), 0.0);
        // The frost bosses weigh their `SetDefaults` npcSlots rows
        // (`NPC.cs:13423`/`:13438` — 5/4); a dead one weighs nothing.
        let mut queen = Npc::new(NpcKind::IceQueen, 0.0, 100.0, 1, 0.0);
        let mut santa = Npc::new(NpcKind::SantaNK1, 32.0, 100.0, 1, 0.0);
        let mut dead_queen = Npc::new(NpcKind::IceQueen, 64.0, 100.0, 1, 0.0);
        queen.hp = queen.max_hp;
        santa.hp = santa.max_hp;
        dead_queen.hp = 0;
        assert_eq!(moon_boss_cap_count(&[queen, santa, dead_queen]), 9.0);
        assert!(!moon_boss_cap_reached(9.0), "9 < 11 stays open");
        // The frost walkers are not bosses — they contribute nothing.
        let mut nut = Npc::new(NpcKind::Nutcracker, 0.0, 100.0, 1, 0.0);
        nut.hp = nut.max_hp;
        assert_eq!(moon_boss_cap_count(&[nut]), 0.0);
    }

    /// DW-1.4 / `NPC.cs:286-287`: the bound — the port's single active player
    /// reads `1 × (int)(defaultMaxSpawns × (2f + 0.3f × players))` = 11, the
    /// same `5·2.3` the moon raid pacing forces, and the C# `>=` compare.
    #[test]
    fn the_boss_cap_bound_is_the_single_player_5_2_3() {
        assert_eq!(moon_boss_cap_bound(), 11);
        assert!(!moon_boss_cap_reached(10.9), "10.9 < 11 stays open");
        assert!(moon_boss_cap_reached(11.0), "the C# >= reaches at 11");
        assert!(moon_boss_cap_reached(20.0));
    }

    /// `NPC.cs:286-287` — the threshold is `numberOfActivePlayers * num2`,
    /// with `num2 = (int)(5f * (2f + 0.3f * players))` in f32. The pre-fix
    /// port dropped the leading `players` factor, closing a 2-player moon
    /// wave-20 trio at half the vanilla cap (13 instead of 26).
    #[test]
    fn the_boss_cap_bound_scales_with_active_players() {
        // f32 num2: 1→11, 2→13, 3→14, 4→16; threshold = players * num2.
        assert_eq!(moon_boss_cap_bound_for(1), 11);
        assert_eq!(moon_boss_cap_bound_for(2), 26);
        assert_eq!(moon_boss_cap_bound_for(3), 42);
        assert_eq!(moon_boss_cap_bound_for(4), 64);
        assert!(!moon_boss_cap_reached_for(25.9, 2), "25.9 < 26 stays open");
        assert!(moon_boss_cap_reached_for(26.0, 2), "the C# >= reaches at 26");
        assert!(!moon_boss_cap_reached_for(41.9, 3));
        assert!(moon_boss_cap_reached_for(42.0, 3));
    }

    // ---- S1-F-13 Phase 2: the roster ladders in the shared spawn chain ----

    /// A night surface world with the frost moon running at a given wave.
    fn moon_world(wave: i32, snow: bool) -> World {
        let mut w = World::new("t".into(), 400, 700);
        w.world_surface = 30.0;
        w.snow_moon = snow;
        w.pumpkin_moon = !snow;
        w.wave_number = wave;
        w
    }

    /// DIRTY (watched RED pre-fix): DW-2.1 — with a night + snow moon +
    /// wave 20 armed, the ladder draws the vanilla boss-trio `Next(3)`
    /// sequence on the spawner stream. `S1-F-13c` slices A+B port all of
    /// 341/344/345/346, so every pick SPAWNS at the found tile.
    ///
    /// The reference replay (`NPC.cs:2814-2840`): `GetZombieSettings`' style
    /// `Next(7)` (`:5608`), then the arm head EXACTLY as the C# runs it — the
    /// 341 `Next(30) == 0 && CountNPCS(341) < 4` arm (`:2817-2821`) hits only
    /// 1/30 of the time and RETURNS on the hit (no `num44` draw); otherwise
    /// the wave-20 branch draws `num44 = Next(3)` (`:2824`) and picks
    /// 345/346/344 per num44 (`:2827-2838`). The picks and both stream tails
    /// (the ladder's and `spawn_npc_at`'s, which is the style draw + the arm)
    /// must match the replay seed for seed.
    #[test]
    fn the_snow_wave_20_boss_trio_replays_the_vanilla_next3_sequence() {
        let w = moon_world(20, true);
        let mut c = ctx(&w, 25.0 * 16.0, false);
        c.moon_boss_cap_count = 0.0; // the cap is open
        let (tile_x, tile_y) = (210i32, 25i32 * 16);
        let mut saw_head = 0;
        let mut saw_trio = 0;
        for seed in 1..=200u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let spawn = spawn_npc_at(&c, &mut rng, tile_x, tile_y, false, false, false);
            // The ladder's pick on its own stream: after the
            // `SetSpawnFlagsForChosenTile` head (`NPC.cs:335`) and the style
            // draw `GetZombieSettings` puts ahead of every arm (`:5608`).
            let mut pick_rng = UnifiedRandom::new(seed as i32);
            replay_chosen_tile_head(&c, 210, 25, &mut pick_rng);
            let _style = pick_rng.next_max(7);
            let picked = frost_moon_ladder(&c, &mut pick_rng);
            let mut r#ref = UnifiedRandom::new(seed as i32);
            replay_chosen_tile_head(&c, 210, 25, &mut r#ref);
            let _style = r#ref.next_max(7); // `GetZombieSettings` (`NPC.cs:5608`)
            let expect_ty = if r#ref.next_max(30) == 0 {
                // The 341 head hit (`:2817-2821`): the C# spawns and returns —
                // the trio's `Next(3)` is never drawn, so the replay stops
                // here. `CountNPCS(341) < 4` is open (the ctx's roster is
                // empty).
                saw_head += 1;
                assert_eq!(
                    picked,
                    Some(341),
                    "seed {seed}: the head arm picks the vanilla Present Mimic type"
                );
                341u16
            } else {
                let num44 = r#ref.next_max(3); // the boss-trio pick (`:2824`)
                let trio = match num44 {
                    0 => 345u16,
                    1 => 346,
                    _ => 344,
                };
                saw_trio += 1;
                assert_eq!(
                    picked,
                    Some(trio),
                    "seed {seed}: the ladder picks the vanilla trio type"
                );
                trio
            };
            // Slices A+B: every trio/head pick (341/344/345/346) decodes and
            // spawns at the found tile (the `NewNPC` Bottom placement).
            match NpcKind::moon_wave_kind(expect_ty) {
                Some(kind) => {
                    let n = spawn.expect("seed: the ported frost boss must spawn");
                    assert_eq!(n.kind, kind, "seed {seed}: the wrong kind spawned");
                    let (nw, nh) = kind.size();
                    assert_eq!(
                        n.x, tile_x as f32 * TILE_PX + 8.0 - nw * 0.5,
                        "seed {seed}: the feet sit centred 8 px into the found tile"
                    );
                    assert_eq!(
                        n.y, tile_y as f32 - nh,
                        "seed {seed}: the feet stand on the found tile's top edge"
                    );
                    // `NewNPC` leaves `direction` 0 (`NPC.cs:8390-8394`: the
                    // ctor sets `direction = 0`; `SpawnNPC` → `NewNPC`
                    // `:81729-81771` never calls `TargetClosest` and
                    // `SetDefaults` writes no `direction`).
                    assert_eq!(n.facing, 0, "seed {seed}: the spawn faces 0 (NewNPC)");
                    assert_eq!(n.hp, n.max_hp, "seed {seed}: the spawn is at full hp");
                }
                None => assert!(
                    spawn.is_none(),
                    "seed {seed}: the unported kind {expect_ty} must not spawn"
                ),
            }
            assert_eq!(
                pick_rng.peek(), r#ref.peek(),
                "seed {seed}: the ladder's stream tail is the vanilla draw order"
            );
            assert_eq!(
                rng.peek(), r#ref.peek(),
                "seed {seed}: `spawn_npc_at`'s stream tail is the vanilla draw order"
            );
        }
        assert!(
            saw_head > 0 && saw_trio > 0,
            "the 200 seeds must exercise both head outcomes (head {saw_head}, trio {saw_trio})"
        );
    }

    /// DW-2.1's cap half: the wave-20 trio sits behind `!reachedInvasionBossCap`
    /// (`NPC.cs:2825`) — a reached cap draws `num44 = Next(3)` anyway (the draw
    /// precedes the gate, `:2824-2825`) and spawns nothing. The 341 head arm
    /// is NOT gated: its pick still spawns the ported Present Mimic
    /// (`S1-F-13c` slice A).
    #[test]
    fn the_snow_wave_20_trio_spawns_nothing_with_the_boss_cap_reached() {
        let w = moon_world(20, true);
        let mut c = ctx(&w, 25.0 * 16.0, false);
        c.moon_boss_cap_count = 20.0; // >= the bound (11): the cap is reached
        for seed in 1..=200u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let spawn = spawn_npc_at(&c, &mut rng, 210, 25 * 16, false, false, false);
            let mut pick_rng = UnifiedRandom::new(seed as i32);
            replay_chosen_tile_head(&c, 210, 25, &mut pick_rng);
            let _style = pick_rng.next_max(7);
            let picked = frost_moon_ladder(&c, &mut pick_rng);
            let mut r#ref = UnifiedRandom::new(seed as i32);
            replay_chosen_tile_head(&c, 210, 25, &mut r#ref);
            let _style = r#ref.next_max(7); // `GetZombieSettings` (`NPC.cs:5608`)
            let _head = r#ref.next_max(30); // the 341 head arm (`:2817`) — still drawn
            if _head == 0 {
                // The head arm's hit still spawns 341 behind the cap — only
                // the boss trio is gated (`:2825`).
                assert_eq!(picked, Some(341), "seed {seed}: the head arm is not gated");
                assert_eq!(
                    spawn.map(|n| n.kind),
                    Some(crate::npc::NpcKind::PresentMimic),
                    "seed {seed}: the ungated head spawns the ported Present Mimic"
                );
            } else {
                let _num44 = r#ref.next_max(3); // `:2824` — drawn BEFORE the cap gate
                assert_eq!(
                    picked, None,
                    "seed {seed}: the reached cap suppresses the trio (and keeps its draw)"
                );
                assert!(
                    spawn.is_none(),
                    "seed {seed}: nothing spawns with the cap reached"
                );
            }
            assert_eq!(
                pick_rng.peek(), r#ref.peek(),
                "seed {seed}: the cap-reached stream tail is the vanilla draw order"
            );
            assert_eq!(
                rng.peek(), r#ref.peek(),
                "seed {seed}: `spawn_npc_at`'s cap-reached tail is the vanilla order"
            );
        }
    }

    /// DW-2.2: the per-wave ladder fires in the C# branch order — wave 19
    /// (`NPC.cs:2844-2859`) is the chain `Next(10)==0 && CountNPCS(345)<4` →
    /// 345, `<5` → 346, `<7` → 344, else 343 — and each arm's roll is only
    /// drawn while no earlier arm fired (the `else if` short-circuit).
    #[test]
    fn the_wave_19_ladder_fires_the_csharp_branch_order() {
        let w = moon_world(19, true);
        let c = ctx(&w, 25.0 * 16.0, false);
        // The reference replay: an arm that hits stops the chain (one Next(10)
        // consumed); an arm that misses draws its Next(10) and advances.
        for seed in 1..=200u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let _style = rng.next_max(7); // `GetZombieSettings` (`NPC.cs:5608`)
            let mut r#ref = UnifiedRandom::new(seed as i32);
            let _s = r#ref.next_max(7); // the style draw (outside the ladder)
            // The 341 head arm (`:2817-2821`) is INSIDE the ladder and returns
            // on its hit — the replay mirrors it.
            let head = r#ref.next_max(30);
            let expect = if head == 0 {
                Some(341u16)
            } else {
                let n1 = r#ref.next_max(10); // arm 1: 345 (`:2844-2848`)
                if n1 == 0 {
                    Some(345)
                } else {
                    let n2 = r#ref.next_max(10); // arm 2: 346 (`:2848-2852`)
                    if n2 == 0 {
                        Some(346)
                    } else {
                        let n3 = r#ref.next_max(10); // arm 3: 344 (`:2852-2856`)
                        if n3 == 0 {
                            Some(344)
                        } else {
                            Some(343) // the `else` (`:2856-2859`)
                        }
                    }
                }
            };
            assert_eq!(
                frost_moon_ladder(&c, &mut rng),
                expect,
                "seed {seed}: the wave-19 chain must replay the C# branch order"
            );
            assert_eq!(
                rng.peek(), r#ref.peek(),
                "seed {seed}: the else-if short-circuit consumes exactly one Next(10) per fired arm"
            );
        }
    }

    /// DW-2.2's cap half: a closed `CountNPCS` gate suppresses its arm's pick
    /// while its roll is still drawn (the C#'s `&&` — `NPC.cs:2844-2848`), so
    /// the chain advances to the next arm. This test drives `moon_arm_count`
    /// directly with synthetic counts — the closed-gate mode — independent
    /// of which kinds are ported.
    #[test]
    fn a_closed_count_cap_suppresses_its_arm_and_advances() {
        let mut picked = None;
        let mut rng = UnifiedRandom::new(1);
        // A seed whose first Next(10) hits, with the cap open: the arm fires.
        let hit_seed = (1..=100u64).find(|&s| UnifiedRandom::new(s as i32).next_max(10) == 0).unwrap();
        let mut rng = UnifiedRandom::new(hit_seed as i32);
        assert!(moon_arm_count(
            &mut picked, &mut rng, 10, Some(4), 345, 0
        ));
        assert_eq!(picked, Some(345));
        // The same roll, the cap closed (count 4 >= 4): suppressed, no pick,
        // the draw consumed.
        let mut picked2 = None;
        let mut rng2 = UnifiedRandom::new(hit_seed as i32);
        let fired = moon_arm_count(&mut picked2, &mut rng2, 10, Some(4), 345, 4);
        assert!(!fired, "the closed cap suppresses the pick");
        assert_eq!(picked2, None, "nothing picked behind the closed cap");
        assert_eq!(rng2.peek(), rng.peek(), "the roll was still drawn (the C# && order)");
    }

    /// DW-2.3: across the whole snow wave range the ladder's picks (when
    /// Some) are vanilla `NPC.type` wave ids. `S1-F-13c` slices A+B land
    /// all of 338-352: every Some pick SPAWNS through `moon_wave_kind` at
    /// the found tile; only the wave-20 boss-cap refusal returns None.
    #[test]
    fn the_snow_ladder_picks_are_wave_ids_and_spawn_only_the_ported_band() {
        const SNOW_WAVE_IDS: std::ops::RangeInclusive<u16> = 338..=352;
        let mut saw_ported_spawn = false;
        let mut saw_unported_consume = false;
        for wave in 1..=20i32 {
            let w = moon_world(wave, true);
            let c = ctx(&w, 25.0 * 16.0, false);
            for seed in 1..=100u64 {
                let mut rng = UnifiedRandom::new(seed as i32);
                // The `SetSpawnFlagsForChosenTile` head (`NPC.cs:335`) and
                // `GetZombieSettings`' style draw sit ahead of every arm
                // (`:5608`) — `spawn_npc_at` consumes them too, so the
                // ladder replay must draw them first to stay stream-aligned.
                replay_chosen_tile_head(&c, 210, 25, &mut rng);
                let _style = rng.next_max(7);
                let picked = frost_moon_ladder(&c, &mut rng);
                if let Some(kind) = picked {
                    assert!(
                        SNOW_WAVE_IDS.contains(&kind),
                        "wave {wave} seed {seed}: picked {kind} is not a vanilla snow wave id"
                    );
                }
                let spawns = spawn_npc_at(&c, &mut UnifiedRandom::new(seed as i32), 210, 25 * 16, false, false, false);
                match picked.and_then(NpcKind::moon_wave_kind) {
                    Some(kind) => {
                        let n = spawns.expect("the ported frost kind must spawn");
                        assert_eq!(
                            n.kind, kind,
                            "wave {wave} seed {seed}: the wrong kind spawned"
                        );
                        assert_eq!(n.hp, n.max_hp, "wave {wave} seed {seed}: full hp");
                        saw_ported_spawn = true;
                    }
                    None => {
                        assert!(
                            spawns.is_none(),
                            "wave {wave} seed {seed}: no unported wave kind spawns"
                        );
                        if picked.is_some() {
                            saw_unported_consume = true;
                        }
                    }
                }
            }
        }
        // Every frost wave id is ported now (slices A+B): every Some pick
        // spawns; the only no-spawn outcome left is the wave-20 boss-cap
        // refusal, which the dedicated cap tests pin.
        assert!(
            saw_ported_spawn,
            "the sweep must exercise the spawn outcome"
        );
    }

    /// DW-2.4: the mutual exclusion — the snow event dispatches the frost
    /// ladder only, the pumpkin event the pumpkin ladder only, and by day the
    /// moon arms never draw (the flags leave the day path's stream untouched).
    #[test]
    fn the_moon_arms_are_mutually_exclusive_and_gated_by_day() {
        // (a) snow only: the dispatch's stream equals the frost ladder's
        // replay (style + head + the ladder) — the pumpkin arm never runs.
        let w = moon_world(5, true);
        let c = ctx(&w, 25.0 * 16.0, false);
        let mut rng = UnifiedRandom::new(7);
        let _ = spawn_npc_at(&c, &mut rng, 210, 25 * 16, false, false, false);
        // The ladder draws its own head arm internally (`NPC.cs:2817`) — the
        // replay is the `SetSpawnFlagsForChosenTile` head (`:335`) + the
        // style draw, then the ladder on the same stream.
        let mut pick_rng = UnifiedRandom::new(7);
        replay_chosen_tile_head(&c, 210, 25, &mut pick_rng);
        pick_rng.next_max(7); // `GetZombieSettings` (`NPC.cs:5608`)
        let _ = frost_moon_ladder(&c, &mut pick_rng);
        let mut pumpkin_only = UnifiedRandom::new(7);
        replay_chosen_tile_head(&c, 210, 25, &mut pumpkin_only);
        pumpkin_only.next_max(7);
        let _ = pumpkin_moon_ladder(&c, &mut pumpkin_only);
        assert_eq!(
            rng.peek(), pick_rng.peek(),
            "the snow dispatch replays the frost ladder exactly"
        );
        assert_ne!(
            rng.peek(), pumpkin_only.peek(),
            "the snow dispatch must NOT run the pumpkin ladder"
        );
        // (b) pumpkin only: the dispatch replays the pumpkin ladder, not the
        // frost one (their draws differ from wave 5 on).
        let w = moon_world(5, false);
        let c = ctx(&w, 25.0 * 16.0, false);
        let mut rng = UnifiedRandom::new(7);
        let _ = spawn_npc_at(&c, &mut rng, 210, 25 * 16, false, false, false);
        let mut frost_only = UnifiedRandom::new(7);
        replay_chosen_tile_head(&c, 210, 25, &mut frost_only);
        frost_only.next_max(7);
        let _ = frost_moon_ladder(&c, &mut frost_only);
        let mut pumpkin_only = UnifiedRandom::new(7);
        replay_chosen_tile_head(&c, 210, 25, &mut pumpkin_only);
        pumpkin_only.next_max(7);
        let _ = pumpkin_moon_ladder(&c, &mut pumpkin_only);
        assert_eq!(
            rng.peek(), pumpkin_only.peek(),
            "the pumpkin dispatch replays the pumpkin ladder"
        );
        assert_ne!(
            rng.peek(), frost_only.peek(),
            "the pumpkin dispatch must NOT run the frost ladder"
        );
        // (c) by day the moon arms never draw: the day dispatch's stream is
        // identical with and without the event flags on.
        let mut w_day = moon_world(5, true);
        let c_day_moon = ctx(&w_day, 25.0 * 16.0, true);
        let mut w_plain = World::new("t".into(), 400, 700);
        w_plain.world_surface = 30.0;
        let c_day_plain = ctx(&w_plain, 25.0 * 16.0, true);
        let mut rng_moon = UnifiedRandom::new(7);
        let _ = spawn_npc_at(&c_day_moon, &mut rng_moon, 210, 25 * 16, false, false, false);
        let mut rng_plain = UnifiedRandom::new(7);
        let _ = spawn_npc_at(&c_day_plain, &mut rng_plain, 210, 25 * 16, false, false, false);
        assert_eq!(
            rng_moon.peek(), rng_plain.peek(),
            "by day the moon arms draw nothing — the flags leave the day stream untouched"
        );
    }

    /// DIRTY (watched RED pre-fix): DW-2.1 — with a night pumpkin moon at
    /// wave 2 armed, the ladder's ported picks SPAWN: `spawn_npc_at` returns
    /// `Some(Npc)` of the picked kind at the found tile — the
    /// `SpawnNPC(spawnTileX * 16 + 8, spawnTileY * 16, type)` → `NewNPC`'s
    /// `Bottom = (X, Y)` placement (the moon arm `NPC.cs:3224-3548`,
    /// `NewNPC` `:81749`): the feet on the found tile's top edge, X centred
    /// 8 px into the tile, facing 0 (`NewNPC`'s `direction` ctor default,
    /// `NPC.cs:8390-8394`), full hp.
    /// Wave 2 (`:3544-3553`) is the 326 arm (1/3) falling through to the
    /// scarecrow band `Next(305, 315)` — Splinterling and all ten
    /// Scarecrows, the ported kinds the plan names.
    #[test]
    fn the_pumpkin_wave_spawns_the_ported_kinds_at_the_found_tile() {
        let w = moon_world(2, false);
        let mut c = ctx(&w, 25.0 * 16.0, false);
        c.moon_boss_cap_count = 0.0; // the cap is open
        let (tile_x, tile_y) = (210i32, 25i32 * 16);
        let mut saw_splinterling = 0;
        let mut kinds_seen = std::collections::BTreeSet::new();
        for seed in 1..=200u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let spawn = spawn_npc_at(&c, &mut rng, tile_x, tile_y, false, false, false);
            // The replay (`:5608` the style, `:3544-3553` wave 2's case):
            // Next(3) == 0 picks 326, else the scarecrow Next(10).
            let mut r#ref = UnifiedRandom::new(seed as i32);
            replay_chosen_tile_head(&c, tile_x, tile_y / 16, &mut r#ref);
            let _style = r#ref.next_max(7); // `GetZombieSettings`
            let expect_ty = if r#ref.next_max(3) == 0 {
                326u16
            } else {
                305 + r#ref.next_max(10) as u16
            };
            let kind = NpcKind::moon_wave_kind(expect_ty).expect("a ported wave kind");
            let n = spawn.expect("the ported wave kind must spawn at the found tile");
            assert_eq!(n.kind, kind, "seed {seed}: the wrong kind spawned");
            assert_eq!(
                kind.pumpkin_moon_type(),
                Some(expect_ty),
                "seed {seed}: the u16 → kind map rides the vanilla pick"
            );
            // The `NewNPC` Bottom placement: (spawnTileX * 16 + 8,
            // spawnTileY * 16) is the NPC's bottom-centre.
            let (nw, nh) = kind.size();
            assert_eq!(
                n.x, tile_x as f32 * TILE_PX + 8.0 - nw * 0.5,
                "seed {seed}: the feet sit centred 8 px into the found tile"
            );
            assert_eq!(
                n.y, tile_y as f32 - nh,
                "seed {seed}: the feet stand on the found tile's top edge"
            );
            // `NewNPC` leaves `direction = 0` (`NPC.cs:8390-8394`): the
            // spawn faces 0 (the ctx player sits left of the tile).
            assert_eq!(n.facing, 0, "seed {seed}: the spawn faces 0 (NewNPC)");
            assert_eq!(n.hp, n.max_hp, "seed {seed}: the spawn is at full hp");
            // The stream consumed exactly the replay's draws.
            assert_eq!(
                rng.peek(), r#ref.peek(),
                "seed {seed}: the pumpkin spawn's stream tail is the vanilla draw order"
            );
            if expect_ty == 326 {
                saw_splinterling += 1;
            }
            kinds_seen.insert(expect_ty);
        }
        assert!(
            saw_splinterling > 0,
            "the 1/3 326 arm must hit across 200 seeds"
        );
        assert!(
            kinds_seen.len() >= 8,
            "the scarecrow band must spread across its kinds (saw {})",
            kinds_seen.len()
        );
    }

    /// DW-2.4: the boss cap's live counts feed the trio gate — the feed is
    /// `moon_boss_cap_count` over the LIVE 315/325/327 kinds (the dead weigh
    /// nothing, `NPC.cs:274-283`), and at wave 20 the pumpkin trio sits
    /// wholly inside `!reachedInvasionBossCap` (`:3237-3239`): a reached cap
    /// draws nothing and spawns nothing, an open one spawns the ported boss
    /// kinds at the found tile.
    #[test]
    fn the_boss_cap_live_counts_feed_the_pumpkin_trio_gate() {
        // Two live MourningWoods (3.0 each) + one live Headless Horseman
        // (1.0) + one dead Pumpking: the live read is 7 < 11 — the gate is
        // open, and the dead 327 must not weigh its 5.
        let roster = [
            NpcKind::MourningWood,
            NpcKind::MourningWood,
            NpcKind::HeadlessHorseman,
            NpcKind::Pumpking,
        ];
        let npcs: Vec<Npc> = roster
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let mut n = Npc::new(*k, i as f32 * 32.0, 100.0, 1, 0.0);
                if i < 3 {
                    n.hp = n.max_hp;
                } else {
                    n.hp = 0;
                } // the Pumpking stays dead
                n
            })
            .collect();
        let count = moon_boss_cap_count(&npcs);
        assert_eq!(count, 7.0, "the dead boss weighs nothing");
        assert!(!moon_boss_cap_reached(count), "7 < 11 keeps the gate open");
        let w = moon_world(20, false);
        let mut c = ctx(&w, 25.0 * 16.0, false);
        c.moon_boss_cap_count = count; // the live feed (`npcs.rs:4022`)
        let mut saw = std::collections::BTreeSet::new();
        for seed in 1..=150u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let spawn = spawn_npc_at(&c, &mut rng, 210, 25 * 16, false, false, false);
            let mut r#ref = UnifiedRandom::new(seed as i32);
            replay_chosen_tile_head(&c, 210, 25, &mut r#ref);
            let _style = r#ref.next_max(7); // `GetZombieSettings` (`:5608`)
            // The wave-20 trio (`NPC.cs:3237-3253`): Next(2) == 0 → 327; else
            // Next(3) != 0 → 325; else the 315 arm (`CountNPCS(315) < 3`, no
            // roll — open here, the ctx roster is empty).
            let expect_ty = if r#ref.next_max(2) == 0 {
                327u16
            } else if r#ref.next_max(3) != 0 {
                325
            } else {
                315
            };
            let kind = NpcKind::moon_wave_kind(expect_ty).expect("a ported boss kind");
            let n = spawn.expect("the open gate spawns the ported trio");
            assert_eq!(n.kind, kind, "seed {seed}: the wrong boss kind spawned");
            assert_eq!(
                rng.peek(), r#ref.peek(),
                "seed {seed}: the open-gate stream tail is the vanilla order"
            );
            saw.insert(expect_ty);
        }
        assert_eq!(
            saw,
            [327u16, 325, 315].into_iter().collect(),
            "the trio's three arms must all fire under an open gate"
        );
        // At/over the bound the gate closes: the ladder returns before any
        // draw — the stream holds the style draw and nothing spawns.
        let roster2 = [
            NpcKind::Pumpking,
            NpcKind::Pumpking,
            NpcKind::MourningWood,
            NpcKind::Pumpking,
        ];
        let npcs2: Vec<Npc> = roster2
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let mut n = Npc::new(*k, i as f32 * 32.0, 100.0, 1, 0.0);
                if i < 3 {
                    n.hp = n.max_hp;
                } else {
                    n.hp = 0;
                } // one dead Pumpking
                n
            })
            .collect();
        let count2 = moon_boss_cap_count(&npcs2);
        assert_eq!(count2, 13.0, "10 + 3 live, the dead weighs nothing");
        assert!(moon_boss_cap_reached(count2), "13 >= 11 reaches the cap");
        c.moon_boss_cap_count = count2;
        for seed in 1..=100u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let spawn = spawn_npc_at(&c, &mut rng, 210, 25 * 16, false, false, false);
            assert!(
                spawn.is_none(),
                "seed {seed}: the reached cap spawns nothing"
            );
            let mut r#ref = UnifiedRandom::new(seed as i32);
            replay_chosen_tile_head(&c, 210, 25, &mut r#ref);
            let _style = r#ref.next_max(7); // the head + only the style draws
            assert_eq!(
                rng.peek(), r#ref.peek(),
                "seed {seed}: the reached cap draws nothing beyond the style"
            );
        }
        // The 315 arm's own `CountNPCS(315) < 3` cap (`NPC.cs:3249`): the arm
        // draws no roll, so a seed reaching it with three live Headless
        // Horsemen spawns nothing; two live ones still spawn 315.
        c.moon_boss_cap_count = 0.0; // reopen the boss cap: isolate the per-arm caps
        let arm_seed = (1..=500u64)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s as i32);
                replay_chosen_tile_head(&c, 210, 25, &mut r);
                let _ = r.next_max(7); // `GetZombieSettings` (`:5608`)
                r.next_max(2) != 0 && r.next_max(3) == 0
            })
            .expect("a seed reaching the 315 arm");
        let three_315 = [315u16, 315, 315];
        let mut closed315_c = c;
        closed315_c.moon_npc_counts = &three_315;
        let mut closed315_rng = UnifiedRandom::new(arm_seed as i32);
        assert!(
            spawn_npc_at(&closed315_c, &mut closed315_rng, 210, 25 * 16, false, false, false)
                .is_none(),
            "three live Headless Horsemen close the 315 arm"
        );
        let mut arm_ref = UnifiedRandom::new(arm_seed as i32);
        replay_chosen_tile_head(&closed315_c, 210, 25, &mut arm_ref);
        let _style = arm_ref.next_max(7);
        let _n2 = arm_ref.next_max(2);
        let _n3 = arm_ref.next_max(3); // the 325 roll is still drawn (`:3245`)
        assert_eq!(
            closed315_rng.peek(), arm_ref.peek(),
            "both trio rolls were still drawn behind the closed 315 cap"
        );
        let two_315 = [315u16, 315];
        let mut open315_c = c;
        open315_c.moon_npc_counts = &two_315;
        let mut open315_rng = UnifiedRandom::new(arm_seed as i32);
        let open315_spawn =
            spawn_npc_at(&open315_c, &mut open315_rng, 210, 25 * 16, false, false, false)
                .expect("two live 315 keep the arm open");
        assert_eq!(
            open315_spawn.kind,
            NpcKind::moon_wave_kind(315).expect("315 is a ported wave kind"),
            "the open count lets the 315 arm fire"
        );
        assert_eq!(
            open315_rng.peek(), closed315_rng.peek(),
            "the 315 arm draws no roll: same stream with the cap open or closed"
        );
        // The 325 arm's own `CountNPCS(325) < 2` cap (`NPC.cs:3245`): the arm
        // fires on `Next(3) != 0`, so drive the production ladder at wave 20:
        // a seed whose Next(2) misses and whose Next(3) is non-zero reaches
        // it. Open roster → 325; two live MourningWoods close the arm while
        // its roll is still drawn (the C# `&&` order) and the chain falls
        // through to 315.
        let hit_seed = (1..=500u64)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s as i32);
                replay_chosen_tile_head(&c, 210, 25, &mut r);
                let _ = r.next_max(7); // `GetZombieSettings` (`:5608`)
                r.next_max(2) != 0 && r.next_max(3) != 0
            })
            .expect("a seed reaching the open 325 arm");
        let mut open325_c = c;
        open325_c.moon_npc_counts = &[];
        let mut open325_rng = UnifiedRandom::new(hit_seed as i32);
        let open325_spawn =
            spawn_npc_at(&open325_c, &mut open325_rng, 210, 25 * 16, false, false, false)
                .expect("the open 325 cap spawns the arm");
        assert_eq!(
            open325_spawn.kind,
            NpcKind::moon_wave_kind(325).expect("325 is a ported wave kind"),
            "the open count lets the Next(3) != 0 325 arm fire"
        );
        let two_325 = [325u16, 325];
        let mut closed325_c = c;
        closed325_c.moon_npc_counts = &two_325;
        let mut closed325_rng = UnifiedRandom::new(hit_seed as i32);
        let closed325_spawn =
            spawn_npc_at(&closed325_c, &mut closed325_rng, 210, 25 * 16, false, false, false)
                .expect("the closed 325 arm falls through to 315");
        assert_eq!(
            closed325_spawn.kind,
            NpcKind::moon_wave_kind(315).expect("315 is a ported wave kind"),
            "two live MourningWoods close the 325 arm and the chain lands on 315"
        );
        assert_eq!(
            closed325_rng.peek(), open325_rng.peek(),
            "both Next(2) and Next(3) were still drawn behind the closed cap (the C# &&)"
        );
    }

    #[test]
    fn day_cycle_zombie_spawn_gate() {
        // `NPC.cs:4209` is the surface day/night fork: while `Main.dayTime`
        // runs the day ladder and the night ladder (`:4520-4810`, the zombie
        // fallthrough) is unreachable, so no zombie may appear by day. At
        // night the same column does produce one, and the night gate itself
        // multiplies the rate x0.6 and the cap x1.3 (`:536-537`).
        let w = ground_tall();
        let night = ctx(&w, 295.0 * 16.0, false);
        let day = ctx(&w, 295.0 * 16.0, true);
        let (mut day_zombies, mut night_zombies, mut day_slimes) = (0, 0, 0);
        for seed in 1..2000u64 {
            match outcome(&day, seed) {
                Some((NpcKind::Zombie, _)) => day_zombies += 1,
                Some((NpcKind::Slime, _)) => day_slimes += 1,
                _ => {}
            }
            if matches!(outcome(&night, seed), Some((NpcKind::Zombie, _))) {
                night_zombies += 1;
            }
        }
        assert_eq!(day_zombies, 0, "no zombie may spawn by day");
        assert!(day_slimes > 0, "the day ladder's slime arm still runs");
        assert!(night_zombies > 0, "the night ladder does spawn zombies");
        // The gate's own numbers: 600/5 -> 360 and (float)6.5 -> 6.
        let rate = get_spawn_rate(&night, &mut UnifiedRandom::new(1));
        assert_eq!((rate.spawn_rate, rate.max_spawns), (360, 6));
        let rate = get_spawn_rate(&day, &mut UnifiedRandom::new(1));
        assert_eq!((rate.spawn_rate, rate.max_spawns), (600, 5));
    }

    // ---- W4-f32: the spawner's luck consumers (`ctx.luck`, NPC.cs:369) ----

    #[test]
    fn f32_spawn_rate_luck_tail_is_a_no_draw_at_zero_and_positive_luck() {
        // `NPC.cs:924-928` + `Luck.cs:53-60`: RollOnlyBadLuckExtreme returns
        // -1 WITHOUT a draw when luck >= 0 — the town-block stream and the
        // rate/cap pair are byte-identical to the pre-luck port.
        let w = ground();
        let mut zero = ctx(&w, 20.0 * 16.0, true);
        zero.town_npcs = 1; // enter the town block (a draw-taking arm)
        let mut positive = zero;
        positive.luck = 0.9;
        let mut a = UnifiedRandom::new(7);
        let mut b = UnifiedRandom::new(7);
        let ra = get_spawn_rate(&zero, &mut a);
        let rb = get_spawn_rate(&positive, &mut b);
        assert_eq!((ra.spawn_rate, ra.max_spawns), (rb.spawn_rate, rb.max_spawns));
        assert_eq!(a, b, "luck >= 0 consumes nothing extra in the tail");
    }

    #[test]
    fn f32_spawn_rate_bad_luck_shrinks_rate_and_grows_cap() {
        // Luck -1.0: the gate NextFloat < 1.0 always hits, then
        // Next(50/10) = Next(5); a seed whose Next(5) is 0 takes the tail:
        // rate x0.85 (float cast), cap x1.15 (float cast) — `:926-927`.
        let w = ground();
        let mut c = ctx(&w, 20.0 * 16.0, true);
        c.town_npcs = 1;
        c.luck = -1.0;
        // Find a seed whose town-block draws leave Next(5) == 0 next AND
        // leave spawnFriendly clear (the tail's `!spawnFriendly` gate).
        let mut hit = None;
        for seed in 0..500i32 {
            let mut probe = UnifiedRandom::new(seed as i32);
            let base = get_spawn_rate(&{
                let mut z = c;
                z.luck = 0.0;
                z
            }, &mut probe);
            if base.spawn_friendly {
                continue;
            }
            // After the town block the tail's draws are NextFloat, Next(5).
            let mut tail = probe.clone();
            let _gate = tail.next_float();
            if tail.next_max(5) == 0 {
                hit = Some((seed, base));
                break;
            }
        }
        let (seed, base) = hit.expect("a seed with Next(5) == 0");
        let mut rng = UnifiedRandom::new(seed as i32);
        let r = get_spawn_rate(&c, &mut rng);
        assert_eq!(r.spawn_rate, (base.spawn_rate as f32 * 0.85) as i32);
        assert_eq!(r.max_spawns, (base.max_spawns as f32 * 1.15) as i32);
    }

    #[test]
    fn f32_spawn_rate_luck_tail_skipped_when_spawn_friendly() {
        // `:924`: `!this.spawnFriendly` gates the tail — with the friendly
        // latch set even luck -1.0 draws NOTHING (the && short-circuit).
        let w = ground();
        let mut c = ctx(&w, 20.0 * 16.0, true);
        // town_npcs >= 3 off-underworld: the else arm sets spawnFriendly
        // without a draw (`:916-920`, expert constants-off).
        c.town_npcs = 3;
        c.luck = -1.0;
        let mut zero = c;
        zero.luck = 0.0;
        let mut a = UnifiedRandom::new(11);
        let mut b = UnifiedRandom::new(11);
        let ra = get_spawn_rate(&zero, &mut a);
        let rb = get_spawn_rate(&c, &mut b);
        assert!(rb.spawn_friendly);
        assert_eq!((ra.spawn_rate, ra.max_spawns), (rb.spawn_rate, rb.max_spawns));
        assert_eq!(a, b, "the friendly latch short-circuits the luck tail");
    }

    #[test]
    fn the_bad_luck_tail_runs_outside_the_town_gate() {
        // `NPC.cs:925` sits AFTER the town-NPC gate closes (`:924`), so an
        // invasion tick rolls it too. The pre-fix port nested the tail
        // inside the gate: no RollOnlyBadLuckExtreme, no ×0.85/×1.15.
        let w = ground();
        let mut plain = ctx(&w, 25.0 * 16.0, true);
        plain.invaders = true;
        let base = get_spawn_rate(&plain, &mut UnifiedRandom::new(1));
        assert_eq!((base.spawn_rate, base.max_spawns), (20, 11));
        let mut unlucky = plain;
        unlucky.luck = -1.0;
        // Luck -1.0: the gate NextFloat < 1.0 always hits, then Next(5).
        let seed = (0..500i32)
            .find(|&s| {
                let mut probe = UnifiedRandom::new(s);
                let _ = probe.next_float();
                probe.next_max(5) == 0
            })
            .expect("a seed whose Next(5) is 0");
        let r = get_spawn_rate(&unlucky, &mut UnifiedRandom::new(seed));
        assert_eq!(r.spawn_rate, (20.0f32 * 0.85) as i32);
        assert_eq!(r.max_spawns, (11.0f32 * 1.15) as i32);
    }

    #[test]
    fn f32_pinky_promotion_is_the_luck_double_roll() {
        // `NPC.cs:5257` through `Luck.RollLuck(180)` (`Luck.cs:5-16`): at
        // luck 1.0 the gate always hits and the range SHRINKS to
        // Next(Next(90, 180)) — three draws (NextFloat, Next(90,180),
        // Next(inner)); at luck 0 it is the single plain Next(180)
        // (byte-identical to the pre-luck port).
        let w = ground_tall(); // width 400, spawn_x 200
        let mut lucky = ctx(&w, 20.0 * 16.0, true);
        lucky.luck = 1.0;
        let plain = ctx(&w, 20.0 * 16.0, true);
        // The Blue pick needs dist >= 200 from spawn_x — x 0 is exactly
        // 200 away, so the 1/3 green roll's miss lands Blue (the 1/10
        // purple arm needs dist > 400, unreachable here).
        let mut probe_seed = None;
        for seed in 0..2000i32 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(npc) = spawn_basic_slime(&plain, &mut rng, 0, true) {
                if npc.slime == SlimeVariant::Blue {
                    probe_seed = Some(seed);
                    break;
                }
            }
        }
        let seed = probe_seed.expect("a Blue pick in the sweep");
        let mut a = UnifiedRandom::new(seed as i32);
        let mut b = UnifiedRandom::new(seed as i32);
        let na = spawn_basic_slime(&plain, &mut a, 0, true).unwrap();
        let nb = spawn_basic_slime(&lucky, &mut b, 0, true).unwrap();
        assert_eq!(na.slime, SlimeVariant::Blue);
        assert!(matches!(nb.slime, SlimeVariant::Blue | SlimeVariant::Pinky));
        // The promotion draw SHAPES, pinned directly on the engine:
        let mut t0 = UnifiedRandom::new(9);
        let r0 = tr_core::loot::roll_luck(&mut t0, 0.0, 180);
        let mut t0b = UnifiedRandom::new(9);
        assert_eq!(r0, t0b.next_max(180));
        assert_eq!(t0, t0b, "luck 0 == plain Next(180), one draw");
        let mut t1 = UnifiedRandom::new(9);
        let r1 = tr_core::loot::roll_luck(&mut t1, 1.0, 180);
        let mut t1b = UnifiedRandom::new(9);
        let _gate = t1b.next_float();
        let inner = t1b.next_range(90, 180);
        assert_eq!(r1, t1b.next_range(0, inner));
        assert_eq!(t1, t1b, "luck 1 == the three-draw shrunk shape");
        assert!(r1 < 180);
        // One vs three promotion draws: the twin streams diverge.
        assert_ne!(a, b, "the luck feeds change the promotion draw shape");
    }

    #[test]
    fn c21535_anniversary_golden_slime_overrides_pinky() {
        // `NPC.cs:5255-5265`: on tenth-anniversary worlds the second
        // `RollLuck(180)` sets `Type = 667` (Golden Slime), overriding the
        // `-4` Pinky from the first roll. The pre-fix port consumed the roll
        // and kept the slime variant. Seed: `Next(3) == 0` (Green pick) and
        // both `Next(180)` draws zero (luck 0 == plain `Next(180)`).
        let seed = (0..500_000i32)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                r.next_max(3) == 0 && r.next_max(180) == 0 && r.next_max(180) == 0
            })
            .expect("a seed with Next(3)=0 and both Next(180)=0");
        let w = ground_tall();
        let plain = ctx(&w, 20.0 * 16.0, true);
        let mut rng = UnifiedRandom::new(seed);
        let base = spawn_basic_slime(&plain, &mut rng, 0, true).unwrap();
        assert_eq!(
            base.slime,
            SlimeVariant::Pinky,
            "the first RollLuck(180) promotes to Pinky"
        );
        let mut w_anniv = ground_tall();
        w_anniv
            .seeds
            .insert(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        let anniv = ctx(&w_anniv, 20.0 * 16.0, true);
        let mut rng = UnifiedRandom::new(seed);
        let npc = spawn_basic_slime(&anniv, &mut rng, 0, true).unwrap();
        assert_eq!(npc.kind, NpcKind::GoldenSlime);
        assert_eq!(npc.kind.cs_id(), 667);
        let (gw, gh) = NpcKind::GoldenSlime.size();
        assert_eq!(npc.x, 8.0 - gw * 0.5);
        assert_eq!(npc.y, 300.0 * TILE_PX - gh);
        assert_eq!(npc.hp, npc.max_hp);
        assert_eq!(npc.facing, 0, "NewNPC leaves direction 0 (`NPC.cs:8390-8394`)");
    }
    // ---- W4-c38: the moon-roster re-verification witnesses ----

    /// The pumpkin wave-4 quirk (`NPC.cs:3520-3533`): the leading arm rolls
    /// `Next(8) == 0 && !AnyNPCs(325)` but SPAWNS 330 — the cap counts the
    /// GATE kind 325, not the spawned 330 (the pre-fix port counted the
    /// wrong family through `moon_chain`'s generic count-by-kind).
    #[test]
    fn the_pumpkin_wave_4_gate_counts_325_not_the_spawned_330() {
        let w = moon_world(4, false);
        let mut c = ctx(&w, 25.0 * 16.0, false);
        // A seed whose first ladder roll (Next(8)) hits.
        let hit_seed = (1..=100u64)
            .find(|&s| UnifiedRandom::new(s as i32).next_max(8) == 0)
            .unwrap();
        // (a) One live Mourning Wood (325) closes the gate — the roll still
        // draws, the chain advances (the vanilla `&&` order), the second
        // arm's Next(2) decides 326 vs the scarecrow band.
        let roster = [325u16];
        c.moon_npc_counts = &roster;
        let mut rng = UnifiedRandom::new(hit_seed as i32);
        let picked = pumpkin_moon_ladder(&c, &mut rng).1;
        let mut r#ref = UnifiedRandom::new(hit_seed as i32);
        let _gate = r#ref.next_max(8); // drawn behind the closed gate
        let expect = if r#ref.next_max(2) == 0 {
            Some(326u16)
        } else {
            Some(305 + r#ref.next_max(10) as u16)
        };
        assert_eq!(picked, expect, "the closed 325 gate suppresses the 330 arm");
        assert_ne!(picked, Some(330), "one live 325 refuses the arm");
        assert_eq!(rng.peek(), r#ref.peek(), "the stream replays the C# order");
        // (b) A live Poltergeist (330) does NOT close the gate — the count
        // reads 325, so the arm still fires and spawns 330.
        let roster2 = [330u16];
        c.moon_npc_counts = &roster2;
        let mut rng2 = UnifiedRandom::new(hit_seed as i32);
        assert_eq!(
            pumpkin_moon_ladder(&c, &mut rng2).1,
            Some(330),
            "a live 330 leaves the !AnyNPCs(325) gate open"
        );
        let mut ref2 = UnifiedRandom::new(hit_seed as i32);
        let _ = ref2.next_max(8);
        assert_eq!(rng2.peek(), ref2.peek(), "the hit consumes only its Next(8)");
        // (c) The open gate fires 330 on the same seed.
        c.moon_npc_counts = &[];
        let mut rng3 = UnifiedRandom::new(hit_seed as i32);
        assert_eq!(pumpkin_moon_ladder(&c, &mut rng3).1, Some(330));
    }

    /// The separate-327 quirk (`NPC.cs:3272-3289`/`:3290-3311`/`:3334-3355`/
    /// `:3356-3385`, cases 18/17/15/14): the leading 327 `if` is its own
    /// statement — its roll ALWAYS draws, and when it fires the chain after it
    /// still spawns a second NPC in the same attempt (327 first, then the
    /// chain's pick; `pumpkin_327_chain` returns both). The stream stays 1:1
    /// with BOTH rolls consumed and both spawns are placed.
    #[test]
    fn the_pumpkin_327_lead_draws_even_when_it_fires() {
        // Case 18: Next(7)==0 && CountNPCS(327)<2 → 327, then the chain
        // Next(7) 325 / Next(7) 315 / else 330 — all rolls drawn and both
        // spawns placed: the lead 327 rides `extras` ahead of the chain pick.
        // The seed is chosen on the ACTUAL lead roll (after the chosen-tile
        // head and the GetZombieSettings style roll), not the seed's first draw.
        let w = moon_world(18, false);
        let c = ctx(&w, 25.0 * 16.0, false);
        let hit_seed = (1..=500u64)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s as i32);
                replay_chosen_tile_head(&c, 210, 25, &mut r);
                let _style = r.next_max(7);
                r.next_max(7) == 0
            })
            .unwrap();
        let mut rng = UnifiedRandom::new(hit_seed as i32);
        let mut extras = Vec::new();
        let primary = spawn_npc_at_extras(
            &c, &mut rng, 210, 25 * 16, false, false, false, &mut extras,
        )
        .expect("the chain spawns behind the fired 327");
        let mut r#ref = UnifiedRandom::new(hit_seed as i32);
        replay_chosen_tile_head(&c, 210, 25, &mut r#ref);
        let _style = r#ref.next_max(7); // `GetZombieSettings` (`NPC.cs:5608`)
        let _lead = r#ref.next_max(7); // the 327 arm — fired
        let n325 = r#ref.next_max(7); // the chain STILL draws (`:3277`)
        let chain_ty = if n325 == 0 {
            325u16
        } else if r#ref.next_max(7) == 0 {
            315u16
        } else {
            330u16
        };
        let lead_kind = NpcKind::moon_wave_kind(327).expect("327 is a ported wave kind");
        let chain_kind = NpcKind::moon_wave_kind(chain_ty).expect("a ported wave kind");
        assert_eq!(extras.len(), 1, "the lead 327 spawns in the same attempt");
        assert_eq!(extras[0].kind, lead_kind, "the lead 327 spawns first");
        assert_eq!(primary.kind, chain_kind, "the chain pick spawns second");
        assert_eq!(
            rng.peek(), r#ref.peek(),
            "the fired 327 lead does not skip the chain's rolls"
        );
        // A seed sweep: the full stream (lead + chain) replays per seed, and
        // a lead hit always spawns 327 plus the chain kind.
        for seed in 1..=100u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut extras = Vec::new();
            let primary = spawn_npc_at_extras(
                &c, &mut rng, 210, 25 * 16, false, false, false, &mut extras,
            )
            .expect("case 18 always spawns the chain pick");
            let mut r#ref = UnifiedRandom::new(seed as i32);
            replay_chosen_tile_head(&c, 210, 25, &mut r#ref);
            let _style = r#ref.next_max(7);
            let lead = r#ref.next_max(7);
            let n325 = r#ref.next_max(7);
            let chain_ty = if n325 == 0 {
                325u16
            } else if r#ref.next_max(7) == 0 {
                315u16
            } else {
                330u16
            };
            assert_eq!(rng.peek(), r#ref.peek(), "seed {seed}: head + lead + chain");
            let chain_kind = NpcKind::moon_wave_kind(chain_ty).expect("a ported wave kind");
            if lead == 0 {
                assert_eq!(extras.len(), 1, "seed {seed}: the lead 327 also spawns");
                assert_eq!(extras[0].kind, lead_kind, "seed {seed}: 327 leads");
                assert_eq!(primary.kind, chain_kind, "seed {seed}: chain kind");
            } else {
                assert!(extras.is_empty(), "seed {seed}: no lead 327 on a miss");
                assert_eq!(primary.kind, chain_kind, "seed {seed}: chain only");
            }
        }
    }

    /// The frost wave-14 chain (`NPC.cs:2968-2985`) has NO final `else`:
    /// when all four arms miss their rolls the C# spawns nothing — and the
    /// stream holds exactly the four Next(10)/Next(10)/Next(10)/Next(3).
    #[test]
    fn the_frost_wave_14_all_miss_spawns_nothing() {
        let w = moon_world(14, true);
        let c = ctx(&w, 25.0 * 16.0, false);
        let mut saw_none = 0;
        for seed in 1..=200u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let picked = frost_moon_ladder(&c, &mut rng);
            let mut r#ref = UnifiedRandom::new(seed as i32);
            let head = r#ref.next_max(30); // the 341 head (`:2817`)
            let expect = if head == 0 {
                Some(341u16)
            } else {
                let a = r#ref.next_max(10); // 345 (`:2969`)
                if a == 0 {
                    Some(345)
                } else {
                    let b = r#ref.next_max(10); // 346 (`:2973`)
                    if b == 0 {
                        Some(346)
                    } else {
                        let d = r#ref.next_max(10); // 344 (`:2977`)
                        if d == 0 {
                            Some(344)
                        } else if r#ref.next_max(3) == 0 {
                            Some(343) // `:2981`
                        } else {
                            None // the missing `else` (`:2985` break)
                        }
                    }
                }
            };
            assert_eq!(picked, expect, "seed {seed}: the wave-14 chain");
            if expect.is_none() {
                saw_none += 1;
            }
            assert_eq!(rng.peek(), r#ref.peek(), "seed {seed}: the draw order");
        }
        assert!(saw_none > 0, "the all-miss no-spawn outcome must occur");
    }

    /// The frost wave-12 fallback (`NPC.cs:3029-3032`, case 12 at
    /// `:3012-3033`): the final `else` spawns `Main.rand.Next(338, 341)` —
    /// the DRAW ITSELF is the type (338/339/340 the Gingerbread family),
    /// one extra slot consumed.
    #[test]
    fn the_frost_wave_12_fallback_draw_is_the_gingerbread_type() {
        let w = moon_world(12, true);
        let c = ctx(&w, 25.0 * 16.0, false);
        let mut band = std::collections::BTreeSet::new();
        for seed in 1..=300u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let picked = frost_moon_ladder(&c, &mut rng);
            let mut r#ref = UnifiedRandom::new(seed as i32);
            let head = r#ref.next_max(30);
            let expect = if head == 0 {
                Some(341u16)
            } else if r#ref.next_max(10) == 0 {
                Some(345) // `:3013`
            } else if r#ref.next_max(10) == 0 {
                Some(344) // `:3017`
            } else if r#ref.next_max(8) == 0 {
                Some(343) // `:3021`
            } else if r#ref.next_max(3) == 0 {
                Some(342) // `:3025`
            } else {
                Some(338 + r#ref.next_max(3) as u16) // `:3031`
            };
            assert_eq!(picked, expect, "seed {seed}: the wave-12 chain");
            assert_eq!(rng.peek(), r#ref.peek(), "seed {seed}: the draw order");
            if let Some(ty @ 338..=340) = picked {
                band.insert(ty);
            }
        }
        assert_eq!(
            band,
            [338u16, 339, 340].into_iter().collect(),
            "the Next(338, 341) band spreads across its three kinds"
        );
    }

    /// The bound-goblin luck roll (`NPC.cs:2094`): at luck 0 the arm's roll
    /// is the plain Next(20); at luck 1.0 it is the three-draw shrunk shape.
    #[test]
    fn f32_bound_goblin_roll_rides_luck() {
        // `NPC.cs:2094-2097`: downedGoblins && RollLuck(20) == 0 — at luck 0 the
        // arm's roll is the plain Next(20) (byte-identical to the pre-luck
        // port); at luck 1.0 it is the three-draw shrunk shape. Pin both
        // on the same post-ladder stream state: find a seed where the
        // plain arm MISSES, replay the arm's draws, and compare.
        let mut w = ground();
        w.rock_layer = 40.0;
        // c1154 B4 moved the bound-goblin draw behind `downedGoblins`
        // (`NPC.cs:2094`): the roll only exists once the invasion is down.
        w.downed_goblins = true;
        let mut lucky = ctx(&w, 100.0 * 16.0, true);
        lucky.bound_goblin_ok = true;
        lucky.luck = 1.0;
        let mut plain = lucky;
        plain.luck = 0.0;
        // The arm fires on some seed at luck 0 (the plain cadence).
        let mut fired = false;
        for seed in 0..3000i32 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(npc) = spawn_npc_at(&plain, &mut rng, 30, 100 * 16, false, false, false) {
                if npc.kind == NpcKind::BoundGoblin {
                    fired = true;
                    // The twin at luck 1.0 consumes a different shape.
                    let mut lucky_rng = UnifiedRandom::new(seed as i32);
                    let _ = spawn_npc_at(&lucky, &mut lucky_rng, 30, 100 * 16, false, false, false);
                    assert_ne!(rng, lucky_rng, "the luck feed changes the roll shape");
                    break;
                }
            }
        }
        assert!(fired, "the plain cadence still spawns the bound goblin");
        // The roll shapes themselves (the engine pin):
        let mut a = UnifiedRandom::new(9);
        let r0 = tr_core::loot::roll_luck(&mut a, 0.0, 20);
        let mut b = UnifiedRandom::new(9);
        assert_eq!(r0, b.next_max(20));
        assert_eq!(a, b, "luck 0 == plain Next(20)");
        let mut c = UnifiedRandom::new(9);
        let r1 = tr_core::loot::roll_luck(&mut c, 1.0, 20);
        let mut d = UnifiedRandom::new(9);
        let _gate = d.next_float();
        let inner = d.next_range(10, 20);
        assert_eq!(r1, d.next_range(0, inner));
        assert_eq!(c, d, "luck 1 == the shrunk three-draw shape");
    }

    /// The blood-moon bad-luck roll (`NPC.cs:4630/4635`): negative luck
    /// replaces Next(300) with Next(Next(150, 300)).
    #[test]
    fn f32_blood_moon_bad_luck_roll_shrinks_at_negative_luck() {
        // `NPC.cs:4630/4635`: RollOnlyBadLuck(300) — negative luck replaces
        // Next(300) with Next(Next(150, 300)); at luck 0 the stream is the
        // plain Next(300) (byte-identical to the pre-luck port).
        let mut a = UnifiedRandom::new(5);
        let mut b = UnifiedRandom::new(5);
        let zero = tr_core::loot::roll_only_bad_luck(&mut a, 0.0, 300);
        let plain = b.next_max(300);
        assert_eq!(zero, plain, "luck 0 degenerates to the plain roll");
        assert_eq!(a, b, "and consumes exactly one draw");
        // Luck -1.0: gate hits, inner Next(150, 300), outer Next(inner).
        let mut c = UnifiedRandom::new(5);
        let bad = tr_core::loot::roll_only_bad_luck(&mut c, -1.0, 300);
        let mut d = UnifiedRandom::new(5);
        // `Luck.RollOnlyBadLuck` (GameContent/Luck.cs:31-38) draws the gate FIRST:
        // `if (luck < 0f && Main.rand.NextFloat() < 0f - luck)`.
        let _gate = d.next_float();
        let inner = d.next_range(150, 300);
        let want = d.next_range(0, inner);
        assert_eq!(bad, want);
        assert_eq!(c, d);
    }

    // ---- W4-c40: the sandstorm desert override (written, NOT run) ----

    /// A desert world: a 400x700 world with a deep sand mass (kind 53)
    /// from row 300 down — the sandstone check's 8-row × 9-column scan
    /// passes everywhere on the surface.
    fn desert_world() -> World {
        let mut w = World::new("t".into(), 400, 700);
        for x in 0..400 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 53, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.spawn_x = 200;
        w.spawn_y = 296;
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    fn storm_ctx(w: &World, hard: bool, boss1: bool) -> SpawnContext<'_> {
        let mut c = ctx(w, 295.0 * 16.0, true);
        c.sandstorm_happening = true;
        c.flags.zone_sandstorm = true;
        c.flags.hard_mode = hard;
        c.downed_boss1 = boss1;
        c
    }

    /// `NPC.cs:5471-5510`: the sandstone scan counts the centre + up to 4
    /// each side over 8 rows; a full sand mass counts 8×9 = 72 ≥ 40. A
    /// 4-wide column strip counts 8×(1+3+0)... the scan breaks per side:
    /// centre + right-until-gap + left-until-gap. Pin the boundary: a
    /// 5-wide strip (centre ±2) counts 8×5 = 40 — exactly the threshold.
    #[test]
    fn w4_c40_the_sandstone_check_counts_the_connected_mass() {
        let w = desert_world();
        assert!(spawning_sandstone_check(&w, 200, 300));
        // A single-column sand pillar: 8 rows × 1 = 8 < 40.
        let mut w2 = World::new("t".into(), 400, 700);
        for y in 300..700 {
            let i = w2.index(200, y);
            w2.tiles[i] = Tile { kind: 53, ..Default::default() };
            w2.tiles[i].flags |= FLAG_ACTIVE;
        }
        assert!(!spawning_sandstone_check(&w2, 200, 300));
        // A 5-wide strip: 8 × 5 = 40 — passes (the `>= 40` boundary).
        let mut w3 = World::new("t".into(), 400, 700);
        for x in 198..203 {
            for y in 300..700 {
                let i = w3.index(x, y);
                w3.tiles[i] = Tile { kind: 53, ..Default::default() };
                w3.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        assert!(spawning_sandstone_check(&w3, 200, 300));
        // 4-wide (198..202): the scan from 200 counts centre + 1 right +
        // 2 left = 4/row → 32 < 40.
        let mut w4 = World::new("t".into(), 400, 700);
        for x in 198..202 {
            for y in 300..700 {
                let i = w4.index(x, y);
                w4.tiles[i] = Tile { kind: 53, ..Default::default() };
                w4.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        assert!(!spawning_sandstone_check(&w4, 200, 300));
        // The border refusal (InWorld 10).
        assert!(!spawning_sandstone_check(&w, 5, 300));
        // Non-sand floor (the dirt world) never passes.
        let g = ground_tall();
        assert!(!spawning_sandstone_check(&g, 200, 300));
    }

    /// `NPC.cs:3959-3975`: the pre-hardmode ladder replays the two-Next(2)
    /// chain — 546 on the first hit, 61 on the second, 69 on the double
    /// miss — and the stream position matches the C# reference per seed.
    #[test]
    fn w4_c40_the_pre_hardmode_desert_ladder_replays_the_roll_order() {
        let w = desert_world();
        let c = storm_ctx(&w, false, false);
        for seed in 1..=300u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let got = sandstorm_desert_pick(&c, &mut rng, 53, false, 200, 300 * 16);
            let mut r#ref = UnifiedRandom::new(seed as i32);
            let want = if r#ref.next_max(2) == 0 {
                546
            } else if r#ref.next_max(2) == 0 {
                61
            } else {
                69
            };
            assert_eq!(got, Some((want, 300 * 16)), "seed {seed}");
            assert_eq!(rng.peek(), r#ref.peek(), "seed {seed}: stream position");
        }
    }

    /// `NPC.cs:3976-4028`: the hardmode chain — the 541 uniqueness gate,
    /// the 510 noWorms+cap gate (+10 tiles), the sandshark conversion
    /// swaps, the four mummy Next(3) rows, and the 546/580/581 tail. The
    /// reference replay mirrors every conditional draw.
    #[test]
    fn w4_c40_the_hardmode_desert_ladder_replays_the_roll_order() {
        let w = desert_world();
        let c = storm_ctx(&w, true, true);
        for seed in 1..=400u64 {
            for no_worms in [false, true] {
                let mut rng = UnifiedRandom::new(seed as i32);
                let got = sandstorm_desert_pick(&c, &mut rng, 53, no_worms, 200, 300 * 16);
                let mut r#ref = UnifiedRandom::new(seed as i32);
                // The C# chain on tile 53 (plain sand, no conversion):
                let want = if r#ref.next_max(20) == 0 {
                    Some((541u16, 300 * 16)) // count(541)==0 (empty roster)
                } else if !no_worms && r#ref.next_max(3) == 0 {
                    Some((510, 300 * 16 + 160)) // count(510)<4, +10 tiles
                } else if !no_worms && r#ref.next_max(2) == 0 {
                    Some((542, 300 * 16)) // plain sand — no swap
                } else if r#ref.next_max(3) == 0 {
                    Some((78, 300 * 16)) // tile 53's mummy row
                } else if r#ref.next_max(2) == 0 {
                    Some((546, 300 * 16))
                } else if r#ref.next_max(2) == 0 {
                    Some((580, 300 * 16))
                } else {
                    Some((581, 300 * 16))
                };
                assert_eq!(got, want, "seed {seed} no_worms={no_worms}");
                assert_eq!(rng.peek(), r#ref.peek(), "seed {seed}: stream position");
            }
        }
    }

    /// The closed gates suppress their arms but still draw (the C# `&&`
    /// order): a live 541 blocks the elemental arm, four 510s block the
    /// splicer, noWorms blocks both worm arms — the chain advances.
    #[test]
    fn w4_c40_the_closed_roster_gates_advance_the_chain() {
        let w = desert_world();
        let mut c = storm_ctx(&w, true, true);
        let roster: Vec<u16> = vec![541, 510, 510, 510, 510];
        c.moon_npc_counts = &roster;
        // Find a seed whose Next(20) hits: with the 541 alive the arm is
        // suppressed and the chain draws the Next(3) splicer gate too.
        let hit = (1..=200u64)
            .find(|&s| UnifiedRandom::new(s as i32).next_max(20) == 0)
            .unwrap();
        let mut rng = UnifiedRandom::new(hit as i32);
        let got = sandstorm_desert_pick(&c, &mut rng, 53, false, 200, 300 * 16);
        let mut r#ref = UnifiedRandom::new(hit as i32);
        let _ = r#ref.next_max(20); // drawn, suppressed (541 alive)
        // `NPC.cs:3980`: !noWorms && Next(3) draws, but CountNPCS(510)<4 is
        // false (four 510s alive), so the arm is skipped even on Next(3)==0.
        let _ = r#ref.next_max(3);
        // `NPC.cs:3984`: the NEXT else-if draws Next(2) UNCONDITIONALLY when
        // hardMode && !noWorms — whether Next(3) hit or not.
        let expect = if r#ref.next_max(2) == 0 {
            542u16 // the sandshark swap on plain sand 53 (`:3986-3999`)
        } else if r#ref.next_max(3) == 0 {
            78u16 // tile 53's mummy row (`:4001`)
        } else if r#ref.next_max(2) == 0 {
            546u16 // `:4017`
        } else if r#ref.next_max(2) == 0 {
            580u16 // `:4021`
        } else {
            581u16 // `:4027`
        };
        assert_ne!(expect, 541, "the uniqueness gate holds");
        assert_ne!(expect, 510, "the 4-cap holds");
        assert_eq!(
            got,
            Some((expect, 300 * 16)),
            "the chain advances past the closed 541/510 gates"
        );
        assert_eq!(
            rng.peek(),
            r#ref.peek(),
            "the closed gates keep the C# draw order (Next(3) then Next(2))"
        );
    }

    /// `NPC.cs:3984-4000`: the sandshark conversion swaps — a corrupt
    /// sand tile (112 is ebonsand; the Conversion.Sand set carries it)
    /// takes 543, crimson (234) 544, hallow (116) 545. The mummy rows
    /// then never fire on those tiles (the shark arm precedes them).
    #[test]
    fn w4_c40_the_sandshark_takes_the_tile_conversion() {
        let mut w = desert_world();
        // Recolour the whole mass per case so the sandstone check passes.
        for (kind, want) in [(112u16, 543u16), (234, 544), (116, 545)] {
            for x in 0..400 {
                for y in 300..700 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = kind;
                }
            }
            let c = storm_ctx(&w, true, true);
            // Find a seed reaching the shark arm: Next(20) miss, Next(3)
            // miss, Next(2) hit.
            let hit = (1..=500u64)
                .find(|&s| {
                    let mut r = UnifiedRandom::new(s as i32);
                    r.next_max(20) != 0 && r.next_max(3) != 0 && r.next_max(2) == 0
                })
                .unwrap();
            let mut rng = UnifiedRandom::new(hit as i32);
            let got = sandstorm_desert_pick(&c, &mut rng, kind, false, 200, 300 * 16);
            assert_eq!(got.map(|(t, _)| t), Some(want), "tile {kind}");
        }
    }

    /// The gate itself: no storm / no zone / non-sand tile / a failed
    /// sandstone check all advance the chain with ZERO draws.
    #[test]
    fn w4_c40_the_desert_gate_draws_nothing_on_a_miss() {
        let w = desert_world();
        let g = ground_tall();
        // Storm off.
        let mut c = storm_ctx(&w, false, false);
        c.sandstorm_happening = false;
        let mut rng = UnifiedRandom::new(7);
        let before = rng.peek();
        assert_eq!(sandstorm_desert_pick(&c, &mut rng, 53, false, 200, 300 * 16), None);
        assert_eq!(rng.peek(), before, "a gate miss consumes nothing");
        // Zone off.
        let mut c = storm_ctx(&w, false, false);
        c.flags.zone_sandstorm = false;
        let mut rng = UnifiedRandom::new(7);
        let before = rng.peek();
        assert_eq!(sandstorm_desert_pick(&c, &mut rng, 53, false, 200, 300 * 16), None);
        assert_eq!(rng.peek(), before);
        // Non-sand tile (the dirt world's floor).
        let c = storm_ctx(&g, false, false);
        let mut rng = UnifiedRandom::new(7);
        let before = rng.peek();
        assert_eq!(sandstorm_desert_pick(&c, &mut rng, 1, false, 200, 300 * 16), None);
        assert_eq!(rng.peek(), before);
        // Sand tile but a failed sandstone check (a lone pillar).
        let mut w2 = World::new("t".into(), 400, 700);
        for y in 300..700 {
            let i = w2.index(200, y);
            w2.tiles[i] = Tile { kind: 53, ..Default::default() };
            w2.tiles[i].flags |= FLAG_ACTIVE;
        }
        let c = storm_ctx(&w2, false, false);
        let mut rng = UnifiedRandom::new(7);
        let before = rng.peek();
        assert_eq!(sandstorm_desert_pick(&c, &mut rng, 53, false, 200, 300 * 16), None);
        assert_eq!(rng.peek(), before);
    }

    /// W4-d127 chain item 4 — the bird spawn-gates census: the FOUR
    /// gates' conditions + draw order vs the C# (`NPC.cs:2447-2458` owl,
    /// `:2459-2480` day, `:2542-2563` anytime, `:3813-3840` jungle), swept
    /// over seeds with a stream mirror. WRITTEN NOT RUN.
    #[test]
    fn the_bird_spawn_gates_match_the_census() {
        let night_clear = BirdSpawnGates {
            surface: true, day_time: false, time: 0.0, raining: false,
            zone_jungle: false, zone_evil: false, luck: 0.0,
        };
        // The owl gate: rain or day consumes NOTHING (the && chain
        // short-circuits before the Next(5)).
        for mut g in [
            BirdSpawnGates { raining: true, ..night_clear },
            BirdSpawnGates { day_time: true, ..night_clear },
        ] {
            g.surface = true;
            let mut rng = UnifiedRandom::new(7);
            let mut mirror = UnifiedRandom::new(7);
            assert_eq!(bird_spawn_owl_pick(&g, &mut rng), None);
            // No draw consumed: the mirror's next draw matches.
            assert_eq!(rng.next_max(1000), mirror.next_max(1000));
        }
        // The night gate over seeds: every hit is 611 or 689, and the
        // zero-luck RollBadLuckExtreme(100) is a plain Next(100) — the
        // 689 pick fires exactly when that draw is 0.
        let mut owls = 0;
        let mut mimics = 0;
        // 20000 seeds: the mimic path is 1/5 * 1/100 per seed (~40
        // expected hits) — the both-forms assertion is stream-safe.
        for seed in 0..20000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut mirror = UnifiedRandom::new(seed as i32);
            match bird_spawn_owl_pick(&night_clear, &mut rng) {
                Some(mimic) => {
                    // The mirror replays: Next(5) gate then Next(100).
                    let gate = mirror.next_max(5);
                    assert_eq!(gate, 0, "a hit means the gate drew 0");
                    let roll = mirror.next_max(100);
                    assert_eq!(mimic, roll == 0, "the 689 pick is the roll==0");
                    if mimic { mimics += 1; } else { owls += 1; }
                }
                None => {
                    let gate = mirror.next_max(5);
                    if gate == 0 {
                        // Gate hit but non-surface? No — surface true;
                        // a None with gate 0 cannot happen here.
                        panic!("seed {seed}: gate hit but no pick");
                    }
                }
            }
            assert_eq!(rng.next_max(1000), mirror.next_max(1000), "stream aligned");
        }
        assert!(owls > 0 && mimics > 0, "both owl forms reachable");
        // The day gate: night or late-day consumes nothing; morning
        // hits pick 74/297/298 (zero luck never promotes gold — the
        // RollLuck(400) is a plain Next(400), 0 promotes).
        let morning = BirdSpawnGates { day_time: true, time: 0.0, ..night_clear };
        let mut picks = std::collections::BTreeSet::new();
        // 20000 seeds: the gold promotion is 2/3 * 1/400 per seed
        // (~33 expected hits).
        for seed in 0..20000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(ty) = bird_spawn_day_pick(&morning, &mut rng) {
                picks.insert(ty);
            }
        }
        assert!(picks.contains(&74) && picks.contains(&297) && picks.contains(&298));
        assert!(picks.contains(&442), "the gold promotion reachable at zero luck");
        // The jungle gate: the five macaws, and the evil-zone /
        // non-jungle exclusions consume nothing.
        let jungle = BirdSpawnGates {
            zone_jungle: true, day_time: true, time: 0.0, ..night_clear
        };
        let mut jpick = std::collections::BTreeSet::new();
        // 20000 seeds: each macaw is 1/7 * 2/3 * 1/5 per seed (~380
        // expected hits each) — the exactly-five assertion is safe.
        for seed in 0..20000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(ty) = bird_spawn_jungle_pick(&jungle, &mut rng) {
                jpick.insert(ty);
            }
        }
        assert_eq!(
            jpick.into_iter().collect::<Vec<_>>(),
            vec![671, 672, 673, 674, 675],
            "exactly the five jungle birds"
        );
        for g in [
            BirdSpawnGates { zone_evil: true, ..jungle },
            BirdSpawnGates { zone_jungle: false, ..jungle },
            BirdSpawnGates { surface: false, ..jungle },
        ] {
            let mut rng = UnifiedRandom::new(3);
            let mut mirror = UnifiedRandom::new(3);
            assert_eq!(bird_spawn_jungle_pick(&g, &mut rng), None);
            assert_eq!(rng.next_max(1000), mirror.next_max(1000), "no draw on the exclusion");
        }
        // The jungle day cutoff: the C# double literal 43200.00064373016
        // — time just under it still spawns, at/after it falls to frog.
        let late = BirdSpawnGates { time: 43200.0, ..jungle };
        let mut hit = false;
        for seed in 0..2000u64 {
            if bird_spawn_jungle_pick(&late, &mut UnifiedRandom::new(seed as i32)).is_some() {
                hit = true;
                break;
            }
        }
        assert!(hit, "time 43200.0 < the literal cutoff still spawns");
        let past = BirdSpawnGates { time: 43200.00064373016, ..jungle };
        for seed in 0..50u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut mirror = UnifiedRandom::new(seed as i32);
            assert_eq!(bird_spawn_jungle_pick(&past, &mut rng), None);
            // The Next(7) still draws (the gate precedes the time test).
            let _ = mirror.next_max(7);
            assert_eq!(rng.next_max(1000), mirror.next_max(1000));
        }
    }

    /// W4-d127 FINAL — the ANYTIME bird band (`NPC.cs:2542-2563`), the
    /// case-block's fourth bird gate: NO day/time gate, the Next(2) draws
    /// unconditionally, flag10 gates the spawn not the draw; on hit Next(4)
    /// pick THEN gold RollLuck(400). RAIN GATES IT: the rain-critter ladder
    /// (`:2388`) breaks at `:2414` before this band. The stream mirror
    /// replays the C# order over seeds; day AND night both fire (the band's
    /// defining difference from the day gate). WRITTEN NOT RUN.
    #[test]
    fn the_anytime_bird_band_fires_day_and_night() {
        let night = BirdSpawnGates {
            surface: true, day_time: false, time: 0.0, raining: false,
            zone_jungle: false, zone_evil: false, luck: 0.0,
        };
        // Rain DOES gate this band: a surface spawn in rain enters the
        // rain-critter ladder (`NPC.cs:2388`) and `break`s at `:2414`
        // before `(Next(2) == 0) & flag10` (`:2542`) is reached.
        let rainy_night = BirdSpawnGates { raining: true, ..night };
        let day = BirdSpawnGates { day_time: true, time: 30000.0, ..night };
        let mut night_hits = 0;
        let mut day_hits = 0;
        let mut picks = std::collections::BTreeSet::new();
        // 20000 seeds: the band is 1/2 per seed, the gold promotion
        // 1/2 * 1/400 (~25 expected) — the four-kind assertion is safe.
        for seed in 0..20000u64 {
            for (g, counter) in [
                (&night, &mut night_hits),
                (&day, &mut day_hits),
            ] {
                let mut rng = UnifiedRandom::new(seed as i32);
                let mut mirror = UnifiedRandom::new(seed as i32);
                let got = bird_spawn_anytime_pick(g, &mut rng);
                // The mirror replays: Next(2) gate; on hit Next(4) pick
                // then Next(400) gold (zero luck).
                let gate = mirror.next_max(2);
                if gate == 0 {
                    let pick = mirror.next_max(4);
                    let gold = mirror.next_max(400);
                    let expect = if gold == 0 {
                        442
                    } else {
                        match pick { 0 => 297, 1 => 298, _ => 74 }
                    };
                    assert_eq!(got, Some(expect), "seed {seed}: the pick order");
                    *counter += 1;
                    picks.insert(expect);
                } else {
                    assert_eq!(got, None, "seed {seed}: the gate missed");
                }
                assert_eq!(rng.next_max(1000), mirror.next_max(1000), "stream aligned");
            }
        }
        assert!(night_hits > 0 && day_hits > 0, "the band fires day AND night");
        // Rain: the band is unreachable for a surface spawn (`:2414` break),
        // so it refuses WITHOUT drawing Next(2).
        for seed in 0..200u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let before = rng.peek();
            assert_eq!(
                bird_spawn_anytime_pick(&rainy_night, &mut rng),
                None,
                "seed {seed}: rain gates the anytime band"
            );
            assert_eq!(rng.peek(), before, "seed {seed}: rain consumes no draw");
        }
        assert_eq!(
            picks.into_iter().collect::<Vec<_>>(),
            vec![74, 297, 298, 442],
            "exactly the four day-bird kinds (the gold promotion included)"
        );
        // Non-surface: the Next(2) STILL draws (flag10 gates the spawn,
        // not the draw — the vanilla stream shape), but no bird spawns.
        let underground = BirdSpawnGates { surface: false, ..night };
        for seed in 0..50u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut mirror = UnifiedRandom::new(seed as i32);
            let gate = mirror.next_max(2);
            let got = bird_spawn_anytime_pick(&underground, &mut rng);
            // c1159 F15 (`NPC.cs:2542-2544`): a non-surface hit refuses
            // AFTER the Next(2) but BEFORE the Next(4) pick and gold roll —
            // one draw, not three.
            assert_eq!(got, None, "non-surface spawns nothing");
            assert_eq!(rng.next_max(1000), mirror.next_max(1000), "the draw consumed");
        }
    }

    /// W4-d127 chain item 4 — the luck-roll draw census
    /// (`GameContent/Luck.cs:5-16`/`:40-51`): zero luck = ONE Next(range); positive
    /// luck hit = NextFloat + the doubled-range draw; negative luck hit
    /// = NextFloat + the halved-range draw. The nested RollLuck draws
    /// Next(inner) THEN Next(outer) — order pinned. WRITTEN NOT RUN.
    #[test]
    fn the_luck_rolls_draw_in_the_census_order() {
        // Zero luck: exactly one Next(range), no NextFloat.
        let mut rng = UnifiedRandom::new(11);
        let mut mirror = UnifiedRandom::new(11);
        assert_eq!(roll_bad_luck_extreme(0.0, 100, &mut rng), mirror.next_max(100));
        assert_eq!(rng.next_max(999), mirror.next_max(999));
        let mut rng = UnifiedRandom::new(11);
        let mut mirror = UnifiedRandom::new(11);
        assert_eq!(roll_luck(0.0, 400, &mut rng), mirror.next_max(400));
        assert_eq!(rng.next_max(999), mirror.next_max(999));
        // Full luck (1.0): the NextFloat ALWAYS hits (< 1.0), so the
        // extreme roll draws NextFloat + Next(range*10) — two draws.
        let mut rng = UnifiedRandom::new(5);
        let mut mirror = UnifiedRandom::new(5);
        let f = mirror.next_float();
        assert!(f < 1.0);
        assert_eq!(roll_bad_luck_extreme(1.0, 100, &mut rng), mirror.next_max(1000));
        assert_eq!(rng.next_max(999), mirror.next_max(999));
        // Full bad luck (-1.0): NextFloat < 1.0 always hits → Next(10).
        let mut rng = UnifiedRandom::new(5);
        let mut mirror = UnifiedRandom::new(5);
        let _ = mirror.next_float();
        assert_eq!(roll_bad_luck_extreme(-1.0, 100, &mut rng), mirror.next_max(10));
        // RollLuck at full luck: NextFloat, Next(range/2..range) inner,
        // then Next(inner) outer — three draws, inner BEFORE outer.
        let mut rng = UnifiedRandom::new(9);
        let mut mirror = UnifiedRandom::new(9);
        let _ = mirror.next_float();
        let inner = mirror.next_range(200, 400);
        assert_eq!(roll_luck(1.0, 400, &mut rng), mirror.next_max(inner));
        assert_eq!(rng.next_max(999), mirror.next_max(999));
        // RollLuck at full BAD luck: the widened range (400..800).
        let mut rng = UnifiedRandom::new(9);
        let mut mirror = UnifiedRandom::new(9);
        let _ = mirror.next_float();
        let inner = mirror.next_range(400, 800);
        assert_eq!(roll_luck(-1.0, 400, &mut rng), mirror.next_max(inner));
    }

    // ---- F465: painter threshold / wind gate / mud + surface water arms ----
    // ---- / bound Town Slime Old gates (`NPC.cs:1294`, `:1983-1993`,
    // ---- `:2006-2092`, `:2102-2104`; `Main.cs:67721-67724`) ----

    /// F465 c2322 — `Main.cs:67721-67724` (`num40 >= 8 && num19 < 1`;
    /// the ladder arm `:67875-67878` repeats it): the Painter needs
    /// eight active town NPCs, not two.
    #[test]
    fn the_painter_threshold_is_eight_town_npcs() {
        for n in 0..8usize {
            assert!(!spawn_allowed_painter(n), "{n} town NPCs still close the gate");
        }
        assert!(spawn_allowed_painter(8), "eight town NPCs open the gate");
    }

    /// F465 c2324 — `NPC.cs:1294`:
    /// `bool flag = (double)Main.windSpeedTarget < -0.45 || > 0.45;`
    #[test]
    fn the_wind_flag_threshold_matches_the_csharp() {
        let mut w = ground();
        for (speed, want) in [
            (0.0f32, false),
            (0.45, false),
            (-0.45, false),
            (0.46, true),
            (-0.46, true),
            (0.8, true),
            (-0.8, true),
        ] {
            w.wind_speed_target = speed;
            assert_eq!(wind_flag(&w), want, "windSpeedTarget {speed}");
        }
    }

    /// F465 c2325 — `NPC.cs:1983-1993`: the `!flag9` tail of the tile-60
    /// mud arm is `hardMode && Next(3) > 0` → Angler Fish (102), else the
    /// Piranha (58); the Green Jellyfish (103) belongs to `:1997-1999`.
    #[test]
    fn the_mud_floor_hardmode_arm_is_the_angler_fish() {
        let w = piranha_pool();
        let mut c = ctx(&w, 330.0 * 16.0, false);
        c.flags.hard_mode = true;
        let mut anglers = 0;
        let mut piranhas = 0;
        for seed in 1..3000u64 {
            match outcome_at(&c, seed, 340 * 16) {
                Some((NpcKind::AnglerFish, _)) => anglers += 1,
                Some((NpcKind::Piranha, _)) => piranhas += 1,
                Some((NpcKind::GreenJellyfish, _)) => {
                    panic!("seed {seed}: the tile-60 hardmode arm must spawn 102, not 103")
                }
                _ => {}
            }
        }
        assert!(anglers > 0, "the hardmode Next(3) > 0 arm never fired");
        assert!(piranhas > 0, "the Piranha else arm never fired");
    }

    /// F465 c2327 — `NPC.cs:2102-2104`: the bound Town Slime Old arm needs
    /// `!unlockedSlimeOldSpawn && !AnyNPCs(685)` in addition to the depth
    /// gates.
    #[test]
    fn the_bound_old_slime_respects_the_unlock_and_roster_gates() {
        let w = ground();
        let mut c = ctx(&w, 100.0 * 16.0, true);
        c.flags.downed_boss3 = true;
        fn count(c: &SpawnContext<'_>) -> usize {
            (1..3000u64)
                .filter(|&seed| {
                    let mut rng = UnifiedRandom::new(seed as i32);
                    matches!(
                        spawn_npc_at(c, &mut rng, 30, 100 * 16, false, false, false)
                            .map(|n| n.kind),
                        Some(NpcKind::BoundTownSlimeOld)
                    )
                })
                .count()
        }
        assert!(count(&c) > 0, "the base gate still spawns the old slime");
        let mut unlocked = w.clone();
        unlocked.unlocked_slime_old_spawn = true;
        let mut c_unlocked = ctx(&unlocked, 100.0 * 16.0, true);
        c_unlocked.flags.downed_boss3 = true;
        assert_eq!(count(&c_unlocked), 0, "unlockedSlimeOldSpawn closes the arm");
        let roster = [NpcKind::BoundTownSlimeOld.cs_id()];
        let mut c_alive = c;
        c_alive.moon_npc_counts = &roster;
        assert_eq!(count(&c_alive), 0, "AnyNPCs(685) closes the arm");
    }

    /// F465 c2326 — a surface pool world (800×700: an inland column can
    /// sit inside `(oceanDistance, maxTilesX - oceanDistance)` = (250, 550))
    /// with the water rows 90..99 over the `floor_kind` row 100 at columns
    /// 395..406 (the `x = 400` spawn column).
    fn surface_water_pool(floor_kind: u16) -> World {
        let mut w = World::new("t".into(), 800, 700);
        for x in 0..800 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.spawn_x = 400;
        w.spawn_y = 296;
        w.compute_column_surface();
        for cx in 395..406 {
            for y in 90..100 {
                let i = w.index(cx, y);
                w.tiles[i] = Tile::default();
                w.tiles[i].liquid = 255;
            }
            let i = w.index(cx, 100);
            w.tiles[i] = Tile::default();
            w.tiles[i].kind = floor_kind;
        }
        w
    }

    /// F465 c2326 — `NPC.cs:2016-2080`: the surface water critter ladder
    /// (`Next(3) != 0` BEFORE `dayTime`, the air-pocket scan, `Next(5)` →
    /// 616 on tiles 2/477, else `Next(2)` → 362/364).
    #[test]
    fn the_surface_water_critter_arm_picks_turtle_and_waterfowl() {
        let w = surface_water_pool(2);
        let c = ctx(&w, 100.0 * 16.0, true);
        let (mut turtles, mut ducks, mut white) = (0, 0, 0);
        for seed in 1..3000u64 {
            match outcome_at_x(&c, seed, 400, 100 * 16) {
                Some((NpcKind::Turtle, _)) => turtles += 1,
                Some((NpcKind::Duck, _)) => ducks += 1,
                Some((NpcKind::DuckWhite, _)) => white += 1,
                _ => {}
            }
        }
        assert!(turtles > 0, "the 616 Turtle arm never fired");
        assert!(ducks > 0, "the 362 Duck arm never fired");
        assert!(white > 0, "the 364 DuckWhite arm never fired");
    }

    /// F465 c2326 — `NPC.cs:2068-2092`: the `xRange`/void-pocket fallback
    /// is `RollLuck(goldCritterChance = 400) == 0` → Gold Goldfish (592),
    /// else the common Goldfish (55). The pre-fix port never spawned 592.
    #[test]
    fn the_surface_water_fallback_spawns_the_gold_goldfish() {
        let w = surface_water_pool(2);
        let mut c = ctx(&w, 100.0 * 16.0, true);
        // Put the player over the pool column so `xRange` is true (the
        // C# `safeArea.Contains(spawnTileX)` read) and the fallback runs.
        c.player_center = (400.0 * TILE_PX, 100.0 * TILE_PX);
        c.player_pos = (400.0 * TILE_PX, 100.0 * TILE_PX);
        c.luck = 1.0; // widens the RollLuck(400) hit band
        let (mut gold_goldfish, mut goldfish) = (0, 0);
        for seed in 1..30000u64 {
            match outcome_at_x(&c, seed, 400, 100 * 16) {
                Some((NpcKind::GoldGoldfish, _)) => gold_goldfish += 1,
                Some((NpcKind::Goldfish, _)) => goldfish += 1,
                _ => {}
            }
        }
        assert!(
            gold_goldfish > 0,
            "the RollLuck(goldCritterChance) 592 arm never fired"
        );
        assert!(goldfish > 0, "the 55 else arm never fired");
    }

    /// F465 c2324 — `NPC.cs:1965-1979`: the mud water-strider draws are
    /// gated by the wind flag (`:1294`), NOT by `zone_evil`. Same-seed
    /// stream equality: zone_evil changes nothing; calm wind spawns the
    /// 1..3 GoldWaterStrider (613) / WaterStrider (612) critters, high wind
    /// skips `Next(1,4)`+striders and blocks the `:1983-1993` 102/58 tail
    /// (`flag9` is already true), so the high-wind miss spawns nothing.
    #[test]
    fn the_mud_water_strider_draws_ride_the_wind_gate() {
        let w = surface_water_pool(60);
        let c_calm = ctx(&w, 100.0 * 16.0, true);
        let mut c_evil = c_calm;
        c_evil.flags.zone_evil = true;
        let mut w_wind = w.clone();
        w_wind.wind_speed_target = 0.8;
        let c_wind = ctx(&w_wind, 100.0 * 16.0, true);
        fn run(c: &SpawnContext<'_>, seed: u64) -> (Option<NpcKind>, UnifiedRandom) {
            let mut rng = UnifiedRandom::new(seed as i32);
            let kind = spawn_npc_at(c, &mut rng, 400, 100 * 16, false, false, false)
                .map(|n| n.kind);
            (kind, rng)
        }
        let mut differed = 0;
        let mut striders = 0;
        for seed in 1..400u64 {
            let (k_calm, r_calm) = run(&c_calm, seed);
            let (k_evil, r_evil) = run(&c_evil, seed);
            let (k_wind, r_wind) = run(&c_wind, seed);
            assert_eq!(
                r_calm, r_evil,
                "seed {seed}: zone_evil must not move the wind gate"
            );
            assert_eq!(
                k_calm, k_evil,
                "seed {seed}: zone_evil must not change the kind"
            );
            assert!(
                !matches!(
                    k_wind,
                    Some(NpcKind::WaterStrider | NpcKind::GoldWaterStrider)
                ),
                "seed {seed}: high wind never spawns a water strider"
            );
            if matches!(
                k_calm,
                Some(NpcKind::WaterStrider | NpcKind::GoldWaterStrider)
            ) {
                striders += 1;
                assert_eq!(
                    k_wind, None,
                    "seed {seed}: calm spawns the striders, high wind skips them (flag9 blocks 102/58)"
                );
            } else {
                assert_eq!(
                    k_calm, k_wind,
                    "seed {seed}: the wind gate only skips the striders"
                );
            }
            if r_calm != r_wind {
                differed += 1;
            }
        }
        assert!(
            striders > 0,
            "calm wind must spawn the 1..3 water striders (612/613)"
        );
        assert!(
            differed > 20,
            "high wind must skip the strider draws (differed {differed}/399)"
        );
    }

    /// F465 c2324/c2326 — `NPC.cs:2037-2058`: the tile-53 beach arm's
    /// `Next(2) == 0 && !flag && !raining` gate reads the wind flag; calm
    /// wind spawns the 1..3 water striders (612/613), while with high wind
    /// the strider branch is skipped and the Grebe (608) lands.
    #[test]
    fn the_sand_critter_arm_uses_the_wind_gate() {
        let w = surface_water_pool(53);
        let c_calm = ctx(&w, 100.0 * 16.0, true);
        let mut w_wind = w.clone();
        w_wind.wind_speed_target = 0.8;
        let c_wind = ctx(&w_wind, 100.0 * 16.0, true);
        let mut flips = 0;
        let mut grebes = 0;
        let mut striders = 0;
        for seed in 1..3000u64 {
            let calm = outcome_at_x(&c_calm, seed, 400, 100 * 16).map(|(k, _)| k);
            let wind = outcome_at_x(&c_wind, seed, 400, 100 * 16).map(|(k, _)| k);
            if wind == Some(NpcKind::Grebe) {
                grebes += 1;
            }
            if matches!(
                calm,
                Some(NpcKind::WaterStrider | NpcKind::GoldWaterStrider)
            ) {
                striders += 1;
                assert_eq!(
                    wind,
                    Some(NpcKind::Grebe),
                    "seed {seed}: high wind skips the striders and lands the Grebe"
                );
                flips += 1;
            } else if let Some(k) = calm {
                assert_eq!(Some(k), wind, "seed {seed}");
            }
        }
        assert!(grebes > 0, "the tile-53 Grebe arm never fired");
        assert!(striders > 0, "the tile-53 calm strider arm never fired");
        assert!(flips > 20, "high wind skipped the striders (flips {flips})");
    }

    #[test]
    fn a03_0006_cavern_slime_rows_run_the_spawnnpc_promotion_draws() {
        // A03-0006 / `NPC.cs:4982-4997`, `:5255-5265`: the -6/-10 slime arms
        // route through `SpawnNPC`, whose `FromNetId(-6)`/`FromNetId(-10)`
        // are both 1 (`NPCID.cs:10453`): `RollLuck(180)` → Pinky (-4), then
        // the tenth-anniversary `RollLuck(180)` → Golden Slime (667).
        let w = ground_tall();
        let c = ctx(&w, 300.0 * 16.0, true);
        // Seed whose FIRST `Next(180)` is 0: Pinky, and on a classic world
        // only that one draw is consumed.
        let pinky_seed = (0..20_000i32)
            .find(|&s| UnifiedRandom::new(s).next_max(180) == 0)
            .expect("a seed with Next(180) == 0");
        let mut rng = UnifiedRandom::new(pinky_seed);
        let npc = spawn_slime_row(&c, &mut rng, 210, 300, SlimeVariant::Black)
            .expect("the Black slime row spawns");
        assert_eq!(npc.kind, NpcKind::Slime);
        assert_eq!(
            npc.slime,
            SlimeVariant::Pinky,
            "RollLuck(180) promotes -6 Black to Pinky"
        );
        let (pw, ph) = SlimeVariant::Pinky.hitbox();
        assert_eq!(npc.x, 210.0 * TILE_PX + 8.0 - pw as f32 * 0.5);
        assert_eq!(npc.y, 300.0 * TILE_PX - ph as f32);
        let mut mirror = UnifiedRandom::new(pinky_seed);
        let _ = mirror.next_max(180);
        assert_eq!(rng, mirror, "classic world: exactly one promotion draw");
        // The -10 Jungle arm runs the same promotion and the same draw.
        let mut rng = UnifiedRandom::new(pinky_seed);
        let npc = spawn_slime_row(&c, &mut rng, 210, 300, SlimeVariant::Jungle)
            .expect("the Jungle slime row spawns");
        assert_eq!(npc.slime, SlimeVariant::Pinky, "-10 Jungle is promoted too");
        let mut mirror = UnifiedRandom::new(pinky_seed);
        let _ = mirror.next_max(180);
        assert_eq!(rng, mirror, "-10 Jungle spends the same one draw");
        // Tenth anniversary: first roll misses, second (the anniversary draw)
        // hits → Golden Slime (667), overriding the black pick; two draws run.
        let tenth_seed = (0..200_000i32)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                r.next_max(180) != 0 && r.next_max(180) == 0
            })
            .expect("a seed with a miss then an anniversary hit");
        let mut w_anniv = ground_tall();
        w_anniv
            .seeds
            .insert(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        let ca = ctx(&w_anniv, 300.0 * 16.0, true);
        let mut rng = UnifiedRandom::new(tenth_seed);
        let npc = spawn_slime_row(&ca, &mut rng, 210, 300, SlimeVariant::Black)
            .expect("the anniversary slime row spawns");
        assert_eq!(npc.kind, NpcKind::GoldenSlime, "667 overrides the cavern slime");
        assert_eq!(npc.kind.cs_id(), 667);
        let (gw, gh) = NpcKind::GoldenSlime.size();
        assert_eq!(npc.x, 210.0 * TILE_PX + 8.0 - gw * 0.5);
        assert_eq!(npc.y, 300.0 * TILE_PX - gh);
        let mut mirror = UnifiedRandom::new(tenth_seed);
        let _ = mirror.next_max(180);
        let _ = mirror.next_max(180);
        assert_eq!(rng, mirror, "anniversary world: two promotion draws");
        // On the anniversary world a Pinky hit still spends the second draw
        // (the gate read the ORIGINAL type, `NPC.cs:5255-5264`).
        let mut rng = UnifiedRandom::new(pinky_seed);
        let npc = spawn_slime_row(&ca, &mut rng, 210, 300, SlimeVariant::Black)
            .expect("the anniversary Black row spawns");
        let mut mirror = UnifiedRandom::new(pinky_seed);
        assert_eq!(mirror.next_max(180), 0, "the first draw promotes");
        let second = mirror.next_max(180);
        assert_eq!(rng, mirror, "the second draw runs even after Pinky");
        if second == 0 {
            assert_eq!(npc.kind, NpcKind::GoldenSlime, "second hit overrides Pinky");
            assert_eq!(npc.kind.cs_id(), 667);
        } else {
            assert_eq!(npc.kind, NpcKind::Slime);
            assert_eq!(npc.slime, SlimeVariant::Pinky);
        }
    }

    #[test]
    fn a03_0007_eclipse_ladder_spawns_all_fourteen_roster_kinds() {
        // A03-0007 / `NPC.cs:3559-3622`: every eclipse arm calls `SpawnNPC`
        // with its net id; all 14 kinds are ported (`bestiary_roster`), so no
        // arm may consume the roll and return `Some(None)`.
        let mut w = ground_tall();
        w.downed_plant_boss = true;
        w.downed_mech_boss1 = true;
        w.downed_mech_boss2 = true;
        w.downed_mech_boss3 = true;
        let mut c = ctx(&w, 300.0 * 16.0, true);
        c.flags.eclipse = true;
        let want = [
            NpcKind::Mothron,             // 477
            NpcKind::Eyezor,              // 251
            NpcKind::Psycho,              // 466
            NpcKind::Nailhead,            // 463
            NpcKind::DeadlySphere,        // 467
            NpcKind::Vampire,             // 159
            NpcKind::Reaper,              // 253
            NpcKind::ThePossessed,        // 469
            NpcKind::DrManFly,            // 468
            NpcKind::Butcher,             // 460
            NpcKind::Frankenstein,        // 162
            NpcKind::CreatureFromTheDeep, // 461
            NpcKind::Fritz,               // 462
            NpcKind::SwampThing,          // 166
        ];
        let mut seen: Vec<NpcKind> = Vec::new();
        for seed in 0..4000i32 {
            let mut rng = UnifiedRandom::new(seed);
            match pre_devourer_arms(&c, &mut rng, 210, 300, 1, false) {
                Some(Some(n)) => {
                    let (ww, hh) = n.kind.size();
                    assert_eq!(
                        n.x,
                        210.0 * TILE_PX + 8.0 - ww * 0.5,
                        "seed {seed}: Bottom anchor x"
                    );
                    assert_eq!(
                        n.y,
                        300.0 * TILE_PX - hh,
                        "seed {seed}: Bottom anchor y"
                    );
                    if !seen.contains(&n.kind) {
                        seen.push(n.kind);
                    }
                }
                Some(None) => {
                    panic!("seed {seed}: eclipse arm consumed the roll without spawning")
                }
                None => panic!("seed {seed}: eclipse ladder fell through"),
            }
        }
        for k in want {
            assert!(
                seen.contains(&k),
                "eclipse kind {k:?} never spawned; seen={seen:?}"
            );
        }
    }

    #[test]
    fn a02_0018_natural_fairy_spawn_starts_in_ai2_state2_with_target() {
        // A02-0018 / `NPC.cs:3630`: `SpawnNPC(..., type3, 0, 0f, 0f, 2f)
        // .TargetClosest()` — the underground fairy spawns in AI_112 state 2
        // with its target already picked, not in state 0 with target 255.
        let w = ground_tall();
        let mut c = ctx(&w, 330.0 * 16.0, true);
        c.flags.fairy_log = true;
        // Player on the right and above the spawn tile (210, 330).
        let right = (230.0 * 16.0, 320.0 * 16.0);
        c.player_pos = right;
        c.player_center = (
            right.0 + crate::player::WIDTH * 0.5,
            right.1 + crate::player::HEIGHT * 0.5,
        );
        let mut hit = None;
        for seed in 0..5000i32 {
            let mut rng = UnifiedRandom::new(seed);
            if let Some(Some(n)) = pre_devourer_arms(&c, &mut rng, 210, 330, 1, false) {
                // `TargetClosest` draws no RNG: only RollLuck(500) and
                // `Next(583, 586)` were spent.
                let mut mirror = UnifiedRandom::new(seed);
                let _ = mirror.next_range(0, 500);
                let _ = mirror.next_max(3);
                assert_eq!(rng, mirror, "seed {seed}: no extra RNG draws");
                hit = Some((seed, n));
                break;
            }
        }
        let (seed, n) = hit.expect("a seed hits RollLuck(500) == 0 within 5000 tries");
        assert!(
            matches!(
                n.kind,
                NpcKind::FairyCritterPink
                    | NpcKind::FairyCritterGreen
                    | NpcKind::FairyCritterBlue
            ),
            "seed {seed}: spawned kind {:?}",
            n.kind
        );
        assert_eq!(n.ai[2], 2.0, "ai[2] = 2f — the follow / treasure-lead state");
        assert_eq!(n.ai[3], 0.0);
        assert_eq!(n.target, 0, "TargetClosest picked the session player");
        assert_eq!(n.target_rect, (right.0 as i32, right.1 as i32, 20, 42));
        assert_eq!(n.facing, 1, "player on the right");
        assert_eq!(n.direction_y, -1, "player above");
        // Mirror the player to the left: TargetClosest faces the other way.
        let left = (190.0 * 16.0, 320.0 * 16.0);
        c.player_pos = left;
        c.player_center = (
            left.0 + crate::player::WIDTH * 0.5,
            left.1 + crate::player::HEIGHT * 0.5,
        );
        let mut rng = UnifiedRandom::new(seed);
        let opp = pre_devourer_arms(&c, &mut rng, 210, 330, 1, false)
            .flatten()
            .expect("same seed spawns the fairy");
        assert_eq!(opp.kind, n.kind, "same colour for the same seed");
        assert_eq!(opp.ai[2], 2.0);
        assert_eq!(opp.target, 0);
        assert_eq!(opp.target_rect, (left.0 as i32, left.1 as i32, 20, 42));
        assert_eq!(opp.facing, -1, "player on the left");
    }

    #[test]
    fn a03_0008_post_devourer_arms_spawn_the_ported_kinds() {
        // A03-0008 / `NPC.cs:3722-3919`: the remix/skyblock Mimic rolls, the
        // hardmode big-mimic roll, the wall-2 Mimic, Wraith (82), DoctorBones
        // (52), LacBeetle (219), Mouse (300), GiantFlyingFox (152) and
        // AngryTrapper (175) all resolve through `kind_from_net_id`; each arm
        // spawns its kind instead of consuming the attempt with `Some(None)`.
        use tr_core::seeds::SeedFlags;
        // Every listed net id resolves to its ported kind (the spawn route).
        for (id, kind) in [
            (85, NpcKind::Mimic),
            (473, NpcKind::BigMimicCorruption),
            (474, NpcKind::BigMimicCrimson),
            (475, NpcKind::BigMimicHallow),
            (476, NpcKind::BigMimicJungle),
            (82, NpcKind::Wraith),
            (52, NpcKind::DoctorBones),
            (219, NpcKind::LacBeetle),
            (300, NpcKind::Mouse),
            (152, NpcKind::GiantFlyingFox),
            (175, NpcKind::AngryTrapper),
        ] {
            assert_eq!(
                crate::npc::kind_from_net_id(id).map(|(k, _)| k),
                Some(kind),
                "net id {id} resolves to its ported kind"
            );
        }
        fn sweep_arm(
            c: &SpawnContext<'_>,
            x: i32,
            y_tile: i32,
            tile_kind: u16,
            day: bool,
            seeds: i32,
            want: NpcKind,
        ) -> i32 {
            let mut hits = 0;
            for seed in 0..seeds {
                let mut rng = UnifiedRandom::new(seed);
                match post_devourer_arms(
                    c,
                    &mut rng,
                    x,
                    y_tile,
                    tile_kind,
                    false,
                    false,
                    false,
                    day,
                    false,
                    false,
                    // A03-0041: the chosen-tile `surfaceSpawn` flag; these
                    // fixtures use raw surface rows (no remix override), so
                    // the raw depth test stands in for `ChosenTileFlags.surface`.
                    (y_tile as f64) <= c.world.world_surface,
                ) {
                    Some(Some(n)) => {
                        let (ww, hh) = n.size();
                        assert_eq!(
                            n.x,
                            x as f32 * TILE_PX + 8.0 - ww * 0.5,
                            "seed {seed}: Bottom anchor x"
                        );
                        assert_eq!(
                            n.y,
                            y_tile as f32 * TILE_PX - hh,
                            "seed {seed}: Bottom anchor y"
                        );
                        if n.kind == want {
                            hits += 1;
                        }
                    }
                    Some(None) => panic!(
                        "seed {seed}: arm consumed the roll without spawning ({want:?})"
                    ),
                    None => {}
                }
            }
            hits
        }
        // 85 Mimic: `:3722-3732` remix below-surface roll.
        let mut w = ground_tall();
        w.seeds.insert(SeedFlags::REMIX);
        let c = ctx(&w, 350.0 * 16.0, true);
        assert!(
            sweep_arm(&c, 210, 350, 1, true, 5000, NpcKind::Mimic) > 0,
            "remix 85 Mimic never spawned"
        );
        // 85 Mimic: `:3733-3743` Skyblock deep roll.
        let mut w = ground_tall();
        w.skyblock_low_tiles = true;
        let c = ctx(&w, 350.0 * 16.0, true);
        assert!(
            sweep_arm(&c, 210, 350, 1, true, 5000, NpcKind::Mimic) > 0,
            "Skyblock 85 Mimic never spawned"
        );
        // 473-476: `:3744-3770` hardmode below-surface big-mimic roll.
        let w = ground_tall();
        let mut c = ctx(&w, 350.0 * 16.0, true);
        c.flags.hard_mode = true;
        c.flags.zone_corrupt = true;
        assert!(
            sweep_arm(&c, 210, 350, 1, true, 5000, NpcKind::BigMimicCorruption) > 0,
            "473 BigMimicCorruption never spawned"
        );
        c.flags.zone_corrupt = false;
        c.flags.zone_crimson = true;
        assert!(
            sweep_arm(&c, 210, 350, 1, true, 5000, NpcKind::BigMimicCrimson) > 0,
            "474 BigMimicCrimson never spawned"
        );
        c.flags.zone_crimson = false;
        c.flags.zone_hallow_deep = true;
        assert!(
            sweep_arm(&c, 210, 350, 1, true, 20_000, NpcKind::BigMimicHallow) > 0,
            "475 BigMimicHallow never spawned"
        );
        c.flags.zone_hallow_deep = false;
        // 476 only on tenth-anniversary worlds (the `50` roll).
        let mut wt = ground_tall();
        wt.seeds.insert(SeedFlags::TENTH_ANNIVERSARY);
        let mut ct = ctx(&wt, 350.0 * 16.0, true);
        ct.flags.hard_mode = true;
        ct.flags.zone_jungle = true;
        assert!(
            sweep_arm(&ct, 210, 350, 1, true, 20_000, NpcKind::BigMimicJungle) > 0,
            "476 BigMimicJungle never spawned"
        );
        // The roll's non-snow fallback is 85 Mimic.
        assert!(
            sweep_arm(&c, 210, 350, 1, true, 20_000, NpcKind::Mimic) > 0,
            "big-mimic roll fallback 85 Mimic never spawned"
        );
        // 85 Mimic: `:3771-3774` hardmode wall-2 roll (surface skips the
        // big-mimic roll).
        let mut w = ground_tall();
        let wi = w.index(210, 300);
        w.tiles[wi].wall = 2;
        let mut c = ctx(&w, 300.0 * 16.0, true);
        c.flags.hard_mode = true;
        assert!(
            sweep_arm(&c, 210, 300, 1, true, 500, NpcKind::Mimic) > 0,
            "wall-2 85 Mimic never spawned"
        );
        // 82 Wraith: `:3775-3778` hardmode surface night.
        let w = ground_tall();
        let mut c = ctx(&w, 300.0 * 16.0, false);
        c.flags.hard_mode = true;
        assert!(
            sweep_arm(&c, 210, 300, 1, false, 500, NpcKind::Wraith) > 0,
            "82 Wraith never spawned"
        );
        // 52 DoctorBones: `:3779-3782` tile-60 night.
        let w = ground_tall();
        let c = ctx(&w, 300.0 * 16.0, false);
        assert!(
            sweep_arm(&c, 210, 300, 60, false, 10_000, NpcKind::DoctorBones) > 0,
            "52 DoctorBones never spawned"
        );
        // 219 LacBeetle: `:3783-3786` tile-60 below surface.
        let w = ground_tall();
        let c = ctx(&w, 350.0 * 16.0, true);
        assert!(
            sweep_arm(&c, 210, 350, 60, true, 2000, NpcKind::LacBeetle) > 0,
            "219 LacBeetle never spawned"
        );
        // 300 Mouse: `:3798-3808` second deep critter (447 on the gold roll).
        let w = ground_tall();
        let c = ctx(&w, 400.0 * 16.0, true);
        assert!(
            sweep_arm(&c, 210, 400, 1, true, 500, NpcKind::Mouse) > 0,
            "300 Mouse never spawned"
        );
        // 152 GiantFlyingFox: `:3871-3920` hardmode tile-60 surface night.
        let w = ground_tall();
        let mut c = ctx(&w, 300.0 * 16.0, false);
        c.flags.hard_mode = true;
        assert!(
            sweep_arm(&c, 210, 300, 60, false, 1000, NpcKind::GiantFlyingFox) > 0,
            "152 GiantFlyingFox never spawned"
        );
        // 175 AngryTrapper: `:3871-3920` hardmode tile-60 below surface, on
        // a tile-60 spawn tile.
        let mut w = ground_tall();
        let ti = w.index(210, 350);
        w.tiles[ti].kind = 60;
        let mut c = ctx(&w, 350.0 * 16.0, true);
        c.flags.hard_mode = true;
        assert!(
            sweep_arm(&c, 210, 350, 60, true, 1000, NpcKind::AngryTrapper) > 0,
            "175 AngryTrapper never spawned"
        );
    }

    /// A03-0040 / `NPC.cs:3652,3683,3691,3912`: the tile-70 mushroom arms
    /// (260/259, 374 TruffleWorm) and the tile-60 175 AngryTrapper arm also
    /// require `Main.tile[spawnTileX, spawnTileY].type == tileType`. On a spawn
    /// row whose own tile differs from the ground `tileType` the guarded arm
    /// misses and the chain falls to its C# else arm (the `Next(2)` 257/258
    /// roll, 360 GlowingSnail, 153 GiantTortoise).
    #[test]
    fn a03_0040_mushroom_and_trapper_arms_require_spawn_tile_type_match() {
        // --- surface mushroom row (`:3644-3680`), non-hardmode ---
        let plain = ground_tall();
        let mut shroom = ground_tall();
        let ish = shroom.index(210, 300);
        shroom.tiles[ish].kind = 70;
        let c_plain = ctx(&plain, 300.0 * 16.0, true);
        let c_shroom = ctx(&shroom, 300.0 * 16.0, true);
        // C# replay: the gnome roll (`:3636-3639`, plain day tile_wall 0) then
        // the surface mushroom row (`:3644-3680`).
        let surface_ref = |seed: i32, tile_matches: bool| -> (UnifiedRandom, Option<NpcKind>) {
            let mut r = UnifiedRandom::new(seed);
            let mut kind = None;
            // CheckToSpawnUndergroundGnomes roll_luck(10) (`:3636-3639`); on a
            // hit the `count(624) > Next(3)` roll runs (`0 > x` is false), then
            // the plain-day tile_wall 0 gate clears gnome_ok.
            if r.next_max(10) == 0 {
                let _ = r.next_max(3);
            }
            if r.next_max(3) != 0 {
                let first = r.next_max(6) == 0 || r.next_max(12) == 0;
                if first {
                    kind = Some(NpcKind::GlowingSnail); // 360
                } else if r.next_max(3) == 0 {
                    if r.next_max(4) == 0 && tile_matches {
                        // 260/259 arm (non-hardmode: no Next(3)) → 259.
                        kind = Some(NpcKind::FungiBulb);
                    } else {
                        kind = Some(if r.next_max(2) == 0 {
                            NpcKind::AnomuraFungus // 257
                        } else {
                            NpcKind::MushiLadybug // 258
                        });
                    }
                } else {
                    kind = Some(if r.next_max(2) == 0 {
                        NpcKind::ZombieMushroom // 254
                    } else {
                        NpcKind::ZombieMushroomHat // 255
                    });
                }
            }
            (r, kind)
        };
        let (mut guarded_hits, mut surface_bulbs) = (0, 0);
        for seed in 0..3000i32 {
            let mut rp = UnifiedRandom::new(seed);
            let out_p = pre_devourer_arms(&c_plain, &mut rp, 210, 300, 70, false);
            let (want_p, kind_p) = surface_ref(seed, false);
            assert_eq!(rp, want_p, "seed {seed}: mismatch stream");
            let mut rm = UnifiedRandom::new(seed);
            let out_m = pre_devourer_arms(&c_shroom, &mut rm, 210, 300, 70, false);
            let (want_m, kind_m) = surface_ref(seed, true);
            assert_eq!(rm, want_m, "seed {seed}: match stream");
            for (out, kind, label) in [
                (&out_p, kind_p, "mismatch"),
                (&out_m, kind_m, "match"),
            ] {
                match (out, kind) {
                    (Some(Some(n)), Some(k)) => {
                        assert_eq!(n.kind, k, "seed {seed}: {label} surface mushroom kind");
                        if k == NpcKind::FungiBulb {
                            assert_eq!(
                                (n.ai[0], n.ai[1]),
                                (210.0, 300.0),
                                "seed {seed}: 259 carries the spawn-tile anchor"
                            );
                        } else {
                            assert_eq!(
                                (n.ai[0], n.ai[1]),
                                (0.0, 0.0),
                                "seed {seed}: {k:?} has no ai0/ai1 anchor"
                            );
                        }
                    }
                    (None, None) => {}
                    _ => panic!("seed {seed}: {label} outcome disagrees with the C# replay"),
                }
            }
            assert_ne!(
                kind_p,
                Some(NpcKind::FungiBulb),
                "seed {seed}: mismatch tile never spawns 259"
            );
            if kind_m == Some(NpcKind::FungiBulb) {
                surface_bulbs += 1;
            }
            if rp != rm {
                guarded_hits += 1;
            }
        }
        assert!(surface_bulbs > 0, "matching tile spawns 259 FungiBulb");
        assert!(
            guarded_hits > 10,
            "the surface 260/259 tile guard never fired ({guarded_hits})"
        );

        // --- deep hardmode mushroom row (`:3681-3710`) ---
        let plain2 = ground_tall();
        let mut shroom2 = ground_tall();
        let ish2 = shroom2.index(210, 350);
        shroom2.tiles[ish2].kind = 70;
        let mut c_plain2 = ctx(&plain2, 350.0 * 16.0, true);
        c_plain2.flags.hard_mode = true;
        let mut c_shroom2 = ctx(&shroom2, 350.0 * 16.0, true);
        c_shroom2.flags.hard_mode = true;
        let deep_ref = |seed: i32, tile_matches: bool| -> (UnifiedRandom, Option<NpcKind>) {
            let mut r = UnifiedRandom::new(seed);
            let _ = r.next_max(10); // gnome roll
            let mut kind = None;
            if r.next_max(3) != 0 {
                if r.next_max(5) == 0 && tile_matches {
                    kind = Some(NpcKind::TruffleWorm); // 374
                } else {
                    let second = r.next_max(8) == 0;
                    if second {
                        kind = Some(NpcKind::GlowingSnail); // 360
                    } else if r.next_max(4) == 0 && tile_matches {
                        kind = Some(if r.next_max(3) != 0 {
                            NpcKind::GiantFungiBulb // 260
                        } else {
                            NpcKind::FungiBulb // 259
                        });
                    } else {
                        kind = Some(if r.next_max(2) == 0 {
                            NpcKind::AnomuraFungus // 257
                        } else {
                            NpcKind::MushiLadybug // 258
                        });
                    }
                }
            }
            (r, kind)
        };
        let (mut worms_match, mut worms_plain, mut deep_guarded) = (0, 0, 0);
        let (mut deep_giant, mut deep_bulb) = (0, 0);
        for seed in 0..8000i32 {
            let mut rp = UnifiedRandom::new(seed);
            let out_p = pre_devourer_arms(&c_plain2, &mut rp, 210, 350, 70, false);
            let (want_p, kind_p) = deep_ref(seed, false);
            assert_eq!(rp, want_p, "seed {seed}: deep mismatch stream");
            match (out_p, kind_p) {
                (Some(Some(n)), Some(k)) => {
                    assert_eq!(n.kind, k, "seed {seed}: mismatch spawns the unguarded arm");
                    assert_eq!(
                        (n.ai[0], n.ai[1]),
                        (0.0, 0.0),
                        "seed {seed}: mismatch kinds carry no anchor"
                    );
                    if k == NpcKind::TruffleWorm {
                        worms_plain += 1;
                    }
                }
                (None, None) => {}
                _ => panic!("seed {seed}: deep mismatch outcome disagrees with the C# replay"),
            }
            let mut rm = UnifiedRandom::new(seed);
            let out_m = pre_devourer_arms(&c_shroom2, &mut rm, 210, 350, 70, false);
            let (want_m, kind_m) = deep_ref(seed, true);
            assert_eq!(rm, want_m, "seed {seed}: deep match stream");
            match (out_m, kind_m) {
                (Some(Some(n)), Some(k)) => {
                    assert_eq!(n.kind, k, "seed {seed}: match spawns the matching arm");
                    if matches!(k, NpcKind::GiantFungiBulb | NpcKind::FungiBulb) {
                        assert_eq!(
                            (n.ai[0], n.ai[1]),
                            (210.0, 350.0),
                            "seed {seed}: {k:?} carries the spawn-tile anchor"
                        );
                    } else {
                        assert_eq!(
                            (n.ai[0], n.ai[1]),
                            (0.0, 0.0),
                            "seed {seed}: {k:?} has no ai0/ai1 anchor"
                        );
                    }
                    if k == NpcKind::TruffleWorm {
                        assert_eq!(n.kind.cs_id(), 374);
                        worms_match += 1;
                    }
                    if k == NpcKind::GiantFungiBulb {
                        deep_giant += 1;
                    }
                    if k == NpcKind::FungiBulb {
                        deep_bulb += 1;
                    }
                }
                (None, None) => {}
                _ => panic!("seed {seed}: deep match outcome disagrees with the C# replay"),
            }
            if rp != rm {
                deep_guarded += 1;
            }
        }
        assert_eq!(worms_plain, 0, "mismatch tile never spawns TruffleWorm");
        assert!(worms_match > 0, "matching tile spawns TruffleWorm");
        assert!(deep_giant > 0, "matching tile spawns 260 GiantFungiBulb");
        assert!(deep_bulb > 0, "matching tile spawns 259 FungiBulb");
        assert!(
            deep_guarded > 50,
            "the deep 260/259 tile guard never fired ({deep_guarded})"
        );

        // --- hardmode tile-60 row (`:3871-3920`), 175 AngryTrapper ---
        let plain3 = ground_tall();
        let mut trapper_w = ground_tall();
        let itr = trapper_w.index(210, 350);
        trapper_w.tiles[itr].kind = 60;
        let mut c_plain3 = ctx(&plain3, 350.0 * 16.0, true);
        c_plain3.flags.hard_mode = true;
        let mut c_match3 = ctx(&trapper_w, 350.0 * 16.0, true);
        c_match3.flags.hard_mode = true;
        let (mut plain_trappers, mut match_trappers, mut torted) = (0, 0, 0);
        for seed in 0..20_000i32 {
            let mut rp = UnifiedRandom::new(seed);
            let out_p = post_devourer_arms(
                &c_plain3, &mut rp, 210, 350, 60, false, false, false, true, false, false,
                false,
            );
            let mut rm = UnifiedRandom::new(seed);
            let out_m = post_devourer_arms(
                &c_match3, &mut rm, 210, 350, 60, false, false, false, true, false, false,
                false,
            );
            let kp = out_p.map(|o| o.map(|n| n.kind));
            let km = out_m.map(|o| o.map(|n| n.kind));
            // 175 AngryTrapper only comes from the guarded tail (`:3912`).
            if kp == Some(Some(NpcKind::AngryTrapper)) {
                plain_trappers += 1;
            }
            if kp == Some(Some(NpcKind::GiantTortoise)) {
                torted += 1;
            }
            if km == Some(Some(NpcKind::AngryTrapper)) {
                match_trappers += 1;
                assert_eq!(
                    kp,
                    Some(Some(NpcKind::GiantTortoise)),
                    "seed {seed}: the mismatch row falls to the 153 else arm"
                );
                assert_eq!(rp, rm, "seed {seed}: the tile guard adds no draw");
            }
            if km == Some(Some(NpcKind::GiantTortoise)) {
                torted += 1;
            }
        }
        assert_eq!(plain_trappers, 0, "the mismatch row never spawns 175");
        assert!(match_trappers > 0, "the matching tile-60 row spawns 175");
        assert!(torted > 0, "the 153 GiantTortoise else arm still spawns");
    }

    /// A03-0041 / `NPC.cs:1203,1243-1254,3775`: `post_devourer_arms` reads the
    /// chosen-tile `surfaceSpawn` flag (remix/dual-dungeon override included)
    /// for its surfaceSpawn arms instead of re-deriving `spawnTileY <=
    /// worldSurface`; `below` stays the raw worldSurface test.
    #[test]
    fn a03_0041_post_devourer_surface_spawn_uses_chosen_flag() {
        let w = ground_tall(); // world_surface 310
        let sweep = |y_tile: i32, surface_spawn: bool| -> i32 {
            let mut c = ctx(&w, y_tile as f32 * TILE_PX, false);
            c.flags.hard_mode = true;
            let mut wraiths = 0;
            for seed in 0..3000i32 {
                let mut rng = UnifiedRandom::new(seed);
                if let Some(Some(n)) = post_devourer_arms(
                    &c,
                    &mut rng,
                    210,
                    y_tile,
                    1,
                    false,
                    false,
                    false,
                    false,
                    false,
                    false,
                    surface_spawn,
                ) {
                    if n.kind == NpcKind::Wraith {
                        wraiths += 1;
                    }
                }
            }
            wraiths
        };
        // Raw below-surface row (350 > 310) with the chosen flag on → Wraith.
        assert_eq!(
            sweep(350, false),
            0,
            "raw below-surface row with surfaceSpawn=false refuses Wraith"
        );
        assert!(
            sweep(350, true) > 0,
            "chosen surfaceSpawn=true lets the below-surface row spawn Wraith (82)"
        );
        // Raw surface row (300 <= 310) with the chosen flag off → no Wraith.
        assert_eq!(
            sweep(300, false),
            0,
            "chosen surfaceSpawn=false suppresses the surfaceSpawn arms"
        );
        assert!(sweep(300, true) > 0, "surfaceSpawn=true on a surface row spawns Wraith");
    }

    /// A03-0042 / `NPC.cs:8468-8471`, `:17836-17851`: natural-spawn slime
    /// variants apply the For-the-Worthy `sizeScaleOverride` re-curve
    /// `(s + s*s) / 2f` (green 0.9 -> 0.855, box 24x18 -> 20x15) to scale,
    /// box and placement.
    #[test]
    fn a03_0042_ftw_slime_variants_recurve_size_scale() {
        use tr_core::seeds::SeedFlags;
        // C# constants: green 0.9 -> (0.9 + 0.81) / 2 = 0.855; (int)(24*0.855)
        // = 20, (int)(18*0.855) = 15. Classic box: 21 x 17 (18*0.9 = 16 -> ++).
        assert_eq!(SlimeVariant::Green.hitbox_for(true), (20, 15));
        assert_eq!(SlimeVariant::Green.hitbox_for(false), (21, 17));
        assert_eq!(
            SlimeVariant::Blue.hitbox_for(true),
            (24, 18),
            "type 1 Blue never rides SetDefaults_ForNetId and keeps scale 1.0"
        );
        let mut w = ground_tall();
        w.seeds.insert(SeedFlags::FOR_THE_WORTHY);
        let c = ctx(&w, 300.0 * 16.0, true);
        // A seed with a missed `RollLuck(180)` so the row keeps Green.
        let seed = (0..20_000i32)
            .find(|&s| UnifiedRandom::new(s).next_max(180) != 0)
            .expect("a miss seed for RollLuck(180)");
        let mut rng = UnifiedRandom::new(seed);
        let npc = spawn_slime_row(&c, &mut rng, 210, 300, SlimeVariant::Green)
            .expect("the green slime row spawns");
        assert_eq!(npc.slime, SlimeVariant::Green);
        assert_eq!(npc.size(), (20.0, 15.0), "FTW re-curved box");
        assert_eq!(npc.scale, SlimeVariant::Green.effective_scale(true));
        assert!(
            (npc.scale - 0.855).abs() < 1e-6,
            "re-curved scale {}",
            npc.scale
        );
        assert_eq!(npc.x, 210.0 * TILE_PX + 8.0 - 20.0 * 0.5);
        assert_eq!(npc.y, 300.0 * TILE_PX - 15.0);

        // spawn_basic_slime_tile: every variant on the FTW world carries its
        // re-curved box and scale (`slime_at_tile` reseats by `size()`).
        let mut saw_non_blue = false;
        for s in 1..200i32 {
            let mut rng = UnifiedRandom::new(s);
            if let Some(n) = spawn_basic_slime_tile(&c, &mut rng, 210, 300, true, 1) {
                let (ew, eh) = n.slime.hitbox_for(true);
                assert_eq!(
                    n.size(),
                    (ew as f32, eh as f32),
                    "seed {s}: {:?} FTW size()",
                    n.slime
                );
                assert_eq!(n.scale, n.slime.effective_scale(true), "seed {s}: scale");
                assert_eq!(
                    n.y,
                    300.0 * TILE_PX - eh as f32,
                    "seed {s}: Bottom reseated on the spawn row"
                );
                if n.slime != SlimeVariant::Blue {
                    saw_non_blue = true;
                    assert_ne!(
                        n.scale,
                        n.slime.stats().scale,
                        "seed {s}: FTW re-curve changes the {:?} scale",
                        n.slime
                    );
                }
            }
        }
        assert!(saw_non_blue, "the surface ladder yielded only Blue slimes");

        // Npc::spawn_slime_variant: classic keeps no override, FTW pins the box.
        let flat = |ftw_seed: bool| -> World {
            let mut w = World::new("s".into(), 400, 200);
            for x in 0..400 {
                let i = w.index(x, 100);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
            w.compute_column_surface();
            if ftw_seed {
                w.seeds.insert(SeedFlags::FOR_THE_WORTHY);
            }
            w
        };
        let wc = flat(false);
        let classic = Npc::spawn_slime_variant(&wc, 210, SlimeVariant::Purple)
            .expect("classic purple slime spawns");
        assert_eq!(classic.size_override, None);
        let (cw, ch) = SlimeVariant::Purple.hitbox_for(false);
        assert_eq!(classic.size(), (cw as f32, ch as f32));
        let wf2 = flat(true);
        let ftw = Npc::spawn_slime_variant(&wf2, 210, SlimeVariant::Purple)
            .expect("FTW purple slime spawns");
        let (fw, fh) = SlimeVariant::Purple.hitbox_for(true);
        assert_eq!(ftw.size_override, Some((fw as f32, fh as f32)));
        assert_eq!(ftw.size(), (fw as f32, fh as f32));
        assert_eq!(ftw.scale, SlimeVariant::Purple.effective_scale(true));
    }

    /// A03-0043 / `NPC.cs:6007` -> `:81731-81741`: `spawn_faelings`'
    /// Shimmerfly `NewNPC` pays the For-the-Worthy `Main.rand.Next(3)` draw
    /// once per spawned Shimmerfly on the caller's stream.
    #[test]
    fn a03_0043_spawn_faelings_pays_ftw_new_npc_draw() {
        use tr_core::seeds::SeedFlags;
        use tr_core::tile::LiquidKind;
        let mut w = World::new("t".into(), 400, 300);
        // A shimmer pool in the off-screen right band of the spawn area
        // (player at tile 100,100: spawn x 16..184, safe x 38..162, screen
        // edge ~164.5 tiles).
        for x in 165..185 {
            for y in 70..95 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
                w.tiles[i].set_liquid_kind(LiquidKind::Shimmer);
            }
        }
        let player_pos = (100.0 * TILE_PX, 100.0 * TILE_PX);
        let player_center = (
            player_pos.0 + crate::player::WIDTH * 0.5,
            player_pos.1 + crate::player::HEIGHT * 0.5,
        );
        let area = SpawnAreaInputs::default();
        let (spawn_area, safe_area) = spawn_area_rects_for(&w, player_pos, area);
        // Replay the scan draws (`:5984`, `:5991-5992`) and the per-spawn FTW
        // draw: every `num` faeling finds the pool and spawns.
        let replay = |seed: i32, ftw: bool| -> (UnifiedRandom, i32) {
            let mut r = UnifiedRandom::new(seed);
            let num = r.next_range(2, 6);
            let mut spawned = 0;
            for _ in 0..num {
                for _ in 0..1000 {
                    let num3 = r.next_range(spawn_area.left, spawn_area.right);
                    let mut num4 = r.next_range(spawn_area.top, spawn_area.bottom);
                    let shimmer = w.tile(num3, num4).is_some_and(|t| {
                        t.liquid > 0 && t.liquid_kind() == LiquidKind::Shimmer
                    });
                    if !shimmer {
                        continue;
                    }
                    while w.tile(num3, num4).is_some_and(|t| t.liquid > 0) {
                        num4 -= 1;
                    }
                    if !safe_area.contains_tile(num3, num4)
                        && not_on_player_screen(player_center, num3, num4)
                    {
                        if ftw {
                            let _ = r.next_max(3);
                        }
                        spawned += 1;
                        break;
                    }
                }
            }
            (r, spawned)
        };
        let seed = 7;
        // Classic world: no FTW draw.
        let mut rng_c = UnifiedRandom::new(seed);
        let mut npcs_c = Vec::new();
        let n_c =
            spawn_faelings(&w, &mut npcs_c, player_pos, area, player_center, &[], &mut rng_c);
        let (want_c, spawned_c) = replay(seed, false);
        assert_eq!(n_c, spawned_c, "classic spawned count");
        assert!(n_c >= 2, "the pool sits in the spawn area");
        assert_eq!(npcs_c.len(), n_c as usize);
        assert_eq!(rng_c, want_c, "classic: no NewNPC draw on the stream");
        // For-the-Worthy world: one Next(3) per spawned Shimmerfly.
        let mut wf = w.clone();
        wf.seeds.insert(SeedFlags::FOR_THE_WORTHY);
        let mut rng_f = UnifiedRandom::new(seed);
        let mut npcs_f = Vec::new();
        let n_f =
            spawn_faelings(&wf, &mut npcs_f, player_pos, area, player_center, &[], &mut rng_f);
        let (want_f, spawned_f) = replay(seed, true);
        assert_eq!(n_f, spawned_f, "FTW spawned count");
        assert_eq!(n_f, n_c, "same geometry: same faeling count");
        assert_eq!(rng_f, want_f, "FTW: one Next(3) per spawned Shimmerfly");
        assert_ne!(rng_f, rng_c, "the FTW draw advanced the stream");
        assert!(npcs_f.iter().all(|n| n.kind == NpcKind::Shimmerfly));
    }

    /// A03-0093 / `NPC.cs:8390-8394`, `:81729-81771`: `NewNPC` leaves
    /// `direction`/`oldDirection` 0; the King Slime `SpawnBoss` helper must
    /// not stamp a facing.
    #[test]
    fn a03_0093_king_slime_spawn_leaves_direction_zero() {
        let w = ground_tall();
        let mut rng = UnifiedRandom::new(12345);
        let king = spawn_king_slime_on_player(
            &w,
            (200.0 * TILE_PX, 290.0 * TILE_PX),
            (200.0 * TILE_PX + 10.0, 290.0 * TILE_PX + 21.0),
            0,
            false,
            &[],
            0,
            &mut rng,
        )
        .expect("the flat ground yields a spawn tile");
        assert_eq!(king.facing, 0, "NewNPC ctor direction = 0");
        assert_eq!(king.old_direction, 0, "NewNPC ctor oldDirection = 0");
    }

    /// A03-0020 / `NPC.cs:405-409`, `:1297-1382`: a Celestial Pillar zone
    /// (`Player.ZoneTower*`, fed from `SceneMetrics.close_enough_to_*_tower()`)
    /// forces `invaders` + `ignoreSafeWalls` and `spawn_npc_at_raw`'s pillar
    /// ladder picks only that pillar's roster before skyMob / invaders.
    #[test]
    fn a03_0020_pillar_zone_runs_the_pillar_ladder() {
        let w = World::new("t".into(), 1000, 700);
        let cases: [(fn(&mut SpawnFlags), &[NpcKind]); 4] = [
            (
                |f| f.zone_tower_nebula = true,
                &[
                    NpcKind::Predictor,
                    NpcKind::NebulaBeast,
                    NpcKind::BrainSuckler,
                    NpcKind::NebulaFloater,
                ],
            ),
            (
                |f| f.zone_tower_vortex = true,
                &[
                    NpcKind::VortexSoldier,
                    NpcKind::VortexAlien,
                    NpcKind::VortexRifleman,
                    NpcKind::VortexHunter,
                ],
            ),
            (
                |f| f.zone_tower_stardust = true,
                &[
                    NpcKind::StardustSoldier,
                    NpcKind::StardustSpiderBig,
                    NpcKind::StardustJellyfishBig,
                    NpcKind::StardustWormHead,
                    NpcKind::StardustCellBig,
                ],
            ),
            (
                |f| f.zone_tower_solar = true,
                &[
                    NpcKind::SolarSpearman,
                    NpcKind::SolarSelenian,
                    NpcKind::SolarCorite,
                    NpcKind::SolarCrawltipedeHead,
                    NpcKind::SolarSroller,
                    NpcKind::SolarDrakomireRider,
                    NpcKind::SolarDrakomire,
                ],
            ),
        ];
        for (set_flag, allowed) in cases {
            for seed in 0..32 {
                let mut c = ctx(&w, 290.0 * 16.0, true);
                set_flag(&mut c.flags);
                c.flags.ignore_safe_walls = true;
                // The SetSpawnFlags tower OR (`NPC.cs:405-409`).
                c.invaders = true;
                let mut rng = UnifiedRandom::new(seed);
                let mut extras = Vec::new();
                let mut ftw = false;
                let n = spawn_npc_at_raw(
                    &c,
                    &mut rng,
                    500,
                    300 * 16,
                    false,
                    false,
                    false,
                    &mut extras,
                    &mut ftw,
                )
                .expect("the pillar ladder is terminal and always picks a nonzero id");
                assert!(
                    allowed.contains(&n.kind),
                    "seed {seed}: cs_id {} is not in the active pillar roster",
                    n.kind.cs_id()
                );
                assert_eq!(n.hp, n.max_hp);
            }
        }
        // `CountNPCS` caps: a living Crawltipede (412, cap 1) is never picked;
        // with two Spearmen (518, cap 2) the 518 roll re-rolls away.
        let counts: Vec<u16> = vec![412, 518, 518];
        for seed in 0..64 {
            let mut c = ctx(&w, 290.0 * 16.0, true);
            c.flags.zone_tower_solar = true;
            c.invaders = true;
            c.moon_npc_counts = &counts;
            let mut rng = UnifiedRandom::new(seed);
            let mut extras = Vec::new();
            let mut ftw = false;
            let n = spawn_npc_at_raw(
                &c,
                &mut rng,
                500,
                300 * 16,
                false,
                false,
                false,
                &mut extras,
                &mut ftw,
            )
            .expect("the solar ladder is terminal");
            assert!(
                !matches!(n.kind, NpcKind::SolarCrawltipedeHead | NpcKind::SolarSpearman),
                "capped kinds never spawn (seed {seed})"
            );
        }
        // `FindSpawnTile`'s house-wall refusal (`NPC.cs:977`) is gated on
        // `!ignoreSafeWalls`; the new flags default off.
        let src = include_str!("spawner.rs");
        let prod = &src[..src.find("#[cfg(test)]\nmod tests {").expect("mod tests")];
        assert!(prod.contains("if solid || (!ctx.flags.ignore_safe_walls && house_wall) {"));
        let d = SpawnFlags::default();
        assert!(
            !d.zone_tower_solar
                && !d.zone_tower_vortex
                && !d.zone_tower_nebula
                && !d.zone_tower_stardust
                && !d.ignore_safe_walls
        );
    }

    /// A03-0030 / `NPC.cs:1652-1655`: the wall-244 living-tree ladder draws
    /// `BirthdayParty.PartyIsUp && Main.rand.Next(3) != 0` -> PartyBunny (540)
    /// between the xmas (337) arm and the `Next(3) == 0` critter pick.
    #[test]
    fn a03_0030_wall244_party_bunny_arm() {
        let mut w = ground(); // 64x800, world_surface 30, rock_layer 40
        let i = w.index(32, 24);
        w.tiles[i].wall = 244; // `get_spawn_wall_type` reads the cell above
        w.party_genuine = true;
        let y = 25 * 16;
        let c = ctx(&w, y as f32, true);
        let mut party = 0usize;
        for seed in 1..400u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut mirror = UnifiedRandom::new(seed as i32);
            // gnome RollLuck(1 + 10/10 = 2), GoldBunny 400, SquirrelGold 400.
            let gnome = mirror.next_max(2) == 0;
            let gold1 = !gnome && mirror.next_max(400) == 0;
            let gold2 = !gnome && !gold1 && mirror.next_max(400) == 0;
            let early = gnome || gold1 || gold2;
            let party_hit = !early && mirror.next_max(3) != 0;
            let got = spawn_wall244_critter(&c, &mut rng, 32, y, 244, false)
                .expect("wall 244 arm is taken")
                .expect("critter spawns");
            if party_hit {
                assert_eq!(got.kind, NpcKind::PartyBunny, "seed {seed}");
                assert_eq!(rng.peek(), mirror.peek(), "seed {seed}: party Next(3)");
                party += 1;
            } else if early {
                assert!(
                    matches!(
                        got.kind,
                        NpcKind::Gnome | NpcKind::GoldBunny | NpcKind::SquirrelGold
                    ),
                    "seed {seed}: {got:?}"
                );
            } else {
                assert!(
                    matches!(
                        got.kind,
                        NpcKind::Squirrel | NpcKind::SquirrelRed | NpcKind::Bunny
                    ),
                    "seed {seed}: {got:?}"
                );
            }
        }
        assert!(party > 0, "the party arm never fired over the sweep");
        // No party: 540 never spawns.
        let mut w_off = w.clone();
        w_off.party_genuine = false;
        let c_off = ctx(&w_off, y as f32, true);
        for seed in 1..400u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(Some(n)) = spawn_wall244_critter(&c_off, &mut rng, 32, y, 244, false) {
                assert_ne!(n.kind, NpcKind::PartyBunny, "seed {seed}: no party, no 540");
            }
        }
    }

    /// A03-0031 / `NPC.cs:1225`, `:1248`, `:4209` et al.: the day/night gates
    /// read `Main.dayTime` (`ctx.day_time`), never the `Spawner.dayTime` field
    /// the remix block overwrites. A remix surface spawn at tile y=295 sits
    /// above `worldSurface + 5`, so the field is forced false; a day call
    /// (`Main.dayTime = true`) must still run the day chain, not the night
    /// ladder.
    #[test]
    fn a03_0031_remix_day_gates_read_main_day_time() {
        let mut w = ground_tall();
        w.seeds.insert(tr_core::seeds::SeedFlags::REMIX);
        let day = ctx(&w, 295.0 * 16.0, true);
        let mut spawns = 0usize;
        for seed in 1..2000u64 {
            if let Some((kind, _)) = outcome(&day, seed) {
                assert!(
                    !matches!(kind, NpcKind::Zombie | NpcKind::DemonEye),
                    "seed {seed}: remix day ran the night ladder: {kind:?}"
                );
                spawns += 1;
            }
        }
        assert!(spawns > 0, "the remix day chain never spawned");
        let night = ctx(&w, 295.0 * 16.0, false);
        let mut night_kinds = 0usize;
        for seed in 1..2000u64 {
            if let Some((kind, _)) = outcome(&night, seed) {
                if matches!(kind, NpcKind::Zombie | NpcKind::DemonEye) {
                    night_kinds += 1;
                }
            }
        }
        assert!(night_kinds > 0, "remix night never ran the night ladder");
        let src = include_str!("spawner.rs");
        let prod = &src[..src.find("#[cfg(test)]\nmod tests {").expect("mod tests")];
        assert!(prod.contains("let day_time = ctx.day_time;"));
        assert!(!prod.contains("chosen.day_time"));
    }

    /// A03-0032 / `NPC.cs:1578-1581`, `:43924-43931`: the graveyard Statue
    /// Mimic arm (690) — `downedBoss3 && ZoneGraveyard && !noWorms &&
    /// RollBadLuckExtreme(25) == 0 && !AnyNPCs(690) &&
    /// IsThisAGoodPlaceForAStatueMimic` — spawns at `spawnTileX * 16 + 2`.
    #[test]
    fn a03_0032_graveyard_statue_mimic_arm() {
        let mut w = World::new("t".into(), 64, 800);
        w.world_surface = 30.0;
        w.rock_layer = 40.0;
        // SolidTile2 floor under (32, 60) and (33, 60); headroom rows empty.
        for x in [32, 33] {
            let i = w.index(x, 60);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        w.compute_chunks();
        let mut c = ctx(&w, 60.0 * 16.0, true);
        c.flags.downed_boss3 = true;
        c.flags.zone_graveyard = true;
        let (nw, nh) = NpcKind::StatueMimic.size();
        let mut mimics = 0usize;
        for seed in 1..4000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&c, &mut rng, 32, 60 * 16, false, false, false) {
                if n.kind == NpcKind::StatueMimic {
                    mimics += 1;
                    assert_eq!(
                        n.x,
                        32.0 * TILE_PX + 2.0 - nw * 0.5,
                        "seed {seed}: the +2 px X anchor"
                    );
                    assert_eq!(n.y, 60.0 * TILE_PX - nh, "seed {seed}: Bottom = Y");
                    assert_eq!(n.old_x, n.x, "seed {seed}: old_x synced");
                    assert_eq!(
                        n.despawn_timer,
                        Npc::NEW_NPC_TIME_LEFT,
                        "seed {seed}: the NewNPC 937 window"
                    );
                }
            }
        }
        assert!(mimics > 0, "the graveyard Statue Mimic arm never fired");
        // No Skeletron: the arm short-circuits and 690 never spawns.
        let mut c_no_boss = ctx(&w, 60.0 * 16.0, true);
        c_no_boss.flags.zone_graveyard = true;
        for seed in 1..4000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&c_no_boss, &mut rng, 32, 60 * 16, false, false, false) {
                assert_ne!(n.kind, NpcKind::StatueMimic, "seed {seed}: no Skeletron, no 690");
            }
        }
        // Blocked headroom over the right column: IsThisAGoodPlaceForAStatueMimic
        // is false, so 690 never spawns.
        let mut w_blocked = w.clone();
        let bi = w_blocked.index(33, 59);
        w_blocked.tiles[bi].kind = 1;
        w_blocked.tiles[bi].flags |= FLAG_ACTIVE;
        let mut c_blocked = ctx(&w_blocked, 60.0 * 16.0, true);
        c_blocked.flags.downed_boss3 = true;
        c_blocked.flags.zone_graveyard = true;
        for seed in 1..4000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&c_blocked, &mut rng, 32, 60 * 16, false, false, false) {
                assert_ne!(
                    n.kind,
                    NpcKind::StatueMimic,
                    "seed {seed}: blocked headroom, no 690"
                );
            }
        }
    }

    /// A03-0033 / `NPC.cs:1718-1742`, `:2008-2015`: `ZoneCorrupt` is the
    /// explicit flag (both corrupt and crimson can be true at once; corrupt
    /// wins), not `zone_evil && !zone_crimson`.
    #[test]
    fn a03_0033_zone_corrupt_uses_zone_corrupt_flag() {
        let w = ground_tall();
        let mut c = ctx(&w, 400.0 * 16.0, true);
        c.flags.hard_mode = true;
        c.flags.zone_evil = true;
        c.flags.zone_corrupt = true;
        c.flags.zone_crimson = true;
        // y=400: rock_layer (320) < y <= (rock_layer*2 + height)/3, so
        // num10 = 1.3 * 0.85 and (50f * num10) as i32 is the worm denom.
        let denom = (50.0f32 * (1.3f32 * 0.85)) as i32;
        let hit_seed = (1..20_000u64)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s as i32);
                r.next_max(20) != 0
                    && r.next_max(denom) != 0
                    && r.next_max(denom) != 0
                    && r.next_max(5) != 0
            })
            .expect("a seed reaching the desert roster");
        let expected_both = [
            NpcKind::DesertGhoulCorruption,
            NpcKind::DesertGhoulCorruption,
            NpcKind::DesertGhoulCrimson,
            NpcKind::DesertGhoulCrimson,
            NpcKind::DesertDjinn,
            NpcKind::DesertLamiaDark,
            NpcKind::DesertBeast,
        ];
        let mut r = UnifiedRandom::new(hit_seed as i32);
        let _ = r.next_max(20);
        let _ = r.next_max(denom);
        let _ = r.next_max(denom);
        let _ = r.next_max(5);
        let pick = r.next_max(7) as usize;
        let mut rng = UnifiedRandom::new(hit_seed as i32);
        let got = spawn_underground_desert_arm(&c, &mut rng, 210, 400 * 16, false, true, false)
            .expect("the desert arm is taken")
            .expect("the roster pick spawns");
        assert_eq!(
            got.kind, expected_both[pick],
            "ZoneCorrupt && ZoneCrimson: the 7-entry [525,525,526,526,533,529,532] list"
        );
        assert_eq!(rng.peek(), r.peek(), "one Next(7) over the 7-entry list");
        // Crimson only: the 5-entry crimson list.
        c.flags.zone_corrupt = false;
        let expected_crimson = [
            NpcKind::DesertGhoulCrimson,
            NpcKind::DesertGhoulCrimson,
            NpcKind::DesertDjinn,
            NpcKind::DesertLamiaDark,
            NpcKind::DesertBeast,
        ];
        let mut r = UnifiedRandom::new(hit_seed as i32);
        let _ = r.next_max(20);
        let _ = r.next_max(denom);
        let _ = r.next_max(denom);
        let _ = r.next_max(5);
        let pick = r.next_max(5) as usize;
        let mut rng = UnifiedRandom::new(hit_seed as i32);
        let got = spawn_underground_desert_arm(&c, &mut rng, 210, 400 * 16, false, true, false)
            .flatten()
            .expect("the crimson roster spawns");
        assert_eq!(got.kind, expected_crimson[pick], "crimson-only roster");
        assert_eq!(rng.peek(), r.peek(), "one Next(5) over the 5-entry list");

        // `NPC.cs:2008-2015` water critter arm: an inland surface pool picks
        // CorruptGoldfish (57) on ZoneCorrupt even with ZoneCrimson set.
        let mut w = World::new("t".into(), 400, 700);
        for x in 0..400 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 280.0;
        w.rock_layer = 320.0;
        w.spawn_x = 200;
        w.spawn_y = 296;
        w.compute_column_surface();
        w.compute_chunks();
        for cx in 205..216 {
            for y in 330..340 {
                let i = w.index(cx, y);
                w.tiles[i] = Tile::default();
                w.tiles[i].liquid = 255;
            }
        }
        let mut cw = ctx(&w, 330.0 * 16.0, false);
        cw.flags.zone_evil = true;
        cw.flags.zone_corrupt = true;
        cw.flags.zone_crimson = true;
        let (mut corrupt, mut crimson) = (0usize, 0usize);
        for seed in 1..3000u64 {
            match outcome_at(&cw, seed, 340 * 16) {
                Some((NpcKind::CorruptGoldfish, _)) => corrupt += 1,
                Some((NpcKind::CrimsonGoldfish, _)) => crimson += 1,
                _ => {}
            }
        }
        assert!(
            corrupt > 0,
            "ZoneCorrupt && ZoneCrimson must still pick 57 (CorruptGoldfish)"
        );
        assert_eq!(
            crimson, 0,
            "the corrupt arm wins over crimson (NPC.cs:2008-2015)"
        );
    }

    /// A03-0034 / `NPC.cs:81751`: each multi-spawn extra is its own `SpawnNPC`
    /// -> `NewNPC`, so it leaves with `timeLeft = (int)(activeTime * 1.25)` =
    /// 937 like the primary (the pre-fix extras kept the `Npc::new` -1).
    #[test]
    fn a03_0034_extras_get_new_npc_window() {
        let mut w = World::new("t".into(), 800, 700);
        for x in 0..800 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: if y == 300 { 2 } else { 1 },
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.spawn_x = 400;
        w.spawn_y = 296;
        w.time = 0.0;
        w.firefly_friendly = 1; // the night firefly gate always hits
        w.firefly_multiple = 2; // extras roll Next(2): hits and misses
        w.stink_bug_chance = 1_000_000;
        w.butterfly_chance = 1_000_000;
        w.compute_column_surface();
        w.compute_chunks();
        let night = ctx(&w, 300.0 * 16.0, false);
        let mut extras_total = 0usize;
        for seed in 1..=200u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut extras = Vec::new();
            let primary = spawn_npc_at_extras(
                &night, &mut rng, 400, 300 * 16, false, false, true, &mut extras,
            )
            .unwrap_or_else(|| panic!("seed {seed}: the firefly gate always hits at night"));
            assert_eq!(primary.kind, NpcKind::Firefly, "seed {seed}");
            assert_eq!(
                primary.despawn_timer,
                Npc::NEW_NPC_TIME_LEFT,
                "seed {seed}: the primary keeps the 937 NewNPC window"
            );
            for extra in &extras {
                assert_eq!(extra.kind, NpcKind::Firefly, "seed {seed}");
                assert_eq!(
                    extra.despawn_timer,
                    Npc::NEW_NPC_TIME_LEFT,
                    "seed {seed}: every extra gets the 937 NewNPC window (A03-0034)"
                );
            }
            extras_total += extras.len();
        }
        assert!(extras_total > 0, "the firefly extra gates never hit");
    }

    /// A03-0035 / `NPC.cs:2814`, `:3234`: the moon-event ladders gate on the
    /// RAW `(Main.remixWorld || spawnTileY <= Main.worldSurface) && !Main.dayTime`
    /// — not on the chosen-tile `surfaceSpawn`/`dayTime` overrides
    /// (`NPC.cs:1243-1254`). A Remix world at a night depth below
    /// `worldSurface` whose `surfaceSpawn` stays false still runs the Frost
    /// Moon ladder (and the dispatch replays it exactly).
    #[test]
    fn a03_0035_remix_deep_night_moon_runs_ladder_without_surface_spawn() {
        let mut w = World::new("t".into(), 400, 700);
        w.world_surface = 300.0;
        w.rock_layer = 400.0;
        w.snow_moon = true;
        w.wave_number = 5;
        w.seeds.insert(tr_core::seeds::SeedFlags::REMIX);
        let c = ctx(&w, 320.0 * 16.0, false);
        // Sanity: at this Remix depth band (worldSurface < y <= rockLayer-20)
        // the chosen-tile surfaceSpawn stays false (no Next(3) override).
        let mut probe = UnifiedRandom::new(1);
        let gy = find_ground_tile(&w, 210, 320);
        assert!(
            !set_spawn_flags_chosen_tile_tail(&c, 210, 320, gy, &mut probe).surface,
            "the Remix deep band must not set surfaceSpawn here"
        );
        let mut hits = 0usize;
        for seed in 1..=200u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let got = spawn_npc_at(&c, &mut rng, 210, 320 * 16, false, false, false);
            let mut replay = UnifiedRandom::new(seed as i32);
            replay_chosen_tile_head(&c, 210, 320, &mut replay);
            replay.next_max(7); // GetZombieSettings style roll (`NPC.cs:5608`)
            let pick = frost_moon_ladder(&c, &mut replay).and_then(NpcKind::moon_wave_kind);
            match pick {
                Some(kind) => {
                    let n = got.unwrap_or_else(|| panic!("seed {seed}: moon pick must spawn"));
                    assert_eq!(n.kind, kind, "seed {seed}: the frost ladder pick spawns");
                    hits += 1;
                }
                None => assert!(got.is_none(), "seed {seed}: no unported moon pick spawns"),
            }
        }
        assert!(hits > 0, "the Remix deep night moon ladder never spawned");
    }

    /// A03-0036 / `NPC.cs:4379`, `:81665`: the natural King Slime arm's
    /// `SpawnOnPlayer(target, 50)` routes through `SpawnBoss`, so the spawned
    /// King leaves the spawner with `timeLeft = 937 * 20 = 18740` (not the
    /// stock `NewNPC` 937).
    #[test]
    fn a03_0036_natural_king_slime_gets_spawn_boss_window() {
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        let mut w = World::new("t".into(), 800, 700);
        for x in 0..800 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 2, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.spawn_x = 100;
        w.spawn_y = 296;
        w.wind_speed_target = 0.5; // too windy: the cattail scan is skipped
        w.butterfly_chance = 1_000_000;
        w.stink_bug_chance = 1_000_000;
        w.compute_column_surface();
        w.compute_chunks();
        let mut c = ctx(&w, 300.0 * 16.0, true);
        c.player_center = (100.0 * 16.0 + 10.0, 300.0 * 16.0 - 21.0);
        c.player_pos = (100.0 * 16.0, 300.0 * 16.0 - 42.0);
        let mut king = None;
        for seed in 1..=5000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&c, &mut rng, 400, 300 * 16, false, false, false) {
                if n.kind == NpcKind::KingSlime {
                    king = Some(n);
                    break;
                }
            }
        }
        let k = king.expect("the natural King Slime arm fires within the sweep");
        assert_eq!(k.despawn_timer, 937 * 20, "SpawnBoss timeLeft *= 20 (18740)");
        assert_eq!(k.hp, k.max_hp);
    }

    /// A03-0037 / `NPC.cs:4383-4393`: the Palworld arm's
    /// `HasItem(5663)` / `HasItem(5664)` pair overrides `RollLuck(100) < 40`:
    /// 5663 alone forces 696 (Foxsparks), 5664 alone forces 695 (Cattiva);
    /// with neither the roll yields both.
    #[test]
    fn a03_0037_palworld_flag20_honours_has_item_overrides() {
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        let mut w = World::new("t".into(), 800, 700);
        for x in 0..800 {
            for y in 300..700 {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 2, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = 310.0;
        w.rock_layer = 320.0;
        w.spawn_x = 100;
        w.spawn_y = 296;
        w.wind_speed_target = 0.5; // too windy: the cattail scan is skipped
        w.butterfly_chance = 1_000_000;
        w.stink_bug_chance = 1_000_000;
        w.compute_column_surface();
        w.compute_chunks();
        let mut base = ctx(&w, 300.0 * 16.0, true);
        base.player_center = (100.0 * 16.0 + 10.0, 300.0 * 16.0 - 21.0);
        base.player_pos = (100.0 * 16.0, 300.0 * 16.0 - 42.0);
        // x=250: |x - spawnX| = 150 is inside the Palworld arm's `> width/8`
        // window (`NPC.cs:4381`).
        let run = |c: &SpawnContext<'_>| -> (usize, usize) {
            let (mut fox, mut cat) = (0usize, 0usize);
            for seed in 1..=6000u64 {
                let mut rng = UnifiedRandom::new(seed as i32);
                if let Some(n) = spawn_npc_at(c, &mut rng, 250, 300 * 16, false, false, false) {
                    match n.kind {
                        NpcKind::PalworldFoxsparksDistressed => fox += 1,
                        NpcKind::PalworldCattivaDistressed => cat += 1,
                        _ => {}
                    }
                }
            }
            (fox, cat)
        };
        let mut only_5663 = base;
        only_5663.flags.has_item_5663 = true;
        let (fox, cat) = run(&only_5663);
        assert!(fox > 0, "HasItem(5663) alone must force 696 (Foxsparks)");
        assert_eq!(cat, 0, "HasItem(5663) alone never yields 695");
        let mut only_5664 = base;
        only_5664.flags.has_item_5664 = true;
        let (fox, cat) = run(&only_5664);
        assert!(cat > 0, "HasItem(5664) alone must force 695 (Cattiva)");
        assert_eq!(fox, 0, "HasItem(5664) alone never yields 696");
        let (fox, cat) = run(&base);
        assert!(
            fox > 0 && cat > 0,
            "the baseline RollLuck(100) < 40 yields both kinds: {fox}/{cat}"
        );
    }

    /// A03-0038 / `NPC.cs:7970-8269`: the size-variant net ids -26..-45 and
    /// -54/-55 apply their `SetDefaultsFromNetId` scale row (scale, box,
    /// life/damage/defense/value * scale, `knockBackResist * (2 - scale)`),
    /// like the already-ported -15 / -46..-53 rows.
    #[test]
    fn a03_0038_size_variant_net_ids_scale_stats() {
        let w = ground();
        // (net_id, base kind, scale) from `NPC.cs:7970-8169`, `:8250-8269`.
        for (net_id, kind, scale) in [
            (-26i16, NpcKind::Zombie, 0.9f32),
            (-27, NpcKind::Zombie, 1.1),
            (-28, NpcKind::BaldZombie, 0.85),
            (-29, NpcKind::BaldZombie, 1.15),
            (-30, NpcKind::PincushionZombie, 0.93),
            (-31, NpcKind::PincushionZombie, 1.13),
            (-32, NpcKind::SlimedZombie, 0.89),
            (-33, NpcKind::SlimedZombie, 1.11),
            (-34, NpcKind::SwampZombie, 0.87),
            (-35, NpcKind::SwampZombie, 1.13),
            (-36, NpcKind::TwiggyZombie, 0.92),
            (-37, NpcKind::TwiggyZombie, 1.08),
            (-38, NpcKind::CataractEye, 1.15),
            (-39, NpcKind::SleepyEye, 1.1),
            (-40, NpcKind::DialatedEye, 0.9),
            (-41, NpcKind::GreenEye, 0.85),
            (-42, NpcKind::PurpleEye, 1.1),
            (-43, NpcKind::DemonEye, 1.15),
            (-44, NpcKind::FemaleZombie, 0.87),
            (-45, NpcKind::FemaleZombie, 1.05),
            (-54, NpcKind::ZombieRaincoat, 0.9),
            (-55, NpcKind::ZombieRaincoat, 1.1),
        ] {
            let base = Npc::spawn_caster(&w, 32, 100, kind).unwrap();
            let n = spawn_net_id_variant(&w, 32, 100, kind, net_id)
                .unwrap_or_else(|| panic!("net {net_id} resolves"));
            let (bw, bh) = kind.size();
            let ew = (bw * scale) as i32;
            let mut eh = (bh * scale) as i32;
            if eh == 16 || eh == 32 {
                eh += 1;
            }
            assert_eq!(n.kind, kind, "net {net_id} base kind");
            assert_eq!(n.scale, scale, "net {net_id} scale");
            assert_eq!(n.size(), (ew as f32, eh as f32), "net {net_id} box");
            assert_eq!(
                n.max_hp,
                (base.max_hp as f32 * scale) as i32,
                "net {net_id} life"
            );
            assert_eq!(n.hp, n.max_hp, "net {net_id} hp");
            assert_eq!(
                n.damage_override,
                Some((kind.contact_damage() as f32 * scale) as i32),
                "net {net_id} damage"
            );
            assert_eq!(
                n.defense_override,
                Some((base.defense() as f32 * scale) as i32),
                "net {net_id} defense"
            );
            assert_eq!(
                n.value_override,
                Some((base.value() * scale) as i32 as f32),
                "net {net_id} value"
            );
            assert!(
                (n.knock_back_resist() - base.knock_back_resist() * (2.0 - scale)).abs() < 1e-5,
                "net {net_id} knockBackResist"
            );
        }
        // -43 Demon Eye 2: 1.15x of the 30x32 / 60 hp eye.
        let eye = spawn_net_id_variant(&w, 32, 100, NpcKind::DemonEye, -43).unwrap();
        assert_eq!(eye.size(), (34.0, 36.0));
        assert_eq!(eye.max_hp, (60.0f32 * 1.15f32) as i32);
    }

    /// A03-0039 / `NPC.cs:414`, `:368-369`, `:3632`: `livingTree` is the
    /// PLAYER's tile wall == 244, not the spawn tile's wall. With the player
    /// standing in wall 244 (spawn tile wall 0) the living-tree gnome arm
    /// fires; outside the tree the spawn tile's own wall is irrelevant.
    #[test]
    fn a03_0039_living_tree_gnome_reads_player_tile_wall() {
        let build = |player_wall_244: bool, spawn_wall: u16| {
            let mut w = World::new("t".into(), 400, 700);
            w.world_surface = 310.0;
            w.rock_layer = 320.0;
            if player_wall_244 {
                let i = w.index(205, 230);
                w.tiles[i].wall = 244;
            }
            if spawn_wall != 0 {
                let j = w.index(210, 230);
                w.tiles[j].wall = spawn_wall;
            }
            w
        };
        // y=230 sits above the 0.8*worldSurface..1.1*worldSurface band of
        // `CheckToSpawnUndergroundGnomes` (248..341), so the living-tree arm
        // is the only natural gnome source here.
        let w_tree = build(true, 0);
        // Night: `(!Main.dayTime || tile[spawn].wall > 0)` needs either the
        // night arm or a non-zero spawn-tile wall (NPC.cs:3632); the player
        // tile stays the living-tree gate.
        let mut c = ctx(&w_tree, 230.0 * 16.0, false);
        c.player_center = (205.0 * 16.0, 230.0 * 16.0);
        c.player_pos = (205.0 * 16.0, 230.0 * 16.0);
        let mut gnomes = 0usize;
        for seed in 1..=600u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            if let Some(n) = spawn_npc_at(&c, &mut rng, 210, 230 * 16, false, false, false) {
                if n.kind == NpcKind::Gnome {
                    gnomes += 1;
                }
            }
        }
        assert!(
            gnomes > 0,
            "player tile wall 244 (livingTree) must enable the gnome arm"
        );
        // Spawn tile wall 1 (non-244) vs wall 0 with the player outside the
        // tree: the spawn tile's wall never decides the living-tree arm, so
        // the outcome and the RNG stream are identical seed for seed.
        let w1 = build(false, 1);
        let w0 = build(false, 0);
        let c1 = {
            let mut c = ctx(&w1, 230.0 * 16.0, false);
            c.player_center = (205.0 * 16.0, 230.0 * 16.0);
            c.player_pos = (205.0 * 16.0, 230.0 * 16.0);
            c
        };
        let c0 = {
            let mut c = ctx(&w0, 230.0 * 16.0, false);
            c.player_center = (205.0 * 16.0, 230.0 * 16.0);
            c.player_pos = (205.0 * 16.0, 230.0 * 16.0);
            c
        };
        for seed in 1..=300u64 {
            let mut r1 = UnifiedRandom::new(seed as i32);
            let mut r0 = UnifiedRandom::new(seed as i32);
            let n1 = spawn_npc_at(&c1, &mut r1, 210, 230 * 16, false, false, false);
            let n0 = spawn_npc_at(&c0, &mut r0, 210, 230 * 16, false, false, false);
            assert_eq!(n1.map(|n| n.kind), n0.map(|n| n.kind), "seed {seed}");
            assert_eq!(r1.peek(), r0.peek(), "seed {seed}");
        }
    }

    #[test]
    fn a03_0094_afk_no_ground_worms_latches_no_worms_on_chosen_tile() {
        // A03-0094 / `NPC.cs:412`, `:1053-1056`, `:423`: `noGroundWorms =
        // player.afkCounter >= 300`; a non-skyMob chosen tile latches
        // `noWorms = true`; the Shadow Candle clears `noGroundWorms`.
        assert!(chosen_tile_no_worms(false, true, false, false));
        assert!(chosen_tile_no_worms(false, false, false, true));
        assert!(
            !chosen_tile_no_worms(true, true, false, false),
            "skyMob skips the latch"
        );
        assert!(
            !chosen_tile_no_worms(false, true, true, false),
            "Shadow Candle clears noGroundWorms"
        );
        assert!(!chosen_tile_no_worms(false, false, false, false));

        // End-to-end: the AFK flag must open the same `no_worms` latch the
        // town block passes directly (fixture from `no_worms_gates_the_worm_arms`).
        let mut w = ground_tall();
        for x in 205..215 {
            for y in 335..352 {
                let i = w.index(x, y);
                w.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
            }
        }
        let mut c = ctx(&w, 350.0 * 16.0, true);
        c.flags.zone_evil = true;
        c.flags.zone_corrupt = true;
        let seed = (1..8000u64)
            .find(|&s| {
                let mut rng = UnifiedRandom::new(s as i32);
                spawn_npc_at(&c, &mut rng, 210, 350 * 16, false, false, false)
                    .is_some_and(|n| n.kind == NpcKind::GiantWormHead)
            })
            .expect("a GiantWormHead seed in the sweep");
        let mut c_afk = c;
        c_afk.flags.no_ground_worms = true;
        let mut r_afk = UnifiedRandom::new(seed as i32);
        let afk = spawn_npc_at(&c_afk, &mut r_afk, 210, 350 * 16, false, false, false)
            .map(|n| n.kind);
        let mut r_direct = UnifiedRandom::new(seed as i32);
        let direct = spawn_npc_at(&c, &mut r_direct, 210, 350 * 16, false, true, false)
            .map(|n| n.kind);
        assert_eq!(afk, direct, "AFK latch == direct no_worms");
        assert_ne!(afk, Some(NpcKind::GiantWormHead), "the worm arm is gated");
        assert_eq!(r_afk, r_direct, "the latch shifts no extra draw");
        // Shadow Candle (`:423`) clears noGroundWorms: the worm returns.
        let mut c_candle = c_afk;
        c_candle.flags.zone_shadow_candle = true;
        let mut r_candle = UnifiedRandom::new(seed as i32);
        assert_eq!(
            spawn_npc_at(&c_candle, &mut r_candle, 210, 350 * 16, false, false, false)
                .map(|n| n.kind),
            Some(NpcKind::GiantWormHead),
            "Shadow Candle clears noGroundWorms"
        );
    }

    #[test]
    fn a03_0095_beach_sand_critter_scan_uses_worldgen_solid_tile() {
        // A03-0095 / `NPC.cs:4415`: the Sea Turtle (625) / Dolphin (615)
        // column scan tests `WorldGen.SolidTile(spawnTileX, row)` — a sloped
        // tile is NOT solid there; the old loose TILE_SOLID predicate skipped
        // the air pocket above a slope and seated the critters lower.
        use tr_core::tile::Tile;
        let mut w = World::new("t".into(), 800, 700);
        w.world_surface = 110.0;
        w.rock_layer = 5.0;
        w.spawn_x = 300;
        w.spawn_y = 96;
        w.compute_column_surface();
        // Water rows 90..=99 over the sand floor 100 at columns 295..=305;
        // the spawn column x=300 is a beach edge (< 380), inland (>= 250) and
        // y=100 sits above oceanLevel (97.5), so `is_ocean` stays false and
        // the ocean arm does not claim the attempt.
        for cx in 295..306 {
            for y in 90..100 {
                let i = w.index(cx, y);
                w.tiles[i] = Tile::default();
                w.tiles[i].liquid = 255;
            }
            let i = w.index(cx, 100);
            w.tiles[i] = Tile::default();
            w.tiles[i].kind = 53;
        }
        // A sloped stone tile at row 89: loose TILE_SOLID says solid,
        // WorldGen.SolidTile says not solid (slope != 0).
        let ci = w.index(300, 89);
        w.tiles[ci] = Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[ci].flags |= FLAG_ACTIVE;
        w.tiles[ci].set_slope(1);
        let c = ctx(&w, 100.0 * 16.0, true);
        let (mut turtles, mut dolphins, mut others) = (0usize, 0usize, 0usize);
        for seed in 1..20_000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            let Some(n) = spawn_npc_at(&c, &mut rng, 300, 100 * 16, false, false, false) else {
                continue;
            };
            // Other arms (slimes/other critters) may appear on any seed; pin
            // the column/seat only for the beach sand critters this test owns.
            if !matches!(
                n.kind,
                NpcKind::SeaTurtle
                    | NpcKind::Dolphin
                    | NpcKind::Seahorse
                    | NpcKind::GoldSeahorse
                    | NpcKind::Pufferfish
            ) {
                continue;
            }
            let (nw, nh) = n.kind.size();
            assert_eq!(
                n.x,
                300.0 * TILE_PX + 8.0 - nw as f32 * 0.5,
                "seed {seed}: spawn column"
            );
            match n.kind {
                NpcKind::SeaTurtle => {
                    assert_eq!(
                        n.y,
                        91.0 * TILE_PX - nh as f32,
                        "seed {seed}: WorldGen.SolidTile pocket row (old loose scan gave 88)"
                    );
                    turtles += 1;
                }
                NpcKind::Dolphin => {
                    assert_eq!(n.y, 93.0 * TILE_PX - nh as f32, "seed {seed}: num49 row");
                    dolphins += 1;
                }
                NpcKind::Seahorse | NpcKind::GoldSeahorse | NpcKind::Pufferfish => {
                    assert_eq!(
                        n.y,
                        93.0 * TILE_PX - nh as f32,
                        "seed {seed}: falls back to num49 (old loose scan gave spawn_ty)"
                    );
                    others += 1;
                }
                _ => {}
            }
        }
        assert!(turtles > 0, "the beach sand-critter Sea Turtle arm never fired");
        assert!(dolphins > 0, "the beach sand-critter Dolphin arm never fired");
        assert!(others > 0, "the Seahorse/Pufferfish rows use num49");
    }

    #[test]
    fn a03_0096_slime_rows_seat_on_the_spawn_tile_without_surface_refusal() {
        // A03-0096 / `NPC.cs:4859-4866`, `:4874-4875`, `:81749`: `SpawnNPC(
        // spawnTileX * 16 + 8, spawnTileY * 16, type)` seats the slime on the
        // SPAWN row via `NewNPC`'s `Bottom = (X, Y)` — no column-surface
        // resolve and no collision/liquid refusal.
        let mut w = ground_tall(); // solid rows 300..700
        // A solid in the neighbour cell the 21-px box overlaps makes the
        // surface helper refuse (`collides_rect`); the direct spawn-row
        // builder never does.
        let bi = w.index(209, 299);
        w.tiles[bi] = Tile { kind: 1, ..Default::default() };
        w.tiles[bi].flags |= FLAG_ACTIVE;
        w.compute_column_surface();
        assert!(
            Npc::spawn_slime_variant(&w, 210, SlimeVariant::Yellow).is_none(),
            "the pre-fix surface helper refuses the blocked column"
        );
        let c = ctx(&w, 330.0 * 16.0, true);
        let n = slime_row(&c, 210, 330, SlimeVariant::Yellow)
            .expect("the direct spawn-row slime never refuses");
        let (bw, bh) = SlimeVariant::Yellow.hitbox_for(false);
        assert_eq!(n.kind, NpcKind::Slime);
        assert_eq!(n.slime, SlimeVariant::Yellow);
        assert_eq!(n.x, 210.0 * TILE_PX + 8.0 - bw as f32 * 0.5);
        assert_eq!(n.y, 330.0 * TILE_PX - bh as f32, "seated on spawnTileY");
        assert_eq!((n.hp, n.max_hp), (SlimeVariant::Yellow.stats().life, SlimeVariant::Yellow.stats().life));
        // Both arms use the direct row builder, never the surface helper.
        let src = include_str!("spawner.rs");
        let prod = &src[..src.find("#[cfg(test)]\nmod tests {").expect("mod tests")];
        assert!(
            !prod.contains("spawn_slime_variant("),
            "no surface-helper call left in prod"
        );
        assert!(prod.contains("slime_row(ctx, x, y / 16, variant)"));
        assert!(prod.contains("slime_row(ctx, x, y, variant)"));
    }

    #[test]
    fn a03_0097_any_helpful_fairies_gate_reads_the_ai2_state() {
        // A03-0097 / `NPC.cs:91109-91119`: only active 583-585 fairies with
        // `ai[2] > 1f` block the underground fairy spawn; the spawn itself
        // stamps `ai[2] = 2f` (`:3630`, covered by a02_0018).
        let w = ground_tall();
        let mut c = ctx(&w, 330.0 * 16.0, true);
        c.flags.fairy_log = true;
        let right = (230.0 * 16.0, 320.0 * 16.0);
        c.player_pos = right;
        c.player_center = (
            right.0 + crate::player::WIDTH * 0.5,
            right.1 + crate::player::HEIGHT * 0.5,
        );
        let is_fairy = |n: &Npc| {
            matches!(
                n.kind,
                NpcKind::FairyCritterPink
                    | NpcKind::FairyCritterGreen
                    | NpcKind::FairyCritterBlue
            )
        };
        let seed = (0..5000i32)
            .find(|&s| {
                let mut rng = UnifiedRandom::new(s);
                matches!(
                    pre_devourer_arms(&c, &mut rng, 210, 330, 1, false),
                    Some(Some(n)) if is_fairy(&n)
                )
            })
            .expect("a fairy seed within 5000 tries");
        // Control: no helpful fairy on the roster → the arm spawns the fairy.
        let mut rng = UnifiedRandom::new(seed);
        let n = pre_devourer_arms(&c, &mut rng, 210, 330, 1, false)
            .flatten()
            .expect("control fairy spawn");
        assert!(is_fairy(&n));
        assert_eq!(n.ai[2], 2.0, "A02-0018: ai[2] = 2f stamps the helpful state");
        // A helpful fairy (ai[2] > 1f) on the roster closes the gate.
        c.flags.helpful_fairy_active = true;
        let mut rng = UnifiedRandom::new(seed);
        assert!(
            !pre_devourer_arms(&c, &mut rng, 210, 330, 1, false)
                .flatten()
                .is_some_and(|n| is_fairy(&n)),
            "a helpful fairy must block the hit seed"
        );
        for s in 0..2000i32 {
            let mut rng = UnifiedRandom::new(s);
            if let Some(n) = pre_devourer_arms(&c, &mut rng, 210, 330, 1, false).flatten() {
                assert!(!is_fairy(&n), "seed {s}: helpful fairy gate leaked");
            }
        }
    }

    /// A05-C0103 / `NPC.cs:3640-3710`: the glowing-mushroom rows spawn the
    /// ported kinds 254-260; 259/260 (aiStyle 13) carry the spawn-tile anchor
    /// `ai[0..2] = (spawnTileX, spawnTileY)` (`:81756-81757`), the others stay
    /// unanchored, and no row consumes the roll with `Some(None)`.
    #[test]
    fn a5_c0103_mushroom_rows_spawn_all_ported_kinds() {
        let check_anchor = |n: &Npc, x: i32, y: i32, anchored: bool, label: &str| {
            if anchored {
                assert_eq!((n.ai[0], n.ai[1]), (x as f32, y as f32), "{label}: anchor");
            } else {
                assert_eq!((n.ai[0], n.ai[1]), (0.0, 0.0), "{label}: no anchor");
            }
        };
        for (id, kind) in [
            (254, NpcKind::ZombieMushroom),
            (255, NpcKind::ZombieMushroomHat),
            (256, NpcKind::FungoFish),
            (257, NpcKind::AnomuraFungus),
            (258, NpcKind::MushiLadybug),
            (259, NpcKind::FungiBulb),
            (260, NpcKind::GiantFungiBulb),
        ] {
            assert_eq!(
                crate::npc::kind_from_net_id(id).map(|(k, _)| k),
                Some(kind),
                "net id {id} resolves to its ported kind"
            );
            assert_eq!(kind.cs_id(), id as u16, "cs_id of {kind:?}");
        }
        let sweep = |c: &SpawnContext<'_>, y_tile: i32, tile_kind: u16, seeds: i32| -> Vec<Npc> {
            let mut spawned = Vec::new();
            for seed in 0..seeds {
                let mut rng = UnifiedRandom::new(seed);
                match pre_devourer_arms(c, &mut rng, 210, y_tile, tile_kind, false) {
                    Some(Some(n)) => spawned.push(n),
                    Some(None) => panic!("seed {seed}: mushroom row consumed the roll"),
                    None => {}
                }
            }
            spawned
        };
        let count = |v: &[Npc], k: NpcKind| v.iter().filter(|n| n.kind == k).count();

        // Water row (`:3640-3643`): hardmode tile 70 on water spawns 256, no draws.
        let w = ground_tall();
        let mut c = ctx(&w, 300.0 * 16.0, true);
        c.flags.hard_mode = true;
        for seed in 0..64i32 {
            let mut rng = UnifiedRandom::new(seed);
            let n = match pre_devourer_arms(&c, &mut rng, 210, 300, 70, true) {
                Some(Some(n)) => n,
                _ => panic!("seed {seed}: water row did not spawn 256"),
            };
            assert_eq!(n.kind, NpcKind::FungoFish, "seed {seed}: 256 FungoFish");
            check_anchor(&n, 210, 300, false, "256 FungoFish");
            let (fw, fh) = n.kind.size();
            assert_eq!(n.x, 210.0 * TILE_PX + 8.0 - fw * 0.5);
            assert_eq!(n.y, 300.0 * TILE_PX - fh);
        }

        // Surface row (`:3644-3680`), non-hardmode: 360/259 (match)/257/258/254/255.
        let mut w = ground_tall();
        let i = w.index(210, 300);
        w.tiles[i].kind = 70;
        let c = ctx(&w, 300.0 * 16.0, true);
        let spawned = sweep(&c, 300, 70, 6000);
        for n in &spawned {
            let anchored = matches!(n.kind, NpcKind::FungiBulb | NpcKind::GiantFungiBulb);
            check_anchor(n, 210, 300, anchored, "surface non-hardmode");
            assert_ne!(n.kind, NpcKind::GiantFungiBulb, "non-hardmode never spawns 260");
            assert!(
                matches!(
                    n.kind,
                    NpcKind::GlowingSnail
                        | NpcKind::FungiBulb
                        | NpcKind::AnomuraFungus
                        | NpcKind::MushiLadybug
                        | NpcKind::ZombieMushroom
                        | NpcKind::ZombieMushroomHat
                ),
                "unexpected surface non-hardmode kind {:?}",
                n.kind
            );
        }
        for k in [
            NpcKind::GlowingSnail,
            NpcKind::FungiBulb,
            NpcKind::AnomuraFungus,
            NpcKind::MushiLadybug,
            NpcKind::ZombieMushroom,
            NpcKind::ZombieMushroomHat,
        ] {
            assert!(count(&spawned, k) > 0, "surface non-hardmode never spawned {k:?}");
        }

        // Surface row, hardmode: adds 260 GiantFungiBulb.
        let mut c = ctx(&w, 300.0 * 16.0, true);
        c.flags.hard_mode = true;
        let spawned = sweep(&c, 300, 70, 6000);
        for n in &spawned {
            let anchored = matches!(n.kind, NpcKind::FungiBulb | NpcKind::GiantFungiBulb);
            check_anchor(n, 210, 300, anchored, "surface hardmode");
            assert!(
                matches!(
                    n.kind,
                    NpcKind::GlowingSnail
                        | NpcKind::GiantFungiBulb
                        | NpcKind::FungiBulb
                        | NpcKind::AnomuraFungus
                        | NpcKind::MushiLadybug
                        | NpcKind::ZombieMushroom
                        | NpcKind::ZombieMushroomHat
                ),
                "unexpected surface hardmode kind {:?}",
                n.kind
            );
        }
        for k in [
            NpcKind::GlowingSnail,
            NpcKind::GiantFungiBulb,
            NpcKind::FungiBulb,
            NpcKind::AnomuraFungus,
            NpcKind::MushiLadybug,
            NpcKind::ZombieMushroom,
            NpcKind::ZombieMushroomHat,
        ] {
            assert!(count(&spawned, k) > 0, "surface hardmode never spawned {k:?}");
        }

        // Deep hardmode row (`:3681-3710`): 374/360/260/259/257/258.
        let mut w = ground_tall();
        let i = w.index(210, 350);
        w.tiles[i].kind = 70;
        let mut c = ctx(&w, 350.0 * 16.0, true);
        c.flags.hard_mode = true;
        let spawned = sweep(&c, 350, 70, 6000);
        for n in &spawned {
            let anchored = matches!(n.kind, NpcKind::FungiBulb | NpcKind::GiantFungiBulb);
            check_anchor(n, 210, 350, anchored, "deep hardmode");
            assert!(
                matches!(
                    n.kind,
                    NpcKind::TruffleWorm
                        | NpcKind::GlowingSnail
                        | NpcKind::GiantFungiBulb
                        | NpcKind::FungiBulb
                        | NpcKind::AnomuraFungus
                        | NpcKind::MushiLadybug
                ),
                "unexpected deep mushroom kind {:?}",
                n.kind
            );
        }
        for k in [
            NpcKind::TruffleWorm,
            NpcKind::GlowingSnail,
            NpcKind::GiantFungiBulb,
            NpcKind::FungiBulb,
            NpcKind::AnomuraFungus,
            NpcKind::MushiLadybug,
        ] {
            assert!(count(&spawned, k) > 0, "deep hardmode never spawned {k:?}");
        }
    }

    /// A05-C0104 / `NPC.cs:3914`: natural 175 AngryTrapper carries the
    /// aiStyle-13 anchor `(spawnTileX, spawnTileY)` in `ai[0]/ai[1]`.
    #[test]
    fn a5_c0104_angry_trapper_natural_spawn_sets_anchor_ai() {
        let mut w = ground_tall();
        let i = w.index(210, 350);
        w.tiles[i].kind = 60;
        let mut c = ctx(&w, 350.0 * 16.0, true);
        c.flags.hard_mode = true;
        let mut hits = 0;
        for seed in 0..6000i32 {
            let mut rng = UnifiedRandom::new(seed);
            if let Some(Some(n)) = post_devourer_arms(
                &c, &mut rng, 210, 350, 60, false, false, false, true, false, false, false,
            ) {
                if n.kind == NpcKind::AngryTrapper {
                    hits += 1;
                    assert_eq!(n.kind.cs_id(), 175);
                    assert_eq!((n.ai[0], n.ai[1]), (210.0, 350.0), "seed {seed}: 175 anchor");
                    let (nw, nh) = n.kind.size();
                    assert_eq!(n.x, 210.0 * TILE_PX + 8.0 - nw * 0.5);
                    assert_eq!(n.y, 350.0 * TILE_PX - nh);
                }
            }
        }
        assert!(hits > 0, "no natural AngryTrapper in the sweep");
    }

    /// A05-C0105 / `NPC.cs:3944`: natural 43 ManEater carries the aiStyle-13
    /// anchor `(spawnTileX, spawnTileY)` in `ai[0]/ai[1]`.
    #[test]
    fn a5_c0105_man_eater_natural_spawn_sets_anchor_ai() {
        let mut w = ground_tall();
        let i = w.index(210, 350);
        w.tiles[i].kind = 60;
        // Non-hardmode: the hardmode tile-60 row is skipped, the mid-depth
        // tile-60 row (`:3936-3950`) picks 43.
        let c = ctx(&w, 350.0 * 16.0, true);
        let mut hits = 0;
        for seed in 0..4000i32 {
            let mut rng = UnifiedRandom::new(seed);
            if let Some(Some(n)) = post_devourer_arms(
                &c, &mut rng, 210, 350, 60, false, false, false, true, false, false, false,
            ) {
                if n.kind == NpcKind::ManEater {
                    hits += 1;
                    assert_eq!(n.kind.cs_id(), 43);
                    assert_eq!((n.ai[0], n.ai[1]), (210.0, 350.0), "seed {seed}: 43 anchor");
                }
            }
        }
        assert!(hits > 0, "no natural ManEater in the sweep");
    }

    /// A05-C0106 / `NPC.cs:3957`: natural 56 Snatcher carries the aiStyle-13
    /// anchor `(spawnTileX, spawnTileY)` in `ai[0]/ai[1]`.
    #[test]
    fn a5_c0106_snatcher_natural_spawn_sets_anchor_ai() {
        let mut w = ground_tall();
        let i = w.index(210, 312);
        w.tiles[i].kind = 60;
        let mut c = ctx(&w, 312.0 * 16.0, true);
        c.flags.hard_mode = true;
        let mut hits = 0;
        for seed in 0..8000i32 {
            let mut rng = UnifiedRandom::new(seed);
            if let Some(Some(n)) = post_devourer_arms(
                &c, &mut rng, 210, 312, 60, false, false, false, true, false, false, false,
            ) {
                if n.kind == NpcKind::Snatcher {
                    hits += 1;
                    assert_eq!(n.kind.cs_id(), 56);
                    assert_eq!((n.ai[0], n.ai[1]), (210.0, 312.0), "seed {seed}: 56 anchor");
                }
            }
        }
        assert!(hits > 0, "no natural Snatcher in the sweep");
    }

    /// A05-C0107 / `NPC.cs:4145`: natural 101 Clinger carries the aiStyle-13
    /// anchor `(spawnTileX, spawnTileY)` in `ai[0]/ai[1]`.
    #[test]
    fn a5_c0107_clinger_natural_spawn_sets_anchor_ai() {
        let mut w = ground_tall();
        let i = w.index(210, 350);
        w.tiles[i].kind = 22;
        let mut c = ctx(&w, 350.0 * 16.0, true);
        c.flags.hard_mode = true;
        c.flags.zone_corrupt = true;
        let mut hits = 0;
        for seed in 0..4000i32 {
            let mut rng = UnifiedRandom::new(seed);
            if let Some(Some(n)) = post_devourer_arms(
                &c, &mut rng, 210, 350, 22, false, false, false, true, false, false, false,
            ) {
                if n.kind == NpcKind::Clinger {
                    hits += 1;
                    assert_eq!(n.kind.cs_id(), 101);
                    assert_eq!((n.ai[0], n.ai[1]), (210.0, 350.0), "seed {seed}: 101 anchor");
                }
            }
        }
        assert!(hits > 0, "no natural Clinger in the sweep");
    }

    /// A5-C0102 / `NPC.cs:4227-4282`: the day-chain Stinkbug/Butterfly/Ladybug
    /// primaries pay their `NewNPC` For-the-Worthy `Next(3)` BEFORE the extra
    /// gates (not after), and the post-map latch is set.
    #[test]
    fn a5_c0102_day_critter_primaries_draw_ftw_before_extras() {
        use tr_core::seeds::SeedFlags;
        let mut w = ground_tall();
        w.seeds.insert(SeedFlags::FOR_THE_WORTHY);
        let c = ctx(&w, 300.0 * TILE_PX, true);

        // Stinkbug 669: primary FTW Next(3), then two Next(4) gates with a
        // per-hit extra FTW Next(3).
        let mut stink_extras = 0usize;
        for seed in 1..=100i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut extras = Vec::new();
            let mut done = false;
            let primary = spawn_stinkbug_arm(&c, &mut rng, 210, 300, &mut extras, &mut done)
                .expect("stinkbug primary spawns");
            assert!(done, "seed {seed}: primary FTW latch");
            assert_eq!(primary.kind, NpcKind::Stinkbug);
            let mut m = UnifiedRandom::new(seed);
            let _primary_ftw = m.next_max(3);
            let mut want = 0usize;
            for _ in 0..2 {
                if m.next_max(4) == 0 {
                    let _extra_ftw = m.next_max(3);
                    want += 1;
                }
            }
            assert_eq!(extras.len(), want, "seed {seed}: stinkbug extra count");
            assert!(extras.iter().all(|n| n.kind == NpcKind::Stinkbug));
            assert_eq!(
                rng.peek(),
                m.peek(),
                "seed {seed}: stinkbug primary FTW Next(3) precedes Next(4) gates"
            );
            stink_extras += want;
        }
        assert!(stink_extras > 0, "stinkbug extra gates never hit");

        // Butterfly 444/356: RollLuck(400), primary FTW Next(3), two gates.
        let mut butterfly_extras = 0usize;
        for seed in 1..=100i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut extras = Vec::new();
            let mut done = false;
            let primary = spawn_butterfly_arm(&c, &mut rng, 210, 300, &mut extras, &mut done)
                .expect("butterfly primary spawns");
            assert!(done, "seed {seed}: primary FTW latch");
            let mut m = UnifiedRandom::new(seed);
            let want_kind = if m.next_max(400) == 0 {
                NpcKind::GoldButterfly
            } else {
                NpcKind::Butterfly
            };
            assert_eq!(primary.kind, want_kind, "seed {seed}: butterfly kind");
            let _primary_ftw = m.next_max(3);
            let mut want = 0usize;
            for _ in 0..2 {
                if m.next_max(4) == 0 {
                    let _extra_ftw = m.next_max(3);
                    want += 1;
                }
            }
            assert_eq!(extras.len(), want, "seed {seed}: butterfly extra count");
            assert!(extras.iter().all(|n| n.kind == NpcKind::Butterfly));
            assert_eq!(
                rng.peek(),
                m.peek(),
                "seed {seed}: butterfly primary FTW Next(3) precedes Next(4) gates"
            );
            butterfly_extras += want;
        }
        assert!(butterfly_extras > 0, "butterfly extra gates never hit");

        // Ladybug 605/604: RollLuck(400), primary FTW Next(3), four gates.
        let mut ladybug_extras = 0usize;
        for seed in 1..=100i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut extras = Vec::new();
            let mut done = false;
            let primary = spawn_ladybug_arm(&c, &mut rng, 210, 300, &mut extras, &mut done)
                .expect("ladybug primary spawns");
            assert!(done, "seed {seed}: primary FTW latch");
            let mut m = UnifiedRandom::new(seed);
            let want_kind = if m.next_max(400) == 0 {
                NpcKind::GoldLadyBug
            } else {
                NpcKind::LadyBug
            };
            assert_eq!(primary.kind, want_kind, "seed {seed}: ladybug kind");
            let _primary_ftw = m.next_max(3);
            let mut want = 0usize;
            if m.next_max(3) != 0 {
                let _extra_ftw = m.next_max(3);
                want += 1;
            }
            if m.next_max(2) == 0 {
                let _extra_ftw = m.next_max(3);
                want += 1;
            }
            if m.next_max(3) == 0 {
                let _extra_ftw = m.next_max(3);
                want += 1;
            }
            if m.next_max(4) == 0 {
                let _extra_ftw = m.next_max(3);
                want += 1;
            }
            assert_eq!(extras.len(), want, "seed {seed}: ladybug extra count");
            assert!(extras.iter().all(|n| n.kind == NpcKind::LadyBug));
            assert_eq!(
                rng.peek(),
                m.peek(),
                "seed {seed}: ladybug primary FTW Next(3) precedes the four gates"
            );
            ladybug_extras += want;
        }
        assert!(ladybug_extras > 0, "ladybug extra gates never hit");
    }

    /// A5-C0490 / `NPC.cs:938-961`, `:5461`: `CheckNotSpawningOnScreen` spends
    /// the `safeRangeX/Y` `GetSpawnArea` computed (scope/sniper/binoculars
    /// widen 62/39 to 92/57, 102/64, 110/69), not the base pair.
    #[test]
    fn a5_c0490_scope_widens_screen_guard() {
        assert_eq!(spawn_safe_ranges_for(SpawnAreaInputs::default()), (62, 39));
        let scope = SpawnAreaInputs { scope: true, ..Default::default() };
        assert_eq!(spawn_safe_ranges_for(scope), (92, 57));
        let sniper = SpawnAreaInputs { selected_item: 1254, ..Default::default() };
        assert_eq!(spawn_safe_ranges_for(sniper), (102, 64));
        let both = SpawnAreaInputs { selected_item: 1254, scope: true, ..Default::default() };
        assert_eq!(spawn_safe_ranges_for(both), (110, 69));
        let binoc = SpawnAreaInputs { selected_item: 1299, ..Default::default() };
        assert_eq!(spawn_safe_ranges_for(binoc), (102, 64));

        let w = ground_tall();
        let center = (0.0f32, 0.0f32);
        // Base screen right edge = 960 + 62 = 1022 px: tile 65 (px 1040) is
        // off-screen; scope widens the edge to 1052 px -> tile 65 intersects.
        assert!(not_on_player_screen(center, 65, 0), "base wrapper stays 62/39");
        let mut c = ctx(&w, 300.0 * TILE_PX, true);
        c.player_center = center;
        c.player_pos = center;
        let (_, safe) = get_spawn_area(&c);
        assert!(
            check_not_spawning_on_screen(&c, &safe, 65, 0),
            "base 62/39 guard accepts the off-screen tile"
        );
        c.area_inputs = scope;
        let (_, safe) = get_spawn_area(&c);
        assert!(
            !check_not_spawning_on_screen(&c, &safe, 65, 0),
            "scope's widened safeRangeX/Y rejects the now on-screen tile"
        );
        c.area_inputs = sniper;
        let (_, safe) = get_spawn_area(&c);
        assert!(
            !check_not_spawning_on_screen(&c, &safe, 65, 0),
            "sniper 1254's widened safeRangeX/Y rejects the tile"
        );
        // A tile outside even the scope rect stays accepted.
        assert!(check_not_spawning_on_screen(&c, &safe, 70, 0));
    }

    /// A5-C0493 / `NPC.cs:7804`..`:8367`: non-slime size variants persist
    /// their final `npcSlots` (base × scale, 2f for -14/-15, -13 unscaled)
    /// and `npc_slots` reads it; slime variants keep 1f.
    #[test]
    fn a5_c0493_variant_npc_slots_persist_scaled_weights() {
        let w = ground();
        let big = spawn_net_id_variant(&w, 32, 100, NpcKind::Zombie, -27).unwrap();
        assert!((npc_slots(&big) - 1.1).abs() < 1e-5, "zombie -27 1.0 * 1.1");
        assert!((big.npc_slots - 1.1).abs() < 1e-5, "persisted on the NPC");
        let hornet = spawn_net_id_variant(&w, 32, 100, NpcKind::Hornet, -16).unwrap();
        assert!((npc_slots(&hornet) - 0.85).abs() < 1e-5, "hornet -16 1.0 * 0.85");
        let moss = spawn_net_id_variant(&w, 32, 100, NpcKind::MossHornet, -20).unwrap();
        assert!(
            (npc_slots(&moss) - 1.65).abs() < 1e-5,
            "MossHornet base 1.5 * 1.1"
        );
        let heavy = spawn_net_id_variant(&w, 32, 100, NpcKind::ArmoredSkeleton, -15).unwrap();
        assert_eq!(npc_slots(&heavy), 2.0, "-15 npcSlots = 2f");
        let big_bones = spawn_net_id_variant(&w, 32, 100, NpcKind::AngryBones, -14).unwrap();
        assert_eq!(npc_slots(&big_bones), 2.0, "-14 npcSlots = 2f");
        let short_bones = spawn_net_id_variant(&w, 32, 100, NpcKind::AngryBones, -13).unwrap();
        assert_eq!(npc_slots(&short_bones), 1.0, "-13 does not scale npcSlots");

        let mut pinky = Npc::new(NpcKind::Slime, 0.0, 0.0, 0, 0.0);
        pinky.set_slime_variant(SlimeVariant::Pinky);
        assert_eq!(pinky.npc_slots, 0.0);
        assert_eq!(npc_slots(&pinky), 1.0, "slime -1..-10 stay at 1f");
    }

    /// A5-C0494 / `NPC.cs:1582-1592`: the tresspassing dual-dungeon arm runs
    /// `RollBadLuck(15)` and spawns Wraith (82, hardmode) or Ghost (316) at
    /// `spawnTileX * 16 + 2`.
    #[test]
    fn a5_c0494_dual_dungeon_trespass_arm_spawns_wraith_or_ghost() {
        for (hard, want) in [(false, NpcKind::Ghost), (true, NpcKind::Wraith)] {
            let mut w = ground_tall();
            w.unlocked_slime_purple_spawn = true;
            let mut c = ctx(&w, 300.0 * TILE_PX, true);
            c.flags.tresspassing_dual_dungeon = true;
            c.flags.hard_mode = hard;
            let mut hits = 0usize;
            for seed in 0..400i32 {
                let mut rng = UnifiedRandom::new(seed);
                let mut extras = Vec::new();
                if let Some(n) = spawn_npc_at_extras(
                    &c,
                    &mut rng,
                    210,
                    300 * 16,
                    false,
                    true,
                    false,
                    &mut extras,
                ) {
                    if n.kind == want {
                        hits += 1;
                        let (nw, _) = want.size();
                        assert_eq!(n.x, 210.0 * TILE_PX + 2.0 - nw * 0.5);
                        assert_eq!(n.old_x, n.x);
                        assert_eq!(n.despawn_timer, Npc::NEW_NPC_TIME_LEFT);
                        assert!(extras.is_empty());
                    }
                }
            }
            assert!(hits > 0, "hardmode={hard}: the dual-dungeon arm never fired");
        }
    }

    /// A5-C0495 / `NPC.cs:3273-3288`, `:81731-81741`: on For-the-Worthy the
    /// fired lead 327 pays its NewNPC `Next(3)` BEFORE the chain rolls; a
    /// missed lead pays no FTW draw at its slot.
    #[test]
    fn a5_c0495_pumpkin_lead_327_ftw_draw_precedes_chain_rolls() {
        use tr_core::seeds::SeedFlags;
        let mut w = moon_world(18, false);
        w.seeds.insert(SeedFlags::FOR_THE_WORTHY);
        let c = ctx(&w, 25.0 * TILE_PX, false);

        let mut hit_seeds = 0usize;
        for seed in 1..=500i32 {
            if UnifiedRandom::new(seed).next_max(7) != 0 {
                continue;
            }
            let mut rng = UnifiedRandom::new(seed);
            let (lead, pick) = pumpkin_moon_ladder(&c, &mut rng);
            assert_eq!(lead, Some(327), "seed {seed}: lead gate hit");
            let mut m = UnifiedRandom::new(seed);
            assert_eq!(m.next_max(7), 0);
            let _lead_ftw = m.next_max(3);
            let n325 = m.next_max(7);
            let want_chain = if n325 == 0 {
                325
            } else if m.next_max(7) == 0 {
                315
            } else {
                330
            };
            assert_eq!(pick, Some(want_chain), "seed {seed}: chain pick");
            assert_eq!(
                rng.peek(),
                m.peek(),
                "seed {seed}: lead 327 FTW Next(3) must precede the chain Next(7)"
            );
            hit_seeds += 1;
            if hit_seeds == 16 {
                break;
            }
        }
        assert_eq!(hit_seeds, 16, "not enough lead-327 hit seeds");

        let miss_seed = (1..=100i32)
            .find(|&s| UnifiedRandom::new(s).next_max(7) != 0)
            .expect("a lead-miss seed");
        let mut rng = UnifiedRandom::new(miss_seed);
        let (lead, pick) = pumpkin_moon_ladder(&c, &mut rng);
        assert!(lead.is_none());
        let mut m = UnifiedRandom::new(miss_seed);
        assert!(m.next_max(7) != 0);
        let n325 = m.next_max(7);
        let want_chain = if n325 == 0 {
            325
        } else if m.next_max(7) == 0 {
            315
        } else {
            330
        };
        assert_eq!(pick, Some(want_chain));
        assert_eq!(rng.peek(), m.peek(), "a missed lead pays no FTW draw");
    }

    /// A5-C0496 / `NPC.cs:4287`, `:4303`: the SquirrelGold/Squirrel day gates
    /// compare the RAW `spawnTileY <= worldSurface`; a Remix below-surface row
    /// with `surfaceSpawn = true` must fall to Bunny (46), not squirrels.
    #[test]
    fn a5_c0496_squirrel_day_gates_use_raw_spawn_depth() {
        use tr_core::seeds::SeedFlags;
        let mut w = ground_tall();
        w.seeds.insert(SeedFlags::REMIX);
        let i = w.index(210, 350);
        w.tiles[i].kind = 2;
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.stink_bug_chance = 1_000_000;
        w.butterfly_chance = 1_000_000;
        w.compute_column_surface();
        w.compute_chunks();
        let c = ctx(&w, 350.0 * TILE_PX, true);
        let (mut bunnies, mut squirrels) = (0usize, 0usize);
        for seed in 0..20_000i32 {
            let mut rng = UnifiedRandom::new(seed);
            if let Some(n) = spawn_npc_at(&c, &mut rng, 210, 350 * 16, false, false, false) {
                match n.kind {
                    NpcKind::Bunny => bunnies += 1,
                    NpcKind::Squirrel | NpcKind::SquirrelRed | NpcKind::SquirrelGold => {
                        squirrels += 1
                    }
                    _ => {}
                }
            }
        }
        assert_eq!(
            squirrels, 0,
            "raw depth 350 > worldSurface 310 refuses SquirrelGold/Squirrel on Remix"
        );
        assert!(
            bunnies > 0,
            "the Remix below-surface day fallback must reach Bunny (46)"
        );
    }

    /// A5-C0497 / `NPC.cs:4318-4333`: the day cattail dragonfly primary pays
    /// its For-the-Worthy `Next(3)` before the two `Next(3)` extra gates.
    #[test]
    fn a5_c0497_cattail_primary_ftw_precedes_extras() {
        use tr_core::seeds::SeedFlags;
        let mut w = ground_tall();
        w.seeds.insert(SeedFlags::FOR_THE_WORTHY);
        let c = ctx(&w, 300.0 * TILE_PX, true);
        let mut saw_extra = false;
        for seed in 1..=100i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut extras = Vec::new();
            let mut done = false;
            let primary = spawn_cattail_dragonfly_arm(
                &c,
                &mut rng,
                211,
                300,
                2,
                &mut extras,
                &mut done,
            )
            .expect("cattail primary spawns");
            assert!(done, "seed {seed}: primary FTW latch");
            let mut m = UnifiedRandom::new(seed);
            let first_gold = m.next_max(400) == 0;
            if !first_gold {
                let _ = m.next_max(3); // RollDragonflyType's grass list
            }
            let want_kind = if first_gold {
                NpcKind::GoldDragonfly
            } else {
                NpcKind::BlueDragonfly // PCG replay is hard; kind checked below
            };
            if first_gold {
                assert_eq!(primary.kind, want_kind);
            } else {
                assert!(matches!(
                    primary.kind,
                    NpcKind::BlueDragonfly | NpcKind::GreenDragonfly | NpcKind::RedDragonfly
                ));
            }
            let _primary_ftw = m.next_max(3);
            let mut want = 0usize;
            for _ in 0..2 {
                if m.next_max(3) == 0 {
                    let _ = m.next_max(3); // RollDragonflyType
                    let _extra_ftw = m.next_max(3);
                    want += 1;
                }
            }
            assert_eq!(extras.len(), want, "seed {seed}: cattail extra count");
            assert!(extras.iter().all(|n| matches!(
                n.kind,
                NpcKind::BlueDragonfly | NpcKind::GreenDragonfly | NpcKind::RedDragonfly
            )));
            assert_eq!(
                rng.peek(),
                m.peek(),
                "seed {seed}: cattail primary FTW Next(3) precedes the two Next(3) gates"
            );
            saw_extra |= want > 0;
        }
        assert!(saw_extra, "cattail extra gates never hit");
    }

    /// A5-C0498 / `NPC.cs:4527-4544`: the night firefly primary pays its
    /// For-the-Worthy `Next(3)` before the four `Next(fireFlyMultiple)` gates.
    #[test]
    fn a5_c0498_night_firefly_primary_ftw_precedes_extras() {
        use tr_core::seeds::SeedFlags;
        let mut w = ground_tall();
        w.seeds.insert(SeedFlags::FOR_THE_WORTHY);
        w.firefly_multiple = 2;
        let c = ctx(&w, 300.0 * TILE_PX, false);
        let mut saw_extra = false;
        let mut saw_partial = false;
        for seed in 1..=100i32 {
            let mut rng = UnifiedRandom::new(seed);
            let mut extras = Vec::new();
            let mut done = false;
            let primary =
                spawn_night_firefly_arm(&c, &mut rng, 210, 300, 355, &mut extras, &mut done)
                    .expect("firefly primary spawns");
            assert!(done, "seed {seed}: primary FTW latch");
            assert_eq!(primary.kind, NpcKind::Firefly);
            let mut m = UnifiedRandom::new(seed);
            let _primary_ftw = m.next_max(3);
            let mut want = 0usize;
            for _ in 0..4 {
                if m.next_max(2) == 0 {
                    let _extra_ftw = m.next_max(3);
                    want += 1;
                }
            }
            assert_eq!(extras.len(), want, "seed {seed}: firefly extra count");
            assert!(extras.iter().all(|n| n.kind == NpcKind::Firefly));
            assert_eq!(
                rng.peek(),
                m.peek(),
                "seed {seed}: primary FTW Next(3) must precede the extras gates"
            );
            saw_extra |= want > 0;
            saw_partial |= want < 4;
        }
        assert!(saw_extra && saw_partial, "firefly extra gates never mixed");
    }

    /// A5-C0499 / `NPC.cs:8468-8471`, `:17836-17851`: on For-the-Worthy the
    /// non-slime size-variant override is re-curved `(s + s*s) / 2f` before
    /// the box/stats are baked.
    #[test]
    fn a5_c0499_ftw_variant_recurves_scale() {
        use tr_core::seeds::SeedFlags;
        let mut w = ground();
        w.seeds.insert(SeedFlags::FOR_THE_WORTHY);
        let base = Npc::spawn_caster(&w, 32, 100, NpcKind::Skeleton).unwrap();

        let raw = 1.1f32;
        let curved = (raw + raw * raw) / 2.0;
        let n = spawn_net_id_variant(&w, 32, 100, NpcKind::Skeleton, -47).unwrap();
        assert!((n.scale - curved).abs() < 1e-6, "re-curved scale {}", n.scale);
        assert!((n.scale - 1.1).abs() > 1e-3, "classic 1.1 must not survive FTW");
        let (bw, bh) = NpcKind::Skeleton.size();
        let mut h = (bh * curved) as i32;
        if h == 16 || h == 32 {
            h += 1;
        }
        assert_eq!(n.size(), (((bw * curved) as i32) as f32, h as f32));
        assert_eq!(n.max_hp, (base.max_hp as f32 * curved) as i32);
        assert_eq!(
            n.damage_override,
            Some((NpcKind::Skeleton.contact_damage() as f32 * curved) as i32)
        );
        assert_eq!(
            n.defense_override,
            Some((base.defense() as f32 * curved) as i32)
        );
        assert_eq!(
            n.value_override,
            Some((base.value() * curved) as i32 as f32)
        );
        assert!((npc_slots(&n) - curved).abs() < 1e-5, "FTW npcSlots *= curved scale");

        let raw_h = 1.15f32;
        let curved_h = (raw_h + raw_h * raw_h) / 2.0;
        let heavy = spawn_net_id_variant(&w, 32, 100, NpcKind::ArmoredSkeleton, -15).unwrap();
        assert!((heavy.scale - curved_h).abs() < 1e-6);
        assert_eq!(heavy.size().1, 44.0, "-15 keeps its height 44 override");
        assert_eq!(heavy.max_hp, 400, "-15 life is the 1.5384616 base factor");
        assert_eq!(npc_slots(&heavy), 2.0);
    }

    /// A5-C0500/C0501/C0502/C0505 / `NPC.cs:5296-5361`: `SpawnHornet` returns
    /// the signed -56..-65 / -16/-17 size variants (same two Next(4) draw
    /// order) and the arm spawns the scaled base kind instead of collapsing.
    #[test]
    fn a5_c0500_spawn_hornet_returns_signed_size_variants() {
        let mut seen = [0usize; 8];
        for seed in 0..5000i32 {
            let mut rng = UnifiedRandom::new(seed);
            let got = spawn_hornet_pick(&mut rng);
            let mut m = UnifiedRandom::new(seed);
            let pick = m.next_max(8);
            let (small, large, base) = match pick {
                0 => (-56i16, -57i16, 231i16),
                1 => (-58, -59, 232),
                2 => (-60, -61, 233),
                3 => (-62, -63, 234),
                4 => (-64, -65, 235),
                _ => (-16, -17, 42),
            };
            let want = if m.next_max(4) == 0 {
                small
            } else if m.next_max(4) == 0 {
                large
            } else {
                base
            };
            assert_eq!(got, want, "seed {seed}: SpawnHornet signed pick");
            assert_eq!(rng.peek(), m.peek(), "seed {seed}: two Next(4) draws max");
            seen[pick as usize] += 1;
        }
        assert!(seen[..6].iter().all(|&n| n > 0), "all six SpawnHornet families covered");

        let w = ground_tall();
        let c = ctx(&w, 300.0 * TILE_PX, true);
        let cases: [(i16, u16, f32, NpcKind); 12] = [
            (-16, 42, 0.85, NpcKind::Hornet),
            (-17, 42, 1.2, NpcKind::Hornet),
            (-56, 231, 0.85, NpcKind::HornetFatty),
            (-57, 231, 1.25, NpcKind::HornetFatty),
            (-58, 232, 0.8, NpcKind::HornetHoney),
            (-59, 232, 1.15, NpcKind::HornetHoney),
            (-60, 233, 0.92, NpcKind::HornetLeafy),
            (-61, 233, 1.1, NpcKind::HornetLeafy),
            (-62, 234, 0.78, NpcKind::HornetSpikey),
            (-63, 234, 1.16, NpcKind::HornetSpikey),
            (-64, 235, 0.87, NpcKind::HornetStingy),
            (-65, 235, 1.21, NpcKind::HornetStingy),
        ];
        for (net_id, base_id, scale, kind) in cases {
            let seed = (0..50_000i32)
                .find(|&s| {
                    let mut r = UnifiedRandom::new(s);
                    spawn_hornet_pick(&mut r) == net_id
                })
                .unwrap_or_else(|| panic!("no seed for SpawnHornet {net_id}"));
            let mut rng = UnifiedRandom::new(seed);
            let n = spawn_hornet_arm(&c, &mut rng, 210, 300)
                .unwrap_or_else(|| panic!("net {net_id} spawns"));
            assert_eq!(n.kind, kind, "net {net_id} base kind");
            assert_eq!(n.kind.cs_id(), base_id, "net {net_id} FromNetId");
            assert!((n.scale - scale).abs() < 1e-6, "net {net_id} scale {}", n.scale);
            let (bw, bh) = kind.size();
            let mut h = (bh * scale) as i32;
            if h == 16 || h == 32 {
                h += 1;
            }
            assert_eq!(n.size(), (((bw * scale) as i32) as f32, h as f32));
            assert!(
                (npc_slots(&n) - scale).abs() < 1e-5,
                "net {net_id}: hornets scale npcSlots 1.0 * scale"
            );
        }
        // Positive base ids still spawn unscaled.
        for (net_id, kind) in [(42i16, NpcKind::Hornet), (231, NpcKind::HornetFatty)] {
            let seed = (0..50_000i32)
                .find(|&s| {
                    let mut r = UnifiedRandom::new(s);
                    spawn_hornet_pick(&mut r) == net_id
                })
                .expect("a base seed");
            let mut rng = UnifiedRandom::new(seed);
            let n = spawn_hornet_arm(&c, &mut rng, 210, 300).expect("base hornet spawns");
            assert_eq!(n.kind, kind);
            assert_eq!(n.scale, 1.0);
        }
    }

    /// A5-C0503/C0504 already fixed by A05-C0103: existing
    /// `a5_c0103_mushroom_rows_spawn_all_ported_kinds` covers all 254-260.
    /// This check pins the raw-depth surface-row gate (`NPC.cs:3644`) too.
    #[test]
    fn a5_c0503_mushroom_rows_use_raw_surface_depth() {
        // Pre_devourer's `surface` is the raw `spawnTileY <= worldSurface`.
        let w = ground_tall();
        let c = ctx(&w, 350.0 * TILE_PX, true);
        let src = include_str!("spawner.rs");
        let prod = &src[..src.find("#[cfg(test)]\nmod tests {").expect("mod tests")];
        assert!(prod.contains("let surface = (spawn_ty as f64) <= ctx.world.world_surface;"));
        assert!(prod.contains("if tile_kind == 70 && surface && rng.next_max(3) != 0 {"));
        assert!(prod.contains("return Some(spawn_anchored(ctx, x, spawn_ty, kind));"));
        let _ = c;
    }

    /// A5-C0506 / `NPC.cs:3845-3864`, `:3898-3909`: both MossHornet ladders
    /// keep the hit index (-21/-20/-19/-18) and spawn the scaled variants.
    #[test]
    fn a5_c0506_moss_hornet_ladders_spawn_size_variants() {
        let scales = [0.8f32, 0.9, 1.1, 1.2, 1.0]; // -18,-19,-20,-21,176
        let slot_of = |s: f32| -> Option<usize> {
            scales.iter().position(|&x| (s - x).abs() < 1e-6)
        };

        // Tile 225, hardmode (`:3841-3870`).
        let w = ground_tall();
        let mut c = ctx(&w, 300.0 * TILE_PX, true);
        c.flags.hard_mode = true;
        let mut seen = [0usize; 5];
        for seed in 0..5000i32 {
            let mut rng = UnifiedRandom::new(seed);
            if let Some(Some(n)) = post_devourer_arms(
                &c, &mut rng, 210, 300, 225, false, false, false, true, false, false, true,
            ) {
                if n.kind == NpcKind::MossHornet {
                    let slot = slot_of(n.scale).expect("MossHornet variant scale");
                    seen[slot] += 1;
                    if scales[slot] != 1.0 {
                        assert!(n.size_override.is_some(), "-18..-21 carry scaled boxes");
                        assert!(
                            (npc_slots(&n) - 1.5 * n.scale).abs() < 1e-5,
                            "MossHornet npcSlots 1.5 * scale"
                        );
                    }
                }
            }
        }
        assert!(seen.iter().all(|&n| n > 0), "tile-225 MossHornet variants: {seen:?}");

        // Tile 60 hardmode below-surface (`:3898-3909`).
        let mut w2 = ground_tall();
        w2.micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::NO_SPIDER_CAVES);
        let mut c2 = ctx(&w2, 350.0 * TILE_PX, false);
        c2.flags.hard_mode = true;
        let mut seen2 = [0usize; 5];
        for seed in 0..20_000i32 {
            let mut rng = UnifiedRandom::new(seed);
            if let Some(Some(n)) = post_devourer_arms(
                &c2, &mut rng, 210, 350, 60, false, false, false, false, false, false, false,
            ) {
                if n.kind == NpcKind::MossHornet {
                    let slot = slot_of(n.scale).expect("tile-60 MossHornet variant scale");
                    seen2[slot] += 1;
                }
            }
        }
        assert!(seen2.iter().all(|&n| n > 0), "tile-60 MossHornet variants: {seen2:?}");
    }

    /// A5-C0507/C0508/C0509 / `NPC.cs:4073-4130`: the Crimson ladder spawns
    /// -24/-25 Crimslime and -22/-23 Crimera with scaled boxes/stats.
    #[test]
    fn a5_c0507_crimson_ladder_spawns_sized_crimslime_and_crimera() {
        let w = ground_tall();
        let mut c = ctx(&w, 300.0 * TILE_PX, true);
        c.flags.hard_mode = true;
        c.flags.zone_crimson = true;
        let slot_of = |s: f32| -> Option<usize> {
            if (s - 0.85).abs() < 1e-6 {
                Some(0)
            } else if (s - 1.0).abs() < 1e-6 {
                Some(1)
            } else if (s - 1.15).abs() < 1e-6 {
                Some(2)
            } else {
                None
            }
        };
        let mut slime_seen = [0usize; 3];
        let mut crimera_seen = [0usize; 3];
        for seed in 0..6000i32 {
            let mut rng = UnifiedRandom::new(seed);
            if let Some(Some(n)) = post_devourer_arms(
                &c, &mut rng, 210, 300, 204, false, false, false, true, false, false, true,
            ) {
                match n.kind {
                    NpcKind::Crimslime => {
                        // The base 183 row sets `scale = 1.1f` (`NPC.cs:11384`),
                        // baked into its 44x33 box; -24/-25 use 0.85/1.15.
                        let slot = if (n.scale - 1.1).abs() < 1e-6 {
                            1
                        } else {
                            slot_of(n.scale).expect("Crimslime variant scale")
                        };
                        slime_seen[slot] += 1;
                        if slot != 1 {
                            assert!(n.size_override.is_some(), "Crimslime variant box");
                            assert!((npc_slots(&n) - n.scale).abs() < 1e-5);
                        } else {
                            assert!(n.size_override.is_none(), "base Crimslime unbaked");
                        }
                    }
                    NpcKind::Crimera => {
                        let slot = slot_of(n.scale).expect("Crimera variant scale");
                        crimera_seen[slot] += 1;
                        if slot != 1 {
                            assert!(n.size_override.is_some(), "Crimera variant box");
                            assert!((npc_slots(&n) - n.scale).abs() < 1e-5);
                        } else {
                            assert!(n.size_override.is_none(), "base Crimera unbaked");
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(
            slime_seen.iter().all(|&n| n > 0),
            "Crimslime base/-24/-25: {slime_seen:?}"
        );
        assert!(
            crimera_seen.iter().all(|&n| n > 0),
            "Crimera base/-22/-23: {crimera_seen:?}"
        );
    }

    /// A5-C0510/C0511 / `NPC.cs:4132-4174`, `:7791-7824`, `:7916-7949`: the
    /// Corrupt ladder spawns -11/-12 Eater of Souls variants, and the seed
    /// multipliers (remix ×1.3 for -11/-12/-22/-23, getGood ×1.3 for -12 only,
    /// then the FTW re-curve) apply in the C# order.
    #[test]
    fn a5_c0510_corrupt_eater_variants_and_seed_scale_multipliers() {
        let w = ground_tall();
        let mut c = ctx(&w, 300.0 * TILE_PX, true);
        c.flags.zone_corrupt = true;
        let mut seen = [0usize; 3]; // 0.85 (-11), 1.0 (6), 1.15 (-12)
        for seed in 0..4000i32 {
            let mut rng = UnifiedRandom::new(seed);
            if let Some(Some(n)) = post_devourer_arms(
                &c, &mut rng, 210, 300, 22, false, false, false, true, false, false, true,
            ) {
                if n.kind == NpcKind::EaterOfSouls {
                    let slot = if (n.scale - 0.85).abs() < 1e-6 {
                        0
                    } else if (n.scale - 1.0).abs() < 1e-6 {
                        1
                    } else if (n.scale - 1.15).abs() < 1e-6 {
                        2
                    } else {
                        panic!("unexpected Eater scale {}", n.scale);
                    };
                    seen[slot] += 1;
                    if slot != 1 {
                        assert!(n.size_override.is_some());
                        assert!((npc_slots(&n) - n.scale).abs() < 1e-5);
                    } else {
                        assert!(n.size_override.is_none());
                    }
                }
            }
        }
        assert!(seen.iter().all(|&n| n > 0), "Eater -11/6/-12: {seen:?}");

        use tr_core::seeds::SeedFlags;
        let plain = ground();
        let mut remix = ground();
        remix.seeds.insert(SeedFlags::REMIX);
        let mut ftw = ground();
        ftw.seeds.insert(SeedFlags::FOR_THE_WORTHY);
        let mut both = ground();
        both.seeds.insert(SeedFlags::REMIX | SeedFlags::FOR_THE_WORTHY);
        let curve = |s: f32| (s + s * s) / 2.0;
        let cases: [(i16, NpcKind, f32, bool); 4] = [
            // (net id, kind, raw scale, getGood also applies the ×1.3 pre-mult)
            (-11, NpcKind::EaterOfSouls, 0.85, false),
            (-12, NpcKind::EaterOfSouls, 1.15, true),
            (-22, NpcKind::Crimera, 0.85, false),
            (-23, NpcKind::Crimera, 1.15, false),
        ];
        for (net_id, kind, raw, good_mult) in cases {
            let p = spawn_net_id_variant(&plain, 32, 100, kind, net_id).unwrap();
            assert!((p.scale - raw).abs() < 1e-6, "net {net_id}: classic raw");
            let r = spawn_net_id_variant(&remix, 32, 100, kind, net_id).unwrap();
            assert!(
                (r.scale - raw * 1.3).abs() < 1e-6,
                "net {net_id}: remix ×1.3, got {}",
                r.scale
            );
            let f = spawn_net_id_variant(&ftw, 32, 100, kind, net_id).unwrap();
            let ftw_raw = if good_mult { raw * 1.3 } else { raw };
            assert!(
                (f.scale - curve(ftw_raw)).abs() < 1e-5,
                "net {net_id}: FTW re-curve, got {} want {}",
                f.scale,
                curve(ftw_raw)
            );
            let b = spawn_net_id_variant(&both, 32, 100, kind, net_id).unwrap();
            assert!(
                (b.scale - curve(raw * 1.3)).abs() < 1e-5,
                "net {net_id}: remix+FTW ×1.3 then re-curve, got {}",
                b.scale
            );
        }
    }

    /// A5-C0510/C0512 / `NPC.cs:2791-2802`, `:7825-7856`: the dungeon tail
    /// spawns -14 Big Boned (1.15, ×1.1 life/damage, npcSlots 2), -13 Short
    /// Bones (0.9, unscaled npcSlots/knockback) and base 31 AngryBones.
    #[test]
    fn a5_c0512_dungeon_tail_spawns_sized_angry_bones() {
        let mut w = ground_tall();
        w.saved_mech = true;
        let mut c = ctx(&w, 350.0 * TILE_PX, true);
        c.flags.downed_boss3 = true; // skip the Dungeon Guardian
        let base = Npc::spawn_caster(&w, 210, 350, NpcKind::AngryBones).unwrap();
        let dmg = NpcKind::AngryBones.contact_damage() as f32;
        let (mut saw_big, mut saw_short, mut saw_base) = (0usize, 0usize, 0usize);
        for seed in 0..5000i32 {
            let mut rng = UnifiedRandom::new(seed);
            let Some(n) = spawn_dungeon_band(&c, &mut rng, 210, 350, false) else {
                continue;
            };
            if n.kind != NpcKind::AngryBones {
                continue;
            }
            if (n.scale - 1.15).abs() < 1e-6 {
                saw_big += 1;
                assert_eq!(n.max_hp, ((base.max_hp as f32 * 1.15) as f64 * 1.1) as i32);
                assert_eq!(
                    n.damage_override,
                    Some(((dmg * 1.15) as f64 * 1.1) as i32)
                );
                assert_eq!(n.defense_override, Some((base.defense() as f32 * 1.15) as i32));
                assert_eq!(npc_slots(&n), 2.0, "-14 npcSlots = 2f");
                assert!(n.kb_resist_override.is_some(), "-14 scales knockBackResist");
            } else if (n.scale - 0.9).abs() < 1e-6 {
                saw_short += 1;
                assert_eq!(n.max_hp, (base.max_hp as f32 * 0.9) as i32);
                assert_eq!(n.damage_override, Some((dmg * 0.9) as i32));
                assert_eq!(n.defense_override, Some((base.defense() as f32 * 0.9) as i32));
                assert_eq!(npc_slots(&n), 1.0, "-13 leaves npcSlots unscaled");
                assert!(
                    n.kb_resist_override.is_none(),
                    "-13 leaves knockBackResist unscaled"
                );
            } else {
                assert_eq!(n.scale, 1.0, "base AngryBones 31");
                saw_base += 1;
                assert_eq!(n.max_hp, base.max_hp);
                assert!(n.size_override.is_none());
                assert!(n.kb_resist_override.is_none());
            }
        }
        assert!(saw_big > 0, "dungeon tail never spawned -14 Big Boned");
        assert!(saw_short > 0, "dungeon tail never spawned -13 Short Bones");
        assert!(saw_base > 0, "dungeon tail never spawned base AngryBones 31");
    }

    /// A5-C0513/C0514 / `NPC.cs:6007` -> `:81751`: SpawnFaelings leaves every
    /// spawned Shimmerfly with the NewNPC 937-tick window (not the -1 idle
    /// sentinel), so off-screen ones expire.
    #[test]
    fn a5_c0513_spawn_faelings_stamp_new_npc_window() {
        use tr_core::tile::LiquidKind;
        let mut w = World::new("t".into(), 400, 300);
        for x in 165..185 {
            for y in 70..95 {
                let i = w.index(x, y);
                w.tiles[i].liquid = 255;
                w.tiles[i].set_liquid_kind(LiquidKind::Shimmer);
            }
        }
        let player_pos = (100.0 * TILE_PX, 100.0 * TILE_PX);
        let player_center = (
            player_pos.0 + crate::player::WIDTH * 0.5,
            player_pos.1 + crate::player::HEIGHT * 0.5,
        );
        let mut rng = UnifiedRandom::new(7);
        let mut npcs = Vec::new();
        let spawned = spawn_faelings(
            &w,
            &mut npcs,
            player_pos,
            SpawnAreaInputs::default(),
            player_center,
            &[],
            &mut rng,
        );
        assert!(spawned >= 2, "shimmer pool yields at least two Shimmerflies");
        assert_eq!(npcs.len(), spawned as usize);
        for npc in &npcs {
            assert_eq!(npc.kind, NpcKind::Shimmerfly);
            assert_eq!(
                npc.despawn_timer,
                Npc::NEW_NPC_TIME_LEFT,
                "NewNPC timeLeft = (int)(activeTime * 1.25) = 937"
            );
        }
    }

    /// A5-C0964 / `NPC.cs:932-967`, `:81553`: the `SpawnOnPlayer` King Slime
    /// scan uses the full `GetSpawnArea` rule — on a DUAL_DUNGEONS world below
    /// the overworld/sky bands the safe rect is halved (`safeRangeX` x
    /// `safeRangeY`), while overworld/sky (and non-dual worlds) keep the full
    /// `2 * safeRange` rect.
    #[test]
    fn a5_c0964_king_slime_spawn_area_matches_dual_dungeons_zones() {
        let mut w = ground_tall(); // world_surface = 310, 400 x 700
        w.micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
        let inputs_at = |tile_y: f32| {
            let pos = (200.0 * TILE_PX, tile_y * TILE_PX);
            let center = (
                pos.0 + crate::player::WIDTH * 0.5,
                pos.1 + crate::player::HEIGHT * 0.5,
            );
            let inputs = king_slime_spawn_area_inputs(&w, center, 0, false);
            (pos, inputs, spawn_area_rects_for(&w, pos, inputs).1)
        };
        // Underground (centre tile > 310): half safe rect 62x39.
        let (_, under_in, under_safe) = inputs_at(350.0);
        assert!(under_in.dual_dungeons_seed);
        assert!(!under_in.zone_overworld_height && !under_in.zone_sky_height);
        assert_eq!(
            (under_safe.left, under_safe.right, under_safe.top, under_safe.bottom),
            (169, 231, 331, 370)
        );
        // Overworld height keeps the full 2x safe rect.
        let (_, over_in, over_safe) = inputs_at(200.0);
        assert!(over_in.zone_overworld_height && !over_in.zone_sky_height);
        assert_eq!(
            (over_safe.left, over_safe.right, over_safe.top, over_safe.bottom),
            (138, 262, 161, 239)
        );
        // Sky height keeps the full 2x safe rect.
        let (_, sky_in, sky_safe) = inputs_at(50.0);
        assert!(sky_in.zone_sky_height && !sky_in.zone_overworld_height);
        assert_eq!(
            (sky_safe.left, sky_safe.right, sky_safe.top, sky_safe.bottom),
            (138, 262, 11, 89)
        );
        // Sniper (1254) inflates the safe pair to 102x64 (quarter over the
        // spawn radius: half rect 102x64 -> left 149, top 318).
        let pos = (200.0 * TILE_PX, 350.0 * TILE_PX);
        let center = (
            pos.0 + crate::player::WIDTH * 0.5,
            pos.1 + crate::player::HEIGHT * 0.5,
        );
        let sniper = king_slime_spawn_area_inputs(&w, center, 1254, false);
        assert_eq!(sniper.selected_item, 1254);
        let (_, sniper_safe) = spawn_area_rects_for(&w, pos, sniper);
        assert_eq!(
            (sniper_safe.left, sniper_safe.right, sniper_safe.top, sniper_safe.bottom),
            (149, 251, 318, 382)
        );
    }
}
