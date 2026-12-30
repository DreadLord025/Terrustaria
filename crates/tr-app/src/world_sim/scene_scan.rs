//! The `SceneMetrics` tile-window scan (`SceneMetrics.Scan` / `ScanTiles`).
//!
//! Lives in `tr-app` because the scan is centered on the player (a `tr-app`
//! type); everything it fills is `tr_core::scene::SceneMetrics` data.
//!
//! Source: `decompiled/Terraria/SceneMetrics.cs` (`Scan` `:327-352`,
//! `ScanTiles` `:354-451`, `CalculateZones` `:668-732`), `Main.cs:64245`
//! (the scan center is the local player's `Center`).

use glam::Vec2;

use tr_core::scene::{is_desert_biome_sand, ocean_depths, SceneMetrics, ZONE_SCAN_SIZE};
use tr_core::scene::{Sandstorm, SceneState};
use tr_core::World;

use crate::app::App;
use crate::npc::{Npc, NpcKind};
use crate::player::{self, Player};

/// `SceneMetrics.TownNPCRectSize` (`SceneMetrics.cs:18`):
/// `AssumedConstantScreenSize.ToVector2() * 2f` = (3840, 2400) px.
const TOWN_NPC_RECT_SIZE: (f32, f32) = (1920.0 * 2.0, 1200.0 * 2.0);

/// The `Player.ApplyMusicBox` one-id table (`Player.cs:16107-16398`): each id
/// maps to the next music track, `27..=99` in declaration order.
const MUSIC_BOX_IDS: [u16; 73] = [
    1610, 1963, 1964, 1965, 2742, 3044, 3235, 3236, 3237, 3370, 3371, 3796, 3869, 4082, 4078,
    4079, 4077, 4080, 4081, 4237, 4356, 4357, 4358, 4421, 4606, 4979, 4985, 4990, 4991, 4992,
    5006, 5014, 5015, 5016, 5017, 5018, 5019, 5020, 5021, 5022, 5023, 5024, 5025, 5026, 5027,
    5028, 5029, 5030, 5031, 5032, 5033, 5034, 5035, 5036, 5037, 5038, 5039, 5040, 5044, 5112,
    5362, 5578, 5538, 5579, 5580, 5539, 5581, 5582, 5637, 5638, 5639, 6144, 6145,
];

/// `Player.ApplyMusicBox` (`Player.cs:16097-16402`): a worn music-box accessory
/// item kind → the `musicBox` track index (0..=99), or `None` for any other
/// item (6146 is the separate silence box). Shared by `Player`'s
/// `apply_music_box_kind`. AUDIT-4 c4052.
pub(crate) fn music_box_of_kind(kind: u16) -> Option<i32> {
    match kind {
        // `:16099-16106`: the two music-box id ranges.
        562..=574 => Some((kind - 562) as i32),
        1596..=1609 => Some((kind - 1596 + 13) as i32),
        // `:16107-16398`: the explicit one-id table, 27..=99 in order.
        _ => MUSIC_BOX_IDS
            .iter()
            .position(|&id| id == kind)
            .map(|i| 27 + i as i32),
    }
}

/// `Main.SceneMetrics.Scan(new SceneMetricsScanSettings { BiomeScanCenterPositionInWorld =
/// player.Center … })` (`Main.cs:64245-64255`, `SceneMetrics.cs:327-352`): reset,
/// compute the tile center, run the window pass, derive the counts and the zones.
///
/// `raining` is `Main.raining` (our `Rain::is_raining()`), `sandstorm_happening`
/// is `Sandstorm::happening` — both are game-state inputs the zone derivation
/// reads (`SceneMetrics.cs:705-706`).
#[cfg(test)]
pub(crate) fn scan_scene(
    world: &World,
    player: &Player,
    raining: bool,
    sandstorm_happening: bool,
) -> SceneMetrics {
    // `metrics.Center` = the local player's center in world pixels
    // (`Main.cs:64245`; the player position is the top-left corner).
    let center = [
        player.x + player::WIDTH * 0.5,
        player.y + player::HEIGHT * 0.5,
    ];
    scan_scene_at(
        world,
        center,
        raining,
        sandstorm_happening,
        player.shimmering,
    )
}

/// The injectable center variant of `scan_scene`: the headless TR_NOPLAYER
/// shots stand in the camera centre for the absent player (vanilla has no
/// such path — a test hook, not a behaviour). No visual area and no NPCs: the
/// `ScanOnScreenTiles`/`ScanNPCPositions` halves need both (see
/// [`scan_scene_full`]).
pub(crate) fn scan_scene_at(
    world: &World,
    center: [f32; 2],
    raining: bool,
    sandstorm_happening: bool,
    player_shimmering: bool,
) -> SceneMetrics {
    scan_scene_full(
        world,
        center,
        raining,
        sandstorm_happening,
        player_shimmering,
        None,
        &[],
    )
}

/// [`scan_scene_at`] plus the two settings the live driver passes and the
/// unit tests do not need: `visual_area` is the C#'s
/// `SceneMetricsScanSettings.VisualScanArea` as `(left, top, right, bottom)`
/// in tiles (`Main.cs:64247-64255`, `Main.GetAreaToLight()` inflated by 28)
/// and `npcs` is `Main.npc` for `ScanNPCPositions` (`:734-752`).
pub(crate) fn scan_scene_full(
    world: &World,
    center: [f32; 2],
    raining: bool,
    sandstorm_happening: bool,
    player_shimmering: bool,
    visual_area: Option<(i32, i32, i32, i32)>,
    npcs: &[Npc],
) -> SceneMetrics {
    let mut metrics = SceneMetrics::new();
    scan_scene_full_into(
        &mut metrics,
        world,
        center,
        raining,
        sandstorm_happening,
        player_shimmering,
        visual_area,
        npcs,
    );
    metrics
}

/// C1049: [`scan_scene_full`] into a caller-owned `metrics` — resets every
/// field in place, keeping the large `Vec` allocations, like
/// `SceneMetrics.Scan`'s `Reset()` on the persistent `Main.SceneMetrics`
/// (`SceneMetrics.cs:331`).
fn scan_scene_full_into(
    metrics: &mut SceneMetrics,
    world: &World,
    center: [f32; 2],
    raining: bool,
    sandstorm_happening: bool,
    player_shimmering: bool,
    visual_area: Option<(i32, i32, i32, i32)>,
    npcs: &[Npc],
) {
    reset_metrics_in_place(metrics);
    // `this.TileCenter = Center.ToTileCoordinates().ClampedInWorld()`
    // (`SceneMetrics.cs:334`); `ToTileCoordinates` is `(int)v >> 4`
    // (`Utils.cs:1891-1894`). `ClampedInWorld` clamps both coordinates to
    // `maxTilesX - 1` — the vanilla Y clamp uses `maxTilesX` too
    // (`Utils.cs:1951-1954`, latent bug: width > height on every vanilla world
    // size, so it never binds there either).
    let tx = (center[0] as i32) >> 4;
    let ty = (center[1] as i32) >> 4;
    let tile_center = (tx.clamp(0, world.width - 1), ty.clamp(0, world.width - 1));

    metrics.center = center;
    metrics.tile_center = tile_center;
    // `NPC.IsADeerclopsNearScreen()` (`NPC.cs:44534-44537`):
    // `npcsFoundForCheckActive[668]` is any ACTIVE Deerclops in the list.
    metrics.deerclops_near = npcs
        .iter()
        .any(|n| n.hp > 0 && matches!(n.kind, NpcKind::Deerclops));
    // The skyblock low-tiles flag the snow/desert thresholds read
    // (`SceneMetrics.cs:154-176` via `WorldGen.Skyblock.lowTiles`;
    // g67 `f8c4b659` fold, research/134 R5).
    metrics.skyblock_low_tiles = world.skyblock_low_tiles;
    // The `Main.remixWorld` / `Main.infectedSeed` statics (`WorldGen.cs:11121`,
    // `:559-562`): the `AggregateTileCounts` id-set branch + sunflower scale
    // and the remix atmospherics arm read them off the world's seed flags.
    metrics.remix_world = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    metrics.infected_seed = world
        .micro_seeds
        .contains(tr_core::seeds::MicroSeedFlags::WORLD_IS_INFECTED);
    scan_tiles(world, metrics);
    // `SceneMetrics.cs:336-339`: the visual-area pass runs only when the
    // settings carry the rect (`Main.cs:64247-64251` always does).
    if let Some(area) = visual_area {
        metrics.scan_on_screen_tiles(world, area);
    }
    // `SceneMetrics.cs:340-343`: `ScanNPCPositions` when the settings ask
    // (`Main.cs:64253` sets `ScanNPCPositions = true`).
    scan_npc_positions(metrics, npcs);
    // `CalculateZones`'s `BehindBackwall` probe (`SceneMetrics.cs:671-672`):
    // `Framing.GetTileSafely(TileCenter).wall > 0`.
    metrics.behind_backwall = world
        .tile(tile_center.0, tile_center.1)
        .is_some_and(|t| t.wall > 0);
    metrics.aggregate_tile_counts();
    // `SceneState.cs:285`: `PerspectivePlayer.shimmering` — the buff-353
    // absorbed-shimmer state (`Player.cs:11784-11786`), NOT the raw
    // `shimmerWet` pool-contact latch (`:27731-27733`). The scan driver
    // hands the player's flag in; the metric itself has no tile input.
    metrics.player_shimmering = player_shimmering;
    // `CalculateZones`' `ZoneUnderworldHeight`/`ZoneBeach` terms
    // (`SceneMetrics.cs:677,698`): `Main.UnderworldLayer` is `maxTilesY - 200`
    // (`Main.cs:2790`, `spawner::UNDERWORLD_LAYER`).
    // `SceneMetrics.cs:687-692`: ZoneDungeon — the brick count, below the
    // `num` floor, behind a dungeon wall at the scan centre. `num` is
    // `Main.worldSurface`, raised to `max(num, Main.dungeonY + 40)` on drunk
    // worlds / when there is no world surface (`!isThereAWorldSurface` =
    // `worldSurface <= 50`, `Main.cs:2788`).
    let dungeon_floor = if world.seeds.contains(tr_core::seeds::SeedFlags::DRUNK)
        || world.world_surface <= 50.0
    {
        world.world_surface.max(world.dungeon_y as f64 + 40.0)
    } else {
        world.world_surface
    };
    if metrics.dungeon_tile_count >= tr_core::scene::thresholds::DUNGEON_TILE
        && (metrics.tile_center.1 as f64) > dungeon_floor
    {
        metrics.zone_dungeon = world
            .tile(metrics.tile_center.0, metrics.tile_center.1)
            .is_some_and(|t| tr_core::scene::is_dungeon_wall(t.wall));
    }
    metrics.calculate_zones(
        world.world_surface,
        world.height - 200,
        world.rock_layer,
        world.width,
        world.height,
        raining,
        sandstorm_happening,
    );
    // `CalculateZones`' wall terms (`SceneMetrics.cs:694-699`): the centre
    // tile's wall — the temple/granite/marble/hive/gem-cave zones and the
    // underground desert.
    metrics.calculate_wall_zones(world);
    // `CalculateZones`' tail block (`SceneMetrics.cs:716-731`): the
    // dual-dungeons 300-row downward rescan overrides the zone set. Runs after
    // the wall zones (it re-derives `ZoneUndergroundDesert` from the centre
    // wall) and before `AddPlayerEffects`, matching the C# order.
    metrics.apply_dual_dungeon_zones(world);
    // `Main.maxTilesX`/`maxTilesY`: the `MoonlordDeathDrama` `Dead` walls
    // (`MoonlordDeathDrama.cs:29-31`, `:105`).
    metrics.world_tiles = (world.width, world.height);
    // `Main.invasionType` / `DD2Event.Ongoing`: the two `Main` gates of the
    // `SceneState.UpdateRGBPeriheralProbe` ladder (`SceneState.cs:432-503`).
    metrics.invasion_type = world.invasion_type;
    metrics.dd2_event_ongoing = world.dd2_event_ongoing;
}

/// `SceneMetrics.Reset` (`SceneMetrics.cs`): zero every field in place; the
/// three big `Vec`s keep their allocations (`fill` / `clear`) instead of
/// reallocating every scan (C1049).
fn reset_metrics_in_place(m: &mut SceneMetrics) {
    m.center = [0.0; 2];
    m.tile_center = (0, 0);
    m.behind_backwall = false;
    m.tile_counts.fill(0);
    m.ocean_sand_tile_count = 0;
    m.sand_tile_count = 0;
    m.holy_tile_count = 0;
    m.snow_tile_count = 0;
    m.graveyard_tile_count = 0;
    m.desert_sand_tile_count = 0;
    m.jungle_tile_count = 0;
    m.evil_tile_count = 0;
    m.blood_tile_count = 0;
    m.honey_block_count = 0;
    m.party_monolith_count = 0;
    m.surface_atmospherics = false;
    m.zone_rain = false;
    m.deerclops_near = false;
    m.skyblock_low_tiles = false;
    m.remix_world = false;
    m.infected_seed = false;
    m.zone_snow = false;
    m.zone_desert = false;
    m.zone_sandstorm = false;
    m.zone_corrupt = false;
    m.zone_crimson = false;
    m.zone_hallow = false;
    m.zone_jungle = false;
    m.zone_beach = false;
    m.zone_glowshroom = false;
    m.shimmer_tile_count = 0;
    m.mushroom_tile_count = 0;
    m.underground_for_shimmering = false;
    m.zone_shimmer = false;
    m.player_shimmering = false;
    m.shimmer_monolith_shader = false;
    m.has_campfire = false;
    m.water_candle_count = 0;
    m.peace_candle_count = 0;
    m.shadow_candle_count = 0;
    m.has_cat_bast = false;
    m.has_heart_lantern = false;
    m.has_star_in_bottle = false;
    m.has_sunflower = false;
    m.has_garden_gnome = false;
    m.npc_banner_buff.fill(false);
    m.has_banner = false;
    m.meteor_tile_count = 0;
    m.dungeon_tile_count = 0;
    m.zone_meteor = false;
    m.zone_graveyard = false;
    m.zone_dungeon = false;
    m.zone_sky_height = false;
    m.zone_overworld_height = false;
    m.invasion_type = 0;
    m.dd2_event_ongoing = false;
    m.deerclops_hostile = false;
    m.below_surface = false;
    m.zone_dirt_layer_height = false;
    m.zone_rock_layer_height = false;
    m.zone_underworld_height = false;
    m.zone_lihzhard_temple = false;
    m.zone_granite = false;
    m.zone_marble = false;
    m.zone_hive = false;
    m.zone_gem_cave = false;
    m.zone_underground_desert = false;
    m.zone_water_candle = false;
    m.zone_peace_candle = false;
    m.zone_shadow_candle = false;
    m.in_torch_god_minigame = false;
    m.active_music_box = -1;
    m.music_box_silence = false;
    m.inside_unbreakable_walls = false;
    m.headcovered = false;
    m.curse_progress_needed = 0;
    m.curse_progress_safely = 0;
    m.screen_darkness_npcs.clear();
    m.world_tiles = (0, 0);
    m.has_clock = false;
    m.active_fountain_color = -1;
    m.active_monolith_type = -1;
    m.blood_moon_monolith = false;
    m.echo_monolith = false;
    m.shimmer_monolith_state = 0;
    m.crt_monolith = false;
    m.retro_monolith = false;
    m.noir_monolith = false;
    m.radio_thing_monolith = false;
    m.town_npc_count = 0;
    m.closest_npc_position.fill([0.0; 2]);
    m.best_ore_type = -1;
    m.best_ore_position = (0, 0);
    m.best_ore_dist_sq = i32::MAX;
}

/// `SceneMetrics.ScanTiles` (`SceneMetrics.cs:354-451`): count every active
/// tile in `ClampToWorld(CenteredRectangle(TileCenter, ZoneScanSize))`.
fn scan_tiles(world: &World, metrics: &mut SceneMetrics) {
    // `Utils.CenteredRectangle(Point, Point)` (`Utils.cs:966-969`).
    let left = metrics.tile_center.0 - ZONE_SCAN_SIZE.0 / 2;
    let top = metrics.tile_center.1 - ZONE_SCAN_SIZE.1 / 2;
    let right = left + ZONE_SCAN_SIZE.0;
    let bottom = top + ZONE_SCAN_SIZE.1;
    // `WorldUtils.ClampToWorld` (`WorldBuilding/WorldUtils.cs`, fluff 0): all
    // four edges clamp independently, so a window hanging off the world edge
    // shrinks instead of sliding back in.
    let left = left.clamp(0, world.width);
    let top = top.clamp(0, world.height);
    let right = right.clamp(0, world.width);
    let bottom = bottom.clamp(0, world.height);
    // C0611 — the C# `Main.tile` is a `[maxTilesX, maxTilesY]` array (x-major),
    // so `SceneMetrics.cs:358-360`'s x-outer/y-inner walk is contiguous there.
    // The port stores tiles row-major (`World::index = y * width + x`), so the
    // same window must be walked y-outer/x-inner to read memory sequentially.
    // Every per-tile term is order-independent except the `UpdateOreFinder`
    // equal-distance tie, which `update_ore_finder_row_major` re-applies in
    // the C#'s x-major order.
    for y in top..bottom {
        for x in left..right {
            let Some(tile) = world.tile(x, y) else {
                // `SceneMetrics.cs:362-366`: absent tiles are skipped.
                continue;
            };
            if !tile.active() {
                // `SceneMetrics.cs:367-373`: inactive tiles only feed the
                // liquid counts (`_liquidCounts`) — the shimmer count is the
                // M1 reader (`ShimmerTileCount` = `_liquidCounts[3]`, `:594`).
                if tile.liquid > 0 && tile.liquid_kind() == tr_core::tile::LiquidKind::Shimmer {
                    metrics.shimmer_tile_count += 1;
                }
                continue;
            }
            // `SceneMetrics.cs:375`: `_tileCounts[tile.type]++`.
            if let Some(count) = metrics.tile_counts.get_mut(tile.kind as usize) {
                *count += 1;
            }
            // `SceneMetrics.cs:376-379`: ocean-edge desert sand.
            if is_desert_biome_sand(tile.kind)
                && ocean_depths(world.world_surface, world.rock_layer, x, world.width, y)
            {
                metrics.ocean_sand_tile_count += 1;
            }
            // The M2-BUFF-8 banner arm (`SceneMetrics.cs:412-447`): tile 91
            // decodes to the `NPCBannerBuff` index (the C#'s `num3`, the
            // -21-shifted `NPCtoBanner` space — `banner_num_from_frame`);
            // the strength-enabled ones raise the buff (the port's family
            // banners all carry the 1.5/0.75 pair).
            if tile.kind == 91 {
                if let Some(banner) =
                    tr_core::bestiary::banner_num_from_frame(tile.frame_x, tile.frame_y)
                {
                    if let Some(buff) = metrics.npc_banner_buff.get_mut(banner as usize) {
                        *buff = true;
                        metrics.has_banner = true;
                    }
                }
            }
            // The M2-BUFF-5 auras (`SceneMetrics.cs:380-411`): the lit-frame
            // gates ride the stored frames — the object system (DW-1.6)
            // writes real frames, so a computed `-1` only slips through the
            // `<` gates (a legacy -1 lantern matches neither range).
            match tile.kind {
                215 => {
                    if tile.frame_y < 36 {
                        metrics.has_campfire = true;
                    }
                }
                405 => {
                    if tile.frame_x < 54 {
                        metrics.has_campfire = true;
                    }
                }
                49 => {
                    if tile.frame_x < 18 {
                        metrics.water_candle_count += 1;
                    }
                }
                372 => {
                    if tile.frame_x < 18 {
                        metrics.peace_candle_count += 1;
                    }
                }
                646 => {
                    if tile.frame_x < 18 {
                        metrics.shadow_candle_count += 1;
                    }
                }
                506 => {
                    if tile.frame_x < 72 {
                        metrics.has_cat_bast = true;
                    }
                }
                42 => {
                    if (324..=358).contains(&tile.frame_y) {
                        metrics.has_heart_lantern = true;
                    }
                    if (252..=286).contains(&tile.frame_y) {
                        metrics.has_star_in_bottle = true;
                    }
                }
                _ => {}
            }
            // `SceneMetrics.cs:448`: `UpdateOreFinder(new Point(i, j), tile)`
            // closes the per-tile body of `ScanTiles`.
            update_ore_finder_row_major(metrics, x, y, tile);
        }
    }
}

/// `SceneMetrics.UpdateOreFinder` (`SceneMetrics.cs:874-893`) keeps the first
/// of two equal-priority, equal-distance ores (`num != num2 || num3 <
/// _bestOreDistSq` is strict). The C# scan visits x-outer/y-inner, so that
/// tie winner is the smaller x (then smaller y); the row-major walk in
/// [`scan_tiles`] sees y-outer first, so the x-major tie order is restored
/// explicitly before delegating to [`SceneMetrics::update_ore_finder`].
fn update_ore_finder_row_major(
    metrics: &mut SceneMetrics,
    x: i32,
    y: i32,
    tile: &tr_core::Tile,
) {
    let priority = tr_core::tiledata::ORE_FINDER_PRIORITY[tile.kind as usize] as i32;
    if priority > 0 && tr_core::scene::is_valid_for_ore_finder(tile) {
        let best = if metrics.best_ore_type < 0 {
            -1
        } else {
            tr_core::tiledata::ORE_FINDER_PRIORITY[metrics.best_ore_type as usize] as i32
        };
        let dx = x - metrics.tile_center.0;
        let dy = y - metrics.tile_center.1;
        if priority == best
            && dx * dx + dy * dy == metrics.best_ore_dist_sq
            && (x, y) < metrics.best_ore_position
        {
            metrics.best_ore_type = tile.kind as i32;
            metrics.best_ore_position = (x, y);
            return;
        }
    }
    metrics.update_ore_finder((x, y), tile);
}

/// `SceneMetrics.ScanNPCPositions` (`SceneMetrics.cs:734-752`): the nearest
/// active NPC of each type (for `WithinRangeOfNPC`) plus `TownNPCCount`.
///
/// `TownNPCRectSize` is `AssumedConstantScreenSize.ToVector2() * 2f`
/// (`:920`) = (3840, 2400) px, so the town rect is the player-centred
/// ±1920 x ±1200 box; `Utils.CenteredRectangle(Vector2, Vector2)`
/// (`Utils.cs:961-964`) truncates the origin toward zero.
fn scan_npc_positions(metrics: &mut SceneMetrics, npcs: &[Npc]) {
    // `Utils.CenteredRectangle(Vector2, Vector2)` (`Utils.cs:961-964`): the
    // origin truncates, the size is the vector cast to int.
    let rect_x = (metrics.center[0] - TOWN_NPC_RECT_SIZE.0 * 0.5) as i32;
    let rect_y = (metrics.center[1] - TOWN_NPC_RECT_SIZE.1 * 0.5) as i32;
    let rect_w = TOWN_NPC_RECT_SIZE.0 as i32;
    let rect_h = TOWN_NPC_RECT_SIZE.1 as i32;
    for npc in npcs {
        // `:732`: `nPC.active`. The port drops dead NPCs at the end of the
        // NPC tick (`npcs.rs`'s `retain(|n| n.hp > 0)`), so `hp > 0` is the
        // standing-active proxy.
        if npc.hp <= 0 {
            continue;
        }
        let kind = npc.kind.net_id();
        let Some(slot) = metrics.closest_npc_position.get_mut(kind as usize) else {
            continue;
        };
        let (cx, cy) = npc.center();
        // `:734-738`: first sighting or strictly closer wins.
        if (*slot == [0.0, 0.0])
            || dist_sq(metrics.center, [cx, cy]) < dist_sq(metrics.center, *slot)
        {
            *slot = [cx, cy];
        }
        // `:739-742`: `nPC.townNPC && CenteredRectangle(...).Contains(
        // nPC.Center.ToPoint())` — `ToPoint` truncates, `Contains` is
        // half-open on the far edge. The gate is the C# `townNPC` flag
        // itself (`is_town_npc_flag`), NOT the port's narrower housing set
        // (`is_town_npc`), which drops the moving sellers the flag counts.
        let px = cx as i32;
        let py = cy as i32;
        if npc.kind.is_town_npc_flag()
            && px >= rect_x
            && px < rect_x + rect_w
            && py >= rect_y
            && py < rect_y + rect_h
        {
            metrics.town_npc_count += 1;
        }
    }
}

/// `Vector2.DistanceSquared`.
fn dist_sq(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    dx * dx + dy * dy
}

/// Reads the TR_ determinism forces from the process environment and applies
/// them: `TR_SANDSTORM=<0..1>`, `TR_GRAVEYARD=<0..1>`, `TR_BLOODMOON=1`
/// (parsing is [`tr_core::scene::parse_env_force`]). Called once per fixed
/// step by the phase-3 driver, so a screenshot run pins the whole state.
///
/// While `TR_SANDSTORM` is set the driver should skip `Sandstorm::update_time`
/// entirely (the pin holds `severity == intended_severity`, but the periodic
/// intention roll would still fight it); `forced_severity` marks that.
///
/// C1051: the three pins are process-start settings (like the cached `env`
/// accessors), so the parse runs once into a `OnceLock`; the cached values are
/// still re-applied every frame so state cleared by `SceneState::reset` is
/// restored.
pub(crate) fn apply_scene_forces_from_env(state: &mut SceneState, sandstorm: &mut Sandstorm) {
    static PINS: std::sync::OnceLock<Vec<(String, f32)>> = std::sync::OnceLock::new();
    let pins = PINS.get_or_init(|| parse_scene_force_pins(crate::env::lookup()));
    apply_scene_force_pins(state, sandstorm, pins);
}

/// Parses the three `TR_*` force pins through an injected lookup.
fn parse_scene_force_pins(mut lookup: impl FnMut(&str) -> Option<String>) -> Vec<(String, f32)> {
    let mut pins = Vec::new();
    for var in ["TR_SANDSTORM", "TR_GRAVEYARD", "TR_BLOODMOON"] {
        let Some(raw_value) = lookup(var) else {
            continue;
        };
        let entry = format!("{var}={raw_value}");
        let Some((name, value)) = tr_core::scene::parse_env_force(&entry) else {
            continue;
        };
        pins.push((name.to_string(), value));
    }
    pins
}

/// Applies already-parsed pins to the live state.
fn apply_scene_force_pins(
    state: &mut SceneState,
    sandstorm: &mut Sandstorm,
    pins: &[(String, f32)],
) {
    for (name, value) in pins {
        if name.as_str() == "SANDSTORM" {
            sandstorm.force_severity(*value);
        }
        state.force(name.as_str(), *value);
    }
}

/// The injectable body of [`apply_scene_forces_from_env`]: `lookup` stands in
/// for the environment read so the wiring is unit-testable.
fn apply_scene_forces(
    state: &mut SceneState,
    sandstorm: &mut Sandstorm,
    lookup: impl Fn(&str) -> Option<String>,
) {
    let pins = parse_scene_force_pins(lookup);
    apply_scene_force_pins(state, sandstorm, &pins);
}

/// `Main.Camera.ScaledPosition` / `ScaledSize` (`Graphics/Camera.cs:12-14`)
/// for the port's camera CENTRE and screen size: `UnscaledPosition` is
/// `Main.screenPosition`, the truncated top-left (`Main.cs:64357-64358`),
/// and `Translation` comes from `SpriteViewMatrix.Rebuild`
/// (`Graphics/SpriteViewMatrix.cs:149-151`: `round(V/2 - V/(2q))` with
/// `q = round(render_zoom * 128) / 128`, banker's rounding). The render zoom
/// is the C# `GameViewMatrix.Zoom = ForcedMinimumZoom * Clamp(GameZoomTarget,
/// 1, 2)` (`Main.cs:63704`) — the `world_sim/camera.rs` `view_frame` twin
/// (private there, `:82-92`).
pub(crate) fn camera_scaled_rect(camera: Vec2, screen: Vec2, zoom: f32) -> (Vec2, Vec2) {
    let render_zoom = App::forced_minimum_zoom((screen.x, screen.y)) * zoom;
    let q = (render_zoom / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0);
    let half = screen * 0.5;
    let translation = Vec2::new(
        (half.x - half.x / q).round_ties_even(),
        (half.y - half.y / q).round_ties_even(),
    );
    let unscaled_position = (camera - half).trunc();
    (
        unscaled_position + translation,
        screen - translation * 2.0,
    )
}

/// `Main.GetAreaToLight()` (`Main.cs:65645-65659`): the tile rect of the
/// camera view, `ScaledPosition`/`ScaledSize` under `Lighting.UsingNewLighting`
/// (`Mode == LightMode.Color`, `Lighting.cs:75`) and the truncated unscaled
/// screen rect (`Camera.UnscaledPosition`/`UnscaledSize`) in the legacy modes
/// (White/Retro/Trippy). `floor(v / 16) - 1` on the leading edges, `+ 2` on
/// the trailing ones. Shared with `camera::scene_metrics_scan_inputs`
/// (`BlackFadeCameraTeleport` -> `UpdateSceneMetrics`, A05-0123).
pub(crate) fn get_area_to_light(
    light_mode: tr_core::lighting::LightMode,
    camera: Vec2,
    screen: Vec2,
    zoom: f32,
) -> (i32, i32, i32, i32) {
    let (view_min, view_size) = if light_mode == tr_core::lighting::LightMode::Color {
        camera_scaled_rect(camera, screen, zoom)
    } else {
        ((camera - screen * 0.5).trunc(), screen)
    };
    let view_max = view_min + view_size;
    (
        (view_min.x / 16.0).floor() as i32 - 1,
        (view_min.y / 16.0).floor() as i32 - 1,
        (view_max.x / 16.0).floor() as i32 + 2,
        (view_max.y / 16.0).floor() as i32 + 2,
    )
}

/// `Main.gameMenu`: a legacy menu or a front-end screen, EXCEPT the in-world
/// virtual keyboards (`ChestRename` / `SignEdit` / `DebugCommandSearch` /
/// `DebugLoadoutSearch`). `IngameFancyUI.OpenVirtualKeyboard`
/// (`IngameFancyUI.cs:86-160`) only sets `Main.editSign` / `Main.editChest` /
/// `Main.inFancyUI` — it is a `Main.InGameUI` overlay and never sets
/// `Main.gameMenu`, so it must not take the menu-only branches (`Main.cs:63642`).
/// The debug search bars share this predicate with `weather_game_menu`
/// (`weather.rs:25-38`) and `app/frame.rs:355-366`.
fn game_menu(menu_present: bool, front: Option<&crate::app::flow::FrontScreen>) -> bool {
    menu_present
        || (front.is_some()
            && !matches!(
                front,
                Some(crate::app::flow::FrontScreen::Keyboard(s))
                    if matches!(
                        s.tail,
                        crate::app::flow::KeyboardTail::ChestRename
                            | crate::app::flow::KeyboardTail::SignEdit
                            | crate::app::flow::KeyboardTail::DebugCommandSearch
                            | crate::app::flow::KeyboardTail::DebugLoadoutSearch
                    )
            ))
}

/// The `Main.cs:17513` / `:17522` emitter pair — `Main.snowing()` then
/// `Sandstorm.EmitDust()`: every UNPAUSED update, ABOVE the stepper gate
/// (`:17553`) and BEFORE `DoUpdateInWorld` (`:17555` -> `UpdateWorld_Dust`
/// `:18063-18066` -> `Dust.UpdateDust` `:18335`), on the bare-`Main.rand`
/// global stream (both calls sit outside every `SwapRandom`). The port calls
/// this from `app/frame/world.rs::update_world_frame`'s `!paused` cluster
/// (after `weather_cluster`), NOT from the step-gated `camera_scene_tail` —
/// c21304 (the old fused `update_scene` ran the pair after `dust_phase` and
/// only on `step_allowed` frames). The env reads the STORED metrics
/// (vanilla's last-scan persistence — the rescan in `update_scene` overwrites
/// them after both emitters, exactly the `EmitDust` convention).
pub(crate) fn emit_weather_dust(app: &mut App, screen: Vec2) {
    let App {
        world,
        player,
        rain,
        wind,
        camera,
        zoom,
        bg_style,
        bg_delay,
        sandstorm,
        npcs,
        ..
    } = app;
    // `Sandstorm.EmitDust` (`Main.cs:17522`): the flying sand spawns off the
    // stored `SceneMetrics` (vanilla's last-scan persistence).
    let show = sandstorm.show_sandstorm_visuals(
        app.scene_metrics.zone_sandstorm,
        tr_core::scene::is_desert_bg_style(*bg_style),
        *bg_delay,
    );
    let player_vy = player.as_ref().map(|p| p.vy).unwrap_or(0.0);
    // The spawn ctx rides the disjoint field borrows (the whole-App
    // `spawn_ctx` would clash with the destructure's `&mut` fields).
    let ctx = crate::app::spawn_ctx_from(
        // `Main.gameMenu` (`Dust.cs:78-81`); the in-world keyboard is not a menu.
        game_menu(app.menu.is_some(), app.front.as_ref()),
        app.game_paused,
        *camera,
        screen,
        *zoom,
        app.gfx_quality.max_dust_to_draw,
    );
    // W4-g11 — `Main.snowing()` (`Main.cs:17513`; `:17522`'s
    // `Sandstorm.EmitDust` follows it). The flakes spawn into the shared
    // pool on `NamedRngs::global()`, the retired `rain.rs` `Snowflake`
    // stand-in is gone.
    // The stored-metrics `Main.snowing()` view rect: `Camera.ScaledPosition`
    // / `ScaledSize` (`Graphics/Camera.cs:12-14`) at the render zoom
    // `ForcedMinimumZoom * zoom` (`Main.cs:63704`), with the C#
    // `SpriteViewMatrix` translation rounding — `camera_scaled_rect` below.
    let (scaled_position, scaled_size) = camera_scaled_rect(*camera, screen, *zoom);
    let snow_env = crate::main_dust::SnowingEnv {
        remix_world: world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
        game_paused: app.game_paused,
        snow_tile_count: app.scene_metrics.snow_tile_count,
        surface_atmospherics: app.scene_metrics.surface_atmospherics,
        cloud_alpha: rain.intensity_value(),
        // `Main.Camera.ScaledPosition`/`ScaledSize` — the world-space view
        // rect (`Main.cs:13303-13304`, `Graphics/Camera.cs:12-14`).
        scaled_size,
        scaled_position,
        gfx_quality: app.gfx_quality.quality,
        // `NPC.IsADeerclopsNearScreen()` (`NPC.cs:44534-44537`):
        // `npcsFoundForCheckActive[668]` — any ACTIVE Deerclops in the list
        // (`UpdateFoundActiveNPCs`, `NPC.cs:7229-7239`; the port's `hp > 0`
        // is the active flag).
        deerclops_near: npcs.iter().any(|n| n.hp > 0 && n.kind == NpcKind::Deerclops),
        player_vy,
        raining: rain.is_raining(),
        wind_speed_current: wind.speed_current,
    };
    crate::main_dust::snowing(
        &snow_env,
        app.rngs.global(),
        &ctx,
        world,
        &mut app.dust,
    );
    app.sand.emit_dust(
        app.rngs.global(),
        &app.scene_metrics,
        sandstorm.severity,
        show,
        wind.speed_current,
        app.gfx_quality.quality,
        &ctx,
        world,
        &mut app.dust,
    );
}

/// `Player.DoUnbreakableWallScan` (`Player.cs:28837-28855`) on the server
/// (`Main.netMode == 2`): `Player.Update` runs it for every active player
/// (`Player.cs:25816`), and a flip broadcasts `(byte)player.whoAmI`
/// (`UnbreakableWallScan.cs:21-27`). The port's host already scans the local
/// player in [`update_scene_inner`]; this returns the module-14 flips for the
/// `remote_players` snapshots (A09-0209), keyed by their own wire slot so the
/// client's `local_id` lookup matches. `latch` is the host's last-broadcast
/// value per slot (`Player.insideUnbreakableWalls` defaults to false);
/// departed peers are dropped from it so a reused slot starts from false.
pub(crate) fn host_remote_unbreakable_wall_flips(
    world: &World,
    remotes: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    latch: &mut std::collections::HashMap<u8, bool>,
) -> Vec<crate::app::netmodules::UnbreakableWall> {
    latch.retain(|slot, _| remotes.contains_key(&(*slot as u32)));
    let dual = world
        .micro_seeds
        .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    let mut flips = Vec::new();
    for (&slot, peer) in remotes {
        let Ok(slot8) = u8::try_from(slot) else {
            continue;
        };
        let cx = peer.x + player::WIDTH * 0.5;
        let cy = peer.y + player::HEIGHT * 0.5;
        let inside = dual
            && tr_core::scene::inside_unbreakable_walls(
                world,
                (cx / tr_core::TILE_PX) as i32,
                (cy / tr_core::TILE_PX) as i32,
            );
        if latch.get(&slot8).copied().unwrap_or(false) != inside {
            latch.insert(slot8, inside);
            flips.push(crate::app::netmodules::UnbreakableWall {
                player: slot8,
                inside,
            });
        }
    }
    flips
}

/// The per-frame scene update, fused from the TR_ pins; the
/// `SceneMetrics.Scan` (`Main.cs:64227` / `UpdateSceneMetrics`, vanilla
/// draw-side from the lighting engines) + `SceneState.Update` (`:18096`) +
/// the `ApplyVisuals` driver. The emitters (`snowing` / `Sandstorm.EmitDust`,
/// `Main.cs:17513`/`:17522`) run in their C# pre-step slot
/// ([`emit_weather_dust`], `app/frame/world.rs::update_world_frame`); only
/// the scan + `SceneState.Update` + `ApplyVisuals` stay on the step-gated tail
/// (`world.rs`'s `camera_scene_tail`, which calls
/// [`update_scene_after_filters_head`] — A07-0039: the `Filters.Scene.Update`
/// step runs in `App::frame_head`). This fused entry keeps the head step for
/// direct callers/tests. Runs while a world is live,
/// regardless of `TR_POST` — the C# update runs unconditionally and the
/// driver output is simply unconsumed without the post pipeline.
///
/// `Sandstorm.UpdateTime` (`Main.cs:66803`) and the wind walk moved onto the
/// shared 60 Hz world tick (M1.4-BG-22, `world_sim::weather::update_world_tick`,
/// which `frame()` runs before `update_rain`/this scan): the wind and the
/// sandstorm state read here are same-frame fresh, no longer the one-draw-frame
/// lag the old draw-block wind tick produced.
pub(crate) fn update_scene(app: &mut App, dt: f32, screen: Vec2) {
    update_scene_inner(app, dt, screen, true);
}

/// The production tail entry (A07-0039): `SceneState.Update` (`Main.cs:18096`)
/// + `ApplyVisuals` only. The `Filters.Scene.Update(gameTime)` /
/// `Overlays.Scene.Update(gameTime)` step (`Main.cs:17316-17317`) already ran
/// in the DoUpdate head (`app/frame.rs::frame_head` →
/// `FilterDriver::update_filters_head`), above the focus/menu/stepper gates.
pub(crate) fn update_scene_after_filters_head(app: &mut App, dt: f32, screen: Vec2) {
    update_scene_inner(app, dt, screen, false);
}

fn update_scene_inner(app: &mut App, dt: f32, screen: Vec2, advance_filters: bool) {
    let App {
        world,
        player,
        rain,
        wind,
        camera,
        zoom,
        bg_style,
        bg_delay,
        anim_time,
        scene_state,
        sandstorm,
        filter_driver,
        settings,
        npcs,
        ..
    } = app;
    // `Main.bloodMoon` (`SceneState.cs:116`): the live world event flag drives
    // the BloodMoon filter gate (`SceneState::update` never touches it). Synced
    // before the `TR_*` pins so `TR_BLOODMOON` can still pin it on.
    scene_state.blood_moon = world.blood_moon;
    // The TR_ pins re-read per frame (idempotent; the parse glue of phase 1).
    // The world tick earlier this frame gates its sandstorm arm on
    // `forced_severity` too, so the pin holds from the first tick.
    apply_scene_forces_from_env(scene_state, sandstorm);
    // `Main.UpdateSceneMetrics` (`Main.cs:64227`): the scan center is the
    // local player's center; headless shots (TR_NOPLAYER) stand in the camera.
    let center = player
        .as_ref()
        .map(|p| {
            let (cx, cy) = p.center();
            [cx, cy]
        })
        .unwrap_or([camera.x, camera.y]);
    // `Main.GetAreaToLight()` (`Main.cs:65647-65653`) then `.Inflate(28, 28)`
    // (`Main.cs:64248`): the view rect in tiles, one tile of slack on the
    // leading edges and two on the trailing ones. The rect is mode-dependent:
    // `ScaledPosition`/`ScaledSize` only for `Lighting.UsingNewLighting`
    // (`Mode == LightMode.Color`, `Lighting.cs:75`); the legacy modes
    // (White/Retro/Trippy) use the unscaled screen rect
    // (`Camera.UnscaledPosition`/`UnscaledSize`).
    let (l, t, r, b) = get_area_to_light(app.light_mode, *camera, screen, *zoom);
    let visual_area = (l - 28, t - 28, r + 28, b + 28);
    // `Main.UpdateSceneMetrics`'s capture gate (`Main.cs:64229-64232`):
    // `if (CaptureManager.Instance.IsCapturing) return;` — the metrics scan
    // freezes while a capture renders (the chunk draws read the parked
    // `Main.SceneMetrics`, not a live rescan). This is the DRAW-SIDE guard
    // (the lighting engines' ExportMetrics callers, LightingEngine.cs:93 /
    // LegacyLighting.cs:722). The UPDATE-SIDE freeze is the DoUpdate gate
    // (`Main.cs:17161-17165`, ported at `app/frame.rs:885`): while capturing
    // the whole world update — Sandstorm.EmitDust (:17522, dust RNG),
    // SceneState.Update (:18096), the sim — skips, so the only production
    // caller (`app/frame/world.rs::camera_scene_tail`) never reaches
    // update_scene. This guard keeps the metrics parked for a direct caller
    // (the witness); the update half below is unreachable in-game. S1-E-17.
    let capturing = app.capture.is_capturing();
    let mut metrics = if capturing {
        app.scene_metrics.clone()
    } else {
        // C1049: reuse the thread's parked `SceneMetrics` buffers (reset and
        // refill in place, like `Main.SceneMetrics`'s `Reset()`) instead of
        // allocating the three large `Vec`s every scan.
        let mut metrics = SCENE_METRICS_SCRATCH
            .with(|cell| cell.borrow_mut().take())
            .unwrap_or_else(SceneMetrics::new);
        scan_scene_full_into(
            &mut metrics,
            world,
            center,
            rain.is_raining(),
            sandstorm.happening,
            player.as_ref().is_some_and(|p| p.shimmering),
            Some(visual_area),
            npcs,
        );
        metrics
    };
    // `SceneMetrics.AddPlayerEffects` (`SceneMetrics.cs:754-781`) plus the
    // `ScreenObstruction`/`ScreenDarkness` inputs. Vanilla reads them off
    // `PerspectivePlayer` / `Main.npc[]`; the port has neither field, so the
    // driver fills the metrics directly. These fills sit inside
    // `UpdateSceneMetrics` past the capture gate — frozen with the scan.
    if !capturing {
        if let Some(p) = player.as_ref() {
            // `Player.headcovered` (`Player.cs:11826-11829`): buff 163.
            metrics.headcovered = p.buffs.find_buff_index(163).is_some();
            // `SceneMetrics.AddPlayerEffects` (`SceneMetrics.cs:777-780`,
            // W4-f33): `player.happyFunTorchTime` → InTorchGodMinigame (the
            // music ladder's track-101 gate, `Main.cs:12542`).
            metrics.in_torch_god_minigame = p.torch_god.happy_fun_torch_time;
            // `SceneMetrics.PerspectivePlayer.shimmerMonolithShader`
            // (`SceneState.cs:331`): the worn Shimmer Monolith (5347) shader
            // flag (`Player.ApplyShader` `Player.cs:14357-14359`).
            metrics.shimmer_monolith_shader = p.shimmer_monolith_shader;
            // `Player.DoUnbreakableWallScan` (`Player.cs:28837-28855`): the
            // local scan runs behind the `Main.dualDungeonsSeed` gate
            // (`:28839`) but is SKIPPED on a client (`Main.netMode == 1`,
            // `:28839`), which only consumes the server's module-14 broadcast
            // (`UnbreakableWallScan.cs:17`, `Player.cs:28850-28853`).
            if matches!(app.net, crate::app::NetRole::Client(_)) {
                metrics.inside_unbreakable_walls = app
                    .net_stores
                    .unbreakable_walls
                    .get(&(app.local_id as u8))
                    .copied()
                    .unwrap_or(false);
            } else {
                metrics.inside_unbreakable_walls = world
                    .micro_seeds
                    .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS)
                    && tr_core::scene::inside_unbreakable_walls(
                        world,
                        (metrics.center[0] as i32) >> 4,
                        (metrics.center[1] as i32) >> 4,
                    );
                // `:28850-28853`: the host (`netMode == 2`) broadcasts a flip.
                if metrics.inside_unbreakable_walls
                    != app.scene_metrics.inside_unbreakable_walls
                {
                    if let crate::app::NetRole::Host(server) = &app.net {
                        server.broadcast(&crate::net::S2c::NetModule {
                            module: crate::app::netmodules::module_id::UNBREAKABLE_WALL,
                            body: <crate::app::netmodules::UnbreakableWall as crate::app::netmodules::ModuleBody>::encode(
                                &crate::app::netmodules::UnbreakableWall {
                                    player: app.local_id as u8,
                                    inside: metrics.inside_unbreakable_walls,
                                },
                            ),
                        });
                    }
                }
            }
            // `DangerousDungeonCurse` (`DangerousDungeonCurse.cs:5-55`).
            metrics.curse_progress_needed = tr_core::scene::curse_progress_needed(
                metrics.zone_lihzhard_temple,
                metrics.zone_hallow,
                metrics.zone_dungeon,
                metrics.zone_jungle,
                metrics.zone_crimson || metrics.zone_corrupt,
            );
            metrics.curse_progress_safely = tr_core::scene::curse_progress_safely(
                world.downed_mech_boss_any() || world.downed_queen_slime,
                world.downed_skeletron || world.hard_mode,
                world.downed_queen_bee,
                // `NPC.downedBoss2` — the Eater of Worlds / Brain.
                world.downed_eow,
                // `NPC.downedSlimeKing || NPC.downedBoss1` (the Eye).
                world.downed_slime_king || world.downed_eoc,
            );
        }
        // A09-0209: the host scans every remote player too (`Player.Update`
        // runs `DoUnbreakableWallScan` for every active player on the server,
        // `Player.cs:25816`) and broadcasts each flip with the peer's own slot
        // (`UnbreakableWallScan.cs:21-27`) so the client's `local_id` lookup
        // above sees its own flag.
        if let crate::app::NetRole::Host(server) = &app.net {
            let flips = host_remote_unbreakable_wall_flips(
                world,
                &app.remote_players,
                &mut app.net_stores.unbreakable_walls,
            );
            for msg in flips {
                server.broadcast(&crate::net::S2c::NetModule {
                    module: crate::app::netmodules::module_id::UNBREAKABLE_WALL,
                    body: <crate::app::netmodules::UnbreakableWall as crate::app::netmodules::ModuleBody>::encode(
                        &msg,
                    ),
                });
            }
        }
        // `SceneMetrics.AddPlayerEffects`' held-item arms (`SceneMetrics.cs:757-768`):
        // holding a Water (148) / Peace (3117) / Shadow (5322) Candle raises
        // the matching zone even with no candle tile in the window. The
        // inventory lives on the App (`Player` carries no copy).
        match app.inventory.get(app.selected).map(|slot| slot.kind) {
            Some(148) => metrics.zone_water_candle = true,
            Some(3117) => metrics.zone_peace_candle = true,
            Some(5322) => metrics.zone_shadow_candle = true,
            _ => {}
        }
        // `SceneMetrics.AddPlayerEffects` `:769-776`: ONLY the WORN box
        // (`Player.musicBox`/`musicBoxSilence`, set by `ApplyMusicBox` from the
        // functional/vanity passes, `Player.cs:14322`, `:16072`,
        // `:16097-16402`) feeds these flags. The selected hotbar item is not
        // read: `AddPlayerEffects` checks only 148/3117/5322 by held type
        // (`SceneMetrics.cs:757-768`), so a held music box changes nothing
        // (A09-0210).
        if let Some(p) = player.as_ref() {
            if p.music_box >= 0 {
                metrics.active_music_box = p.music_box;
            }
            if p.music_box_silence {
                metrics.music_box_silence = true;
            }
        }
        // `GameContent/Events/ScreenDarkness.cs:17-32` (`ScreenDarkness.Update`)'s
        // `Main.npc[]` walk: both kinds with an arm — Duke Fishron (370, phase
        // 10 or 9-with-timer) and the Wall of Flesh (113).
        metrics.screen_darkness_npcs = npcs
            .iter()
            .filter(|n| n.hp > 0 && matches!(n.kind, NpcKind::WallOfFlesh | NpcKind::DukeFishron))
            .map(|n| {
                let (cx, cy) = n.center();
                // `:19`/`:25`: the row's `Main.npc[i].type`.
                let npc_type = if n.kind == NpcKind::DukeFishron { 370 } else { 113 };
                tr_core::scene::ScreenDarknessNpc {
                    npc_type,
                    center: [cx, cy],
                    // `:28`: the WoF row reads `localAI[1]` (the abandonment
                    // ramp maintained at `NPC.cs:25939-25954`; the port keeps
                    // the real field too, `npc_ai_style27.rs:500-522`).
                    // `:19`: the Fishron row reads `ai[0]`/`ai[2]`.
                    ai0: n.ai[0],
                    ai2: n.ai[2],
                    local_ai1: n.local_ai[1],
                }
            })
            .collect();
        // `NPC.IsDeerclopsHostile` (`NPC.cs:44487-44509`) for the Deerclops
        // row of `SceneState.UpdateRGBPeriheralProbe` (`SceneState.cs:492`):
        // the tracked boss (`NPC.deerclopsBoss`, the last spawned member) is
        // hostile unless it is dead/inactive (`:44494` `!nPC.active` — the
        // port's standing-active proxy is `hp > 0`) or its leaving states 6..8
        // left the 960 px inflated screen rect.
        let screen_tl = crate::ui::bars::main_screen_position(*camera, screen);
        metrics.deerclops_hostile = npcs
            .iter()
            .rev()
            .find(|n| n.hp > 0 && n.kind == NpcKind::Deerclops)
            .is_some_and(|boss| {
                let state = boss.ai[0] as i32;
                if !(6..=8).contains(&state) {
                    return true;
                }
                let (w, h) = boss.size();
                let left = screen_tl[0] - 960.0;
                let top = screen_tl[1] - 960.0;
                let right = screen_tl[0] + screen.x + 960.0;
                let bottom = screen_tl[1] + screen.y + 960.0;
                boss.x < right && boss.x + w > left && boss.y < bottom && boss.y + h > top
            });
    }
    // `Main.SceneState.Update` (`Main.cs:18096`); the `skipTransitions` the
    // manage calls read is the pre-update value — vanilla flips it at `:65`,
    // after `ApplyVisuals` inside `Update`.
    let skip = scene_state.skip_transitions;
    // `Main.getGoodWorld` (`SceneState.cs:307`): the FTW seed gate.
    scene_state.for_the_worthy = world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    scene_state.update(&metrics);
    // M6-AUDIO-1: the SceneState blizzard loops' sound half
    // (`SceneState.cs:235-298`, inside `ApplyVisuals` — hence inside the
    // port's `SceneState::update` call). The gate is the raw
    // `metrics.ZoneRain && metrics.ZoneSnow` (`:102`); the cloud-alpha /
    // outside-weather split and the ±0.01 ramp are
    // `ambient_sound::blizzard_loop_volumes`. The whole call chain runs only
    // in game (the C# `SceneState.Update` is under `!gameMenu`, `:17802`), so
    // the loops freeze at their last volume in menus.
    //
    // S1-E-23: the loops ride the tracked-sound layer verbatim
    // (`SceneState.cs:241-255`) — the ensure-plays behind the dead
    // `SlotId`s, the split landing on the `ActiveSound.Volume` override,
    // and the `SlotId.Invalid` drops when the sound died at volume 0.
    let blizzard_on = metrics.zone_rain && metrics.zone_snow;
    // `SceneState.MoveTowards` (`SceneState.cs:519-538`) SNAPS to the target
    // when `skipTransitions` is set (the load frame); the ramp only runs
    // otherwise. Feed the snapped start into the shared ±0.01 ramp so the
    // load frame starts at 1.0/0.0 instead of one step in.
    let blizzard_start = if skip {
        if blizzard_on {
            1.0
        } else {
            0.0
        }
    } else {
        scene_state.blizzard_sound_volume
    };
    let (strong_volume, inside_volume, blizzard_volume) =
        crate::ambient_sound::blizzard_loop_volumes(
            blizzard_on,
            rain.visual_alpha(),
            scene_state.outside_weather_effect_intensity,
            blizzard_start,
        );
    scene_state.blizzard_sound_volume = blizzard_volume;
    // `:241-255`: while blizzard, both sounds exist (a dead slot re-plays).
    if blizzard_on {
        if app
            .audio
            .get_active_sound(scene_state.strong_blizzard_sound)
            .is_none()
        {
            scene_state.strong_blizzard_sound = app
                .audio
                .play_tracked_global(crate::ambient_sound::blizzard_strong_loop_style());
        }
        if app
            .audio
            .get_active_sound(scene_state.inside_blizzard_sound)
            .is_none()
        {
            scene_state.inside_blizzard_sound = app
                .audio
                .play_tracked_global(crate::ambient_sound::blizzard_inside_loop_style());
        }
    }
    // `:256-293`: the split as the volume override; a dead sound and a zero
    // volume drop the slot.
    if blizzard_volume > 0.0 {
        if app
            .audio
            .get_active_sound(scene_state.strong_blizzard_sound)
            .is_none()
        {
            scene_state.strong_blizzard_sound = app
                .audio
                .play_tracked_global(crate::ambient_sound::blizzard_strong_loop_style());
        }
        if let Some(strong) = app
            .audio
            .get_active_sound_mut(scene_state.strong_blizzard_sound)
        {
            strong.volume = strong_volume;
        }
        if app
            .audio
            .get_active_sound(scene_state.inside_blizzard_sound)
            .is_none()
        {
            scene_state.inside_blizzard_sound = app
                .audio
                .play_tracked_global(crate::ambient_sound::blizzard_inside_loop_style());
        }
        if let Some(inside) = app
            .audio
            .get_active_sound_mut(scene_state.inside_blizzard_sound)
        {
            inside.volume = inside_volume;
        }
    } else {
        // `:275-293`: mute the live instances, drop the dead slots.
        match app
            .audio
            .get_active_sound_mut(scene_state.strong_blizzard_sound)
        {
            Some(strong) => strong.volume = 0.0,
            None => scene_state.strong_blizzard_sound = tr_core::slot::SlotId::INVALID,
        }
        match app
            .audio
            .get_active_sound_mut(scene_state.inside_blizzard_sound)
        {
            Some(inside) => inside.volume = 0.0,
            None => scene_state.inside_blizzard_sound = tr_core::slot::SlotId::INVALID,
        }
    }
    // `Main.tileColor` = the sky tint applied to tiles
    // (`Main.SetBackColor` + `ApplyColorOfTheSkiesToTiles`). W4-g70 lane 8:
    // the same byte-space chain the draw pass runs — the scene inputs come
    // from the stored (last-scan) metrics, exactly like `Main.Draw` reads
    // `Main.SceneMetrics` before the next scan.
    // `Main.time` is raw, not quantised: `Main.cs:66799` advances it every tick
    // and `SetBackColor`/`ModifyHorizonLight` read it as-is (`Main.cs:65172`).
    let raw_time = world.time;
    // `Main.cs:63687` runs `UpdateAtmosphereTransparencyToSkyColor` AFTER
    // `SetBackColor` (`:63675`) and `ApplyColorOfTheSkiesToTiles` (`:63686`),
    // so both consume the stored `Main.atmo` of the previous frame: the draw
    // pass refreshes `App::atmo` from the zoom-free `atmo_input_y` (the
    // truncated unscaled `screenPosition.Y + screenHeight / 2`, `:64357-64358`)
    // with the `:64914-64917` menu/server `atmo = 1f` override (`draw.rs`
    // `c0125`/`c0126`). Do not recompute it here from a zoomed view Y.
    let atmo = app.atmo;
    // `Main.cs:63642-63646`: the menu / listen-server `EvilTileCount`
    // overwrite from `bgAlphaFrontLayer[1]` + `bgDelay = 1000` before
    // `SetBackColor` (F568 c3144). `Main.gameMenu` excludes the in-world
    // virtual keyboard (`IngameFancyUI.OpenVirtualKeyboard` never sets it).
    let menu_now = game_menu(app.menu.is_some(), app.front.as_ref());
    // A07-0105 / A07-0106: the generation-only `WorldGen` statics
    // (`drunkWorldGen`, `Main.starGame`) belong to the running `WorldLoad`
    // job; outside the loading screen they are empty.
    let generation_flags = crate::app::generation_seed_flags(
        app.front.as_ref(),
        app.world_gen_job.as_ref().map(|j| j.seed_flags),
    );
    // A09-0242: only the `gameMenu` term (`netMode == 2` is the dedicated
    // server, which never draws; `NetRole::Host` is the C# Host & Play
    // `netMode == 1` client, A09-0068).
    let in_game_menu_or_server = menu_now;
    if in_game_menu_or_server {
        *bg_delay = 1000;
    }
    let mut back_inputs = tr_core::sky_color::inputs_from(
        world,
        &app.scene_metrics,
        scene_state.graveyard_visual_intensity,
        app.mushroom_light_influence,
        app.eclipse_light,
        rain.visual_alpha(),
        atmo,
        rain.flash(),
        raw_time,
        world.day_time,
        !matches!(
            app.light_mode,
            tr_core::lighting::LightMode::Retro | tr_core::lighting::LightMode::Trippy
        ),
        in_game_menu_or_server,
        menu_now,
        player
            .as_ref()
            .is_some_and(|p| p.blood_moon_monolith_shader),
    );
    tr_core::sky_color::apply_menu_server_corruption(
        &mut back_inputs,
        app.bg_alpha_front[1],
    );
    let back = tr_core::sky_color::set_back_color(&back_inputs);
    let mut c = back.bg;
    // `ModifyHorizonLight` (`Main.cs:65640`) — the same blend the frame's
    // light-map sky colour takes, so the filters see the tinted tileColor.
    // `NextHorizonRenderer.cs:158` gates it on
    // `Main.ShouldDrawSurfaceBackground()` (`Main.cs:61306-61318`): a remix
    // world's front end (`game_menu`) still applies it. `GetVisibilities`'
    // `gameMenu && drunkWorldGen` kill zeroes the visibilities (`:235-238`).
    // A07-0225: the generation-only `remixWorldGen`/`drunkWorldGen` terms of
    // the running `WorldLoad` job (empty outside generation) feed the gate.
    let background_enabled = crate::render::sky::should_draw_surface_background(
        world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
        menu_now,
        app.map.as_ref().is_some_and(|m| m.open),
        generation_flags.contains(tr_core::seeds::SeedFlags::REMIX),
        generation_flags.contains(tr_core::seeds::SeedFlags::DRUNK),
    );
    crate::render::sky::modify_horizon_light(
        &mut c,
        world.moon_phase,
        world.day_time,
        raw_time,
        atmo,
        rain.visual_alpha(),
        app.mushroom_light_influence,
        world.eclipse,
        background_enabled,
        menu_now,
        // A07-0106: `WorldGen.drunkWorldGen`, generation-only.
        generation_flags.contains(tr_core::seeds::SeedFlags::DRUNK),
    );
    let tile_color = tr_core::sky_color::process_tile_color(
        tr_core::sky_color::apply_sky_to_tiles(c),
        &app.event_skies.tile_color_skies(&app.scene_metrics),
    )
    .map(|b| b as f32 / 255.0);
    // W4-d70: the NPC rows `MoonLordScreenShaderData.UpdateMoonLordIndex`
    // reads (`MoonLordScreenShaderData.cs:30-68`) — the core (398) and the
    // deathray eyes (400). Only active NPCs (`hp > 0`, the standing-active
    // proxy the scan uses).
    let moon_lord_npcs: Vec<tr_core::scene::MoonLordShaderNpc> = npcs
        .iter()
        .filter(|n| n.hp > 0 && matches!(n.kind, NpcKind::MoonLordCore | NpcKind::MoonLordFreeEye))
        .map(|n| {
            let (cx, cy) = n.center();
            tr_core::scene::MoonLordShaderNpc {
                npc_type: n.kind.net_id(),
                center: [cx, cy],
                ai0: n.ai[0],
                ai1: n.ai[1],
            }
        })
        .collect();
    // A07-0016: the 672 defeat-scene marker's filter state
    // (`Projectile.cs:36955-37022`) and the winning Eternia crystal's
    // `CrystalWin` draw state (`Main.cs:24501-24515`).
    let crystal_destruction = app
        .projectiles
        .slots()
        .iter()
        .find(|p| p.active && p.kind == crate::projectile::DD2_ELDER_WINS)
        .map(|p| crate::app::filters::CrystalDestructionInput {
            state: p.local_ai[1] as i32,
            local_ai0: p.local_ai[0],
            center: [p.pos.x + p.w * 0.5, p.pos.y + p.h * 0.5],
        });
    let crystal_win = npcs
        .iter()
        .find(|n| n.kind == NpcKind::DD2EterniaCrystal && n.hp > 0 && n.ai[1] == 2.0)
        .map(|n| {
            let (cx, cy) = n.center();
            ((n.ai[0] / 450.0).clamp(0.0, 1.0), [cx, cy])
        });
    let inputs = crate::app::filters::SceneVisualInputs {
        storm: &*sandstorm,
        wind_speed_current: wind.speed_current,
        cloud_alpha: rain.visual_alpha(),
        remix: world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
        shimmer_alpha: scene_state.shimmer_alpha,
        deerclops_smoothed: scene_state.deerclops_blizzard_smoothed,
        dt,
        skip_transitions: skip,
        view_center: [camera.x, camera.y],
        screen: [screen.x, screen.y],
        zoom: *zoom,
        world_surface: world.world_surface,
        rock_layer: world.rock_layer,
        max_tiles_x: world.width,
        max_tiles_y: world.height,
        max_raining: rain.max_raining(),
        tile_color,
        bg_style: *bg_style,
        bg_delay: *bg_delay,
        global_time: *anim_time % 3600.0,
        moon_lord_npcs: &moon_lord_npcs,
        // W4-d70 DOC-SWEEP: the live sun-scorch counter (the vampire seed's
        // burn ramp) feeds the HeatDistortion branches.
        sun_scorch_counter: player.as_ref().map_or(0, |p| p.sun_scorch_counter),
        // `SceneState.cs:116`: the local `Player.bloodMoonMonolithShader`
        // (`Player.cs:2018`, `ApplyShader` 4054) term of the BloodMoon filter.
        blood_moon_monolith_shader: player
            .as_ref()
            .is_some_and(|p| p.blood_moon_monolith_shader),
        // `SceneState.cs:111-128` `perspectivePlayer.*MonolithShader` /
        // `noirShader` / `dontStarveShader` terms (`Player.ApplyShader`).
        vortex_monolith_shader: player.as_ref().is_some_and(|p| p.vortex_monolith_shader),
        nebula_monolith_shader: player.as_ref().is_some_and(|p| p.nebula_monolith_shader),
        stardust_monolith_shader: player.as_ref().is_some_and(|p| p.stardust_monolith_shader),
        solar_monolith_shader: player.as_ref().is_some_and(|p| p.solar_monolith_shader),
        moon_lord_monolith_shader: player
            .as_ref()
            .is_some_and(|p| p.moon_lord_monolith_shader),
        noir_shader: player.as_ref().is_some_and(|p| p.noir_shader),
        dont_starve_shader: player.as_ref().is_some_and(|p| p.dont_starve_shader),
        crt_monolith_shader: player
            .as_ref()
            .is_some_and(|p| p.crt_monolith_shader),
        retro_monolith_shader: player
            .as_ref()
            .is_some_and(|p| p.retro_monolith_shader),
        // `Main.onlyDontStarveWorld` (`Main.cs:2861-2871`).
        only_dont_starve_world: {
            let s = world.seeds;
            use tr_core::seeds::SeedFlags as F;
            s.contains(F::DONT_STARVE)
                && !s.contains(F::DRUNK)
                && !s.contains(F::FOR_THE_WORTHY)
                && !s.contains(F::TENTH_ANNIVERSARY)
                && !s.contains(F::NOT_THE_BEES)
                && !s.contains(F::REMIX)
                && !s.contains(F::NO_TRAPS)
                && !s.contains(F::ZENITH)
                && !s.contains(F::SKYBLOCK)
        },
        // `SepiaScreenShaderData.Update` (`SepiaScreenShaderData.cs:16-47`).
        day_time: world.day_time,
        world_time: raw_time,
        moon_phase: world.moon_phase,
        // `Main.starGame` (`WorldGen.cs:11238-11241`, the Everything/ZENITH
        // trigger, A07-0105: generation-only, same derivation as `frame.rs` /
        // `weather.rs`) and `Main.starsHit` (`star_field.rs`).
        star_game: generation_flags.contains(tr_core::seeds::SeedFlags::ZENITH),
        stars_hit: app.stars.stars_hit,
        // `FocusHelper.GameplayActive` (`FocusHelper.cs:11-17`): gates the
        // WaterDistortion progress and the storm shaders' texture scroll.
        update_visual_effects: app.window_focused && !app.game_paused,
        // `DD2Event.Ongoing` (`DD2Event.cs:197-202`): deactivates the three
        // crystal filters while the event is not running.
        dd2_ongoing: world.dd2_event_ongoing,
        crystal_destruction,
        crystal_win,
    };
    // The graphics gates follow the live menu toggles (`TR_*` pins override).
    filter_driver.sync_settings(settings);
    if advance_filters {
        // Fused single-call form (direct callers / tests): step the filter
        // board and manage the visuals in one pass.
        filter_driver.apply_visuals(&metrics, scene_state, &inputs);
    } else {
        // A07-0039: production tail — the `Filters.Scene.Update` /
        // `Overlays.Scene.Update` step ran in `App::frame_head`.
        filter_driver.apply_visuals_tail(&metrics, scene_state, &inputs);
    }
    // W4-c40: the SkyManager half of `ManageSpecialBiomeVisuals("Sandstorm",
    // ...)` (`SceneState.cs:313-321`): `inZone != IsActive()` flips the sky.
    // The condition is the filter driver's `sandstorm_visuals_on` (the same
    // `:97` boolean the Sandstorm filter manage read).
    if filter_driver.sandstorm_visuals_on != app.sandstorm_sky.is_active() {
        if filter_driver.sandstorm_visuals_on {
            app.sandstorm_sky.activate();
        } else {
            app.sandstorm_sky.deactivate();
        }
    }
    // `Main.SceneMetrics` persists per frame (`Main.cs:1789`); the ambience
    // gates read its zone flags from the stored copy. C1049: the retired
    // previous object (its `Vec` allocations intact) becomes next frame's
    // reset-in-place scratch buffer.
    let previous = std::mem::replace(&mut app.scene_metrics, metrics);
    if !capturing {
        SCENE_METRICS_SCRATCH.with(|cell| *cell.borrow_mut() = Some(previous));
    }
}

/// C1049: the recyclable `SceneMetrics` for [`update_scene_inner`], one per
/// thread (the scan runs on the main/update thread). It holds the previous
/// frame's object after the final swap so the next scan reuses its `Vec`s.
thread_local! {
    static SCENE_METRICS_SCRATCH: std::cell::RefCell<Option<SceneMetrics>> =
        std::cell::RefCell::new(None);
}

#[cfg(test)]
mod tests {
    // W4-d129 census witnesses (written-not-run, code-only lane): the scan
    // window census, the RNG-free property, the aura frame edges, the banner
    // decode convention pin and the dungeon-zone gate.
    #[path = "../../scene_scan_w4_d129.rs"]
    mod scene_scan_w4_d129;


    /// A ground world with one aura tile set at `(x, y)`.
    fn aura_world(kind: u16, frame_x: i16, frame_y: i16) -> World {
        let mut w = World::new("t".into(), 200, 200);
        for x in 0..200 {
            for y in 100..200 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        let i = w.index(100, 95);
        w.tiles[i] = tr_core::Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        w.compute_column_surface();
        w
    }

    #[test]
    fn the_placed_banner_buff_lands_in_the_npc_to_banner_space() {
        // W4-f31 (the d129 census finding's reconciliation): the C# tile-91
        // arm (`SceneMetrics.cs:412-447`) indexes `NPCBannerBuff[num3]` —
        // the -21-shifted decode, the `NPCtoBanner` space the placement
        // style offsets from (`Item.cs:16177`'s `placeStyle = 22 + type -
        // 1615` = banner + 21 over `BannerToItem`'s base band,
        // `BannerSystem.cs:400`). The Slime Banner item 1683 places style
        // 90 -> frameX 1620; the buff lands at `npc_to_banner(1)` = 69,
        // NOT at the place style 90.
        let m = scan_scene_at(
            &aura_world(91, 1620, 0),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert!(m.has_banner);
        assert!(m.npc_banner_buff[69], "the buff rides the NPCtoBanner index");
        assert!(!m.npc_banner_buff[90], "not the place-style index");
        // The buff reader (`Player.GetBannerBuffEffect`, `Player.cs:20623-20637`)
        // and the hover list (`Main.cs:21784` / `:21860`) read the same space.
        assert_eq!(
            crate::banners::banner_buff_for(&m, 1),
            Some((1.5, 0.75)),
            "the placed Slime banner arms the Blue Slime buff"
        );
        let names = crate::ui::resources::banner_hover_names(&m.npc_banner_buff);
        assert_eq!(names.len(), 1, "{names:?}");
        // A blank-strip cell (frameX < 396, frameY < 54) raises nothing.
        let m = scan_scene_at(
            &aura_world(91, 378, 0),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert!(!m.has_banner);
        assert!(m.npc_banner_buff.iter().all(|b| !b));
    }

    #[test]
    fn the_aura_scan_reads_the_frame_gates() {
        // `SceneMetrics.ScanTiles` (`:380-411`): the lit campfire, the three
        // candles and the lantern/star ranges ride their frame windows; the
        // wrong-frame tile does not count.
        // The lit campfire: 215 with frameY < 36.
        let m = scan_scene_at(
            &aura_world(215, 0, 0),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert!(m.has_campfire);
        // An unlit campfire frame (>= 36) does not count.
        let m = scan_scene_at(
            &aura_world(215, 0, 54),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert!(!m.has_campfire);
        // The water candle: 49 with frameX < 18.
        let m = scan_scene_at(
            &aura_world(49, 0, 0),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert_eq!(m.water_candle_count, 1);
        let m = scan_scene_at(
            &aura_world(49, 18, 0),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert_eq!(m.water_candle_count, 0);
        // The peace/shadow candles count separately.
        let m = scan_scene_at(
            &aura_world(372, 0, 0),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert_eq!(m.peace_candle_count, 1);
        let m = scan_scene_at(
            &aura_world(646, 0, 0),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert_eq!(m.shadow_candle_count, 1);
        // The heart lantern range 324-358 vs the star range 252-286 on 42.
        let m = scan_scene_at(
            &aura_world(42, 0, 324),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert!(m.has_heart_lantern && !m.has_star_in_bottle);
        let m = scan_scene_at(
            &aura_world(42, 0, 252),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert!(m.has_star_in_bottle && !m.has_heart_lantern);
        // The snapshot the Player reads.
        let m = scan_scene_at(
            &aura_world(215, 0, 0),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert!(m.auras().campfire);
    }

    #[test]
    fn w4_e28_the_bast_and_torch_campfire_scan_arms() {
        // W4-e28 census witnesses — `SceneMetrics.cs:396-403`: the torch
        // campfire (405, `frameX < 54`) and the Bast statue (506,
        // `frameX < 72`) raise the SAME aura flags the grants read.
        let m = scan_scene_at(
            &aura_world(506, 0, 0),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert!(m.has_cat_bast);
        assert!(m.auras().cat_bast, "the snapshot the Player reads");
        // The unlit/extinguished frame (>= 72) does not count.
        let m = scan_scene_at(
            &aura_world(506, 72, 0),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert!(!m.has_cat_bast);
        // The torch campfire 405 counts on frameX < 54.
        let m = scan_scene_at(
            &aura_world(405, 36, 0),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert!(m.has_campfire && m.auras().campfire);
        let m = scan_scene_at(
            &aura_world(405, 54, 0),
            [100.0 * 16.0, 95.0 * 16.0],
            false,
            false,
            false,
        );
        assert!(!m.has_campfire);
    }

    #[test]
    fn w4_e28_the_aura_proximity_window_gates_the_scan() {
        // `ZoneScanSize` (`SceneMetrics.cs:16`, padding `:14`): 169x124 tiles
        // centred on the player's tile — a lit campfire INSIDE the window
        // raises the aura, one OUTSIDE it does not.
        let mut w = aura_world(215, 0, 0);
        // Move the campfire out of the ±84-tile half-width (x 100 → 195).
        let i = w.index(100, 95);
        w.tiles[i] = tr_core::Tile::default();
        let i = w.index(195, 95);
        w.tiles[i] = tr_core::Tile {
            kind: 215,
            ..Default::default()
        };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let m = scan_scene_at(&w, [100.0 * 16.0, 95.0 * 16.0], false, false, false);
        assert!(!m.has_campfire, "95 tiles away is outside the 84-tile half");
        // Pull it back inside the window (x 150 — 50 tiles away).
        let i = w.index(195, 95);
        w.tiles[i] = tr_core::Tile::default();
        let i = w.index(150, 95);
        w.tiles[i] = tr_core::Tile {
            kind: 215,
            ..Default::default()
        };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let m = scan_scene_at(&w, [100.0 * 16.0, 95.0 * 16.0], false, false, false);
        assert!(m.has_campfire, "50 tiles away is inside the window");
    }

    #[test]
    fn the_sunflower_count_and_the_graveyard_cancel() {
        // `AggregateTileCounts` (`:617-624`): a sunflower (27) in the window
        // raises HasSunflower; a graveyard above GraveyardTileMin cancels it.
        let mut w = aura_world(27, 0, 0);
        let m = scan_scene_at(&w, [100.0 * 16.0, 95.0 * 16.0], false, false, false);
        assert!(m.has_sunflower);
        // Tombstones (85) past the min cancel the flower.
        for x in 90..120 {
            for y in 60..75 {
                let i = w.index(x, y);
                w.tiles[i] = tr_core::Tile {
                    kind: 85,
                    ..Default::default()
                };
                w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        let m = scan_scene_at(&w, [100.0 * 16.0, 95.0 * 16.0], false, false, false);
        assert!(m.graveyard_tile_count > tr_core::scene::thresholds::GRAVEYARD_TILE_MIN);
        assert!(!m.has_sunflower);
    }

    use super::*;
    use tr_core::scene::{thresholds, Sandstorm, SceneState};
    use tr_core::tile::FLAG_ACTIVE;

    use crate::app::flow::front_flow_tests::flow_app;
    use crate::npc::NpcKind;

    /// A small test world with vanilla-shaped surface lines.
    fn fixture_world() -> World {
        let mut world = World::new("scene-scan-test".into(), 1000, 400);
        world.world_surface = 100.0;
        world.rock_layer = 180.0;
        world
    }

    fn set_tile(world: &mut World, x: i32, y: i32, kind: u16) {
        let tile = world.tile_mut(x, y).unwrap();
        tile.kind = kind;
        tile.flags |= FLAG_ACTIVE;
    }

    fn fill(world: &mut World, x0: i32, y0: i32, x1: i32, y1: i32, kind: u16) {
        for y in y0..y1 {
            for x in x0..x1 {
                set_tile(world, x, y, kind);
            }
        }
    }

    /// The player standing with its hitbox center exactly on tile `(tx, ty)`
    /// (the scan center is `x + WIDTH/2, y + HEIGHT/2`).
    fn player_at(world: &World, tx: i32, ty: i32) -> Player {
        let mut player = Player::spawn(world);
        player.x = tx as f32 * 16.0 - player::WIDTH * 0.5;
        player.y = ty as f32 * 16.0 - player::HEIGHT * 0.5;
        player
    }

    #[test]
    fn test_DW_1_1_snow_zone_counts() {
        let mut world = fixture_world();
        // 80x20 = 1600 snow tiles (id 147) fully inside the 169x124 window at
        // tile center (300, 50): window x 216..385, y 0..111.
        fill(&mut world, 260, 30, 340, 50, 147);
        let player = player_at(&world, 300, 50);
        let metrics = scan_scene(&world, &player, false, false);
        assert_eq!(metrics.tile_center.0, 300);
        assert_eq!(metrics.tile_center.1, 50);
        assert_eq!(metrics.tile_counts[147], 1600);
        assert_eq!(metrics.snow_tile_count, 1600);
        assert!(metrics.enough_tiles_for_snow());
        assert!(metrics.zone_snow);
        // Not raining, no sandstorm, no desert.
        assert!(!metrics.zone_rain);
        assert!(!metrics.zone_desert);
        assert!(!metrics.zone_sandstorm);
        // The block is a solid rectangle: every window tile of another kind
        // must be untouched (sanity: total active == placed).
        let total: u32 = metrics.tile_counts.iter().sum();
        assert_eq!(total, 1600);
    }

    #[test]
    fn test_DW_1_1_desert_zone_counts() {
        let mut world = fixture_world();
        // Sand far from both beach bands (380 left / 620 right on a 1000-wide
        // world) around the player at tile (500, 50): window x 416..585.
        fill(&mut world, 460, 30, 540, 50, 53);
        let player = player_at(&world, 500, 50);
        let metrics = scan_scene(&world, &player, false, false);
        assert_eq!(metrics.tile_counts[53], 1600);
        assert_eq!(metrics.sand_tile_count, 1600);
        assert_eq!(metrics.ocean_sand_tile_count, 0);
        assert_eq!(metrics.desert_sand_tile_count, 1600);
        assert!(metrics.zone_desert);
        assert!(metrics.surface_atmospherics);
    }

    #[test]
    fn beach_sand_is_subtracted_from_the_desert_count() {
        // Sand in the left beach band (x < 380, above oceanLevel=180) counts
        // as ocean sand: `DesertSandTileCount = Sand - OceanSand`
        // (`SceneMetrics.cs:376-379,665`) — a full beach window yields no
        // desert zone at all.
        let mut world = fixture_world();
        fill(&mut world, 60, 30, 140, 50, 53);
        let player = player_at(&world, 100, 50);
        let metrics = scan_scene(&world, &player, false, false);
        assert_eq!(metrics.sand_tile_count, 1600);
        assert_eq!(metrics.ocean_sand_tile_count, 1600);
        assert_eq!(metrics.desert_sand_tile_count, 0);
        assert!(!metrics.zone_desert);
    }

    #[test]
    fn test_DW_1_1_rain_and_snow_both_true() {
        // `SceneState.cs:102` gates the blizzard on `ZoneRain && ZoneSnow` —
        // the flags must coexist.
        let mut world = fixture_world();
        fill(&mut world, 260, 30, 340, 50, 147);
        let player = player_at(&world, 300, 50);
        let metrics = scan_scene(&world, &player, true, false);
        assert!(metrics.zone_rain, "raining + on the surface");
        assert!(metrics.zone_snow);
    }

    #[test]
    fn sandstorm_zone_requires_desert_surface_and_happening() {
        let mut world = fixture_world();
        fill(&mut world, 460, 30, 540, 50, 53);
        let player = player_at(&world, 500, 50);
        let metrics = scan_scene(&world, &player, true, true);
        // `SceneMetrics.cs:705-710`: the storm zone wins over the rain zone.
        assert!(metrics.zone_sandstorm);
        assert!(!metrics.zone_rain);
        let metrics = scan_scene(&world, &player, true, false);
        assert!(!metrics.zone_sandstorm);
        assert!(metrics.zone_rain);

        // `SceneMetrics.cs:706` reads all three terms: `Sandstorm.Happening`
        // alone is not enough. Happening while NOT in the desert → no zone.
        let player = player_at(&world, 100, 50);
        let metrics = scan_scene(&world, &player, true, true);
        assert!(metrics.surface_atmospherics);
        assert!(!metrics.zone_desert);
        assert!(!metrics.zone_sandstorm);

        // Happening + a desert below the surface (`SurfaceAtmospherics`
        // false) → no zone either.
        let mut world = fixture_world();
        fill(&mut world, 460, 80, 540, 160, 53);
        let player = player_at(&world, 500, 130);
        let metrics = scan_scene(&world, &player, true, true);
        assert!(metrics.zone_desert);
        assert!(!metrics.surface_atmospherics);
        assert!(!metrics.zone_sandstorm);
    }

    #[test]
    fn test_DW_1_1_tile_center_outside_world_empty_scan() {
        let world = fixture_world();
        // Far above-left of the world: the center clamps to (0, 0) and the
        // window is clipped to the world corner.
        let mut player = Player::spawn(&world);
        player.x = -5000.0;
        player.y = -5000.0;
        let metrics = scan_scene(&world, &player, false, false);
        assert_eq!(metrics.tile_center, (0, 0));
        let total: u32 = metrics.tile_counts.iter().sum();
        assert_eq!(total, 0);
        assert!(!metrics.zone_snow && !metrics.zone_desert && !metrics.zone_rain);
        assert!(metrics.surface_atmospherics); // clamped y=0 <= surface

        // Far below the world: the vanilla Y clamp uses maxTilesX (`Utils.cs:1951-1954`,
        // latent bug ported 1:1), so the center lands at (999, 999) — past the
        // 400-tall world — and the whole window clamps away to nothing.
        let mut player = Player::spawn(&world);
        player.x = 50000.0;
        player.y = 50000.0;
        let metrics = scan_scene(&world, &player, false, false);
        assert_eq!(metrics.tile_center, (999, 999));
        let total: u32 = metrics.tile_counts.iter().sum();
        assert_eq!(total, 0);
        assert!(!metrics.surface_atmospherics);
        assert!(!metrics.behind_backwall);
    }

    #[test]
    fn test_DW_1_1_window_clamped_at_world_edge() {
        let mut world = fixture_world();
        // A wall of snow spanning the world's left edge; the player stands at
        // the first column, so the window's left half is cut off.
        fill(&mut world, 0, 30, 200, 50, 147);
        let player = player_at(&world, 0, 50);
        let metrics = scan_scene(&world, &player, false, false);
        // Window at tile center (0, 50): x clamps to 0..85 (85 columns), y to
        // 0..112 — the block's rows 30..50 are fully inside the y range, its
        // columns beyond 85 fall outside the window.
        assert_eq!(metrics.tile_counts[147], 85 * 20);
        assert_eq!(metrics.snow_tile_count, 85 * 20);
        assert!(metrics.zone_snow);
    }

    #[test]
    fn scan_counts_graveyard_minus_sunflowers() {
        // Tombstones (85) minus half the sunflowers (27)
        // (`SceneMetrics.cs:622-623`).
        let mut world = fixture_world();
        fill(&mut world, 260, 30, 280, 50, 85); // 400 tombstones
        fill(&mut world, 300, 30, 304, 50, 27); // 80 sunflowers
        let player = player_at(&world, 300, 50);
        let metrics = scan_scene(&world, &player, false, false);
        assert_eq!(metrics.tile_counts[85], 400);
        assert_eq!(metrics.tile_counts[27], 80);
        assert_eq!(metrics.graveyard_tile_count, 400 - 40);
        assert!(metrics.enough_tiles_for_graveyard());
    }

    #[test]
    fn behind_backwall_reads_the_center_tile_wall() {
        // `SceneMetrics.cs:670-671`: `GetTileSafely(TileCenter).wall > 0`.
        let mut world = fixture_world();
        let player = player_at(&world, 300, 50);
        let metrics = scan_scene(&world, &player, false, false);
        assert!(!metrics.behind_backwall);
        // Give the center tile a backwall without activating it.
        world.tile_mut(300, 50).unwrap().wall = 1;
        let metrics = scan_scene(&world, &player, false, false);
        assert!(metrics.behind_backwall);
    }

    #[test]
    fn test_DW_1_4_scene_forces_wire_through_the_glue() {
        // The env glue parses and applies each force; the lookup closure
        // stands in for the process environment.
        let mut state = SceneState::new();
        let mut storm = Sandstorm::new();
        let vars: Vec<(String, String)> = vec![
            ("TR_SANDSTORM".into(), "0.75".into()),
            ("TR_GRAVEYARD".into(), "0.4".into()),
            ("TR_BLOODMOON".into(), String::new()),
        ];
        apply_scene_forces(&mut state, &mut storm, |var| {
            vars.iter().find(|(k, _)| k == var).map(|(_, v)| v.clone())
        });
        assert_eq!(state.forced_severity, Some(0.75));
        assert_eq!(state.forced_graveyard, Some(0.4));
        assert!(state.blood_moon);
        assert!(storm.happening);
        assert_eq!(storm.severity, 0.75);

        // Junk values are ignored entirely.
        let mut state = SceneState::new();
        let mut storm = Sandstorm::new();
        apply_scene_forces(&mut state, &mut storm, |var| {
            (var == "TR_SANDSTORM").then(|| "garbage".to_string())
        });
        assert_eq!(state.forced_severity, None);
        assert!(!storm.happening);

        // No vars set: nothing changes.
        let mut state = SceneState::new();
        let mut storm = Sandstorm::new();
        apply_scene_forces(&mut state, &mut storm, |_| None);
        assert_eq!(state.forced_severity, None);
        assert_eq!(state.forced_graveyard, None);
        assert!(!state.blood_moon);
        assert!(!storm.happening);
    }

    #[test]
    fn thresholds_match_scene_metrics_statics() {
        // `SceneMetrics.cs:42,48,60,62,64`.
        assert_eq!(thresholds::SNOW_TILE_NORMAL, 1500);
        assert_eq!(thresholds::DESERT_TILE_NORMAL, 1500);
        assert_eq!(thresholds::GRAVEYARD_TILE_MIN, 16);
        assert_eq!(thresholds::GRAVEYARD_TILE_MAX, 36);
        assert_eq!(thresholds::GRAVEYARD_TILE, 28);
        // `SceneMetrics.cs:16` (`ZoneScanSize`).
        assert_eq!(ZONE_SCAN_SIZE, (169, 124));
    }

    /// A headless App on a 1000x400 world with the camera (the TR_NOPLAYER
    /// scan center) on tile (300, 50) and 400 tombstones in the window.
    fn graveyard_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = fixture_world();
        fill(&mut app.world, 260, 30, 280, 50, 85); // 400 tombstones
        app.camera = Vec2::new(300.0 * 16.0, 50.0 * 16.0);
        app
    }

    const SCREEN: Vec2 = Vec2::new(1280.0, 720.0);

    #[test]
    fn update_scene_scans_updates_state_and_drives_the_filter() {
        let mut app = graveyard_app();
        assert!(app.scene_state.skip_transitions, "fresh state = load frame");
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        // Scan -> SceneState::update: the tombstones drove the graveyard
        // intensity to its target and the skip flag flipped (`:62`).
        assert_eq!(app.scene_state.graveyard_visual_intensity, 1.0);
        assert!(!app.scene_state.skip_transitions);
        // Activation frame: `Filter.Activate` latches `_globalOpacity` 0
        // (`Filter.cs:37-42`), so nothing renders yet.
        assert!(
            app.filter_driver.output.is_none(),
            "activation frame draws no filter (`Filter.cs:37-42`)"
        );
        // Next frame `Filter.Update` pushes the snapped Opacity into
        // `_globalOpacity` (`Filter.cs:20-24`, `FilterManager.cs:105`).
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        // -> driver: the graveyard filter won, centred on the scan centre.
        let out = app.filter_driver.output.expect("graveyard filter runs");
        assert_eq!(out.pass_index, tr_render::PassId::GRAVEYARD.0);
        assert_eq!(out.target_pos, [4800.0, 800.0], "metrics.center = camera");
        assert_eq!(out.screen_resolution, [1280.0, 720.0]);
    }

    /// The capture gate has TWO halves (`Main.cs:17161-17165` DoUpdate return
    /// + `:64229-64232` UpdateSceneMetrics return). While capturing the whole
    /// world update freezes (EmitDust/SceneState.Update/sim skip — ported at
    /// `app/frame.rs:885`), so the production path never reaches update_scene.
    /// This test pins only the in-function metrics guard: a direct call while
    /// capturing keeps the parked metrics (no rescan). It deliberately does
    /// NOT bless the update half (SceneState.Update / the driver) that still
    /// runs on such a direct call — that combination is unreachable in-game
    /// because `Main.DoUpdate` returns first (`:17161-17165`); a13-scan-02-3.
    #[test]
    fn s1_e_17_capturing_freezes_the_scan() {
        let mut app = graveyard_app();
        // Park a live graveyard scan first.
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        assert_eq!(app.scene_state.graveyard_visual_intensity, 1.0);
        let parked = app.scene_metrics.clone();
        // Start a capture (the queue machine's active flag is the gate).
        let settings = crate::capture::CaptureSettings {
            area: crate::capture::CaptureRect::new(0, 0, 10, 10),
            ..Default::default()
        };
        app.capture.capture(settings).unwrap();
        assert!(app.capture.is_capturing());
        // Remove the tombstones: a live rescan would drop the graveyard
        // zone; the frozen scan must keep the parked metrics.
        fill(&mut app.world, 260, 30, 280, 50, 0);
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        // The scan froze: the parked metrics survived the tile removal.
        assert_eq!(app.scene_metrics, parked, "no rescan while capturing");
    }

    #[test]
    fn update_scene_hands_the_pre_update_skip_flag_to_the_driver() {
        // The load frame snaps `Filter.Opacity` to 1 (`SceneState.cs:401-411`)
        // and clears `skipTransitions` after `update`; the activation frame
        // still latches `_globalOpacity` 0 (`Filter.cs:37-42`), so the snap
        // becomes visible on the next `Filter.Update` (`Filter.cs:20-24`).
        let mut app = graveyard_app();
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        assert!(
            app.filter_driver.output.is_none(),
            "activation frame latches global opacity 0"
        );
        assert_eq!(
            app.filter_driver
                .board
                .state_opacity(tr_core::scene::FilterId::Graveyard),
            1.0,
            "skipTransitions snapped the live Opacity"
        );
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        assert_eq!(app.filter_driver.output.unwrap().opacity, 1.0, "snap");

        let mut app = graveyard_app();
        app.scene_state.skip_transitions = false; // not the load frame
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        assert!(
            app.filter_driver.output.is_none(),
            "activation frame latches global opacity 0"
        );
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        assert!(
            app.filter_driver.output.is_none(),
            "one-frame `_globalOpacity` lag (`Filter.cs:20-24`)"
        );
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        let fading = app.filter_driver.output.expect("fade-in visible").opacity;
        assert!(
            fading > 0.0 && fading < 1.0,
            "no snap without skipTransitions: {fading}"
        );
    }

    #[test]
    fn update_scene_ramps_the_blizzard_loop_emitter() {
        // M6-AUDIO-1: `SceneState.cs:189-253`'s sound half — a snowy, raining
        // surface scene ramps `_blizzardSoundVolume` toward 1 and splits it by
        // `min(1, cloudAlpha*2) * outsideWeatherEffectIntensity`; an ordinary
        // forest scene leaves the pair muted.
        let mut app = flow_app(None, vec![], vec![]);
        app.world = fixture_world();
        // 169x124 window of snow (tile 147) around the camera, well over the
        // 1500-tile threshold (`SceneMetrics.cs:42`), on the surface.
        // The y span keeps clear of the world's top edge (the fixture's
        // `world_surface` is 100, the camera at 50).
        let (cx, cy) = (300, 50);
        fill(&mut app.world, cx - 90, cy - 40, cx + 90, cy + 40, 147);
        app.camera = Vec2::new(cx as f32 * 16.0, cy as f32 * 16.0);
        app.rain.set_raining_for_test(true);
        // `SceneState.MoveTowards` (`SceneState.cs:472-491`) SNAPS on the load
        // frame (`skipTransitions`), which would jump the loop to 1.0 on the
        // first tick; the witness pins the +0.01 ramp, so start past the load
        // frame like the live game does from tick 2 on.
        app.scene_state.skip_transitions = false;
        let mut blizzard = 0.0f32;
        for _ in 0..5 {
            update_scene(&mut app, 1.0 / 60.0, SCREEN);
            blizzard = app.scene_state.blizzard_sound_volume;
        }
        assert!(blizzard > 0.04 && blizzard < 0.06, "ramped {blizzard}");
        // And the pair mutes when the zone passes.
        app.rain.set_raining_for_test(false);
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        let off = app.scene_state.blizzard_sound_volume;
        assert!(off < blizzard, "the fade reverses: {off} < {blizzard}");
    }

    #[test]
    fn update_scene_without_conditions_runs_no_tint_filter() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = fixture_world();
        app.camera = Vec2::new(300.0 * 16.0, 50.0 * 16.0);
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        assert!(app.filter_driver.output.is_none());
        assert!(!app.scene_state.skip_transitions);
    }

    #[test]
    fn update_scene_feeds_the_driver_gates_from_settings() {
        let mut app = graveyard_app();
        app.settings.use_storm_effects = false;
        app.settings.use_heat_distortion = false;
        app.settings.wave_quality = 0;
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        // (A TR_* pin set in the test environment would override; unset here.)
        if !crate::env::present_raw("TR_STORM") {
            assert!(!app.filter_driver.use_storm_effects);
        }
        if !crate::env::present_raw("TR_HEAT") {
            assert!(!app.filter_driver.use_heat_distortion);
        }
        if !crate::env::present_raw("TR_WAVES") {
            assert_eq!(app.filter_driver.wave_quality, 0);
        }
    }

    #[test]
    fn scan_npc_positions_counts_the_town_rect_and_keeps_the_closest() {
        // `SceneMetrics.cs:734-752`: `TownNPCRectSize` is the ±1920x1200 box
        // around `Center`; a resident outside it does not count, and per-type
        // slots keep the nearest `Center`.
        let world = fixture_world();
        let center = [500.0 * 16.0, 50.0 * 16.0];
        let mut near = Npc::new(NpcKind::Merchant, center[0] + 10.0, center[1], 1, 0.0);
        near.hp = near.max_hp;
        // The half-extent is 1920 px: +2000 px is outside, +1900 inside.
        let mut far = Npc::new(NpcKind::Nurse, center[0] + 2000.0, center[1], 1, 0.0);
        far.hp = far.max_hp;
        let mut edge = Npc::new(NpcKind::Dryad, center[0] + 1900.0, center[1], 1, 0.0);
        edge.hp = edge.max_hp;
        // A non-town NPC (zombie) rides the closest table but not the count.
        let mut mob = Npc::new(NpcKind::Zombie, center[0] - 100.0, center[1], 1, 0.0);
        mob.hp = mob.max_hp;
        // A town NPC the C# `townNPC` flag counts but the port's housing set
        // drops: the Wizard (108) must still raise the count, so this witness
        // distinguishes `is_town_npc_flag` from `is_town_npc`.
        let mut wizard = Npc::new(NpcKind::Wizard, center[0] + 20.0, center[1], 1, 0.0);
        wizard.hp = wizard.max_hp;
        let metrics = scan_scene_full(
            &world,
            center,
            false,
            false,
            false,
            None,
            &[
                near.clone(),
                far.clone(),
                edge.clone(),
                mob.clone(),
                wizard.clone(),
            ],
        );
        assert_eq!(
            metrics.town_npc_count, 3,
            "the merchant, the dryad and the wizard"
        );
        let merchant = metrics.closest_npc_position[NpcKind::Merchant.net_id() as usize];
        assert_eq!(merchant[0], near.center().0);
        let nurse = metrics.closest_npc_position[NpcKind::Nurse.net_id() as usize];
        assert_eq!(
            nurse[0],
            far.center().0,
            "still recorded outside the town rect"
        );
        // A dead NPC contributes nothing.
        let mut dead = Npc::new(NpcKind::Guide, center[0], center[1], 1, 0.0);
        dead.hp = 0;
        let metrics = scan_scene_full(&world, center, false, false, false, None, &[dead]);
        assert_eq!(metrics.town_npc_count, 0);
        assert_eq!(
            metrics.closest_npc_position[NpcKind::Guide.net_id() as usize],
            [0.0, 0.0]
        );
    }

    #[test]
    fn scan_on_screen_tiles_reads_the_clock_fountain_and_monoliths() {
        // `SceneMetrics.cs:453-584`: the visual-area pass.
        let mut world = fixture_world();
        // The clock (104) and the monoliths sit at the scan centre (300..305,
        // 50), inside the 169x124 zone window: the zone pass never reads them
        // and only the visual rect drawn by the caller (`area`) records them.
        set_tile(&mut world, 300, 50, 104);
        set_tile(&mut world, 301, 50, 207);
        world.tile_mut(301, 50).unwrap().frame_y = 72; // flowing
        world.tile_mut(301, 50).unwrap().frame_x = 36 * 1; // fountain colour 12
        set_tile(&mut world, 302, 50, 410);
        world.tile_mut(302, 50).unwrap().frame_y = 56;
        world.tile_mut(302, 50).unwrap().frame_x = 36 * 2; // monolith type 2
        set_tile(&mut world, 303, 50, 480);
        world.tile_mut(303, 50).unwrap().frame_y = 54;
        set_tile(&mut world, 304, 50, 658);
        world.tile_mut(304, 50).unwrap().frame_y = 54; // shimmer state 1
        set_tile(&mut world, 305, 50, 139);
        world.tile_mut(305, 50).unwrap().frame_x = 36;
        world.tile_mut(305, 50).unwrap().frame_y = 36 * 7; // music box 7
        let center = [300.0 * 16.0, 50.0 * 16.0];
        let metrics = scan_scene_full(
            &world,
            center,
            false,
            false,
            false,
            Some((290, 40, 320, 60)),
            &[],
        );
        assert!(metrics.has_clock);
        assert_eq!(metrics.active_fountain_color, 12);
        assert_eq!(metrics.active_monolith_type, 2);
        assert!(metrics.blood_moon_monolith);
        assert_eq!(metrics.shimmer_monolith_state, 1);
        assert_eq!(metrics.active_music_box, 7);
        // No visual area = the pass does not run (the C#'s
        // `settings.VisualScanArea` is `HasValue`-gated, `:336`).
        let metrics = scan_scene_full(&world, center, false, false, false, None, &[]);
        assert!(!metrics.has_clock);
        assert_eq!(metrics.active_fountain_color, -1);
        // A fountain with a non-flowing frame leaves the colour alone.
        let mut world = fixture_world();
        set_tile(&mut world, 300, 50, 207);
        world.tile_mut(300, 50).unwrap().frame_y = 0;
        let metrics = scan_scene_full(
            &world,
            center,
            false,
            false,
            false,
            Some((290, 40, 320, 60)),
            &[],
        );
        assert_eq!(metrics.active_fountain_color, -1);
    }

    #[test]
    fn the_ore_finder_keeps_the_highest_priority_nearest_ore() {
        // `SceneMetrics.cs:874-893`: `UpdateOreFinder` from `ScanTiles`; the
        // priority table is `Main.tileOreFinderPriority` (`Main.cs:6687-6722`,
        // `SetTileValue`)
        // — copper 7 is 200, iron 6 is 220, gold 8 is 260.
        let mut world = fixture_world();
        let center = [300.0 * 16.0, 50.0 * 16.0];
        // Far gold vs near copper: the priority wins over the distance.
        set_tile(&mut world, 300, 50, 7);
        set_tile(&mut world, 320, 50, 8);
        let metrics = scan_scene_full(&world, center, false, false, false, None, &[]);
        assert_eq!(metrics.best_ore_type, 8);
        assert_eq!(metrics.best_ore_position, (320, 50));
        // Two equal-priority ores: the nearer one wins.
        let mut world = fixture_world();
        set_tile(&mut world, 300, 50, 7);
        set_tile(&mut world, 310, 50, 7);
        let metrics = scan_scene_full(&world, center, false, false, false, None, &[]);
        assert_eq!(metrics.best_ore_position, (300, 50));
        // `IsValidForOreFinder`: tile 227 outside frames 272..=374 is skipped.
        let mut world = fixture_world();
        set_tile(&mut world, 300, 50, 227);
        world.tile_mut(300, 50).unwrap().frame_x = 100;
        let metrics = scan_scene_full(&world, center, false, false, false, None, &[]);
        assert_eq!(metrics.best_ore_type, -1);
        world.tile_mut(300, 50).unwrap().frame_x = 300;
        let metrics = scan_scene_full(&world, center, false, false, false, None, &[]);
        assert_eq!(metrics.best_ore_type, 227);
    }

    /// C0611 — the row-major scan must keep the C# x-outer/y-inner tie order
    /// for equal-priority, equal-distance ores: the smaller x wins. Here
    /// (301, 49) is visited first row-major, but C#'s x-outer loop reaches
    /// (299, 51) first (both distance² = 2 from the tile centre (300, 50)).
    #[test]
    fn a5_c0611_scan_tiles_keeps_csharp_ore_tie_order() {
        let mut world = fixture_world();
        let center = [300.0 * 16.0, 50.0 * 16.0];
        set_tile(&mut world, 301, 49, 7);
        set_tile(&mut world, 299, 51, 7);
        let metrics = scan_scene_full(&world, center, false, false, false, None, &[]);
        assert_eq!(metrics.best_ore_type, 7);
        assert_eq!(
            metrics.best_ore_position,
            (299, 51),
            "the x-major earlier ore wins the equal-distance tie (SceneMetrics.cs:358/886)"
        );
    }

    /// `Graphics/Camera.cs:12-14` + `SpriteViewMatrix.cs:149-151` +
    /// `Main.cs:63704`: the scaled view rect is built from the render zoom
    /// `ForcedMinimumZoom * zoom` (not the bare zoom) with the `1/128`
    /// quantized zoom and banker's-rounded translation. On a 2560x1200
    /// screen the floor is 2560/1920 = 4/3: q = round(128 * 4/3)/128 =
    /// 171/128, translation = (round(1280 - 1280/q), round(600 - 600/q)) =
    /// (322, 151), so ScaledSize = (1916, 898) — NOT the bare screen/zoom
    /// (2560, 1200) the old code used.
    #[test]
    fn the_scaled_view_rect_uses_the_render_zoom_and_translation_rounding() {
        let screen = Vec2::new(2560.0, 1200.0);
        let camera = Vec2::new(10000.0, 5000.0);
        let (pos, size) = camera_scaled_rect(camera, screen, 1.0);
        assert_eq!(size, Vec2::new(1916.0, 898.0), "ScaledSize at floor 4/3");
        assert_eq!(pos, Vec2::new(9042.0, 4551.0), "ScaledPosition = screenPosition + translation");
        // Zoom 2: render zoom 8/3 -> q = round(341.33)/128 = 341/128,
        // translation = (800, 375), ScaledSize = (960, 450).
        let (pos, size) = camera_scaled_rect(camera, screen, 2.0);
        assert_eq!(size, Vec2::new(960.0, 450.0));
        assert_eq!(pos, Vec2::new(9520.0, 4775.0));
        // At or below 1920x1200 the floor is 1: translation 0 and the view
        // is the plain screen rect around the camera.
        let small = Vec2::new(1280.0, 720.0);
        let (pos, size) = camera_scaled_rect(camera, small, 1.0);
        assert_eq!(size, small);
        assert_eq!(pos, camera - small * 0.5);
    }

    /// `Main.GetAreaToLight()` (`Main.cs:65647-65653`): the scaled rect only
    /// under `Lighting.UsingNewLighting` (`LightMode::Color`); White/Retro/
    /// Trippy scan the unscaled screen rect (camera - screen/2, size = screen).
    #[test]
    fn get_area_to_light_switches_to_the_unscaled_rect_in_legacy_modes() {
        use tr_core::lighting::LightMode;
        let screen = Vec2::new(1280.0, 720.0);
        let camera = Vec2::new(4800.0, 800.0);
        // Color, zoom 2: ScaledPosition (4480, 620), ScaledSize (640, 360),
        // so max (5120, 980): floor(/16) -> (280, 38) .. (320, 61) + 2.
        assert_eq!(
            get_area_to_light(LightMode::Color, camera, screen, 2.0),
            (279, 37, 322, 63)
        );
        // Legacy modes: UnscaledPosition (4160, 440) + screen (1280, 720), so
        // max (5440, 1160): floor(/16) -> (260, 27) .. (340, 72) + 2.
        for mode in [LightMode::White, LightMode::Retro, LightMode::Trippy] {
            assert_eq!(
                get_area_to_light(mode, camera, screen, 2.0),
                (259, 26, 342, 74),
                "{mode:?} scans the unscaled rect"
            );
        }
    }

    /// A09-0210 / `SceneMetrics.AddPlayerEffects` (`SceneMetrics.cs:757-776`):
    /// only the WORN `player.musicBox`/`musicBoxSilence` feed ActiveMusicBox /
    /// MusicBoxSilence; the held hotbar item is never read, so selecting a
    /// music box (or the 6146 silence box) must not change the scene metrics.
    #[test]
    fn a09_0210_held_music_box_does_not_feed_scene_music_box() {
        let mut app = graveyard_app();
        for kind in [562u16, 1596, 1610, 6146] {
            app.inventory[app.selected] = crate::item::ItemSlot {
                kind,
                name: "",
                count: 1,
                prefix: 0,
            };
            update_scene(&mut app, 1.0 / 60.0, SCREEN);
            assert_eq!(
                app.scene_metrics.active_music_box, -1,
                "held {kind} is not a worn music box"
            );
            assert!(
                !app.scene_metrics.music_box_silence,
                "held {kind} is not a worn silence box"
            );
        }
        // The worn box still feeds the metrics (`:769-776`).
        let mut worn = player_at(&app.world, 300, 50);
        worn.music_box = 7;
        worn.music_box_silence = true;
        app.player = Some(worn);
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        assert_eq!(app.scene_metrics.active_music_box, 7);
        assert!(app.scene_metrics.music_box_silence);
    }

    /// A09-0209 / `Player.DoUnbreakableWallScan` (`Player.cs:25816`,
    /// `:28837-28855`) + `UnbreakableWallScan.NetModule` (`:21-27`): the host
    /// scans every remote player at its own center and broadcasts module 14
    /// with that peer's slot (not the host's `local_id = 0`), once per flip.
    #[test]
    fn a09_0209_host_scans_remote_players_by_their_own_slot() {
        let mut world = World::new("unbreakable".into(), 400, 400);
        // Ring of wall 350 painted 16 at radius 6 around tile (100, 100).
        for d in 0..360 {
            let a = (d as f32).to_radians();
            let x = 100 + (6.0 * a.cos()).round() as i32;
            let y = 100 + (6.0 * a.sin()).round() as i32;
            if let Some(t) = world.tile_mut(x, y) {
                t.wall = 350;
            }
            world.set_wall_paint(x, y, 16);
        }
        let peer_at = |tx: i32, ty: i32, id: u32| crate::net::PlayerNet {
            id,
            x: tx as f32 * 16.0 - player::WIDTH * 0.5,
            y: ty as f32 * 16.0 - player::HEIGHT * 0.5,
            ..Default::default()
        };
        let mut remotes = std::collections::HashMap::new();
        remotes.insert(3u32, peer_at(100, 100, 3)); // inside the ring
        remotes.insert(1u32, peer_at(200, 200, 1)); // outside
        let mut latch = std::collections::HashMap::new();
        // `Main.dualDungeonsSeed` gate (`Player.cs:28839`): no seed, no flip.
        assert!(host_remote_unbreakable_wall_flips(&world, &remotes, &mut latch).is_empty());
        world
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS);
        let flips = host_remote_unbreakable_wall_flips(&world, &remotes, &mut latch);
        let got: Vec<(u8, bool)> = flips.iter().map(|f| (f.player, f.inside)).collect();
        assert_eq!(got, vec![(3, true)], "slot 3's own flag, not slot 0");
        // Unchanged next tick: no repeated broadcast.
        assert!(host_remote_unbreakable_wall_flips(&world, &remotes, &mut latch).is_empty());
        // Peer 3 walks out: a false flip is broadcast for slot 3.
        remotes.insert(3u32, peer_at(200, 200, 3));
        let flips = host_remote_unbreakable_wall_flips(&world, &remotes, &mut latch);
        let got: Vec<(u8, bool)> = flips.iter().map(|f| (f.player, f.inside)).collect();
        assert_eq!(got, vec![(3, false)]);
        // Disconnect drops the latch, so a reused slot starts from false and
        // broadcasts true again when the new peer is inside.
        remotes.remove(&3);
        assert!(host_remote_unbreakable_wall_flips(&world, &remotes, &mut latch).is_empty());
        assert!(!latch.contains_key(&3));
        remotes.insert(3u32, peer_at(100, 100, 3));
        let flips = host_remote_unbreakable_wall_flips(&world, &remotes, &mut latch);
        assert_eq!(
            flips.iter().map(|f| (f.player, f.inside)).collect::<Vec<_>>(),
            vec![(3, true)]
        );
    }

    fn keyboard_front(tail: crate::app::flow::KeyboardTail) -> crate::app::flow::FrontScreen {
        use crate::app::flow::{FrontScreen, KeyboardSession};
        let request = crate::ui::keyboard::Request {
            label: crate::ui::keyboard::enter_character_name(),
            initial: String::new(),
            allow_empty: false,
            max_length: 20,
            context: crate::ui::keyboard::Context::Text,
        };
        let state = crate::ui::keyboard::KeyboardState::new(&request);
        FrontScreen::Keyboard(Box::new(KeyboardSession {
            request,
            state,
            back: None,
            tail,
            rename_index: None,
            text_tint: [1.0; 4],
        }))
    }

    /// C1050: the debug command/loadout search bars are `Main.InGameUI`
    /// overlays (in-world, not `Main.gameMenu`), matching `weather_game_menu`
    /// and `app/frame.rs`'s predicate; a real front-end keyboard stays menu.
    #[test]
    fn a5_c1050_debug_keyboards_are_in_world_for_game_menu() {
        use crate::app::flow::KeyboardTail;
        for tail in [
            KeyboardTail::ChestRename,
            KeyboardTail::SignEdit,
            KeyboardTail::DebugCommandSearch,
            KeyboardTail::DebugLoadoutSearch,
        ] {
            let front = keyboard_front(tail);
            assert!(!game_menu(false, Some(&front)), "{tail:?} is in-world");
            assert!(game_menu(true, Some(&front)), "menu_present still wins");
        }
        for tail in [KeyboardTail::Rename, KeyboardTail::WorldRename] {
            let front = keyboard_front(tail);
            assert!(game_menu(false, Some(&front)), "{tail:?} is a menu screen");
        }
        assert!(!game_menu(false, None));
        assert!(game_menu(
            false,
            Some(&crate::app::flow::FrontScreen::CharSelect)
        ));
    }

    /// C1049: scanning into a caller-owned `SceneMetrics` keeps the three big
    /// `Vec` allocations and resets every field in place (a dirty reused
    /// object must equal a fresh scan of the clean world).
    #[test]
    fn a5_c1049_scan_reuses_metrics_buffers_and_resets_all_fields() {
        let mut world = fixture_world();
        fill(&mut world, 260, 30, 280, 50, 85); // 400 tombstones
        fill(&mut world, 300, 30, 304, 50, 27); // 80 sunflowers
        set_tile(&mut world, 301, 50, 53); // sand
        set_tile(&mut world, 302, 50, 147); // snow
        set_tile(&mut world, 303, 50, 104); // clock (visual area)
        let center = [300.0 * 16.0, 50.0 * 16.0];

        let mut reused = SceneMetrics::new();
        let tile_ptr = reused.tile_counts.as_ptr();
        let banner_ptr = reused.npc_banner_buff.as_ptr();
        let npc_ptr = reused.closest_npc_position.as_ptr();
        reused.inside_unbreakable_walls = true;
        reused.deerclops_hostile = true;
        reused.headcovered = true;
        reused.active_music_box = 7;
        reused.music_box_silence = true;
        reused.echo_monolith = true;
        reused.curse_progress_needed = 3;
        reused.screen_darkness_npcs
            .push(tr_core::scene::ScreenDarknessNpc::default());
        reused.closest_npc_position[17] = [1.0, 1.0];
        reused.tile_counts[53] = 999;
        reused.npc_banner_buff[0] = true;
        reused.best_ore_type = 7;
        reused.best_ore_dist_sq = 5;

        scan_scene_full_into(
            &mut reused,
            &world,
            center,
            true,
            true,
            true,
            Some((290, 40, 320, 60)),
            &[],
        );
        assert_eq!(reused.tile_counts.as_ptr(), tile_ptr, "tile_counts reused");
        assert_eq!(reused.npc_banner_buff.as_ptr(), banner_ptr);
        assert_eq!(reused.closest_npc_position.as_ptr(), npc_ptr);
        assert!(reused.graveyard_tile_count > 0);
        assert!(reused.has_clock);
        assert!(reused.player_shimmering);
        assert!(!reused.inside_unbreakable_walls);
        assert!(!reused.deerclops_hostile);
        assert!(!reused.headcovered);
        assert_eq!(reused.active_music_box, -1);
        assert!(!reused.music_box_silence);
        assert!(!reused.echo_monolith);
        assert_eq!(reused.curse_progress_needed, 0);
        assert!(reused.screen_darkness_npcs.is_empty());
        assert_eq!(reused.closest_npc_position[17], [0.0, 0.0]);
        assert_eq!(reused.tile_counts[53], 1, "stale 999 cleared");
        assert!(!reused.npc_banner_buff[0]);
        assert_eq!(reused.best_ore_type, -1);
        assert_eq!(reused.best_ore_dist_sq, i32::MAX);

        let clean = fixture_world();
        scan_scene_full_into(&mut reused, &clean, center, false, false, false, None, &[]);
        let fresh = scan_scene_full(&clean, center, false, false, false, None, &[]);
        assert_eq!(reused, fresh, "reused metrics must match a fresh scan");
        assert_eq!(reused.tile_counts.as_ptr(), tile_ptr, "kept after rescan");

        // update_scene's frame path still produces the same metrics.
        let mut app = graveyard_app();
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        assert!(app.scene_metrics.graveyard_tile_count > 0);
        let again = app.scene_metrics.clone();
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        assert_eq!(app.scene_metrics.graveyard_tile_count, again.graveyard_tile_count);
    }

    /// C1051: the TR_ scene-force pins parse once (cached) and the cached
    /// values re-apply after a state reset without another env lookup.
    #[test]
    fn a5_c1051_scene_force_pins_parsed_once_and_reapplied() {
        let mut lookups = 0;
        let pins = parse_scene_force_pins(|var| {
            lookups += 1;
            match var {
                "TR_SANDSTORM" => Some("0.75".to_string()),
                "TR_GRAVEYARD" => Some("0.4".to_string()),
                "TR_BLOODMOON" => Some(String::new()),
                _ => None,
            }
        });
        assert_eq!(lookups, 3, "one lookup per pin");
        assert_eq!(pins.len(), 3);
        let mut state = SceneState::new();
        let mut storm = Sandstorm::new();
        apply_scene_force_pins(&mut state, &mut storm, &pins);
        assert_eq!(state.forced_severity, Some(0.75));
        assert_eq!(state.forced_graveyard, Some(0.4));
        assert!(state.blood_moon);
        assert!(storm.happening);
        assert_eq!(storm.severity, 0.75);
        state.reset();
        let mut storm = Sandstorm::new();
        apply_scene_force_pins(&mut state, &mut storm, &pins);
        assert_eq!(lookups, 3, "re-apply uses the cached parse");
        assert_eq!(state.forced_severity, Some(0.75));
        assert_eq!(state.forced_graveyard, Some(0.4));
        assert!(state.blood_moon);
    }

    /// C1053 / C1054: `NPC.IsDeerclopsHostile` (`NPC.cs:44494`) rejects a
    /// dead/inactive tracked Deerclops (`!nPC.active` ↔ `hp <= 0` here) before
    /// reading its `ai[0]`/rect, so a corpse waiting for retain does not keep
    /// `deerclops_hostile` true.
    fn deerclops_hostile_for(hp: i32, ai0: f32) -> bool {
        let mut app = graveyard_app();
        let mut boss = Npc::new(
            NpcKind::Deerclops,
            300.0 * 16.0,
            50.0 * 16.0,
            1,
            0.0,
        );
        boss.hp = hp;
        boss.ai[0] = ai0;
        app.npcs = vec![boss];
        update_scene(&mut app, 1.0 / 60.0, SCREEN);
        app.scene_metrics.deerclops_hostile
    }

    #[test]
    fn a5_c1053_deerclops_hostile_requires_live_boss() {
        assert!(!deerclops_hostile_for(0, 0.0), "dead boss is inactive");
        assert!(!deerclops_hostile_for(-5, 0.0));
        assert!(deerclops_hostile_for(100, 0.0), "live boss is hostile");
    }

    #[test]
    fn a5_c1054_deerclops_hostile_ignores_zero_hp_row() {
        // A corpse in leaving state 6 (or any state) is not active: C# returns
        // false at `:44494` before the state/rect checks.
        assert!(!deerclops_hostile_for(0, 6.0));
        assert!(!deerclops_hostile_for(0, 7.0));
        assert!(!deerclops_hostile_for(0, 8.0));
    }
}
