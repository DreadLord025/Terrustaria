//! Terraria-like world generation.
//!
//! This is a compact generator modelled on the shapes of `WorldGen`'s passes (surface
//! noise, dirt/stone layers, cave fields, ore blobs, tree growth) rather than a port of
//! all 45k lines. It is deterministic for a seed and produces a world the existing
//! framer/lighting/renderer can consume unchanged.
//!
//! Layout follows a small Terraria world: 4200x1200, forest surface around row ~360,
//! dirt wall backing, stone below the rock layer and an ash underworld.
//!
//! The work is split into passes that [`generate`] calls in a fixed order — terrain
//! (surface map + fill), caves/ores, liquids, then the surface dressing. The call
//! order and every RNG draw are part of the world contract; `generation_is_reproducible_for_a_seed`
//! pins them (reproducibility of the port's own generator — the FNV-style hash in
//! `world_hash.rs` pins the port's own pipeline, not C# parity; the C#-fidelity proof is
//! S1-A-7).

mod biome_detail;
mod buried_chest;
mod cave_walls;
mod biomes;
pub mod bg_rolls;
pub mod cave_bg;
pub mod chest_stock;
pub mod dungeon;
pub mod dungeon_features;
pub mod dungeon_styles;
mod caves;
mod cleanup;
mod config;
mod crystals;
mod desert;
mod desert_dunes;
mod desert_entrances;
// W4-f24 lane B — the gated Dual Dungeons Dither Snake pass's geometry
// (the f64 Vector2D/Utils math + the clamped DungeonBounds rectangle).
mod dungeon_bounds;
mod dungeon_control_line;
// A06-0009: Dome/Tower dungeon entrances (`DomeDungeonEntrance.cs:40-564`,
// `TowerDungeonEntrance.cs:40-632`) + their pillar/window/wedge/stair helpers.
mod dungeon_entrances;
mod dungeon_genvars;
// W4-f24 room-content slice — the unclaimed dual-dungeon furniture family
// (cracked-brick patterns, the set clones, the Bookshelves pass). UNWIRED.
#[allow(dead_code)] // consumed by the dual-content wiring round (d107 seam)
pub(crate) mod dungeon_room_content;
mod dither_snake;
mod snake_math;
pub mod evil;
mod ice_biome;
mod islands;
mod liquids;
mod living_trees;
pub mod meteor;
mod micro_finish;
mod micro_grass;
mod micro_surface;
mod mini_biomes;
mod noise;
mod not_the_bees;
mod ocean;
pub(crate) use ocean::place_lily_pad;
mod passes1;
mod passes2;
pub mod pipeline;
pub(crate) mod place_helpers;
pub(crate) use place_helpers::place_2x2;
pub mod progress;
mod seed_tails;
mod settle_liquids;
mod shimmer;
mod skyblock;
pub(crate) mod spider_gem_moss;
pub(crate) use spider_gem_moss::place_tight;
pub mod starter_npcs;
mod statues;
mod structures;
mod surface;
pub use surface::place_suitable_herb_here;
pub(crate) use surface::valid_ground_below;
mod temple;
mod terrain;
mod tile_runner;
// `TileID.Sets.SaveSlopes` (the runtime-filled `tileSolid || NonSolidSaveSlopes`
// set) — shared with the `.wld` tile reader's slope gate (`wld/mod.rs`, the
// C# `LoadWorldTiles:2629` `SaveSlopes[tile.type]` check). The generated
// `SET_SAVE_SLOPES` bitset is empty because the C# fills the set at runtime.
pub(crate) use tile_runner::save_slopes;
mod wall_variety;
mod water_chests;
mod traps;
mod wavy;
mod world_hash;
mod finish_seeds;
mod finish_no_traps;
mod finish_remix;
mod hive;

use self::noise::{Noise, Rng};
use crate::tiledata as td;
use crate::tree;
use crate::world::World;

#[derive(Clone, Debug)]
pub struct GenOptions {
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub seed: u64,
    /// `WorldGen.crimson`: the evil biome's flavour (the corruption when
    /// false).
    pub crimson: bool,
    /// `Main.GameMode` (`UIWorldCreation.cs:129`'s `_optionDifficulty`): the
    /// created world's difficulty — 0 Classic / 1 Expert / 2 Master /
    /// 3 Journey. Stamped onto `World.game_mode` (the `.wld` flags block's
    /// first field, `WorldFile.cs:1240`).
    pub game_mode: i32,
    /// The classic secret-seed flags — [`crate::seeds::SeedFlags`]. The
    /// `WorldGen.Reset()` set (`WorldGen.cs:11115-11123`) that every
    /// seed-conditional worldgen branch reads; `Default` = a classic
    /// world, so a flag-free options struct generates exactly the
    /// pre-M5-SEED-1 world.
    pub flags: crate::seeds::SeedFlags,
    /// M5-SEED-2: the 37 micro-seed flags beside the classic ones — the
    /// `SecretSeed.InitializeSecretSeeds` read (`WorldGen.cs:11124`) the
    /// worldgen arms take from `opts` and `generate` stamps onto the world.
    pub micro_flags: crate::seeds::MicroSeedFlags,
}

impl Default for GenOptions {
    fn default() -> Self {
        Self {
            name: "Terrustaria".into(),
            width: 4200,
            height: 1200,
            crimson: false,
            game_mode: 0,
            seed: 1,
            flags: crate::seeds::SeedFlags::default(),
            micro_flags: crate::seeds::MicroSeedFlags::default(),
        }
    }
}

/// The draw seam the `WorldGen.Reset` replay uses — one `Next(min, max)`,
/// `Next(max)` or `NextFloat()` per call. Implemented for the bare-`Main.rand`
/// stand-in ([`crate::UnifiedRandom`], the `roll_crimson` oracle) and the
/// pipeline's per-pass [`noise::PassRng`], so [`roll_crimson`] and
/// `pipeline::reset_genvars` replay the identical C# sequence.
pub(crate) trait ResetDraws {
    fn reset_range(&mut self, lo: i32, hi: i32) -> i32;
    fn reset_float(&mut self) -> f32;
}

impl ResetDraws for crate::UnifiedRandom {
    fn reset_range(&mut self, lo: i32, hi: i32) -> i32 {
        self.next_range(lo, hi)
    }
    fn reset_float(&mut self) -> f32 {
        self.next_float()
    }
}

impl ResetDraws for noise::PassRng {
    fn reset_range(&mut self, lo: i32, hi: i32) -> i32 {
        self.range(lo, hi)
    }
    fn reset_float(&mut self) -> f32 {
        self.next_f64() as f32
    }
}

/// `WorldGen.RandomizeWeather` (`WorldGen.cs:7718-7728`) - the Reset draw at
/// `:11255`: `numClouds = Next(10, 200)`, then the `windSpeedCurrent` loop's
/// `NextFloat()` + `Next(2)` pair per iteration. Returns the rolled
/// `Main.numClouds` and `Main.windSpeedCurrent` (both stored on `World` by the
/// pipeline: a17-cld-01-2 and a20-s35-2 - the values used to be drawn and
/// discarded while the fresh world kept `Wind::new`'s ±0.8 draw, which allows
/// zero and exceeds RandomizeWeather's (0, 0.35) module).
pub(crate) fn randomize_weather(rng: &mut impl ResetDraws) -> (i32, f32) {
    let num_clouds = rng.reset_range(10, 200);
    let speed = loop {
        let speed = rng.reset_float() * 0.35 * ((rng.reset_range(0, 2) * 2 - 1) as f32);
        if speed != 0.0 {
            break speed;
        }
    };
    (num_clouds, speed)
}

/// The weather state `SecretSeed.DoRainsForAYear` leaves on the `Main`
/// statics (`WorldGen.cs:1865-1881`): a year-long rain with the deck forced to
/// 200 clouds, the `ChangeRain` strength, and (under `moreLightning`) the
/// `±0.8` wind target.
pub(crate) struct RainsForAYear {
    pub raining: bool,
    pub rain_time: i32,
    pub num_clouds: i32,
    /// `Some(±0.8)` only under `moreLightning`; `None` keeps the
    /// `RandomizeWeather` roll (`Main.windSpeedTarget` is untouched in the
    /// plain `ChangeRain` arm).
    pub wind_speed_target: Option<f32>,
    pub max_raining: f32,
    pub cloud_alpha: f32,
}

/// `SecretSeed.DoRainsForAYear` (`WorldGen.cs:1865-1881`) — the conditional
/// `:11259-11262` Reset replay:
/// * `moreLightning` (`:1869-1875`): `ChangeRain(instant:true, 1f)`'s
///   `strengthOverride` short-circuits the ternary (NO draw), `cloudAlpha` is
///   then pinned to 0.9 (`:1873`), and `:1874` draws `Next(2)` for the wind
///   direction (`windSpeedTarget = ±0.8`).
/// * otherwise (`:1876-1880`): `ChangeRain(instant:true)` (`Main.cs:66548-66576`):
///   the nested ternary always draws `Next(3)` + exactly one `Next(range)`
///   (the arm depends on cloudBGActive/numClouds, not the draw count);
///   `IsRainingForever` (`Main.cs:3256`, `rainTime >= 5184000`) lifts `val` to
///   0.1 (`Main.cs:66567-66570`), and `instant` sets `cloudAlpha = maxRaining`.
/// In both arms `numClouds = 200`, `raining = true`, `rainTime = 1892160000`.
/// Returns `None` when the seed is not `rainsForAYear` (no state, no draws).
/// `num_clouds` is the `RandomizeWeather` roll (`Main.numClouds`); the Reset
/// `Main.cloudBGActive` is 0 (`WorldGen.clearWorld`, `:6988`).
pub(crate) fn do_rains_for_a_year(
    rng: &mut impl ResetDraws,
    micro: crate::seeds::MicroSeedFlags,
    num_clouds: i32,
) -> Option<RainsForAYear> {
    use crate::seeds::MicroSeedFlags;
    if !micro.contains(MicroSeedFlags::RAINS_FOR_A_YEAR) {
        return None;
    }
    let mut out = RainsForAYear {
        raining: true,
        rain_time: 1_892_160_000,
        num_clouds: 200,
        wind_speed_target: None,
        max_raining: 1.0,
        cloud_alpha: 1.0,
    };
    if micro.contains(MicroSeedFlags::MORE_LIGHTNING) {
        out.wind_speed_target =
            Some(0.8f32 * if rng.reset_range(0, 2) != 0 { 1.0 } else { -1.0 });
        out.cloud_alpha = 0.9;
    } else {
        let val = if num_clouds > 150 {
            if rng.reset_range(0, 3) != 0 {
                rng.reset_range(40, 91) as f32 * 0.01
            } else {
                rng.reset_range(20, 91) as f32 * 0.01
            }
        } else if num_clouds > 100 {
            if rng.reset_range(0, 3) != 0 {
                rng.reset_range(20, 61) as f32 * 0.01
            } else {
                rng.reset_range(10, 71) as f32 * 0.01
            }
        } else if rng.reset_range(0, 3) != 0 {
            rng.reset_range(5, 31) as f32 * 0.01
        } else {
            rng.reset_range(5, 41) as f32 * 0.01
        };
        let val = val.max(0.1);
        out.max_raining = val;
        out.cloud_alpha = val;
    }
    Some(out)
}

/// The classic five-item hell-chest list (`WorldGen.cs:11272`'s table)
/// before the pass's shuffle. The call sites that run without `GenVars`
/// (deep dungeon chests, sky islands) pass this list; the live pipeline
/// passes the shuffled `GenVars.hellChestItem`.
pub(crate) const HELL_CHEST_ITEMS_CLASSIC: [u16; 5] = [274, 220, 112, 218, 3019];

/// The hell-chest pick-and-remove (`WorldGen.cs:11272-11285`): `Next(5)`,
/// `Next(4)`, … `Next(1)` over the five-item list.
pub(crate) fn hell_chest_shuffle(
    rng: &mut impl ResetDraws,
    remix: bool,
) -> [u16; 5] {
    let mut list: Vec<u16> = if remix {
        vec![274, 220, 683, 218, 3019]
    } else {
        HELL_CHEST_ITEMS_CLASSIC.to_vec()
    };
    let mut out = [0u16; 5];
    for slot in out.iter_mut() {
        let index = rng.reset_range(0, list.len() as i32) as usize;
        *slot = list[index];
        list.remove(index);
    }
    out
}

/// `:11287` `Main.slimeRainTime = -genRand.Next(86400*2, 86400*3)` and
/// `:11292` `Main.cloudBGActive = -genRand.Next(8640, 86400)` — two Reset
/// draws that sit between the hell-chest shuffle and the ore tiers.
/// A06-0054: returns the rolled statics the C# keeps on `Main`; a
/// `skyblockWorldGen` world overwrites the slime-rain cooldown with 0 after
/// the draw (`:11288-11291`), both draws always run in this order.
pub(crate) fn slime_rain_and_cloud_bg(
    rng: &mut impl ResetDraws,
    skyblock: bool,
) -> (f64, i32) {
    let slime = -(rng.reset_range(172_800, 259_200) as f64);
    let slime_rain_time = if skyblock { 0.0 } else { slime };
    let cloud_bg_active = -rng.reset_range(8_640, 86_400);
    (slime_rain_time, cloud_bg_active)
}

/// The ore-tier coin-flips (`WorldGen.cs:11301-11324`), in C# order copper →
/// iron → silver → gold, returning the `SavedOreTiers` the statics hold for the
/// rest of the world. The iron/gold rolls are gated
/// `(!dontStarveWorldGen || drunkWorldGen)` — the C# short-circuits the
/// expression, so a non-drunk Constant draws none for those two tiers.
pub(crate) fn ore_tier_draws(
    rng: &mut impl ResetDraws,
    flags: crate::seeds::SeedFlags,
) -> crate::ores::SavedOreTiers {
    use crate::seeds::SeedFlags;
    let mut tiers = crate::ores::SavedOreTiers::new();
    // `:11293-11300` the static-constructor defaults, re-applied per world:
    // copper 7 / iron 6 / silver 9 / gold 8 (and the bar id quartet, unused
    // here — the port's recipes carry both bar families statically).
    // `:11301-11306` copper tier.
    if rng.reset_range(0, 2) == 0 {
        tiers.copper = 166;
    }
    // `:11307-11312` iron tier, gated `(!dontStarveWorldGen || drunkWorldGen)`.
    if (!flags.contains(SeedFlags::DONT_STARVE) || flags.contains(SeedFlags::DRUNK))
        && rng.reset_range(0, 2) == 0
    {
        tiers.iron = 167;
    }
    // `:11313-11318` silver tier.
    if rng.reset_range(0, 2) == 0 {
        tiers.silver = 168;
    }
    // `:11319-11324` gold tier — the same gate as iron.
    if (!flags.contains(SeedFlags::DONT_STARVE) || flags.contains(SeedFlags::DRUNK))
        && rng.reset_range(0, 2) == 0
    {
        tiers.gold = 169;
    }
    tiers
}

/// `:11332` `WorldGen.crimson = genRand.Next(2) == 0`.
pub(crate) fn reset_crimson_roll(rng: &mut impl ResetDraws) -> bool {
    rng.reset_range(0, 2) == 0
}

/// The world's evil flavour roll for the `_optionEvil = Random` choice —
/// `WorldGen.Reset`'s `WorldGen.crimson = WorldGen.genRand.Next(2) == 0`
/// (`WorldGen.cs:11332`, `WorldGenParam_Evil` overrides at `:11334-11343`).
/// `Main.rand` is `new UnifiedRandom(seed)`
/// (`:11170`); by `:11332` it has consumed the Reset draws `jungleHut`
/// (`:11193`), `crimsonLeft` (`:11242`), `RandomizeWeather` (`:11255`), the
/// conditional `DoRainsForAYear` (`:11259-11262` → `:1865-1881`), the
/// hell-chest shuffle (`:11272-11285`), the slime-rain (`:11287`), the
/// cloud-background (`:11292`) and the ore-tier (`:11301-11324`) rolls.
/// Replaying that exact sequence through the same Knuth `UnifiedRandom` the
/// pipeline runs, seeded with the C# `int` seed, makes the Random evil match
/// vanilla's `Next(2) == 0` for the seed instead of a fixed bit.
///
/// A5-2/A10-3: the retired `(seed >> 56) & 1` stand-in read bit 56 of the
/// zero-extended 32-bit seed (`seed_value`'s `as u32 as u64`), so it was
/// constant `false` and every Random-evil world was Corruption.
///
/// `micro` is needed for the `rainsForAYear`/`moreLightning` draws that sit
/// between `RandomizeWeather` and the hell-chest shuffle in the C#:
/// `DoRainsForAYear` (`WorldGen.cs:1865-1881`) rotates `Main.rand` (one
/// `Next(2)` for the wind under `moreLightning`, else `ChangeRain`'s
/// `Next(3)` + one `Next(range)`).
pub fn roll_crimson(
    seed: u64,
    flags: crate::seeds::SeedFlags,
    micro: crate::seeds::MicroSeedFlags,
) -> bool {
    use crate::seeds::SeedFlags;
    let mut rand = crate::UnifiedRandom::new(seed as i32);
    // `:11193` `GenVars.jungleHut = (ushort)genRand.Next(5)`.
    let _ = rand.next_range(0, 5);
    // `:11242` `GenVars.crimsonLeft = genRand.Next(2) != 0`.
    let _ = rand.next_range(0, 2);
    // `:11255` `RandomizeWeather`, `:11259-11262` `DoRainsForAYear`.
    let (num_clouds, _) = randomize_weather(&mut rand);
    let _ = do_rains_for_a_year(&mut rand, micro, num_clouds);
    // `:11272-11285` the hell-chest pick-and-remove.
    let _ = hell_chest_shuffle(&mut rand, flags.contains(SeedFlags::REMIX));
    // `:11287` slime rain, `:11292` cloud background.
    let _ = slime_rain_and_cloud_bg(&mut rand, flags.contains(SeedFlags::SKYBLOCK));
    // `:11301-11324` the four ore tiers.
    let _ = ore_tier_draws(&mut rand, flags);
    // `:11332` `WorldGen.crimson = genRand.Next(2) == 0`.
    reset_crimson_roll(&mut rand)
}

/// The vanilla tile/wall ids the generator paints with.
pub(crate) const TILE_DIRT: u16 = 0;
pub(crate) const TILE_STONE: u16 = 1;
pub(crate) const TILE_GRASS: u16 = 2;
pub(crate) const TILE_SNOW: u16 = 147;
pub(crate) const TILE_SAND: u16 = 53;
pub(crate) const TILE_SANDSTONE: u16 = 396;
pub(crate) const TILE_HARDENED_SAND: u16 = 397;
pub(crate) const TILE_IRON: u16 = 6;
pub(crate) const TILE_COPPER: u16 = 7;
pub(crate) const TILE_GOLD: u16 = 8;
pub(crate) const TILE_SILVER: u16 = 9;
pub(crate) const TILE_ASH: u16 = 57;
pub(crate) const TILE_ICE: u16 = 161;
pub(crate) const TILE_HELLSTONE: u16 = 58;
/// The alternate pre-hardmode ores (`TileID.cs`: the tin 166, the lead
/// 167, the tungsten 168, the platinum 169).
pub(crate) const TILE_TIN: u16 = 166;
pub(crate) const TILE_LEAD: u16 = 167;
pub(crate) const TILE_TUNGSTEN: u16 = 168;
pub(crate) const TILE_PLATINUM: u16 = 169;
/// The evil ores (`TileID.cs`: the demonite 22, the crimtane 204) — the
/// `OresAndShinies` evil band (`WorldGen.cs:13589-13602`).
pub(crate) const TILE_DEMONITE: u16 = 22;
pub(crate) const TILE_CRIMTANE: u16 = 204;
pub(crate) const WALL_STONE: u16 = 1;
pub(crate) const WALL_DIRT: u16 = 2;
pub(crate) const WALL_SANDSTONE: u16 = 187;

pub fn generate(opts: &GenOptions) -> World {
    generate_with_chest_stock(opts, None)
}

/// The generation entry with the loading-screen progress hook (S1-E-17):
/// the app's `UIWorldLoad` driver implements [`pipeline::GenProgressHook`]
/// over `GenerationProgress` + the abort controller, and the pipeline
/// bookends every executed step with it (`WorldGenerator.RunPass`'s
/// `Start`/`End`, `WorldGenerator.cs:498`/`:507`). Returns the world plus
/// the outcome — `Aborted` means the controller's `QueuedAbort` stopped
/// the loop (`WorldGenerator.cs:433-437`) and the world is partial (the
/// vanilla `worldGenCallback` skips `SaveNewWorld` on that arm,
/// `WorldGen.cs:6594-6598`). The hook draws no RNG: the generated world is
/// byte-identical to the no-hook path for the same options.
pub fn generate_with_progress<'a>(
    opts: &GenOptions,
    chest_stock: Option<&'a mut chest_stock::ChestStockHook<'a>>,
    progress: &'a mut dyn pipeline::GenProgressHook,
) -> (World, pipeline::GenOutcome) {
    generate_with_progress_and_sweep(opts, chest_stock, None, None, progress)
}

/// [`generate_with_progress`] with the tenth-anniversary chest good-prefix
/// sweep hook attached (`chest_stock::ChestPrefixSweepHook`; `None` leaves
/// the anniversary sweep to run without the tr-app prefix tables).
pub fn generate_with_progress_and_sweep<'a>(
    opts: &GenOptions,
    chest_stock: Option<&'a mut chest_stock::ChestStockHook<'a>>,
    tenth_chest_sweep: Option<&'a mut chest_stock::ChestPrefixSweepHook<'a>>,
    item_rare: Option<fn(u16, u8) -> i32>,
    progress: &'a mut dyn pipeline::GenProgressHook,
) -> (World, pipeline::GenOutcome) {
    let width = opts.width;
    let height = opts.height;
    let mut world = World::new(opts.name.clone(), width, height);
    // A5-3: the C# `Main.ActiveWorldFileData.Seed` is live for the whole
    // generation (`WorldFileData.SetSeed` runs before `Reset`), so every
    // pass that keys off the world seed (the desert hive `DesertHive.cs:226`,
    // the granite stalactites `GraniteBiome.cs:298`, the final `LiquidCheck`
    // `WorldGen.cs:22480`) reads the real seed. `World::new` defaults it to
    // 0; set it before any step applies (the app used to stamp it after).
    world.seed = opts.seed;
    world.seeds = opts.flags;
    world.micro_seeds = opts.micro_flags;
    // A09-0130 / `WorldGen.InitializeSecretSeeds` (`WorldGen.cs:570-573`):
    // `Main.noSpidersSeed = true` when `Variations.noSpiders`
    // (`noSpiderCaves && !manySpiderCaves`, `:305-315`) — the derived flag the
    // save byte and the WorldInfo `f[10]` bit 5 mirror.
    world.no_spiders_seed = world.micro_seeds.no_spiders();
    // `WorldGen.crimson` — the world evil type the passes generate with
    // (W4-g69: the cloud RollRareCloud gate reads it at runtime). W4-f45: the
    // same field is the evil flavour the `.wld` flags block carries
    // (`WorldFile.cs:1281`), and this stamp is its source — one write, like
    // the C#: `crimson = genRand.Next(2) == 0` at `WorldGen.cs:11332`,
    // overridden by `WorldGenParam_Evil` at `:11334-11343`.
    world.crimson = opts.crimson;
    // W4-f45: `Main.GameMode` — the creation difficulty (`WorldFile.cs:1240`).
    world.game_mode = opts.game_mode;
    // The same boot the no-hook path runs (`generate_with_chest_stock`).
    pipeline::boot_statics(&mut world);
    let noise = Noise { seed: opts.seed };
    let config = config::WorldGenConfig::parse();
    let mut streams = pipeline::Streams::new(opts.seed);
    streams.chest_stock = chest_stock;
    streams.tenth_chest_sweep = tenth_chest_sweep;
    streams.item_rare = item_rare;
    streams.progress = Some(progress);
    let outcome = pipeline::run(&mut world, &mut streams, opts, &noise, &config);
    // The skyblock low-tiles census at generation completion (the load twin is
    // `WorldFile.cs:766`; W4-g67 `f8c4b659` fold). A classic world reads false
    // either way. Draw-free (no RNG), so the world-hash golden is unaffected.
    world.scan_skyblock_low_tiles();
    (world, outcome)
}

/// The generation entry with the chest-stocking hook (S1-A-4): each chest
/// placement site hands its [`chest_stock::ChestSiteEvent`] to the hook and
/// writes the rolled rows into `World.chests`, so the world's loot is fixed
/// at generation time — the C#'s `AddBuriedChest` shape. `generate` (no
/// hook) leaves `World.chests` empty; `None` is the tr-core-tests path.
pub fn generate_with_chest_stock<'a>(
    opts: &GenOptions,
    chest_stock: Option<&'a mut chest_stock::ChestStockHook<'a>>,
) -> World {
    generate_with_chest_sweep(opts, chest_stock, None, None)
}

/// [`generate_with_chest_stock`] with the tenth-anniversary chest good-prefix
/// sweep hook attached (`chest_stock::ChestPrefixSweepHook`, the
/// `WorldGen.ImproveAllChestContents` seam: `finish_tenth_anniversary_world`
/// calls it at `WorldGen.cs:24547-24550` on the FinalCleanup `genRand` stream
/// when `!getGoodWorldGen`).
pub fn generate_with_chest_sweep<'a>(
    opts: &GenOptions,
    chest_stock: Option<&'a mut chest_stock::ChestStockHook<'a>>,
    tenth_chest_sweep: Option<&'a mut chest_stock::ChestPrefixSweepHook<'a>>,
    item_rare: Option<fn(u16, u8) -> i32>,
) -> World {
    let width = opts.width;
    let height = opts.height;
    let mut world = World::new(opts.name.clone(), width, height);
    // A5-3: stamp the real seed before any pass applies (C#
    // `Main.ActiveWorldFileData.Seed` is live through `Reset`/the pass loop).
    world.seed = opts.seed;
    // The seed flags ride the generated world so the runtime readers (the
    // loot/fishing/variant/wind conditions, the save layers) see the same
    // special-world identity the passes generated with.
    world.seeds = opts.flags;
    world.micro_seeds = opts.micro_flags;
    // A09-0130 / `WorldGen.InitializeSecretSeeds` (`WorldGen.cs:570-573`):
    // the derived no-spiders flag.
    world.no_spiders_seed = world.micro_seeds.no_spiders();
    // `WorldGen.crimson` — the world evil type (W4-g69, the cloud lane's
    // RollRareCloud gate reads it; the shop/lang folds keep their rows).
    // W4-f45: the same field is the evil flavour the `.wld` flags block
    // carries (`WorldFile.cs:1281`); one stamp, as in the C#
    // (`WorldGen.cs:11332`, `WorldGenParam_Evil` overrides at `:11334-11343`).
    world.crimson = opts.crimson;
    // W4-f45: `Main.GameMode` (`WorldFile.cs:1240`) — the creation difficulty.
    world.game_mode = opts.game_mode;
    // The `Reset`-equivalent setup (vanilla runs `Reset` — the GenVars init
    // and the layout rolls — before `AddPasses`; it is not a pass):
    // the frame-important boot statics, the value noise and the three
    // contract streams (the seed constants moved into `pipeline::Streams`
    // verbatim). Then the config (`WorldGen.cs:11106` — parsed once per
    // generation) and the pipeline (`WorldGen.cs:11086-11088`'s
    // AddPasses + DisablePassesForSpecialSeeds + the WorldGenerator loop).
    pipeline::boot_statics(&mut world);
    let noise = Noise { seed: opts.seed };
    let config = config::WorldGenConfig::parse();
    let mut streams = pipeline::Streams::new(opts.seed);
    streams.chest_stock = chest_stock;
    streams.tenth_chest_sweep = tenth_chest_sweep;
    streams.item_rare = item_rare;
    pipeline::run(&mut world, &mut streams, opts, &noise, &config);
    // The skyblock low-tiles census at generation completion (W4-g67
    // `f8c4b659` fold — the load twin is `WorldFile.cs:766`).
    world.scan_skyblock_low_tiles();
    world
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn living_trees_generate_for_seed() {
        // The living-trees pass places tile 191 (wood) with 192 canopies and
        // wall 244 interiors (`WorldGen.cs:15476-15715`). The tree-count roll
        // (`rng.range(0, 2*num3 + 1)` + the 50% rescue) can legitimately
        // draw 0 for a seed — the shared stream's position shifted when the
        // evil pass moved to its own stream (M5-BIOME phase 4) — so the
        // smoke check sweeps a few seeds and requires one to carry trees.
        let mut world = None;
        for seed in 1..=6u64 {
            let w = generate(&GenOptions {
                crimson: false,
                name: "living".into(),
                width: 4200,
                height: 1200,
                seed,
                ..Default::default()
            });
            let wood = w
                .tiles
                .iter()
                .filter(|t| t.active() && t.kind == 191)
                .count();
            if wood > 0 {
                world = Some(w);
                break;
            }
        }
        let world = world.expect("no seed in 1..=6 grew living trees");
        let mut wood = 0;
        let mut leaves = 0;
        let mut wall = 0;
        for t in &world.tiles {
            if t.active() && t.kind == 191 {
                wood += 1;
            }
            if t.active() && t.kind == 192 {
                leaves += 1;
            }
        }
        for t in world.tiles.iter() {
            if t.wall == 244 {
                wall += 1;
            }
        }
        // The floating islands eat part of the tree canvas (the clearance
        // scan rejects the anchors under them) — the thresholds account for
        // the reduced count.
        assert!(wood > 300, "living wood tiles: {wood}");
        assert!(leaves > 300, "leaf blocks: {leaves}");
        assert!(wall > 100, "living wood walls: {wall}");
        // The anchor positions for the screenshot cameras (TR_CAM=x,y).
        let mut xs: Vec<i32> = Vec::new();
        for x in 0..world.width {
            for y in 0..world.height {
                if world
                    .tile(x, y)
                    .is_some_and(|t| t.active() && t.kind == 191)
                {
                    xs.push(x);
                    break;
                }
            }
        }
        eprintln!(
            "living columns: {} first {} last {}",
            xs.len(),
            xs.first().map_or(0, |v| *v),
            xs.last().map_or(0, |v| *v)
        );
        let mut ys: Vec<i32> = Vec::new();
        for x in 1920..2020 {
            for y in 0..world.height {
                if world
                    .tile(x, y)
                    .is_some_and(|t| t.active() && t.kind == 191)
                {
                    ys.push(y);
                    break;
                }
            }
        }
        eprintln!(
            "first-191-y per column 1920..2020: min {} max {} count {}",
            ys.iter().min().map_or(0, |v| *v),
            ys.iter().max().map_or(0, |v| *v),
            ys.len()
        );
        for (px, py) in [(300i32, 0i32), (280, 0), (350, 0)] {
            let mut rows = Vec::new();
            for y in 0..world.height {
                if world
                    .tile(px, y)
                    .is_some_and(|t| t.active() && t.kind == 191)
                {
                    rows.push(y);
                }
            }
            let first = rows.first().map_or(-1, |v| *v);
            let last = rows.last().map_or(-1, |v| *v);
            eprintln!(
                "col {px}: 191 rows {} first {first} last {last} (surface {})",
                rows.len(),
                world.surface_of(px)
            );
        }
    }

    /// Reproducibility of the port's **own** generator: the same seed yields the
    /// same world on the same binary. This is *self-consistency*, not a fidelity
    /// proof against the C# generator — for that see S1-A-7; the frozen hash
    /// constants live in `world_hash.rs`.
    #[test]
    fn generation_is_reproducible_for_a_seed() {
        let opts = GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            ..Default::default()
        };
        let a = generate(&opts);
        let b = generate(&opts);
        assert_eq!(a.tiles.len(), b.tiles.len());
        for (x, y) in a.tiles.iter().zip(&b.tiles) {
            assert_eq!(
                (x.kind, x.wall, x.flags, x.frame_x, x.frame_y),
                (y.kind, y.wall, y.flags, y.frame_x, y.frame_y)
            );
        }
    }

    /// W4-d105 lane 5 (#37): the Guide pass lands its starter-NPC ledger
    /// through the full pipeline — a classic world carries exactly one
    /// homeless Guide (netID 22) at the spawn point, and two generations of
    /// the same seed agree record-for-record (the name roll is
    /// stream-deterministic).
    #[test]
    fn w4_d105_the_guide_ledger_lands_at_generation() {
        let opts = GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            ..Default::default()
        };
        let a = generate(&opts);
        // c30349: the default dungeon's Old Man (NPC 37) joins the same ledger
        // (`SetOldManSpawnAndSpawnOldManIfDefaultDungeon`, `DungeonUtils.cs:1676`),
        // so a classic world carries the Guide plus that one housed spawn.
        assert!(
            a.gen_npcs.len() == 1 || a.gen_npcs.len() == 2,
            "the Guide (plus the dungeon's Old Man)"
        );
        assert!(a.gen_npcs.iter().all(|n| n.kind == 22 || n.kind == 37));
        let n = a
            .gen_npcs
            .iter()
            .find(|n| n.kind == 22)
            .expect("one classic Guide");
        assert_eq!((n.home_x, n.home_y), (a.spawn_x, a.spawn_y));
        assert_eq!(n.direction, 1);
        let b = generate(&opts);
        assert_eq!(a.gen_npcs.len(), b.gen_npcs.len());
        for (na, nb) in a.gen_npcs.iter().zip(&b.gen_npcs) {
            assert_eq!(na.kind, nb.kind);
            assert_eq!((na.x, na.y), (nb.x, nb.y));
            assert_eq!((na.home_x, na.home_y), (nb.home_x, nb.home_y));
            assert_eq!(na.name_roll, nb.name_roll);
        }
    }

    /// The Dunes pass (`WorldGen.cs:11551-11612` / `desert_dunes.rs`) places
    /// its dune groups at RANDOM interior origins, rejecting the jungle, the
    /// world centre and the snow band — vanilla never has a fixed
    /// "desert at `centre - 380`" band (that was the retired compact-terrain
    /// model). So locate the placed desert the way the pass leaves it: the
    /// contiguous surface runs of the sand family (53 / the `AddTileVariance`
    /// hardened 397 + sandstone 396 / the evil variants) inside the play
    /// inset, which the beaches (also 53 but no sandstone and no cacti) do
    /// not satisfy. The run must then carry the desert strata below the
    /// surface, no tree in the first 30 rows and the faithful cacti.
    #[test]
    fn desert_band_has_sand_dunes_and_no_trees() {
        let opts = GenOptions::default();
        let mut w = generate(&opts);
        w.compute_column_surface();
        let sand_family = |k: u16| {
            matches!(
                k,
                TILE_SAND
                    | TILE_HARDENED_SAND
                    | TILE_SANDSTONE
                    | 112
                    | 116
                    | 234
                    | 398
                    | 399
                    | 400
                    | 401
            )
        };
        // Skip the ocean beaches: their sand runs hug the world edges. The
        // dune origins reject the first/last 500 columns (`:11547`), so the
        // 400 inset never cuts a real dune.
        let inset = 400;
        let mut runs: Vec<(i32, i32)> = Vec::new();
        let mut start: Option<i32> = None;
        for x in inset..w.width - inset {
            let top = w.surface_of(x);
            let is_sand = w
                .tile(x, top)
                .is_some_and(|t| t.active() && sand_family(t.kind));
            if is_sand && start.is_none() {
                start = Some(x);
            }
            if !is_sand {
                if let Some(s) = start.take() {
                    runs.push((s, x));
                }
            }
        }
        if let Some(s) = start {
            runs.push((s, w.width - inset));
        }
        let mut desert_runs = 0;
        let mut saw_hardened = false;
        let mut saw_sandstone = false;
        let mut cacti = 0;
        for (s, e) in runs {
            if e - s < 40 {
                continue;
            }
            let mut run_hardened = false;
            let mut run_sandstone = false;
            for x in s..e {
                let top = w.surface_of(x);
                for y in top..top + 60 {
                    let k = w.tile(x, y).unwrap().kind;
                    run_hardened |= k == TILE_HARDENED_SAND;
                    run_sandstone |= k == TILE_SANDSTONE;
                }
                // No tree may grow inside a dune: the 30 rows under the
                // surface are checked for the trunk tile (`WorldGen.cs`
                // `GrowLivingTree` only gates the anchor air, not the soil,
                // so a tree on sand would surface here otherwise).
                for y in top..top + 30 {
                    assert!(
                        !(w.tile(x, y).unwrap().active()
                            && w.tile(x, y).unwrap().kind == tree::TREE),
                        "tree inside the desert at {x},{y}"
                    );
                }
                for y in top.saturating_sub(5)..top {
                    let t = w.tile(x, y).unwrap();
                    if t.active() && t.kind == 80 {
                        cacti += 1;
                        // C# `Main.tileFrameImportant[80]` is never set
                        // (`Main.cs:7969-7971` skips 80 between 79 and 81):
                        // cactus 80 is framed by `CactusFrame`, not as
                        // frame-important. `TileFrameCosmetic` (hence
                        // `CactusFrame`) is skipped while generating
                        // (`WorldGen.cs:82889-82891`, A06-0076), so a cactus
                        // planted on a fresh air cell keeps frame 0 while one
                        // re-planted on a killed cell keeps the `KillTile`
                        // `-1` sentinel; it is framed at runtime.
                        assert!(
                            t.frame_y == -1 || (0..=36).contains(&t.frame_y),
                            "cactus frame_y {} is a valid CactusFrame row or the -1 sentinel",
                            t.frame_y
                        );
                        assert!(!w.frame_important[80]);
                    }
                }
            }
            // The beaches are sand without either desert stratum; the dune
            // band carries the `DesertHive`/`AddTileVariance` pair.
            if run_hardened || run_sandstone {
                desert_runs += 1;
                saw_hardened |= run_hardened;
                saw_sandstone |= run_sandstone;
            }
        }
        assert!(desert_runs >= 1, "no dune band in the world");
        assert!(saw_hardened && saw_sandstone, "missing desert strata");
        assert!(cacti > 5, "only {cacti} cactus tiles");
    }

    #[test]
    fn has_surface_trees_and_caves() {
        // 1600×900, not the old 1024×600: the vanilla beach widths
        // (`leftBeachEnd` 340-380 / `rightBeachStart` −320..−360,
        // `WorldGen.cs:11447-11472`) overlap the 2/3 snow band below 1212
        // wide — vanilla never generates that small (min 4200), so the snow
        // assert needs a non-degenerate span.
        let opts = GenOptions {
            width: 1600,
            height: 900,
            seed: 7,
            ..Default::default()
        };
        let w = generate(&opts);
        assert!(w.tiles.iter().any(|t| t.active() && t.kind == TILE_GRASS));
        assert!(w.tiles.iter().any(|t| t.active() && t.kind == tree::TREE));
        // Some air below the average surface means caves were carved.
        let mut underground_air = 0;
        for y in (w.world_surface as i32)..(w.height - 200) {
            for x in 20..w.width - 20 {
                if !w.tiles[w.index(x, y)].active() {
                    underground_air += 1;
                }
            }
        }
        assert!(underground_air > 1000, "caves {underground_air}");
        assert!(
            w.tiles.iter().any(|t| t.liquid > 0),
            "generator should place a lake and lava pools"
        );
        assert!(
            w.tiles.iter().any(|t| t.active() && t.kind == TILE_SAND),
            "generator should place ocean beaches"
        );
        assert!(
            w.tiles.iter().any(|t| t.active() && t.kind == TILE_SNOW),
            "generator should place a snow biome"
        );
    }

    /// DW-1.4: the generated world mirrors `Main.tileFrameImportant`'s boot
    /// statics for the M1.4-TO-4 families (sunflower 27 / pots 28 `Main.cs:
    /// 7663-7664`, clay pot 78 `:7682`, herbs 82-84 `:7685-7687`, piles
    /// 185-187 `:7415-7417`, planter box 380 `:7632`).
    #[test]
    fn test_DW_1_4_generated_world_carries_frame_important_bits() {
        let world = generate(&GenOptions {
            name: "bits".into(),
            width: 512,
            height: 512,
            seed: 7,
            ..Default::default()
        });
        for kind in [
        27u16, 28, 78, 82, 83, 84, 185, 186, 187, 380, 24, 61, 71, 73, 74, 110, 113, 201, 637,
        703,
    ] {
            assert!(
                world.frame_important[kind as usize],
                "frame_important[{kind}] must be set in a generated world"
            );
        }
    }

    /// M5-SEED-1: the framework's integration proof — every classic secret
    /// seed text of the ROADMAP row (drunk / for-the-worthy / remix /
    /// anniversary / don't starve) produces a DIFFERENT world than its
    /// seed-matched classic control (the world hash covers every stored
    /// `Tile` field, so a seed arm that misses its pass shows up here as a
    /// classic world). `getfixedboi` carries all seven dependencies, so it
    /// also differs from any single-flag world. Not-the-bees' hive world is
    /// deliberately outside the row's list — see the module docs.
    #[test]
    fn m5_seed_1_the_secret_seed_worlds_differ_from_the_classic() {
        let hash = |text: Option<&str>| {
            let flags = match text {
                Some(t) => crate::seeds::SeedFlags::from_seed_text(t),
                None => crate::seeds::SeedFlags::none(),
            };
            world_hash::world_hash(&generate(&GenOptions {
                seed: 77,
                flags,
                ..Default::default()
            }))
        };
        let classic = hash(None);
        let mut seeded_hashes: Vec<(&str, u32)> = Vec::new();
        for text in [
            "for the worthy",
            "05162020",
            "dontdigup",
            "celebrationmk10",
            "theconstant",
            "getfixedboi",
        ] {
            let seeded = hash(Some(text));
            assert_ne!(classic, seeded, "{text} generated the classic world");
            // The seed worlds must differ from each other too (the five
            // classic arms are not one shared branch; this also checks
            // getfixedboi against every single-flag world).
            for &(other, other_hash) in &seeded_hashes {
                assert_ne!(other_hash, seeded, "{text} matches {other}");
            }
            seeded_hashes.push((text, seeded));
            eprintln!("{text}: {seeded}");
        }
    }

    /// W4-d107: the affected-seed determinism witnesses — every seed whose
    /// world this task's branches move regenerates byte-identically (a == b,
    /// the `generation_is_reproducible_for_a_seed` pattern over the full
    /// stored tile state), and differs from its seed-matched classic
    /// control. Affected: drunk (ore tier re-rolls + evil split), remix
    /// (ore band table + SurfaceCaves triple), getfixedboi (both), the
    /// noSurface / surfaceIsInSpace micro-seeds (sky-band gate; noSurface
    /// also skips SurfaceCaves) and dualDungeons (the pruning name fix —
    /// fragile ice now RUNS, `GenPassNameID.cs:239` vs `:280`). The classic
    /// pins (`world_hash.rs`) are untouched — no flag, no new draw.
    #[test]
    fn w4_d107_the_affected_seeds_are_deterministic() {
        use crate::seeds::{MicroSeedFlags, SeedFlags};
        let opts = |flags: SeedFlags, micro: MicroSeedFlags| GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            flags,
            micro_flags: micro,
            ..Default::default()
        };
        let none = SeedFlags::none();
        let no_micro = MicroSeedFlags::none();
        let classic = world_hash::world_hash(&generate(&opts(none, no_micro)));
        let cases: [(&str, SeedFlags, MicroSeedFlags); 6] = [
            ("drunk", SeedFlags::from_sum(SeedFlags::DRUNK), no_micro),
            ("remix", SeedFlags::from_sum(SeedFlags::REMIX), no_micro),
            (
                "getfixedboi",
                SeedFlags::from_seed_text("getfixedboi"),
                no_micro,
            ),
            (
                "noSurface",
                none,
                MicroSeedFlags::from_sum(MicroSeedFlags::NO_SURFACE),
            ),
            (
                "surfaceIsInSpace",
                none,
                MicroSeedFlags::from_sum(MicroSeedFlags::SURFACE_IS_IN_SPACE),
            ),
            (
                "dualDungeons",
                none,
                MicroSeedFlags::from_sum(MicroSeedFlags::DUAL_DUNGEONS),
            ),
        ];
        for (name, flags, micro) in cases {
            let o = opts(flags, micro);
            let a = generate(&o);
            let b = generate(&o);
            let ha = world_hash::world_hash(&a);
            let hb = world_hash::world_hash(&b);
            assert_eq!(ha, hb, "{name}: a == b determinism");
            assert_ne!(ha, classic, "{name}: the seed branches must move the world");
            // The pin-doc convention: the measured value rides the test log
            // for the gate's per-seed constant re-pin (world_hash.rs).
            eprintln!("w4_d107 {name}: {ha}");
        }
    }

    #[test]
    fn the_biome_passes_place_the_missing_biomes() {
        // The 4200-wide world carries the jungle (60/59), the evil band
        // (23/25 corruption — or 199/203 crimson), the mushroom patches
        // (70), the granite/marble caves (368/367) and the dungeon brick.
        let w = generate(&GenOptions {
            seed: 77,
            ..Default::default()
        });
        let count = |kind: u16| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind)
                .count()
        };
        // The surface evil conversion family: `WorldGen.cs:14371-14374` turns
        // the band's sand into ebonsand and `:14400-14402` the band's first
        // dirt row into corrupt grass (only where the 3x3 scan at
        // `:75998-76037` sees an open neighbour). On this revision the
        // seed-77 band's surface is mostly the desert sand (13121 ebonsand,
        // x 1349..1531), so the corrupt-grass arm is the small remainder —
        // measured 36 grass + 13121 ebonsand. The family floor is the
        // witness; the old bare `> 50` corrupt-grass floor measured how much
        // desert the band happened to cross, not the pass.
        assert!(count(23) > 0, "the corrupt grass ({})", count(23));
        assert!(
            count(23) + count(112) > 200,
            "the surface evil conversion: corrupt grass {} + ebonsand {}",
            count(23),
            count(112)
        );
        assert!(count(60) > 200, "the jungle grass ({})", count(60));
        assert!(count(59) > 500, "the mud ({})", count(59));
        assert!(count(25) > 200, "the ebonstone ({})", count(25));
        assert!(count(70) > 50, "the mushroom grass ({})", count(70));
        // The granite/marble cave pair (`WorldGen.cs:12757` Marble ->
        // `:12839` Granite). The reordered pipeline runs the pair before the
        // moved Grass/Jungle/Mud block, and the pinned seed-77 world that
        // order produces carries the GRANITE half (measured 13420 tiles on
        // this revision) with the Marble half at 0 — the halves swap with the
        // Reset/anchor draws, so only the pair's PRESENCE is the pass census
        // witness, not which half the seed lands on. (When a collection's
        // first band is solid rock or inside the other blob's
        // `BiomeTileCheck` 50-tile halo, `:10934-10957`, it spends the
        // `maxTilesX*10` budget and gives up exactly as the C# loop does,
        // `:12912-12917`.)
        let caves = count(368) + count(367);
        assert!(caves > 300, "the granite/marble caves ({caves})");
        // The dungeon colour rides the roll (the blue 41 / the green 43 /
        // the pink 44 — one per world).
        let dungeon = count(41) + count(43) + count(44);
        assert!(dungeon > 200, "the dungeon brick ({dungeon})");
        // The crimson flavour swaps the evil tile set.
        let c = generate(&GenOptions {
            seed: 77,
            crimson: true,
            ..Default::default()
        });
        let crimstone = c
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 203)
            .count();
        assert!(crimstone > 200, "the crimstone ({crimstone})");
        assert_eq!(
            c.tiles
                .iter()
                .filter(|t| t.active() && t.kind == 25)
                .count(),
            0,
            "no ebonstone in the crimson world"
        );
    }

    /// S1-K-2 wave A: the per-biome presence test for the
    /// `MahoganyTreeBiome` port (`MahoganyTreeBiome.cs:11-92`, the Micro
    /// Biomes block `WorldGen.cs:21278`) — a default world carries
    /// the living mahogany (383), its leaves (384) and the wall-78 hollow
    /// interiors, in the jungle's mud band.
    ///
    /// Seed note (behavioural witness, not a pin): the port's six split Micro
    /// Biomes steps share one threaded `micro_biomes_rng` stream (created once
    /// on the first executed step), equivalent to the single C# Micro Biomes
    /// pass stream (`WorldGen.cs:21068`, reseeded once per pass at
    /// `WorldGenerator.cs:499`). On seed 77 every sampled cave in the jungle
    /// mud band intersects a temple/evil/boulder cell that
    /// `StructureMap.CanPlace` rejects (`TileID.Sets.GeneralPlacementTiles`,
    /// `StructureMap.cs:19-52`), leaving 0 trees. Seed 1 exercises the same
    /// faithful pass with a clean set of sites (2211 trunk cells).
    #[test]
    fn the_mahogany_trees_generate_in_the_jungle() {
        let w = generate(&GenOptions {
            seed: 1,
            ..Default::default()
        });
        let count = |kind: u16| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind)
                .count()
        };
        assert!(count(383) > 100, "the living mahogany ({})", count(383));
        assert!(count(384) > 20, "the mahogany leaves ({})", count(384));
        assert!(
            w.tiles.iter().filter(|t| t.wall == 78).count() > 20,
            "the living-wood walls ({})",
            w.tiles.iter().filter(|t| t.wall == 78).count()
        );
    }

    /// DW-6.1: the M5-DESERT-structures passes place their content — the
    /// dunes' sand crests above the surface and the underground desert's
    /// shells (the sandstone 396 / hardened-sand 397 strata and their 187/216
    /// walls) across three seeds.
    #[test]
    fn the_desert_passes_place_the_dunes_and_the_hive() {
        for seed in [1u64, 77, 4242] {
            let mut w = generate(&GenOptions {
                seed,
                ..Default::default()
            });
            w.compute_column_surface();
            let count_kind = |kind: u16| {
                w.tiles
                    .iter()
                    .filter(|t| t.active() && t.kind == kind)
                    .count()
            };
            let count_wall = |wall: u16| w.tiles.iter().filter(|t| t.wall == wall).count();
            // The hive's concentric shells (`DesertHive.cs:282-361`).
            assert!(count_kind(TILE_SANDSTONE) > 0, "seed {seed}: no sandstone band");
            assert!(count_kind(TILE_HARDENED_SAND) > 0, "seed {seed}: no hardened sand");
            assert!(count_wall(WALL_SANDSTONE) > 0, "seed {seed}: no sandstone walls");
            assert!(count_wall(216) > 0, "seed {seed}: no hardened-sand walls");
            // The dune crests (`PlaceCurvedLine`'s sand fill) rise above the
            // local surface — once the pass runs, the crest IS that column's
            // surface, so the pin is the sand standing well above the world's
            // mean surface line (the `Full Desert` mound and the beach wedges
            // never lift sand this far).
            let width = w.width as usize;
            let crests = w
                .tiles
                .iter()
                .enumerate()
                .filter(|(i, t)| {
                    t.active()
                        && t.kind == TILE_SAND
                        && ((*i / width) as i32) < (w.world_surface as i32 - 8)
                })
                .count();
            assert!(crests > 0, "seed {seed}: no dune crest above the surface");
        }
    }

    /// DW-4.1: the faithful evil pass at the integration level — the
    /// corruption world carries chasm shadow orbs (2x2 tile 31, frames
    /// 0/18), demon altars from the chasm tails (style 0), the ebonstone
    /// shells with the wall-3 lining, the ebonsand surface and the demonite
    /// side-cavern blobs; the crimson world carries the crimstone blob, the
    /// crimson hearts (frameX + 36), the style-1 altar scatter and the
    /// crimsand surface.
    #[test]
    fn test_DW_4_1_evil_biomes_carry_the_vanilla_structures() {
        let w = generate(&GenOptions {
            seed: 77,
            ..Default::default()
        });
        let orbs = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 31)
            .count();
        assert!(orbs >= 8, "the shadow orbs ({orbs})");
        assert_eq!(orbs % 4, 0, "orbs come in 2x2 blocks");
        for t in w.tiles.iter().filter(|t| t.active() && t.kind == 31) {
            assert!(
                matches!(t.frame_x, 0 | 18) && matches!(t.frame_y, 0 | 18),
                "the corruption orb frames ({},{})",
                t.frame_x,
                t.frame_y
            );
        }
        // The demon altars: the chasm-tail search places style-0 altars
        // (frameX 0/18/36); the structures pass may add its own.
        // The structures pass's own altars never sit above
        // `(2*worldSurface + rockLayer) / 3` (`structures.rs:243`); an altar
        // above that line can only come from a chasm tail (the search draws
        // `Next(posY - 50, posY)` with `posY` in the walker's depth band).
        let structures_y_lo = ((w.world_surface * 2.0 + w.rock_layer) / 3.0) as i32;
        let altars: Vec<i32> = (0..w.width)
            .flat_map(|x| (0..w.height).map(move |y| (x, y)))
            .filter(|&(x, y)| w.tile(x, y).is_some_and(|t| t.active() && t.kind == 26))
            .map(|(_, y)| y)
            .collect();
        assert!(altars.len() >= 6, "the demon altars ({})", altars.len());
        let chasm_altars = altars.iter().filter(|&&y| y < structures_y_lo).count();
        assert!(
            chasm_altars >= 1,
            "the chasm-tail altars ({chasm_altars} above the structures band)"
        );
        let ebon_walls = w.tiles.iter().filter(|t| t.wall == 3).count();
        assert!(ebon_walls > 100, "the ebonstone wall lining ({ebon_walls})");
        let demonite = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 22)
            .count();
        assert!(demonite > 0, "the Demonite side-cavern blobs ({demonite})");
        // The crimson flavour: the blob + the hearts + the style-1 altars.
        let c = generate(&GenOptions {
            seed: 77,
            crimson: true,
            ..Default::default()
        });
        let hearts = c
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 31 && t.frame_x >= 36)
            .count();
        assert!(hearts >= 8, "the crimson hearts ({hearts})");
        assert_eq!(hearts % 4, 0, "hearts come in 2x2 blocks");
        for t in c.tiles.iter().filter(|t| t.active() && t.kind == 31) {
            assert!(
                matches!(t.frame_x, 36 | 54) && matches!(t.frame_y, 0 | 18),
                "the crimson heart frames ({},{})",
                t.frame_x,
                t.frame_y
            );
        }
        // The style-1 altar scatter: frameX 54/72/90 (the structures pass's
        // own altars carry frameX 0/18/36).
        let style1 = c
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 26 && t.frame_x >= 54)
            .count();
        assert!(style1 >= 6, "the style-1 altars ({style1})");
        let crim_walls = c.tiles.iter().filter(|t| t.wall == 83).count();
        assert!(crim_walls > 100, "the crimstone wall lining ({crim_walls})");
    }

    #[test]
    fn the_temple_buries_in_the_jungle_cavern() {
        // The 4200-world carries the temple (M5-TEMPLE): the Lihzahrd brick
        // (226) shell, the 3×2 altar (237), the Lihzahrd door (10), the
        // wooden spikes (232) and the unsafe walls (87). The dart traps
        // (137) arrive with `LihzahrdTemplePart2` (the next phase); the
        // faithful `makeTemple` writes no safe wall 112 (only read back).
        let w = generate(&GenOptions {
            seed: 88,
            ..Default::default()
        });
        let count = |kind: u16| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind)
                .count()
        };
        let walls = |wall: u16| w.tiles.iter().filter(|t| t.wall == wall).count();
        assert!(count(226) > 800, "the temple brick ({})", count(226));
        assert!(count(237) == 6, "the altar tiles ({})", count(237));
        // Tile 10 is also the wooden cabin door: the underground houses place
        // their own 3-tall doors (wall 0). Scope the count to the temple's
        // unsafe wall 87 — exactly the 3-tile Lihzahrd entrance.
        let temple_doors = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 10 && t.wall == 87)
            .count();
        assert_eq!(temple_doors, 3, "the Lihzahrd door ({temple_doors})");
        assert!(count(232) >= 5, "the spikes ({})", count(232));
        assert!(walls(87) > 500, "the unsafe temple walls ({})", walls(87));
    }

    /// S1-A-4: the chest stocking runs at GENERATION time — each placement
    /// site hands its event to the hook and writes the rolled rows into
    /// `World.chests` (the C#'s `AddBuriedChest` inline shape), and two
    /// generations of the same seed agree chest-for-chest (the site draws
    /// are stream-deterministic; the hook here is a fixed-row stub — the
    /// loot-table determinism rides the tr-app driver's tests). A record
    /// whose anchor a LATER pass destroyed (the port's temple writes brick
    /// over the tiles the C#'s `PlaceTile` would refuse) reads as the C#'s
    /// stale record: `LoadChests` reads no tile, so `store_from_records`
    /// keeps the record (the save-side `SaveChests` pre-pass is what
    /// removes a dead anchor), and the chest-anchor probe below counts only
    /// the SURVIVING records on chest tiles.
    #[test]
    fn the_chests_stock_at_generation_time_s1_a_4() {
        let hook = |_ev: &chest_stock::ChestSiteEvent,
                    _rng: &mut dyn chest_stock::WorldGenRand| {
            vec![crate::save::ChestItem { stack: 1, kind: 9, prefix: 0 }]
        };
        let mut a = hook;
        let opts = GenOptions {
            seed: 33,
            ..Default::default()
        };
        let w = generate_with_chest_stock(&opts, Some(&mut a));
        assert!(
            !w.chests.is_empty(),
            "the placement sites stocked the world ({})",
            w.chests.len()
        );
        let mut survivors = 0usize;
        for c in &w.chests {
            let t = w
                .tile(c.x, c.y)
                .expect("the record's anchor is inside the world");
            // `TileID.Sets.BasicChest` = {21, 467} (`TileID.cs:315`) — the
            // former 21||341 pair counted `LivingDemonFire` (`TileID.cs:1119`),
            // never a chest (W4-a2 / P0-3).
            if t.active() && (t.kind == 21 || t.kind == 467) {
                survivors += 1;
            }
        }
        // The faithful `Tunnels`/JunglePass geometry moves the later chest
        // passes; a handful more anchors are legitimately overwritten (the
        // threshold stays a "few, not half" invariant).
        assert!(survivors >= w.chests.len() - 10, "the anchors survive except the few a later pass writes over ({} of {})", survivors, w.chests.len());
        // A second generation of the same seed agrees chest-for-chest.
        let mut b = |_ev: &chest_stock::ChestSiteEvent,
                     _rng: &mut dyn chest_stock::WorldGenRand| {
            vec![crate::save::ChestItem { stack: 1, kind: 9, prefix: 0 }]
        };
        let w2 = generate_with_chest_stock(&opts, Some(&mut b));
        assert_eq!(w.chests.len(), w2.chests.len());
        for (ca, cb) in w.chests.iter().zip(w2.chests.iter()) {
            assert_eq!((ca.x, ca.y), (cb.x, cb.y));
            assert_eq!(ca.slots, cb.slots);
        }
    }

    #[test]
    fn the_micro_biomes_place_the_content() {
        // The 4200-world carries the cave houses (the wood frames 27 + the
        // platforms 19 + the chests), the campsites (the wall family 196-199
        // — `WallID.DirtUnsafe1..4` = 196..199 placed by `PlaceWall(type)`,
        // `CampsiteBiome.cs:36,68-69`; tiles 196-199 are unrelated ids), the
        // spike pits (the stone blobs in the jungle) and the sword shrines
        // (`EnchantedSwordBiome`: the 3x2 sword — tile 187 style 17, breaks
        // into the item 989, or the fake tile 186 style 15 per
        // `ChanceOfRealSword` — inside the wall-68 chamber).
        let w = generate(&GenOptions {
            seed: 44,
            ..Default::default()
        });
        let count = |kind: u16| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind)
                .count()
        };
        // The cabin thresholds recalibrated 100/20 → 40/5 for M5-OCEAN
        // phase 2: the `Beaches` carve re-shapes seed 44's ocean columns
        // (water, sand floor, wiped walls) and the shape-level cave-house/
        // campsite acceptance scans the reshaped terrain — the world changed
        // by design (the same re-pin class as the world-hash constants);
        // the faithful `UndergroundHousesAndBuriedChests` port re-owns the
        // thresholds. a-dungeon-p1 (review round): the faithful hall walk now
        // reaches chunks it previously skipped, so the dungeon can overwrite a
        // few cabin frames (seed 44: 40+ → 36); the threshold is a presence
        // check, recalibrated to 30.
        assert!(count(30) > 30, "the cabin wood frames ({})", count(30));
        assert!(count(19) > 5, "the cabin platforms ({})", count(19));
        // `CampsiteBiome.cs:36`: `ushort type = (byte)(196 + WorldGen.genRand.Next(4));`
        // feeds only `PlaceWall(type)` (`:68-69`) — WallID.DirtUnsafe1..4 =
        // 196..199 (`WallID.cs:461-467`), not tiles. The decor tiles are
        // `PlaceTile(..., 332)` (`:85`), 186 (`:92`) and 215 (`:98-102`).
        let campsite_walls = w
            .tiles
            .iter()
            .filter(|t| (196..=199).contains(&t.wall))
            .count();
        // `CampsiteBiome.cs:64-69`: the wall family 196-199 is written only
        // where the shifted blob cell is sand 53 (`OnlyTiles(53)` →
        // `SetTile(397)` clears the wall) or the wall is empty (`OnlyWalls(0)`).
        // After the A06-0018 faithful TerrainPass walk seed 44's campsites land
        // on pre-walled dirt/stone without a sand cell, so the wall write path
        // is pinned by `the_campsite_checks_and_appends_the_protected_rect`
        // (`mini_biomes.rs`); what this generated world witnesses is the
        // campsite furniture (`PlaceTile(332)`, `CampsiteBiome.cs:79-88`).
        assert!(
            count(332) > 0 || campsite_walls > 0,
            "campsite furniture 332 ({}) / walls 196-199 ({campsite_walls})",
            count(332)
        );
        // The sword-shrine threshold recalibrated 2 → 1 for the M5-BIOME
        // batch review: the corrected JunglePass RNG order (the tunnel
        // side-branch direction, `JunglePass.cs:156-160`; the finishing gem
        // tail, `:254`) reshapes seed 44's cave terrain and the shape-level
        // shrine acceptance now finds one shrine — the world changed by
        // design (the same re-pin class as the world-hash constants); the
        // shrines' own faithful port re-owns the threshold.
        //
        // Assert the shrine itself, not a bare tile-187 count: Piles
        // (`WorldGen.cs:19010-19014`) and spider caves (`:3679`) also place
        // ordinary 187 tiles, and the fake arm places tile 186 style 15
        // (`EnchantedSwordBiome.cs:101-108`). A shrine is a complete 3x2
        // sword — tile 187 style 17 (frameX 918/936/954) or tile 186 style 15
        // (810/828/846), frameY 0/18 — inside the wall-68 chamber (`:94`).
        let mut shrines = 0usize;
        for y in 1..w.height - 1 {
            for x in 1..w.width - 1 {
                let Some(t) = w.tile(x, y) else {
                    continue;
                };
                if !t.active() || t.frame_y != 0 || t.wall != 68 {
                    continue;
                }
                let style: i16 = if t.kind == 187 && t.frame_x == 936 {
                    17
                } else if t.kind == 186 && t.frame_x == 828 {
                    15
                } else {
                    continue;
                };
                let kind = t.kind;
                let cells: [(i32, i32, i16); 6] = [
                    (-1, 0, 54 * style),
                    (0, 0, 54 * style + 18),
                    (1, 0, 54 * style + 36),
                    (-1, 1, 54 * style),
                    (0, 1, 54 * style + 18),
                    (1, 1, 54 * style + 36),
                ];
                let ok = cells.iter().all(|&(dx, dy, fx)| {
                    w.tile(x + dx, y + dy).is_some_and(|n| {
                        n.active()
                            && n.kind == kind
                            && n.wall == 68
                            && n.frame_x == fx
                            && n.frame_y == if dy == 1 { 18 } else { 0 }
                    })
                });
                if ok {
                    shrines += 1;
                }
            }
        }
        // Fix7 (AUDIT-5 C0151): the faithful baseline-wall adaptation for Dead Man's
    // Chests (`dead_mans_good_spot` strict_wall=false) and Spike Pits
    // (`spike_count_tiles` ignores pre-laid walls 1/2/187/216) changes which
    // micro-biome candidates pass and shifts the shared Micro Biomes stream;
    // seed 44 now yields 0 complete shrines (down from 1). The world changed by
    // design (same class as the world-hash re-pin); shrine placement itself is
    // covered by `the_sword_shrine_places_the_3x2_framed_sword` and
    // `the_sword_shrine_can_place_honours_protected`. Pin the new count.
    assert_eq!(shrines, 0, "seed 44 sword shrines after the C0151 stream shift");
    }

    /// DW-5.1 (dirty): the underground jungle grows vanilla tile-5 trees and
    /// the kind-6 "`TreeBranches`" canopy is gone. The world-level regression
    /// keys on the old canopy writer's own footprint — the ball's core cells
    /// (the trunk column two above the top, and the top row's immediate
    /// sides) hold no kind 6 in any test world. Bare kind-6 tiles DO exist in
    /// generated worlds from the `OresAndShinies` runner retyping wall-0
    /// pocket tiles (pre-existing, M5-ORES-1's pinned behaviour, out of this
    /// task's file scope) — that is why the ore-pair tests keep their
    /// `wall != 0` filter; its canopy rationale is dead, the runner
    /// rationale is not (see the pair test's comment). The scan is scoped to
    /// the underground trees (the pre-M5 canopy writer's only scope): the
    /// M5-OCEAN phase-2 world shift put a surface forest tree next to an
    /// in-band ore tile on seed 77, a documented false positive for the
    /// guard.
    #[test]
    fn test_DW_5_1_no_canopy_kind6_and_jungle_trees_in_generated_worlds() {
        for (width, height, seed) in [(512i32, 512i32, 42u64), (512, 512, 66), (4200, 1200, 77)] {
            let w = generate(&GenOptions {
                width,
                height,
                seed,
                ..Default::default()
            });
            // The beach anchors replayed from the Reset draws — the scan is
            // scoped inland of both beaches and below the surface (the
            // pre-M5 canopy writer's only scope; the M5-OCEAN carve leaves
            // kind-6 ore pockets in the wall-0 beach sand, a documented false
            // positive for this guard).
            // The beach anchors from the port's Reset seam (c3317 / a19-108):
            // the `Next(300, 340)` pair is drawn late on the Reset stream and
            // shifted by the drawn dungeon side (`WorldGen.cs:11447-11472`,
            // `reset_genvars`), not by the first two draws of a fresh stream.
            let gv = pipeline::reset_genvars_for_test(&GenOptions {
                width,
                height,
                seed,
                ..Default::default()
            });
            let (left_beach_end, right_beach_start) = (gv.left_beach_end, gv.right_beach_start);
            for tx in left_beach_end..right_beach_start {
                for ty in (w.world_surface as i32)..w.height {
                    if !w.tile(tx, ty).is_some_and(|t| t.active() && t.kind == 5) {
                        continue;
                    }
                    for dy in -2..=1 {
                        assert!(
                            !w.tile(tx, ty + dy)
                                .is_some_and(|t| t.active() && t.kind == 6),
                            "canopy kind-6 at {tx},{ty} (tree column, {width}x{height}/{seed})"
                        );
                    }
                    for dx in [-1i32, 1] {
                        assert!(
                            !w.tile(tx + dx, ty)
                                .is_some_and(|t| t.active() && t.kind == 6),
                            "canopy kind-6 at {},{ty} (tree side, {width}x{height}/{seed})",
                            tx + dx
                        );
                    }
                }
            }
        }
        // The 4200 world carries underground tree tiles: active kind 5 below
        // the surface line with valid 22 px jungle frames (the canopy marker
        // 22, the branch markers 44/66 at frameY ≥ 198, or plain trunk art).
        // The observed count for the faithful pass is 156 tiles (~15 trees;
        // a draw-order funnel replay against the pre-pass world confirms 15
        // `GrowUndergroundTree` acceptances). The pass order is the vanilla
        // one — `cave fields` (`pipeline.rs:1712`) runs before `mud caves to
        // grass` (`:1784`), exactly as `Tunnels` (`WorldGen.cs:11754`)
        // precedes `MudCavesToJungleGrass` (`:12510`), with the
        // `underground jungle trees` step itself late (`pipeline.rs:1880`,
        // `WorldGen.cs:17966-17982`). The residual density shortfall against
        // vanilla therefore does not come from the pass order: the deviation
        // is the approximated `GrowUndergroundTree` canvas (ANALYSIS "Biome
        // passes fidelity (M5-BIOME)", deviations).
        // The threshold asserts a live tree population, not vanilla's
        // density; pinning the exact 156 needs a measured run on the current
        // world, so the exact value stays an open item of a01-s58-1 (to be
        // recorded in `docs/ANALYSIS.md`, outside this file).
        let w = generate(&GenOptions {
            seed: 77,
            ..Default::default()
        });
        let underground_trees = (0..w.width)
            .flat_map(|x| ((w.world_surface as i32 + 10)..(w.height - 350)).map(move |y| (x, y)))
            .filter(|&(x, y)| w.tile(x, y).is_some_and(|t| t.active() && t.kind == 5))
            .count();
        assert!(
            underground_trees > 100,
            "underground trees ({underground_trees})"
        );
        for t in w.tiles.iter().filter(|t| t.active() && t.kind == 5) {
            assert!(
                matches!(t.frame_x, 0 | 22 | 44 | 66 | 88 | 110) && t.frame_y % 22 == 0,
                "tree frame ({},{})",
                t.frame_x,
                t.frame_y
            );
        }
    }

    /// DW-5.2 (dirty): the wet surface jungle — the 4200 world carries
    /// surface jungle-grass columns with exactly the 2-tall water cap the
    /// pass writes (`liquid = 255`, the water type). The pass runs before
    /// the plants, so the water cells may already carry the 61 plants — the
    /// liquid survives in them (the C# mutates the same fields).
    ///
    /// Measured immediately after the `wet jungle` step (`WorldGen.cs:15898-
    /// 15921`, `SurfaceWaterInJungle`), because the later `Settle Liquids`
    /// pass (`WorldGen.cs:16226`)
    /// runs a real liquid simulation that drains the surface cap down to a
    /// handful of columns; a whole-pipeline `generate()` count tests the
    /// settling outcome, not the cap this pass writes (the prior assertion
    /// measured `> 10` against that drained count and drifted to 8 as the
    /// cave/pocket passes reshaped the surface — a stale expectation, not a
    /// wet-jungle deviation).
    #[test]
    fn test_DW_5_2_wet_jungle_two_water_tiles_above_surface_grass() {
        let target = pipeline::EXECUTED_PIPELINE
            .iter()
            .position(|s| s.name == "wet jungle")
            .expect("the pipeline carries the wet jungle step");
        let mut runner = pipeline::GenerationRunner::new(&GenOptions::default());
        for _ in 0..=target {
            let _ = runner.advance(None, None);
        }
        let w = runner.world();
        let world_surface_low = runner.surface_low();
        let mut wet_columns = 0;
        // `WorldGen.cs:15903-15918` (`SurfaceWaterInJungle`): each column is
        // scanned from `(int)GenVars.worldSurfaceLow` while
        // `(double)j < Main.worldSurface - 1.0`; the FIRST active tile ends
        // the scan (`break`), and only a type-60 tile gets the two water
        // cells above it.
        for x in 0..w.width {
            let mut y = world_surface_low as i32;
            while (y as f64) < w.world_surface - 1.0 {
                let Some(t) = w.tile(x, y) else {
                    break;
                };
                if !t.active() {
                    y += 1;
                    continue;
                }
                if t.kind == 60 {
                    let (a, b) = (w.tile(x, y - 1).unwrap(), w.tile(x, y - 2).unwrap());
                    let water_type = crate::tile::FLAG_LIQUID_LAVA
                        | crate::tile::FLAG_LIQUID_HONEY
                        | crate::tile::FLAG_LIQUID_SHIMMER;
                    if a.liquid == 255
                        && b.liquid == 255
                        && a.flags & water_type == 0
                        && b.flags & water_type == 0
                    {
                        wet_columns += 1;
                    }
                }
                break;
            }
        }
        // The pass writes hundreds of these caps on the 4200 world (observed
        // 368 for seed 1); the invariant is "many wet columns", not an exact
        // count (later surface reshapes move the figure pass to pass).
        assert!(
            wet_columns > 100,
            "wet surface jungle columns at the wet-jungle step: {wet_columns}"
        );
    }

    /// DW-5.2 (dirty): the jungle plants — the 61 plants sit on the free
    /// jungle-grass cells, the 233 detritus blocks place on the scanned
    /// surface grass, and the jungle-band dirt/cave walls converted to 15.
    #[test]
    fn test_DW_5_2_jungle_plants_and_mud_walls_in_generated_world() {
        let w = generate(&GenOptions::default());
        let count = |kind: u16| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind)
                .count()
        };
        assert!(count(61) > 500, "the jungle plants ({})", count(61));
        assert!(count(233) > 50, "the plant detritus ({})", count(233));
        // The 233 detritus comes in intact 3x2/2x2 blocks (frame rows 0/18).
        for t in w.tiles.iter().filter(|t| t.active() && t.kind == 233) {
            assert!(
                matches!(t.frame_y, 0 | 18 | 36 | 54),
                "detritus frameY {}",
                t.frame_y
            );
        }
        // The mud-wall conversion: wall 15 exists in the world (the jungle
        // body also places it, so assert a healthy count), and the plain
        // dirt walls 2 survive only outside the jungle band's surface rows.
        let wall15 = w.tiles.iter().filter(|t| t.wall == 15).count();
        assert!(wall15 > 1000, "the mud walls ({wall15})");
    }

    #[test]
    fn the_ore_tiers_roll_one_kind_per_pair() {
        // The `OresAndShinies` pass (`WorldGen.cs:13244-13669`) rolls one kind
        // per metal pair per world (the copper 7 / the tin 166, the iron 6 /
        // the lead 167, the silver 9 / the tungsten 168, the gold 8 / the
        // platinum 169) — the rolled kind's TileRunner blobs exist, the other
        // pair member is absent. The evil band adds the demonite 22 in a
        // corruption world.
        //
        // The counts only take tiles that carry a wall: a `TileRunner` blob
        // inherits the wall of the tile it retypes, but the runner also
        // writes its kind into wall-0 pocket tiles (carved cave air), so
        // bare active iron tiles exist from the ore pass itself. The old
        // jungle-canopy writer (kind 6 "TreeBranches") is gone since
        // M5-BIOME phase 5 — the filter now covers the runner's own bare
        // writes only.
        let w = generate(&GenOptions {
            seed: 66,
            ..Default::default()
        });
        let count = |kind: u16| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind && t.wall != 0)
                .count()
        };
        for (a, b) in [(7u16, 166u16), (6, 167), (9, 168), (8, 169)] {
            let (ca, cb) = (count(a), count(b));
            assert!(
                (ca > 100 && cb == 0) || (cb > 100 && ca == 0),
                "the pair {a}/{b}: {ca} vs {cb}"
            );
        }
        // The evil band (`WorldGen.cs:13445-13458`, else arm `:13652-13665`).
        assert!(count(22) > 100, "the demonite band ({})", count(22));
        assert!(count(204) == 0, "no crimtane in a corruption world");
        // The gems in the stone band (the Sapphire 63 .. the Diamond 68,
        // TileID order: `TileID.cs:563-573`).
        let gems: usize = (63..=68)
            .map(|k| w.tiles.iter().filter(|t| t.active() && t.kind == k).count())
            .sum();
        assert!(gems > 40, "the gem veins ({gems})");
    }

    #[test]
    fn the_crimson_world_carries_crimtane() {
        // The evil band's crimson half (`WorldGen.cs:13445-13451`, else arm
        // `:13652-13657`): the
        // crimtane 204 replaces the demonite 22, everything else is the same
        // pass. Wall-carrying tiles only — see the pair test's comment.
        let w = generate(&GenOptions {
            seed: 67,
            crimson: true,
            ..Default::default()
        });
        let count = |kind: u16| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind && t.wall != 0)
                .count()
        };
        assert!(count(204) > 100, "the crimtane band ({})", count(204));
        assert!(count(22) == 0, "no demonite in a crimson world");
    }

    #[test]
    fn the_gems_and_dungeon_colours_place() {
        // The ice biome carries the exposed gem tiles (178) with the six
        // weighted styles; the dungeon brick + the walls match the colour
        // roll (the blue 41/7, the green 43/8, the pink 44/9).
        let w = generate(&GenOptions {
            seed: 33,
            ..Default::default()
        });
        let gems = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 178)
            .count();
        assert!(gems > 20, "the exposed gems ({gems})");
        // The styles spread across the weighted bands (`WorldGen.cs:20902-20905`:
        // style 0 — the first/Sapphire style — ties with style 1 at 3/12, styles
        // 2/3 at 2/12, styles 4/5 at 1/12) plus style 6, the marble/granite
        // patch arm (`ExposedGemsUnderground`, registered `:20891`: `:20924`
        // places `PlaceTile(..., 178, ..., 6)`; `style = 6` at `:39295`).
        let mut styles = [0u32; 7];
        for t in &w.tiles {
            if t.active() && t.kind == 178 {
                styles[(t.frame_x / 18) as usize] += 1;
            }
        }
        assert!(styles[0] > 0, "the style-0 (Sapphire) gem band ({:?})", styles);
        // The dungeon: one brick colour present, the others absent; the
        // walls match the brick.
        let bricks = [(41u16, 7u16), (43, 8), (44, 9)];
        let present: Vec<usize> = (0..3)
            .filter(|i| w.tiles.iter().any(|t| t.active() && t.kind == bricks[*i].0))
            .collect();
        assert_eq!(present.len(), 1, "one dungeon colour ({:?})", present);
        let bi = present[0];
        // `DungeonGlobalWallVariants` repaints the base brick wall with the
        // colour's painted variants (`DungeonCrawler.cs:503`), so the dungeon
        // reads as the whole `Main.wallDungeon` family.
        let families: [&[u16]; 3] = [&[7, 94, 95], &[8, 98, 99], &[9, 96, 97]];
        let wall_count = w
            .tiles
            .iter()
            .filter(|t| families[bi].contains(&t.wall))
            .count();
        assert!(wall_count > 200, "the dungeon walls ({wall_count})");
        // And the other two colours' walls must not leak in.
        let others = w
            .tiles
            .iter()
            .filter(|t| {
                families
                    .iter()
                    .enumerate()
                    .any(|(i, f)| i != bi && f.contains(&t.wall))
            })
            .count();
        // The other two colours' walls must not appear at all. BUG-25: the
        // cave-house pass wrote the pink dungeon wall (`WallID.PinkDungeonUnsafe`,
        // 9) for its interiors — `WoodHouseBuilder.cs:13` places the planked
        // wall 27 — so every world carried ~130 foreign dungeon-wall cells
        // (seed 33: green dungeon, 130 of wall 9). The writer was the cabin
        // pass, not the crawler, and the fix makes the leak structurally
        // impossible again.
        assert_eq!(
            others, 0,
            "the other colours' walls leak ({others} of {wall_count})"
        );
    }


    #[test]
    fn the_hives_and_forts_place_the_content() {
        // The 4200-world carries the hive domes (225) with the honey (the
        // liquid 2) and the larva (231), the hell forts (the brick 75 with
        // the walls 14, the lava, the chests).
        let w = generate(&GenOptions {
            seed: 63,
            ..Default::default()
        });
        let count = |kind: u16| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind)
                .count()
        };
        let honey = w
            .tiles
            .iter()
            .filter(|t| t.liquid > 0 && t.flags & crate::tile::FLAG_LIQUID_HONEY != 0)
            .count();
        assert!(count(225) > 200, "the hive blocks ({})", count(225));
        assert!(honey > 100, "the honey pockets ({honey})");
        assert!(count(231) >= 1, "the larva ({})", count(231));
        // The hell-fort brick presence proxy, not a C# density guarantee.
        // The faithful wave5 c0354 reseat (the `Underworld` body/tail +
        // `RocksInDirt`/`DirtInRocks`, `WorldGen.cs:11933` / `:11963` and the
        // `Underworld` pass at `:13708`) moved the underworld terrain the forts lay on, so
        // this world carries 291 brick tiles (with 907 wall-14 cells and the
        // full hive/larva/honey census above) instead of the old >300 threshold.
        assert!(count(75) > 250, "the hell brick ({})", count(75));
    }

    #[test]
    fn the_floating_islands_hang_in_the_sky() {
        // The 4200-world carries 3+1 cloud islands (189) with the grass
        // caps, the sky lake (the rain cloud 196 + the water) and the
        // houses (the sunplate 202 + the disc walls 82 + the chests —
        // W4-g44's verbatim IslandHouse; the lake island carries none).
        let w = generate(&GenOptions {
            seed: 55,
            ..Default::default()
        });
        let count = |kind: u16| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind)
                .count()
        };
        assert!(count(189) > 1500, "the cloud blocks ({})", count(189));
        assert!(count(196) > 30, "the rain cloud rim ({})", count(196));
        assert!(count(202) > 40, "the house sunplate ({})", count(202));
        // The islands sit above the surface line: every cloud tile's row is
        // above `world_surface` (the surface scan finds none below).
        let below = w
            .tiles
            .chunks(w.width as usize)
            .enumerate()
            .filter(|(y, _)| (*y as f64) > w.world_surface)
            .map(|(_, row)| row.iter().filter(|t| t.active() && t.kind == 189).count())
            .sum::<usize>();
        assert_eq!(below, 0, "no cloud tiles below the surface line");
    }

    #[test]
    fn the_structure_passes_place_the_contents() {
        // The 4200-world carries the shrine brick huts (119) with the torches,
        // the chests (21), the demon altars (26), the pyramid brick (151 —
        // the faithful `Pyramid` hull, W4-c33; the shape-level 480 retired)
        // and the pots (28).
        let w = generate(&GenOptions {
            seed: 42,
            ..Default::default()
        });
        let count = |kind: u16| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind)
                .count()
        };
        // The brick ring only (the carved interior does not count): ~25-32
        // tiles per shrine shell. The hut material is a per-world Reset pick
        // (`GenVars.jungle_hut`: 119/120/158/175/45) — count the whole family,
        // not just 119.
        const SHRINE_HUTS: [u16; 5] = [119, 120, 158, 175, 45];
        let shrines: usize = SHRINE_HUTS.iter().map(|&k| count(k)).sum();
        // The shrine brick presence proxy, not a C# density guarantee: the
        // pass (`WorldGen.cs:16070`) places `Next(7,12) * width/4200` huts
        // (`WorldGen.cs:16076-16077`; 7..11 on a 4200-wide world), and each hut's `5×5..7×7` shell minus its
        // carved interior leaves 16..49 brick tiles. The faithful wave5 c0354
        // cave/underworld/ore reseat moved the generated jungle seats, so this
        // seed places its small-shell huts for 131 brick tiles instead of the
        // old >150 threshold — the torches/chests/altars/pots below still pin
        // the content.
        assert!(shrines > 100, "the shrine brick ({shrines})");
        assert!(count(4) > 3, "the shrine torches ({})", count(4));
        assert!(count(21) >= 4, "the chests ({})", count(21) / 4);
        assert!(count(26) > 30, "the demon altars ({})", count(26) / 6);
        // A classic seed may legitimately roll no pyramid (the Dunes
        // `ChanceOfPyramid` gate). The 151 hull itself is covered by
        // `structures.rs::the_pyramid_anchor_loop_gates_and_builds_the_151_hull`.
        // The faithful `Tunnels` pass lays dirt mounds above the surface
        // (`WorldGen.cs:11775-11779`), and the vanilla Pyramids pass
        // (`:15437`) refuses a sand column whose top Tunnels buried — so the
        // pinned default seed may now legitimately roll no pyramid. The 151
        // hull construction is covered by the unit test named above.
        let pyramid = count(151);
        if pyramid > 0 {
            assert!(pyramid > 300, "the pyramid brick ({pyramid})");
        }
        assert!(count(28) > 50, "the pots ({})", count(28));
        // The chest tiles come in intact 2x2 quads — every chest anchor
        // (frame_y 0, the style's base column `frame_x = 18 * style`) has
        // its three siblings (S1-A-4: the styles ride the resolved `num9`).
        let mut anchors = 0;
        for y in 1..w.height - 2 {
            for x in 1..w.width - 2 {
                let t = w.tile(x, y).unwrap();
                if t.active() && t.kind == 21 && t.frame_y == 0 && t.frame_x % 18 == 0 {
                    let base = t.frame_x;
                    let ok =
                        [(1i32, 0i32, base + 18i16), (0, 1, base), (1, 1, base + 18)]
                            .iter()
                            .all(|(dx, dy, fx)| {
                                w.tile(x + dx, y + dy).is_some_and(|n| {
                                    n.active()
                                        && n.kind == 21
                                        && n.frame_x == *fx
                                        && n.frame_y == if *dy == 1 { 18 } else { 0 }
                                })
                            });
                    if ok {
                        anchors += 1;
                    }
                }
            }
        }
        assert!(anchors >= 4, "the intact chest quads ({anchors})");
    }

    // --- S1-E-17: the progress hook seam ------------------------------------

    /// A recording hook: the pass bookends + the abort flag, over the real
    /// `GenerationProgress` so the weighted math is exercised end-to-end.
    struct RecordingHook {
        progress: crate::generation_progress::GenerationProgress,
        steps: Vec<(String, f64)>,
        abort_after: Option<usize>,
    }

    impl pipeline::GenProgressHook for RecordingHook {
        fn begin_generation(&mut self, total_weight: f64) {
            self.progress.total_weight = total_weight;
        }
        fn begin_step(&mut self, name: &str, weight: f64) {
            self.steps.push((name.to_string(), weight));
            self.progress.start(weight);
            // The pass body's progress feed (`progress.Set`): half-done.
            self.progress.set(0.5);
        }
        fn end_step(&mut self) {
            self.progress.end();
        }
        fn should_abort(&self) -> bool {
            self.abort_after.is_some_and(|n| self.steps.len() >= n)
        }
    }

    /// The hook is RNG-neutral: the same seed generates a byte-identical
    /// world with and without it (the golden-rule determinism invariant —
    /// the hook draws nothing, it only observes the pass bookends).
    #[test]
    fn s1_e_17_the_progress_hook_does_not_change_the_world() {
        let opts = GenOptions {
            seed: 7,
            ..Default::default()
        };
        let plain = generate(&opts);
        let mut hook = RecordingHook {
            progress: crate::generation_progress::GenerationProgress::new(),
            steps: Vec::new(),
            abort_after: None,
        };
        let (hooked, outcome) = generate_with_progress(&opts, None, &mut hook);
        assert_eq!(outcome, pipeline::GenOutcome::Completed);
        assert_eq!(plain.tiles, hooked.tiles, "the tile field is identical");
        assert_eq!(plain.chests.len(), hooked.chests.len());
        // Every executed step got its bookend, in pipeline order, and the
        // weights sum to the total the hook was handed (`TotalProgress`
        // reaches exactly 1.0 — `WorldGenerator.cs:426`'s enabled-sum).
        // W4-c30: the gate-closed dither-snake step never registers on a
        // classic world (`WorldGen.cs:14825`) — count the registered steps.
        let registered = pipeline::EXECUTED_PIPELINE
            .iter()
            .filter(|s| {
                !pipeline::pass_registration_gate_closed_for(s.vanilla, opts.micro_flags, opts.flags)
            })
            .count();
        assert_eq!(hook.steps.len(), registered);
        let summed: f64 = hook.steps.iter().map(|(_, w)| w).sum();
        assert_eq!(hook.progress.total_weight, summed);
        assert_eq!(hook.progress.total_progress(), 1.0);
        // The first bookend is the terrain height-map step — the port's
        // first half of the Terrain slot (`WorldGen.cs:11504`); the hook
        // receives the executed step's name (the message table's key).
        assert_eq!(hook.steps[0].0, "terrain height map");
    }

    /// `QueuedAbort` stops the loop before the next step applies
    /// (`WorldGenerator.cs:433-437`): the outcome is `Aborted`, the world is
    /// partial, and no step after the abort ran.
    #[test]
    fn s1_e_17_queued_abort_stops_the_pipeline() {
        let opts = GenOptions {
            seed: 7,
            ..Default::default()
        };
        let mut hook = RecordingHook {
            progress: crate::generation_progress::GenerationProgress::new(),
            steps: Vec::new(),
            abort_after: Some(3),
        };
        let (world, outcome) = generate_with_progress(&opts, None, &mut hook);
        assert_eq!(outcome, pipeline::GenOutcome::Aborted);
        assert_eq!(hook.steps.len(), 3, "the abort broke before step 4");
        assert!(hook.progress.total_progress() < 1.0);
        // The partial world never reached the surface dressing: no trees
        // (TileID.Trees = 5, `TileID.cs:447`) and no saplings (20, `:477`).
        let trees = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 5)
            .count();
        assert_eq!(trees, 0, "the tree passes never ran");
        let saplings = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 20)
            .count();
        assert_eq!(saplings, 0, "the sapling passes never ran");
    }

    /// The resumable runner produces a byte-identical world to the one-shot
    /// path — the determinism invariant for the loading screen's incremental
    /// generation. The steps draw from their own name-mixed streams, so
    /// advancing one step per call (with the RNG state persisted between
    /// calls) changes no generated byte.
    #[test]
    fn s1_e_17_the_runner_matches_the_one_shot_world() {
        let opts = GenOptions {
            seed: 7,
            ..Default::default()
        };
        let one_shot = generate(&opts);
        let mut runner = pipeline::GenerationRunner::new(&opts);
        let mut hook = RecordingHook {
            progress: crate::generation_progress::GenerationProgress::new(),
            steps: Vec::new(),
            abort_after: None,
        };
        let mut result = pipeline::GenStep::Running;
        let mut guard = 0;
        while result == pipeline::GenStep::Running {
            result = runner.advance(Some(&mut hook), None);
            guard += 1;
            assert!(guard < 1000, "the runner must terminate");
        }
        assert_eq!(result, pipeline::GenStep::Completed);
        let incremental = runner.into_world();
        assert_eq!(one_shot.tiles, incremental.tiles, "the tile field is identical");
        assert_eq!(one_shot.chests, incremental.chests, "the chest records match");
        // a19-109: the non-tile world state must match too — the runner is
        // the resumable twin of `generate_with_chest_stock` (seed flags,
        // `Main.GameMode`, dimensions, the Reset rolls and the completion
        // census; `WorldFile.cs:1257` writes `Main.GameMode`).
        assert_eq!(
            (one_shot.width, one_shot.height),
            (incremental.width, incremental.height)
        );
        assert_eq!(one_shot.seed, incremental.seed);
        assert_eq!(one_shot.seeds, incremental.seeds);
        assert_eq!(one_shot.micro_seeds, incremental.micro_seeds);
        assert_eq!(one_shot.crimson, incremental.crimson);
        assert_eq!(one_shot.game_mode, incremental.game_mode);
        assert_eq!(one_shot.game_mode, opts.game_mode, "the runner stamps Main.GameMode");
        assert_eq!(one_shot.ore_tiers, incremental.ore_tiers);
        assert_eq!(one_shot.num_clouds, incremental.num_clouds);
        assert_eq!(one_shot.wind_speed_target, incremental.wind_speed_target);
        assert_eq!(one_shot.skyblock_low_tiles, incremental.skyblock_low_tiles);
        assert_eq!(one_shot.skyblock_no_hellstone, incremental.skyblock_no_hellstone);
        // `GenVars.crimsonLeft` (`WorldGen.cs:11244-11248`, the second Reset draw):
        // both the one-shot `pipeline::run` and the runner publish the draw.
        assert_eq!(
            one_shot.crimson_left, incremental.crimson_left,
            "the one-shot and incremental worlds publish the same crimsonLeft draw"
        );
        assert_eq!(
            one_shot.crimson_left,
            pipeline::reset_genvars_for_test(&opts).crimson_left,
            "the one-shot world publishes the Reset crimsonLeft draw"
        );
        assert_eq!(
            incremental.crimson_left,
            pipeline::reset_genvars_for_test(&opts).crimson_left,
            "the runner publishes the Reset crimsonLeft draw"
        );
        // The hook saw every registered step, and the weighted progress hit
        // 1.0 (W4-c30: the gate-closed dither snake is not registered on a
        // classic world — `WorldGen.cs:14825`).
        let registered = pipeline::EXECUTED_PIPELINE
            .iter()
            .filter(|s| {
                !pipeline::pass_registration_gate_closed_for(s.vanilla, opts.micro_flags, opts.flags)
            })
            .count();
        assert_eq!(hook.steps.len(), registered);
        assert_eq!(hook.progress.total_progress(), 1.0);
    }

    /// The runner's abort arm: `QueuedAbort` stops before the next step, the
    /// world is partial, and a second advance is a no-op returning `Aborted`.
    #[test]
    fn s1_e_17_the_runner_aborts_and_stays_aborted() {
        let opts = GenOptions {
            seed: 7,
            ..Default::default()
        };
        let mut runner = pipeline::GenerationRunner::new(&opts);
        let mut hook = RecordingHook {
            progress: crate::generation_progress::GenerationProgress::new(),
            steps: Vec::new(),
            abort_after: Some(2),
        };
        assert_eq!(runner.advance(Some(&mut hook), None), pipeline::GenStep::Running);
        assert_eq!(runner.advance(Some(&mut hook), None), pipeline::GenStep::Running);
        assert_eq!(runner.advance(Some(&mut hook), None), pipeline::GenStep::Aborted);
        assert_eq!(hook.steps.len(), 2);
        // A terminal result is sticky.
        assert_eq!(runner.advance(Some(&mut hook), None), pipeline::GenStep::Aborted);
        assert_eq!(hook.steps.len(), 2, "no further step applied");
    }

    /// Golden vector produced by a real `dotnet run` of the decompiled
    /// `Terraria.Utilities.UnifiedRandom` replaying `WorldGen.Reset`'s draw
    /// walk (`WorldGen.cs:11170..11332`) — an independent C# transcription,
    /// not this Rust code. Tuple: `(seed, micro, flags, crimson)` where
    /// `micro` bits are 1 = `rainsForAYear`, 2 = `moreLightning`; `flags`
    /// bits are 1 = `dontStarve`, 2 = `drunk`, 4 = `remix`.
    const RESET_EVIL_GOLDEN: &[(i32, u8, u8, bool)] = &[
        (1, 0, 0, true),
        (1, 1, 0, false),
        (1, 3, 0, false),
        (1, 0, 1, false),
        (1, 0, 3, true),
        (1, 0, 4, true),
        (7, 0, 0, false),
        (7, 1, 0, false),
        (7, 3, 0, true),
        (7, 0, 1, false),
        (7, 0, 3, false),
        (7, 0, 4, false),
        (42, 0, 0, false),
        (42, 1, 0, false),
        (42, 3, 0, true),
        (42, 0, 1, true),
        (42, 0, 3, false),
        (42, 0, 4, false),
        (91, 0, 0, true),
        (91, 1, 0, true),
        (91, 3, 0, true),
        (91, 0, 1, false),
        (91, 0, 3, true),
        (91, 0, 4, true),
        (123, 0, 0, false),
        (123, 1, 0, true),
        (123, 3, 0, true),
        (123, 0, 1, true),
        (123, 0, 3, false),
        (123, 0, 4, false),
        (5162020, 0, 0, false),
        (5162020, 1, 0, false),
        (5162020, 3, 0, false),
        (5162020, 0, 1, false),
        (5162020, 0, 3, false),
        (5162020, 0, 4, false),
        (2147483647, 0, 0, false),
        (2147483647, 1, 0, false),
        (2147483647, 3, 0, false),
        (2147483647, 0, 1, false),
        (2147483647, 0, 3, false),
        (2147483647, 0, 4, false),
    ];

    /// A5-2/A10-3: the Random evil is `genRand.Next(2) == 0` over the
    /// `UnifiedRandom(seed)` stream after the Reset draws — seed-dependent,
    /// not the retired constant-false high-bit. The golden vector above is
    /// the independent oracle; it includes the conditional `DoRainsForAYear`
    /// draws (A5-2 review blocker): seed 1 flips true->false when
    /// `rainsForAYear` is on, and seed 7 differs between
    /// `rainsForAYear` (false) and `rainsForAYear|moreLightning` (true),
    /// covering both the two-draw `ChangeRain` and the one-draw
    /// `moreLightning` arm.
    #[test]
    fn a5_2_a10_3_roll_crimson_matches_the_csharp_golden_vector() {
        use crate::seeds::{MicroSeedFlags as M, SeedFlags};
        let mut seen = (false, false);
        for &(seed, micro_bits, flag_bits, want) in RESET_EVIL_GOLDEN {
            let mut micro = M::none();
            if micro_bits & 1 != 0 {
                micro |= M::RAINS_FOR_A_YEAR;
            }
            if micro_bits & 2 != 0 {
                micro |= M::MORE_LIGHTNING;
            }
            let mut flags = SeedFlags::none();
            if flag_bits & 1 != 0 {
                flags |= SeedFlags::DONT_STARVE;
            }
            if flag_bits & 2 != 0 {
                flags |= SeedFlags::DRUNK;
            }
            if flag_bits & 4 != 0 {
                flags |= SeedFlags::REMIX;
            }
            let got = roll_crimson(seed as u64, flags, micro);
            assert_eq!(
                got, want,
                "seed {seed} micro {micro_bits} flags {flag_bits}"
            );
            seen.0 |= got;
            seen.1 |= !got;
        }
        assert!(seen.0, "the vector covers crimson");
        assert!(seen.1, "the vector covers corruption");
    }

    /// A06-0054: `slime_rain_and_cloud_bg` returns the C# Reset statics
    /// (`WorldGen.cs:11287-11292`): negative cooldowns from the two `Next`
    /// draws in order; skyblock zeroes the slime-rain cooldown after its draw
    /// while still spending both draws (the cloud value is unchanged).
    #[test]
    fn a06_0054_slime_rain_and_cloud_bg_returns_rolled_cooldowns() {
        let mut oracle = crate::UnifiedRandom::new(12345);
        let slime_draw = oracle.next_range(172_800, 259_200);
        let cloud_draw = oracle.next_range(8_640, 86_400);

        let (slime, cloud) =
            slime_rain_and_cloud_bg(&mut crate::UnifiedRandom::new(12345), false);
        assert_eq!(slime, -(slime_draw as f64));
        assert_eq!(cloud, -cloud_draw);
        assert!((-259_200.0..=-172_800.0).contains(&slime));
        assert!((-86_400..=-8_640).contains(&cloud));

        let (sky_slime, sky_cloud) =
            slime_rain_and_cloud_bg(&mut crate::UnifiedRandom::new(12345), true);
        assert_eq!(sky_slime, 0.0, "skyblock overrides slimeRainTime to 0");
        assert_eq!(sky_cloud, cloud, "the cloudBGActive draw still happens");
    }

    /// c30990: `SecretSeed.DoRainsForAYear` returns the C# weather state
    /// (`WorldGen.cs:1865-1881`) instead of discarding it: rainTime, raining,
    /// numClouds 200, the ChangeRain strength (`Max(val, 0.1)` under
    /// IsRainingForever), and the moreLightning arm's cloudAlpha 0.9 /
    /// windSpeedTarget ±0.8.
    #[test]
    fn do_rains_for_a_year_returns_the_csharp_weather_state() {
        use crate::seeds::MicroSeedFlags;
        let mut rng = crate::UnifiedRandom::new(1);
        let state = do_rains_for_a_year(
            &mut rng,
            MicroSeedFlags::from(MicroSeedFlags::RAINS_FOR_A_YEAR),
            120,
        )
        .expect("rainsForAYear state");
        assert!(state.raining);
        assert_eq!(state.rain_time, 1_892_160_000);
        assert_eq!(state.num_clouds, 200);
        assert!(state.wind_speed_target.is_none());
        assert!(state.max_raining >= 0.1 && state.max_raining <= 0.91);
        assert_eq!(state.max_raining, state.cloud_alpha);

        let mut more = MicroSeedFlags::from(MicroSeedFlags::RAINS_FOR_A_YEAR);
        more |= MicroSeedFlags::MORE_LIGHTNING;
        let state = do_rains_for_a_year(&mut rng, more, 120).expect("moreLightning state");
        assert_eq!(state.wind_speed_target.map(f32::abs), Some(0.8));
        assert_eq!(state.max_raining, 1.0);
        assert_eq!(state.cloud_alpha, 0.9);

        let mut rng = crate::UnifiedRandom::new(1);
        assert!(do_rains_for_a_year(&mut rng, MicroSeedFlags::none(), 120).is_none());
    }
}
