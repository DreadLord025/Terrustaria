//! Scene sensors and state: `SceneMetrics` (the tile/window sensor), the
//! `Sandstorm` event and `SceneState` (the per-frame fades/intensities).
//!
//! Sources:
//! * `SceneMetrics` — `decompiled/Terraria/SceneMetrics.cs`.
//! * `Sandstorm` — `decompiled/Terraria/GameContent/Events/Sandstorm.cs`.
//! * `SceneState` — `decompiled/Terraria/SceneState.cs`.
//!
//! Data only: no render types cross this module. The tile-window scan that
//! feeds [`SceneMetrics`] lives in `tr-app` (`world_sim::scene_scan`) because
//! the scan is centered on the player, which is a `tr-app` type.

use crate::world::World;

/// How many tile kinds the window counts cover (`_tileCounts`, `TileID.Count`).
const TILE_COUNT: usize = crate::tiledata::TILE_COUNT;

/// `SceneMetrics` — the M1 sensor subset: the scan window counts around the
/// player, the derived biome counts and the zone flags the screen filters read.
///
/// Fields and thresholds follow `SceneMetrics.cs`; the full type carries many
/// more counters (NPC positions, candles, monoliths) that no M1 filter reads —
/// add them when a reader lands.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneMetrics {
    /// `metrics.Center`: the scan center in world pixels (the player center).
    pub center: [f32; 2],
    /// `metrics.TileCenter`: `Center.ToTileCoordinates().ClampedInWorld()`.
    pub tile_center: (i32, i32),
    /// `metrics.BehindBackwall`: the TileCenter tile has a wall behind it
    /// (`SceneMetrics.cs:671`).
    pub behind_backwall: bool,
    /// `_tileCounts[tile.type]` per active tile in the scan window
    /// (`SceneMetrics.cs:354-451`).
    pub tile_counts: Vec<u32>,
    /// `metrics.OceanSandTileCount` (`SceneMetrics.cs:376-379`).
    pub ocean_sand_tile_count: i32,
    /// `metrics.SandTileCount` (`SceneMetrics.cs:620`).
    pub sand_tile_count: i32,
    /// `metrics.HolyTileCount` (`SceneMetrics.cs:603`).
    pub holy_tile_count: i32,
    /// `metrics.SnowTileCount` (`SceneMetrics.cs:604`).
    pub snow_tile_count: i32,
    /// `metrics.GraveyardTileCount` (`SceneMetrics.cs:622-627`).
    pub graveyard_tile_count: i32,
    /// `metrics.DesertSandTileCount` (`SceneMetrics.cs:665`).
    pub desert_sand_tile_count: i32,
    /// `metrics.JungleTileCount` (`SceneMetrics.cs:605-616`, both branches).
    pub jungle_tile_count: i32,
    /// `metrics.EvilTileCount` (`SceneMetrics.cs:605-616`, both branches).
    pub evil_tile_count: i32,
    /// `metrics.BloodTileCount` (`SceneMetrics.cs:605-616`, both branches).
    pub blood_tile_count: i32,
    /// `metrics.HoneyBlockCount` (`SceneMetrics.cs:602`: `_tileCounts[229]`).
    pub honey_block_count: i32,
    /// `metrics.PartyMonolithCount` (`SceneMetrics.cs:621`: `_tileCounts[455]`),
    /// the tile-455 count of the Party sky opacity gate (`SceneState.cs:130`).
    pub party_monolith_count: i32,
    /// `metrics.SurfaceAtmospherics` (`SceneMetrics.cs:700`, `WorldGen.cs:11002`).
    pub surface_atmospherics: bool,
    /// `metrics.ZoneRain` (`SceneMetrics.cs:705`, cleared by the sandstorm
    /// at `:707-710`).
    pub zone_rain: bool,
    /// `NPC.IsADeerclopsNearScreen()` (`NPC.cs:44534-44537` =
    /// `npcsFoundForCheckActive[668]`): any ACTIVE Deerclops. Drives the
    /// `SceneState._deerclopsBlizzardSmoothedEffect` fade (`SceneState.cs:174`).
    pub deerclops_near: bool,
    /// `WorldGen.Skyblock.lowTiles` copied in by the scan driver — the
    /// `SnowTileThreshold`/`DesertTileThreshold` skyblock arm
    /// (`SceneMetrics.cs:154-176`). Not a C# `SceneMetrics` field; the port
    /// carries the world flag here so `calculate_zones` reads it.
    /// (g67 `f8c4b659` fold, research/134 R5.)
    pub skyblock_low_tiles: bool,
    /// `Main.remixWorld` (`WorldGen.cs:11147`, the remix seed option) copied
    /// in by the scan driver. Selects the `AggregateTileCounts` id-set branch
    /// (`SceneMetrics.cs:605-616`) and the `IsSurfaceForAtmospherics` remix
    /// arm plus the remix/`ZoneDungeon` override (`:701-704`).
    pub remix_world: bool,
    /// `Main.infectedSeed` (`WorldGen.cs:542-545`, the `worldIsInfected`
    /// secret seed) copied in by the scan driver. Triples the sunflower
    /// suppression from `-10` to `-30` (`SceneMetrics.cs:588-592`).
    pub infected_seed: bool,
    /// `metrics.ZoneSnow` (`SceneMetrics.cs:682`).
    pub zone_snow: bool,
    /// `metrics.ZoneDesert` (`SceneMetrics.cs:683`).
    pub zone_desert: bool,
    /// `metrics.ZoneSandstorm` (`SceneMetrics.cs:706-710`).
    pub zone_sandstorm: bool,
    /// `metrics.ZoneCorrupt` (`SceneMetrics.cs:678`).
    pub zone_corrupt: bool,
    /// `metrics.ZoneCrimson` (`SceneMetrics.cs:679`).
    pub zone_crimson: bool,
    /// `metrics.ZoneHallow` (`SceneMetrics.cs:680`).
    pub zone_hallow: bool,
    /// `metrics.ZoneJungle` (`SceneMetrics.cs:681`).
    pub zone_jungle: bool,
    /// `metrics.ZoneBeach` (`SceneMetrics.cs:698`, `WorldGen.oceanDepths`).
    pub zone_beach: bool,
    /// `metrics.ZoneGlowshroom` (`SceneMetrics.cs:684,724`): tile-derived from
    /// `EnoughTilesForGlowingMushroom` in `CalculateZones`, then overwritten
    /// by the dual-dungeons rescan on the below-surface override (`:716-731`).
    /// `Player.ZoneGlowshroom` copies this flag (`Player.cs:16809`).
    pub zone_glowshroom: bool,
    /// `metrics.ShimmerTileCount` = `_liquidCounts[LiquidID.Shimmer]`
    /// (`SceneMetrics.cs:601`): the type-3 liquid cells in the scan window.
    pub shimmer_tile_count: i32,
    /// `metrics.MushroomTileCount` (`SceneMetrics.cs:617` — the blocks
    /// 70/71/72/528).
    pub mushroom_tile_count: i32,
    /// `metrics.UndergroundForShimmering` (`SceneMetrics.cs:711`).
    pub underground_for_shimmering: bool,
    /// `metrics.ZoneShimmer` (`SceneMetrics.cs:712`; the `!ZoneDungeon` term
    /// rides [`Self::zone_dungeon`]).
    pub zone_shimmer: bool,
    /// `metrics.PerspectivePlayer.shimmering` read by `SceneState`'s shimmer
    /// visuals (`SceneState.cs:331`): buff 353's absorbed-shimmer state, not
    /// the raw `shimmerWet` pool contact.
    pub player_shimmering: bool,
    /// `metrics.PerspectivePlayer.shimmerMonolithShader` (`SceneState.cs:331`):
    /// set while the Shimmer Monolith (item 5347) is worn in a functional or
    /// vanity slot (`Player.ApplyShader` `Player.cs:14357-14359`, cleared in
    /// `ResetEffects` `:18569`). The scan driver fills it from the player.
    pub shimmer_monolith_shader: bool,
    // — the M2-BUFF-5 auras (`SceneMetrics.ScanTiles`, `:380-411`) —
    /// `HasCampfire`: a `Campfires` tile (215) with `frameY < 36` (the lit
    /// frames) or tile 405 with `frameX < 54` (`:380-383, 396-399`).
    pub has_campfire: bool,
    /// `WaterCandleCount` — tile 49, `frameX < 18` (`:384-387`).
    pub water_candle_count: i32,
    /// `PeaceCandleCount` — tile 372, `frameX < 18` (`:388-391`).
    pub peace_candle_count: i32,
    /// `ShadowCandleCount` — tile 646, `frameX < 18` (`:392-395`).
    pub shadow_candle_count: i32,
    /// `HasCatBast` — tile 506, `frameX < 72` (`:400-403`).
    pub has_cat_bast: bool,
    /// `HasHeartLantern` — tile 42, `frameY 324-358` (`:404-407`).
    pub has_heart_lantern: bool,
    /// `HasStarInBottle` — tile 42, `frameY 252-286` (`:408-411`).
    pub has_star_in_bottle: bool,
    /// `HasSunflower` — any tile 27 in the window, cancelled by a graveyard
    /// above `GraveyardTileMin` (`AggregateTileCounts`, `:622-631`).
    pub has_sunflower: bool,
    /// `HasGardenGnome` — any tile 567 in the window
    /// (`AggregateTileCounts`, `SceneMetrics.cs:597-600`); the
    /// `Player.HasGardenGnomeNearby` copy feeds the +0.2 luck term
    /// (`Player.cs:16726-16730`, `:29150-29153`).
    pub has_garden_gnome: bool,
    // — the M2-BUFF-8 banner fields (`SceneMetrics.cs:134-136`) —
    /// `NPCBannerBuff[]`: the banner ids present in the scan window.
    pub npc_banner_buff: Vec<bool>,
    /// `hasBanner` — any strength-enabled banner in the window.
    pub has_banner: bool,
    /// `MeteorTileCount` — the meteorite brick (37) tiles (`:618`).
    pub meteor_tile_count: i32,
    /// `DungeonTileCount` — the brick families 41/43/44/481/482/483 (`:619`).
    pub dungeon_tile_count: i32,
    /// `ZoneMeteor` (`:685`).
    pub zone_meteor: bool,
    /// `ZoneGraveyard` (`:686`).
    pub zone_graveyard: bool,
    /// `ZoneDungeon` (`:687-692`) — the depth + wall gates fill in the
    /// scan driver (they read the centre tile's wall).
    pub zone_dungeon: bool,
    /// `metrics.ZoneSkyHeight` (`SceneMetrics.cs:672`): the centre is
    /// above `worldSurface * 0.35`.
    pub zone_sky_height: bool,
    /// `metrics.ZoneOverworldHeight` (`:673`): between the sky band and
    /// the surface.
    pub zone_overworld_height: bool,
    /// `Main.invasionType` (`SceneState.cs:432`/`:456`/`:476`/`:500`): the
    /// goblin/pirate/martian/frost-legion gate of the RGB peripheral probe.
    /// Driver-filled; 0 = none.
    pub invasion_type: i32,
    /// `DD2Event.Ongoing` (`SceneState.cs:496`): the Old One's Army gate of
    /// the RGB peripheral probe. Driver-filled.
    pub dd2_event_ongoing: bool,
    /// `NPC.IsDeerclopsHostile()` (`NPC.cs:44487-44509`) for the Deerclops
    /// row of the RGB peripheral probe (`SceneState.cs:492`). Driver-filled.
    pub deerclops_hostile: bool,
    /// `metrics.BelowSurface` (`:674`): the centre is under the surface.
    pub below_surface: bool,
    /// `metrics.ZoneDirtLayerHeight` (`:675`).
    pub zone_dirt_layer_height: bool,
    /// `metrics.ZoneRockLayerHeight` (`:676`).
    pub zone_rock_layer_height: bool,
    /// `metrics.ZoneUnderworldHeight` (`:677`).
    pub zone_underworld_height: bool,
    /// `metrics.ZoneLihzhardTemple` (`:693`): the temple wall 87.
    pub zone_lihzhard_temple: bool,
    /// `metrics.ZoneGranite` (`:694`): the granite walls 184/180.
    pub zone_granite: bool,
    /// `metrics.ZoneMarble` (`:695`): the marble walls 183/178.
    pub zone_marble: bool,
    /// `metrics.ZoneHive` (`:696`): the hive walls 108/86.
    pub zone_hive: bool,
    /// `metrics.ZoneGemCave` (`:697`): the gem-cave walls 48..53.
    pub zone_gem_cave: bool,
    /// `metrics.ZoneUndergroundDesert` (`:699`): the desert + the
    /// sandstone walls + no house wall.
    pub zone_underground_desert: bool,
    /// `metrics.ZoneWaterCandle` (`:713`).
    pub zone_water_candle: bool,
    /// `metrics.ZonePeaceCandle` (`:714`).
    pub zone_peace_candle: bool,
    /// `metrics.ZoneShadowCandle` (`:715`).
    pub zone_shadow_candle: bool,
    /// `metrics.InTorchGodMinigame` (`SceneMetrics.cs:777-780`, W4-f33): the
    /// perspective player's `happyFunTorchTime` — the Torch God event runs.
    /// The music ladder reads it (`Main.cs:12807-12810` → track 101).
    pub in_torch_god_minigame: bool,
    // — the M6-AUDIO-2 music-box fields (`SceneMetrics.cs:186-188`) —
    /// `ActiveMusicBox`: the box id playing in the window (`frameY / 36`),
    /// -1 = none.
    pub active_music_box: i32,
    /// `MusicBoxSilence` — the silent box (`frameY / 36 == 100`).
    pub music_box_silence: bool,
    // — the S1-E-16 screen-effect inputs (`SceneMetrics.PerspectivePlayer`) —
    /// `Player.insideUnbreakableWalls` (`Player.cs:2812`): the dual-dungeon
    /// wall scan says the perspective player is boxed in (`ScreenObstruction`
    /// `:17`). The `Player` field itself is not ported — the scan driver fills
    /// this with `UnbreakableWallScan.InsideUnbreakableWalls`.
    pub inside_unbreakable_walls: bool,
    /// `Player.headcovered` (`Player.cs:2298`): the Obstructed buff (163) arm
    /// (`:11826-11829`). No `Player` field yet — filled from the buff.
    pub headcovered: bool,
    /// `DangerousDungeonCurse.GetProgressPlayerNeedsToMatch` (`:7-30`): the
    /// tier the perspective player's own zones demand (S1-E-16).
    pub curse_progress_needed: i32,
    /// `DangerousDungeonCurse.GetProgressPlayerCanSafelyMatch` (`:32-55`): the
    /// tier the world's downed bosses + hardmode let the player match.
    pub curse_progress_safely: i32,
    /// The `ScreenDarkness` NPC rows (`ScreenDarkness.cs:17-32` walks
    /// `Main.npc[]`): only the two kinds with an arm, carrying the fields those
    /// arms read. The driver fills it — `tr-core` has no NPC list.
    pub screen_darkness_npcs: Vec<ScreenDarknessNpc>,
    /// `Main.maxTilesX` / `Main.maxTilesY`: the `MoonlordPiece`/`Explosion`
    /// `Dead` walls (`MoonlordDeathDrama.cs:29-31`, `:105`).
    pub world_tiles: (i32, i32),
    // — the S1-L-1 tail (`ScanOnScreenTiles` `:453-584`, `ScanNPCPositions`
    // `:734-752`, `UpdateOreFinder` `:874-893`) —
    /// `HasClock`: tile 104 anywhere in the visual scan area (`:465-468`).
    pub has_clock: bool,
    /// `ActiveFountainColor` (`:485-525`): the last fountain row's colour, -1
    /// = none. `Main.CalculateWaterStyle` returns it when `>= 0`
    /// (`Main.cs:58997-59002`).
    pub active_fountain_color: i32,
    /// `ActiveMonolithType` (`:526-538`): 0..4 = the vortex/nebula/stardust/
    /// solar/moon-lord monoliths, -1 = none.
    pub active_monolith_type: i32,
    /// `BloodMoonMonolith`: tile 480, `frameY >= 54` (`:539-544`).
    pub blood_moon_monolith: bool,
    /// `EchoMonolith`: tile 657, `frameY >= 54` (`:545-550`).
    pub echo_monolith: bool,
    /// `ShimmerMonolithState` = `frameY / 54` of tile 658 (`:551-556`).
    pub shimmer_monolith_state: i32,
    /// `CRTMonolith` / `RetroMonolith` / `NoirMonolith` /
    /// `RadioThingMonolith`: tiles 720/721/725/733, `frameY >= 54`
    /// (`:557-580`).
    pub crt_monolith: bool,
    /// See [`SceneMetrics::crt_monolith`].
    pub retro_monolith: bool,
    /// See [`SceneMetrics::crt_monolith`].
    pub noir_monolith: bool,
    /// See [`SceneMetrics::crt_monolith`].
    pub radio_thing_monolith: bool,
    /// `TownNPCCount`: the town NPCs whose centre sits in the
    /// `TownNPCRectSize` rect around `Center` (`:746-749`).
    pub town_npc_count: i32,
    /// `ClosestNPCPosition` (`SceneMetrics.cs:138`): the nearest active NPC of
    /// each type, in world pixels — `[0.0, 0.0]` = none seen. The index space
    /// is `NPCID.Count` (`NPCID.cs:12465`).
    pub closest_npc_position: Vec<[f32; 2]>,
    /// `BestOreType` / `BestOrePosition`: the highest-priority ore in the scan
    /// window, nearest first (`:874-893`); -1 = none.
    pub best_ore_type: i32,
    /// See [`SceneMetrics::best_ore_type`].
    pub best_ore_position: (i32, i32),
    /// `_bestOreDistSq`: the squared tile distance of `best_ore_position`.
    pub best_ore_dist_sq: i32,
}

/// One NPC row the `ScreenDarkness` walk reads (`ScreenDarkness.cs:19-31`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenDarknessNpc {
    /// `Main.npc[i].type`.
    pub npc_type: i32,
    /// `Main.npc[i].Center`.
    pub center: [f32; 2],
    /// `Main.npc[i].ai[0]` — only the 370 arm reads it.
    pub ai0: f32,
    /// `Main.npc[i].ai[2]` — only the 370 arm reads it.
    pub ai2: f32,
    /// `Main.npc[i].localAI[1]` — only the 113 (Wall of Flesh) arm reads it.
    pub local_ai1: f32,
}

/// The `Player.SceneMetrics` aura read as a Copy snapshot — what
/// `UpdateLifeRegen` (`:19170-19178`), `UpdateManaRegen` (`:19448`) and the
/// scene-buff grants (`:25525-25555`) consume.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Auras {
    pub campfire: bool,
    pub heart_lantern: bool,
    pub star_in_bottle: bool,
    pub sunflower: bool,
    pub cat_bast: bool,
    /// `Player.SceneMetrics.ZoneShadowCandle` -> `AddBuff(350, 2)`
    /// (`Player.cs:25528-25531`): the Shadow Candle indicator buff, granted
    /// when a Shadow Candle is either placed or held (`SceneMetrics.cs:715`,
    /// `:765-768`).
    pub shadow_candle: bool,
    /// `Player.SceneMetrics.ZoneWaterCandle` -> `AddBuff(86, 2)`
    /// (`Player.cs:25520-25523`, F5-A4): the Water Candle indicator buff.
    pub water_candle: bool,
    /// `Player.SceneMetrics.ZonePeaceCandle` -> `AddBuff(157, 2)`
    /// (`Player.cs:25524-25527`, F5-A4): the Peace Candle indicator buff.
    pub peace_candle: bool,
    /// The Strong Wind grant gate (`Player.cs:25556-25559`):
    /// `!behindBackWall && ZoneSandstorm` → `AddBuff(194, 2)`. Derived in
    /// [`SceneMetrics::auras`] from the two scan flags (W4-c40).
    pub sandstorm_wind: bool,
    /// `SceneMetrics.hasBanner` (`SceneMetrics.cs:136`) — any strength-
    /// enabled banner in the scan window; the MonsterBanner (147) 2-tick
    /// indicator grant reads it (`Player.cs:25552-25555`).
    pub banner: bool,
}

/// `SceneMetrics.AssumedConstantScreenSize` / `ZoneScanPadding` /
/// `ZoneScanSize` (`SceneMetrics.cs:12-16`): 1920/16 + 25*2 - 1 = 169 wide,
/// 1200/16 + 25*2 - 1 = 124 tall.
pub const ZONE_SCAN_SIZE: (i32, i32) = (1920 / 16 + 25 * 2 - 1, 1200 / 16 + 25 * 2 - 1);

/// `SceneMetrics.NPCEventZoneRadius` (`SceneMetrics.cs:130`): the 4000 px
/// event-NPC radius behind the four `CloseEnoughTo*Tower` flags and
/// `CloseEnoughToDD2LanePortal` (`SceneMetrics.cs:276-284`). `Player.cs:16818-16822`
/// copies those into `ZoneTowerSolar/Vortex/Nebula/Stardust` (zone2 bits 1-4)
/// and `ZoneOldOneArmy` (zone4 bit 0) — so the net zone snapshot
/// (`NetMessage.cs:945-950`) needs them (a14-g24-11).
pub const NPC_EVENT_ZONE_RADIUS: i32 = 4000;

/// The biome-zone flags the player reads as a Copy snapshot — the torch-luck
/// verdict table's inputs (`Player.ZoneSnow`-family, `Player.cs:17924-18036`).
/// `ZoneLihzhardTemple` rides `SceneMetrics.zone_lihzhard_temple` since
/// S1-D-3 (the Golem's enrage gate reads it, `NPC.cs:19513`); the torch-luck
/// skip gate `!ZoneDungeon && !ZoneLihzhardTemple` (`:17923`) reads both
/// flags verbatim since W4-e27.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Zones {
    pub snow: bool,
    pub desert: bool,
    pub corrupt: bool,
    pub crimson: bool,
    pub hallow: bool,
    pub jungle: bool,
    /// `ZoneGlowshroom` — `SceneMetrics.ZoneGlowshroom` (`SceneMetrics.cs:684`,
    /// dual-dungeons override `:724`), copied by `Player.cs:16809`.
    pub glowshroom: bool,
    /// `ZoneGraveyard` (`SceneMetrics.cs:686`) — the vampire seed's
    /// sun-exposure gate reads it (`Player.cs:28681`, W4-d80).
    pub graveyard: bool,
    pub dungeon: bool,
    /// `ZoneLihzhardTemple` (`SceneMetrics.cs:693`, wall 87) — the Golem
    /// family's enrage gate input (`NPC.cs:19513`/`:31136`/`:19238`/
    /// `:31359`).
    pub temple: bool,
    /// `ZoneShimmer` (`SceneMetrics.cs:712` — the shimmer-tile threshold) —
    /// the FIRST biome-torch conversion arm (`Player.cs:40240`/`:40297`,
    /// W4-f33: the snapshot carried the flag all along, the `Zones` copy
    /// dropped it).
    pub shimmer: bool,
    /// `ZoneUndergroundDesert` (`SceneMetrics.cs:699` — the desert zone
    /// below the surface line) — the second half of the desert conversion
    /// arm (`Player.cs:40280`/`:40337`, W4-f33).
    pub underground_desert: bool,
    // — the `36 SyncPlayerZone` bit set (`NetMessage.cs:945-949` writes all
    //   five BitsBytes; `a14-g24-11`). The C# property slot is each flag's
    //   `Player.cs` getter line. —
    /// `ZoneMeteor` (`Player.cs:3450-3458`, zone1 bit 3).
    pub meteor: bool,
    /// `ZoneWaterCandle` (`Player.cs:3498-3508`, zone1 bit 7).
    pub water_candle: bool,
    /// `ZonePeaceCandle` (`Player.cs:3510-3518`, zone2 bit 0).
    pub peace_candle: bool,
    /// `ZoneTowerSolar` (`Player.cs:3522-3530`, zone2 bit 1) — the 4000 px
    /// `CloseEnoughToSolarTower` probe (`SceneMetrics.cs:276`).
    pub tower_solar: bool,
    /// `ZoneTowerVortex` (`Player.cs:3534-3542`, zone2 bit 2).
    pub tower_vortex: bool,
    /// `ZoneTowerNebula` (`Player.cs:3546-3554`, zone2 bit 3).
    pub tower_nebula: bool,
    /// `ZoneTowerStardust` (`Player.cs:3558-3566`, zone2 bit 4).
    pub tower_stardust: bool,
    /// `ZoneSkyHeight` (`Player.cs:3606-3616`, zone3 bit 0).
    pub sky_height: bool,
    /// `ZoneOverworldHeight` (`Player.cs:3618-3628`, zone3 bit 1).
    pub overworld_height: bool,
    /// `ZoneDirtLayerHeight` (`Player.cs:3630-3640`, zone3 bit 2).
    pub dirt_layer_height: bool,
    /// `ZoneRockLayerHeight` (`Player.cs:3642-3652`, zone3 bit 3).
    pub rock_layer_height: bool,
    /// `ZoneUnderworldHeight` (`Player.cs:3654-3664`, zone3 bit 4).
    pub underworld_height: bool,
    /// `ZoneBeach` (`Player.cs:3666-3676`, zone3 bit 5).
    pub beach: bool,
    /// `ZoneRain` (`Player.cs:3678-3688`, zone3 bit 6).
    pub rain: bool,
    /// `ZoneSandstorm` (`Player.cs:3690-3700`, zone3 bit 7).
    pub sandstorm: bool,
    /// `ZoneOldOneArmy` (`Player.cs:3702-3712`, zone4 bit 0) — the
    /// `CloseEnoughToDD2LanePortal` probe (`SceneMetrics.cs:284`).
    pub old_one_army: bool,
    /// `ZoneGranite` (`Player.cs:3714-3722`, zone4 bit 1).
    pub granite: bool,
    /// `ZoneMarble` (`Player.cs:3726-3734`, zone4 bit 2).
    pub marble: bool,
    /// `ZoneHive` (`Player.cs:3738-3746`, zone4 bit 3).
    pub hive: bool,
    /// `ZoneGemCave` (`Player.cs:3750-3758`, zone4 bit 4).
    pub gem_cave: bool,
    /// `ZoneShadowCandle` (`Player.cs:3786-3794`, zone4 bit 7).
    pub shadow_candle: bool,
}

/// The static thresholds from `SceneMetrics`'s static fields (`:24-64`).
pub mod thresholds {
    /// `SnowTileNormalThreshold` (`SceneMetrics.cs:42`).
    pub const SNOW_TILE_NORMAL: i32 = 1500;
    /// `SnowTileSkyblockThreshold` (`SceneMetrics.cs:44`) — the low-tiles
    /// skyblock arm of `SnowTileThreshold` (`:154-164`).
    pub const SNOW_TILE_SKYBLOCK: i32 = 300;
    /// `DesertTileNormalThreshold` (`SceneMetrics.cs:48`).
    pub const DESERT_TILE_NORMAL: i32 = 1500;
    /// `DesertTileSkyblockThreshold` (`SceneMetrics.cs:50`) — the low-tiles
    /// arm of `DesertTileThreshold` (`:166-176`).
    pub const DESERT_TILE_SKYBLOCK: i32 = 300;
    /// `GraveyardTileThreshold` (`SceneMetrics.cs:64`).
    pub const GRAVEYARD_TILE: i32 = 28;
    /// `GraveyardTileMin` (`SceneMetrics.cs:62`).
    pub const GRAVEYARD_TILE_MIN: i32 = 16;
    /// `GraveyardTileMax` (`SceneMetrics.cs:60`).
    pub const GRAVEYARD_TILE_MAX: i32 = 36;
    /// `CorruptionTileThreshold` (`SceneMetrics.cs:26`).
    pub const CORRUPTION_TILE: i32 = 300;
    /// `CrimsonTileThreshold` (`SceneMetrics.cs:30`).
    pub const CRIMSON_TILE: i32 = 300;
    /// `HallowTileThreshold` (`SceneMetrics.cs:34`).
    pub const HALLOW_TILE: i32 = 125;
    /// `SceneMetrics.HallowTileMax` (`SceneMetrics.cs:36`): the hallow
    /// "holy tiles" background pair's tint denominator.
    pub const HALLOW_TILE_MAX: i32 = 600;
    /// `JungleTileThreshold` (`SceneMetrics.cs:38`).
    pub const JUNGLE_TILE: i32 = 140;
    /// `ShimmerTileThreshold` (`SceneMetrics.cs:24`).
    pub const SHIMMER_TILE: i32 = 300;
    /// `MushroomTileThreshold` (`SceneMetrics.cs:52`).
    pub const MUSHROOM_TILE: i32 = 100;
    /// `MeteorTileThreshold` (`SceneMetrics.cs:56`).
    pub const METEOR_TILE: i32 = 75;
    /// `DungeonTileThreshold` (`SceneMetrics.cs:58`).
    pub const DUNGEON_TILE: i32 = 250;
}

/// `Main.ShouldShowInvisibleBlocksAndWalls` (`Main.cs:59650-59657`): the
/// Echo-sight gate every invisible-block/wall draw + light consumer reads
/// (`TileDrawing.Update` `:384`, `WallDrawing.Update` `:45`,
/// `LightingEngine.cs:127` / `LegacyLighting.cs:726`'s `DrawInvisibleWalls`,
/// `Main.DrawBlack` `:59567`). Verbatim: the Echo Monolith
/// (`SceneMetrics.EchoMonolith`, tile 657 `frameY >= 54`,
/// `SceneMetrics.cs:545-550`) wins outright; otherwise the perspective
/// player's `CanSeeInvisibleBlocks` (the Spectre Goggles 4409 /
/// vanity-worn Echo Monolith 5345 grants, `Player.cs:14549`/`:14216`).
pub fn should_show_invisible_blocks_and_walls(
    echo_monolith: bool,
    can_see_invisible_blocks: bool,
) -> bool {
    if !echo_monolith {
        return can_see_invisible_blocks;
    }
    true
}

/// `TileDrawing.IsVisible` (`TileDrawing.cs:1431-1452`), verbatim: the
/// Echo-coating flag (`tile.invisibleBlock()` — the port's sparse
/// `World.extras` bit) hides the cell unless sight is granted; the
/// martian-conduit platform row 48 (`frameY / 18 == 48`) and the two
/// always-invisible kinds (541 `TileID.EchoBlock`, 631
/// `StinkbugHousingBlockerEcho`) ride the flag REGARDLESS of the coating
/// bit. `show_invisible_blocks` is `_shouldShowInvisibleBlocks`
/// (`TileDrawing.Update` `:379` = [`should_show_invisible_blocks_and_walls`]).
pub fn tile_is_visible(
    kind: u16,
    frame_y: i16,
    invisible_block: bool,
    show_invisible_blocks: bool,
) -> bool {
    let mut flag = invisible_block;
    match kind {
        19 => {
            if frame_y as i32 / 18 == 48 {
                flag = true;
            }
        }
        541 | 631 => flag = true,
        _ => {}
    }
    if flag {
        return show_invisible_blocks;
    }
    true
}

/// `Main.WallLightAt(i, j, showInvisibleWalls)` (`Main.cs:56664-56681`),
/// verbatim: a `Main.wallLight[wall]` wall always lights the background
/// cell; otherwise a HIDDEN Echo-coated wall counts as light (the
/// `!showInvisibleWalls → return tile.invisibleWall()` arm — the coating
/// lets the cave backdrop show through), and a shown one does not.
/// W4-g78: the pure predicate; the `render/bg.rs::wall_light_at` consumer
/// (which reads only the `WALL_LIGHT` table today) is contested by the
/// W4-g70 bg-layers lane — the wiring (thread the frame's sight value into
/// `draw_rock`/`should_draw_background_tile_at`) lands with that merge.
pub fn wall_light_at(wall_is_light: bool, invisible_wall: bool, show_invisible: bool) -> bool {
    if !wall_is_light {
        if !show_invisible {
            return invisible_wall;
        }
        return false;
    }
    true
}

/// `Main.wallDungeon` (`Main.cs:10882-10892`): the brick/background walls
/// the dungeon zone requires behind the scan centre.
pub fn is_dungeon_wall(wall: u16) -> bool {
    matches!(wall, 7 | 8 | 9 | 94..=99)
}

/// `SceneMetrics.SnowTileThreshold` (`SceneMetrics.cs:154-164`): the skyblock
/// low-tiles flag picks 300 (`SnowTileSkyblockThreshold`) over the normal 1500.
/// `WorldGen.Skyblock.lowTiles` rides `World.skyblock_low_tiles`.
/// (g67 `f8c4b659` fold, research/134 R5.)
pub fn snow_tile_threshold(skyblock_low_tiles: bool) -> i32 {
    if skyblock_low_tiles {
        thresholds::SNOW_TILE_SKYBLOCK
    } else {
        thresholds::SNOW_TILE_NORMAL
    }
}

/// `SceneMetrics.DesertTileThreshold` (`SceneMetrics.cs:166-176`): the same
/// low-tiles arm (300 / 1500).
pub fn desert_tile_threshold(skyblock_low_tiles: bool) -> i32 {
    if skyblock_low_tiles {
        thresholds::DESERT_TILE_SKYBLOCK
    } else {
        thresholds::DESERT_TILE_NORMAL
    }
}

/// `SceneMetrics.IsValidForOreFinder` (`SceneMetrics.cs:895-910`): the metal
/// detector skips the frame variants that are not the ore itself — tile 227's
/// placed-metal frames 272..=374 and tile 129's crystal shard frames 324+.
pub fn is_valid_for_ore_finder(tile: &crate::tile::Tile) -> bool {
    match tile.kind {
        227 => (272..=374).contains(&tile.frame_x),
        129 => tile.frame_x >= 324,
        _ => true,
    }
}

impl SceneMetrics {
    /// `SceneMetrics.AnyNPCs` (`SceneMetrics.cs:317-320`):
    /// `ClosestNPCPosition[type] != Vector2.Zero` — any active NPC of that
    /// type seen by `ScanNPCPositions`.
    pub fn any_npcs(&self, npc_type: usize) -> bool {
        self.closest_npc_position
            .get(npc_type)
            .is_some_and(|&pos| pos != [0.0, 0.0])
    }

    /// `SceneMetrics.WithinRangeOfNPC` (`SceneMetrics.cs:912-920`): the
    /// nearest active NPC of `npc_type` (stored in world pixels) within
    /// `range` of the scan centre.
    pub fn within_range_of_npc(&self, npc_type: usize, range: f64) -> bool {
        let Some(pos) = self.closest_npc_position.get(npc_type) else {
            return false;
        };
        if *pos == [0.0, 0.0] {
            return false;
        }
        let dx = pos[0] - self.center[0];
        let dy = pos[1] - self.center[1];
        (dx * dx + dy * dy) as f64 <= range * range
    }

    /// `SceneMetrics.CloseEnoughToSolarTower` (`SceneMetrics.cs:276`): the
    /// Solar Pillar (NPC 517) within `NPCEventZoneRadius` of the scan centre.
    /// `Player.cs:16818` copies it to `Player.ZoneTowerSolar` — zone2 bit 1 of
    /// the net zone send (a14-g24-11).
    pub fn close_enough_to_solar_tower(&self) -> bool {
        self.within_range_of_npc(517, NPC_EVENT_ZONE_RADIUS as f64)
    }

    /// `SceneMetrics.CloseEnoughToVortexTower` (`SceneMetrics.cs:278`): the
    /// Vortex Pillar (NPC 422). `Player.cs:16819` → `ZoneTowerVortex`
    /// (zone2 bit 2).
    pub fn close_enough_to_vortex_tower(&self) -> bool {
        self.within_range_of_npc(422, NPC_EVENT_ZONE_RADIUS as f64)
    }

    /// `SceneMetrics.CloseEnoughToNebulaTower` (`SceneMetrics.cs:280`): the
    /// Nebula Pillar (NPC 507). `Player.cs:16820` → `ZoneTowerNebula`
    /// (zone2 bit 3).
    pub fn close_enough_to_nebula_tower(&self) -> bool {
        self.within_range_of_npc(507, NPC_EVENT_ZONE_RADIUS as f64)
    }

    /// `SceneMetrics.CloseEnoughToStardustTower` (`SceneMetrics.cs:282`): the
    /// Stardust Pillar (NPC 493). `Player.cs:16821` → `ZoneTowerStardust`
    /// (zone2 bit 4).
    pub fn close_enough_to_stardust_tower(&self) -> bool {
        self.within_range_of_npc(493, NPC_EVENT_ZONE_RADIUS as f64)
    }

    /// `SceneMetrics.CloseEnoughToDD2LanePortal` (`SceneMetrics.cs:284`): the
    /// Old One's Army lane portal (NPC 549). `Player.cs:16822` →
    /// `ZoneOldOneArmy` (zone4 bit 0).
    pub fn close_enough_to_dd2_lane_portal(&self) -> bool {
        self.within_range_of_npc(549, NPC_EVENT_ZONE_RADIUS as f64)
    }

    /// `SceneMetrics.DistanceToMoonLord` (`SceneMetrics.cs:286-297`): the
    /// Euclidean distance from the scan centre to `ClosestNPCPosition[398]`
    /// (the Moon Lord core), `None` when that slot is still zero.
    pub fn distance_to_moon_lord(&self) -> Option<f32> {
        let pos = *self.closest_npc_position.get(398)?;
        if pos == [0.0, 0.0] {
            return None;
        }
        let dx = self.center[0] - pos[0];
        let dy = self.center[1] - pos[1];
        Some((dx * dx + dy * dy).sqrt())
    }

    /// `SceneMetrics.MoonLordSkyIntensity` (`SceneMetrics.cs:299-310`):
    /// `1f - Utils.SmoothStep(3000f, 6000f, DistanceToMoonLord)` — 1 within
    /// 3000 px of the Moon Lord core, 0 beyond 6000 px, `None` without one.
    pub fn moon_lord_sky_intensity(&self) -> Option<f32> {
        let d = self.distance_to_moon_lord()?;
        Some(1.0 - ((d - 3000.0) / (6000.0 - 3000.0)).clamp(0.0, 1.0))
    }

    /// `SceneMetrics.Reset` — zeroed counts and flags.
    pub fn new() -> Self {
        Self {
            center: [0.0; 2],
            tile_center: (0, 0),
            behind_backwall: false,
            shimmer_tile_count: 0,
            mushroom_tile_count: 0,
            underground_for_shimmering: false,
            zone_shimmer: false,
            player_shimmering: false,
            shimmer_monolith_shader: false,
            tile_counts: vec![0; TILE_COUNT],
            ocean_sand_tile_count: 0,
            sand_tile_count: 0,
            holy_tile_count: 0,
            snow_tile_count: 0,
            graveyard_tile_count: 0,
            desert_sand_tile_count: 0,
            jungle_tile_count: 0,
            evil_tile_count: 0,
            blood_tile_count: 0,
            honey_block_count: 0,
            party_monolith_count: 0,
            surface_atmospherics: false,
            zone_rain: false,
            deerclops_near: false,
            skyblock_low_tiles: false,
            remix_world: false,
            infected_seed: false,
            zone_snow: false,
            zone_desert: false,
            zone_sandstorm: false,
            zone_corrupt: false,
            zone_crimson: false,
            zone_hallow: false,
            zone_jungle: false,
            zone_beach: false,
            zone_glowshroom: false,
            has_campfire: false,
            water_candle_count: 0,
            peace_candle_count: 0,
            shadow_candle_count: 0,
            has_cat_bast: false,
            has_heart_lantern: false,
            has_star_in_bottle: false,
            has_sunflower: false,
            has_garden_gnome: false,
            npc_banner_buff: vec![false; 293],
            has_banner: false,
            meteor_tile_count: 0,
            dungeon_tile_count: 0,
            zone_meteor: false,
            zone_graveyard: false,
            zone_dungeon: false,
            zone_sky_height: false,
            zone_overworld_height: false,
            invasion_type: 0,
            dd2_event_ongoing: false,
            deerclops_hostile: false,
            below_surface: false,
            zone_dirt_layer_height: false,
            zone_rock_layer_height: false,
            zone_underworld_height: false,
            zone_lihzhard_temple: false,
            zone_granite: false,
            zone_marble: false,
            zone_hive: false,
            zone_gem_cave: false,
            zone_underground_desert: false,
            zone_water_candle: false,
            zone_peace_candle: false,
            zone_shadow_candle: false,
            in_torch_god_minigame: false,
            active_music_box: -1,
            music_box_silence: false,
            inside_unbreakable_walls: false,
            headcovered: false,
            curse_progress_needed: 0,
            curse_progress_safely: 0,
            screen_darkness_npcs: Vec::new(),
            world_tiles: (0, 0),
            has_clock: false,
            active_fountain_color: -1,
            active_monolith_type: -1,
            blood_moon_monolith: false,
            echo_monolith: false,
            shimmer_monolith_state: 0,
            crt_monolith: false,
            retro_monolith: false,
            noir_monolith: false,
            radio_thing_monolith: false,
            town_npc_count: 0,
            closest_npc_position: vec![[0.0; 2]; 697],
            best_ore_type: -1,
            best_ore_position: (0, 0),
            best_ore_dist_sq: i32::MAX,
        }
    }

    /// The [`Auras`] snapshot of the scan.
    pub fn auras(&self) -> Auras {
        Auras {
            campfire: self.has_campfire,
            heart_lantern: self.has_heart_lantern,
            star_in_bottle: self.has_star_in_bottle,
            sunflower: self.has_sunflower,
            cat_bast: self.has_cat_bast,
            shadow_candle: self.zone_shadow_candle,
            water_candle: self.zone_water_candle,
            peace_candle: self.zone_peace_candle,
            // `Player.cs:25556`: `!this.behindBackWall && this.ZoneSandstorm`
            // (the player flags mirror the scan, `:16715`).
            sandstorm_wind: !self.behind_backwall && self.zone_sandstorm,
            banner: self.has_banner,
        }
    }

    /// The zone-flag snapshot the torch-luck table consumes (see [`Zones`])
    /// and the `36 SyncPlayerZone` body packs (`a14-g24-11`).
    pub fn zones(&self) -> Zones {
        Zones {
            snow: self.zone_snow,
            desert: self.zone_desert,
            corrupt: self.zone_corrupt,
            crimson: self.zone_crimson,
            hallow: self.zone_hallow,
            jungle: self.zone_jungle,
            glowshroom: self.zone_glowshroom,
            graveyard: self.zone_graveyard,
            dungeon: self.zone_dungeon,
            temple: self.zone_lihzhard_temple,
            shimmer: self.zone_shimmer,
            underground_desert: self.zone_underground_desert,
            meteor: self.zone_meteor,
            water_candle: self.zone_water_candle,
            peace_candle: self.zone_peace_candle,
            tower_solar: self.close_enough_to_solar_tower(),
            tower_vortex: self.close_enough_to_vortex_tower(),
            tower_nebula: self.close_enough_to_nebula_tower(),
            tower_stardust: self.close_enough_to_stardust_tower(),
            sky_height: self.zone_sky_height,
            overworld_height: self.zone_overworld_height,
            dirt_layer_height: self.zone_dirt_layer_height,
            rock_layer_height: self.zone_rock_layer_height,
            underworld_height: self.zone_underworld_height,
            beach: self.zone_beach,
            rain: self.zone_rain,
            sandstorm: self.zone_sandstorm,
            old_one_army: self.close_enough_to_dd2_lane_portal(),
            granite: self.zone_granite,
            marble: self.zone_marble,
            hive: self.zone_hive,
            gem_cave: self.zone_gem_cave,
            shadow_candle: self.zone_shadow_candle,
        }
    }

    /// `metrics.EnoughTilesForSnow` (`SceneMetrics.cs:258`) - reads
    /// `SnowTileThreshold` with the world's stored `Skyblock.lowTiles` flag;
    /// [`Self::enough_tiles_for_snow_at`] takes an explicit flag.
    pub fn enough_tiles_for_snow(&self) -> bool {
        self.enough_tiles_for_snow_at(self.skyblock_low_tiles)
    }

    /// `EnoughTilesForSnow` with the world's `Skyblock.lowTiles` flag.
    pub fn enough_tiles_for_snow_at(&self, skyblock_low_tiles: bool) -> bool {
        self.snow_tile_count >= snow_tile_threshold(skyblock_low_tiles)
    }

    /// `metrics.EnoughTilesForDesert` (`SceneMetrics.cs:262`) - uses the
    /// world's stored `Skyblock.lowTiles` flag.
    pub fn enough_tiles_for_desert(&self) -> bool {
        self.enough_tiles_for_desert_at(self.skyblock_low_tiles)
    }

    /// `EnoughTilesForDesert` with the world's `Skyblock.lowTiles` flag.
    pub fn enough_tiles_for_desert_at(&self, skyblock_low_tiles: bool) -> bool {
        self.desert_sand_tile_count >= desert_tile_threshold(skyblock_low_tiles)
    }

    /// `metrics.EnoughTilesForGraveyard` (`SceneMetrics.cs:272`; threshold
    /// `GraveyardTileThreshold`, `:64`).
    pub fn enough_tiles_for_graveyard(&self) -> bool {
        self.graveyard_tile_count >= thresholds::GRAVEYARD_TILE
    }

    /// `metrics.EnoughTilesForJungle` (`SceneMetrics.cs:254`).
    pub fn enough_tiles_for_jungle(&self) -> bool {
        self.jungle_tile_count >= thresholds::JUNGLE_TILE
    }

    /// `metrics.EnoughTilesForHallow` (`SceneMetrics.cs:256`).
    pub fn enough_tiles_for_hallow(&self) -> bool {
        self.holy_tile_count >= thresholds::HALLOW_TILE
    }

    /// `metrics.EnoughTilesForCorruption` (`SceneMetrics.cs:264`).
    pub fn enough_tiles_for_corruption(&self) -> bool {
        self.evil_tile_count >= thresholds::CORRUPTION_TILE
    }

    /// `metrics.EnoughTilesForCrimson` (`SceneMetrics.cs:266`).
    pub fn enough_tiles_for_crimson(&self) -> bool {
        self.blood_tile_count >= thresholds::CRIMSON_TILE
    }

    /// `metrics.EnoughTilesForShimmer` (`SceneMetrics.cs:252`): the type-3
    /// liquid cells in the window (the scan's liquid counting feeds it).
    pub fn enough_tiles_for_shimmer(&self) -> bool {
        self.shimmer_tile_count >= thresholds::SHIMMER_TILE
    }

    /// `metrics.EnoughTilesForGlowingMushroom` (`SceneMetrics.cs:260`).
    pub fn enough_tiles_for_glowing_mushroom(&self) -> bool {
        self.mushroom_tile_count >= thresholds::MUSHROOM_TILE
    }

    /// `SceneMetrics.AggregateTileCounts` (`SceneMetrics.cs:586-666`).
    /// The `HasGardenGnome` marker landed with W4-e26 (the luck input); the
    /// `infectedSeed ×3` sunflower scaling (`:588-592`) and the remixWorld
    /// id-set branch (`:605-616`) read the driver-copied world flags.
    pub fn aggregate_tile_counts(&mut self) {
        // `num = -10` (`:588`), tripled to `-30` on the infection seed
        // (`:589-592`): each sunflower counts as −10 evil/blood tiles
        // (vanilla's sunflower suppression).
        let sunflower_term: i32 = self.count(27) * if self.infected_seed { -30 } else { -10 };
        // `SceneMetrics.cs:603`:
        self.holy_tile_count = self.count(109)
            + self.count(492)
            + self.count(110)
            + self.count(113)
            + self.count(117)
            + self.count(116)
            + self.count(164)
            + self.count(403)
            + self.count(402);
        // `SceneMetrics.cs:604`:
        self.snow_tile_count = self.count(147)
            + self.count(148)
            + self.count(161)
            + self.count(162)
            + self.count(164)
            + self.count(163)
            + self.count(200);
        // `SceneMetrics.cs:605-616`: the remix branch drops 226 from the
        // jungle set and adds the remix-only 474 (evil) / 195 (blood) tiles;
        // the non-remix branch keeps 226.
        if self.remix_world {
            self.jungle_tile_count =
                self.count(60) + self.count(61) + self.count(62) + self.count(74) + self.count(225);
            self.evil_tile_count = self.count(23)
                + self.count(661)
                + self.count(24)
                + self.count(25)
                + self.count(32)
                + self.count(112)
                + self.count(163)
                + self.count(400)
                + self.count(398)
                + sunflower_term
                + self.count(474);
            self.blood_tile_count = self.count(199)
                + self.count(662)
                + self.count(201)
                + self.count(203)
                + self.count(200)
                + self.count(401)
                + self.count(399)
                + self.count(234)
                + self.count(352)
                + sunflower_term
                + self.count(195);
        } else {
            self.jungle_tile_count = self.count(60)
                + self.count(61)
                + self.count(62)
                + self.count(74)
                + self.count(226)
                + self.count(225);
            self.evil_tile_count = self.count(23)
                + self.count(661)
                + self.count(24)
                + self.count(25)
                + self.count(32)
                + self.count(112)
                + self.count(163)
                + self.count(400)
                + self.count(398)
                + sunflower_term;
            self.blood_tile_count = self.count(199)
                + self.count(662)
                + self.count(201)
                + self.count(203)
                + self.count(200)
                + self.count(401)
                + self.count(399)
                + self.count(234)
                + self.count(352)
                + sunflower_term;
        }
        // `SceneMetrics.cs:617`: the glowing-mushroom block set.
        self.mushroom_tile_count =
            self.count(70) + self.count(71) + self.count(72) + self.count(528);
        // `SceneMetrics.cs:602`: `HoneyBlockCount = _tileCounts[229]`.
        self.honey_block_count = self.count(229);
        // `SceneMetrics.cs:618-619`:
        self.meteor_tile_count = self.count(37);
        self.dungeon_tile_count = self.count(41)
            + self.count(43)
            + self.count(44)
            + self.count(481)
            + self.count(482)
            + self.count(483);
        // `SceneMetrics.cs:620`:
        self.sand_tile_count = self.count(53)
            + self.count(112)
            + self.count(116)
            + self.count(234)
            + self.count(397)
            + self.count(398)
            + self.count(402)
            + self.count(399)
            + self.count(396)
            + self.count(400)
            + self.count(403)
            + self.count(401);
        // `SceneMetrics.cs:621`: `PartyMonolithCount = _tileCounts[455]`.
        self.party_monolith_count = self.count(455);
        // `SceneMetrics.cs:622-631`: tombstones minus half the sunflowers
        // (integer division), floored at zero; `HasSunflower` rides the same
        // counts (`:622-631`) — any tile 27 raises it, a graveyard above
        // `GraveyardTileMin` (16) cancels it.
        self.graveyard_tile_count = self.count(85) - self.count(27) / 2;
        self.has_sunflower = self.count(27) > 0;
        if self.graveyard_tile_count < 0 {
            self.graveyard_tile_count = 0;
        }
        if self.graveyard_tile_count > thresholds::GRAVEYARD_TILE_MIN {
            self.has_sunflower = false;
        }
        // `SceneMetrics.cs:597-600`: any garden gnome (tile 567) in the
        // window raises the marker — no graveyard cancel (that is the
        // sunflower's rule only). W4-e26: the luck +0.2 input.
        self.has_garden_gnome = self.count(567) > 0;
        // `SceneMetrics.cs:636-647`: clamp each sum at zero before the
        // cross-subtraction.
        self.holy_tile_count = self.holy_tile_count.max(0);
        self.evil_tile_count = self.evil_tile_count.max(0);
        self.blood_tile_count = self.blood_tile_count.max(0);
        // `SceneMetrics.cs:648-652`: the holy/evil/blood cross-subtraction, in
        // the original order, then clamp again (`:653-664`).
        let holy_before = self.holy_tile_count;
        self.holy_tile_count -= self.evil_tile_count;
        self.holy_tile_count -= self.blood_tile_count;
        self.evil_tile_count -= holy_before;
        self.blood_tile_count -= holy_before;
        self.holy_tile_count = self.holy_tile_count.max(0);
        self.evil_tile_count = self.evil_tile_count.max(0);
        self.blood_tile_count = self.blood_tile_count.max(0);
        // `SceneMetrics.cs:665`: `Math.Max(0, SandTileCount - OceanSandTileCount)`.
        self.desert_sand_tile_count = (self.sand_tile_count - self.ocean_sand_tile_count).max(0);
    }

    /// `SceneMetrics.ScanOnScreenTiles` (`SceneMetrics.cs:453-584`): the
    /// visual-area pass — the clock, the music box, the fountain colour and
    /// the monolith states. `area` is the C#'s `visualScanArea` as
    /// `(left, top, right, bottom)` in tiles, already inflated by 28
    /// (`Main.cs:64247-64248`); the C# re-clamps it to the world here.
    pub fn scan_on_screen_tiles(&mut self, world: &World, area: (i32, i32, i32, i32)) {
        // `WorldUtils.ClampToWorld` (`WorldBuilding/WorldUtils.cs:9-14`, fluff 0).
        let left = area.0.clamp(0, world.width);
        let top = area.1.clamp(0, world.height);
        let right = area.2.clamp(0, world.width);
        let bottom = area.3.clamp(0, world.height);
        for x in left..right {
            for y in top..bottom {
                let Some(tile) = world.tile(x, y) else {
                    continue;
                };
                // `:460-464`: absent or inactive tiles are skipped.
                if !tile.active() {
                    continue;
                }
                // `:465-468`.
                if tile.kind == 104 {
                    self.has_clock = true;
                }
                match tile.kind {
                    // `:471-484`: the music box — `frameY / 36` is the track,
                    // 100 the silent box.
                    139 => {
                        if tile.frame_x >= 36 {
                            let num = tile.frame_y as i32 / 36;
                            if num == 100 {
                                self.music_box_silence = true;
                            } else {
                                self.active_music_box = num;
                            }
                        }
                    }
                    // `:485-525`: the fountain colour, keyed on the frame
                    // column (`frameX / 36`) of the flowing frame.
                    207 => {
                        if tile.frame_y >= 72 {
                            self.active_fountain_color = match tile.frame_x as i32 / 36 {
                                0 => 0,
                                1 => 12,
                                2 => 3,
                                3 => 5,
                                4 => 2,
                                5 => 10,
                                6 => 4,
                                7 => 9,
                                8 => 8,
                                9 => 6,
                                _ => -1,
                            };
                        }
                    }
                    // `:526-538`: the four pillar monoliths share tile 410
                    // (`frameX / 36` picks one), the Moon Lord's is 509.
                    410 => {
                        if tile.frame_y >= 56 {
                            self.active_monolith_type = tile.frame_x as i32 / 36;
                        }
                    }
                    509 => {
                        if tile.frame_y >= 56 {
                            self.active_monolith_type = 4;
                        }
                    }
                    // `:539-580`: the six single-purpose monoliths.
                    480 => {
                        self.blood_moon_monolith = self.blood_moon_monolith || tile.frame_y >= 54
                    }
                    657 => self.echo_monolith = self.echo_monolith || tile.frame_y >= 54,
                    658 => self.shimmer_monolith_state = tile.frame_y as i32 / 54,
                    720 => self.crt_monolith = self.crt_monolith || tile.frame_y >= 54,
                    721 => self.retro_monolith = self.retro_monolith || tile.frame_y >= 54,
                    725 => self.noir_monolith = self.noir_monolith || tile.frame_y >= 54,
                    733 => {
                        self.radio_thing_monolith = self.radio_thing_monolith || tile.frame_y >= 54
                    }
                    _ => {}
                }
            }
        }
    }

    /// `_tileCounts[id]` as an `i32` summand.
    fn count(&self, id: u16) -> i32 {
        self.tile_counts[id as usize] as i32
    }

    /// `SceneMetrics.UpdateOreFinder` (`SceneMetrics.cs:874-893`): keep the
    /// highest-priority ore, nearest first. Called from `ScanTiles` per active
    /// tile (`:448`), so the position rides the scan window.
    pub fn update_ore_finder(&mut self, pos: (i32, i32), tile: &crate::tile::Tile) {
        let priority = crate::tiledata::ORE_FINDER_PRIORITY[tile.kind as usize];
        if priority <= 0 {
            return;
        }
        // `num2` = the standing winner's priority, -1 when none (`:881`).
        let best = if self.best_ore_type < 0 {
            -1
        } else {
            crate::tiledata::ORE_FINDER_PRIORITY[self.best_ore_type as usize] as i32
        };
        if priority as i32 >= best && is_valid_for_ore_finder(tile) {
            let dx = pos.0 - self.tile_center.0;
            let dy = pos.1 - self.tile_center.1;
            let dist_sq = dx * dx + dy * dy;
            if priority as i32 != best || dist_sq < self.best_ore_dist_sq {
                self.best_ore_type = tile.kind as i32;
                self.best_ore_position = pos;
                self.best_ore_dist_sq = dist_sq;
            }
        }
    }

    /// `SceneMetrics.CalculateZones` (`SceneMetrics.cs:668-732`), M1 subset.
    /// `world_surface` is `Main.worldSurface`; `underworld_layer` is
    /// `Main.UnderworldLayer`; `rock_layer` is `Main.rockLayer`; `max_tiles_x`
    /// is `Main.maxTilesX`; `raining` is `Main.raining`; `sandstorm_happening`
    /// is `Sandstorm.Happening`. The depth flags the heat/water filters read
    /// (`ZoneOverworldHeight`, …) derive straight from `tile_center` in the
    /// phase-3 driver. The `drunkWorld` dungeon override (`:687-692`) is applied
    /// by the scan driver before this call (`scene_scan::scan_scene_full`); the
    /// remix atmospherics arm and the remix/`ZoneDungeon` override
    /// (`:701-704`) read the driver-copied [`Self::remix_world`].
    pub fn calculate_zones(
        &mut self,
        world_surface: f64,
        underworld_layer: i32,
        rock_layer: f64,
        max_tiles_x: i32,
        max_tiles_y: i32,
        raining: bool,
        sandstorm_happening: bool,
    ) {
        // `SceneMetrics.cs:678-681`:
        self.zone_corrupt = self.evil_tile_count >= thresholds::CORRUPTION_TILE;
        self.zone_crimson = self.blood_tile_count >= thresholds::CRIMSON_TILE;
        self.zone_hallow = self.holy_tile_count >= thresholds::HALLOW_TILE;
        let zone_underworld_height = self.tile_center.1 > underworld_layer;
        self.zone_jungle =
            self.jungle_tile_count >= thresholds::JUNGLE_TILE && !zone_underworld_height;
        // `SceneMetrics.cs:672-677`: the depth bands —
        // `ZoneSkyHeight` (the centre above `worldSurface * 0.35`),
        // `ZoneOverworldHeight` (the surface's upper part),
        // `BelowSurface`, `ZoneDirtLayerHeight`, `ZoneRockLayerHeight`,
        // `ZoneUnderworldHeight`.
        let ty = self.tile_center.1 as f64;
        self.zone_sky_height = ty <= world_surface * 0.349_999_994_039_535_5;
        self.zone_overworld_height =
            ty <= world_surface && ty > world_surface * 0.349_999_994_039_535_5;
        self.below_surface = ty > world_surface;
        self.zone_dirt_layer_height = ty <= rock_layer && ty > world_surface;
        self.zone_rock_layer_height = ty <= underworld_layer as f64 && ty > rock_layer;
        self.zone_underworld_height = zone_underworld_height;
        // `SceneMetrics.cs:682-683`: `ZoneSnow`/`ZoneDesert` read the
        // skyblock-aware thresholds. The flag rides the metrics (the scan
        // driver copies `World.skyblock_low_tiles` in); the no-arg getters
        // keep the normal threshold for the classic callers.
        self.zone_snow = self.enough_tiles_for_snow_at(self.skyblock_low_tiles);
        self.zone_desert = self.enough_tiles_for_desert_at(self.skyblock_low_tiles);
        // `SceneMetrics.cs:684`: `ZoneGlowshroom = EnoughTilesForGlowingMushroom`.
        self.zone_glowshroom = self.enough_tiles_for_glowing_mushroom();
        // `SceneMetrics.cs:685-686`:
        self.zone_meteor = self.meteor_tile_count >= thresholds::METEOR_TILE;
        self.zone_graveyard = self.enough_tiles_for_graveyard();
        // `SceneMetrics.cs:698` via `WorldGen.oceanDepths` (`WorldGen.cs:4351`,
        // ported as [`ocean_depths`]):
        self.zone_beach = ocean_depths(
            world_surface,
            rock_layer,
            self.tile_center.0,
            max_tiles_x,
            self.tile_center.1,
        );
        // `SceneMetrics.cs:700` via `WorldGen.IsSurfaceForAtmospherics`
        // (`WorldGen.cs:11002-11013`): the classic arm is the surface band;
        // the remix arm is the rock layer down to `maxTilesY - 350`.
        self.surface_atmospherics = if self.remix_world {
            if (self.tile_center.1 as f64) > rock_layer {
                self.tile_center.1 < max_tiles_y - 350
            } else {
                false
            }
        } else {
            self.tile_center.1 as f64 <= world_surface
        };
        // `SceneMetrics.cs:701-704`: on a remix world the dungeon never counts
        // as surface for atmospherics (no rain/snow there).
        if self.remix_world && self.zone_dungeon {
            self.surface_atmospherics = false;
        }
        // `SceneMetrics.cs:705-710`:
        // `ZoneRain = Main.raining && SurfaceAtmospherics`,
        // `ZoneSandstorm = ZoneDesert && SurfaceAtmospherics && Sandstorm.Happening`,
        // then the ONE-WAY suppression — a sandstorm clears the rain zone
        // (W4-d130 final cross-note: rain does NOT gate the sandstorm;
        // `Sandstorm.UpdateTime` (`Sandstorm.cs:32-77`) reads only wind —
        // the storms coexist as state, the sandstorm wins the ZONE). The
        // downstream consumers: `Rain.MakeRain`'s `!ZoneRain` early-out
        // (`Rain.cs:32`, `rain.rs::spawn`) stops rain DROP spawns in the
        // storm zone, and the rain ambience cue's `ZoneRain && !ZoneSnow`
        // gate (`Main.cs:11857`) fades track 28 out; the blizzard pair
        // (`SceneState.cs:78`) needs ZoneRain too. `Main.raining` itself
        // stays up — the event keeps draining its rainTime through the
        // storm (`Main.cs:66710`), and the rain resumes when the storm's
        // zone gate drops.
        // `SceneMetrics.cs:705`:
        self.zone_rain = raining && self.surface_atmospherics;
        // `SceneMetrics.cs:706`:
        self.zone_sandstorm = self.zone_desert && self.surface_atmospherics && sandstorm_happening;
        // `SceneMetrics.cs:707-710`: the ONE-WAY gate — a sandstorm clears
        // the rain zone (g67f-weather-bible); the rain never clears the
        // sandstorm (witness `zone_sandstorm_suppresses_zone_rain`).
        if self.zone_sandstorm {
            self.zone_rain = false;
        }
        // `SceneMetrics.cs:711-712`: the shimmer depth window and the zone —
        // `EnoughTilesForShimmer` is `_liquidCounts[3] >= 300`
        // (`:252`, threshold `:24`); the `!ZoneDungeon` term waits for the
        // dungeon zone (M4-NPC families).
        self.underground_for_shimmering = (self.tile_center.1 as f64) > world_surface + 84.0
            && (self.tile_center.1 as i64) < max_tiles_y as i64 - 396;
        // `SceneMetrics.cs:712`: the shimmer zone also needs `!ZoneDungeon`.
        self.zone_shimmer = self.shimmer_tile_count >= thresholds::SHIMMER_TILE
            && self.underground_for_shimmering
            && !self.zone_dungeon;
        // `SceneMetrics.cs:713-715`: the candle zones ride their counters.
        self.zone_water_candle = self.water_candle_count > 0;
        self.zone_peace_candle = self.peace_candle_count > 0;
        self.zone_shadow_candle = self.shadow_candle_count > 0;
    }

    /// `CalculateZones`' wall terms (`SceneMetrics.cs:693-699`): the
    /// centre tile's wall picks the temple/granite/marble/hive/gem-cave
    /// zones, and the underground-desert zone needs the desert + the
    /// sandstone walls + no house wall.
    pub fn calculate_wall_zones(&mut self, world: &World) {
        let wall = world
            .tile(self.tile_center.0, self.tile_center.1)
            .map(|t| t.wall)
            .unwrap_or(0);
        self.zone_lihzhard_temple = wall == 87; // `:693`
        self.zone_granite = wall == 184 || wall == 180; // `:694`
        self.zone_marble = wall == 183 || wall == 178; // `:695`
        self.zone_hive = wall == 108 || wall == 86; // `:696`
        self.zone_gem_cave = (48..=53).contains(&wall); // `:697`

        // `:699`: the desert zone + under the surface + a sandstone wall
        // (the conversion sets + 223) + no house wall (`Main.wallHouse`,
        // the FULL 279-id table in `crate::edit::wall_house`).
        self.zone_underground_desert = self.zone_desert
            && self.below_surface
            && (SANDSTONE_WALLS.contains(&wall)
                || HARDENED_SAND_WALLS.contains(&wall)
                || wall == 223)
            && !crate::edit::wall_house(wall);
    }

    /// `CalculateZones`' dual-dungeons tail (`SceneMetrics.cs:716-731`): on a
    /// `Main.dualDungeonsSeed` world, below the surface and not in the
    /// underworld, the vanilla downward walk re-picks the zone set from the
    /// scan column (`NPCSpawningFlagsForDualDungeons.cs`). The walk touches no
    /// RNG.
    pub fn apply_dual_dungeon_zones(&mut self, world: &World) {
        if !world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS)
            || !self.below_surface
            || self.zone_underworld_height
        {
            return;
        }
        let (x, y) = self.tile_center;
        let mut flags = DualDungeonZoneFlags::default();
        // `:719`: `for (i = 0; i < 300 && (!CanScan || !ScanZonesFor); i++)`.
        // `CanScan` short-circuits `ScanZonesFor`, so the row only scans when
        // its first cell is a solid, non-boulder, non-plate tile.
        let mut i = 0;
        while i < 300 {
            let row = y + i;
            if dual_dungeon_can_scan(world, x, row)
                && dual_dungeon_scan_zones(&mut flags, world, x, row)
            {
                break;
            }
            i += 1;
        }
        let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
        // `:722`: `ZoneDungeon = f.ZoneDungeon && Main.wallDungeon[wall]`.
        self.zone_dungeon = flags.zone_dungeon && is_dungeon_wall(wall);
        self.zone_snow = flags.zone_snow;
        self.zone_glowshroom = flags.zone_glowshroom;
        self.zone_corrupt = flags.zone_corrupt;
        self.zone_crimson = flags.zone_crimson;
        self.zone_jungle = flags.zone_jungle;
        self.zone_hallow = flags.zone_hallow;
        self.zone_lihzhard_temple = flags.zone_lihzhard_temple;
        // `:730`: the desert wall triple gate + no house wall (the FULL
        // `Main.wallHouse` table via `crate::edit::wall_house`).
        self.zone_underground_desert = flags.zone_underground_desert
            && (SANDSTONE_WALLS.contains(&wall)
                || HARDENED_SAND_WALLS.contains(&wall)
                || wall == 223)
            && !crate::edit::wall_house(wall);
    }
}

/// `NPCSpawningFlagsForDualDungeons`'s nine flags (`:6-24`).
#[derive(Clone, Copy, Debug, Default)]
struct DualDungeonZoneFlags {
    zone_dungeon: bool,
    zone_snow: bool,
    zone_glowshroom: bool,
    zone_corrupt: bool,
    zone_crimson: bool,
    zone_jungle: bool,
    zone_hallow: bool,
    zone_lihzhard_temple: bool,
    zone_underground_desert: bool,
}

/// `NPCSpawningFlagsForDualDungeons.CanScan` (`:26-42`): `WorldGen.SolidTile3`
/// and the boulder / plate / dart / dummy rejects.
fn dual_dungeon_can_scan(world: &World, x: i32, y: i32) -> bool {
    if !crate::stray::solid_tile3(world, x, y) {
        return false;
    }
    let Some(tile) = world.tile(x, y) else {
        return false;
    };
    let kind = tile.kind;
    // `:33`: `TileID.Sets.Boulders[type]`.
    if crate::tiledata::SET_BOULDERS.has(kind) {
        return false;
    }
    // `:37`: plate 48, dart trap 137, target dummy 232.
    !matches!(kind, 48 | 137 | 232)
}

/// `NPCSpawningFlagsForDualDungeons.ScanZonesFor` (`:44-213`): the tile-type
/// switch plus the wall-gated arms. Returns whether the row hit a zone.
fn dual_dungeon_scan_zones(
    f: &mut DualDungeonZoneFlags,
    world: &World,
    x: i32,
    y: i32,
) -> bool {
    let Some(tile) = world.tile(x, y) else {
        return false;
    };
    let kind = tile.kind;
    // `:47`: `Framing.GetTileSafely(x, y - 1).wall`.
    let wall = world.tile(x, y - 1).map(|t| t.wall).unwrap_or(0);
    let mut result = false;
    match kind {
        // `:51-62`.
        109 | 110 | 113 | 116 | 117 | 118 | 164 | 385 | 402 | 403 | 492 => {
            f.zone_hallow = true;
            result = true;
        }
        // `:65-73`.
        147 | 148 | 161 | 162 | 206 | 224 => {
            f.zone_snow = true;
            result = true;
        }
        // `:74-83`.
        60 | 61 | 62 | 74 | 225 | 383 | 384 => {
            f.zone_jungle = true;
            result = true;
        }
        // `:84-91`: jungle grass floor + a dual-dungeons jungle wall.
        59 | 120 => {
            if wall > 0 && DUAL_DUNGEONS_JUNGLE_WALLS.contains(&wall) {
                f.zone_jungle = true;
                result = true;
            }
        }
        // `:92-98`: stone / dungeon brick only count behind the cavern wall.
        1 | 38 => {
            if wall > 0 && wall == CAVERN_BRICK_WALL {
                result = true;
            }
        }
        // `:99-101`.
        191 => result = true,
        // `:102-113`.
        23 | 24 | 25 | 32 | 112 | 398 | 400 | 474 | 661 => {
            f.zone_corrupt = true;
            result = true;
        }
        // `:114-117`: `ZoneSnow = (ZoneCorrupt = true)`.
        163 => {
            f.zone_corrupt = true;
            f.zone_snow = true;
            result = true;
        }
        // `:118-121`: `ZoneSnow = (ZoneCrimson = true)`.
        200 => {
            f.zone_crimson = true;
            f.zone_snow = true;
            result = true;
        }
        // `:122-133`.
        195 | 199 | 201 | 203 | 234 | 352 | 399 | 401 | 662 => {
            f.zone_crimson = true;
            result = true;
        }
        // `:134-145`: dungeon brick — the flag only when below the rock layer.
        41 | 43 | 44 | 481 | 482 | 483 => {
            if (y as f64) > world.rock_layer {
                f.zone_dungeon = true;
            }
            result = true;
        }
        // `:146-149`.
        226 => {
            f.zone_lihzhard_temple = true;
            result = true;
        }
        // `:150-156`.
        70 | 71 | 72 | 528 => {
            f.zone_glowshroom = true;
            result = true;
        }
        _ => {}
    }
    // `:158-174`: the cracked-brick / brick floor arms (tile 123).
    if kind == 123 && wall > 0 {
        if wall == CAVERN_BRICK_WALL {
            result = true;
        } else if DUAL_DUNGEONS_JUNGLE_WALLS.contains(&wall) {
            f.zone_jungle = true;
            result = true;
        } else if wall == TEMPLE_BRICK_WALL {
            f.zone_lihzhard_temple = true;
            result = true;
        }
    }
    // `:175-211`: the second switch, the ebonstone/stone wall pairs and the
    // desert sand behind a conversion wall.
    match kind {
        22 | 140 => {
            if matches!(wall, 69 | 217 | 220 | 3 | 233) {
                f.zone_corrupt = true;
                result = true;
            }
        }
        204 | 347 => {
            if matches!(wall, 81 | 218 | 221 | 83 | 77) {
                f.zone_crimson = true;
                result = true;
            }
        }
        53 | 112 | 116 | 234 | 396 | 397 | 398 | 399 | 400 | 401 | 402 | 403 => {
            if HARDENED_SAND_WALLS.contains(&wall)
                || SANDSTONE_WALLS.contains(&wall)
                || wall == 223
            {
                f.zone_underground_desert = true;
                result = true;
            }
        }
        _ => {}
    }
    result
}

/// `DungeonGenerationStyles.Cavern.BrickWallType` (`DungeonGenerationStyles.cs:192`).
const CAVERN_BRICK_WALL: u16 = 349;
/// `DungeonGenerationStyles.Temple.BrickWallType` (`:646`).
const TEMPLE_BRICK_WALL: u16 = 87;
/// `WallID.Sets.DualDungeonsJungleBiomeWalls` (`WallID.cs:38`):
/// `CreateBoolSet(64, 204, 205, 206, 207, 15)`.
const DUAL_DUNGEONS_JUNGLE_WALLS: [u16; 6] = [64, 204, 205, 206, 207, 15];

// `Main.wallHouse` is the FULL 279-id table; it lives in one place,
// [`crate::edit::wall_house`], and the underground-desert zone (here and in
// the dual-dungeons rescan) refuses those walls through it. `Main.cs:10027-10863`.

/// `WallID.Sets.Conversion.Sandstone` (`WallID.cs:21`).
const SANDSTONE_WALLS: [u16; 8] = [187, 220, 222, 221, 275, 308, 310, 309];
/// `WallID.Sets.Conversion.HardenedSand` (`WallID.cs:23`).
const HARDENED_SAND_WALLS: [u16; 8] = [216, 217, 219, 218, 304, 305, 307, 306];

// W4-d129 census witnesses (written-not-run, code-only lane): the
// `AggregateTileCounts` arms + the `EnoughTilesFor*` threshold statics.
#[cfg(test)]
#[path = "scene_w4_d129_aggregate.rs"]
mod scene_w4_d129_aggregate;

// W4-d129 census witnesses: the `CalculateZones` depth bands, the wall-zone
// id sets and the shimmer/rain/sandstorm gates.
#[cfg(test)]
#[path = "scene_w4_d129_zones.rs"]
mod scene_w4_d129_zones;

#[cfg(test)]
mod s1_l_1_zone_tests {
    use super::*;

    fn metrics_at(y: i32) -> SceneMetrics {
        let mut m = SceneMetrics::new();
        m.tile_center = (100, y);
        m
    }

    #[test]
    fn the_depth_bands_follow_scene_metrics_672_677() {
        // `SceneMetrics.cs:672-677`: the sky band (above the surface's
        // 0.35), the overworld band, below the surface, the dirt layer, the
        // rock layer and the underworld.
        let surface = 100.0;
        let rock = 200.0;
        let underworld = 400;
        let mut m = metrics_at(20);
        m.calculate_zones(surface, underworld, rock, 1000, 500, false, false);
        assert!(m.zone_sky_height);
        assert!(!m.zone_overworld_height);
        assert!(!m.below_surface);

        let mut m = metrics_at(60);
        m.calculate_zones(surface, underworld, rock, 1000, 500, false, false);
        assert!(!m.zone_sky_height);
        assert!(m.zone_overworld_height);
        assert!(!m.below_surface);

        let mut m = metrics_at(150);
        m.calculate_zones(surface, underworld, rock, 1000, 500, false, false);
        assert!(m.below_surface);
        assert!(m.zone_dirt_layer_height);
        assert!(!m.zone_rock_layer_height);

        let mut m = metrics_at(300);
        m.calculate_zones(surface, underworld, rock, 1000, 500, false, false);
        assert!(m.zone_rock_layer_height);
        assert!(!m.zone_underworld_height);

        let mut m = metrics_at(450);
        m.calculate_zones(surface, underworld, rock, 1000, 500, false, false);
        assert!(m.zone_underworld_height);
    }

    #[test]
    fn the_wall_zones_follow_scene_metrics_694_699() {
        // `SceneMetrics.cs:693-699`: the centre tile's wall picks the
        // temple/granite/marble/hive/gem-cave zones.
        let mut w = World::new("t".into(), 200, 200);
        let (tx, ty) = (100i32, 100i32);

        let mut m = metrics_at(ty);
        let idx = w.index(tx, ty);
        w.tiles[idx].wall = 87; // the lihzhard brick
        m.calculate_wall_zones(&w);
        assert!(m.zone_lihzhard_temple);

        let mut m = metrics_at(ty);
        let idx = w.index(tx, ty);
        w.tiles[idx].wall = 184; // the granite wall
        m.calculate_wall_zones(&w);
        assert!(m.zone_granite);

        let mut m = metrics_at(ty);
        let idx = w.index(tx, ty);
        w.tiles[idx].wall = 183; // the marble wall
        m.calculate_wall_zones(&w);
        assert!(m.zone_marble);

        let mut m = metrics_at(ty);
        let idx = w.index(tx, ty);
        w.tiles[idx].wall = 108; // the hive wall
        m.calculate_wall_zones(&w);
        assert!(m.zone_hive);

        let mut m = metrics_at(ty);
        let idx = w.index(tx, ty);
        w.tiles[idx].wall = 50; // the gem-cave wall
        m.calculate_wall_zones(&w);
        assert!(m.zone_gem_cave);
    }

    #[test]
    fn the_underground_desert_needs_the_desert_and_a_sandstone_wall() {
        // `SceneMetrics.cs:699`: the desert zone + under the surface + a
        // sandstone/hardened-sand/223 wall + no house wall.
        let mut w = World::new("t".into(), 200, 200);
        let (tx, ty) = (100i32, 100i32);
        let mut m = metrics_at(ty);
        m.zone_desert = true;
        m.below_surface = true;
        let idx = w.index(tx, ty);
        w.tiles[idx].wall = 187; // the sandstone wall
        m.calculate_wall_zones(&w);
        assert!(m.zone_underground_desert);

        // The house walls (60) refuse it.
        let mut m = metrics_at(ty);
        m.zone_desert = true;
        m.below_surface = true;
        let idx = w.index(tx, ty);
        w.tiles[idx].wall = 60;
        m.calculate_wall_zones(&w);
        assert!(!m.zone_underground_desert);
    }

    #[test]
    fn the_candle_zones_follow_the_counters() {
        // `SceneMetrics.cs:713-715`.
        let mut m = metrics_at(50);
        m.calculate_zones(100.0, 400, 200.0, 1000, 500, false, false);
        assert!(!m.zone_water_candle);
        m.water_candle_count = 1;
        m.peace_candle_count = 2;
        m.shadow_candle_count = 3;
        m.calculate_zones(100.0, 400, 200.0, 1000, 500, false, false);
        assert!(m.zone_water_candle);
        assert!(m.zone_peace_candle);
        assert!(m.zone_shadow_candle);
    }

    #[test]
    fn the_glowshroom_zone_rides_calculate_zones_and_the_dual_dungeon_override() {
        // `SceneMetrics.cs:684`: `ZoneGlowshroom = EnoughTilesForGlowingMushroom`.
        let mut m = metrics_at(100);
        m.mushroom_tile_count = thresholds::MUSHROOM_TILE - 1;
        m.calculate_zones(100.0, 400, 200.0, 1000, 500, false, false);
        assert!(!m.zone_glowshroom);
        assert!(!m.zones().glowshroom);
        m.mushroom_tile_count = thresholds::MUSHROOM_TILE;
        m.calculate_zones(100.0, 400, 200.0, 1000, 500, false, false);
        assert!(m.zone_glowshroom);
        assert!(
            m.zones().glowshroom,
            "Player.ZoneGlowshroom copies SceneMetrics.ZoneGlowshroom (Player.cs:16809)"
        );

        // `SceneMetrics.cs:716-731`: the dual-dungeon rescan overwrites the
        // tile-derived flag; `zones()` reads the stored field, not a recompute.
        let mut w = World::new("t".into(), 200, 200);
        w.micro_seeds
            .insert(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
        let idx = w.index(100, 150);
        w.tiles[idx].kind = 70; // `:150-156`: a glowing-mushroom block.
        w.tiles[idx].flags |= crate::tile::FLAG_ACTIVE;
        // y=150 is below `world_surface` 100 and above `UnderworldLayer` 400.
        let mut m = metrics_at(150);
        m.mushroom_tile_count = 0;
        m.calculate_zones(100.0, 400, 200.0, 1000, 500, false, false);
        assert!(m.below_surface);
        assert!(!m.zone_glowshroom);
        m.apply_dual_dungeon_zones(&w);
        assert!(m.zone_glowshroom);
        assert!(m.zones().glowshroom);

        // A stored false stays false even when the tile count is at threshold.
        m.zone_glowshroom = false;
        m.mushroom_tile_count = thresholds::MUSHROOM_TILE;
        assert!(!m.zones().glowshroom);
    }
}

/// `WorldGen.oceanDepths` (`WorldGen.cs:10989-11000`): the beach bands at the world's
/// left/right edges, above `oceanLevel` = `(worldSurface + rockLayer)/2 + 40`
/// (`WorldGen.cs:4351`). `WorldGen.beachDistance` = 380 (`WorldGen.cs:4058`).
pub fn ocean_depths(world_surface: f64, rock_layer: f64, x: i32, max_tiles_x: i32, y: i32) -> bool {
    const BEACH_DISTANCE: i32 = 380;
    let ocean_level = (world_surface + rock_layer) / 2.0 + 40.0;
    if y as f64 > ocean_level {
        return false;
    }
    x < BEACH_DISTANCE || x > max_tiles_x - BEACH_DISTANCE
}

/// `TileID.Sets.isDesertBiomeSand` (`TileID.cs:189`): the sands that count as
/// ocean/desert sand.
pub fn is_desert_biome_sand(kind: u16) -> bool {
    matches!(kind, 53 | 397 | 396 | 400 | 403 | 401)
}

/// The `Sandstorm` event (`Events/Sandstorm.cs`).
///
/// The Severity transitions are pure; the start/severity-intention rolls draw
/// from the caller's `rng` — vanilla pulls them from the shared `Main.rand`
/// (`Sandstorm.cs:64,71,83,91,120`), passed in as [`crate::UnifiedRandom`]
/// (the `UpdateTime` stream, as `Main.rand` is consumed there).
/// `TR_SANDSTORM` (see [`SceneState::force`]) is the primary determinism lever.
pub struct Sandstorm {
    /// `Sandstorm.Happening` (`Sandstorm.cs:14`).
    pub happening: bool,
    /// `Sandstorm.TimeLeft` (`Sandstorm.cs:16`).
    pub time_left: i32,
    /// `Sandstorm.Severity` (`Sandstorm.cs:18`).
    pub severity: f32,
    /// `Sandstorm.IntendedSeverity` (`Sandstorm.cs:20`).
    pub intended_severity: f32,
}

/// `SANDSTORM_DURATION_MINIMUM` / `_MAXIMUM` (`Sandstorm.cs:10-12`).
const SANDSTORM_DURATION_MIN: i32 = 28800;
const SANDSTORM_DURATION_MAX: i32 = 86400;
/// `Sandstorm.cs:58-59`: the start-delay base (`num = 21600`) and its
/// hardmode/non-hardmode denominators.
const SANDSTORM_START_DELAY: i32 = 21600;
const SANDSTORM_START_DENOM_CLASSIC: i32 = SANDSTORM_START_DELAY * 3;
const SANDSTORM_START_DENOM_HARDMODE: i32 = SANDSTORM_START_DELAY * 2;

impl Sandstorm {
    /// A fresh, not-happening storm.
    pub fn new() -> Self {
        Self {
            happening: false,
            time_left: 0,
            severity: 0.0,
            intended_severity: 0.0,
        }
    }

    /// `Sandstorm.HasSufficientWind` (`Sandstorm.cs:22-25`).
    pub fn has_sufficient_wind(wind_speed_current: f32) -> bool {
        wind_speed_current.abs() >= 0.6
    }

    /// `Sandstorm.UpdateTime` (`Sandstorm.cs:32-77`). `day_rate` is
    /// `Main.dayRate`; `rng` is the shared `Main.rand` stream the rolls read;
    /// `wind_speed_current` is `Main.windSpeedCurrent`;
    /// `hard_mode` is `Main.hardMode` — the start-delay denominator
    /// (`:58-59`: `num = 21600 * (hardMode ? 2 : 3)`, W4-c40).
    ///
    /// This is the non-client (`Main.netMode != 1`) form; the client gate
    /// lives in [`Self::update_time_for_net`].
    pub fn update_time(
        &mut self,
        day_rate: i32,
        rng: &mut crate::UnifiedRandom,
        wind_speed_current: f32,
        hard_mode: bool,
    ) {
        self.update_time_for_net(day_rate, rng, wind_speed_current, hard_mode, false);
    }

    /// `Sandstorm.UpdateTime` (`Sandstorm.cs:32-77`) with the `Main.netMode != 1`
    /// gate (`:34`): on a client (`is_client` = `Main.netMode == 1`) the whole
    /// state machine and the shared `Main.rand` draws (`Next(num)` `:64`,
    /// `Next(18000)` `:71`) are skipped — only `UpdateSeverity()` (`:76`) runs.
    /// Returns `true` when `ChangeSeverityIntentions` ran (`Sandstorm.cs:93-96`
    /// then sends `NetMessage.SendData(7)` off a client: the 1/18000 roll, a
    /// `StartSandstorm` `:122` or a `StopSandstorm` `:129`); the caller turns
    /// it into the host re-push. Always `false` on a client.
    pub fn update_time_for_net(
        &mut self,
        day_rate: i32,
        rng: &mut crate::UnifiedRandom,
        wind_speed_current: f32,
        hard_mode: bool,
        is_client: bool,
    ) -> bool {
        let mut repush = false;
        if !is_client {
            if self.happening {
                // `Sandstorm.cs:38-41`:
                if self.time_left > SANDSTORM_DURATION_MAX {
                    self.time_left = 0;
                }
                // `Sandstorm.cs:42-46`: decay, plus the 15×/tick wind penalty.
                self.time_left -= day_rate;
                if !Self::has_sufficient_wind(wind_speed_current) {
                    self.time_left -= 15 * day_rate;
                }
                // `Sandstorm.cs:47-50`: dead-calm wind ends the storm at once.
                if wind_speed_current == 0.0 {
                    self.time_left = 0;
                }
                // `Sandstorm.cs:51-54`:
                if self.time_left <= 0 {
                    self.stop_sandstorm(rng);
                    repush = true;
                }
            } else {
                // `Sandstorm.cs:58-59`: start-delay denominator —
                // `num = ((!Main.hardMode) ? (num * 3) : (num * 2))` (W4-c40:
                // the hardMode arm was pinned off before `World.hard_mode`
                // existed; the roll slot count/order is unchanged).
                let num = if hard_mode {
                    SANDSTORM_START_DENOM_HARDMODE
                } else {
                    SANDSTORM_START_DENOM_CLASSIC
                };
                // `Sandstorm.cs:60-69`: one roll per day-rate tick.
                if Self::has_sufficient_wind(wind_speed_current) {
                    for _ in 0..day_rate {
                        if rng.next_range(0, num) == 0 {
                            self.start_sandstorm(rng);
                            repush = true;
                        }
                    }
                }
            }
            // `Sandstorm.cs:71-74`:
            if rng.next_range(0, 18000) == 0 {
                self.change_severity_intentions(rng);
                repush = true;
            }
        }
        // `Sandstorm.cs:76`:
        self.update_severity();
        repush
    }

    /// `Sandstorm.StartSandstorm` (`Sandstorm.cs:117-122`).
    pub fn start_sandstorm(&mut self, rng: &mut crate::UnifiedRandom) {
        self.happening = true;
        self.time_left = rng.next_range(SANDSTORM_DURATION_MIN, SANDSTORM_DURATION_MAX + 1);
        self.change_severity_intentions(rng);
    }

    /// `Sandstorm.StopSandstorm` (`Sandstorm.cs:125-130`).
    pub fn stop_sandstorm(&mut self, rng: &mut crate::UnifiedRandom) {
        self.happening = false;
        self.time_left = 0;
        self.change_severity_intentions(rng);
    }

    /// `Sandstorm.WorldClear` (`Sandstorm.cs:27-30`): the per-world reset
    /// clears ONLY `Happening` — the severity/intent state survives
    /// (the C#'s own scope; `Main.cs:52247`'s WorldClear family). The
    /// port's live reset is `App::new`'s fresh `Sandstorm`; this is the
    /// vanilla entry point for the swap path (W4-c40).
    pub fn world_clear(&mut self) {
        self.happening = false;
    }

    /// `Sandstorm.ChangeSeverityIntentions` (`Sandstorm.cs:79-97`); its
    /// `NetMessage.SendData(7)` tail (`:93-96`) is emitted by the caller
    /// (`update_time_for_net`'s return value, which every call site here sets).
    fn change_severity_intentions(&mut self, rng: &mut crate::UnifiedRandom) {
        if self.happening {
            // `Sandstorm.cs:83`: 0.4..1.0 while a storm runs.
            self.intended_severity = 0.4 + rng.next_float();
        } else if rng.next_range(0, 3) == 0 {
            // `Sandstorm.cs:85-88`: a third of the time it wants to stay clear.
            self.intended_severity = 0.0;
        } else {
            // `Sandstorm.cs:89-92`: otherwise a low ambient severity.
            self.intended_severity = rng.next_float() * 0.3;
        }
    }

    /// `Sandstorm.UpdateSeverity` (`Sandstorm.cs:99-115`): approach
    /// `intended_severity` at 0.003/tick, snapping on overshoot.
    pub fn update_severity(&mut self) {
        // `Sandstorm.cs:101-108`: NaN guards.
        if self.severity.is_nan() {
            self.severity = 0.0;
        }
        if self.intended_severity.is_nan() {
            self.intended_severity = 0.0;
        }
        // `Sandstorm.cs:109-110`: `Math.Sign` gives 0 on equality.
        let num = match self.intended_severity - self.severity {
            d if d > 0.0 => 1,
            d if d < 0.0 => -1,
            _ => 0,
        };
        self.severity = (self.severity + 0.003 * num as f32).clamp(0.0, 1.0);
        // `Sandstorm.cs:111-114`: crossed the target this tick — snap to it.
        let crossed = match self.intended_severity - self.severity {
            d if d > 0.0 => 1,
            d if d < 0.0 => -1,
            _ => 0,
        };
        if num != crossed {
            self.severity = self.intended_severity;
        }
    }

    /// `TR_SANDSTORM=<0..1>` pin: hold the severity at a fixed value with the
    /// storm running (value > 0). With `severity == intended_severity`,
    /// `update_severity` is a no-op, so the pin survives the state machine.
    pub fn force_severity(&mut self, value: f32) {
        let v = value.clamp(0.0, 1.0);
        self.severity = v;
        self.intended_severity = v;
        self.happening = v > 0.0;
    }

    /// `Sandstorm.ShowSandstormVisuals` (`Sandstorm.cs:132-139`): is the
    /// sandstorm filter/overlay visibly on. The bg inputs are the caller's
    /// (`Main.bgStyle` desert-variant check and `Main.bgDelay`).
    pub fn show_sandstorm_visuals(
        &self,
        zone_sandstorm: bool,
        bg_is_desert_variant: bool,
        bg_delay: i32,
    ) -> bool {
        if self.happening && zone_sandstorm && bg_is_desert_variant {
            return bg_delay < 50;
        }
        false
    }
}

/// `Utils.CenteredRectangle(center, size).Contains(point)` (`Utils.cs:961`) in
/// the form the Moonlord draw gates use: `half` are the rect's half extents,
/// and the containment is left/top-inclusive, right/bottom-exclusive on the
/// truncated point (`(int)(center - size/2)`, `(int)size`).
fn in_centred_rect(centre: [f32; 2], half: [f32; 2], point: [i32; 2]) -> bool {
    let left = (centre[0] - half[0]) as i32;
    let top = (centre[1] - half[1]) as i32;
    let width = (half[0] * 2.0) as i32;
    let height = (half[1] * 2.0) as i32;
    point[0] >= left && point[0] < left + width && point[1] >= top && point[1] < top + height
}

/// `MoonlordDeathDrama.MoonlordPiece` (`MoonlordDeathDrama.cs:11-85`): one
/// flung boss part. `tr-core` stays render-free, so the field carries the
/// sheet name instead of a texture.
#[derive(Clone, Debug, PartialEq)]
pub struct MoonlordPiece {
    /// `Images/Misc/MoonExplosion/<name>` (`:231-237`).
    pub sheet: &'static str,
    /// `_position` (`:15`), world pixels.
    pub position: [f32; 2],
    /// `_velocity` (`:17`).
    pub velocity: [f32; 2],
    /// `_origin` (`:19`), sheet pixels.
    pub origin: [f32; 2],
    /// `_rotation` (`:21`).
    pub rotation: f32,
    /// `_rotationVelocity` (`:23`).
    pub rotation_velocity: f32,
}

impl MoonlordPiece {
    /// `MoonlordPiece.Dead` (`:25-35`): off the bottom, or past either wall.
    fn dead(&self, max_tiles_x: i32, max_tiles_y: i32) -> bool {
        self.position[1] > (max_tiles_y * 16) as f32 - 480.0
            || self.position[0] < 480.0
            || self.position[0] >= (max_tiles_x * 16) as f32 - 480.0
    }

    /// `MoonlordPiece.Update` (`:47-53`): gravity, the rotating drag, the step.
    fn update(&mut self) {
        self.velocity[1] += 0.3;
        self.rotation += self.rotation_velocity;
        self.rotation_velocity *= 0.99;
        self.position[0] += self.velocity[0];
        self.position[1] += self.velocity[1];
    }

    /// `MoonlordPiece.InDrawRange` (`:60-63`) against
    /// `Utils.CenteredRectangle(Main.screenPosition + screen/2, (screenW + 1000,
    /// screenH + 1000))` (`:200`): `Main.screenWidth`/`Height` are the restored
    /// device size (`PlayerInput.SetZoom_World`/`SetZoom_Unscaled`) and the
    /// rect is NOT divided by the world zoom (it lives in world pixels, like
    /// `screenPosition`). `centre` is the port's view centre in world pixels.
    /// `Rectangle.Contains(Point)` truncates `position` toward zero and is
    /// left/top-inclusive but right/bottom-exclusive (`Utils.cs:961`, XNA
    /// `Rectangle.Contains`).
    pub fn in_draw_range(&self, centre: [f32; 2], screen: [f32; 2], _zoom: f32) -> bool {
        let half = [screen[0] * 0.5 + 500.0, screen[1] * 0.5 + 500.0];
        in_centred_rect(
            centre,
            half,
            [self.position[0] as i32, self.position[1] as i32],
        )
    }
}

/// `MoonlordDeathDrama.MoonlordExplosion` (`MoonlordDeathDrama.cs:87-143`): one
/// 7-frame blast sprite.
#[derive(Clone, Debug, PartialEq)]
pub struct MoonlordExplosion {
    /// `_position` (`:91`), world pixels.
    pub position: [f32; 2],
    /// `_frameCounter` (`:97`).
    pub frame_counter: i32,
    /// `_frameSpeed` (`:99`) — `Main.rand.Next(2, 4)` at spawn (`:242`).
    pub frame_speed: i32,
}

impl MoonlordExplosion {
    /// `MoonlordExplosion.Dead` (`:101-111`): off the world, or the 7 frames
    /// are spent (`frameCounter >= frameSpeed * 7`).
    fn dead(&self, max_tiles_x: i32, max_tiles_y: i32) -> bool {
        self.position[1] > (max_tiles_y * 16) as f32 - 480.0
            || self.position[0] < 480.0
            || self.position[0] >= (max_tiles_x * 16) as f32 - 480.0
            || self.frame_counter >= self.frame_speed * 7
    }

    /// `MoonlordExplosion.Update` (`:123-127`): the counter only — the frame
    /// index is `frameCounter / frameSpeed`, resolved at draw time.
    fn update(&mut self) {
        self.frame_counter += 1;
    }

    /// `MoonlordExplosion.InDrawRange` (`:137-140`), same rect as the piece
    /// (`MoonlordDeathDrama.cs:212`, no `/ zoom` on `Main.screenWidth/Height`).
    pub fn in_draw_range(&self, centre: [f32; 2], screen: [f32; 2], _zoom: f32) -> bool {
        let half = [screen[0] * 0.5 + 500.0, screen[1] * 0.5 + 500.0];
        in_centred_rect(
            centre,
            half,
            [self.position[0] as i32, self.position[1] as i32],
        )
    }

    /// `MoonlordExplosion.Update`'s draw-time frame index (`:128`):
    /// `_frameCounter / _frameSpeed` into the `Frame(1, 7)` grid — C#
    /// divides with no clamp (at the death tick `frame_counter == speed * 7`
    /// the raw index is 7, outside the 7 rows 0..6; `dead()` removes the blast
    /// before draw so that frame is never rendered).
    pub fn frame_index(&self) -> u32 {
        (self.frame_counter / self.frame_speed) as u32
    }

    /// `MoonlordExplosion.GetLight` (`:139-142`): the flat `(255,255,255,127)`.
    pub fn light(&self) -> [f32; 4] {
        [1.0, 1.0, 1.0, 127.0 / 255.0]
    }
}

/// The `DangerousDungeonCurse` tier ladder
/// (`DualDungeonUnbreakableWallTiers.cs:5-15`).
pub mod curse_tiers {
    pub const EARLY_GAME: i32 = 0;
    pub const EVIL_BOSS: i32 = 1;
    pub const JUNGLE_BOSS: i32 = 2;
    pub const DUNGEON: i32 = 3;
    pub const HALLOW: i32 = 4;
    pub const TEMPLE: i32 = 5;
}

/// `DangerousDungeonCurse.GetProgressPlayerNeedsToMatch`
/// (`DangerousDungeonCurse.cs:7-30`): the tier the player's own zones demand.
pub fn curse_progress_needed(
    zone_lihzahrd_temple: bool,
    zone_hallow: bool,
    zone_dungeon: bool,
    zone_jungle: bool,
    zone_evil_or_blood: bool,
) -> i32 {
    if zone_lihzahrd_temple {
        return curse_tiers::TEMPLE;
    }
    if zone_hallow {
        return curse_tiers::HALLOW;
    }
    if zone_dungeon {
        return curse_tiers::DUNGEON;
    }
    if zone_jungle {
        return curse_tiers::JUNGLE_BOSS;
    }
    if zone_evil_or_blood {
        return curse_tiers::EVIL_BOSS;
    }
    curse_tiers::EARLY_GAME
}

/// `DangerousDungeonCurse.GetProgressPlayerCanSafelyMatch`
/// (`DangerousDungeonCurse.cs:32-55`): the tier the world's progress unlocks.
pub fn curse_progress_safely(
    mech_any_or_queen_slime: bool,
    boss3_or_hardmode: bool,
    queen_bee: bool,
    boss2: bool,
    slime_king_or_boss1: bool,
) -> i32 {
    if mech_any_or_queen_slime {
        return curse_tiers::TEMPLE;
    }
    if boss3_or_hardmode {
        return curse_tiers::HALLOW;
    }
    if queen_bee {
        return curse_tiers::DUNGEON;
    }
    if boss2 {
        return curse_tiers::JUNGLE_BOSS;
    }
    if slime_king_or_boss1 {
        return curse_tiers::EVIL_BOSS;
    }
    curse_tiers::EARLY_GAME
}

/// `UnbreakableWallScan.ScanDistance` (`UnbreakableWallScan.cs:30`).
const UNBREAKABLE_SCAN_DISTANCE: i32 = 250;
/// `UnbreakableWallScan.Directions` (`:32-42`): the 8 rays, clockwise from +X.
const UNBREAKABLE_SCAN_DIRECTIONS: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

/// `UnbreakableWallScan.InsideUnbreakableWalls` (`:50-69`): every 45° sector
/// must see the unbreakable wall (350) with a paint id >= 16 within 250 tiles.
pub fn inside_unbreakable_walls(world: &World, tx: i32, ty: i32) -> bool {
    let mut num = 0u8;
    for (i, &(dx, dy)) in UNBREAKABLE_SCAN_DIRECTIONS.iter().enumerate() {
        if unbreakable_line_scan(world, tx, ty, dx, dy) {
            num |= 1 << i;
        }
    }
    // `:60-67`: eight rotations of the low 5 bits; any empty 5-sector window
    // fails.
    for _ in 0..UNBREAKABLE_SCAN_DIRECTIONS.len() {
        if num & 0x1f == 0 {
            return false;
        }
        num = (num << 1) | (num >> 7);
    }
    true
}

/// `UnbreakableWallScan.LineScan` (`:71-94`): walk the ray out to 250 tiles.
fn unbreakable_line_scan(world: &World, mut x: i32, mut y: i32, dx: i32, dy: i32) -> bool {
    for _ in 0..UNBREAKABLE_SCAN_DISTANCE {
        let Some(tile) = world.tile(x, y) else {
            // `WorldGen.InWorld` / null tile: the ray fails.
            return false;
        };
        if tile.wall == 350 {
            // `tile.wallColor() >= 16` — the wall paint byte.
            return world.wall_paint(x, y) >= 16;
        }
        x += dx;
        y += dy;
    }
    false
}

/// `SceneState` (`SceneState.cs:14-62`) — the M1-owned fades and intensities.
/// The filter-parameter driver (`ApplyVisuals`) is phase 3 (`tr-app`); this
/// struct only mutates its own state.
pub struct SceneState {
    /// `SceneState.airLightDecay` (`SceneState.cs:15`).
    pub air_light_decay: f32,
    /// `SceneState.solidLightDecay` (`SceneState.cs:16`).
    pub solid_light_decay: f32,
    /// `SceneState.outsideWeatherEffectIntensity` (`SceneState.cs:20`).
    pub outside_weather_effect_intensity: f32,
    /// `SceneState._outsideWeatherEffectIntensityBackingValue` (`:22`).
    pub outside_weather_effect_intensity_backing: f32,
    /// `Main.GraveyardVisualIntensity` (`Main.cs:1327`): vanilla keeps it on
    /// Main, but `SceneState.UpdateGraveyard` (`:414-418`) is its only writer,
    /// so the port owns it here.
    pub graveyard_visual_intensity: f32,
    /// `Main.shimmerAlpha` (`Main.cs:917`): vanilla keeps both on Main, but
    /// `SceneState.UpdateShimmer` (`:329-355`) is their only writer, so the
    /// port owns them here. The alpha gates the horizon-cloud suppression and
    /// the draw-side shimmer effects; the darken multiplies the surface light
    /// seeds (`TileLightScanner.cs:3222`).
    pub shimmer_alpha: f32,
    pub shimmer_darken: f32,
    /// `SceneState._shimmerBrightenDelay` (`SceneState.cs:30`).
    shimmer_brighten_delay: f32,
    /// `SceneState._deerclopsBlizzardSmoothedEffect` (`SceneState.cs:28`):
    /// `MoveTowards(NPC.IsADeerclopsNearScreen(), 0.0033333334)` while the
    /// blizzard gate holds; scales the Blizzard filter's intensity/opacity by
    /// 0.5 at full (`SceneState.cs:174-181`).
    pub deerclops_blizzard_smoothed: f32,
    /// `SceneState._blizzardSoundVolume` (`SceneState.cs:33`): the
    /// blizzard loops' cross-fade (`SceneState.cs:210-228`), ramped by
    /// `MoveTowards` at 0.01 per update — M6-AUDIO-1's emitter, driven from
    /// the `tr-app` side (`ambient_sound::blizzard_loop_volumes`).
    pub blizzard_sound_volume: f32,
    /// `SceneState._strongBlizzardSound` (`SceneState.cs:32`) — the tracked
    /// layer's slot for the outside blizzard loop (S1-E-23; the C# starts it
    /// at `SlotId.Invalid`).
    pub strong_blizzard_sound: crate::slot::SlotId,
    /// `SceneState._insideBlizzardSound` (`SceneState.cs:34`) — the
    /// inside-building loop's slot.
    pub inside_blizzard_sound: crate::slot::SlotId,
    /// `SceneState.skipTransitions` (`:35`).
    pub skip_transitions: bool,
    /// `ScreenObstruction.screenObstruction` (`ScreenObstruction.cs:11`).
    pub screen_obstruction: f32,
    /// `ScreenObstruction.lastSpeed` (`:9`, initialised to 0.1).
    pub obstruction_last_speed: f32,
    /// `ScreenDarkness.screenObstruction` (`ScreenDarkness.cs:8`).
    pub screen_darkness: f32,
    /// `ScreenDarkness.frontColor` (`:10` is `Color(0, 0, 120)`), straight
    /// r,g,b,a floats — a writer's `* 0.3f` bake is already folded in.
    pub screen_darkness_front: [f32; 4],
    /// `MoonlordDeathDrama.whitening` (`MoonlordDeathDrama.cs:151`).
    pub moonlord_whitening: f32,
    /// `MoonlordDeathDrama.requestedLight` (`:153`).
    pub moonlord_requested_light: f32,
    /// `MoonlordDeathDrama._pieces` (`:145`).
    pub moonlord_pieces: Vec<MoonlordPiece>,
    /// `MoonlordDeathDrama._explosions` (`:147`).
    pub moonlord_explosions: Vec<MoonlordExplosion>,
    /// `MoonlordDeathDrama._lightSources` (`:149`).
    pub moonlord_light_sources: Vec<[f32; 2]>,
    /// `Main.bloodMoon` — the only M1 reader is the phase-3 BloodMoon filter;
    /// set through [`SceneState::force`].
    pub blood_moon: bool,
    /// `Main.getGoodWorld` (`SceneState.cs:307`): the FTW seed flag
    /// (`SeedFlags::FOR_THE_WORTHY`), fed by the scene-scan glue each frame.
    /// Gates the `UpdateLightDecay` 0.6/0.88/0.94 arms.
    pub for_the_worthy: bool,
    /// The `TR_SANDSTORM` pin, mirrored by `Sandstorm::force_severity` at the
    /// `tr-app` glue so the driver can also skip the storm update entirely.
    pub forced_severity: Option<f32>,
    /// The `TR_GRAVEYARD` pin: when set, `update` holds the intensity instead
    /// of fading it toward the tile-derived target.
    pub forced_graveyard: Option<f32>,
    /// `CommonConditions.Boss.HighestTierBossOrEvent` — the tier ladder
    /// `SceneState.UpdateRGBPeriheralProbe` (`SceneState.cs:420-517`) computes
    /// every tick from the scanned NPCs, `Main.invasionType` and
    /// `DD2Event.Ongoing` (the RGB/Chroma boss condition consumer is not
    /// ported yet; this is the computed value it will read).
    pub highest_tier_boss_or_event: i32,
}

impl SceneState {
    /// `SceneState.Reset` (`SceneState.cs:49-59`).
    pub fn new() -> Self {
        let mut state = Self {
            highest_tier_boss_or_event: 0,
            air_light_decay: 1.0,
            solid_light_decay: 1.0,
            outside_weather_effect_intensity: 1.0,
            outside_weather_effect_intensity_backing: 1.0,
            graveyard_visual_intensity: 0.0,
            shimmer_alpha: 0.0,
            shimmer_darken: 0.0,
            shimmer_brighten_delay: 0.0,
            deerclops_blizzard_smoothed: 0.0,
            blizzard_sound_volume: 0.0,
            strong_blizzard_sound: crate::slot::SlotId::INVALID,
            inside_blizzard_sound: crate::slot::SlotId::INVALID,
            skip_transitions: true,
            screen_obstruction: 0.0,
            obstruction_last_speed: 0.1,
            screen_darkness: 0.0,
            screen_darkness_front: [0.0, 0.0, 120.0 / 255.0, 1.0],
            moonlord_whitening: 0.0,
            moonlord_requested_light: 0.0,
            moonlord_pieces: Vec::new(),
            moonlord_explosions: Vec::new(),
            moonlord_light_sources: Vec::new(),
            blood_moon: false,
            for_the_worthy: false,
            forced_severity: None,
            forced_graveyard: None,
        };
        state.reset();
        state
    }

    /// `SceneState.Reset` (`SceneState.cs:49-59`); the graveyard intensity is
    /// zeroed with the world (`Main.cs:19860`). The TR_ pins clear too — the
    /// per-frame env glue (`scene_scan::apply_scene_forces_from_env`) re-applies
    /// them on the next tick.
    pub fn reset(&mut self) {
        self.air_light_decay = 1.0;
        self.solid_light_decay = 1.0;
        self.outside_weather_effect_intensity = 1.0;
        self.outside_weather_effect_intensity_backing = 1.0;
        self.graveyard_visual_intensity = 0.0;
        self.deerclops_blizzard_smoothed = 0.0;
        self.blizzard_sound_volume = 0.0;
        // `SceneState.cs:57`: `_shimmerBrightenDelay = 0f`.
        self.shimmer_brighten_delay = 0.0;
        // The world-init clears (`Main.cs:66771-66772`) — not part of
        // `SceneState.Reset`, but the port's reset is the world-reload seam,
        // so the previous world's shimmer overlay must not bleed through.
        self.shimmer_alpha = 0.0;
        self.shimmer_darken = 0.0;
        self.skip_transitions = true;
        self.blood_moon = false;
        self.for_the_worthy = false;
        self.forced_severity = None;
        self.forced_graveyard = None;
    }

    /// `SceneState.Update` (`SceneState.cs:61-66`), tr-core subset: the
    /// RGB peripheral probe, the graveyard intensity fade, the light decays
    /// and the outside-weather intensity backing; then `skip_transitions =
    /// false` (`:65`). (The vanilla body also drives the filter params and the
    /// map capture — the filter driver is phase 3, the map capture already
    /// lives in `tr-core/map`.)
    pub fn update(&mut self, metrics: &SceneMetrics) {
        let skip = self.skip_transitions;
        // `SceneState.cs:95` → `UpdateRGBPeriheralProbe` (`:420-517`).
        self.update_rgb_periheral_probe(metrics);
        // `SceneState.cs:97` → `UpdateShimmer` (`:329-355`).
        self.update_shimmer(metrics);
        // `SceneState.cs:96` → `UpdateGraveyard` (`:414-418`): fade toward the
        // count-derived 0..1 target (0.02/tick in, 0.1/tick out).
        let target = get_lerp_value(
            thresholds::GRAVEYARD_TILE_MIN as f32,
            thresholds::GRAVEYARD_TILE_MAX as f32,
            metrics.graveyard_tile_count as f32,
            true,
        );
        match self.forced_graveyard {
            // `TR_GRAVEYARD` pin: hold the forced value, skip the fade.
            Some(v) => self.graveyard_visual_intensity = v,
            None => move_towards_impl(
                skip,
                &mut self.graveyard_visual_intensity,
                target,
                0.02,
                0.1,
            ),
        }
        // `SceneState.cs:98` → `UpdateLightDecay` (`:301-327`): the targets are
        // `1 - shimmerAlpha * {0, 0.3}` with the `getGoodWorld` NPC terms —
        // shimmer arm is `1 - Main.shimmerAlpha * 0.3` (`:306`); the port has
        // and the `getGoodWorld` FTW arms `0.6/0.88/0.94` on both.
        // `Main.getGoodWorld` is `SeedFlags::FOR_THE_WORTHY`, fed per frame
        // by the scene-scan glue.
        let shimmer = self.shimmer_alpha;
        let mut air_target = 1.0;
        let mut solid_target = 1.0 - shimmer * 0.3;
        if self.for_the_worthy {
            if metrics.within_range_of_npc(245, 2000.0) {
                air_target *= 0.6;
                solid_target *= 0.6;
            } else if metrics.zone_lihzhard_temple {
                air_target *= 0.88;
                solid_target *= 0.88;
            } else if metrics.zone_dungeon {
                air_target *= 0.94;
                solid_target *= 0.94;
            }
        }
        move_towards_impl(skip, &mut self.air_light_decay, air_target, 0.005, 0.005);
        move_towards_impl(
            skip,
            &mut self.solid_light_decay,
            solid_target,
            0.005,
            0.005,
        );
        // `SceneState.cs:175-176`: the backing value chases -0.1 behind a
        // backwall, 1.1 in the open; the intensity clamps it to 0..1.
        move_towards_impl(
            skip,
            &mut self.outside_weather_effect_intensity_backing,
            if metrics.behind_backwall { -0.1 } else { 1.1 },
            0.005,
            0.005,
        );
        self.outside_weather_effect_intensity = self
            .outside_weather_effect_intensity_backing
            .clamp(0.0, 1.0);
        // `SceneState.cs:212-224`: the Deerclops-near blizzard fade, inside the
        // `ZoneRain && ZoneSnow` (blizzard) gate.
        if metrics.zone_rain && metrics.zone_snow {
            move_towards_impl(
                skip,
                &mut self.deerclops_blizzard_smoothed,
                if metrics.deerclops_near { 1.0 } else { 0.0 },
                0.0033333334,
                0.0033333334,
            );
        }
        // `SceneState.cs:99-101`: the three screen-effect state machines, in
        // exactly this order (obstruction → darkness → moon lord drama).
        self.update_screen_obstruction(metrics);
        self.update_screen_darkness(metrics);
        self.update_moonlord_death_drama(metrics);
        // `SceneState.cs:65`:
        self.skip_transitions = false;
    }

    /// `SceneState.UpdateRGBPeriheralProbe` (`SceneState.cs:420-517`): the
    /// ordered boss/event tier ladder — the last matching row wins — stored
    /// in `CommonConditions.Boss.HighestTierBossOrEvent` (`:516`). The RGB
    /// peripheral consumer is unported; the value is computed each tick in
    /// the C# call position (before the graveyard/shimmer updates).
    fn update_rgb_periheral_probe(&mut self, metrics: &SceneMetrics) {
        let mut highest_tier_boss_or_event = 0;
        let zone_overworld_height = metrics.zone_overworld_height;
        if metrics.any_npcs(4) {
            highest_tier_boss_or_event = 4;
        }
        if metrics.any_npcs(50) {
            highest_tier_boss_or_event = 50;
        }
        if zone_overworld_height && metrics.invasion_type == 1 {
            highest_tier_boss_or_event = -1;
        }
        if metrics.any_npcs(13) {
            highest_tier_boss_or_event = 13;
        }
        if metrics.any_npcs(266) {
            highest_tier_boss_or_event = 266;
        }
        if metrics.any_npcs(222) {
            highest_tier_boss_or_event = 222;
        }
        if metrics.any_npcs(35) {
            highest_tier_boss_or_event = 35;
        }
        if metrics.any_npcs(113) {
            highest_tier_boss_or_event = 113;
        }
        if zone_overworld_height && metrics.invasion_type == 2 {
            highest_tier_boss_or_event = -2;
        }
        if metrics.any_npcs(657) {
            highest_tier_boss_or_event = 657;
        }
        if metrics.any_npcs(126) || metrics.any_npcs(125) {
            highest_tier_boss_or_event = 126;
        }
        if metrics.any_npcs(134) {
            highest_tier_boss_or_event = 134;
        }
        if metrics.any_npcs(127) {
            highest_tier_boss_or_event = 127;
        }
        if zone_overworld_height && metrics.invasion_type == 3 {
            highest_tier_boss_or_event = -3;
        }
        if metrics.any_npcs(262) {
            highest_tier_boss_or_event = 262;
        }
        if metrics.any_npcs(245) {
            highest_tier_boss_or_event = 245;
        }
        if metrics.any_npcs(636) {
            highest_tier_boss_or_event = 636;
        }
        if metrics.any_npcs(668) && metrics.deerclops_hostile {
            highest_tier_boss_or_event = 668;
        }
        if metrics.dd2_event_ongoing {
            highest_tier_boss_or_event = -6;
        }
        if zone_overworld_height && metrics.invasion_type == 4 {
            highest_tier_boss_or_event = -4;
        }
        if metrics.any_npcs(439) {
            highest_tier_boss_or_event = 439;
        }
        if metrics.any_npcs(370) {
            highest_tier_boss_or_event = 370;
        }
        if metrics.any_npcs(398) {
            highest_tier_boss_or_event = 398;
        }
        self.highest_tier_boss_or_event = highest_tier_boss_or_event;
    }

    /// `ScreenObstruction.Update` (`ScreenObstruction.cs:13-46`): the
    /// dual-dungeon wall box and the Obstructed buff drive `screenObstruction`.
    /// `DebugOptions.devLightTilesCheat` is a dev toggle with no port, so the
    /// 0.9 cap always applies.
    fn update_screen_obstruction(&mut self, metrics: &SceneMetrics) {
        let mut num = 0.0f32;
        let mut amount = 0.1f32;
        if metrics.inside_unbreakable_walls {
            // `:19-20` — the tier gap the world lets the player survive.
            let num2 = metrics.curse_progress_needed - metrics.curse_progress_safely;
            if num2 > 0 {
                // `:23-28` — the 0.25 cap is `devLightTilesCheat` only.
                num = (0.4 * num2 as f32).clamp(0.0, 0.9);
                amount = 0.01;
                self.obstruction_last_speed = amount;
            }
        }
        if metrics.headcovered {
            // `:32-35` — the Obstructed buff (163) is the only writer.
            num = 0.95;
            amount = 0.3;
            self.obstruction_last_speed = amount;
        }
        // `:37-44` — hold the speed the last non-zero frame used while fading
        // out; otherwise remember this frame's.
        if num == 0.0 && self.screen_obstruction != 0.0 {
            amount = self.obstruction_last_speed;
        } else {
            self.obstruction_last_speed = amount;
        }
        let skip = self.skip_transitions;
        move_towards_impl(skip, &mut self.screen_obstruction, num, amount, amount);
    }

    /// `ScreenDarkness.Update` (`ScreenDarkness.cs:12-34`): Duke Fishron's
    /// phase 3 and the Wall of Flesh's abandonment ramp darken the screen.
    ///
    /// The C# walks `Main.npc[]` directly; `tr-core` has no NPC list, so the
    /// scan driver hands the two relevant kinds over through
    /// [`SceneMetrics::screen_darkness_npcs`]. The loop keeps the C# semantics
    /// (last match wins).
    fn update_screen_darkness(&mut self, metrics: &SceneMetrics) {
        let mut target = 0.0f32;
        let mut amount = 1.0 / 60.0;
        for npc in &metrics.screen_darkness_npcs {
            let dx = npc.center[0] - metrics.center[0];
            let dy = npc.center[1] - metrics.center[1];
            let dist_sq = dx * dx + dy * dy;
            // `:19` — `type == 370` (Duke Fishron) in phase 3 or 9-with-timer.
            if npc.npc_type == 370
                && dist_sq < 3000.0 * 3000.0
                && (npc.ai0 >= 10.0 || (npc.ai0 == 9.0 && npc.ai2 > 120.0))
            {
                target = 0.95;
                // `new Color(0, 0, 120) * 0.3f` — the byte product, truncated
                // like XNA's `(int)` cast: rgb 120 * 0.3f → 36, alpha 255 → 76.
                self.screen_darkness_front = [0.0, 0.0, 36.0 / 255.0, 76.0 / 255.0];
                amount = 0.03;
            }
            // `:25` — `type == 113` (Wall of Flesh): the distance ramp times
            // the abandonment `localAI[1]`.
            if npc.npc_type == 113 && dist_sq < 3000.0 * 3000.0 {
                let dist = dist_sq.sqrt();
                // `Utils.Remap(dist, 2000f, 3000f, 1f, 0f)`, clamped: 1 at
                // 2000 px, 0 at 3000.
                let num = lerp(1.0, 0.0, get_lerp_value(2000.0, 3000.0, dist, true));
                target = npc.local_ai1 * num;
                amount = 1.0;
                self.screen_darkness_front = [0.0, 0.0, 0.0, 1.0];
            }
        }
        let skip = self.skip_transitions;
        move_towards_impl(skip, &mut self.screen_darkness, target, amount, amount);
    }

    /// `MoonlordDeathDrama.Update` (`MoonlordDeathDrama.cs:158-196`): tick the
    /// pieces and blasts, then fade `whitening` toward the light the Moon Lord's
    /// death requested this frame.
    fn update_moonlord_death_drama(&mut self, metrics: &SceneMetrics) {
        let (tiles_x, tiles_y) = metrics.world_tiles;
        let mut i = 0;
        while i < self.moonlord_pieces.len() {
            let piece = &mut self.moonlord_pieces[i];
            piece.update();
            if piece.dead(tiles_x, tiles_y) {
                self.moonlord_pieces.remove(i);
            } else {
                i += 1;
            }
        }
        let mut j = 0;
        while j < self.moonlord_explosions.len() {
            let blast = &mut self.moonlord_explosions[j];
            blast.update();
            if blast.dead(tiles_x, tiles_y) {
                self.moonlord_explosions.remove(j);
            } else {
                j += 1;
            }
        }
        // `:180-193` — any light source within 2000 px keeps the request alive.
        let mut in_range = false;
        for spot in &self.moonlord_light_sources {
            let dx = metrics.center[0] - spot[0];
            let dy = metrics.center[1] - spot[1];
            if dx * dx + dy * dy < 2000.0 * 2000.0 {
                in_range = true;
                break;
            }
        }
        self.moonlord_light_sources.clear();
        if !in_range {
            self.moonlord_requested_light = 0.0;
        }
        let skip = self.skip_transitions;
        let target = self.moonlord_requested_light;
        move_towards_impl(skip, &mut self.moonlord_whitening, target, 0.02, 0.02);
        self.moonlord_requested_light = 0.0;
    }

    /// `MoonlordDeathDrama.ThrowPieces` (`MoonlordDeathDrama.cs:231-242`): the
    /// four flung body parts, seeded by `DramaSeed` from its own stream.
    /// W4-d70 DOC-SWEEP: the Moon Lord core's death (`NPC.cs:82681`'s
    /// `HitEffect(0, 1337)` arm) calls it through the sim's death pass.
    pub fn throw_pieces(&mut self, core_center: [f32; 2], drama_seed: i32) {
        let mut r = crate::UnifiedRandom::new(drama_seed);
        // `Vector2.UnitY.RotatedBy(a)` = `(-sin a, cos a)`.
        let mut next_vector = |r: &mut crate::UnifiedRandom| {
            let a = r.next_float() * (std::f32::consts::PI / 2.0) - std::f32::consts::PI / 4.0
                + std::f32::consts::PI;
            [-a.sin(), a.cos()]
        };
        // `:235-241`: origin, spawn offset from the core, velocity scale.
        const PARTS: [(&str, [f32; 2], [f32; 2], f32); 4] = [
            ("Misc/MoonExplosion/Spine", [64.0, 150.0], [0.0, 50.0], 6.0),
            ("Misc/MoonExplosion/Shoulder", [40.0, 120.0], [50.0, -120.0], 10.0),
            ("Misc/MoonExplosion/Torso", [192.0, 252.0], [0.0, 0.0], 8.0),
            ("Misc/MoonExplosion/Head", [138.0, 185.0], [0.0, -200.0], 12.0),
        ];
        for (sheet, origin, offset, speed) in PARTS {
            let v = next_vector(&mut r);
            let angular = r.next_float() * 0.1 - 0.05;
            self.moonlord_pieces.push(MoonlordPiece {
                sheet,
                position: [core_center[0] + offset[0], core_center[1] + offset[1]],
                velocity: [v[0] * speed, v[1] * speed],
                origin,
                rotation: 0.0,
                rotation_velocity: angular,
            });
        }
    }

    /// `MoonlordDeathDrama.AddExplosion` (`MoonlordDeathDrama.cs:244-247`): one
    /// 7-frame blast at `spot`, the frame speed from the shared `Main.rand`
    /// stream. W4-d70 DOC-SWEEP: the crash drama's dust-storm spots
    /// (`NPC.cs:41364`) call it through the sim's request drain.
    pub fn add_explosion(&mut self, spot: [f32; 2], rand: &mut crate::UnifiedRandom) {
        let frame_speed = rand.next_range(2, 4);
        self.add_explosion_with_speed(spot, frame_speed);
    }

    /// Audit 4 c25906 — `AddExplosion`'s entry with the frame-speed draw
    /// already consumed inline at the C# position (`NPC.cs:41831`, ahead of
    /// the inner dust loop): the crash drama queues `(x, y, frame_speed)`.
    pub fn add_explosion_with_speed(&mut self, spot: [f32; 2], frame_speed: i32) {
        self.moonlord_explosions.push(MoonlordExplosion {
            position: spot,
            frame_counter: 0,
            frame_speed,
        });
    }

    /// `MoonlordDeathDrama.RequestLight` (`MoonlordDeathDrama.cs:249-260`): register a light spot and
    /// raise this frame's whitening request (clamped to 1). W4-d70 DOC-SWEEP:
    /// the core's phase ramps + the DD2 crystal's win/loss scenes call it
    /// through the sim's request drain.
    pub fn request_light(&mut self, light: f32, spot: [f32; 2]) {
        self.moonlord_light_sources.push(spot);
        // `:252-255`: `if (light > 1f) light = 1f;` — a NaN `light` stays NaN
        // (the comparison is false) and then fails `requestedLight < light`,
        // leaving the request unchanged (`f32::min` would turn NaN into 1.0).
        let light = if light > 1.0 { 1.0 } else { light };
        if self.moonlord_requested_light < light {
            self.moonlord_requested_light = light;
        }
    }

    /// `SceneState.MoveTowards(ref value, target, amount)` (`SceneState.cs:519-522`).
    pub fn move_towards(&self, value: &mut f32, target: f32, amount: f32) {
        move_towards_impl(self.skip_transitions, value, target, amount, amount);
    }

    /// `SceneState.UpdateShimmer` (`SceneState.cs:329-355`): the two ramps.
    /// The four-term trigger at `:331` — the placed monolith's on frame
    /// (state 1), `ZoneShimmer`, the perspective player's `shimmerMonolithShader`
    /// (the worn Shimmer Monolith 5347, `Player.ApplyShader` `Player.cs:14357-14359`)
    /// and the depth-window shimmering — with state 2 (the off frame,
    /// `:332-335`) suppressing them all.
    fn update_shimmer(&mut self, metrics: &SceneMetrics) {
        // `SceneState.cs:331`: the four-term flag.
        let mut flag = metrics.shimmer_monolith_state == 1
            || metrics.zone_shimmer
            || metrics.shimmer_monolith_shader
            || (metrics.player_shimmering && metrics.underground_for_shimmering);
        // `:332-335`: the off frame suppresses every trigger.
        if metrics.shimmer_monolith_state == 2 {
            flag = false;
        }
        if flag {
            move_towards_impl(
                self.skip_transitions,
                &mut self.shimmer_alpha,
                1.0,
                0.025,
                0.025,
            );
            if self.shimmer_alpha >= 0.5 {
                move_towards_impl(
                    self.skip_transitions,
                    &mut self.shimmer_darken,
                    1.0,
                    0.025,
                    0.025,
                );
                self.shimmer_brighten_delay = 4.0;
            }
            return;
        }
        move_towards_impl(
            self.skip_transitions,
            &mut self.shimmer_darken,
            0.0,
            0.05,
            0.05,
        );
        if self.shimmer_darken == 0.0 {
            move_towards_impl(
                self.skip_transitions,
                &mut self.shimmer_brighten_delay,
                0.0,
                1.0,
                1.0,
            );
        }
        if self.shimmer_brighten_delay == 0.0 {
            move_towards_impl(
                self.skip_transitions,
                &mut self.shimmer_alpha,
                0.0,
                0.05,
                0.05,
            );
        }
    }

    /// `SceneState.MoveTowards(ref value, target, inc, dec)` (`SceneState.cs:524-538`).
    pub fn move_towards_inc_dec(&self, value: &mut f32, target: f32, inc: f32, dec: f32) {
        move_towards_impl(self.skip_transitions, value, target, inc, dec);
    }

    /// The TR_ determinism forces: `SANDSTORM` records the severity pin
    /// (`Sandstorm::force_severity` applies it at the glue), `GRAVEYARD` pins
    /// the visual intensity, `BLOODMOON` sets `blood_moon`. Returns whether
    /// `name` was recognized.
    pub fn force(&mut self, name: &str, value: f32) -> bool {
        match name {
            "SANDSTORM" => self.forced_severity = Some(value.clamp(0.0, 1.0)),
            "GRAVEYARD" => self.forced_graveyard = Some(value.clamp(0.0, 1.0)),
            "BLOODMOON" => self.blood_moon = value != 0.0,
            _ => return false,
        }
        true
    }
}

/// The shared body of both `SceneState.MoveTowards` overloads
/// (`SceneState.cs:519-538`).
fn move_towards_impl(skip_transitions: bool, value: &mut f32, target: f32, inc: f32, dec: f32) {
    if skip_transitions {
        *value = target;
    } else if *value < target {
        *value = (*value + inc).min(target);
    } else if *value > target {
        *value = (*value - dec).max(target);
    }
}

/// Parses one `TR_<NAME>` / `TR_<NAME>=<value>` environment entry into the
/// `(name, value)` pair `SceneState::force` eats. A bare name means 1.0;
/// numeric values are clamped to 0..1; anything unparsable is `None`.
pub fn parse_env_force(raw: &str) -> Option<(&str, f32)> {
    let rest = raw.strip_prefix("TR_")?;
    let (name, value) = match rest.split_once('=') {
        Some((name, value)) => (name, value),
        None => (rest, ""),
    };
    if name.is_empty() {
        return None;
    }
    let v = if value.is_empty() {
        1.0
    } else {
        value.trim().parse::<f32>().ok()?
    };
    if v.is_nan() {
        return None;
    }
    Some((name, v.clamp(0.0, 1.0)))
}

/// `Utils.GetLerpValue` (`Utils.cs:315-343`): the clamped inverse lerp the
/// graveyard intensity target uses. Same body as the local copy in `wind.rs`
/// (`wind.rs:361`); shared here once a second caller appeared.
pub fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
        if from < to {
            if t < from {
                return 0.0;
            }
            if t > to {
                return 1.0;
            }
        } else {
            if t < to {
                return 1.0;
            }
            if t > from {
                return 0.0;
            }
        }
    }
    (t - from) / (to - from)
}

/// `MathHelper.Lerp` (XNA): the linear interpolation the filter formulas use.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `Utils.Remap` (`Utils.cs:345-348`): `Lerp(toMin, toMax,
/// GetLerpValue(fromMin, fromMax, value))`, always clamped on this path.
fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    lerp(
        to_min,
        to_max,
        get_lerp_value(from_min, from_max, value, true),
    )
}

/// `Utils.SmoothStep` (`Utils.cs:126-129`): a clamped inverse lerp despite the
/// name (no cubic easing).
fn smooth_step(min: f32, max: f32, x: f32) -> f32 {
    ((x - min) / (max - min)).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------
// Screen filters (M1.4-BG-18 phase 3): the M1 subset of the vanilla filter
// registry. Sources: `Graphics/Effects/{Filter,FilterManager,GameEffect,
// EffectPriority}.cs`, `Initializers/ScreenEffectInitializer.cs:14-48`,
// `GameContent/Shaders/{Sandstorm,Blizzard}ShaderData.cs`, `SceneState.cs`.
// The uniform assembly stays in tr-app (`FilterParams` is a render type);
// this module owns the state machines and the parameter formulas
// `ApplyVisuals` feeds them.

/// `EffectPriority` (`Graphics/Effects/EffectPriority.cs`): the ordering key
/// of the active-filter list; the highest-priority entry draws last.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum EffectPriority {
    VeryLow,
    Low,
    Medium,
    High,
    VeryHigh,
}

/// The M1 filter set — every `Filters.Scene`/`Overlays.Scene` entry the
/// driver drives. The tower/monolith/MoonLord ids (`Tower`/`MiniTower`/
/// `MoonLord`) are inert board slots with no activation reader yet; Sepia/
/// CRT/test passes are M4/test content, Aurora is a `SkyManager` visual
/// (`ScreenEffectInitializer.cs:65`).
/// HeatDistortion/WaterDistortion (phase 4) are board slots too but never
/// compete for the tint winner: vanilla stacks every visible filter
/// (`FilterManager.EndCapture`, `:154-180`) and the distortions chain on top.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterId {
    /// `Filters.Scene["Graveyard"]` (`ScreenEffectInitializer.cs:25`).
    Graveyard,
    /// `Filters.Scene["BloodMoon"]` — `BloodMoonScreenShaderData` (`:27`).
    BloodMoon,
    /// `Filters.Scene["Noir"]` (`:29`); monolith-gated (`metrics.noir_monolith`,
/// tile 725 with `frame_y >= 54`; `SceneState.cs:126`).
    Noir,
    /// `Filters.Scene["Sepia"]` (`:28`, `SepiaScreenShaderData`),
    /// `EffectPriority.Medium`; `SceneState.cs:125`.
    Sepia,
    /// `Filters.Scene["CRT"]` (`:47`), `EffectPriority.VeryHigh`;
    /// `SceneState.cs:127`.
    Crt,
    /// `Filters.Scene["Test2"]` (`:46`), `EffectPriority.VeryHigh`;
    /// `SceneState.cs:128`.
    Test2,
    /// `Filters.Scene["Sandstorm"]` — the foreground Filter (`:30-31`).
    Sandstorm,
    /// `Overlays.Scene["Sandstorm"]` — the background overlay twin (`:32-33`).
    SandstormOverlay,
    /// `Filters.Scene["Blizzard"]` — the foreground Filter (`:34-36`).
    Blizzard,
    /// `Overlays.Scene["Blizzard"]` — the background overlay twin (`:37-39`).
    BlizzardOverlay,
    /// `Filters.Scene["HeatDistortion"]` (`:41`), `EffectPriority.Low`.
    HeatDistortion,
    /// `Filters.Scene["WaterDistortion"]` (`:42`), `EffectPriority.VeryHigh`.
    WaterDistortion,
    /// `Filters.Scene["MoonLordShake"]` (`ScreenEffectInitializer.cs:23`) —
    /// the MoonLordScreenShaderData shake, `EffectPriority.VeryHigh`. The
    /// activation rides the ritual countdown (`Main.cs:64976-64984`, S1-G-6).
    MoonLordShake,
    /// The four tower filters — `Filters.Scene["Nebula"]`/`["Solar"]`/
    /// `["Stardust"]`/`["Vortex"]`, `ScreenShaderData("FilterTower")`,
    /// `EffectPriority.High` (`ScreenEffectInitializer.cs`). ONE inert board
    /// slot; the tower colour rides the pass parameters, not the id.
    Tower,
    /// The four monolith mini-towers — `Filters.Scene["MonolithNebula"]`/
    /// `["MonolithSolar"]`/`["MonolithStardust"]`/`["MonolithVortex"]`,
    /// `ScreenShaderData("FilterMiniTower")`, `EffectPriority.Medium`.
    /// Inert until the monolith path reads it.
    MiniTower,
    /// `Filters.Scene["MoonLord"]` — `MoonLordScreenShaderData`,
    /// `"FilterMoonLord"`, `EffectPriority.VeryHigh`; also covers the
    /// `MonolithMoonLord` row (`EffectPriority.Medium`, `aimAtPlayer`).
    MoonLord,
    /// `Filters.Scene["CrystalDestructionColor"]` (`ScreenEffectInitializer.cs:42`),
    /// `EffectPriority.VeryHigh`; the 672 DD2ElderWins marker drives it
    /// (`Projectile.cs:36955-36968`).
    CrystalDestructionColor,
    /// `Filters.Scene["CrystalDestructionVortex"]` (`:43`), `EffectPriority.VeryHigh`.
    CrystalDestructionVortex,
    /// `Filters.Scene["CrystalWin"]` (`:44`), `EffectPriority.VeryHigh`; the
    /// winning Eternia crystal (548, `ai[1] == 2`) drives it (`Main.cs:24501-24515`).
    CrystalWin,
}

impl FilterId {
    /// The board set, in `ScreenEffectInitializer.Load` order (the inert
    /// tower/monolith/MoonLord ids and the DD2 crystal filters appended last).
    pub const ALL: [FilterId; 19] = [
        FilterId::Graveyard,
        FilterId::BloodMoon,
        FilterId::Noir,
        FilterId::Sepia,
        FilterId::Crt,
        FilterId::Test2,
        FilterId::Sandstorm,
        FilterId::SandstormOverlay,
        FilterId::Blizzard,
        FilterId::BlizzardOverlay,
        FilterId::HeatDistortion,
        FilterId::WaterDistortion,
        FilterId::MoonLordShake,
        FilterId::Tower,
        FilterId::MiniTower,
        FilterId::MoonLord,
        FilterId::CrystalDestructionColor,
        FilterId::CrystalDestructionVortex,
        FilterId::CrystalWin,
    ];
    /// The UV-distortion filters (phase 4): they run as extra chained passes
    /// around the tint winner, in `priority` order (Low heat first, VeryHigh
    /// water then VeryHigh MoonLordShake last — the equal-priority
    /// activations sit after their earlier siblings,
    /// `FilterManager.OnActivate` `:70-76`) — the vanilla stack order.
    pub const DISTORTIONS: [FilterId; 3] = [
        FilterId::HeatDistortion,
        FilterId::WaterDistortion,
        FilterId::MoonLordShake,
    ];
    /// The post-pass competitors — the `Filters.Scene` entries only. The
    /// overlays render inside the scene (vanilla `RenderLayers.Landscape`),
    /// never in `FilterManager.EndCapture`.
    pub const FILTERS: [FilterId; 11] = [
        FilterId::Graveyard,
        FilterId::BloodMoon,
        FilterId::Noir,
        FilterId::Sepia,
        FilterId::Crt,
        FilterId::Test2,
        FilterId::Sandstorm,
        FilterId::Blizzard,
        FilterId::CrystalDestructionColor,
        FilterId::CrystalDestructionVortex,
        FilterId::CrystalWin,
    ];

    /// The `Filters.Scene`/`Overlays.Scene` key (`post.rs::PASS_TABLE`).
    pub fn name(self) -> &'static str {
        match self {
            FilterId::Graveyard => "Graveyard",
            FilterId::BloodMoon => "BloodMoon",
            FilterId::Noir => "Noir",
            FilterId::Sepia => "Sepia",
            FilterId::Crt => "CRT",
            FilterId::Test2 => "Test2",
            FilterId::Sandstorm => "Sandstorm",
            FilterId::SandstormOverlay => "SandstormOverlay",
            FilterId::Blizzard => "Blizzard",
            FilterId::BlizzardOverlay => "BlizzardOverlay",
            FilterId::HeatDistortion => "HeatDistortion",
            FilterId::WaterDistortion => "WaterDistortion",
            FilterId::MoonLordShake => "MoonLordShake",
            FilterId::Tower => "Tower",
            FilterId::MiniTower => "MiniTower",
            FilterId::MoonLord => "MoonLord",
            FilterId::CrystalDestructionColor => "CrystalDestructionColor",
            FilterId::CrystalDestructionVortex => "CrystalDestructionVortex",
            FilterId::CrystalWin => "CrystalWin",
        }
    }

    /// The `EffectPriority` of the initializer row
    /// (`ScreenEffectInitializer.cs:25-39`).
    pub fn priority(self) -> EffectPriority {
        match self {
            FilterId::Graveyard | FilterId::BloodMoon | FilterId::Noir | FilterId::Sepia => {
                EffectPriority::Medium
            }
            FilterId::Sandstorm
            | FilterId::SandstormOverlay
            | FilterId::Blizzard
            | FilterId::BlizzardOverlay => EffectPriority::High,
            // `ScreenEffectInitializer.cs:40-41`.
            FilterId::HeatDistortion => EffectPriority::Low,
            FilterId::WaterDistortion | FilterId::Crt | FilterId::Test2 => {
                EffectPriority::VeryHigh
            }
            // `:23` — the MoonLordScreenShaderData shake row.
            FilterId::MoonLordShake => EffectPriority::VeryHigh,
            // The tower rows (`FilterTower`, High) and the monolith
            // mini-towers (`FilterMiniTower`, Medium).
            FilterId::Tower => EffectPriority::High,
            FilterId::MiniTower => EffectPriority::Medium,
            // `FilterMoonLord`: the `MoonLord` row is VeryHigh, the
            // `MonolithMoonLord` row Medium.
            FilterId::MoonLord => EffectPriority::VeryHigh,
            // `ScreenEffectInitializer.cs:42-44`: all three crystal rows VeryHigh.
            FilterId::CrystalDestructionColor
            | FilterId::CrystalDestructionVortex
            | FilterId::CrystalWin => EffectPriority::VeryHigh,
        }
    }

    /// Whether this id is an `Overlays.Scene` twin (not a post-pass candidate).
    pub fn is_overlay(self) -> bool {
        matches!(self, FilterId::SandstormOverlay | FilterId::BlizzardOverlay)
    }

    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|&x| x == self)
            .expect("FilterId in ALL")
    }
}

/// `OverlayMode` (`Graphics/Effects/OverlayMode.cs`): the `SimpleOverlay`
/// state machine `OverlayManager` drives for the `Overlays.Scene` twins
/// (`OverlayManager.cs:24-88`, `SimpleOverlay.cs:48-57`). Unused (`Inactive`)
/// by `Filters.Scene` slots, whose `active` flag models `Filter.Active`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum OverlayMode {
    #[default]
    Inactive,
    FadeIn,
    Active,
    FadeOut,
}

/// One `GameEffect`'s live state (`Graphics/Effects/GameEffect.cs`: the
/// `Opacity` field; `Filter.cs:8`: the `Active` flag).
#[derive(Clone, Copy, Debug)]
pub struct FilterSlot {
    active: bool,
    opacity: f32,
    /// `ScreenShaderData._globalOpacity` (`Filter.Update`, `Filter.cs:20-24`):
    /// latched from `Opacity` BEFORE the 1/s fade step (`FilterManager.cs:105`
    /// ahead of `:111-116`) and on `Filter.Activate` (`Filter.cs:37-42`) — the
    /// rendered/`IsVisible` fade, one frame behind the live `Opacity`.
    global_opacity: f32,
    /// `Filter.IsHidden` (`Filter.cs:12`): `HeatDistortion` sets it while its
    /// intensity is 0 (`SceneState.cs:206`); a hidden filter is not visible.
    hidden: bool,
    /// `Overlay.Mode` (`Overlay.cs:8`): only meaningful for the
    /// `Overlays.Scene` twins (`FilterId::is_overlay`).
    mode: OverlayMode,
}

impl Default for FilterSlot {
    fn default() -> Self {
        Self {
            active: false,
            opacity: 0.0,
            global_opacity: 0.0,
            hidden: false,
            mode: OverlayMode::Inactive,
        }
    }
}

/// The `Filters.Scene`/`Overlays.Scene` M1 subset — activation edges
/// (`SceneState.ManageSpecialBiomeVisuals`, `SceneState.cs:357-412`), the
/// opacity fades (`FilterManager.Update`, `FilterManager.cs:90-127`) and the
/// winner pick (`FilterManager.EndCapture`, `:154-180`, plan constraint: one
/// filter per frame — vanilla's stacking collapses to the last entry).
#[derive(Debug)]
pub struct FilterBoard {
    slots: [FilterSlot; 19],
    /// `FilterManager._activeFilters` (`FilterManager.cs:13`): the live
    /// `Filters.Scene` list in its exact insertion order (`OnActivate`
    /// `:44-81`, removed by `Update` `:117-124`). Overlays live in
    /// `OverlayManager`, never in this list (`SceneState.cs:390-400`).
    order: Vec<FilterId>,
    /// `FilterManager.Update`'s priority/count window (`FilterManager.cs:100-108`):
    /// a node outside the last `_filterLimit` (16, `:15`) counted nodes skips
    /// `value.Update(gameTime)` (the `_globalOpacity` latch + shader update,
    /// `Filter.cs:20-24`) and the `Active & flag` fade-in, so its `Opacity`
    /// drains instead (`:109-116`). Set each frame by the driver from the
    /// full `_activeFilters` list (the board's `order` omits the per-row
    /// tower/monolith entries); all `false` = the open window (`<= 16` nodes).
    out_of_window: [bool; 19],
}

impl FilterBoard {
    /// Fresh board: nothing active, nothing fading.
    pub fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| FilterSlot::default()),
            order: Vec::new(),
            out_of_window: [false; 19],
        }
    }

    /// Marks `id` as outside `FilterManager.Update`'s last-`16` counted-node
    /// window this frame (`FilterManager.cs:100-116`); the driver recomputes
    /// the flag every frame from the unified `_activeFilters` list.
    pub fn set_out_of_window(&mut self, id: FilterId, outside: bool) {
        self.out_of_window[id.index()] = outside;
    }

    /// `SceneState.ManageSpecialBiomeVisuals` (`SceneState.cs:370-389`, the
    /// Filter/Overlay half): flip `Active` on an in-zone edge (a fresh
    /// activation runs `FilterManager.OnActivate` `:44-81`), and the
    /// `alwaysInstant || skipTransitions` tail (`:401-411`) snaps the opacity
    /// instead of fading.
    pub fn manage(&mut self, id: FilterId, in_zone: bool, skip_transitions: bool) {
        let slot = &mut self.slots[id.index()];
        if id.is_overlay() {
            // `SceneState.cs:390-400`: the `Overlays.Scene` branch compares
            // `inZone` with `Mode != OverlayMode.Inactive`, so an overlay
            // still fading out is treated as active and a returning `inZone`
            // does NOT call `Activate`. `OverlayManager.Update`
            // (`OverlayManager.cs:74-82`) finishes the FadeOut to Opacity 0 /
            // Mode = Inactive; only a later frame's `Activate`
            // (`:36-39`, `SimpleOverlay.cs:48-52`) resets Opacity to 0 and
            // starts FadeIn.
            let in_list = slot.mode != OverlayMode::Inactive;
            if in_zone != in_list {
                if in_zone {
                    if slot.mode == OverlayMode::Inactive {
                        slot.opacity = 0.0;
                    }
                    slot.mode = OverlayMode::FadeIn;
                } else {
                    slot.mode = OverlayMode::FadeOut;
                }
            }
            // The `alwaysInstant || skipTransitions` tail (`:401-411`) snaps
            // the overlay's Opacity without touching its Mode.
            if skip_transitions {
                slot.opacity = if in_zone { 1.0 } else { 0.0 };
            }
            slot.active = slot.mode != OverlayMode::Inactive;
            return;
        }
        if in_zone != slot.active {
            if in_zone {
                // `FilterManager.OnActivate` (`FilterManager.cs:44-81`):
                // a filter still in the list is removed (preserving its
                // opacity, `:46-57`) and its new opacity is only zeroed on
                // first insertion (`:58-61`); then insert after the first
                // node whose priority is >= the new filter's (`:66-80`).
                if let Some(pos) = self.order.iter().position(|&x| x == id) {
                    self.order.remove(pos);
                } else {
                    slot.opacity = 0.0;
                }
                let mut insert_at = self.order.len();
                for (i, &other) in self.order.iter().enumerate() {
                    if id.priority() <= other.priority() {
                        insert_at = i + 1;
                        break;
                    }
                }
                self.order.insert(insert_at, id);
                // `Filter.Activate` (`Filter.cs:37-42`): `UseGlobalOpacity(Opacity)`
                // BEFORE the `skipTransitions` snap below (`SceneState.cs:401-411`).
                // A fresh activation latched 0 at `:58-61`; a re-activation while
                // fading latches the preserved Opacity, then skip-free `Update`
                // pushes it on the next frame.
                slot.global_opacity = slot.opacity;
            }
            slot.active = in_zone;
        }
        if skip_transitions {
            slot.opacity = if in_zone { 1.0 } else { 0.0 };
        }
    }

    /// `FilterManager.Update` (`FilterManager.cs:90-127`): the opacity ramps
    /// toward `(Active ? 1 : 0)` at `OPACITY_RATE = 1` per second
    /// (`:111-116`); an inactive filter whose opacity reaches 0 is removed
    /// from `_activeFilters` (`:117-124`).
    pub fn update(&mut self, dt: f32) {
        for (i, id) in FilterId::ALL.into_iter().enumerate() {
            let slot = &mut self.slots[i];
            if id.is_overlay() {
                // `OverlayManager.Update` (`OverlayManager.cs:51-88`).
                match slot.mode {
                    OverlayMode::Inactive => {}
                    OverlayMode::Active => {
                        slot.opacity = (slot.opacity + dt).min(1.0);
                    }
                    OverlayMode::FadeIn => {
                        slot.opacity += dt;
                        if slot.opacity >= 1.0 {
                            slot.opacity = 1.0;
                            slot.mode = OverlayMode::Active;
                        }
                    }
                    OverlayMode::FadeOut => {
                        slot.opacity -= dt;
                        if slot.opacity <= 0.0 {
                            slot.opacity = 0.0;
                            slot.mode = OverlayMode::Inactive;
                        }
                    }
                }
                slot.active = slot.mode != OverlayMode::Inactive;
            } else if self.out_of_window[i] {
                // `FilterManager.cs:100-108`: outside the last `_filterLimit`
                // counted nodes `value.Update(gameTime)` is skipped (so
                // `_globalOpacity` keeps its last latched value and the shader
                // does not update) and `flag` stays false, so `Active & flag`
                // is false: the 1/s step drains even while `Active` (`:109-116`).
                slot.opacity = (slot.opacity - dt).max(0.0);
            } else {
                // `Filter.Update` (`Filter.cs:20-24`) latches
                // `UseGlobalOpacity(Opacity)` BEFORE `FilterManager.Update`
                // steps `Opacity` (`FilterManager.cs:111-116`); the rendered
                // value therefore trails the 1/s ramp by one frame.
                slot.global_opacity = slot.opacity;
                if slot.active {
                    slot.opacity = (slot.opacity + dt).min(1.0);
                } else {
                    slot.opacity = (slot.opacity - dt).max(0.0);
                }
            }
        }
        let slots = &self.slots;
        self.order
            .retain(|&id| slots[id.index()].active || slots[id.index()].opacity > 0.0);
    }

    /// `Filter.IsActive` (`Filter.cs:58-61`).
    pub fn is_active(&self, id: FilterId) -> bool {
        self.slots[id.index()].active
    }

    /// `Filter.Deactivate` (`Filter.cs:44-47`): drop `Active` (the opacity
    /// fades out on the next `update`). `Main.ClearVisualPostProcessEffects`
    /// (`Main.cs:52114-52252`) calls this on every active filter when the
    /// world closes back to the menu.
    pub fn deactivate(&mut self, id: FilterId) {
        let slot = &mut self.slots[id.index()];
        if id.is_overlay() {
            // `Overlay.Deactivate` (`SimpleOverlay.cs:54-57`): Mode = FadeOut
            // (the overlay drains to 0/Inactive in `OverlayManager.Update`).
            if slot.mode != OverlayMode::Inactive {
                slot.mode = OverlayMode::FadeOut;
            }
            slot.active = slot.mode != OverlayMode::Inactive;
        } else {
            slot.active = false;
        }
    }

    /// `Filter.IsHidden = hidden` (`Filter.cs:12`; `SceneState.cs:206`).
    pub fn set_hidden(&mut self, id: FilterId, hidden: bool) {
        self.slots[id.index()].hidden = hidden;
    }

    /// `Filter.IsVisible` (`Filter.cs:63-70`): `CombinedOpacity > 0 && !IsHidden`
    /// (the shader's own `UseOpacity` is folded in by the driver; the board
    /// sees the latched render opacity).
    pub fn is_visible(&self, id: FilterId) -> bool {
        let slot = &self.slots[id.index()];
        self.opacity(id) > 0.0 && !slot.hidden
    }

    /// The `Filters.Scene` render opacity this frame: the latched
    /// `UseGlobalOpacity` (`Filter.Update`, `Filter.cs:20-24`, `_globalOpacity`),
    /// which trails the 1/s fade by one frame and stays 0 on the activation
    /// frame (`Filter.Activate`, `Filter.cs:37-42`). A slot that has left
    /// `_activeFilters` contributes nothing (`EndCapture` walks the list only,
    /// `FilterManager.cs:154-180`). Overlays render their live `Opacity`
    /// (`SimpleOverlay.Draw`, `SimpleOverlay.cs:37`).
    pub fn opacity(&self, id: FilterId) -> f32 {
        let slot = &self.slots[id.index()];
        if id.is_overlay() {
            return slot.opacity;
        }
        if self.order.contains(&id) {
            slot.global_opacity
        } else {
            0.0
        }
    }

    /// `GameEffect.Opacity` — the live 1/s fade state (`FilterManager.cs:109-116`).
    pub fn state_opacity(&self, id: FilterId) -> f32 {
        self.slots[id.index()].opacity
    }

    /// Whether the filter still sits in `_activeFilters`: active, or fading
    /// out (`FilterManager.Update` removes a filter only once it is inactive
    /// with opacity 0, `:117-124`). The storm shader `Update`s run for exactly
    /// this set.
    pub fn in_list(&self, id: FilterId) -> bool {
        let slot = &self.slots[id.index()];
        slot.active || slot.opacity > 0.0
    }

    /// [`FilterBoard::winner_by`] with every shader opacity at 1 (the board's
    /// fade alone decides visibility).
    pub fn winner(&self) -> Option<FilterId> {
        self.winner_by(|id| self.opacity(id))
    }

    /// `FilterManager.EndCapture`'s pick (`FilterManager.cs:154-180`, plan
    /// constraint "one active filter"): walk `_activeFilters` in list order
    /// and keep the last *visible* entry (`Filter.IsVisible`,
    /// `Filter.cs:63-70`: `CombinedOpacity > 0 && !IsHidden`); the list order
    /// is `FilterManager.OnActivate`'s insertion order (`:44-81`), NOT a
    /// sort by (priority, activation) — a new filter inserts after the first
    /// node whose priority >= its own, so equal priorities can reverse.
    /// `combined_opacity` supplies each filter's
    /// `ScreenShaderData.CombinedOpacity` (`:84`, the board fade times the
    /// shader's own `UseOpacity` value, computed by the driver for this
    /// frame). Overlays never compete (they render in the scene, not in
    /// `EndCapture`).
    pub fn winner_by(&self, combined_opacity: impl Fn(FilterId) -> f32) -> Option<FilterId> {
        self.order
            .iter()
            .copied()
            .filter(|id| FilterId::FILTERS.contains(id))
            .filter(|&id| {
                let slot = &self.slots[id.index()];
                !slot.hidden && combined_opacity(id) > 0.0
            })
            .last()
    }
}

/// `SandstormShaderData` / `BlizzardShaderData` live state: the scrolling
/// `_texturePosition` and (blizzard only) the smoothed `windSpeed`
/// (`GameContent/Shaders/SandstormShaderData.cs:8`,
/// `BlizzardShaderData.cs:8-10`).
#[derive(Clone, Copy, Debug)]
pub struct StormShader {
    texture_pos: [f32; 2],
    direction: [f32; 2],
    wind_speed: f32,
}

impl StormShader {
    /// Field initializers: `_texturePosition = Vector2.Zero`,
    /// `windSpeed = 0.1f` (`BlizzardShaderData.cs:8-10`).
    pub const fn new() -> Self {
        Self {
            texture_pos: [0.0; 2],
            direction: [0.0, 1.0],
            wind_speed: 0.1,
        }
    }

    /// The last computed `UseDirection` vector (`SandstormShaderData.cs:21`).
    pub fn direction(&self) -> [f32; 2] {
        self.direction
    }

    /// The last computed `_texturePosition` — the storm shaders' `Apply`
    /// forces it into `uTargetPosition` (`SandstormShaderData.cs:25-29`,
    /// `BlizzardShaderData.cs:38-43`).
    pub fn texture_pos(&self) -> [f32; 2] {
        self.texture_pos
    }

    /// `SandstormShaderData.Update` (`:10-23`): direction = `(-wind, -1)`
    /// componentwise × `(20, 0.1)`, normalized, × `(2, 0.2)`; the texture
    /// position advances by direction × elapsed, wrapped mod 10
    /// (`FocusHelper.UpdateVisualEffects` is true in a focused window).
    ///
    /// This two-argument form is the focused-window call (`UpdateVisualEffects
    /// == true`), which is what the live filter driver uses today; the
    /// unfocused gate is [`Self::update_sandstorm_at`].
    pub fn update_sandstorm(&mut self, wind_speed_current: f32, dt: f32) {
        self.update_sandstorm_at(wind_speed_current, dt, true);
    }

    /// `SandstormShaderData.Update` (`:10-23`) with the `FocusHelper.UpdateVisualEffects`
    /// gate: the direction is always recomputed and `UseDirection` applied, but
    /// `_texturePosition` only advances while the window is focused; the
    /// `%= 10` wrap runs regardless.
    pub fn update_sandstorm_at(
        &mut self,
        wind_speed_current: f32,
        dt: f32,
        update_visual_effects: bool,
    ) {
        let mut vector = [-wind_speed_current * 20.0, -0.1];
        let len = (vector[0] * vector[0] + vector[1] * vector[1]).sqrt();
        if len > 0.0 {
            vector[0] /= len;
            vector[1] /= len;
        }
        vector[0] *= 2.0;
        vector[1] *= 0.2;
        self.direction = vector;
        if update_visual_effects {
            self.texture_pos[0] += vector[0] * dt;
            self.texture_pos[1] += vector[1] * dt;
        }
        self.texture_pos[0] %= 10.0;
        self.texture_pos[1] %= 10.0;
    }

    /// `BlizzardShaderData.Update` (`:12-36`): the wind clamps to ±0.1 at
    /// rest, smooths at 0.05/0.95, and the direction is `(-windSpeed, -1)` ×
    /// `(10, 2)` normalized × `(0.8, 0.6)`; the scroll wraps mod 10.
    pub fn update_blizzard(&mut self, wind_speed_current: f32, dt: f32) {
        self.update_blizzard_at(wind_speed_current, dt, true);
    }

    /// `BlizzardShaderData.Update` (`:12-36`) with the
    /// `FocusHelper.UpdateVisualEffects` gate on the texture scroll.
    pub fn update_blizzard_at(
        &mut self,
        wind_speed_current: f32,
        dt: f32,
        update_visual_effects: bool,
    ) {
        let mut num = wind_speed_current;
        if (0.0..=0.1).contains(&num) {
            num = 0.1;
        } else if (-0.1..=0.0).contains(&num) {
            num = -0.1;
        }
        self.wind_speed = num * 0.05 + self.wind_speed * 0.95;
        let mut vector = [-self.wind_speed * 10.0, -2.0];
        let len = (vector[0] * vector[0] + vector[1] * vector[1]).sqrt();
        if len > 0.0 {
            vector[0] /= len;
            vector[1] /= len;
        }
        vector[0] *= 0.8;
        vector[1] *= 0.6;
        self.direction = vector;
        if update_visual_effects {
            self.texture_pos[0] += vector[0] * dt;
            self.texture_pos[1] += vector[1] * dt;
        }
        self.texture_pos[0] %= 10.0;
        self.texture_pos[1] %= 10.0;
    }
}

// --- ApplyVisuals parameter formulas (`SceneState.cs:134-227`, M1 subset) ---

/// `SceneState.cs:134`: `progress = Lerp(0, 0.75, GraveyardVisualIntensity)`.
/// (`:138` pins `UseIntensity(1.2)` — a constant, not a formula.)
pub fn graveyard_progress(graveyard_visual_intensity: f32) -> f32 {
    lerp(0.0, 0.75, graveyard_visual_intensity)
}

/// `BloodMoonScreenShaderData.Update` (`:13-25`): the depth fade
/// `1 - Utils.SmoothStep(worldSurface + 50, rockLayer + 100, viewCenterTileY)`,
/// scaled by 0.75. The remix branch (`:16-19`) is
/// `SmoothStep((rockLayer + worldSurface) / 2, rockLayer, y)` WITHOUT the
/// inversion, and the shimmer term (`:20-23`) multiplies `1 - shimmerAlpha`.
pub fn blood_moon_opacity(
    view_center_tile_y: f32,
    world_surface: f64,
    rock_layer: f64,
    remix: bool,
    shimmer_alpha: f32,
) -> f32 {
    let mut num = if remix {
        // `Main.cs` remix worlds: `Utils.SmoothStep((rock+surface)/2, rock, y)`.
        smooth_step(
            (rock_layer as f32 + world_surface as f32) * 0.5,
            rock_layer as f32,
            view_center_tile_y,
        )
    } else {
        1.0 - smooth_step(
            world_surface as f32 + 50.0,
            rock_layer as f32 + 100.0,
            view_center_tile_y,
        )
    };
    if shimmer_alpha > 0.0 {
        num *= 1.0 - shimmer_alpha;
    }
    num * 0.75
}

/// `SceneState.cs:140-156` — the Noir intensity: a nested Lerp/Remap over
/// `Main.tileColor` brightness (`Vector3.Dot(tileColor, 1/3)`), the depth
/// below the surface (`(int)worldSurface - TileCenter.Y`, remapped over
/// ±40 tiles) and the depth into the underworld (`TileCenter.Y -
/// UnderworldLayer`; `Main.UnderworldLayer = maxTilesY - 200`, `Main.cs:3000`).
/// The tileColor leg's range is inverted (0.5 → 0.1): darker tiles read as
/// more noir. Activated off the scanned `noir_monolith` metric
/// (`filters.rs` `apply_visuals`, `SceneState.cs:126`); wired to the
/// `FilterNoir` pass.
pub fn noir_intensity(
    tile_color: [f32; 3],
    world_surface: i32,
    tile_center_y: i32,
    underworld_layer: i32,
) -> f32 {
    let brightness = (tile_color[0] + tile_color[1] + tile_color[2]) / 3.0;
    let surface_leg = remap(
        (world_surface - tile_center_y) as f32,
        -40.0,
        40.0,
        0.0,
        1.0,
    );
    let underworld_leg = remap(
        (tile_center_y - underworld_layer) as f32,
        -40.0,
        40.0,
        0.0,
        1.0,
    );
    let base = remap(brightness, 0.5, 0.1, 0.0, 0.2);
    let deep = lerp(0.1, base, surface_leg);
    lerp(deep, 0.15, underworld_leg)
}

/// `Utils.GetDayTimeAs24FloatStartingFromMidnight` (`Utils.cs:770-777`).
fn day_time_as_24(time: f64, day_time: bool) -> f32 {
    if day_time {
        4.5 + ((time / 54000.0) as f32) * 15.0
    } else {
        19.5 + ((time / 32400.0) as f32) * 9.0
    }
}

/// `Utils.GetDayTimeAsDirectionIn24HClock` (`Utils.cs:784-787`):
/// `new Vector2(0, -1).RotatedBy(t / 24 * 2π)` -> `(sin, -cos)`.
fn day_time_direction(t: f32) -> [f32; 2] {
    let a = t / 24.0 * std::f32::consts::TAU;
    [a.sin(), -a.cos()]
}

/// `SepiaScreenShaderData.Update` (`SepiaScreenShaderData.cs:14-64`): the
/// Sepia filter's per-frame `(color, intensity, progress)`. The caller's
/// `view_center_tile_y` is `(Main.screenPosition.Y + Main.screenHeight / 2) / 16`,
/// `world_time` is `Main.time`; `moon_phase == 0` is `MoonPhase.Full`.
/// `star_game` / `stars_hit` are `Main.starGame` / `Main.starsHit`: the
/// Everything-seed override (`:26-34`) runs `Main.starGameMath()`
/// (`Main.cs:64548-64560`) and skips the moon/blood arms.
pub fn sepia_shader_params(
    view_center_tile_y: f32,
    world_surface: f32,
    cloud_alpha: f32,
    day_time: bool,
    world_time: f64,
    moon_phase: i32,
    blood_moon: bool,
    star_game: bool,
    stars_hit: i32,
) -> ([f32; 3], f32, f32) {
    let num = 1.0 - smooth_step(world_surface, world_surface + 30.0, view_center_tile_y);
    let vector = [0.191, -0.054, -0.221];
    let mut value = vector;
    let value2 = [vector[0] * 0.5, vector[1] * 0.5, vector[2] * 0.5];
    let value3 = [0.0, -0.03, 0.15];
    let value4 = [-0.11, 0.01, 0.16];
    let dir = day_time_direction(day_time_as_24(world_time, day_time));
    let dir2 = day_time_direction(4.5);
    let dir3 = day_time_direction(0.0);
    let dot = |a: [f32; 2], b: [f32; 2]| a[0] * b[0] + a[1] * b[1];
    let from_value = dot(dir, dir3);
    let from_value2 = dot(dir, dir2);
    let mut nightlight_power = remap(from_value, -0.2, 0.1, 0.0, 1.0);
    let mut daylight_power = remap(from_value, 0.1, -1.0, 0.0, 1.0);
    let mut dawn_power = remap(from_value2, 0.66, 1.0, 0.0, 1.0);
    let mut moon_power = 0.0;
    if !day_time {
        let mut n = ((world_time / 32400.0) as f32) * 2.0;
        if n > 1.0 {
            n = 2.0 - n;
        }
        moon_power = remap(n, 0.0, 0.25, 0.0, 1.0);
    }
    let mut num2 = nightlight_power * 0.13;
    if star_game {
        // `SepiaScreenShaderData.cs:26-34`: `num3 = (float)Main.starGameMath() - 1f`
        // with `starGameMath(1.0) = 1 + min(starsHit/200, 1)` (`Main.cs:64548-64560`).
        let num3 = (1.0 + (stars_hit as f64 / 200.0).min(1.0)) as f32 - 1.0;
        nightlight_power = num3;
        daylight_power = 1.0 - num3;
        moon_power = num3;
        dawn_power = 1.0 - num3;
        num2 = nightlight_power * 0.13;
    } else if !day_time {
        if moon_phase == 0 {
            value = [-0.19, 0.01, 0.22];
            num2 += 0.07 * moon_power;
        }
        if blood_moon {
            value = [0.2, -0.1, -0.221];
            num2 = 0.2;
        }
    }
    nightlight_power *= num;
    daylight_power *= num;
    moon_power *= num;
    dawn_power *= num;
    let intensity = 1.4 - daylight_power * 0.2;
    let mut progress = 0.3 - num2 * nightlight_power;
    progress = lerp(progress, 0.1, cloud_alpha);
    progress = lerp(progress, 0.2, 1.0 - num);
    let vlerp = |a: [f32; 3], b: [f32; 3], t: f32| {
        [
            lerp(a[0], b[0], t),
            lerp(a[1], b[1], t),
            lerp(a[2], b[2], t),
        ]
    };
    let mut color = vlerp(vector, value, moon_power);
    color = vlerp(color, value3, dawn_power);
    color = vlerp(color, value4, cloud_alpha);
    color = vlerp(color, value2, 1.0 - num);
    (color, intensity, progress)
}

/// `SceneState.cs:149-151`: the Noir dither offset re-rolls from
/// `Random random = new Random((int)(Main.GlobalTimeWrappedHourly * 10f))`
/// with two `NextDouble()` draws. `UnifiedRandom` is the .NET Framework
/// `System.Random` Knuth subtractive generator (same `SetSeed` warm-up,
/// `InternalSample`/`Sample`), so the two draws match `System.Random.NextDouble`
/// bit for bit; cast to f32 like C# `(float)random.NextDouble()`.
pub fn noir_image_offset(global_time: f32) -> [f32; 2] {
    let mut rng = crate::UnifiedRandom::new((global_time * 10.0) as i32);
    [rng.next_double() as f32, rng.next_double() as f32]
}

/// `SceneState.cs:177-182` — the Sandstorm Filter (foreground) parameters:
/// intensity `outsideWeatherEffectIntensity * 0.4 * Min(1, Severity)`, opacity
/// `Min(1, Severity * 1.5) * outsideWeatherEffectIntensity`. Returns
/// `(intensity, opacity)`.
pub fn sandstorm_foreground_params(severity: f32, outside_weather: f32) -> (f32, f32) {
    (
        outside_weather * 0.4 * severity.min(1.0),
        (severity * 1.5).min(1.0) * outside_weather,
    )
}

/// `SceneState.cs:181` — the Sandstorm overlay (background) opacity, the
/// complement of the foreground: `Min(1, Severity * 1.5) *
/// (1 - outsideWeatherEffectIntensity)`. (Its intensity stays at the
/// initializer's 0.4 — `ApplyVisuals` never re-sets it.)
pub fn sandstorm_background_opacity(severity: f32, outside_weather: f32) -> f32 {
    (severity * 1.5).min(1.0) * (1.0 - outside_weather)
}

/// `SceneState.cs:212-227` — the Blizzard parameters. `cloud_alpha` is
/// `Main.cloudAlpha`, `deerclops_smoothed` is
/// `_deerclopsBlizzardSmoothedEffect` (the deerclops-proximity fade — no M1
/// spawner, so the driver passes 0 and both Lerps are no-ops). Returns
/// `(intensity num10, foreground opacity num9, background opacity 1 - num9)`.
pub fn blizzard_foreground_params(
    cloud_alpha: f32,
    outside_weather: f32,
    deerclops_smoothed: f32,
) -> (f32, f32, f32) {
    let mut num9 = (cloud_alpha * 2.0).min(1.0) * outside_weather;
    let mut num10 = outside_weather * 0.4 * (cloud_alpha * 2.0).min(1.0) * 0.9 + 0.1;
    num10 = lerp(num10, num10 * 0.5, deerclops_smoothed);
    num9 = lerp(num9, num9 * 0.5, deerclops_smoothed);
    (num10, num9, 1.0 - num9)
}

// --- Distortion filters (M1.4-BG-18 phase 4) ---

/// `WaterShaderData.cs:119-122`: the per-frame progress clock
/// (`_progress += dt * Intensity * 0.75; _progress %= 86400`). `Intensity` is
/// the shader's last `UseIntensity` (the initializer's 1 until `ApplyVisuals`
/// sets it, `ScreenEffectInitializer.cs:41`). `Update` runs only while the
/// filter sits in the active list (`FilterManager.Update`, `:90-127`).
#[derive(Clone, Copy, Debug)]
pub struct WaterShader {
    /// `WaterShaderData._progress` (`WaterShaderData.cs:67`) — `uProgress`.
    pub progress: f32,
    /// `ScreenShaderData.Intensity` (`UseIntensity`).
    pub intensity: f32,
}

impl WaterShader {
    /// `_progress` starts at 0, `UseIntensity(1f)` (`ScreenEffectInitializer.cs:41`).
    pub const fn new() -> Self {
        Self {
            progress: 0.0,
            intensity: 1.0,
        }
    }

    /// `WaterShaderData.Update` (`WaterShaderData.cs:112-129`, progress part;
    /// the wave-quality toggles and the ripple `_queuedSteps` belong to the
    /// unported entity-wave buffer).
    pub fn update(&mut self, dt: f32) {
        self.progress += dt * self.intensity * 0.75;
        self.progress %= 86400.0;
    }
}

/// `SceneState.cs:129`: `ManageSpecialBiomeVisuals("WaterDistortion",
/// Main.WaveQuality > 0)`. `Main.WaveQuality` defaults to 3
/// (`Main.cs:435`) and clamps to 0..=3 on load (`:4695-4703`).
pub fn water_distortion_active(wave_quality: i32) -> bool {
    wave_quality > 0
}

/// `SceneState.cs:159-173` — the WaterDistortion `UseIntensity` value:
/// wind + rain + world-edge terms, faded to 0.75 flat with depth below the
/// surface (`num5`) and ramped up again near the underworld, clamped to
/// 0..=2.5.
pub fn water_distortion_intensity(
    tile_center: (i32, i32),
    max_tiles_x: i32,
    max_tiles_y: i32,
    wind_speed_current: f32,
    max_raining: f32,
    world_surface: f64,
    rock_layer: f64,
) -> f32 {
    let half_x = max_tiles_x as f32 * 0.5;
    // `:159` — distance from the nearest world edge.
    let edge_dist = half_x - (tile_center.0 as f32 - half_x).abs();
    // `:160-166`
    let num4 = 1.0
        + wind_speed_current.abs() * 1.25
        + max_raining.clamp(0.0, 1.0) * 1.25
        + -((((edge_dist - 380.0) / 100.0).clamp(0.0, 1.0)) * 0.5 - 0.25);
    // `:167` — `(float)((double)Y - worldSurface) / (float)(rockLayer - worldSurface)`.
    let depth =
        ((tile_center.1 as f64 - world_surface) as f32) / ((rock_layer - world_surface) as f32);
    let num5 = 1.0 - (3.0 * depth).clamp(0.0, 1.0);
    // `:169-171`
    let underworld = ((max_tiles_y - tile_center.1 - 200) as f32 / 300.0).clamp(0.0, 1.0);
    (num4 * num5 + (0.9 - underworld * 0.9) + (1.0 - num5) * 0.75).clamp(0.0, 2.5)
}

/// `SceneState.cs:103-104`: the two zone flags that gate HeatDistortion —
/// `flag2` (the underworld band, `Y > maxTilesY - 320`) and `flag3` (surface
/// desert without rain or sandstorm). Returns `(flag2, flag3)`.
pub fn heat_zone_flags(
    tile_center_y: i32,
    max_tiles_y: i32,
    world_surface: f64,
    zone_desert: bool,
    zone_rain: bool,
    zone_sandstorm: bool,
) -> (bool, bool) {
    (
        tile_center_y > max_tiles_y - 320,
        (tile_center_y as f64) < world_surface && zone_desert && !zone_rain && !zone_sandstorm,
    )
}

/// `SceneState.cs:122-123`: `UseHeatDistortion & ((flag2 | flag3) ||
/// sunScorchCounter > 0)`. `Main.UseHeatDistortion` defaults true
/// (`Main.cs:439`).
pub fn heat_distortion_active(
    use_heat_distortion: bool,
    flag2: bool,
    flag3: bool,
    sun_scorch_counter: i32,
) -> bool {
    use_heat_distortion && (flag2 || flag3 || sun_scorch_counter > 0)
}

/// `SceneState.cs:186-206` — the HeatDistortion `UseIntensity` value (the
/// caller also sets `IsHidden = intensity <= 0`, `:206`): the sun-scorch
/// ramp, the underworld ramp, or the desert surface term scaled by the
/// outside-weather fade, clear sky and tile brightness.
#[allow(clippy::too_many_arguments)]
pub fn heat_distortion_intensity(
    sun_scorch_counter: i32,
    underworld: bool,
    desert: bool,
    tile_center_y: i32,
    max_tiles_y: i32,
    outside_weather: f32,
    cloud_alpha: f32,
    tile_color: [f32; 3],
) -> f32 {
    let mut num6 = 0.0f32;
    if sun_scorch_counter > 0 {
        num6 = num6.max(get_lerp_value(0.0, 300.0, sun_scorch_counter as f32, true) * 4.0);
    }
    if underworld {
        num6 = num6.max(((tile_center_y - (max_tiles_y - 320)) as f32 / 120.0).min(1.0) * 2.0);
    } else if desert {
        let brightness = (tile_color[0] + tile_color[1] + tile_color[2]) / 3.0;
        num6 = num6.max(outside_weather * 4.0 * (0.5 - cloud_alpha).max(0.0) * brightness);
    }
    num6
}

/// `SurfaceBackgroundID.Sets.IsDesertVariant` (`SurfaceBackgroundID.cs:11`):
/// the bg styles `Sandstorm.ShowSandstormVisuals` accepts
/// (`Sandstorm.cs:132-139`).
pub fn is_desert_bg_style(bg_style: i32) -> bool {
    matches!(bg_style, 2 | 5 | 13 | 14)
}

// --- MoonLordScreenShaderData (W4-d70): the Moon Lord screen-filter shader ---
//
// `GameContent/Shaders/MoonLordScreenShaderData.cs`: the `FilterMoonLord` /
// `FilterMoonLordShake` / `MonolithMoonLord` rows share this shader
// (`ScreenEffectInitializer.cs:22-24`). Its `Apply` override picks a world
// target (`UpdateMoonLordIndex`) and publishes `LatestFilterStrength`, the
// value `Main.GetMoonLordColoring` (`Main.cs:26919-26928`) lerps the Moon
// Lord's parts toward `(183, 255, 255)` with. The S1-G-6 tick driver feeds the
// shake's `UseIntensity`; this is the target/strength half it left inert.

/// One NPC row `UpdateMoonLordIndex` reads (`MoonLordScreenShaderData.cs:30-68`):
/// only the core (398) and the deathray eye (400, `ai[0] == 4`) matter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoonLordShaderNpc {
    /// `Main.npc[i].type`.
    pub npc_type: i32,
    /// `Main.npc[i].Center`.
    pub center: [f32; 2],
    /// `Main.npc[i].ai[0]`.
    pub ai0: f32,
    /// `Main.npc[i].ai[1]`.
    pub ai1: f32,
}

/// `NPC.MoonLordAttacksArray2`'s duration row (`NPC.InitializeMoonLordAttacks2`,
/// `NPC.cs:6999-7042`, `[1, j]`): the ten attack lengths the deathray sequencer
/// walks. The attack-id row `[0, j]` is not read by `UpdateMoonLordIndex`.
pub const MOON_LORD_ATTACK_DURATIONS: [i32; 10] = [53, 90, 53, 135, 53, 200, 53, 375, 53, 135];

/// `MoonLordScreenShaderData.UpdateMoonLordIndex`
/// (`MoonLordScreenShaderData.cs:20-79`): the world-space shake anchor. The
/// core's centre is the base; a deathray eye (`type == 400 && ai[0] == 4`)
/// whose attack-phase weight beats the running best lerps toward it, and a
/// core in the `ai[0] == -2` despawn fade lerps back toward the core. Returns
/// `_targetPositionInWorld`.
pub fn moon_lord_target_position(npcs: &[MoonLordShaderNpc]) -> [f32; 2] {
    let mut vector = [0.0f32; 2]; // the core centre
    let mut value = [0.0f32; 2]; // the best deathray eye centre
    let mut num = 0.0f32; // the best eye weight
    let mut num2 = 0.0f32; // the core despawn-fade weight
    for n in npcs {
        // `:36-43`: the core centre, plus the `-2` despawn remap.
        if n.npc_type == 398 {
            vector = n.center;
            if n.ai0 == -2.0 {
                num2 = remap(n.ai1, 55.0, 60.0, 1.0, 0.0);
            }
        }
        // `:44-47`: only the deathray eye (`ai[0] == 4`) contributes.
        if n.npc_type != 400 || n.ai0 != 4.0 {
            continue;
        }
        let num3 = n.ai1;
        // `:48-62`: walk the attack-duration row to the current attack's
        // elapsed ticks (`num6 = ai[1] - sum of the prior durations`).
        let mut num5 = 0i32;
        for &dur in MOON_LORD_ATTACK_DURATIONS.iter() {
            if dur as f32 + num5 as f32 > num3 {
                break;
            }
            num5 += dur;
        }
        let num6 = num3 as i32 - num5;
        // `:63`: the rise (0..180) times the fall (340..360) window.
        let num7 = remap(num6 as f32, 0.0, 180.0, 0.0, 1.0)
            * remap(num6 as f32, 340.0, 360.0, 1.0, 0.0);
        // `:64-68`: last-match-wins on a strictly greater weight.
        if num7 > num {
            value = n.center;
            num = num7;
        }
    }
    // `:70-78`: the eye lerp, then the despawn-fade lerp back to the core.
    let mut target = vector;
    if num > 0.0 {
        target = [
            lerp(target[0], value[0], num),
            lerp(target[1], value[1], num),
        ];
    }
    if num2 > 0.0 {
        target = [
            lerp(target[0], vector[0], num2),
            lerp(target[1], vector[1], num2),
        ];
    }
    target
}

/// `MoonLordScreenShaderData.Apply` (`MoonLordScreenShaderData.cs:81-96`):
/// `(UseTargetPosition value, LatestFilterStrength)`. The `aimAtPlayer`
/// variant (`MonolithMoonLord`) aims at `SceneMetrics.Center` with strength 1;
/// the `FilterMoonLord`/`FilterMoonLordShake` variant tracks the NPC anchor
/// and fades the strength by its distance from the scene centre
/// (`Remap(dist, 4000, 8000, 1, 0)`).
pub fn moon_lord_shader_apply(
    aim_at_player: bool,
    scene_center: [f32; 2],
    npcs: &[MoonLordShaderNpc],
) -> ([f32; 2], f32) {
    if aim_at_player {
        return (scene_center, 1.0);
    }
    let target = moon_lord_target_position(npcs);
    let dx = target[0] - scene_center[0];
    let dy = target[1] - scene_center[1];
    let dist = (dx * dx + dy * dy).sqrt();
    let strength = remap(dist, 4000.0, 8000.0, 1.0, 0.0);
    (target, strength)
}

/// `Main.GetMoonLordColoring` (`Main.cs:26919-26928`): the Moon Lord parts'
/// tint — `Color.Lerp(White, (183, 255, 255), LatestFilterStrength)`, returned
/// as sRGB bytes. The `:26922-26926` branch reads `ai[3]`/`ai[0]` into
/// discarded locals (no effect on the colour), so it is a no-op here.
pub fn moon_lord_coloring(latest_filter_strength: f32) -> [u8; 3] {
    let t = latest_filter_strength;
    [
        lerp(255.0, 183.0, t) as u8,
        255, // green is 255 on both endpoints
        255, // blue is 255 on both endpoints
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- W4-g78: the Echo-sight gate + IsVisible (WRITTEN NOT RUN) ---

    /// `Main.ShouldShowInvisibleBlocksAndWalls` (`Main.cs:59650-59657`):
    /// the monolith wins outright; otherwise the perspective player's
    /// `CanSeeInvisibleBlocks` decides; neither → hidden.
    #[test]
    fn w4_g78_the_sight_gate_is_monolith_or_goggles() {
        assert!(!should_show_invisible_blocks_and_walls(false, false));
        assert!(should_show_invisible_blocks_and_walls(false, true));
        // The monolith alone grants even with no goggles worn.
        assert!(should_show_invisible_blocks_and_walls(true, false));
        assert!(should_show_invisible_blocks_and_walls(true, true));
    }

    /// `SceneMetrics.ScanOnScreenTiles`' 657 arm (`SceneMetrics.cs:545-550`):
    /// tile 657 with `frameY >= 54` (the lit frame row) sets `EchoMonolith`;
    /// the unlit row (frameY 0/18/36) and an inactive tile do not.
    #[test]
    fn w4_g78_the_echo_monolith_scan_reads_the_lit_frame_row() {
        let mut w = crate::world::World::new("t".into(), 40, 40);
        let put = |w: &mut crate::world::World, x: i32, y: i32, fy: i16, active: bool| {
            let i = w.index(x, y);
            w.tiles[i].kind = 657;
            w.tiles[i].frame_y = fy;
            if active {
                w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            }
        };
        // Unlit row: frameY 36 < 54 — no monolith.
        put(&mut w, 10, 10, 36, true);
        let mut m = SceneMetrics::new();
        m.scan_on_screen_tiles(&w, (0, 0, 40, 40));
        assert!(!m.echo_monolith, "the unlit 657 row grants nothing");
        // Lit row: frameY 54 — the monolith arms.
        put(&mut w, 10, 10, 54, true);
        let mut m = SceneMetrics::new();
        m.scan_on_screen_tiles(&w, (0, 0, 40, 40));
        assert!(m.echo_monolith, "frameY >= 54 arms EchoMonolith");
        // An inactive 657 never arms (`:458-461` skip).
        let mut w2 = crate::world::World::new("t".into(), 40, 40);
        put(&mut w2, 10, 10, 54, false);
        let mut m = SceneMetrics::new();
        m.scan_on_screen_tiles(&w2, (0, 0, 40, 40));
        assert!(!m.echo_monolith);
    }

    /// `TileDrawing.IsVisible` (`TileDrawing.cs:1431-1451`): the coating bit
    /// hides unless sight; the platform row 48 and 541/631 ride the flag
    /// REGARDLESS of the bit; every other kind with no coating always draws.
    #[test]
    fn w4_g78_is_visible_census() {
        // Plain coated block: hidden without sight, shown with it.
        assert!(!tile_is_visible(1, 0, true, false));
        assert!(tile_is_visible(1, 0, true, true));
        // Uncoated plain block: always visible.
        assert!(tile_is_visible(1, 0, false, false));
        // Platform row 48 (`frameY / 18 == 48` → frameY 864..881): the
        // martian conduit is ALWAYS sight-gated, coating bit or not.
        assert!(!tile_is_visible(19, 864, false, false));
        assert!(tile_is_visible(19, 864, false, true));
        // Other platform rows keep the coating-bit semantics.
        assert!(tile_is_visible(19, 846, false, false));
        assert!(!tile_is_visible(19, 846, true, false));
        // 541 (EchoBlock) / 631 (StinkbugHousingBlockerEcho): always gated.
        for k in [541u16, 631] {
            assert!(!tile_is_visible(k, 0, false, false));
            assert!(tile_is_visible(k, 0, false, true));
            assert!(tile_is_visible(k, 0, true, true));
        }
    }

    /// `Main.WallLightAt(i, j, showInvisibleWalls)` (`Main.cs:56664-56681`):
    /// the wallLight table wins; else the hidden coating bit counts as
    /// light, the shown one does not.
    #[test]
    fn w4_g78_wall_light_at_census() {
        // wallLight table true: always, coating/sight irrelevant.
        assert!(wall_light_at(true, false, false));
        assert!(wall_light_at(true, true, true));
        // No table light, no coating: never.
        assert!(!wall_light_at(false, false, false));
        assert!(!wall_light_at(false, false, true));
        // Coated + hidden: the backdrop shows through (true).
        assert!(wall_light_at(false, true, false));
        // Coated + shown: the wall draws, so no backdrop light (false).
        assert!(!wall_light_at(false, true, true));
    }

    /// A metrics with only the given window counts set.
    fn metrics_with_counts(counts: &[(u16, u32)]) -> SceneMetrics {
        let mut m = SceneMetrics::new();
        for &(id, n) in counts {
            m.tile_counts[id as usize] = n;
        }
        m
    }

    // --- AggregateTileCounts (SceneMetrics.cs:586-665) ---

    #[test]
    fn holy_and_snow_sums_match_source_id_lists() {
        // `SceneMetrics.cs:603-604`: 164 belongs to BOTH sums.
        // Snow ids 163/200 also belong to the evil/blood sums
        // (`SceneMetrics.cs:614-615`), so this id-list test uses the snow-only
        // ids 147/148/161/162 and a holy sum that survives the
        // cross-subtraction (no evil/blood tiles in the window).
        let mut m = metrics_with_counts(&[
            (109, 10),
            (492, 1),
            (110, 2),
            (113, 3),
            (117, 4),
            (116, 5),
            (164, 6),
            (403, 7),
            (402, 8),
            (147, 100),
            (148, 150),
            (161, 200),
            (162, 250),
        ]);
        m.aggregate_tile_counts();
        assert_eq!(m.holy_tile_count, 10 + 1 + 2 + 3 + 4 + 5 + 6 + 7 + 8);
        assert_eq!(m.snow_tile_count, 6 + 100 + 150 + 200 + 250);
    }

    #[test]
    fn sand_sums_match_source_id_list() {
        // `SceneMetrics.cs:620`.
        let mut m = metrics_with_counts(&[
            (53, 1),
            (112, 2),
            (116, 4),
            (234, 8),
            (397, 16),
            (398, 32),
            (402, 64),
            (399, 128),
            (396, 256),
            (400, 512),
            (403, 1024),
            (401, 2048),
        ]);
        m.aggregate_tile_counts();
        let total: i32 = 1 + 2 + 4 + 8 + 16 + 32 + 64 + 128 + 256 + 512 + 1024 + 2048;
        assert_eq!(m.sand_tile_count, total);
        // No ocean sand seen in the window: desert sand = sand.
        assert_eq!(m.desert_sand_tile_count, total);
    }

    #[test]
    fn graveyard_is_tombstones_minus_half_sunflowers_floored_at_zero() {
        // `SceneMetrics.cs:622-635`: `counts[85] - counts[27]/2` (integer
        // division), floored at zero.
        let mut m = metrics_with_counts(&[(85, 30), (27, 10)]);
        m.aggregate_tile_counts();
        assert_eq!(m.graveyard_tile_count, 25);

        let mut m = metrics_with_counts(&[(85, 4), (27, 9)]);
        m.aggregate_tile_counts();
        assert_eq!(m.graveyard_tile_count, 0); // 4 - 4 = 0

        let mut m = metrics_with_counts(&[(85, 0), (27, 20)]);
        m.aggregate_tile_counts();
        assert_eq!(m.graveyard_tile_count, 0); // -10 -> 0
    }

    #[test]
    fn garden_gnome_marker_rides_tile_567_with_no_graveyard_cancel() {
        // W4-e26 — `SceneMetrics.cs:597-600`: any tile 567 raises
        // `HasGardenGnome`; unlike the sunflower it has NO graveyard cancel.
        let mut m = metrics_with_counts(&[(567, 1)]);
        m.aggregate_tile_counts();
        assert!(m.has_garden_gnome);

        let mut m = metrics_with_counts(&[(567, 1), (85, 40)]);
        m.aggregate_tile_counts();
        assert!(m.has_garden_gnome, "a graveyard does not cancel the gnome");
        assert!(!m.has_sunflower, "the sunflower's cancel is its own rule");

        let mut m = metrics_with_counts(&[(27, 1)]);
        m.aggregate_tile_counts();
        assert!(!m.has_garden_gnome, "no 567 → no marker");
    }

    /// A06-0095 / `SceneMetrics.cs:621`: `PartyMonolithCount = _tileCounts[455]`.
    #[test]
    fn a06_0095_party_monolith_count_reads_tile_455() {
        let mut m = metrics_with_counts(&[(455, 3), (1, 10)]);
        assert_eq!(m.party_monolith_count, 0, "Reset zeroes the count");
        m.aggregate_tile_counts();
        assert_eq!(m.party_monolith_count, 3);
        assert_eq!(metrics_with_counts(&[(455, 0), (1, 10)]).party_monolith_count, 0);
    }

    #[test]
    fn desert_sand_subtracts_ocean_sand_floored_at_zero() {
        // `SceneMetrics.cs:665`. The sand sum is re-derived from the window
        // counts; the ocean count is filled by the scan (`:377-379`).
        let mut m = metrics_with_counts(&[(53, 100)]);
        m.ocean_sand_tile_count = 40;
        m.aggregate_tile_counts();
        assert_eq!(m.sand_tile_count, 100);
        assert_eq!(m.desert_sand_tile_count, 60);

        let mut m = metrics_with_counts(&[(53, 10)]);
        m.ocean_sand_tile_count = 40;
        m.aggregate_tile_counts();
        assert_eq!(m.desert_sand_tile_count, 0);
    }

    // --- CalculateZones (SceneMetrics.cs:668-732) ---

    /// W4-g67 (folded `f8c4b659`) — the skyblock-aware snow/desert thresholds
    /// (`SceneMetrics.cs:154-176`): 300 when `Skyblock.lowTiles`, else 1500, and
    /// `EnoughTilesForSnow`/`Desert` + `ZoneSnow`/`ZoneDesert` read them.
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_g67_skyblock_thresholds_pick_300_over_1500() {
        assert_eq!(snow_tile_threshold(false), 1500);
        assert_eq!(snow_tile_threshold(true), 300);
        assert_eq!(desert_tile_threshold(false), 1500);
        assert_eq!(desert_tile_threshold(true), 300);
        // 500 snow tiles: enough on skyblock (≥300), not on a normal world (<1500).
        let mut m = SceneMetrics::new();
        m.snow_tile_count = 500;
        m.desert_sand_tile_count = 500;
        assert!(!m.enough_tiles_for_snow_at(false));
        assert!(m.enough_tiles_for_snow_at(true));
        assert!(!m.enough_tiles_for_desert_at(false));
        assert!(m.enough_tiles_for_desert_at(true));
        // The zone derivation reads the carried flag.
        m.skyblock_low_tiles = true;
        m.calculate_zones(100.0, 1000, 135.0, 4200, 400, false, false);
        assert!(m.zone_snow, "500 ≥ 300 on skyblock");
        assert!(m.zone_desert);
        m.skyblock_low_tiles = false;
        m.calculate_zones(100.0, 1000, 135.0, 4200, 400, false, false);
        assert!(!m.zone_snow, "500 < 1500 normal");
        assert!(!m.zone_desert);
    }

    #[test]
    fn zones_at_exact_thresholds() {
        // `SceneMetrics.cs:258,262`: `>=` comparisons.
        let mut m = SceneMetrics::new();
        m.snow_tile_count = thresholds::SNOW_TILE_NORMAL;
        m.desert_sand_tile_count = thresholds::DESERT_TILE_NORMAL;
        m.calculate_zones(100.0, 1000, 135.0, 4200, 400, false, false);
        assert!(m.zone_snow);
        assert!(m.zone_desert);

        let mut m = SceneMetrics::new();
        m.snow_tile_count = thresholds::SNOW_TILE_NORMAL - 1;
        m.desert_sand_tile_count = thresholds::DESERT_TILE_NORMAL - 1;
        m.calculate_zones(100.0, 1000, 135.0, 4200, 400, false, false);
        assert!(!m.zone_snow);
        assert!(!m.zone_desert);
    }

    #[test]
    fn zone_rain_needs_raining_and_surface() {
        let mut m = SceneMetrics::new();
        m.tile_center = (100, 100);
        m.calculate_zones(150.0, 1000, 135.0, 4200, 400, true, false); // y=100 <= surface=150
        assert!(m.zone_rain && m.surface_atmospherics);

        let mut m = SceneMetrics::new();
        m.tile_center = (100, 200);
        m.calculate_zones(150.0, 1000, 135.0, 4200, 400, true, false); // below the surface
        assert!(!m.zone_rain && !m.surface_atmospherics);

        let mut m = SceneMetrics::new();
        m.tile_center = (100, 100);
        m.calculate_zones(150.0, 1000, 135.0, 4200, 400, false, false);
        assert!(!m.zone_rain);
    }

    #[test]
    fn zone_rain_and_zone_snow_coexist() {
        // The blizzard gate is `ZoneRain && ZoneSnow` (`SceneState.cs:120`) —
        // both flags must survive together.
        let mut m = SceneMetrics::new();
        m.snow_tile_count = thresholds::SNOW_TILE_NORMAL;
        m.tile_center = (0, 10);
        m.calculate_zones(100.0, 1000, 135.0, 4200, 400, true, false);
        assert!(m.zone_rain);
        assert!(m.zone_snow);
    }

    #[test]
    fn zone_sandstorm_suppresses_zone_rain() {
        // `SceneMetrics.cs:705-710` — the ONE-WAY gate (W4-d130 final
        // cross-note): the sandstorm clears ZoneRain; rain never gates
        // ZoneSandstorm (`Sandstorm.cs:32-77` reads only wind).
        // `SceneMetrics.cs:705-710` — the ONE-WAY ZoneSandstorm→clears-
        // ZoneRain gate (g67f-weather-bible): the sandstorm arm runs AFTER
        // the rain assignment and only ever CLEARS zone_rain; zone_rain
        // never touches zone_sandstorm.
        let mut m = SceneMetrics::new();
        m.desert_sand_tile_count = thresholds::DESERT_TILE_NORMAL;
        m.tile_center = (0, 10);
        m.calculate_zones(100.0, 1000, 135.0, 4200, 400, true, true);
        assert!(m.zone_sandstorm);
        assert!(!m.zone_rain);
        // The gate is ONE-WAY: raining while the sandstorm holds still
        // leaves zone_sandstorm set (the rain never clears the storm) —
        // a re-calculation with raining=true replays the same result.
        m.calculate_zones(100.0, 1000, 135.0, 4200, 400, true, true);
        assert!(m.zone_sandstorm && !m.zone_rain, "rain cannot clear the storm");

        // Without the happening storm the rain zone stays.
        let mut m = SceneMetrics::new();
        m.desert_sand_tile_count = thresholds::DESERT_TILE_NORMAL;
        m.tile_center = (0, 10);
        m.calculate_zones(100.0, 1000, 135.0, 4200, 400, true, false);
        assert!(!m.zone_sandstorm);
        assert!(m.zone_rain);

        // A sandstorm underground does not count (needs the surface).
        let mut m = SceneMetrics::new();
        m.desert_sand_tile_count = thresholds::DESERT_TILE_NORMAL;
        m.tile_center = (0, 500);
        m.calculate_zones(100.0, 1000, 135.0, 4200, 400, false, true);
        assert!(!m.zone_sandstorm);

        // The gate is ONE-WAY (W4-d130 final): a happening desert storm
        // sets ZoneSandstorm even with `raining` FALSE — the sandstorm's
        // own state machine never reads the rain (`Sandstorm.cs:32-77`
        // gates on wind only), and the zone derivation's `:706` has no
        // rain term. Only ZoneRain is suppressed, never the reverse.
        let mut m = SceneMetrics::new();
        m.desert_sand_tile_count = thresholds::DESERT_TILE_NORMAL;
        m.tile_center = (0, 10);
        m.calculate_zones(100.0, 1000, 135.0, 4200, 400, false, true);
        assert!(m.zone_sandstorm, "the storm needs no rain");
        assert!(!m.zone_rain);
    }

    // --- oceanDepths / isDesertBiomeSand (WorldGen.cs:10989, TileID.cs:189) ---

    #[test]
    fn ocean_depths_beach_bands() {
        // worldSurface=100, rockLayer=180 -> oceanLevel = 180.
        // Left band: x < 380; right band: x > W - 380.
        assert!(ocean_depths(100.0, 180.0, 379, 1000, 100));
        assert!(ocean_depths(100.0, 180.0, 621, 1000, 100));
        assert!(!ocean_depths(100.0, 180.0, 380, 1000, 100));
        assert!(!ocean_depths(100.0, 180.0, 620, 1000, 100));
        // Below oceanLevel the bands do not count.
        assert!(!ocean_depths(100.0, 180.0, 100, 1000, 181));
        // Exactly at oceanLevel still counts (`>` comparison).
        assert!(ocean_depths(100.0, 180.0, 100, 1000, 180));
    }

    #[test]
    fn desert_biome_sand_set_matches_tile_ids() {
        // `TileID.cs:189`: CreateBoolSet(53, 397, 396, 400, 403, 401).
        for id in [53u16, 397, 396, 400, 403, 401] {
            assert!(is_desert_biome_sand(id));
        }
        for id in [112u16, 234, 398, 399, 402, 147] {
            assert!(!is_desert_biome_sand(id));
        }
    }

    // --- Sandstorm (Events/Sandstorm.cs) - DW-1.2 ---

    #[test]
    fn test_DW_1_2_severity_approaches_at_0_003() {
        // `Sandstorm.cs:109-110`: +0.003 per tick toward the intention.
        let mut s = Sandstorm::new();
        s.severity = 0.0;
        s.intended_severity = 1.0;
        s.update_severity();
        assert!((s.severity - 0.003).abs() < 1e-6);
        for _ in 0..99 {
            s.update_severity();
        }
        assert!((s.severity - 0.3).abs() < 1e-4);
    }

    #[test]
    fn test_DW_1_2_severity_snaps_on_overshoot() {
        // `Sandstorm.cs:111-114`: crossing the target snaps to it.
        let mut s = Sandstorm::new();
        s.severity = 0.0;
        s.intended_severity = 0.002;
        s.update_severity();
        assert_eq!(s.severity, 0.002);

        // Downward as well.
        let mut s = Sandstorm::new();
        s.severity = 0.001;
        s.intended_severity = 0.0;
        s.update_severity();
        assert_eq!(s.severity, 0.0);
    }

    #[test]
    fn test_DW_1_2_severity_clamped_0_1() {
        // `Sandstorm.cs:110`: MathHelper.Clamp(..., 0, 1).
        let mut s = Sandstorm::new();
        s.severity = 0.999;
        s.intended_severity = 2.0;
        s.update_severity();
        assert_eq!(s.severity, 1.0);

        let mut s = Sandstorm::new();
        s.severity = 0.001;
        s.intended_severity = -1.0;
        s.update_severity();
        assert_eq!(s.severity, 0.0);
    }

    #[test]
    fn test_DW_1_2_nan_severity_resets() {
        // `Sandstorm.cs:101-108`.
        let mut s = Sandstorm::new();
        s.severity = f32::NAN;
        s.intended_severity = 0.5;
        s.update_severity();
        assert!((s.severity - 0.003).abs() < 1e-6);

        let mut s = Sandstorm::new();
        s.severity = 0.5;
        s.intended_severity = f32::NAN;
        s.update_severity();
        // Intended reset to 0: severity walks down from 0.5 by 0.003.
        assert!((s.severity - (0.5 - 0.003)).abs() < 1e-5);
    }

    #[test]
    fn test_DW_1_2_time_left_decay_and_stop() {
        // `Sandstorm.cs:42-46`: `-dayRate`, plus `-15*dayRate` when the wind
        // is too weak (0 < |wind| < 0.6).
        let mut rng = crate::UnifiedRandom::new(1);
        let mut s = Sandstorm::new();
        s.happening = true;
        s.time_left = 100;
        s.update_time(1, &mut rng, 0.5, false);
        assert_eq!(s.time_left, 84); // 100 - 1 - 15

        let mut s = Sandstorm::new();
        s.happening = true;
        s.time_left = 100;
        s.update_time(1, &mut rng, 0.7, false);
        assert_eq!(s.time_left, 99);

        // `Sandstorm.cs:47-54`: wind exactly 0 zeroes TimeLeft (`:47-50`) and
        // the `<= 0` check stops the storm.
        let mut s = Sandstorm::new();
        s.happening = true;
        s.time_left = 100;
        s.update_time(1, &mut rng, 0.0, false);
        assert!(!s.happening);
        assert_eq!(s.time_left, 0);
    }

    #[test]
    fn test_DW_1_2_time_left_over_maximum_resets_first() {
        // `Sandstorm.cs:38-41`: a TimeLeft above the maximum is zeroed at
        // entry, so the next tick stops the storm.
        let mut rng = crate::UnifiedRandom::new(1);
        let mut s = Sandstorm::new();
        s.happening = true;
        s.time_left = 86401;
        s.update_time(1, &mut rng, 0.7, false);
        assert!(!s.happening);
        assert_eq!(s.time_left, 0);
    }

    #[test]
    fn test_DW_1_2_start_sets_duration_range_and_intent() {
        // `Sandstorm.cs:118-123`: duration 28800..=86400, intent 0.4..1.4.
        for seed in 0..8i32 {
            let mut rng = crate::UnifiedRandom::new(seed);
            let mut s = Sandstorm::new();
            s.start_sandstorm(&mut rng);
            assert!(s.happening);
            assert!((SANDSTORM_DURATION_MIN..=SANDSTORM_DURATION_MAX).contains(&s.time_left));
            assert!((0.4..1.4).contains(&s.intended_severity));
        }
    }

    #[test]
    fn test_DW_1_2_has_sufficient_wind_0_6() {
        // `Sandstorm.cs:22-25`: `|wind| >= 0.6`.
        assert!(Sandstorm::has_sufficient_wind(0.6));
        assert!(Sandstorm::has_sufficient_wind(-0.6));
        assert!(Sandstorm::has_sufficient_wind(0.8));
        assert!(!Sandstorm::has_sufficient_wind(0.599));
        assert!(!Sandstorm::has_sufficient_wind(0.0));
    }

    #[test]
    fn storm_starts_from_the_roll_branch_deterministically() {
        // `Sandstorm.cs:56-69`: with wind, one `Next(64800)` roll per
        // day-rate tick, drawn from the shared `UpdateTime` stream. The seed
        // is searched so the FIRST draw of the day hits `Next(64800) == 0`,
        // making the start a property of the stream, not of luck.
        let seed = (0..2_000_000i32)
            .find(|&s| crate::UnifiedRandom::new(s).next_range(0, 64800) == 0)
            .expect("a seed whose first Next(64800) draw is 0");
        let mut s = Sandstorm::new();
        s.update_time(1, &mut crate::UnifiedRandom::new(seed), 0.8, false);
        assert!(s.happening);
        assert!((SANDSTORM_DURATION_MIN..=SANDSTORM_DURATION_MAX).contains(&s.time_left));

        // Same seed -> same outcome.
        let mut s2 = Sandstorm::new();
        s2.update_time(1, &mut crate::UnifiedRandom::new(seed), 0.8, false);
        assert_eq!(s2.happening, s.happening);
        assert_eq!(s2.time_left, s.time_left);
        assert_eq!(s2.severity.to_bits(), s.severity.to_bits());
    }

    /// W4-c40 — `Sandstorm.cs:58-59`: the start-delay denominator is
    /// `21600 * 3` pre-hardmode and `21600 * 2` in hardmode. The roll slot
    /// COUNT and position are identical (one `Next(num)` per day-rate tick,
    /// before the `Next(18000)` intention roll); only the denominator
    /// changes, so a roll that is 0 modulo 43200 but not modulo 64800 starts
    /// the hardmode storm and misses the classic one.
    ///
    /// RE-DERIVED (W4-c40 merge): the old witness assumed `day_rate = 70000`
    /// "guarantees" a start — false (≈66 % for `Next(64800)`), and seed 7
    /// misses. The seed below is searched for the split draw (the FIRST
    /// `UpdateTime` draw, `day_rate = 1`), so the assertion is about the
    /// denominator, not about luck.
    #[test]
    fn w4_c40_the_start_denominator_halves_in_hardmode() {
        // Multiples of 43200 with an odd multiplier hit the hardmode
        // denominator (43200) but leave 43200 as the remainder of 64800.
        let mut witness = None;
        for seed in 0..2_000_000i32 {
            let classic_miss =
                crate::UnifiedRandom::new(seed).next_range(0, SANDSTORM_START_DENOM_CLASSIC) != 0;
            let hard_hit =
                crate::UnifiedRandom::new(seed).next_range(0, SANDSTORM_START_DENOM_HARDMODE) == 0;
            if classic_miss && hard_hit {
                witness = Some(seed);
                break;
            }
        }
        let seed = witness.expect("a seed splitting Next(64800) from Next(43200)");
        let mut a = Sandstorm::new();
        a.update_time(1, &mut crate::UnifiedRandom::new(seed), 0.8, false);
        assert!(!a.happening, "classic Next(64800) misses at seed {seed}");
        let mut b = Sandstorm::new();
        b.update_time(1, &mut crate::UnifiedRandom::new(seed), 0.8, true);
        assert!(b.happening, "hardmode Next(43200) hits at seed {seed}");

        // Each machine stays internally deterministic per seed.
        for hard in [false, true] {
            let mut x = Sandstorm::new();
            x.update_time(70000, &mut crate::UnifiedRandom::new(7), 0.8, hard);
            let mut y = Sandstorm::new();
            y.update_time(70000, &mut crate::UnifiedRandom::new(7), 0.8, hard);
            assert_eq!(x.happening, y.happening, "hard={hard} deterministic");
            assert_eq!(x.time_left, y.time_left, "hard={hard} deterministic");
            assert_eq!(x.severity.to_bits(), y.severity.to_bits());
        }
        // The witness above ran against the production denominators (`:58-59`,
        // `21600 * 3` classic / `21600 * 2` hardmode), so a drift flips it.
        assert_eq!(SANDSTORM_START_DELAY, 21600);
        assert_eq!(SANDSTORM_START_DENOM_CLASSIC, 64800);
        assert_eq!(SANDSTORM_START_DENOM_HARDMODE, 43200);
    }

    /// W4-c40 — `Sandstorm.WorldClear` (`Sandstorm.cs:27-30`) clears ONLY
    /// `Happening`: the timeLeft/severity/intent survive (unlike
    /// `StopSandstorm`, which zeroes timeLeft and re-rolls the intent).
    #[test]
    fn w4_c40_world_clear_clears_only_happening() {
        let mut s = Sandstorm::new();
        s.happening = true;
        s.time_left = 12_345;
        s.severity = 0.7;
        s.intended_severity = 0.9;
        s.world_clear();
        assert!(!s.happening);
        assert_eq!(s.time_left, 12_345, "the timer survives");
        assert_eq!(s.severity.to_bits(), 0.7f32.to_bits());
        assert_eq!(s.intended_severity.to_bits(), 0.9f32.to_bits());
    }

    /// W4-c40 — the hardMode flag changes ONLY the start denominator: a
    /// HAPPENING storm's decay (`:42-54`) and the intention roll (`:71-74`)
    /// are hardmode-independent. Twin storms with identical state decay
    /// byte-identically under both flags (zero extra draws either way).
    #[test]
    fn w4_c40_hardmode_does_not_touch_the_decay_or_intention_slots() {
        for seed in [1i32, 99, 12345] {
            let mut classic_rng = crate::UnifiedRandom::new(seed);
            let mut hard_rng = crate::UnifiedRandom::new(seed);
            let mut classic = Sandstorm::new();
            classic.happening = true;
            classic.time_left = 50_000;
            let mut hard = Sandstorm::new();
            hard.happening = true;
            hard.time_left = 50_000;
            for _ in 0..30 {
                classic.update_time(1, &mut classic_rng, 0.7, false);
                hard.update_time(1, &mut hard_rng, 0.7, true);
                assert_eq!(classic.time_left, hard.time_left);
                assert_eq!(classic.happening, hard.happening);
                assert_eq!(classic.severity.to_bits(), hard.severity.to_bits());
                assert_eq!(
                    classic.intended_severity.to_bits(),
                    hard.intended_severity.to_bits()
                );
            }
        }
    }

    /// W4-c40 DOC-SWEEP lane 6 — `Sandstorm.ChangeSeverityIntentions`'s
    /// NOT-HAPPENING bands (`Sandstorm.cs:85-92`): a third of the rolls want
    /// to stay clear (`Next(3) == 0` → 0), the rest take a low ambient
    /// severity (`NextFloat() * 0.3`). The HAPPENING band (`:83`,
    /// `0.4 + NextFloat`) is pinned by `test_DW_1_2_start_sets_duration_range_and_intent`;
    /// the calm bands had no witness. `stop_sandstorm` (`:125-130`) clears
    /// `Happening` and re-rolls the intent, so it is the public entry into
    /// the calm branch. The replay draws the C#'s slot order on a twin
    /// `UnifiedRandom` (the `random_counter_drift_replays_the_rand_stream`
    /// convention): ONE `Next(3)` per roll, then a `NextFloat` ONLY on the
    /// ambient arm — the clear arm consumes no float.
    #[test]
    fn w4_c40_the_calm_intent_bands_replay_the_rand_stream() {
        let mut s = Sandstorm::new();
        let mut rng = crate::UnifiedRandom::new(0x5EED);
        let mut probe = crate::UnifiedRandom::new(0x5EED);
        let mut clear_rolls = 0;
        let mut ambient_rolls = 0;
        for _ in 0..400 {
            // Re-arm a running storm so `stop_sandstorm` re-rolls the intent
            // from the not-happening branch every iteration.
            s.happening = true;
            s.stop_sandstorm(&mut rng);
            assert!(!s.happening, "StopSandstorm clears Happening (:126)");
            assert_eq!(s.time_left, 0, "and zeroes TimeLeft (:127)");
            // The C#'s calm branch: `Next(3)` first, `NextFloat` only on the
            // ambient arm (`Sandstorm.cs:85-92`).
            if probe.next_range(0, 3) == 0 {
                assert_eq!(s.intended_severity, 0.0, "the clear band (:87)");
                clear_rolls += 1;
            } else {
                let expected = probe.next_float() * 0.3;
                assert_eq!(
                    s.intended_severity.to_bits(),
                    expected.to_bits(),
                    "the ambient band (:91)"
                );
                assert!(
                    (0.0..0.3).contains(&s.intended_severity),
                    "ambient severity stays below 0.3"
                );
                ambient_rolls += 1;
            }
        }
        // Both bands fire on a 400-roll run (the 1/3 clear split is not
        // degenerate), and the machine consumed exactly the probe's draws.
        assert!(clear_rolls > 0 && ambient_rolls > 0, "both calm bands fire");
        assert_eq!(rng.next_float().to_bits(), probe.next_float().to_bits());
    }

    #[test]
    fn show_sandstorm_visuals_gate() {
        // `Sandstorm.cs:132-139`.
        let mut s = Sandstorm::new();
        s.happening = true;
        assert!(s.show_sandstorm_visuals(true, true, 49));
        assert!(!s.show_sandstorm_visuals(true, true, 50)); // bgDelay < 50
        assert!(!s.show_sandstorm_visuals(true, false, 0)); // not a desert bg
        assert!(!s.show_sandstorm_visuals(false, true, 0)); // not a zone sandstorm
        s.happening = false;
        assert!(!s.show_sandstorm_visuals(true, true, 0)); // not happening
    }

    /// `Sandstorm.UpdateTime` (`Sandstorm.cs:34,76`): the `Main.netMode != 1`
    /// gate skips the whole state machine and both shared `Main.rand` rolls
    /// on a client; only `UpdateSeverity` runs, so no RNG draw is consumed.
    #[test]
    fn client_skips_the_sandstorm_state_machine_and_rng() {
        let mut s = Sandstorm::new();
        s.happening = true;
        s.time_left = 100;
        s.severity = 0.0;
        s.intended_severity = 0.5;
        let mut rng = crate::UnifiedRandom::new(7);
        let twin = crate::UnifiedRandom::new(7);
        s.update_time_for_net(60, &mut rng, 0.0, false, true);
        assert!(s.happening, "client never decays/stops (:36-55)");
        assert_eq!(s.time_left, 100);
        assert_eq!(rng, twin, "client draws no Main.rand rolls (:64,:71)");
        assert!(
            (s.severity - 0.003).abs() < 1e-6,
            "UpdateSeverity still runs (:76)"
        );

        // Non-client (`netMode != 1`) runs the state machine and consumes
        // the shared rolls.
        let mut host_rng = crate::UnifiedRandom::new(7);
        let host_twin = crate::UnifiedRandom::new(7);
        let mut host = Sandstorm::new();
        host.happening = true;
        host.time_left = 100;
        host.intended_severity = 0.5;
        host.update_time_for_net(60, &mut host_rng, 0.0, false, false);
        assert!(!host.happening, "dead-calm wind stops the storm (:47-54)");
        assert_eq!(host.time_left, 0);
        assert_ne!(host_rng, host_twin);
    }

    // --- SceneState (SceneState.cs) - DW-1.3 ---

    #[test]
    fn test_DW_1_3_move_towards_inc_dec() {
        // `SceneState.cs:519-538`.
        let state = SceneState::new();
        let mut v = 0.0;
        // `new()` resets with skipTransitions = true: the first call snaps.
        state.move_towards(&mut v, 1.0, 0.005);
        assert_eq!(v, 1.0);

        // After the first update the transitions are live.
        let mut state = SceneState::new();
        let metrics = SceneMetrics::new();
        state.update(&metrics);
        let mut v = 0.0;
        state.move_towards(&mut v, 1.0, 0.005);
        assert!((v - 0.005).abs() < 1e-7);
        state.move_towards(&mut v, 1.0, 0.005);
        assert!((v - 0.01).abs() < 1e-7);
        // Approaching from below never overshoots the target.
        let mut v = 0.999;
        state.move_towards(&mut v, 1.0, 0.005);
        assert_eq!(v, 1.0);
        // Separate inc/dec overload.
        let mut v = 2.0;
        state.move_towards_inc_dec(&mut v, 0.0, 0.02, 0.1);
        assert!((v - 1.9).abs() < 1e-6);
        // Decrement never overshoots the target.
        let mut v = 0.999;
        state.move_towards_inc_dec(&mut v, 1.0, 0.02, 0.1);
        assert_eq!(v, 1.0);
    }

    #[test]
    fn test_DW_1_3_skip_transitions_snaps_then_lives() {
        // `SceneState.cs:58` sets skipTransitions on Reset, `:65` clears it
        // after the first Update.
        let mut state = SceneState::new();
        let mut metrics = SceneMetrics::new();
        metrics.behind_backwall = true;
        state.update(&metrics);
        // The first update ran with skip=true: the backing snapped to -0.1.
        assert_eq!(state.outside_weather_effect_intensity_backing, -0.1);
        assert_eq!(state.outside_weather_effect_intensity, 0.0);
        assert!(!state.skip_transitions);
        // The second update fades at 0.005/tick from where it snapped.
        state.outside_weather_effect_intensity_backing = 0.0;
        state.update(&metrics);
        assert!((state.outside_weather_effect_intensity_backing - (-0.005)).abs() < 1e-6);
        assert!((state.outside_weather_effect_intensity - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_DW_1_3_outside_weather_backwall_fade() {
        // `SceneState.cs:175-176`.
        let mut state = SceneState::new();
        let mut metrics = SceneMetrics::new();
        state.update(&metrics); // clear skipTransitions
        metrics.behind_backwall = true;
        for _ in 0..240 {
            state.update(&metrics);
        }
        // Backing settles at -0.1; the intensity clamps to 0.
        assert!((state.outside_weather_effect_intensity_backing - (-0.1)).abs() < 1e-6);
        assert_eq!(state.outside_weather_effect_intensity, 0.0);
        metrics.behind_backwall = false;
        for _ in 0..300 {
            state.update(&metrics);
        }
        // Backing settles at 1.1; the intensity clamps to 1.
        assert!((state.outside_weather_effect_intensity_backing - 1.1).abs() < 1e-5);
        assert!((state.outside_weather_effect_intensity - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_DW_1_3_graveyard_intensity_lerp_rates() {
        // `SceneState.cs:414-418`: target = GetLerpValue(16, 36, count),
        // in at 0.02/tick, out at 0.1/tick.
        let mut state = SceneState::new();
        let mut metrics = SceneMetrics::new();
        state.update(&metrics); // clear skipTransitions

        metrics.graveyard_tile_count = thresholds::GRAVEYARD_TILE_MAX;
        state.update(&metrics);
        assert!((state.graveyard_visual_intensity - 0.02).abs() < 1e-6);

        for _ in 0..49 {
            state.update(&metrics);
        }
        assert!((state.graveyard_visual_intensity - 1.0).abs() < 1e-5);

        // Halfway target at count 26.
        metrics.graveyard_tile_count = 26;
        for _ in 0..200 {
            state.update(&metrics);
        }
        assert!((state.graveyard_visual_intensity - 0.5).abs() < 1e-5);

        // Zero graves: fades back out at 0.1/tick.
        metrics.graveyard_tile_count = 0;
        state.update(&metrics);
        assert!((state.graveyard_visual_intensity - 0.4).abs() < 1e-5);
    }

    #[test]
    fn light_decay_fades_to_one() {
        // `SceneState.cs:301-327`: targets 1/1 (shimmer and FTW terms are 0).
        let mut state = SceneState::new();
        state.air_light_decay = 0.9;
        state.solid_light_decay = 0.5;
        let metrics = SceneMetrics::new();
        state.update(&metrics); // skip=true: snap to target
        assert_eq!(state.air_light_decay, 1.0);
        assert_eq!(state.solid_light_decay, 1.0);
    }

    #[test]
    fn e1_3_ftw_light_decay_arms() {
        // `SceneState.cs:307-323`: with `Main.getGoodWorld` the targets take
        // 0.6 near NPC 245 (2000 px), else 0.88 in the temple, else 0.94 in
        // the dungeon; both air and solid. A fresh state has skip=true, so
        // `update` snaps to the target.
        fn decay(state: &mut SceneState, m: &SceneMetrics) -> (f32, f32) {
            state.skip_transitions = true;
            state.update(m);
            (state.air_light_decay, state.solid_light_decay)
        }
        let mut state = SceneState::new();
        state.for_the_worthy = true;

        let mut m = SceneMetrics::new();
        m.zone_dungeon = true;
        assert_eq!(decay(&mut state, &m), (0.94, 0.94));

        m.zone_dungeon = false;
        m.zone_lihzhard_temple = true;
        assert_eq!(decay(&mut state, &m), (0.88, 0.88));

        // NPC 245 (`WithinRangeOfNPC`, `SceneMetrics.cs:905-913`) wins over
        // the zones when within 2000 px of the scan centre.
        m.zone_lihzhard_temple = false;
        m.center = [1000.0, 1000.0];
        m.closest_npc_position[245] = [1500.0, 1000.0];
        assert_eq!(decay(&mut state, &m), (0.6, 0.6));

        // Out of range: no arm, target stays 1.
        m.closest_npc_position[245] = [4000.0, 1000.0];
        assert_eq!(decay(&mut state, &m), (1.0, 1.0));

        // Without the FTW seed the arms never run.
        state.for_the_worthy = false;
        m.closest_npc_position[245] = [1500.0, 1000.0];
        assert_eq!(decay(&mut state, &m), (1.0, 1.0));
    }

    // --- TR_ forces - DW-1.4 ---

    #[test]
    fn test_DW_1_4_parse_env_force() {
        assert_eq!(
            parse_env_force("TR_SANDSTORM=0.75"),
            Some(("SANDSTORM", 0.75))
        );
        assert_eq!(parse_env_force("TR_BLOODMOON"), Some(("BLOODMOON", 1.0)));
        assert_eq!(parse_env_force("TR_BLOODMOON="), Some(("BLOODMOON", 1.0)));
        assert_eq!(parse_env_force("TR_GRAVEYARD=1"), Some(("GRAVEYARD", 1.0)));
        // Clamped to 0..1.
        assert_eq!(parse_env_force("TR_SANDSTORM=5"), Some(("SANDSTORM", 1.0)));
        assert_eq!(parse_env_force("TR_SANDSTORM=-3"), Some(("SANDSTORM", 0.0)));
        // Junk is rejected, not defaulted.
        assert_eq!(parse_env_force("TR_SANDSTORM=abc"), None);
        assert_eq!(parse_env_force("TR_SANDSTORM=nan"), None);
        assert_eq!(parse_env_force("WRONG_X=1"), None);
        assert_eq!(parse_env_force("TR_=1"), None);
    }

    #[test]
    fn test_DW_1_4_force_pins_severity_and_graveyard() {
        // SANDSTORM: the pin lands on the storm via force_severity.
        let mut state = SceneState::new();
        assert!(state.force("SANDSTORM", 0.75));
        assert_eq!(state.forced_severity, Some(0.75));
        let mut storm = Sandstorm::new();
        storm.force_severity(state.forced_severity.unwrap());
        assert!(storm.happening);
        for _ in 0..50 {
            storm.update_severity();
        }
        assert_eq!(storm.severity, 0.75);

        // Zero severity pins "no storm".
        let mut storm = Sandstorm::new();
        storm.force_severity(0.0);
        assert!(!storm.happening);

        // GRAVEYARD: update() holds the forced value against the fade.
        let mut state = SceneState::new();
        assert!(state.force("GRAVEYARD", 0.8));
        let metrics = SceneMetrics::new();
        state.update(&metrics);
        assert!((state.graveyard_visual_intensity - 0.8).abs() < 1e-6);
        for _ in 0..10 {
            state.update(&metrics);
        }
        assert!((state.graveyard_visual_intensity - 0.8).abs() < 1e-6);

        // BLOODMOON: boolean flag.
        let mut state = SceneState::new();
        assert!(state.force("BLOODMOON", 1.0));
        assert!(state.blood_moon);
        assert!(state.force("BLOODMOON", 0.0));
        assert!(!state.blood_moon);

        // Unknown names are refused.
        let mut state = SceneState::new();
        assert!(!state.force("SOMETHINGELSE", 1.0));
    }

    #[test]
    fn reset_restores_vanilla_defaults() {
        // `SceneState.cs:49-59`.
        let state = SceneState::new();
        assert_eq!(state.air_light_decay, 1.0);
        assert_eq!(state.solid_light_decay, 1.0);
        assert_eq!(state.outside_weather_effect_intensity, 1.0);
        assert_eq!(state.outside_weather_effect_intensity_backing, 1.0);
        assert_eq!(state.graveyard_visual_intensity, 0.0);
        // `_blizzardSoundVolume = 0f` (`SceneState.cs:56`).
        assert_eq!(state.blizzard_sound_volume, 0.0);
        assert!(state.skip_transitions);
        assert!(!state.blood_moon);
    }

    #[test]
    fn get_lerp_value_matches_utils() {
        // `Utils.cs:315-343` clamped form.
        assert_eq!(get_lerp_value(16.0, 36.0, 16.0, true), 0.0);
        assert_eq!(get_lerp_value(16.0, 36.0, 36.0, true), 1.0);
        assert_eq!(get_lerp_value(16.0, 36.0, 26.0, true), 0.5);
        assert_eq!(get_lerp_value(16.0, 36.0, 0.0, true), 0.0);
        assert_eq!(get_lerp_value(16.0, 36.0, 100.0, true), 1.0);
    }

    // --- FilterBoard (Filter.cs / FilterManager.cs / SceneState.cs:357-412) ---

    #[test]
    fn test_DW_3_4_board_activate_fade_in() {
        // `FilterManager.Update` (`:111-112`): Active → Opacity += 1/sec.
        let mut board = FilterBoard::new();
        board.manage(FilterId::BloodMoon, true, false);
        assert!(board.is_active(FilterId::BloodMoon));
        assert_eq!(board.state_opacity(FilterId::BloodMoon), 0.0);
        assert_eq!(board.opacity(FilterId::BloodMoon), 0.0);
        board.update(1.0 / 60.0);
        // `Filter.Update` latched the pre-step 0 (`Filter.cs:20-24`): the
        // rendered fade trails the ramp by one frame.
        assert!((board.state_opacity(FilterId::BloodMoon) - 1.0 / 60.0).abs() < 1e-7);
        assert_eq!(board.opacity(FilterId::BloodMoon), 0.0);
        board.update(1.0 / 60.0);
        assert!((board.opacity(FilterId::BloodMoon) - 1.0 / 60.0).abs() < 1e-7);
        for _ in 0..59 {
            board.update(1.0 / 60.0);
        }
        assert!((board.state_opacity(FilterId::BloodMoon) - 1.0).abs() < 1e-5);
        // Saturation at 1: more time does not overshoot.
        board.update(0.5);
        assert_eq!(board.state_opacity(FilterId::BloodMoon), 1.0);
        assert_eq!(board.opacity(FilterId::BloodMoon), 1.0);
    }

    #[test]
    fn test_DW_3_4_board_deactivate_fade_out_and_removal() {
        // `FilterManager.Update` (`:114-115`): inactive → Opacity -= 1/sec,
        // removal once it drains (`:117-124`).
        let mut board = FilterBoard::new();
        board.manage(FilterId::BloodMoon, true, true); // snap to 1
        assert_eq!(board.state_opacity(FilterId::BloodMoon), 1.0);
        assert_eq!(board.opacity(FilterId::BloodMoon), 0.0, "skip frame latches 0");
        board.manage(FilterId::BloodMoon, false, false);
        assert!(!board.is_active(FilterId::BloodMoon));
        assert!(board.in_list(FilterId::BloodMoon), "still fading");
        board.update(0.4);
        assert!((board.state_opacity(FilterId::BloodMoon) - 0.6).abs() < 1e-6);
        assert_eq!(
            board.opacity(FilterId::BloodMoon),
            1.0,
            "rendered fade trails the ramp by one frame"
        );
        board.update(0.6);
        assert_eq!(board.state_opacity(FilterId::BloodMoon), 0.0);
        assert_eq!(board.opacity(FilterId::BloodMoon), 0.0);
        assert!(
            !board.in_list(FilterId::BloodMoon),
            "drained slots leave the list"
        );
    }

    #[test]
    fn test_DW_3_4_winner_priority_tie_activation_order() {
        // `EndCapture` applies every visible filter in list order and its
        // final pick (`winner()`) is the last visible entry over the
        // (priority, insertion)-sorted list (`FilterManager.cs:71-80,154-180`).
        let mut board = FilterBoard::new();
        // Blood moon first, graveyard the same frame later (ApplyVisuals order:
        // `:116` then `:124`) - both Medium, the later activation wins.
        board.manage(FilterId::BloodMoon, true, true);
        board.manage(FilterId::Graveyard, true, true);
        board.update(0.0); // `Filter.Update` pushes the snapped 1 (`Filter.cs:20-24`)
        assert_eq!(board.winner(), Some(FilterId::Graveyard));

        // The reverse order flips the winner.
        let mut board = FilterBoard::new();
        board.manage(FilterId::Graveyard, true, true);
        board.manage(FilterId::BloodMoon, true, true);
        board.update(0.0);
        assert_eq!(board.winner(), Some(FilterId::BloodMoon));

        // A High storm beats both Medium filters regardless of order.
        board.manage(FilterId::Sandstorm, true, true);
        board.update(0.0);
        assert_eq!(board.winner(), Some(FilterId::Sandstorm));

        // Overlays never compete (`EndCapture` walks `Filters.Scene` only).
        board.manage(FilterId::SandstormOverlay, true, true);
        assert_eq!(board.winner(), Some(FilterId::Sandstorm));

        // During fade-out a filter stays visible and keeps its list position:
        // deactivating the storm drops through to BloodMoon, the last visible
        // entry in list order (`EndCapture` applies all visible filters).
        board.manage(FilterId::Sandstorm, false, false);
        assert_eq!(board.winner(), Some(FilterId::Sandstorm), "still fading");
        board.update(1.0);
        assert_eq!(board.winner(), Some(FilterId::BloodMoon));

        // Nothing visible: no filter runs.
        let empty = FilterBoard::new();
        assert_eq!(empty.winner(), None);
    }

    #[test]
    fn winner_by_skips_zero_combined_opacity() {
        // `Filter.IsVisible` (`Filter.cs:63-70`): a later same-priority filter
        // with CombinedOpacity 0 does not shadow the earlier visible one.
        let mut board = FilterBoard::new();
        board.manage(FilterId::Graveyard, true, true);
        board.manage(FilterId::BloodMoon, true, true);
        board.update(0.0);
        // Inactive filters have a drained fade (0), as the driver reports.
        let combined = |moon: f32| {
            let board = &board;
            move |id| match id {
                FilterId::BloodMoon => moon,
                _ => board.opacity(id),
            }
        };
        assert_eq!(board.winner_by(combined(0.0)), Some(FilterId::Graveyard));
        assert_eq!(board.winner_by(combined(0.5)), Some(FilterId::BloodMoon));
        assert_eq!(board.winner_by(|_| 0.0), None);
    }

    /// `FilterManager.OnActivate` (`FilterManager.cs:66-80`): a new filter
    /// inserts after the FIRST node whose priority is >= its own, so with a
    /// higher-priority head at the front, equal Medium insertions stack in
    /// reverse activation order and `EndCapture` (`:154-180`) picks the last
    /// visible entry — the earlier activation.
    #[test]
    fn filter_list_order_inserts_after_first_higher_or_equal_node() {
        let mut board = FilterBoard::new();
        board.manage(FilterId::WaterDistortion, true, true); // VeryHigh head
        board.manage(FilterId::BloodMoon, true, true); // Medium
        board.manage(FilterId::Graveyard, true, true); // Medium
        board.update(0.0);
        // List: [WaterDistortion, Graveyard, BloodMoon] -> last visible is
        // BloodMoon, not Graveyard (the later activation).
        assert_eq!(board.winner(), Some(FilterId::BloodMoon));

        // Reactivation removes and reinserts (`:46-57`): BloodMoon moves
        // behind the head again, ahead of Graveyard.
        board.manage(FilterId::BloodMoon, false, false);
        board.manage(FilterId::BloodMoon, true, false);
        assert_eq!(board.winner(), Some(FilterId::Graveyard));
    }

    #[test]
    fn test_DW_3_4_skip_transitions_snap() {
        // `ManageSpecialBiomeVisuals`'s instant tail (`SceneState.cs:401-411`).
        let mut board = FilterBoard::new();
        board.manage(FilterId::Graveyard, true, true);
        assert_eq!(board.state_opacity(FilterId::Graveyard), 1.0);
        assert_eq!(board.opacity(FilterId::Graveyard), 0.0);
        board.manage(FilterId::Graveyard, false, true);
        assert_eq!(board.state_opacity(FilterId::Graveyard), 0.0);
        assert_eq!(board.opacity(FilterId::Graveyard), 0.0);

        // Without the snap the fade runs; the snap also applies with no edge.
        let mut board = FilterBoard::new();
        board.manage(FilterId::Graveyard, true, false);
        board.update(0.25);
        board.manage(FilterId::Graveyard, true, true); // already active, still snaps
        assert_eq!(board.state_opacity(FilterId::Graveyard), 1.0);
        board.update(0.0);
        assert_eq!(board.opacity(FilterId::Graveyard), 1.0);
    }

    #[test]
    fn test_DW_3_4_reactivation_resumes_opacity() {
        // `FilterManager.OnActivate` resets the opacity only for a filter that
        // had fully left the list (`:58-61` vs `:46-57`).
        let mut board = FilterBoard::new();
        board.manage(FilterId::BloodMoon, true, false);
        board.update(0.5);
        board.manage(FilterId::BloodMoon, false, false);
        board.update(0.25); // opacity 0.25, still fading
        board.manage(FilterId::BloodMoon, true, false);
        board.update(0.25);
        assert!((board.state_opacity(FilterId::BloodMoon) - 0.5).abs() < 1e-6);
        // `Activate` latched the preserved 0.25 (`Filter.cs:37-42`), which the
        // next `Filter.Update` pushed as the rendered `_globalOpacity`.
        assert!((board.opacity(FilterId::BloodMoon) - 0.25).abs() < 1e-6);

        // After a full drain the fade restarts from 0.
        board.manage(FilterId::BloodMoon, false, false);
        board.update(1.0);
        board.manage(FilterId::BloodMoon, true, false);
        assert_eq!(board.opacity(FilterId::BloodMoon), 0.0);
        assert_eq!(board.state_opacity(FilterId::BloodMoon), 0.0);
    }

    /// `SceneState.cs:390-400` + `OverlayManager.cs:51-88`: an overlay in
    /// FadeOut still has `Mode != Inactive`, so a returning `inZone` does not
    /// call `Activate`; the fade finishes to Opacity 0 / Inactive first, and
    /// only a later frame activates it, resetting Opacity to 0 and starting a
    /// fresh FadeIn (`OverlayManager.cs:36-39`, `SimpleOverlay.cs:48-52`).
    #[test]
    fn overlay_reactivation_waits_out_fade_out() {
        let mut board = FilterBoard::new();
        board.manage(FilterId::SandstormOverlay, true, false);
        assert_eq!(board.opacity(FilterId::SandstormOverlay), 0.0);
        board.update(0.5); // FadeIn -> 0.5
        assert!((board.opacity(FilterId::SandstormOverlay) - 0.5).abs() < 1e-6);
        board.manage(FilterId::SandstormOverlay, false, false); // Deactivate -> FadeOut
        board.update(0.25); // 0.25, still FadeOut
        // Re-entering the zone while FadeOut is ignored (no Activate, no
        // opacity reset): the fade keeps draining to 0 / Inactive.
        board.manage(FilterId::SandstormOverlay, true, false);
        board.update(0.25);
        assert_eq!(board.opacity(FilterId::SandstormOverlay), 0.0);
        assert!(!board.is_active(FilterId::SandstormOverlay));
        // Once Inactive, the next manage activates and restarts from 0.
        board.manage(FilterId::SandstormOverlay, true, false);
        assert!(board.is_active(FilterId::SandstormOverlay));
        assert_eq!(board.opacity(FilterId::SandstormOverlay), 0.0);
        board.update(0.25);
        assert!((board.opacity(FilterId::SandstormOverlay) - 0.25).abs() < 1e-6);

        // skipTransitions snaps Opacity without changing Mode (`:401-411`).
        let mut board = FilterBoard::new();
        board.manage(FilterId::BlizzardOverlay, true, true);
        assert_eq!(board.opacity(FilterId::BlizzardOverlay), 1.0);
        board.manage(FilterId::BlizzardOverlay, false, true);
        assert_eq!(board.opacity(FilterId::BlizzardOverlay), 0.0);
        board.update(0.016);
        assert!(!board.is_active(FilterId::BlizzardOverlay));
    }

    // --- StormShader (SandstormShaderData.cs / BlizzardShaderData.cs) ---

    #[test]
    fn test_DW_3_3_storm_sandstorm_direction_animation() {
        // `SandstormShaderData.Update` (`:10-23`): (-wind*20, -0.1) normalized,
        // × (2, 0.2); with wind = 0 the direction is (0, -0.2) normalized.
        let mut fx = StormShader::new();
        fx.update_sandstorm(0.0, 1.0);
        let d = fx.direction();
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        assert!((len - 0.2).abs() < 1e-6, "normalized × (2, 0.2)");
        assert!(d[0].abs() < 1e-6 && (d[1] + 0.2).abs() < 1e-6);

        // The scroll advances by direction × dt, wrapped mod 10: two 1-second
        // steps at (0, -0.2) reach -0.4.
        fx.update_sandstorm(0.0, 1.0);
        assert!((fx.texture_pos()[1] + 0.4).abs() < 1e-6);
        // A strong wind drives the horizontal component.
        let mut fx = StormShader::new();
        fx.update_sandstorm(1.0, 1.0);
        assert!(fx.direction()[0] < -1.0, "wind 1 pushes the noise left");
    }

    #[test]
    fn test_DW_3_3_storm_blizzard_wind_smoothing() {
        // `BlizzardShaderData.Update` (`:12-36`): |wind| < 0.1 clamps to ±0.1,
        // then windSpeed smooths at 0.05/0.95 from the 0.1 initializer.
        let mut fx = StormShader::new();
        fx.update_blizzard(0.0, 1.0);
        assert!((fx.wind_speed - (0.1 * 0.05 + 0.1 * 0.95)).abs() < 1e-6); // 0.1
        let mut fx = StormShader::new();
        fx.update_blizzard(1.0, 1.0);
        assert!((fx.wind_speed - (1.0 * 0.05 + 0.1 * 0.95)).abs() < 1e-6); // 0.145
        // Direction: (-windSpeed, -1) × (10, 2) normalized × (0.8, 0.6).
        let d = fx.direction();
        assert!(d[0] < 0.0 && d[1] < 0.0);
        // The scroll wraps into ±10.
        for _ in 0..6000 {
            fx.update_blizzard(1.0, 1.0);
        }
        assert!(fx.texture_pos()[0].abs() <= 10.0 && fx.texture_pos()[1].abs() <= 10.0);
    }

    // --- Parameter formulas (SceneState.cs:107-188 / BloodMoonShaderData) ---

    #[test]
    fn test_DW_3_2_graveyard_progress() {
        // `SceneState.cs:134`: Lerp(0, 0.75, intensity).
        assert_eq!(graveyard_progress(0.0), 0.0);
        assert!((graveyard_progress(0.5) - 0.375).abs() < 1e-6);
        assert_eq!(graveyard_progress(1.0), 0.75);
    }

    #[test]
    fn test_DW_3_1_blood_moon_opacity_depth_fade() {
        // `BloodMoonScreenShaderData.cs:15,24`: full above worldSurface + 50,
        // zero below rockLayer + 100, smooth in between, × 0.75.
        let surface = 100.0f64;
        let rock = 180.0f64;
        assert_eq!(blood_moon_opacity(100.0, surface, rock, false, 0.0), 0.75);
        assert_eq!(blood_moon_opacity(150.0, surface, rock, false, 0.0), 0.75); // at +50
        assert_eq!(blood_moon_opacity(280.0, surface, rock, false, 0.0), 0.0); // at rock+100
        // Midpoint: SmoothStep is a plain inverse lerp (`Utils.cs:126-129`).
        let mid = blood_moon_opacity(215.0, surface, rock, false, 0.0); // (215-150)/(280-150) = 0.5
        assert!((mid - 0.375).abs() < 1e-6);
    }

    #[test]
    fn test_DW_3_2_noir_intensity_formula() {
        // `SceneState.cs:140-156`. Structure: Lerp(Lerp(0.1, tileColorTerm,
        // surfaceLeg), 0.15, underworldLeg) — the surface leg is 1 when the
        // TileCenter sits 40+ tiles ABOVE the surface ((int)surface - Y >= 40),
        // 0 at 40 below; the underworld leg is 1 deep into the underworld.
        // Bright sky high above the surface: base = Remap(1, 0.5, 0.1, 0, 0.2)
        // = 0 (inverted range, clamped) → intensity 0.
        assert!((noir_intensity([1.0, 1.0, 1.0], 100, 60, 200) - 0.0).abs() < 1e-6);
        // Dark tiles up there read as full noir: base = 0.2.
        assert!((noir_intensity([0.1, 0.1, 0.1], 100, 60, 200) - 0.2).abs() < 1e-6);
        // Mid-brightness: GetLerpValue(0.5, 0.1, 0.3) = 0.5 → base 0.1.
        assert!((noir_intensity([0.3, 0.3, 0.3], 100, 60, 200) - 0.1).abs() < 1e-6);
        // Underground the surface leg is 0 → the floor is 0.1, rising toward
        // 0.15 with underworld depth (Y=180 is 20 above the underworld layer:
        // leg 0.25 → 0.1125).
        assert!((noir_intensity([1.0, 1.0, 1.0], 100, 180, 200) - 0.1125).abs() < 1e-6);
        // Deep underworld: the third leg saturates at 0.15.
        assert!((noir_intensity([1.0, 1.0, 1.0], 100, 240, 200) - 0.15).abs() < 1e-6);
    }

    #[test]
    fn test_DW_3_3_sandstorm_params() {
        // `SceneState.cs:177-182`.
        let (intensity, opacity) = sandstorm_foreground_params(0.8, 1.0);
        assert!((intensity - 0.4 * 0.8).abs() < 1e-6);
        let saturate = (0.8f32 * 1.5).min(1.0);
        assert!((opacity - saturate).abs() < 1e-6);
        // Severity saturates both terms.
        let (intensity, opacity) = sandstorm_foreground_params(1.0, 1.0);
        assert_eq!(intensity, 0.4);
        assert_eq!(opacity, 1.0);
        // The overlay is the complement (`:140`).
        let bg = sandstorm_background_opacity(0.8, 1.0);
        assert_eq!(bg, 0.0);
        let bg = sandstorm_background_opacity(0.8, 0.0);
        let saturate = (0.8f32 * 1.5).min(1.0);
        assert!((bg - saturate).abs() < 1e-6);
        // Behind a backwall the intensity zeroes (`ow = 0`).
        let (intensity, opacity) = sandstorm_foreground_params(0.8, 0.0);
        assert_eq!(intensity, 0.0);
        assert_eq!(opacity, 0.0);
    }

    #[test]
    fn test_DW_3_3_blizzard_params() {
        // `SceneState.cs:221-227` with the deerclops term 0.
        let (intensity, fg, bg) = blizzard_foreground_params(0.5, 1.0, 0.0);
        assert!((intensity - (1.0 * 0.4 * 1.0 * 0.9 + 0.1)).abs() < 1e-6);
        assert!((fg - 1.0).abs() < 1e-6);
        assert!((bg - 0.0).abs() < 1e-6);
        // Calm clouds halve the terms: min(1, 0.2*2) = 0.4.
        let (intensity, fg, bg) = blizzard_foreground_params(0.2, 1.0, 0.0);
        assert!((intensity - (1.0 * 0.4 * 0.4 * 0.9 + 0.1)).abs() < 1e-6);
        assert!((fg - 0.4).abs() < 1e-6);
        assert!((bg - 0.6).abs() < 1e-6);
        // Behind a backwall the foreground fades out, the background fills in.
        let (_, fg, bg) = blizzard_foreground_params(0.5, 0.0, 0.0);
        assert_eq!(fg, 0.0);
        assert_eq!(bg, 1.0);
        // Deerclops proximity (`SceneState.cs:223-224`): the smoothed effect
        // Lerps both terms toward half (0.5 → 0.75/0.25, 1.0 → 0.5/0.5).
        let (intensity, fg, bg) = blizzard_foreground_params(0.5, 1.0, 0.5);
        assert!((intensity - (0.46 * 0.75)).abs() < 1e-6);
        assert!((fg - 0.75).abs() < 1e-6);
        assert!((bg - 0.25).abs() < 1e-6);
        let (intensity, fg, bg) = blizzard_foreground_params(0.5, 1.0, 1.0);
        assert!((intensity - (0.46 * 0.5)).abs() < 1e-6);
        assert!((fg - 0.5).abs() < 1e-6);
        assert!((bg - 0.5).abs() < 1e-6);
    }

    #[test]
    fn desert_bg_variant_set_matches_surface_background_id() {
        // `SurfaceBackgroundID.cs:11`: CreateBoolSet(false, 2, 5, 13, 14).
        for style in [2, 5, 13, 14] {
            assert!(is_desert_bg_style(style));
        }
        for style in [0, 1, 4, 7, 10] {
            assert!(!is_desert_bg_style(style));
        }
    }

    #[test]
    fn noir_image_offset_is_deterministic_per_tenth_second() {
        // `SceneState.cs:149-151`: the seed is (int)(GlobalTimeWrappedHourly * 10)
        // and the offset is two .NET Framework `System.Random.NextDouble()`
        // draws cast to f32 — stable within a tenth, changing across tenths.
        let a = noir_image_offset(1.234);
        let b = noir_image_offset(1.239);
        assert_eq!(a, b);
        let c = noir_image_offset(1.301);
        assert_ne!(a, c);
        // Repeats exactly (determinism).
        assert_eq!(a, noir_image_offset(1.234));
        // Reference (x, y) from .NET Framework System.Random for seeds
        // 12 (1.25 -> 12), 13 (1.375 -> 13) and 1235 (123.5 -> 1235).
        for (t, want) in [
            (1.25f32, [0.99534702f32, 0.33834878]),
            (1.375f32, [0.51777238, 0.63176739]),
            (123.5f32, [0.92150629, 0.18931809]),
        ] {
            let got = noir_image_offset(t);
            assert!((got[0] - want[0]).abs() < 1e-6, "x at {t}: {got:?}");
            assert!((got[1] - want[1]).abs() < 1e-6, "y at {t}: {got:?}");
        }
    }

    // --- Distortion filters (phase 4) ---

    /// Shared fixture: 4200x1200 world, surface 300, rock 450.
    fn water_i(x: i32, y: i32, wind: f32, rain: f32) -> f32 {
        water_distortion_intensity((x, y), 4200, 1200, wind, rain, 300.0, 450.0)
    }

    #[test]
    fn test_DW_4_3_water_intensity_world_centre_and_edge() {
        // `SceneState.cs:159-173`: mid-world the edge term is -0.25 (clamp = 1),
        // at the world edge it is +0.25 (clamp = 0).
        assert!((water_i(2100, 300, 0.0, 0.0) - 0.75).abs() < 1e-6);
        assert!((water_i(100, 300, 0.0, 0.0) - 1.25).abs() < 1e-6);
        // Edge ramp: dist 430 -> (430-380)/100 = 0.5 -> 0.25 - 0.25 -> num4 = 1.0.
        assert!((water_i(430, 300, 0.0, 0.0) - 1.0).abs() < 1e-6);
        // The east edge mirrors the west one.
        assert!((water_i(4200 - 100, 300, 0.0, 0.0) - 1.25).abs() < 1e-6);
    }

    #[test]
    fn test_DW_4_3_water_intensity_wind_and_rain_terms() {
        // `:129`: |wind| * 1.25 + clamp(maxRaining, 0, 1) * 1.25.
        assert!((water_i(2100, 300, -0.4, 0.5) - 1.875).abs() < 1e-6);
        // maxRaining clamps at 1 (`MathHelper.Clamp(maxRaining, 0, 1)`).
        assert!((water_i(2100, 300, 0.0, 3.0) - water_i(2100, 300, 0.0, 1.0)).abs() < 1e-6);
        // The final clamp caps at 2.5.
        assert_eq!(water_i(100, 300, 1.2, 1.0), 2.5);
    }

    #[test]
    fn test_DW_4_3_water_intensity_depth_and_underworld_layers() {
        // `:130-131`: num5 fades the wind/rain/edge terms out over the first
        // third of surface..rock, leaving the flat 0.75 term.
        assert!((water_i(100, 325, 0.0, 0.0) - 1.0).abs() < 1e-5);
        assert!((water_i(100, 350, 0.0, 0.0) - 0.75).abs() < 1e-5);
        // Above the surface num5 stays 1 (clamp of a negative depth).
        assert!((water_i(100, 100, 0.0, 0.0) - 1.25).abs() < 1e-6);
        // Underworld ramp: +0.9 at maxTilesY - 200 and below.
        assert!((water_i(2100, 900, 0.0, 0.0) - 1.35).abs() < 1e-5);
        assert!((water_i(2100, 1000, 0.0, 0.0) - 1.65).abs() < 1e-5);
        assert!((water_i(2100, 1150, 0.0, 0.0) - 1.65).abs() < 1e-5);
    }

    #[test]
    fn test_DW_4_3_water_distortion_gate_and_progress_clock() {
        // `SceneState.cs:129`: WaveQuality > 0.
        assert!(!water_distortion_active(0));
        assert!(water_distortion_active(1));
        assert!(water_distortion_active(3));
        // `WaterShaderData.cs:121-122`.
        let mut shader = WaterShader::new();
        assert_eq!((shader.progress, shader.intensity), (0.0, 1.0));
        shader.update(1.0);
        assert!((shader.progress - 0.75).abs() < 1e-6);
        shader.intensity = 2.0;
        shader.update(0.5);
        assert!((shader.progress - 1.5).abs() < 1e-6);
        shader.progress = 86399.9;
        shader.update(1.0);
        assert!(shader.progress < 2.0, "wraps at 86400");
    }

    #[test]
    fn test_DW_4_1_heat_zone_flags_and_activation() {
        // `SceneState.cs:103-104`: flag2 = Y > maxTilesY - 320; flag3 = above the
        // surface desert without rain/sandstorm.
        assert_eq!(
            heat_zone_flags(881, 1200, 300.0, false, false, false),
            (true, false)
        );
        assert_eq!(
            heat_zone_flags(880, 1200, 300.0, false, false, false),
            (false, false),
            "strictly greater"
        );
        assert_eq!(
            heat_zone_flags(299, 1200, 300.0, true, false, false),
            (false, true)
        );
        assert_eq!(
            heat_zone_flags(300, 1200, 300.0, true, false, false),
            (false, false),
            "Y < worldSurface is strict"
        );
        assert_eq!(
            heat_zone_flags(299, 1200, 300.0, true, true, false),
            (false, false),
            "rain cancels the desert flag"
        );
        assert_eq!(
            heat_zone_flags(299, 1200, 300.0, true, false, true),
            (false, false),
            "sandstorm cancels the desert flag"
        );
        // `:98-99`: the user toggle gates everything.
        assert!(heat_distortion_active(true, true, false, 0));
        assert!(heat_distortion_active(true, false, true, 0));
        assert!(heat_distortion_active(true, false, false, 1), "sun scorch");
        assert!(!heat_distortion_active(true, false, false, 0));
        assert!(!heat_distortion_active(false, true, true, 99));
    }

    #[test]
    fn test_DW_4_1_heat_intensity_branches() {
        let white = [1.0; 3];
        let h = 1200;
        let heat =
            |sc, uw, de, y, ow, ca, tc| heat_distortion_intensity(sc, uw, de, y, h, ow, ca, tc);
        // Underworld: min(1, (Y - (H-320)) / 120) * 2.
        assert!((heat(0, true, false, 880 + 60, 1.0, 0.0, white) - 1.0).abs() < 1e-6);
        assert!((heat(0, true, false, 880 + 120, 1.0, 0.0, white) - 2.0).abs() < 1e-6);
        assert!((heat(0, true, false, 1190, 1.0, 0.0, white) - 2.0).abs() < 1e-6);
        // Desert surface: weather fade * 4 * max(0, 0.5 - cloudAlpha) * brightness.
        assert!((heat(0, false, true, 250, 1.0, 0.0, [0.8; 3]) - 1.6).abs() < 1e-6);
        assert_eq!(heat(0, false, true, 250, 1.0, 0.5, white), 0.0);
        assert_eq!(heat(0, false, true, 250, 0.0, 0.0, white), 0.0);
        // The underworld branch wins over the desert branch (`else if`).
        assert!((heat(0, true, true, 880 + 60, 1.0, 0.0, white) - 1.0).abs() < 1e-6);
        // Sun scorch: lerp(0, 300, counter) * 4, max-merged with the zone term.
        assert!((heat(150, false, false, 250, 1.0, 0.0, white) - 2.0).abs() < 1e-6);
        assert!((heat(600, false, false, 250, 1.0, 0.0, white) - 4.0).abs() < 1e-6);
        assert!((heat(75, true, false, 880 + 120, 1.0, 0.0, white) - 2.0).abs() < 1e-6);
        assert_eq!(heat(0, false, false, 250, 1.0, 0.0, white), 0.0);
    }

    #[test]
    fn test_DW_4_1_distortion_ids_stay_out_of_the_winner_pool() {
        // Priorities `ScreenEffectInitializer.cs:40-41`.
        assert_eq!(FilterId::HeatDistortion.priority(), EffectPriority::Low);
        assert_eq!(
            FilterId::WaterDistortion.priority(),
            EffectPriority::VeryHigh
        );
        assert_eq!(FilterId::HeatDistortion.name(), "HeatDistortion");
        assert_eq!(FilterId::WaterDistortion.name(), "WaterDistortion");
        for id in FilterId::DISTORTIONS {
            assert!(!FilterId::FILTERS.contains(&id));
            assert!(FilterId::ALL.contains(&id));
            assert!(!id.is_overlay());
        }
        // A VeryHigh water slot never steals the tint winner.
        let mut board = FilterBoard::new();
        board.manage(FilterId::WaterDistortion, true, true);
        assert_eq!(board.winner(), None);
        board.manage(FilterId::BloodMoon, true, true);
        board.update(0.0); // `Filter.Update` pushes the snapped 1 (`Filter.cs:20-24`)
        assert_eq!(board.winner(), Some(FilterId::BloodMoon));
        assert!(board.is_visible(FilterId::WaterDistortion));
    }

    #[test]
    fn test_DW_4_1_hidden_filter_is_not_visible() {
        // `Filter.IsVisible` (`Filter.cs:63-70`); HeatDistortion hides itself at 0.
        let mut board = FilterBoard::new();
        board.manage(FilterId::HeatDistortion, true, true);
        board.update(0.0); // `Filter.Update` pushes the snapped 1 (`Filter.cs:20-24`)
        assert!(board.is_visible(FilterId::HeatDistortion));
        board.set_hidden(FilterId::HeatDistortion, true);
        assert!(!board.is_visible(FilterId::HeatDistortion));
        assert!(
            board.is_active(FilterId::HeatDistortion),
            "hidden != inactive"
        );
        board.set_hidden(FilterId::HeatDistortion, false);
        assert!(board.is_visible(FilterId::HeatDistortion));
        // A hidden tint filter drops out of the winner pick too.
        board.manage(FilterId::BloodMoon, true, true);
        board.set_hidden(FilterId::BloodMoon, true);
        assert_eq!(board.winner(), None);
    }
    // --- biome zones for the ambience gates (SceneMetrics.cs:678-698) ---

    #[test]
    fn corruption_crimson_hallow_jungle_thresholds_bound_their_zones() {
        // Thresholds: corruption/crimson 300, hallow 125, jungle 140
        // (`SceneMetrics.cs:26,34,38`).
        let cases: [(u16, u16, i32, &str); 4] = [
            (23, 0, 300, "corrupt"),  // ebonstone
            (199, 0, 300, "crimson"), // crimstone
            (109, 0, 125, "hallow"),  // hallowed grass
            (60, 0, 140, "jungle"),   // jungle grass
        ];
        for &(id, _, threshold, name) in &cases {
            // One tile short: no zone.
            let mut m = metrics_with_counts(&[(id, (threshold - 1) as u32)]);
            m.tile_center = (100, 100);
            m.aggregate_tile_counts();
            m.calculate_zones(300.0, 1000, 135.0, 4200, 400, false, false);
            let zone = match name {
                "corrupt" => m.zone_corrupt,
                "crimson" => m.zone_crimson,
                "hallow" => m.zone_hallow,
                _ => m.zone_jungle,
            };
            assert!(!zone, "{name} below threshold");

            // Exactly at the threshold: zone on.
            let mut m = metrics_with_counts(&[(id, threshold as u32)]);
            m.tile_center = (100, 100);
            m.aggregate_tile_counts();
            m.calculate_zones(300.0, 1000, 135.0, 4200, 400, false, false);
            let zone = match name {
                "corrupt" => m.zone_corrupt,
                "crimson" => m.zone_crimson,
                "hallow" => m.zone_hallow,
                _ => m.zone_jungle,
            };
            assert!(zone, "{name} at threshold");
        }
    }

    #[test]
    fn jungle_needs_the_overworld_and_sunflowers_suppress_evil() {
        // `ZoneJungle = EnoughTilesForJungle && !ZoneUnderworldHeight`
        // (`SceneMetrics.cs:681`): the same count in the underworld is not a
        // jungle (UnderworldLayer = maxTilesY - 200 -> 1000 here).
        let mut m = metrics_with_counts(&[(60, 140)]);
        m.tile_center = (100, 1001);
        m.aggregate_tile_counts();
        m.calculate_zones(300.0, 1000, 135.0, 4200, 400, false, false);
        assert!(!m.zone_jungle);

        // Sunflowers count as -10 evil tiles each (`SceneMetrics.cs:588,613`),
        // so 31 sunflowers cancel 300 ebonstone... 31 * -10 = -310: exactly
        // one tile short stays short, one more cancels the zone entirely.
        let mut m = metrics_with_counts(&[(23, 300), (27, 31)]);
        m.tile_center = (100, 100);
        m.aggregate_tile_counts();
        assert_eq!(m.evil_tile_count, 0); // 300 - 310 clamped to 0
        m.calculate_zones(300.0, 1000, 135.0, 4200, 400, false, false);
        assert!(!m.zone_corrupt);
    }

    #[test]
    fn holy_and_evil_cancel_each_other_before_the_thresholds() {
        // The cross-subtraction (`SceneMetrics.cs:648-652`): holy loses to both
        // evil and blood, evil/blood each lose to the *pre-subtraction* holy.
        // 200 holy + 250 evil: holy -> 0, evil -> 50 (< 300: no zone).
        let mut m = metrics_with_counts(&[(109, 200), (23, 250)]);
        m.tile_center = (100, 100);
        m.aggregate_tile_counts();
        assert_eq!(m.holy_tile_count, 0);
        assert_eq!(m.evil_tile_count, 50);
        m.calculate_zones(300.0, 1000, 135.0, 4200, 400, false, false);
        assert!(!m.zone_hallow);
        assert!(!m.zone_corrupt);
    }

    #[test]
    fn zone_beach_follows_ocean_depths() {
        // `ZoneBeach = WorldGen.oceanDepths(TileCenter)` (`SceneMetrics.cs:698`):
        // inside the 380-tile edge bands above oceanLevel, else false.
        let mut m = SceneMetrics::new();
        m.tile_center = (100, 50); // x < 380, y <= oceanLevel
        m.aggregate_tile_counts();
        m.calculate_zones(300.0, 1000, 135.0, 4200, 400, false, false);
        assert!(m.zone_beach);

        let mut m = SceneMetrics::new();
        m.tile_center = (2000, 50); // mid-world
        m.aggregate_tile_counts();
        m.calculate_zones(300.0, 1000, 135.0, 4200, 400, false, false);
        assert!(!m.zone_beach);
    }

    /// `SceneState.UpdateShimmer` (`SceneState.cs:329-355`): the zone ramps
    /// the alpha at 0.025/tick, the darken follows past 0.5; losing the zone
    /// decays the darken first, then (after the 4-tick delay) the alpha.
    #[test]
    fn shimmer_ramps_follow_the_zone() {
        let mut m = SceneMetrics::new();
        m.shimmer_tile_count = thresholds::SHIMMER_TILE;
        m.underground_for_shimmering = true;
        m.zone_shimmer = true;
        let mut st = SceneState::new();
        for _ in 0..40 {
            st.update(&m);
        }
        assert!(
            st.shimmer_alpha >= 0.99,
            "alpha ramps in: {}",
            st.shimmer_alpha
        );
        assert!(
            st.shimmer_darken > 0.9,
            "darken follows: {}",
            st.shimmer_darken
        );

        // The zone off: the darken decays at 0.05/tick while the delay holds
        // the alpha; the alpha decays after the delay drains.
        m.zone_shimmer = false;
        for _ in 0..20 {
            st.update(&m);
        }
        assert!(
            st.shimmer_darken < 0.05,
            "darken decays: {}",
            st.shimmer_darken
        );
        assert!(
            st.shimmer_alpha > 0.9,
            "alpha held by the delay: {}",
            st.shimmer_alpha
        );
        for _ in 0..60 {
            st.update(&m);
        }
        assert!(
            st.shimmer_alpha < 0.05,
            "alpha decays after the delay: {}",
            st.shimmer_alpha
        );
    }

    /// The zone needs the depth window (`SceneMetrics.cs:711`): the count
    /// alone is not enough above `worldSurface + 84`.
    #[test]
    fn shimmer_zone_needs_the_depth_window() {
        let mut m = SceneMetrics::new();
        m.shimmer_tile_count = thresholds::SHIMMER_TILE;
        m.tile_center = (500, 100); // above the surface+84 line
        m.calculate_zones(200.0, 1000, 135.0, 4200, 1200, false, false);
        assert!(!m.zone_shimmer, "too shallow");
        m.tile_center = (500, 400); // 200+84 < 400 < 1200-396
        m.calculate_zones(200.0, 1000, 135.0, 4200, 1200, false, false);
        assert!(m.zone_shimmer, "in the window");
    }

    /// W4-e19 aether arm — the monolith terms (`SceneState.cs:331-335`):
    /// state 1 (the placed Shimmer Monolith's ON row, tile 658 frameY/54)
    /// ramps the alpha WITHOUT the zone; state 2 (the OFF toggle) suppresses
    /// every term, even inside the zone.
    #[test]
    fn w4_e19_the_shimmer_monolith_states_gate_the_ramp() {
        let mut m = SceneMetrics::new();
        m.shimmer_monolith_state = 1;
        let mut st = SceneState::new();
        for _ in 0..40 {
            st.update(&m);
        }
        assert!(st.shimmer_alpha >= 0.99, "state 1 ramps: {}", st.shimmer_alpha);
        // State 2 wins over the zone (`:332-335`).
        m.zone_shimmer = true;
        m.underground_for_shimmering = true;
        m.shimmer_monolith_state = 2;
        for _ in 0..80 {
            st.update(&m);
        }
        assert!(st.shimmer_alpha < 0.05, "state 2 forces off: {}", st.shimmer_alpha);
        // State 0 (no monolith) keeps the zone trigger.
        m.shimmer_monolith_state = 0;
        for _ in 0..40 {
            st.update(&m);
        }
        assert!(st.shimmer_alpha >= 0.99, "the zone alone ramps: {}", st.shimmer_alpha);
    }

    /// `SceneState.cs:331`: the `PerspectivePlayer.shimmerMonolithShader` OR
    /// term (the worn Shimmer Monolith 5347) triggers the ramps on its own;
    /// state 2 still suppresses it.
    #[test]
    fn shimmer_monolith_shader_triggers_the_ramps() {
        let mut m = SceneMetrics::new();
        m.shimmer_monolith_shader = true;
        let mut st = SceneState::new();
        for _ in 0..40 {
            st.update(&m);
        }
        assert!(st.shimmer_alpha >= 0.99, "the worn 5347 shader ramps: {}", st.shimmer_alpha);
        m.shimmer_monolith_state = 2;
        for _ in 0..80 {
            st.update(&m);
        }
        assert!(st.shimmer_alpha < 0.05, "the off frame still suppresses: {}", st.shimmer_alpha);
    }

    /// `MoonlordDeathDrama.cs:252-259`: `if (light > 1f) light = 1f;` leaves a
    /// NaN unchanged (fails `<` too); `f32::min(1.0)` would turn it into 1.0.
    #[test]
    fn request_light_nan_leaves_the_request_unchanged() {
        let mut st = SceneState::new();
        st.request_light(f32::NAN, [1.0, 2.0]);
        assert_eq!(st.moonlord_requested_light, 0.0, "NaN does not raise the request");
        st.request_light(2.0, [1.0, 2.0]);
        assert_eq!(st.moonlord_requested_light, 1.0, "> 1 clamps to 1");
        assert_eq!(st.moonlord_light_sources.len(), 2, "the spot still registers");
    }

    /// `SceneState.cs:420-517`: the RGB peripheral probe's last-row-wins tier
    /// ladder (AnyNPCs, the overworld invasion rows and DD2Event.Ongoing).
    #[test]
    fn rgb_periheral_probe_follows_the_csharp_ladder() {
        let mut st = SceneState::new();
        let m = SceneMetrics::new();
        st.update(&m);
        assert_eq!(st.highest_tier_boss_or_event, 0);
        // Two rows present: the later row (13) wins over 4.
        let mut m = SceneMetrics::new();
        m.closest_npc_position[4] = [10.0, 10.0];
        st.update(&m);
        assert_eq!(st.highest_tier_boss_or_event, 4);
        m.closest_npc_position[13] = [10.0, 10.0];
        st.update(&m);
        assert_eq!(st.highest_tier_boss_or_event, 13);
        // A goblin invasion only counts at overworld height.
        let mut inv = SceneMetrics::new();
        inv.closest_npc_position[50] = [10.0, 10.0];
        inv.invasion_type = 1;
        st.update(&inv);
        assert_eq!(st.highest_tier_boss_or_event, 50, "underground: invasion ignored");
        inv.zone_overworld_height = true;
        st.update(&inv);
        assert_eq!(st.highest_tier_boss_or_event, -1);
        // DD2Event.Ongoing (-6) sits after 668 and before the 439 row.
        let mut dd2 = SceneMetrics::new();
        dd2.dd2_event_ongoing = true;
        st.update(&dd2);
        assert_eq!(st.highest_tier_boss_or_event, -6);
        dd2.closest_npc_position[439] = [10.0, 10.0];
        st.update(&dd2);
        assert_eq!(st.highest_tier_boss_or_event, 439);
        // Deerclops (668) needs the hostile flag and sits before the DD2 row.
        let mut d = SceneMetrics::new();
        d.closest_npc_position[668] = [10.0, 10.0];
        st.update(&d);
        assert_eq!(st.highest_tier_boss_or_event, 0, "non-hostile 668 does not count");
        d.deerclops_hostile = true;
        st.update(&d);
        assert_eq!(st.highest_tier_boss_or_event, 668);
    }

    /// A06-0096 / `SepiaScreenShaderData.cs:26-34`: `Main.starGame` overrides
    /// the daylight powers with `(float)Main.starGameMath() - 1f`
    /// (`1 + min(starsHit/200, 1)`, `Main.cs:64548-64560`) and skips the
    /// night moon/blood arms (`if ... else if`).
    #[test]
    fn a06_0096_sepia_star_game_override() {
        // Surface (num == 1), no cloud, midday (world_time 27000 of 54000):
        // ordinary day: nightlight 0, daylight 1 -> intensity 1.2, progress 0.3.
        let day = sepia_shader_params(50.0, 100.0, 0.0, true, 27000.0, 0, false, false, 0);
        assert!((day.1 - 1.2).abs() < 1e-6, "day intensity {}", day.1);
        assert!((day.2 - 0.3).abs() < 1e-6, "day progress {}", day.2);
        // starGame, 0 hits: num3 = 0 -> daylight 1, dawn 1: intensity 1.2,
        // progress 0.3, color = dawn light (value3) since dawnPower = 1.
        let star0 = sepia_shader_params(50.0, 100.0, 0.0, true, 27000.0, 0, false, true, 0);
        assert!((star0.1 - 1.2).abs() < 1e-6, "star0 intensity {}", star0.1);
        assert!((star0.2 - 0.3).abs() < 1e-6, "star0 progress {}", star0.2);
        for (c, v) in star0.0.iter().zip([0.0f32, -0.03, 0.15]) {
            assert!((c - v).abs() < 1e-6, "star0 color {c} != {v}");
        }
        // starGame, 100 hits: num3 = 0.5 -> intensity 1.4 - 0.5*0.2 = 1.3,
        // num2 = 0.5*0.13 = 0.065, progress 0.3 - 0.065*0.5 = 0.2675;
        // value stays the base vector (moonPower 0.5 lerps vector -> vector)
        // then dawnPower 0.5 lerps it half-way to value3 (0,-0.03,0.15).
        let star = sepia_shader_params(50.0, 100.0, 0.0, true, 27000.0, 0, false, true, 100);
        assert!((star.1 - 1.3).abs() < 1e-6, "star intensity {}", star.1);
        assert!((star.2 - 0.2675).abs() < 1e-6, "star progress {}", star.2);
        for (c, v) in star.0.iter().zip([0.0955f32, -0.042, -0.0355]) {
            assert!((c - v).abs() < 1e-6, "star color {c} != {v}");
        }
        // starsHit >= 200 clamps num3 = 1 -> intensity 1.4, progress 0.17.
        let max = sepia_shader_params(50.0, 100.0, 0.0, true, 27000.0, 0, false, true, 250);
        assert!((max.1 - 1.4).abs() < 1e-6, "max intensity {}", max.1);
        assert!((max.2 - 0.17).abs() < 1e-6, "max progress {}", max.2);
        // Night + full moon + blood moon: the starGame arm is if/else-if, so
        // the blood-moon colour (0.2,-0.1,-0.221) and num2=0.2 never apply.
        let star_night =
            sepia_shader_params(50.0, 100.0, 0.0, false, 0.0, 0, true, true, 200);
        assert!((star_night.1 - 1.4).abs() < 1e-6);
        assert!((star_night.2 - 0.17).abs() < 1e-6, "star night progress {}", star_night.2);
        for (c, v) in star_night.0.iter().zip([0.191f32, -0.054, -0.221]) {
            assert!((c - v).abs() < 1e-6, "moon/blood arms skipped: {c} != {v}");
        }
        // Without starGame the same night rides the blood-moon arm:
        // num2 = 0.2 -> progress 0.1, value = blood moon tint.
        let night = sepia_shader_params(50.0, 100.0, 0.0, false, 0.0, 0, true, false, 200);
        assert!((night.1 - 1.4).abs() < 1e-6, "night intensity {}", night.1);
        assert!((night.2 - 0.1).abs() < 1e-6, "night progress {}", night.2);
    }
}

/// The S1-E-16 screen effects (`ScreenObstruction.cs`, `ScreenDarkness.cs`,
/// `MoonlordDeathDrama.cs`, `DangerousDungeonCurse.cs`).
#[cfg(test)]
mod s1_e_16_screen_effect_tests {
    use super::*;

    fn metrics_with_curse(needed: i32, safely: i32) -> SceneMetrics {
        let mut m = SceneMetrics::new();
        m.curse_progress_needed = needed;
        m.curse_progress_safely = safely;
        m
    }

    /// `ScreenObstruction.cs:19-30`: the tier gap sets `0.4 * gap` clamped to
    /// `0.9`, at the slow `0.01` rate.
    #[test]
    fn the_unbreakable_wall_obstruction_scales_with_the_curse_gap() {
        let mut st = SceneState::new();
        st.skip_transitions = false;
        let mut m = metrics_with_curse(curse_tiers::DUNGEON, curse_tiers::EARLY_GAME);
        m.inside_unbreakable_walls = true;
        st.update_screen_obstruction(&m);
        // 0.4 * 3 = 1.2 -> clamped to 0.9, one 0.01 step.
        assert!((st.screen_obstruction - 0.01).abs() < 1e-6);
        assert_eq!(st.obstruction_last_speed, 0.01);
    }

    /// A tier gap of 0 means no obstruction at all (`:21`).
    #[test]
    fn a_matched_curse_tier_does_not_obstruct() {
        let mut st = SceneState::new();
        st.skip_transitions = false;
        let mut m = metrics_with_curse(curse_tiers::HALLOW, curse_tiers::HALLOW);
        m.inside_unbreakable_walls = true;
        st.update_screen_obstruction(&m);
        assert_eq!(st.screen_obstruction, 0.0);
    }

    /// `:32-35`: the Obstructed buff overrides the wall arm at `0.95` / `0.3`.
    #[test]
    fn the_headcovered_buff_wins_over_the_wall_scan() {
        let mut st = SceneState::new();
        st.skip_transitions = false;
        let mut m = metrics_with_curse(curse_tiers::TEMPLE, curse_tiers::EARLY_GAME);
        m.inside_unbreakable_walls = true;
        m.headcovered = true;
        st.update_screen_obstruction(&m);
        assert!((st.screen_obstruction - 0.3).abs() < 1e-6);
        assert_eq!(st.obstruction_last_speed, 0.3);
    }

    /// `:37-44`: a fade-out reuses the speed the last non-zero frame used, so
    /// the wash drains at 0.3 and not the default 0.1.
    #[test]
    fn the_fade_out_keeps_the_last_frames_speed() {
        let mut st = SceneState::new();
        st.skip_transitions = false;
        let mut m = SceneMetrics::new();
        m.headcovered = true;
        st.update_screen_obstruction(&m);
        assert_eq!(st.obstruction_last_speed, 0.3);
        m.headcovered = false;
        st.update_screen_obstruction(&m);
        // 0.3 - 0.3 = 0 exactly, i.e. the whole step came from `lastSpeed`.
        assert_eq!(st.screen_obstruction, 0.0);
    }

    /// `ScreenDarkness.cs:25-31`: the Wall of Flesh arm ramps its abandonment
    /// `localAI[1]` by `Remap(dist, 2000, 3000, 1, 0)` at rate 1.
    #[test]
    fn the_wall_of_flesh_darkens_by_distance_and_abandonment() {
        let mut st = SceneState::new();
        st.skip_transitions = false;
        let mut m = SceneMetrics::new();
        m.center = [0.0, 0.0];
        m.screen_darkness_npcs = vec![ScreenDarknessNpc {
            npc_type: 113,
            center: [2500.0, 0.0],
            ai0: 0.0,
            ai2: 0.0,
            local_ai1: 1.0,
        }];
        st.update_screen_darkness(&m);
        // Halfway between 2000 and 3000 -> 0.5, applied at rate 1.
        assert!((st.screen_darkness - 0.5).abs() < 1e-6);
        assert_eq!(st.screen_darkness_front, [0.0, 0.0, 0.0, 1.0]);
    }

    /// `:19-24`: Duke Fishron's phase 3 sets the navy front colour at the slow
    /// `0.03` rate; the `new Color(0,0,120) * 0.3f` bytes are 36 / 76.
    #[test]
    fn the_duke_fishron_phase_three_uses_the_navy_front() {
        let mut st = SceneState::new();
        st.skip_transitions = false;
        let mut m = SceneMetrics::new();
        m.screen_darkness_npcs = vec![ScreenDarknessNpc {
            npc_type: 370,
            center: [100.0, 0.0],
            ai0: 10.0,
            ai2: 0.0,
            local_ai1: 0.0,
        }];
        st.update_screen_darkness(&m);
        assert!((st.screen_darkness - 0.03).abs() < 1e-6);
        assert!((st.screen_darkness_front[2] - 36.0 / 255.0).abs() < 1e-6);
        assert!((st.screen_darkness_front[3] - 76.0 / 255.0).abs() < 1e-6);
    }

    /// `:19`: phase 9 needs `ai[2] > 120`, and anything past 3000 px is out.
    #[test]
    fn the_duke_phase_nine_needs_the_timer_and_the_range() {
        let mut st = SceneState::new();
        st.skip_transitions = false;
        let mut m = SceneMetrics::new();
        m.screen_darkness_npcs = vec![ScreenDarknessNpc {
            npc_type: 370,
            center: [0.0, 0.0],
            ai0: 9.0,
            ai2: 121.0,
            local_ai1: 0.0,
        }];
        st.update_screen_darkness(&m);
        assert!(st.screen_darkness > 0.0, "phase 9 + timer darkens");
        let mut st = SceneState::new();
        st.skip_transitions = false;
        m.screen_darkness_npcs[0].ai2 = 120.0;
        st.update_screen_darkness(&m);
        assert_eq!(st.screen_darkness, 0.0, "timer at exactly 120 is out");
    }

    /// `MoonlordDeathDrama.cs:47-53`: gravity 0.3, the rotating drag 0.99, the
    /// velocity step.
    #[test]
    fn a_moonlord_piece_falls_and_spins_down() {
        let mut p = MoonlordPiece {
            sheet: "Misc/MoonExplosion/Head",
            position: [1000.0, 1000.0],
            velocity: [1.0, -2.0],
            origin: [138.0, 185.0],
            rotation: 0.0,
            rotation_velocity: 0.1,
        };
        p.update();
        assert_eq!(p.velocity, [1.0, -1.7]);
        assert_eq!(p.position, [1001.0, 998.3]);
        assert!((p.rotation - 0.1).abs() < 1e-6);
        assert!((p.rotation_velocity - 0.099).abs() < 1e-6);
    }

    /// `:29-31`: off the bottom, left of 480 px, or past `maxTilesX*16 - 480`.
    #[test]
    fn a_moonlord_piece_dies_at_the_world_edges() {
        let mut p = MoonlordPiece {
            sheet: "Misc/MoonExplosion/Torso",
            position: [1000.0, 1000.0],
            velocity: [0.0, 0.0],
            origin: [0.0, 0.0],
            rotation: 0.0,
            rotation_velocity: 0.0,
        };
        assert!(!p.dead(4200, 1200));
        p.position[1] = 1200.0 * 16.0 - 481.0;
        assert!(!p.dead(4200, 1200), "just inside the floor");
        p.position[1] = 1200.0 * 16.0 - 480.0;
        assert!(!p.dead(4200, 1200), "exactly on the floor is alive");
        p.position[1] = 1200.0 * 16.0 - 479.0;
        assert!(p.dead(4200, 1200), "one pixel past it is dead");
        p.position = [479.0, 1000.0];
        assert!(p.dead(4200, 1200));
        p.position = [4200.0 * 16.0 - 480.0, 1000.0];
        assert!(p.dead(4200, 1200));
    }

    /// `:101-111`: the blast also dies once the 7 frames are spent.
    #[test]
    fn a_moonlord_blast_dies_after_seven_frames() {
        let mut b = MoonlordExplosion {
            position: [1000.0, 1000.0],
            frame_counter: 0,
            frame_speed: 3,
        };
        for _ in 0..20 {
            b.update();
        }
        assert_eq!(b.frame_counter, 20);
        assert!(!b.dead(4200, 1200), "20 < 3 * 7");
        assert_eq!(b.frame_index(), 6, "20 / 3 = 6, the last live frame");
        b.frame_counter = 21;
        assert!(b.dead(4200, 1200));
        // C# `:128` divides with no clamp: 21 / 3 = 7, outside the 7 frames
        // 0..6 — the blast is already dead (`:109`) and never drawn.
        assert_eq!(b.frame_index(), 7, "21 / 3 = 7 (dead, never drawn)");
    }

    /// `:231-242`: four pieces, each from one `NextFloat` direction and one
    /// angular draw (angle then angular = 8 draws), seeded by `DramaSeed`,
    /// with the C# origins, spawn offsets and speed scales.
    #[test]
    fn throwing_the_pieces_consumes_eight_draws_and_spawns_four() {
        let mut st = SceneState::new();
        let core = [5000.0f32, 5000.0];
        st.throw_pieces(core, 1234);
        assert_eq!(st.moonlord_pieces.len(), 4);
        // Reference stream: the 8 draws in C# order (per part: direction
        // angle, then angular velocity) off a fresh UnifiedRandom(1234).
        let mut r = crate::UnifiedRandom::new(1234);
        // (sheet, origin `:235-241`, offset from the core, speed scale)
        let parts: [(&str, [f32; 2], [f32; 2], f32); 4] = [
            ("Misc/MoonExplosion/Spine", [64.0, 150.0], [0.0, 50.0], 6.0),
            ("Misc/MoonExplosion/Shoulder", [40.0, 120.0], [50.0, -120.0], 10.0),
            ("Misc/MoonExplosion/Torso", [192.0, 252.0], [0.0, 0.0], 8.0),
            ("Misc/MoonExplosion/Head", [138.0, 185.0], [0.0, -200.0], 12.0),
        ];
        for (p, (sheet, origin, offset, speed)) in st.moonlord_pieces.iter().zip(parts) {
            let a = r.next_float() * (std::f32::consts::PI / 2.0) - std::f32::consts::PI / 4.0
                + std::f32::consts::PI;
            let want_v = [-a.sin() * speed, a.cos() * speed];
            let want_angular = r.next_float() * 0.1 - 0.05;
            assert_eq!(p.sheet, sheet);
            assert_eq!(p.origin, origin, "{sheet} origin");
            assert_eq!(p.position, [core[0] + offset[0], core[1] + offset[1]], "{sheet} offset");
            assert!(
                (p.velocity[0] - want_v[0]).abs() < 1e-4 && (p.velocity[1] - want_v[1]).abs() < 1e-4,
                "{sheet} velocity {:?} != {want_v:?} (draw order angle -> angular)",
                p.velocity
            );
            assert!(
                (p.rotation_velocity - want_angular).abs() < 1e-6,
                "{sheet} angular {} != {want_angular}",
                p.rotation_velocity
            );
        }
        // Determinism: the same seed reproduces the same four pieces.
        let mut st2 = SceneState::new();
        st2.throw_pieces(core, 1234);
        assert_eq!(st.moonlord_pieces, st2.moonlord_pieces);
    }

    /// `:245-256`: the light request clamps to 1 and only ever rises.
    #[test]
    fn a_light_request_clamps_and_only_rises() {
        let mut st = SceneState::new();
        st.request_light(3.0, [0.0, 0.0]);
        assert_eq!(st.moonlord_requested_light, 1.0);
        assert_eq!(st.moonlord_light_sources.len(), 1);
        st.request_light(0.25, [1.0, 1.0]);
        assert_eq!(st.moonlord_requested_light, 1.0, "a dimmer request loses");
        let mut st = SceneState::new();
        st.request_light(0.25, [0.0, 0.0]);
        st.request_light(0.5, [1.0, 1.0]);
        assert_eq!(st.moonlord_requested_light, 0.5);
    }

    /// `:177-190`: no light source within 2000 px zeroes the request, so the
    /// whitening drains instead of holding.
    #[test]
    fn the_whitening_drains_without_a_nearby_light_source() {
        let mut st = SceneState::new();
        st.skip_transitions = false;
        st.moonlord_whitening = 0.5;
        st.request_light(1.0, [0.0, 0.0]);
        let mut m = SceneMetrics::new();
        m.center = [5000.0, 5000.0];
        st.update_moonlord_death_drama(&m);
        // The source is 7000 px away -> the request is dropped, so whitening
        // steps down by 0.02 instead of up.
        assert!((st.moonlord_whitening - 0.48).abs() < 1e-6);
        assert_eq!(st.moonlord_requested_light, 0.0);
        assert!(st.moonlord_light_sources.is_empty());
    }

    /// `DangerousDungeonCurse.cs:7-30`: the zone ladder is checked in order.
    #[test]
    fn the_curse_tier_ladder_follows_the_zone_order() {
        assert_eq!(curse_progress_needed(true, true, true, true, true), curse_tiers::TEMPLE);
        assert_eq!(
            curse_progress_needed(false, true, true, true, true),
            curse_tiers::HALLOW
        );
        assert_eq!(
            curse_progress_needed(false, false, true, true, true),
            curse_tiers::DUNGEON
        );
        assert_eq!(
            curse_progress_needed(false, false, false, true, true),
            curse_tiers::JUNGLE_BOSS
        );
        assert_eq!(
            curse_progress_needed(false, false, false, false, true),
            curse_tiers::EVIL_BOSS
        );
        assert_eq!(
            curse_progress_needed(false, false, false, false, false),
            curse_tiers::EARLY_GAME
        );
    }

    /// `DangerousDungeonCurse.cs:32-55`: the world-progress ladder.
    #[test]
    fn the_safe_curse_tier_ladder_follows_boss_progress() {
        assert_eq!(curse_progress_safely(true, true, true, true, true), curse_tiers::TEMPLE);
        assert_eq!(
            curse_progress_safely(false, true, true, true, true),
            curse_tiers::HALLOW
        );
        assert_eq!(
            curse_progress_safely(false, false, true, true, true),
            curse_tiers::DUNGEON
        );
        assert_eq!(
            curse_progress_safely(false, false, false, true, true),
            curse_tiers::JUNGLE_BOSS
        );
        assert_eq!(
            curse_progress_safely(false, false, false, false, true),
            curse_tiers::EVIL_BOSS
        );
        assert_eq!(
            curse_progress_safely(false, false, false, false, false),
            curse_tiers::EARLY_GAME
        );
    }

    /// `UnbreakableWallScan.cs:50-69`: the 8-ray hit mask rotated eight times
    /// must never leave five consecutive rays empty — so a ring of walls on all
    /// eight rays is inside, two opposite rays still pass (bits 0 and 4 cover
    /// every 5-window), and a single ray fails.
    #[test]
    fn the_unbreakable_wall_scan_needs_rays_in_every_five_sector_window() {
        let mut w = World::new("t".into(), 200, 200);
        // Ring of wall 350 painted 16 at radius 6 around (100, 100).
        for d in 0..360 {
            let a = (d as f32).to_radians();
            let x = 100 + (6.0 * a.cos()).round() as i32;
            let y = 100 + (6.0 * a.sin()).round() as i32;
            if let Some(t) = w.tile_mut(x, y) {
                t.wall = 350;
            }
            w.set_wall_paint(x, y, 16);
        }
        assert!(inside_unbreakable_walls(&w, 100, 100), "a full ring is inside");

        // Two opposite rays only: bits 0 (+X) and 4 (-X) cover every 5-window.
        let mut two = World::new("t".into(), 200, 200);
        for (x, y) in [(106, 100), (94, 100)] {
            two.tile_mut(x, y).unwrap().wall = 350;
            two.set_wall_paint(x, y, 16);
        }
        assert!(inside_unbreakable_walls(&two, 100, 100), "two rays suffice");

        // One ray only: the window starting at sector 1 is empty.
        let mut one = World::new("t".into(), 200, 200);
        one.tile_mut(106, 100).unwrap().wall = 350;
        one.set_wall_paint(106, 100, 16);
        assert!(!inside_unbreakable_walls(&one, 100, 100), "one ray fails");

        // An unpainted wall 350 fails the `wallColor() >= 16` check (`:87`).
        let mut unpainted = World::new("t".into(), 200, 200);
        for d in 0..360 {
            let a = (d as f32).to_radians();
            let x = 100 + (6.0 * a.cos()).round() as i32;
            let y = 100 + (6.0 * a.sin()).round() as i32;
            unpainted.tile_mut(x, y).unwrap().wall = 350;
            unpainted.set_wall_paint(x, y, 15);
        }
        assert!(!inside_unbreakable_walls(&unpainted, 100, 100));
    }
}

/// W4-d70: `MoonLordScreenShaderData` — the shake's target/strength half and
/// the `GetMoonLordColoring` consumer (`MoonLordScreenShaderData.cs:20-96`,
/// `Main.cs:26919-26928`). Written, not run (code-only lane).
#[cfg(test)]
mod w4_d70_moon_lord_shader_tests {
    use super::*;

    fn core(center: [f32; 2], ai0: f32, ai1: f32) -> MoonLordShaderNpc {
        MoonLordShaderNpc { npc_type: 398, center, ai0, ai1 }
    }
    fn eye(center: [f32; 2], ai0: f32, ai1: f32) -> MoonLordShaderNpc {
        MoonLordShaderNpc { npc_type: 400, center, ai0, ai1 }
    }

    /// `:26-43`: with no NPCs the anchor is Zero; a lone core anchors on its
    /// centre (no eye weight, no despawn fade).
    #[test]
    fn the_anchor_is_zero_empty_and_the_core_when_alone() {
        assert_eq!(moon_lord_target_position(&[]), [0.0, 0.0]);
        let npcs = [core([1234.0, 5678.0], 0.0, 0.0)];
        assert_eq!(moon_lord_target_position(&npcs), [1234.0, 5678.0]);
    }

    /// `:44-68`: a deathray eye (`ai[0] == 4`) at the attack-phase peak lerps
    /// the anchor toward itself. `ai[1] = 90` lands in the SECOND attack row
    /// of `NPC.MoonLordAttacksArray2[1] = { 53, 90, … }`: the walk consumes
    /// the leading 53, so the elapsed tick is `num6 = 90 - 53 = 37`. Rise
    /// `Remap(37, 0, 180, 0, 1) = 37/180`, fall `Remap(37, 340, 360, 1, 0)`
    /// clamps to 1 → weight 37/180.
    ///
    /// RE-DERIVED (W4-d70 merge): the historical name says "half weight",
    /// but the old witness read `ai[1]` itself as the elapsed tick and
    /// expected 500. The duration row's 53-tick lead-in makes it
    /// `1000 * 37/180 = 205.5556`.
    #[test]
    fn a_deathray_eye_at_half_weight_pulls_the_anchor_halfway() {
        let npcs = [core([0.0, 0.0], 0.0, 0.0), eye([1000.0, 0.0], 4.0, 90.0)];
        let t = moon_lord_target_position(&npcs);
        let want = 1000.0 * 37.0 / 180.0;
        assert!((t[0] - want).abs() < 1e-3, "{t:?} want {want}");
        assert_eq!(t[1], 0.0);
    }

    /// `:44`: an eye NOT in the deathray phase (`ai[0] != 4`) contributes
    /// nothing — the anchor stays on the core.
    #[test]
    fn a_non_deathray_eye_does_not_move_the_anchor() {
        let npcs = [core([0.0, 0.0], 0.0, 0.0), eye([1000.0, 0.0], 1.0, 90.0)];
        assert_eq!(moon_lord_target_position(&npcs), [0.0, 0.0]);
    }

    /// `:39-42` + `:75-78`: a core in the `-2` despawn fade lerps the anchor
    /// back toward the core. `ai[1] = 57.5` → `Remap(57.5, 55, 60, 1, 0) = 0.5`.
    /// The eye's attack-phase weight first pulls the anchor toward the eye,
    /// then the despawn fade pulls it halfway back to the core.
    #[test]
    fn the_despawn_fade_pulls_the_anchor_back_to_the_core() {
        let npcs = [core([0.0, 0.0], -2.0, 57.5), eye([1000.0, 0.0], 4.0, 434.0)];
        // attack durations: 53+90+53+135+53 = 384; ai1=434 → elapsed 50 in
        // attack 5 (200). rise Remap(50,0,180)=0.2778, fall=1 → weight 0.2778.
        let t = moon_lord_target_position(&npcs);
        // anchor = lerp(core, eye, 0.2778) = 277.8, then lerp(that, core, 0.5).
        let w = 50.0 / 180.0;
        let expect = 1000.0 * w * 0.5;
        assert!((t[0] - expect).abs() < 1e-2, "{t:?} vs {expect}");
    }

    /// `:81-96`: the `aimAtPlayer` row aims at the scene centre with strength 1.
    #[test]
    fn the_aim_at_player_row_uses_the_scene_centre_and_full_strength() {
        let (target, strength) = moon_lord_shader_apply(true, [777.0, 888.0], &[]);
        assert_eq!(target, [777.0, 888.0]);
        assert_eq!(strength, 1.0);
    }

    /// `:92`: the tracked row's strength fades by distance —
    /// `Remap(dist, 4000, 8000, 1, 0)`. At the scene centre (dist 0) it is 1;
    /// at 6000 px it is 0.5; at 8000+ it is 0.
    #[test]
    fn the_tracked_strength_fades_with_distance() {
        let npcs = [core([0.0, 0.0], 0.0, 0.0)];
        let (_, s0) = moon_lord_shader_apply(false, [0.0, 0.0], &npcs);
        assert_eq!(s0, 1.0);
        let (_, s1) = moon_lord_shader_apply(false, [6000.0, 0.0], &npcs);
        assert!((s1 - 0.5).abs() < 1e-4, "{s1}");
        let (_, s2) = moon_lord_shader_apply(false, [9000.0, 0.0], &npcs);
        assert_eq!(s2, 0.0);
    }

    /// `Main.cs:26919-26928` (Lerp at `:26921`):
    /// `Color.Lerp(White, (183,255,255), strength)` — at 0 the
    /// parts are white, at 1 the cyan `(183,255,255)`, halfway `(219,255,255)`.
    #[test]
    fn the_coloring_lerps_white_to_cyan() {
        assert_eq!(moon_lord_coloring(0.0), [255, 255, 255]);
        assert_eq!(moon_lord_coloring(1.0), [183, 255, 255]);
        assert_eq!(moon_lord_coloring(0.5), [219, 255, 255]);
    }

    /// `NPC.cs:6999-7042` (`InitializeMoonLordAttacks2`; durations `:7021-7040`):
    /// the ten attack durations, verbatim.
    #[test]
    fn the_attack_duration_row_matches_initialize_moon_lord_attacks2() {
        assert_eq!(
            MOON_LORD_ATTACK_DURATIONS,
            [53, 90, 53, 135, 53, 200, 53, 375, 53, 135]
        );
    }
}
