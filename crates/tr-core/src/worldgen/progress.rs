//! The worldgen progress feed seam (S1-E-17) — the port of the
//! `WorldGenerator` loop's progress bookkeeping (`WorldGenerator.cs:421-517`)
//! over the executed pipeline: `GenerateWorld` sums the enabled passes'
//! weights (`:426`), `RunPass` bookends every pass with
//! `_progress.Start(pass.Weight)` / `_progress.End()` (`:500`/`:509`), and
//! the pass bodies set their own `progress.Message` / `progress.Set`
//! (`WorldGen.cs:11513+`).
//!
//! The port's step adapters draw no RNG for progress (the feed is pure
//! bookkeeping — the world bytes are identical with and without it, pinned
//! by `s1_e_17_the_progress_hook_does_not_change_the_world`
//! (`worldgen/mod.rs`)), so the messages land at
//! the step boundaries with the C#'s per-pass wording. The per-pass
//! `progress.Set` fractions inside the pass bodies are the faithful-pass
//! work (the compact-model steps have no inner loops to report); the
//! boundary feed carries the weight-accurate `TotalProgress` and the
//! pass's message, which is what `UIWorldLoad` draws.
//!
//! Message sources: `Lang.gen[i]` = `LegacyWorldGen.i` (`Lang.cs:475-477`),
//! resolved through the caller's `text` closure (the App's `lang::text`;
//! tr-core stays free of the App's singleton). The step→message table is
//! derived from the `progress.Message = ...` site inside each pass's
//! registration block (`WorldGen.cs` anchors in `VANILLA_CHAIN`).

/// One executed step's progress message — the `progress.Message` assignment
/// inside the pass's `AddGenerationPass` body. `Gen(i)` is `Lang.gen[i]`
/// (`LegacyWorldGen.i`), `Key(k)` is `Language.GetTextValue(k)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassMessage {
    Gen(u32),
    Key(&'static str),
}

impl PassMessage {
    /// Resolve through the caller's `Language.GetTextValue` seam.
    pub fn resolve(self, text: &dyn Fn(&str) -> String) -> String {
        match self {
            PassMessage::Gen(i) => text(&format!("LegacyWorldGen.{i}")),
            PassMessage::Key(k) => text(k),
        }
    }
}

/// The per-step message table, keyed by the executed step's display name
/// (`EXECUTED_PIPELINE`'s `name`). Steps absent here carry no
/// `progress.Message` assignment in their vanilla pass body (the message
/// stays whatever the previous pass left — the C# `GenerationProgress`
/// keeps `_message` across passes until a setter runs).
///
/// Citations: the `WorldGen.cs` line of the `progress.Message` site; the
/// class-pass bodies cite their own files. Multi-step vanilla passes
/// (Terrain ×2, Micro Biomes ×2, Shell Piles ×2) share the pass's message —
/// the C# sets it once per pass, the port's split steps re-set the same
/// string (a no-op on the drawn text).
///
/// One arm per step: `unreachable_patterns` is denied here so a duplicate row
/// (an unreachable arm with the same value) fails the build instead of
/// silently rotting the table (`a01-s55-3`'s eleven copy-paste rows).
///
/// This is the CLASSIC (seed-blind) feed. The special-seed passes reassign
/// `progress.Message` later in the same pass body; [`step_message_with_flags`]
/// carries those overrides (`a01-s55-4`), and [`step_message`] delegates here
/// with no seed flags so existing callers keep the classic text.
#[deny(unreachable_patterns)]
fn classic_step_message(step: &str) -> Option<PassMessage> {
    Some(match step {
        // TerrainPass.cs:59 — both terrain steps are the one TerrainPass.
        "terrain height map" | "terrain fill" => PassMessage::Gen(0),
        // WorldGen.cs:11562 (DunesAndPyramidLocations).
        "dunes" => PassMessage::Gen(1),
        // WorldGen.cs:11618.
        "ocean sand" => PassMessage::Key("WorldGeneration.OceanSand"),
        // WorldGen.cs:11727 (Sand Patches, W4-d101).
        "sand patches" => PassMessage::Key("WorldGeneration.SandPatches"),
        // WorldGen.cs:11825 (Mount Caves, W4-d101 — Lang.gen[2]).
        "mount caves" => PassMessage::Gen(2),
        // WorldGen.cs:11898 (Dirt Wall Backgrounds, W4-d101 — Lang.gen[3]).
        "dirt wall backgrounds" => PassMessage::Gen(3),
        // WorldGen.cs:12000 (Clay, W4-d101 — Lang.gen[6]).
        "clay" => PassMessage::Gen(6),
        // WorldGen.cs:12049 (Small Holes, W4-d101 — Lang.gen[7]).
        "small holes" => PassMessage::Gen(7),
        // WorldGen.cs:12109 (Dirt Layer Caves, W4-d101 — Lang.gen[8]).
        "dirt layer caves" => PassMessage::Gen(8),
        // WorldGen.cs:12150 (Rock Layer Caves, W4-d101 — Lang.gen[9]).
        "rock layer caves" => PassMessage::Gen(9),
        // WorldGen.cs:12358 (Generate Ice Biome, W4-d101 — Lang.gen[56]).
        "generate ice biome" => PassMessage::Gen(56),
        // JunglePass.cs:21.
        "jungle" => PassMessage::Gen(11),
        // WorldGen.cs:12514.
        "mud caves to grass" => PassMessage::Gen(77),
        // WorldGen.cs:12547.
        "full desert" => PassMessage::Gen(78),
        // WorldGen.cs:12598.
        "mushroom patches" => PassMessage::Gen(13),
        // WorldGen.cs:11758 (Tunnels).
        "cave fields" => PassMessage::Key("WorldGeneration.SurfaceTunnels"),
        // WorldGen.cs:12815 (Marble — the W4-d101 pass-9 split row).
        "marble" => PassMessage::Gen(80),
        // WorldGen.cs:12899 (Granite — Lang.gen[81], the pass-9 split row).
        "granite" => PassMessage::Gen(81),
        // WorldGen.cs:11937.
        "stone-in-dirt blobs" => PassMessage::Gen(4),
        // WorldGen.cs:11967.
        "dirt-in-stone blobs" => PassMessage::Gen(5),
        // WorldGen.cs:12206.
        "surface caves" => PassMessage::Gen(10),
        // WorldGen.cs:13187.
        "dirt to mud" => PassMessage::Gen(14),
        // WorldGen.cs:13207 (W4-d102).
        "silt" => PassMessage::Gen(15),
        // WorldGen.cs:13712.
        "ash blobs" => PassMessage::Gen(18),
        // WorldGen.cs:13248.
        "ores and gems" => PassMessage::Gen(16),
        // WorldGen.cs:13674 (W4-d102).
        "webs" => PassMessage::Gen(17),
        // WorldGen.cs:14007-14009 via :14345-14351. The classic table is the
        // crimson arm (gen[72]) — the resolved-crimson / drunk final message
        // is `step_message_with_crimson`; `step_message_with_flags` keeps
        // gen[20] for the drunk flag only.
        "evil" => PassMessage::Gen(72),
        // WorldGen.cs:14628.
        "liquids" => PassMessage::Gen(19),
        // DitherSnakePass.cs:30 — the dual-dungeons snake pass's message.
        "Dual Dungeons Dither Snake" => PassMessage::Key("WorldGeneration.DualDungeonsDitherSnake"),
        // DungeonCrawler.cs:365 — the pass's first progress message
        // (the later UpdateDungeonProgress rows are emitted mid-step by the
        // dungeon adapter through `GenProgressHook::mid_step_progress`).
        "dungeon" => PassMessage::Key("WorldGeneration.DungeonVariableSetup"),
        // DitherSnakePass.cs:30 — the gated dual-dungeon snake's message.
        "dither snake" => PassMessage::Key("WorldGeneration.DualDungeonsDitherSnake"),
        // WorldGen.cs:11547 — the gated skyblock generator's message.
        "skyblock" => PassMessage::Gen(12),
        // WorldGen.cs:14947 (W4-d102).
        "mountain caves" => PassMessage::Gen(21),
        // WorldGen.cs:14969.
        "beaches" => PassMessage::Gen(22),
        // WorldGen.cs:15213.
        "gravitating sand" => PassMessage::Gen(24),
        // WorldGen.cs:15124 (W4-d102).
        "gems" => PassMessage::Gen(23),
        // WorldGen.cs:15331 (W4-d102).
        "clean up dirt" => PassMessage::Gen(25),
        // `ocean caves` has no static row: C# assigns `Lang.gen[90]`
        // (`WorldGen.cs:15252`) INSIDE the per-side dungeon-side +
        // `Next(maxValue) == 0 || drunk || tenth` branch (`:15248-15253`), so a
        // world whose sides both fail the roll keeps the previous message. The
        // adapter emits it mid-step (`GenProgressHook::mid_step_progress`).
        // WorldGen.cs:17971 (Jungle Trees).
        "underground jungle trees" => PassMessage::Gen(83),
        // WorldGen.cs:17326.
        "chests" => PassMessage::Gen(32),
        // WorldGen.cs:17361 (UnderwaterChests).
        "water chests" => PassMessage::Gen(33),
        // WorldGen.cs:17474.
        "spider caves" => PassMessage::Gen(64),
        // WorldGen.cs:17546 (the same Lang.gen[64] row).
        "gem caves" => PassMessage::Gen(64),
        // WorldGen.cs:17597.
        "moss" => PassMessage::Gen(61),
        // WorldGen.cs:15843.
        "altars" => PassMessage::Gen(26),
        // WorldGen.cs:18126.
        "pots" => PassMessage::Gen(35),
        // WorldGen.cs:16020.
        "beehives" => PassMessage::Gen(71),
        // WorldGen.cs:15927.
        "lihzahrd temple" => PassMessage::Gen(70),
        // WorldGen.cs:17089.
        "cave houses" => PassMessage::Gen(30),
        // W4-g37 B1/B2/B3/B4/B5 KEEP-ONE (matrix-88 §2.7-2.11): the statues /
        // surface chests / water chests / cave walls / floating island houses
        // arms are d103/g44-owned (the d103 arms sit below) — g37's duplicate
        // rows dropped. B6/B7/B8 (quick cleanup / hellforge / spreading grass)
        // are d104-owned, unmerged at this gate; the arms stay for the loading
        // feed when d104 lands. B9 (surface ore and stone) sets only
        // `progress.Set(1.0)` — no message (`WorldGen.cs:18576-18641`) — so it
        // is absent from the table and the feed keeps the previous gen[37].
        // WorldGen.cs:18005 (W4-g37 B6).
        "quick cleanup" => PassMessage::Key("WorldGeneration.QuickCleanup"),
        // WorldGen.cs:18319 (W4-g37 B7).
        "hellforge" => PassMessage::Gen(36),
        // WorldGen.cs:18370 (W4-g37 B8).
        "spreading grass" => PassMessage::Gen(37),
        // WorldGen.cs:18792 (Traps - Lang.gen[34]; the no-traps seed's
        // Lang.gen[91] override is a seed arm, the classic feed is [34]).
        "traps" => PassMessage::Gen(34),
        // WorldGen.cs:18921 (Piles - Lang.gen[89]).
        "piles" => PassMessage::Gen(89),
        // WorldGen.cs:20064 (SunflowersPart2 - Lang.gen[39]).
        "sunflowers" => PassMessage::Gen(39),
        // WorldGen.cs:20135 (AlchemyHerbs - Lang.gen[41]).
        "herbs" => PassMessage::Gen(41),
        // WorldGen.cs:21077 (Micro Biomes — the grouped steps).
        "campsites" | "sword shrines" | "mahogany trees" | "mining explosives" | "thin ice"
        | "dead man's chests" => PassMessage::Gen(76),
        // WorldGen.cs:16408 (ShellPilesMarblePilesAndSpikePits — the
        // classic-world arm; the MarblePiles/SpikeCaves messages are the
        // Don't Starve / no-traps arms, not the classic feed).
        "spike pits" | "shell piles" => PassMessage::Key("WorldGeneration.ShellPiles"),
        // WorldGen.cs:16342 (Oasis).
        "oasis" => PassMessage::Key("WorldGeneration.Oasis"),
        // WorldGen.cs:20359 (Vines).
        "vines" => PassMessage::Gen(43),
        // WorldGen.cs:20613 (Flowers).
        "flowers" => PassMessage::Gen(44),
        // WorldGen.cs:20765 (Mushrooms).
        "mushrooms" => PassMessage::Gen(45),
        // WorldGen.cs:20936 (LongMoss).
        "moss grass" => PassMessage::Key("WorldGeneration.LongMoss"),
        // WorldGen.cs:20868-20900 (BeeLarvaInBeehives) sets no
        // progress.Message — only progress.Set(1.0) — so the step carries
        // none (the C# keeps the previous pass's message).
        // WorldGen.cs:20729-20768 (ExposedGemsUnderground) sets no
        // progress.Message — only progress.Set(1.0) — so the step carries
        // none (the C# keeps the previous pass's message).
        // WorldGen.cs:12993.
        "floating islands" => PassMessage::Gen(12),
        // WorldGen.cs:16230 (Settle Liquids, W4-f25) — `Lang.gen[27]`.
        "settle liquids" => PassMessage::Gen(27),
        // WorldGen.cs:17989 (the FloatingIslandHouses pass's message).
        "floating island houses" => PassMessage::Key("WorldGeneration.FloatingIslandHouses"),
        // WorldGen.cs:16520.
        "slopes" => PassMessage::Gen(60),
        // WorldGen.cs:16715 (Waterfalls).
        "waterfalls" => PassMessage::Gen(69),
        // WorldGen.cs:16806 (Wall Variety).
        "wall variety" => PassMessage::Gen(79),
        // WorldGen.cs:16877 (Life Crystals).
        "life crystals" => PassMessage::Gen(28),
        // WorldGen.cs:16965 (Statues).
        "statues" => PassMessage::Gen(29),
        // WorldGen.cs:17244 (Surface Chests).
        "surface chests" => PassMessage::Gen(31),
        // WorldGen.cs:17840 (Cave Walls / CaveWallsInEnclosedSpaces).
        "cave walls" => PassMessage::Gen(63),
        // WorldGen.cs:15566.
        "living trees" => PassMessage::Key("WorldGeneration.LivingTrees"),
        // WorldGen.cs:15807 (W4-g36 A4 — the same LivingTrees message).
        "wood tree walls" => PassMessage::Key("WorldGeneration.LivingTrees"),
        // Surface Ore and Stone (W4-d104) sets only `progress.Set(1.0)` — no
        // message (`WorldGen.cs:18576-18641`): absent from the table.
        // WorldGen.cs:18653 — Lang.gen[85], inside `!denySomeGeneration`
        // (:18644) and `!noSurface` (:18651) (Place Fallen Log, W4-d104).
        "place fallen log" => PassMessage::Gen(85),
        // WorldGen.cs:19460 — the Spawn Point pass sets only
        // progress.Set(1.0), no message (W4-d104): absent from the table.
        // WorldGen.cs:20106.
        "trees" => PassMessage::Gen(40),
        // WorldGen.cs:19981-19994 (DyePlants) sets no progress.Message —
        // only progress.Set(1.0) — so the step carries none (the C# keeps
        // the previous pass's message).
        // WorldGen.cs:20230.
        "surface flora" => PassMessage::Gen(42),
        // WorldGen.cs:21431 — `Lang.gen[27]` (the settle message; the
        // extraLiquid seed overrides it to "WorldGeneration.WaterFeatures",
        // `:21434` — the classic feed is Gen(27)).
        "settle liquids again" => PassMessage::Gen(27),
        // WorldGen.cs:21491.
        "cacti" => PassMessage::Gen(38),
        // WorldGen.cs:21704 — `Lang.gen[84]`.
        "tile cleanup" => PassMessage::Gen(84),
        // WorldGen.cs:22166.
        "water plants" => PassMessage::Gen(88),
        // WorldGen.cs:22229 — `Language.GetTextValue("WorldGeneration.Speleothems")`.
        "stalac" => PassMessage::Key("WorldGeneration.Speleothems"),
        // WorldGen.cs:22318 — `Lang.gen[82]`.
        "remove broken traps" => PassMessage::Gen(82),
        // WorldGen.cs:22339 — `Lang.gen[86]`.
        "final cleanup" => PassMessage::Gen(86),
        // WorldGen.cs:22339 — the same FinalCleanup head (`Lang.gen[86]`): the
        // port splits that one pass into `final cleanup` + `seed finish`, so
        // the Finish*/ShimmerCleanUp/LiquidCheck work re-asserts gen[86]. The
        // C# raises gen[87] only as the pass's LAST statement (`:22687`) —
        // after that work — which is what the `world tail` row carries.
        "seed finish" => PassMessage::Gen(86),
        // WorldGen.cs:22687 - `Lang.gen[87]`, the LAST statement of the
        // FinalCleanup pass (after `FinalizeSecretSeeds`, `ShimmerCleanUp`
        // and the LiquidCheck sweep). The port's `world tail` step carries the
        // GenerateWorld tail and runs AFTER `seed finish` in
        // `EXECUTED_PIPELINE` (a01-s23-2), so the text now appears exactly at
        // the C#'s point: after the sweep, never during it.
        "world tail" => PassMessage::Gen(87),
        _ => return None,
    })
}

/// The classic feed with no seed flags — what [`step_message`] resolves to.
pub fn step_message(step: &str) -> Option<PassMessage> {
    classic_step_message(step)
}

/// The per-pass `if (...)` gates the C# wraps its `progress.Message = ...`
/// assignment in (`WorldGen.cs` anchors per arm). A closed gate performs no
/// assignment, so the previous pass's message persists —
/// [`step_message_with_flags`] returns `None` for it. Every `Skyblock`
/// `denyAllGeneration` / `denySomeGeneration` / `denyFloatingIslands`
/// pass-body gate and the `noSpiders` / `notTheBees` micro gates are
/// mirrored here: `apply_step` calls `begin_step` before its
/// `skyblock_prunes` body skip, so pruned skyblock passes still resolve a
/// message through this table.
///
/// F025 c3363 (micro-seed-gated sites) and c3364 (`WavyCaves`,
/// `CorruptionAndCrimson`); the `SecretSeed.Variations` combinations mirror
/// `WorldGen.cs:169-191` (`noSurfaceNoFloatingIslands`,
/// `noSurfaceNoLivingTrees`) and `WorldGen.cs:269-279`
/// (`actuallyNoTrapsForRealIMeanIt`).
fn message_gate_closed(
    step: &str,
    flags: crate::seeds::SeedFlags,
    micro_flags: crate::seeds::MicroSeedFlags,
) -> bool {
    use crate::seeds::{MicroSeedFlags as M, SeedFlags as F};
    let sky = flags.contains(F::SKYBLOCK);
    let no_surface = micro_flags.contains(M::NO_SURFACE);
    let surface_is_desert = micro_flags.contains(M::SURFACE_IS_DESERT);
    let round_landmasses = micro_flags.contains(M::ROUND_LANDMASSES);
    match step {
        // `WorldGen.cs:11560-11562` (DunesAndPyramidLocations).
        "dunes" => sky || no_surface,
        // `WorldGen.cs:11616-11618` (OceanSand).
        "ocean sand" => sky || no_surface,
        // `WorldGen.cs:11756-11758` (Tunnels).
        "cave fields" => sky || no_surface || surface_is_desert,
        // `WorldGen.cs:11822-11825` (MountainCaves).
        "mount caves" => sky || no_surface || surface_is_desert,
        // `WorldGen.cs:11896-11898` (DirtWallBackgrounds).
        "dirt wall backgrounds" => sky || no_surface,
        // `WorldGen.cs:12204-12206` (SurfaceCaves).
        "surface caves" => sky || no_surface,
        // `WorldGen.cs:12314-12316` (WavyCaves): only under Don't Starve.
        "wavy caves" => sky || !flags.contains(F::DONT_STARVE),
        // `WorldGen.cs:13932-14351` (CorruptionAndCrimson): the outer
        // `!Skyblock.denyAllGeneration` wraps both message arms.
        "evil" => sky,
        // `WorldGen.cs:14626-14628` (Lakes).
        "liquids" => sky || no_surface,
        // `WorldGen.cs:14966-14969` (BeachesAndOceanCleanup).
        "beaches" => sky || no_surface,
        // `WorldGen.cs:15211-15213` (GravitatingSandCleanup).
        "gravitating sand" => sky || round_landmasses,
        // `WorldGen.cs:15241-15252` (OceanCaves): the outer gate; the
        // message itself is the per-side draw arm (not a micro-seed gate).
        "ocean caves" => sky || round_landmasses || no_surface,
        // `WorldGen.cs:15325-15331` (DirtWallCleanup): the noSurface arm runs
        // only `DoNoSurfaceFillTheTop` and never writes gen[25].
        "clean up dirt" => sky || no_surface,
        // `WorldGen.cs:15564-15566` (LivingTrees) via
        // `Variations.noSurfaceNoLivingTrees` (`:181-191`).
        "living trees" => {
            sky || (no_surface
                && !micro_flags.contains(M::ERROR_WORLD)
                && !micro_flags.contains(M::EXTRA_LIVING_TREES))
        }
        // `WorldGen.cs:17595-17597` (Moss).
        "moss" => {
            sky || micro_flags.contains(M::WORLD_IS_FROZEN)
                || (flags.contains(F::NOT_THE_BEES)
                    && !flags.contains(F::REMIX)
                    && !flags.contains(F::DONT_STARVE))
        }
        // `WorldGen.cs:18368-18370`
        // (SpreadingGrassOnSurfaceSunflowersEvilsOnSurfaceAndLavaCleanup).
        "spreading grass" => {
            sky || (flags.contains(F::NOT_THE_BEES)
                && !flags.contains(F::REMIX)
                && !flags.contains(F::TENTH_ANNIVERSARY))
        }
        // `WorldGen.cs:18788-18795` (Traps): `!denySomeGeneration &&
        // !actuallyNoTrapsForRealIMeanIt && (!notTheBees || noTraps || remix)`.
        "traps" => {
            super::skyblock::deny_some_generation(flags, micro_flags)
                || super::pipeline::actually_no_traps_for_real(micro_flags)
                || (flags.contains(F::NOT_THE_BEES)
                    && !flags.contains(F::NO_TRAPS)
                    && !flags.contains(F::REMIX))
        }
        // `WorldGen.cs:16366-16408` (ShellPilesMarblePilesAndSpikePits): the
        // whole pass is `!Skyblock.denyAllGeneration && !noSurface` gated.
        "spike pits" | "shell piles" => sky || no_surface,
        // `WorldGen.cs:16340-16342` (Oasis).
        "oasis" => {
            sky || round_landmasses
                || no_surface
                || (flags.contains(F::NOT_THE_BEES) && !flags.contains(F::DONT_STARVE))
        }
        // `WorldGen.cs:12989-12993` (FloatingIslands):
        // `!denyFloatingIslands && !noSurfaceNoFloatingIslands` (`:169-178`).
        "floating islands" => {
            super::skyblock::deny_floating_islands(flags, micro_flags)
                || (no_surface
                    && !micro_flags.contains(M::ERROR_WORLD)
                    && !micro_flags.contains(M::EXTRA_FLOATING_ISLANDS))
        }
        // `WorldGen.cs:17242-17244` (SurfaceChests).
        "surface chests" => {
            super::skyblock::deny_some_generation(flags, micro_flags) || no_surface
        }
        // `WorldGen.cs:21489-21491` (CactusPalmTreesAndCoral).
        "cacti" => sky || no_surface,
        // `WorldGen.cs:22316-22318` (BrokenTrapCleanup).
        "remove broken traps" => {
            flags.contains(F::NO_TRAPS)
                && !flags.contains(F::TENTH_ANNIVERSARY)
                && !flags.contains(F::NOT_THE_BEES)
        }
        // The remaining `!Skyblock.denyAllGeneration` pass bodies
        // (`WorldGen.cs:3084`), gate anchors per row: SandPatches :11725,
        // RocksInDirt :11935, DirtInRocks :11965, Clay :11998,
        // SmallHoles :12047, DirtLayerCaves :12107, RockLayerCaves :12148,
        // IceBiome :12356, JunglePass :12506, MudCavesToJungleGrass :12512,
        // DesertBiome :12545, GlowingMushroomPatches :12596, Marble :12813,
        // Granite :12897, DirtToMud :13185, Silt :13205, OresAndShinies :13246,
        // Webs :13672, Underworld :13710, DitherSnakePass :14823,
        // Dungeon :14829, MountainCaveOpenings :14945, Gems :15122,
        // DemonAndCrimsonAltars :15840, LihzahrdTemple :15924,
        // LivingTreeWalls :15805, SettleLiquids :16228, CaveWallVariety :16804,
        // ChestsInJungleShrines :17324, UnderwaterChests :17359,
        // CaveWallsInEnclosedSpaces :17838, UndergroundJungleTrees :17968,
        // QuickCleanup :18003, Hellforges :18317, AlchemyHerbs :20128,
        // MicroBiomes :21070, SettleLiquidsPart2AndNotTheBees :21425,
        // LilypadsCattailsBambooAndSeaweed :22164.
        "sand patches" | "stone-in-dirt blobs" | "dirt-in-stone blobs" | "clay"
        | "small holes" | "dirt layer caves" | "rock layer caves"
        | "generate ice biome" | "jungle" | "mud caves to grass" | "full desert"
        | "mushroom patches" | "marble" | "granite" | "dirt to mud" | "silt"
        | "ores and gems" | "webs" | "ash blobs" | "dither snake" | "dungeon"
        | "mountain caves" | "gems" | "altars" | "beehives" | "lihzahrd temple"
        | "wood tree walls" | "settle liquids" | "wall variety" | "chests"
        | "water chests" | "underground jungle trees" | "quick cleanup"
        | "hellforge" | "herbs" | "campsites" | "sword shrines"
        | "mahogany trees" | "mining explosives" | "thin ice"
        | "dead man's chests" | "cave walls" | "settle liquids again"
        | "water plants" => sky,
        // The remaining `!Skyblock.denySomeGeneration` pass bodies
        // (`WorldGen.cs:3086-3100`), gate anchors per row: Waterfalls :16713,
        // LifeCrystals :16863, Statues :16963,
        // UndergroundHousesAndBuriedChests :17082,
        // PotsGraveyardsAndBoulderPiles :18124,
        // FallenLogsAndWaterFeatures :18644, Piles :18919,
        // SunflowersPart2 :20062, Trees :20104,
        // GrassPlantsEvilPlantsAndPumpkinsOnSurface :20228, Vines :20357,
        // Flowers :20611, Mushrooms :20763, LongMoss :20934,
        // TileCleanup :21701.
        "waterfalls" | "life crystals" | "statues" | "cave houses" | "pots"
        | "place fallen log" | "piles" | "sunflowers" | "trees" | "surface flora"
        | "vines" | "flowers" | "mushrooms" | "moss grass" | "tile cleanup" => {
            super::skyblock::deny_some_generation(flags, micro_flags)
        }
        // `WorldGen.cs:17987-17989` (FloatingIslandHouses):
        // `!Skyblock.denyFloatingIslands`.
        "floating island houses" => {
            super::skyblock::deny_floating_islands(flags, micro_flags)
        }
        // `WorldGen.cs:17471-17474` (SpiderCaves):
        // `!denyAllGeneration && !Variations.noSpiders`.
        "spider caves" => sky || micro_flags.no_spiders(),
        // `WorldGen.cs:17544-17546` (GemCaves):
        // `!denyAllGeneration && !notTheBees`.
        "gem caves" => sky || flags.contains(F::NOT_THE_BEES),
        // `WorldGen.cs:11539-11550`: the Skyblock pass is registered only
        // under `skyblockWorldGen`, so its gen[12] never lands on a classic
        // world.
        "skyblock" => !sky,
        _ => false,
    }
}

/// The seed-aware feed (`a01-s55-4`): the special-seed lanes that reassign
/// `progress.Message` AFTER the pass's classic assignment, plus the F025
/// c3363/c3364 micro-seed gates ([`message_gate_closed`] returns `None` when
/// the C# assignment's `if (...)` is closed so the previous message
/// persists). Only the steps whose C# pass has a seed-dependent write or gate
/// are overridden; every other step falls through to
/// [`classic_step_message`].
///
/// The last assignment wins, so every arm below is the C# pass's FINAL
/// message for that lane:
/// * `traps` — `:18792` `Lang.gen[34]`, then `:18793-18795`
///   `Lang.gen[91]` under `noTrapsWorldGen`.
/// * `settle liquids` / `settle liquids again` — `:16241-16245` /
///   `:21432-21435` raise `WorldGeneration.WaterFeatures` after
///   `Lang.gen[27]` when `SecretSeed.extraLiquid.Enabled`.
/// * `place fallen log` — `:18646-18653`: the extra-liquid arm first (also
///   gated on `!roundLandmasses`), then `Lang.gen[85]` only when the surface
///   exists; `NO_SURFACE` keeps the earlier text (or none).
/// * `spike pits` / `shell piles` — the shared
///   `ShellPilesMarblePilesAndSpikePits` pass: `MarblePiles` (`:16371`,
///   `dontStarveWorldGen`), then `AddSpikeCaves`'s `SpikeCaves` (`:16404`,
///   `noTrapsAndForTheWorthyNoCelebration`, `:24350`), then `ShellPiles`
///   (`:16408`, only when `!notTheBees`, so it wins when written).
pub fn step_message_with_flags(
    step: &str,
    flags: crate::seeds::SeedFlags,
    micro_flags: crate::seeds::MicroSeedFlags,
) -> Option<PassMessage> {
    use crate::seeds::{MicroSeedFlags, SeedFlags};
    if message_gate_closed(step, flags, micro_flags) {
        return None;
    }
    // `Skyblock.denyAllGeneration` / `denySomeGeneration` wrap the WHOLE C#
    // pass body (`WorldGen.cs:3084-3100`, the `skyblock.rs` tables), so a
    // pruned pass writes no `progress.Message` at all (audit 4 c31455/c31457:
    // settle liquids, sand patches, silt, webs, altars, fallen log, …).
    if super::pipeline::pass_name_id(step)
        .is_some_and(|vanilla| super::skyblock::skyblock_prunes(vanilla, flags, micro_flags))
    {
        return None;
    }
    match step {
        // `WorldGen.cs:12314-12316` (WavyCaves): only the Don't Starve body
        // assigns the message (the classic table carries no row: the gate
        // above already closed every non-Don't-Starve world).
        "wavy caves" => Some(PassMessage::Key("WorldGeneration.WavyCaves")),
        // `WorldGen.cs:14345-14351` (CorruptionAndCrimson): `drunkWorldGen`
        // resets the crimson arm's `flag` to false so the corruption arm's
        // gen[20] is written LAST; the non-drunk corruption-vs-crimson answer
        // needs the resolved `crimson` (`step_message_with_crimson`).
        "evil" if flags.contains(SeedFlags::DRUNK) => Some(PassMessage::Gen(20)),
        "traps" if flags.contains(SeedFlags::NO_TRAPS) => Some(PassMessage::Gen(91)),
        "settle liquids" | "settle liquids again"
            if micro_flags.contains(MicroSeedFlags::EXTRA_LIQUID) =>
        {
            Some(PassMessage::Key("WorldGeneration.WaterFeatures"))
        }
        "place fallen log" => {
            // `:18651-18653` — the surface arm writes LAST, so it wins
            // whenever the surface exists; the `:18646-18648` extra-liquid
            // text stands only on a surface-less world.
            if !micro_flags.contains(MicroSeedFlags::NO_SURFACE) {
                Some(PassMessage::Gen(85))
            } else if micro_flags.contains(MicroSeedFlags::EXTRA_LIQUID)
                && !micro_flags.contains(MicroSeedFlags::ROUND_LANDMASSES)
            {
                Some(PassMessage::Key("WorldGeneration.WaterFeatures"))
            } else {
                None
            }
        }
        "spike pits" | "shell piles" => {
            if !flags.contains(SeedFlags::NOT_THE_BEES) {
                Some(PassMessage::Key("WorldGeneration.ShellPiles"))
            } else if flags.no_traps_and_for_the_worthy_no_celebration() {
                Some(PassMessage::Key("WorldGeneration.SpikeCaves"))
            } else if flags.contains(SeedFlags::DONT_STARVE) {
                Some(PassMessage::Key("WorldGeneration.MarblePiles"))
            } else {
                None
            }
        }
        _ => classic_step_message(step),
    }
}

/// The resolved-evil feed for `CorruptionAndCrimson` (`WorldGen.cs:14001-14351`,
/// c3364 / a19-157): the C# computes `flag = crimson; if (drunkWorldGen) flag
/// = true;` (so the crimson arm writes gen[72] first), then
/// `if (drunkWorldGen) flag = false; if (!flag) progress.Message = gen[20]`
/// writes the corruption arm LAST. The final text is therefore gen[72] only
/// when `crimson && !drunk`, and gen[20] when `!crimson || drunk` (including
/// a drunk crimson world, whose second arm overwrites gen[72]).
///
/// `crimson` is the resolved `WorldGen.crimson` (`worldgen_job.rs:175-179`);
/// [`step_message_with_flags`] cannot resolve it and keeps gen[72] for a
/// non-drunk world. Every other step delegates there.
pub fn step_message_with_crimson(
    step: &str,
    flags: crate::seeds::SeedFlags,
    micro_flags: crate::seeds::MicroSeedFlags,
    crimson: bool,
) -> Option<PassMessage> {
    if step == "evil" {
        if message_gate_closed(step, flags, micro_flags) {
            return None;
        }
        return Some(
            if crimson && !flags.contains(crate::seeds::SeedFlags::DRUNK) {
                PassMessage::Gen(72)
            } else {
                PassMessage::Gen(20)
            },
        );
    }
    step_message_with_flags(step, flags, micro_flags)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dedupe witnesses: the eleven formerly duplicated rows resolve to
    /// their single surviving arm, and Surface Ore and Stone — which sets only
    /// `progress.Set(1.0)` in the C# — stays off the table, so the feed keeps
    /// the previous step's `gen[37]`.
    #[test]
    fn step_message_table_has_one_arm_per_step() {
        let cases = [
            ("clean up dirt", PassMessage::Gen(25)),
            (
                "quick cleanup",
                PassMessage::Key("WorldGeneration.QuickCleanup"),
            ),
            ("hellforge", PassMessage::Gen(36)),
            ("spreading grass", PassMessage::Gen(37)),
            ("traps", PassMessage::Gen(34)),
            ("piles", PassMessage::Gen(89)),
            ("sunflowers", PassMessage::Gen(39)),
            ("herbs", PassMessage::Gen(41)),
            ("water chests", PassMessage::Gen(33)),
            (
                "floating island houses",
                PassMessage::Key("WorldGeneration.FloatingIslandHouses"),
            ),
            (
                "wood tree walls",
                PassMessage::Key("WorldGeneration.LivingTrees"),
            ),
        ];
        for (name, want) in cases {
            assert_eq!(step_message(name), Some(want), "{name}");
        }
        assert!(step_message("surface ore and stone").is_none());
        assert!(step_message("not a step").is_none());
        // The FinalCleanup split (`a01-s23-2`): the `seed finish` step is the
        // pass's Finish*/ShimmerCleanUp/LiquidCheck tail, so it keeps gen[86];
        // gen[87] rides the `world tail` row (`WorldGen.cs:22687`).
        assert_eq!(step_message("seed finish"), Some(PassMessage::Gen(86)));
        assert_eq!(step_message("world tail"), Some(PassMessage::Gen(87)));
    }

    /// `a01-s55-4`: the seed-dependent last writes — the classic table stays
    /// untouched (`step_message`), and the flagged feed takes the C# pass's
    /// final assignment for each lane.
    #[test]
    fn step_message_with_flags_takes_the_seed_override() {
        use crate::seeds::{MicroSeedFlags, SeedFlags};
        let none = SeedFlags::none();
        let no_micro = MicroSeedFlags::none();
        // Classic flags resolve exactly like the seed-blind table.
        for step in ["traps", "settle liquids", "place fallen log", "shell piles"] {
            assert_eq!(
                step_message_with_flags(step, none, no_micro),
                step_message(step),
                "{step}"
            );
        }
        // Traps: `noTrapsWorldGen` rewrites gen[34] to gen[91] (`:18793`).
        assert_eq!(
            step_message_with_flags("traps", SeedFlags::from(SeedFlags::NO_TRAPS), no_micro),
            Some(PassMessage::Gen(91))
        );
        // Settle: `extraLiquid` rewrites gen[27] to WaterFeatures (`:16241`,
        // `:21432`).
        let liquid = MicroSeedFlags::from_sum(MicroSeedFlags::EXTRA_LIQUID);
        for step in ["settle liquids", "settle liquids again"] {
            assert_eq!(
                step_message_with_flags(step, none, liquid),
                Some(PassMessage::Key("WorldGeneration.WaterFeatures")),
                "{step}"
            );
        }
        // Place Fallen Log: the surface arm writes LAST (`:18653`), so an
        // extra-liquid world WITH a surface still ends on gen[85]; only the
        // surface-less world keeps the earlier WaterFeatures text
        // (`:18646-18648`).
        assert_eq!(
            step_message_with_flags("place fallen log", none, liquid),
            Some(PassMessage::Gen(85))
        );
        let liquid_no_surface = MicroSeedFlags::from_sum(
            MicroSeedFlags::EXTRA_LIQUID | MicroSeedFlags::NO_SURFACE,
        );
        assert_eq!(
            step_message_with_flags("place fallen log", none, liquid_no_surface),
            Some(PassMessage::Key("WorldGeneration.WaterFeatures"))
        );
        let dry_no_surface = MicroSeedFlags::from_sum(MicroSeedFlags::NO_SURFACE);
        assert_eq!(
            step_message_with_flags("place fallen log", none, dry_no_surface),
            None
        );
        // Shell/spike: `!notTheBees` writes ShellPiles last (`:16408`); a
        // not-the-bees no-traps FTW world gets SpikeCaves (`:16404`, gate at
        // `:11152`: `noTrapsWorld && getGoodWorld && !tenthAnniversaryWorld`);
        // a not-the-bees Don't Starve world gets MarblePiles (`:16371`, written
        // before AddSpikeCaves and left standing only when `notTheBees`
        // suppresses the `:16408` ShellPiles write).
        assert_eq!(
            step_message_with_flags("shell piles", none, no_micro),
            Some(PassMessage::Key("WorldGeneration.ShellPiles"))
        );
        let bees_no_traps_ftw = SeedFlags::from(
            SeedFlags::NOT_THE_BEES | SeedFlags::FOR_THE_WORTHY | SeedFlags::NO_TRAPS,
        );
        assert_eq!(
            step_message_with_flags("spike pits", bees_no_traps_ftw, no_micro),
            Some(PassMessage::Key("WorldGeneration.SpikeCaves"))
        );
        assert_eq!(
            step_message_with_flags(
                "shell piles",
                SeedFlags::from(SeedFlags::DONT_STARVE | SeedFlags::NOT_THE_BEES),
                no_micro
            ),
            Some(PassMessage::Key("WorldGeneration.MarblePiles"))
        );
        // not-the-bees with no spike-cave lane keeps the pass silent.
        assert_eq!(
            step_message_with_flags("shell piles", SeedFlags::from(SeedFlags::NOT_THE_BEES), no_micro),
            None
        );
    }

    /// F025 c3363 — every micro-seed-gated `progress.Message` site returns
    /// `None` when its C# gate is closed (the previous message persists), and
    /// reopens with the exact gate flags.
    #[test]
    fn f025_c3363_the_micro_seed_message_gates() {
        use crate::seeds::{MicroSeedFlags as M, SeedFlags as F};
        let none = F::none();
        let no_micro = M::none();
        let m = |bits: u64| M::from_sum(bits);
        let f = |bits: u16| F::from(bits);

        // The plain `!Skyblock.denyAllGeneration && !noSurface` arms
        // (`:11560`, `:11616`, `:11896`, `:12204`, `:14626`, `:14966`,
        // `:15325`, `:21489`, and `:17242` SurfaceChests).
        for step in [
            "dunes",
            "ocean sand",
            "dirt wall backgrounds",
            "surface caves",
            "liquids",
            "beaches",
            "clean up dirt",
            "cacti",
            "surface chests",
        ] {
            assert!(
                step_message_with_flags(step, none, no_micro).is_some(),
                "{step} classic"
            );
            assert_eq!(
                step_message_with_flags(step, none, m(M::NO_SURFACE)),
                None,
                "{step} closed by noSurface"
            );
        }
        // `!noSurface && !surfaceIsDesert` (`:11756`, `:11822`).
        for step in ["cave fields", "mount caves"] {
            assert!(step_message_with_flags(step, none, no_micro).is_some(), "{step} classic");
            assert_eq!(
                step_message_with_flags(step, none, m(M::NO_SURFACE)),
                None,
                "{step} noSurface"
            );
            assert_eq!(
                step_message_with_flags(step, none, m(M::SURFACE_IS_DESERT)),
                None,
                "{step} surfaceIsDesert"
            );
        }
        // `!roundLandmasses` (`:15211`); OceanCaves has no static row — the
        // `Lang.gen[90]` write (`:15252`) sits inside the per-side roll
        // (`:15248-15263`), so the adapter emits it mid-step only when a side
        // takes the branch (`ocean::ocean_caves`). The table stays silent on
        // every flag combination; the outer gate is `:15241`.
        assert!(step_message_with_flags("gravitating sand", none, no_micro).is_some());
        assert_eq!(
            step_message_with_flags("gravitating sand", none, m(M::ROUND_LANDMASSES)),
            None
        );
        assert_eq!(
            step_message_with_flags("ocean caves", none, no_micro),
            None,
            "ocean caves emits gen[90] mid-step, not from the static table"
        );
        assert_eq!(
            step_message_with_flags("ocean caves", none, m(M::ROUND_LANDMASSES)),
            None
        );
        assert_eq!(
            step_message_with_flags("ocean caves", none, m(M::NO_SURFACE)),
            None
        );
        // `!noSurfaceNoLivingTrees` (`:15564`) = noSurface && !errorWorld &&
        // !extraLivingTrees (`:181-191`).
        assert_eq!(
            step_message_with_flags("living trees", none, m(M::NO_SURFACE)),
            None
        );
        assert!(
            step_message_with_flags("living trees", none, m(M::NO_SURFACE | M::ERROR_WORLD))
                .is_some(),
            "errorWorld makes noSurfaceNoLivingTrees false"
        );
        assert!(
            step_message_with_flags(
                "living trees",
                none,
                m(M::NO_SURFACE | M::EXTRA_LIVING_TREES)
            )
            .is_some(),
            "extraLivingTrees makes noSurfaceNoLivingTrees false"
        );
        // `!denyFloatingIslands && !noSurfaceNoFloatingIslands` (`:12989`,
        // `:169-178`).
        assert_eq!(
            step_message_with_flags("floating islands", none, m(M::NO_SURFACE)),
            None
        );
        assert!(
            step_message_with_flags(
                "floating islands",
                none,
                m(M::NO_SURFACE | M::EXTRA_FLOATING_ISLANDS)
            )
            .is_some(),
            "extraFloatingIslands makes noSurfaceNoFloatingIslands false"
        );
        assert_eq!(
            step_message_with_flags("floating islands", f(F::SKYBLOCK), no_micro),
            None,
            "denyFloatingIslands"
        );
        assert!(
            step_message_with_flags(
                "floating islands",
                f(F::SKYBLOCK),
                m(M::EXTRA_FLOATING_ISLANDS)
            )
            .is_some(),
            "extraFloatingIslands reopens the skyblock island gate"
        );
        // `!roundLandmasses && !noSurface && (!notTheBees || dontStarve)`
        // (`:16340-16342`).
        assert_eq!(
            step_message_with_flags("oasis", none, m(M::ROUND_LANDMASSES)),
            None
        );
        assert_eq!(
            step_message_with_flags("oasis", none, m(M::NO_SURFACE)),
            None
        );
        assert_eq!(
            step_message_with_flags("oasis", f(F::NOT_THE_BEES), no_micro),
            None
        );
        assert!(
            step_message_with_flags("oasis", f(F::NOT_THE_BEES | F::DONT_STARVE), no_micro)
                .is_some(),
            "dontStarve reopens the bees oasis arm"
        );
        // ShellPiles pass `!noSurface` gate (`:16366`).
        assert_eq!(
            step_message_with_flags("shell piles", none, m(M::NO_SURFACE)),
            None
        );
        assert_eq!(
            step_message_with_flags("spike pits", none, m(M::NO_SURFACE)),
            None
        );
        // Moss `!worldIsFrozen && (!notTheBees || remix || dontStarve)`
        // (`:17595-17597`).
        assert!(step_message_with_flags("moss", none, no_micro).is_some());
        assert_eq!(
            step_message_with_flags("moss", none, m(M::WORLD_IS_FROZEN)),
            None
        );
        assert_eq!(
            step_message_with_flags("moss", f(F::NOT_THE_BEES), no_micro),
            None
        );
        assert!(
            step_message_with_flags("moss", f(F::NOT_THE_BEES | F::REMIX), no_micro).is_some()
        );
        assert!(step_message_with_flags(
            "moss",
            f(F::NOT_THE_BEES | F::DONT_STARVE),
            no_micro
        )
        .is_some());
        // SpreadingGrass `(!notTheBees || remix || tenthAnniversary)`
        // (`:18368-18370`).
        assert!(step_message_with_flags("spreading grass", none, no_micro).is_some());
        assert_eq!(
            step_message_with_flags("spreading grass", f(F::NOT_THE_BEES), no_micro),
            None
        );
        assert!(step_message_with_flags(
            "spreading grass",
            f(F::NOT_THE_BEES | F::REMIX),
            no_micro
        )
        .is_some());
        assert!(step_message_with_flags(
            "spreading grass",
            f(F::NOT_THE_BEES | F::TENTH_ANNIVERSARY),
            no_micro
        )
        .is_some());
        // Traps `:18788`: `!denySomeGeneration &&
        // !actuallyNoTrapsForRealIMeanIt && (!notTheBees || noTraps || remix)`.
        assert!(step_message_with_flags("traps", none, no_micro).is_some());
        assert_eq!(
            step_message_with_flags("traps", f(F::NOT_THE_BEES), no_micro),
            None
        );
        assert!(step_message_with_flags(
            "traps",
            f(F::NOT_THE_BEES | F::REMIX),
            no_micro
        )
        .is_some());
        assert!(step_message_with_flags(
            "traps",
            f(F::NOT_THE_BEES | F::NO_TRAPS),
            no_micro
        )
        .is_some());
        assert_eq!(
            step_message_with_flags("traps", none, m(M::ACTUALLY_NO_TRAPS)),
            None,
            "actuallyNoTraps with < 4 active secret seeds closes the pass"
        );
        let crowded = m(M::ACTUALLY_NO_TRAPS
            | M::NO_SURFACE
            | M::ERROR_WORLD
            | M::WORLD_IS_FROZEN);
        assert_eq!(
            step_message_with_flags("traps", none, crowded),
            Some(PassMessage::Gen(34)),
            "4 active secret seeds make actuallyNoTrapsForRealIMeanIt false"
        );
        // BrokenTrapCleanup `(!noTraps || anniversary || notTheBees)`
        // (`:22316-22318`).
        assert!(step_message_with_flags("remove broken traps", none, no_micro).is_some());
        assert_eq!(
            step_message_with_flags("remove broken traps", f(F::NO_TRAPS), no_micro),
            None
        );
        assert!(step_message_with_flags(
            "remove broken traps",
            f(F::NO_TRAPS | F::TENTH_ANNIVERSARY),
            no_micro
        )
        .is_some());
        assert!(step_message_with_flags(
            "remove broken traps",
            f(F::NO_TRAPS | F::NOT_THE_BEES),
            no_micro
        )
        .is_some());
        // The `!Skyblock.denyAllGeneration` half closes the deny-all arms.
        for step in ["dunes", "liquids", "oasis", "cacti", "living trees"] {
            assert_eq!(
                step_message_with_flags(step, f(F::SKYBLOCK), no_micro),
                None,
                "{step} skyblock"
            );
        }
        // c31447-c31452: the remaining `!denyAllGeneration` pass bodies.
        for step in [
            "settle liquids",
            "settle liquids again",
            "sand patches",
            "stone-in-dirt blobs",
            "dirt-in-stone blobs",
            "clay",
            "small holes",
            "dirt layer caves",
            "rock layer caves",
            "generate ice biome",
            "jungle",
            "mud caves to grass",
            "full desert",
            "mushroom patches",
            "marble",
            "granite",
            "dirt to mud",
            "silt",
            "ores and gems",
            "webs",
            "ash blobs",
            "dungeon",
            "dither snake",
            "mountain caves",
            "gems",
            "altars",
            "beehives",
            "lihzahrd temple",
            "quick cleanup",
            "hellforge",
            "herbs",
            "chests",
            "water chests",
            "wall variety",
            "underground jungle trees",
            "campsites",
            "cave walls",
            "wood tree walls",
            "water plants",
        ] {
            assert!(
                step_message_with_flags(step, none, no_micro).is_some(),
                "{step} classic"
            );
            assert_eq!(
                step_message_with_flags(step, f(F::SKYBLOCK), no_micro),
                None,
                "{step} skyblock denyAll"
            );
        }
        // `!Skyblock.denySomeGeneration`: closed under plain skyblock, reopened
        // by one of the eight micro seeds (`EXTRA_LIQUID` here).
        for step in [
            "waterfalls",
            "life crystals",
            "statues",
            "cave houses",
            "pots",
            "place fallen log",
            "piles",
            "sunflowers",
            "trees",
            "surface flora",
            "vines",
            "flowers",
            "mushrooms",
            "moss grass",
            "tile cleanup",
        ] {
            assert!(
                step_message_with_flags(step, none, no_micro).is_some(),
                "{step} classic"
            );
            assert_eq!(
                step_message_with_flags(step, f(F::SKYBLOCK), no_micro),
                None,
                "{step} skyblock denySome"
            );
            assert!(
                step_message_with_flags(step, f(F::SKYBLOCK), m(M::EXTRA_LIQUID)).is_some(),
                "{step} skyblock + extraLiquid reopens denySome"
            );
        }
        // `!Skyblock.denyFloatingIslands` (FloatingIslandHouses).
        assert_eq!(
            step_message_with_flags("floating island houses", f(F::SKYBLOCK), no_micro),
            None
        );
        assert!(
            step_message_with_flags(
                "floating island houses",
                f(F::SKYBLOCK),
                m(M::EXTRA_FLOATING_ISLANDS)
            )
            .is_some()
        );
        // SpiderCaves `!denyAllGeneration && !Variations.noSpiders`.
        assert_eq!(
            step_message_with_flags("spider caves", none, m(M::NO_SPIDER_CAVES)),
            None
        );
        assert_eq!(
            step_message_with_flags("spider caves", f(F::SKYBLOCK), no_micro),
            None
        );
        assert!(
            step_message_with_flags(
                "spider caves",
                none,
                m(M::NO_SPIDER_CAVES | M::MANY_SPIDER_CAVES)
            )
            .is_some(),
            "manySpiderCaves reopens the spider caves message"
        );
        // GemCaves `!denyAllGeneration && !notTheBees`.
        assert_eq!(
            step_message_with_flags("gem caves", f(F::NOT_THE_BEES), no_micro),
            None
        );
        assert_eq!(
            step_message_with_flags("gem caves", f(F::SKYBLOCK), no_micro),
            None
        );
        assert!(step_message_with_flags("gem caves", none, no_micro).is_some());
        // The Skyblock pass is registered only under `skyblockWorldGen`.
        assert_eq!(
            step_message_with_flags("skyblock", none, no_micro),
            None,
            "classic world never sets gen[12]"
        );
        assert_eq!(
            step_message_with_flags("skyblock", f(F::SKYBLOCK), no_micro),
            Some(PassMessage::Gen(12))
        );
    }

    /// F025 c3364 — `WavyCaves` is a Don't Starve-only body (`WorldGen.cs:
    /// 12314-12316`) and `CorruptionAndCrimson` writes gen[72] only for
    /// `crimson && !drunk`, gen[20] for `!crimson || drunk` (`:14001-14351`).
    #[test]
    fn f025_c3364_wavy_caves_and_evil_messages() {
        use crate::seeds::{MicroSeedFlags as M, SeedFlags as F};
        let none = F::none();
        let no_micro = M::none();
        // WavyCaves: no classic row and the classic feed stays silent.
        assert_eq!(step_message("wavy caves"), None);
        assert_eq!(step_message_with_flags("wavy caves", none, no_micro), None);
        assert_eq!(
            step_message_with_flags("wavy caves", F::from(F::DONT_STARVE), no_micro),
            Some(PassMessage::Key("WorldGeneration.WavyCaves"))
        );
        assert_eq!(
            step_message_with_flags(
                "wavy caves",
                F::from(F::DONT_STARVE | F::SKYBLOCK),
                no_micro
            ),
            None,
            "the skyblock denyAll gate closes the Don't Starve body"
        );
        // CorruptionAndCrimson: `flag = crimson; if (drunk) flag = true;`
        // then `if (drunk) flag = false; if (!flag) gen[20]`.
        let evil = |crimson: bool, flags: F| {
            step_message_with_crimson("evil", flags, no_micro, crimson)
        };
        assert_eq!(evil(true, none), Some(PassMessage::Gen(72)));
        assert_eq!(evil(false, none), Some(PassMessage::Gen(20)));
        assert_eq!(evil(true, F::from(F::DRUNK)), Some(PassMessage::Gen(20)));
        assert_eq!(evil(false, F::from(F::DRUNK)), Some(PassMessage::Gen(20)));
        // The seed-blind feed keeps gen[72] for a non-drunk world and takes
        // the drunk overwrite.
        assert_eq!(
            step_message_with_flags("evil", none, no_micro),
            Some(PassMessage::Gen(72))
        );
        assert_eq!(
            step_message_with_flags("evil", F::from(F::DRUNK), no_micro),
            Some(PassMessage::Gen(20))
        );
        // Skyblock closes the pass's outer gate.
        assert_eq!(
            step_message_with_crimson("evil", F::from(F::SKYBLOCK), no_micro, true),
            None
        );
        // Non-evil steps delegate unchanged.
        assert_eq!(
            step_message_with_crimson("liquids", none, no_micro, true),
            Some(PassMessage::Gen(19))
        );
    }

    /// Audit 4 c31455/c31457 — the skyblock denyAll/denySome wrappers close
    /// every gated pass's message (`WorldGen.cs:3084-3100`, `skyblock.rs`).
    #[test]
    fn skyblock_deny_gates_close_the_pass_messages() {
        use crate::seeds::{MicroSeedFlags as M, SeedFlags as F};
        let sky = F::from(F::SKYBLOCK);
        let none = F::none();
        let no_micro = M::none();
        // denyAllGeneration: every listed pass under skyblock writes nothing.
        for step in [
            "sand patches",
            "silt",
            "ores and gems",
            "webs",
            "ash blobs",
            "altars",
            "lihzahrd temple",
            "beehives",
            "cave walls",
            "settle liquids",
            "settle liquids again",
        ] {
            assert_eq!(
                step_message_with_flags(step, sky, no_micro),
                None,
                "{step} skyblock"
            );
            assert!(
                step_message_with_flags(step, none, no_micro).is_some(),
                "{step} classic"
            );
        }
        // denySomeGeneration: `place fallen log` is closed on plain skyblock
        // and opens with one of the eight micro-seeds.
        assert_eq!(
            step_message_with_flags("place fallen log", sky, no_micro),
            None
        );
        assert_eq!(
            step_message_with_flags(
                "place fallen log",
                sky,
                M::from(M::EXTRA_LIQUID)
            ),
            Some(PassMessage::Gen(85))
        );
    }
}
