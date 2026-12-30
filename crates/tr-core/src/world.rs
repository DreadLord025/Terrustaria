//! In-memory world: tile grid + metadata.

use crate::tile::Tile;

/// Chunk edge in tiles. Occupancy is per chunk and drives both draw culling and
/// (later) parallel light work.
pub const CHUNK: i32 = 64;

#[derive(Clone, Debug)]
pub struct World {
    pub name: String,
    /// Sparse per-tile extras for the rare paint/coating states that do not fit
    /// the packed 12-byte `Tile` (`WorldGen.paintWall`/`paintCoatWall`,
    /// `WorldGen.cs:44548`/`:44620`/`:44668`): wall paint (5 bits),
    /// `invisibleBlock`/`invisibleWall`/`fullbrightWall` (one bit each) —
    /// `C# Tile.bTileHeader&0x1F` (wall color) and the `bTileHeader3`/
    /// `sTileHeader` coating bits. Keyed by `index(x, y)`; absent = zero.
    /// Tile-side paint lives in `Tile.meta`, tile fullbright in `Tile.flags`
    /// (`FLAG_FULLBRIGHT`).
    pub extras: std::collections::HashMap<u32, u8>,
    /// The four wire colours as a sparse side table (`Tile.wire()`/`wire2()`/
    /// `wire3()`/`wire4()` are `sTileHeader` bits in the C# — `Tile.cs:623-657`
    /// — and the packed 12-byte `Tile` carries no header). Written by the
    /// wire-placing items, read by the wiring engine (`crate::wiring`).
    pub wires: crate::wiring::WireState,
    /// `TileEntity.ByID`/`ByPosition` (`TileEntity.cs:21-23`) — the placed
    /// tile entities and their position book (`crate::tile_entities`).
    pub tile_entities: crate::tile_entities::TileEntities,
    /// `Main.sign[0..31999]` (`Sign.cs:5`, `SaveSigns:1678`): the placed signs
    /// as a sparse slot array — index = the C# array slot, `None` = the C#
    /// null slot (trailing nulls trimmed). The slot id is stable across
    /// `Sign.KillSign`/`Sign.TextSign` and is the wire/save identity
    /// (`MessageBuffer.cs:2439-2481`). The section's fix-up halves live in
    /// `crate::wld::sections::signs`.
    pub signs: Vec<Option<crate::wld::sections::WldSign>>,
    /// `PressurePlateHelper.PressurePlatesPressed`
    /// (`LoadWeightedPressurePlates:3373`): the pressed plates, points only —
    /// the `bool[255]` pressure arrays are rebuilt on load and never persist.
    pub pressure_plates: Vec<crate::wld::sections::WldPressurePlate>,
    pub width: i32,
    pub height: i32,
    /// Row-major tile storage: `tiles[y * width + x]`.
    pub tiles: Vec<Tile>,
    /// `Main.tileFrameImportant`: tile types whose frames are stored in the save file.
    pub frame_important: Vec<bool>,
    /// Per-tile framing variants packed 2+2 bits — `Tile.bTileHeader2` bits 4-5
    /// (`frameNumber`) and bits 6-7 (`wallFrameNumber`) (`Tile.cs:464-482`).
    /// Keyed by `index(x, y)`: `frameNumber | wallFrameNumber << 2`. These are
    /// runtime-only fields in the C# (`SaveWorldTiles` `WorldFile.cs:1432-1604`
    /// never writes them), rolled from `WorldGen.genRand.Next(0, 3)` when a
    /// framing event resets (`WorldGen.cs:81705-81729`, `Framing.cs:318-321`,
    /// `Framing.cs:390-396`) and reused from storage otherwise.
    pub variants: Vec<u8>,
    /// The `.trwld` v18 load restored [`World::variants`] from the save
    /// (W4-d109, the save half of S1-A-3): the full-world framing passes
    /// reuse the stored values (`TileFrame`/`WallFrame` with
    /// `resetFrame: false`, `WorldGen.cs:81713`, `Framing.cs:399`) instead
    /// of re-rolling. A generated world, a retail `.wld` load and a pre-v18
    /// `.trwld` keep it false — the C#'s own reset semantics (the runtime
    /// bits are not serialized by `SaveWorldTiles`, `WorldFile.cs:1432-1604`,
    /// so they reset and re-roll on those paths). Port-only: the C# `.wld`
    /// has no such persistence (ANALYSIS "Autotiling").
    pub variants_from_save: bool,
    /// The runtime reset-roll stream of the framing variants — the port's
    /// `WorldGen.genRand` stand-in for `SquareTileFrame`'s centre re-roll
    /// (`WorldGen.cs:81705-81709`, `Framing.cs:389-395`), the same shape as
    /// [`crate::wiring::WireState`]'s `rand` (S1-L-6c). Vanilla reseeds
    /// `Main.rand` from the clock on load, so the runtime rolls are not
    /// reproducible there; the port seeds deterministically from the world seed
    /// via [`World::seed_frame_rng`].
    pub frame_rng: crate::unified_random::UnifiedRandom,
    /// The placement random-style stream — the port's `Main.rand` stand-in
    /// for `TileObject.CanPlace`'s `RandomStyleRange`/`SpecificRandomStyles`
    /// draws (`TileObject.cs:787`/:819, S1-F-7b). A dedicated stream like
    /// `craft_rng`/`frame_rng` (vanilla shares one `Main.rand`; the port keeps
    /// per-consumer streams so the worldgen contract streams stay untouched),
    /// seeded beside `frame_rng` via [`World::seed_frame_rng`].
    pub place_rng: crate::unified_random::UnifiedRandom,
    /// `TileObjectPreviewData.randomCache` (`TileObjectPreviewData.cs:31`) —
    /// the random-style stickiness cache `TileObject.CanPlace` reads
    /// (`TileObject.cs:764-792`/:796-824). `None` = the C# null static (the
    /// null-create :764-767 zero-initialises); the only writer is the
    /// `onlyCheck` preview writeback (:831-842, [`crate::tileobject::can_place_preview`]).
    pub tile_object_random_cache: Option<crate::tileobject::RandomCache>,
    /// `WorldGen.AllowedToSpreadInfections` (`WorldGen.cs:71502-71507`):
    /// set by the `update_world` caller from the journey
    /// `StopBiomeSpreadPower` and read by the growth dispatchers' infection
    /// rows and wall arms. Runtime-only (not persisted).
    pub allowed_to_spread_infections: bool,
    /// `Main._gameModeDifficultyOverride` (`Main.cs:2908-2911`): the Journey
    /// difficulty slider's value (`App::game_mode_difficulty_override`),
    /// synced by the runtime growth tick so `Main.Difficulty` /
    /// `Main.expertMode` (`Main.cs:2899-2926`) match C# in Journey worlds.
    /// `None` = no override (derive from `game_mode`). Runtime-only.
    pub difficulty_override: Option<f32>,
    /// c27578 — `CreativePowers.SpawnRateSliderPerPlayerPower` state for the
    /// nearest player while in a Journey world (`Main.IsJourneyMode`,
    /// `game_mode == 3`): `Some((spawns_disabled, remapped_multiplier))`.
    /// Read by the tombstone 85 ghost roll (`WorldGen.cs:44156-44171`:
    /// disabled → `num13 = 0`, else `max(1, (int)(num13 / value))`).
    /// `None` = not Journey / power locked. Runtime-only (not persisted).
    pub journey_spawn_rate: Option<(bool, f32)>,
    /// `WorldGen.growGrassUnderground` (`WorldGen.cs:4421`): set by the
    /// `UpdateWorld` loops for the not-the-bees / remix world shapes so
    /// `SpreadGrass` may convert dirt below `worldSurface`; cleared after the
    /// loops (`:71604`/`:71614`). Runtime-only (not persisted).
    pub grow_grass_underground: bool,
    /// `Tile.checkingLiquid()` — the transient per-cell "a liquid pass still
    /// owes this cell a check" flag (`LiquidSystem::checking`). The packed
    /// 12-byte `Tile` has no free bit, so the runtime liquid/growth ticks
    /// publish a sorted snapshot of tile indices here
    /// (`LiquidSystem::checking_snapshot`) for `WorldGen.PlaceTile`'s flower
    /// gate (`WorldGen.cs:60051`), read through [`World::is_checking_liquid`].
    /// Runtime-only (not persisted); empty = no cell is pending a check.
    pub checking_liquid: Vec<u32>,
    /// The `Liquid.tilesIgnoreWater(ignoreSolids: true)` window
    /// (`Liquid.cs:69-73` -> `WorldGen.SetBoulderSolidity` `:11035-11046`,
    /// `Main.tileSolid[546]`): while set, the grate 546 and the nine boulder
    /// kinds read as non-solid in the worldgen `SolidTile` predicates — the
    /// ShimmerCleanUp Shimmerator window (`WorldGen.cs:35162`/`:35205`) and the
    /// liquid pass windows (`Liquid.UpdateLiquid` `:995`/`:1166`, `QuickWater`
    /// `:115`/`:135`, `SettleWaterAt` `:153`/`:288`, `WaterCheck` `:81926`/
    /// `:82002`) whose `KillTile` cascades must see the boulders passable.
    /// Runtime-only.
    pub ignore_solids: bool,
    /// `Main.tileSolid[484]` (the RollingCactus): the live solidity slot the
    /// worldgen settle/cleanup passes poke false (`WorldGen.cs:16303`/
    /// `:21484`/`:22337`) and `SetBoulderSolidity(true)` (`:11035-11046`)
    /// restores; boots solid (`Main.cs:7750`). Runtime-only (not persisted).
    pub tile_solid_484: bool,
    /// `Main.tileSolid[225]` (Hive): boots solid (`Main.cs:10522`). The remix
    /// Spreading Grass arm forces it true around its `QuickWater(-2)` and then
    /// leaves it false (`WorldGen.cs:18555-18570`), and the Piles tail
    /// restores it (`:19616`). Runtime-only (not persisted).
    pub tile_solid_225: bool,
    /// `Main.tileSolid[162]` (BreakableIce): boots solid (`Main.cs:7431`).
    /// The `UndergroundHousesAndBuriedChests` tail clears it (`WorldGen.cs:17235`),
    /// Spider Caves restores it at its tail (`:17535`), `LihzahrdTemplePart2`
    /// (`:17827`) and `CaveWallsInEnclosedSpaces` (`:17835`) clear it again and
    /// the Larva tail restores it (`:21065`). Runtime-only (not persisted).
    pub tile_solid_162: bool,
    /// `Main.tileSolid[190]` (MushroomBlock) live slot: `SmoothWorld`'s tail
    /// clears it (`WorldGen.cs:16707`) and Piles restores it (`:19608`), with
    /// the UndergroundHouses window temporarily setting it true (`:17093`/
    /// `:17237`). Boots solid (`Main.cs:10579`). Runtime-only.
    pub tile_solid_190: bool,
    /// `Main.tileSolid[192]` (LeafBlock) live slot: Living Trees clears it
    /// (`WorldGen.cs:15800`), Remove Water From Sand sets it true (`:16335`),
    /// SmoothWorld clears it (`:16708`) and Piles restores it (`:19609`).
    /// Boots solid (`Main.cs:10544`). Runtime-only.
    pub tile_solid_192: bool,
    /// `Main.tileSolid[10]` (DoorClosed) live slot: `Liquid.worldGenTilesIgnoreWater`
    /// (`Liquid.cs:75-81`) clears it for the gen settle pass and the
    /// `:16302`/`:21483` tail restores it (`A06-0037`). Boots solid.
    /// Runtime-only.
    pub tile_solid_10: bool,
    /// `Main.tileSolid[191]` (LivingWood) live slot: the same
    /// `worldGenTilesIgnoreWater` clear/restore pair as 10 (`A06-0037`).
    /// Boots solid. Runtime-only.
    pub tile_solid_191: bool,
    /// `Main.tileSolid[137]` (Traps / dart trap) live slot: `JungleShrines`
    /// clears it at the pass tail (`WorldGen.cs:16223`) and `SmoothWorld`
    /// restores it (`:16706`). Boots solid (`Main.cs:7731`). Runtime-only
    /// (not persisted).
    pub tile_solid_137: bool,
    /// `Main.tileSolid[659]` (ShimmerBlock) live slot: `WorldGen.Reset` clears
    /// it for the whole pass loop (`WorldGen.cs:11511`, backed up `:11139`)
    /// and `RestoreTemporaryStateChanges` (`:22709-22715`) restores it after
    /// `GenerateWorld` (`:11119`). Boots solid (`TILE_SOLID` word 10), cleared
    /// by `run` / `GenerationRunner::new` and restored on completion.
    /// Runtime-only.
    pub tile_solid_659: bool,
    /// `Main.tileSolid[226]` (LihzahrdBrick): boots solid; FragileIce tail
    /// clears it (`WorldGen.cs:16796`), UndergroundHouses head/tail toggles it
    /// true/false (`:17090`/`:17234`), TemplePart2/CaveWalls restore true
    /// (`:17828`/`:17836`). Runtime-only.
    pub tile_solid_226: bool,
    /// `Main.tileSolid[229]` (Hive): boots solid; Piles head clears it
    /// (`WorldGen.cs:18924`) and Larva head restores it (`:21039`/`:21076`).
    /// Runtime-only.
    pub tile_solid_229: bool,
    /// `Main.tileSolid[232]` (WoodenSpike): boots solid; TemplePart2 and
    /// CaveWalls clear it (`WorldGen.cs:17830`/`:17837`) and Larva tail
    /// restores it (`:21064`). Runtime-only.
    pub tile_solid_232: bool,
    /// `Main.tileSolid[56]` (Obsidian): boots solid; the For-the-Worthy
    /// LifeCrystals head clears it (`WorldGen.cs:16871`) and MicroBiomes head
    /// restores it (`:21074`). Runtime-only.
    pub tile_solid_56: bool,
    /// `Main.tileSolid[481..=483]` (CrackedBricks): boot solid; SmoothWorld
    /// head sets them true (`:16521`) and its tail clears them (`:16709`);
    /// `RestoreTemporaryStateChanges` restores them after `GenerateWorld`.
    /// Runtime-only.
    pub tile_solid_481: bool,
    /// `Main.tileSolid[379]` (Bubble) live slot (`A06-0023`): boots solid
    /// (`Main.cs:9754`), cleared for the whole entity half of the tick
    /// (`Main.cs:18033`, before `UpdateWorld_Players`) and re-armed after
    /// `UpdateWorld_Time` (`:18079`). `Liquid.Update`/`QuickWater` also set it
    /// true (`Liquid.cs:453`/`:114`). Runtime-only (not persisted).
    pub tile_solid_379: bool,
    /// `Liquid.wetCounter` (`Liquid.cs:37`), `Liquid.stuckCount` (`:21`) and
    /// `Liquid.stuckAmount` (`:23`) (`A06-0109`): C# statics shared by both
    /// generation settle passes (`Settle Liquids` `WorldGen.cs:16226` and
    /// `Settle Liquids Again` `:21423`) and zeroed only by `Liquid.ReInit`
    /// (`Liquid.cs:83-102`, called once at `WorldGen.cs:11253`). Mirrored on
    /// the world so the per-pass `LiquidSystem` instances carry them across.
    /// Runtime-only (not persisted).
    pub liquid_wet_counter: usize,
    pub liquid_stuck_count: i32,
    pub liquid_stuck_amount: i32,
    /// `WorldGen.treeShakes`' per-day dedupe (`WorldGen.cs:63143`): the
    /// shaken tree bases (bottom x, bottom y), capped at 500. Runtime-only.
    pub tree_shakes: Vec<(i32, i32)>,
    /// Y of the first solid tile at the center of the map (approx. spawn altitude).
    pub spawn_y: i32,
    /// The bed spawn override (`Player.SpawnX/SpawnY`, `Player.cs:55358-55394`
    /// `ChangeSpawn` / `:55334-55356` `RemoveSpawn`) — `None` = the generated
    /// spawn. A port-only `.trwld` field: the C# keeps it in the *player*
    /// file's `spX/spY` rows (`Player.cs:55607-55610`, `:56324-56335`); the
    /// app syncs the two sides on save/load.
    pub bed_spawn: Option<(i32, i32)>,
    /// `ExtraSpawnPointManager.extraSpawnPoints` (`WorldFile.cs:1425` write /
    /// `:2501` read, v297+; `ExtraSpawnPointManager.cs:436-456`): the team-based
    /// extra respawn anchors as (X, Y) tile pairs — a count byte then that many
    /// i16 pairs. The c46 respawn lane's consumer reads them; the file
    /// round-trips the list (W4-f45).
    pub extra_spawn_points: Vec<(i16, i16)>,
    /// Spawn point from the save header (tile coordinates).
    pub spawn_x: i32,
    /// `Main.dungeonX`/`Main.dungeonY` (`Main.cs:1214-1216`) — the dungeon
    /// entrance anchor. Written by the dungeon step (the `plan_spans`
    /// `dungeon_x` + its surface row) and read from the `.wld` header; the
    /// Plantera bulb event's jungle-half rectangle keys on it
    /// (`WorldGen.cs:74129`, W4-c31 jungle residuals). The C# `WorldGen.Reset`
    /// writes 0 (`WorldGen.cs:6995-6996`); -1 is only the noDungeon/Skyblock
    /// sentinel (`WorldGen.cs:3182-3183`); discovery tests `< 0`
    /// (`WorldGen.cs:73277`) and the Old Man spawn tests `>= 0`
    /// (`Main.cs:67619`; the port's `world_sim/npcs.rs` arm matches). A
    /// never-generated port world starts 0: `growth.rs`'s recovery probe
    /// treats `<= 0` as unknown, the documented port deviation.
    pub dungeon_x: i32,
    /// `Main.dungeonY` (`Main.cs:1216`) — the dungeon anchor row (the same
    /// reset/discovery sites as [`Self::dungeon_x`]).
    pub dungeon_y: i32,
    /// `Main.worldSurface`: below this row the sun does not reach the surface.
    pub world_surface: f64,
    /// `GenVars.worldSurfaceHigh` (`TerrainPass.cs:233`): the highest surface
    /// row of the terrain pass. Read by the dual-dungeon underground entrance
    /// arm (`DungeonCrawler.cs:324`).
    pub surface_high: f64,
    /// `Main.rockLayer`: top of the underground rock layer.
    pub rock_layer: f64,
    /// `GenVars.rockLayer` (`TerrainPass.cs:232`): the RAW running rock line
    /// before the /6 snap. The remix lava override reads it (`:218`, A1-5).
    pub rock_raw: f64,
    /// `Dirt Wall Backgrounds` (`WorldGen.cs:11906-11915`) per-column stop
    /// offset: the clamped `Next(-1, 2)` walk `num` (0..=10) of each column,
    /// or `-1` where the pass painted nothing (gate closed / not run yet).
    /// The mud-wall arm's wall-above veto (`:78003`,
    /// `Main.tile[k, l - 1].wall != 2`) reads it: the port's `fill_terrain`
    /// pre-walls dirt 2 far below the band, so only rows `y < worldSurface +
    /// 10` with `y <= worldSurface + num[x]` carry a genuine band dirt wall.
    /// Runtime-only worldgen state (never saved).
    pub dirt_wall_band: Vec<i8>,
    /// `GenVars.desertHiveHigh` (`WorldGen.cs:11147`): the underground desert
    /// hive's tight top row — reset to `maxTilesY` and narrowed by
    /// `UpdateDesertHiveBounds` (`:10991-10997`) as the hive carves. Published
    /// on the world by the desert pass so the buried-chest `flag20` split
    /// (`:36041`) can read it at gen-time stocking (B7/F4).
    pub desert_hive_high: i32,
    /// `GenVars.desertHiveLow` (`WorldGen.cs:11148`): the hive's tight bottom
    /// row — reset to 0, narrowed with [`Self::desert_hive_high`].
    pub desert_hive_low: i32,
    /// `GenVars.CurrentDungeonGenVars.desertChestLootState`
    /// (`WorldGen.cs:36450-36454`): the dualDungeons desert `flag20`
    /// alternation toggled by each AddBuriedChest desert arm
    /// (`buried_chest.rs`). Runtime-only worldgen state (never saved).
    pub desert_chest_loot_state: bool,
    /// `GenVars.boulderPetsPlaced` (`GenVars.cs`, reset `WorldGen.cs:8270`):
    /// the world-wide pet-boulder (716) budget shared by the Dungeon trap
    /// pass (`:9312-9316`) and the later Traps pass (`:18786`). Mirrored on
    /// the world for the dungeon trap generator, which has no `GenVars`
    /// handle; `pipeline::step_dungeon` syncs it with `GenVars`. Runtime-only
    /// worldgen state (never saved).
    pub boulder_pets_placed: i32,
    /// `Main.time`: world time in ticks (0..=54000).
    pub time: f64,
    /// `Main.dayTime`: whether the saved world is in daylight.
    pub day_time: bool,
    /// `Main.sunModY` (`Main.cs:1284`): the sun vertical offset,
    /// written by the client `18 SetTime` reader (`MessageBuffer.cs:1347`;
    /// a14-g19-7) and read by `DrawSunAndMoon` (`Main.cs:64659`, hit rect
    /// `:64696`); decays *0.999 per draw (`:64698`). `gameMenu && netMode
    /// != 1` (`:64700`) gates only the title-screen mouse drag.
    pub sun_mod_y: i16,
    /// `Main.moonModY` (`MessageBuffer.cs:1348`): the sibling moon offset
    /// (`Main.cs:64678`/`:64696`, decay `:64699`).
    pub moon_mod_y: i16,
    /// `Main.moonType` (0..8): which `Images/Moon_*` sheet is drawn.
    pub moon_type: u8,
    /// `Main.moonPhase` (`0..=7` at runtime): the current-moon row in the
    /// sheet; advances one step each night turns into day (`Main.cs:19982`).
    /// The `.wld` stores it as a full `Int32` with no range check
    /// (`WorldFile.cs:2100`/`:1293`), so the field is `i32` (not `u8`) and any
    /// stored int round-trips unchanged (audit c29790-c29797).
    pub moon_phase: i32,
    /// `Main.sundialCooldown` (`Main.cs:2343`): ticks down once per dawn until
    /// the sundial may fast-forward again (0..=8). Saved in TRWLD v4.
    pub sundial_cooldown: u8,
    /// `Main.moondialCooldown` (`Main.cs:2347`): ticks down once per dusk
    /// (0..=8). Saved in TRWLD v4.
    pub moondial_cooldown: u8,
    /// `Main.fastForwardTimeToDawn` (`Main.cs:2341`): the sundial's fast-forward
    /// request, consumed by the next dawn transition. Persisted in the `.wld`
    /// world-flags block (`WorldFile.cs:1359` write / `:2234` read, since
    /// v264) and in the TRWLD world-flags block (`save.rs`).
    pub fast_forward_to_dawn: bool,
    /// `Main.fastForwardTimeToDusk` (`Main.cs:2345`): the moondial's
    /// fast-forward request, consumed by the next dusk transition. Persisted
    /// like the dawn flag (`WorldFile.cs:1433` write / `:2480` read).
    pub fast_forward_to_dusk: bool,
    /// `Main.hellBackStyle` (`Main.cs:682`, 0..2): picks the animated magma sheet `Background_125..127`
    /// and the hell floor row `Background_185..187` (`Main.cs:55313`/`:55470`).
    /// Rolled by `WorldGen.RandomizeCaveBackgrounds` (`WorldGen.cs:8194`) at
    /// generation (`:11366`, the `Next(3)` folded into the wired cave block)
    /// and once at process boot (`Main.cs:6888`, `Initialize_AlmostEverything`
    /// — BEFORE any world load, so the load's `WorldFile.cs:2093` read
    /// overwrites the boot roll, not vice versa; research/64 §2 corrected).
    /// The `.wld` DOES persist it (`WorldFile.cs:1286` write / `:2093` read —
    /// the old "not part of the format" note here was wrong); loaded worlds
    /// keep the stored value. C# keeps the full `Int32`, so
    /// the field is `i32` (audit c29790-c29797).
    pub hell_back_style: i32,
    /// `Main.caveBackX[0..4]` (`Main.cs:676`): the
    /// tile-x dividers between the four cave background bands, rolled by
    /// `RandomizeCaveBackgrounds` (`WorldGen.cs:8139-8196`) and consumed by g72's
    /// cave-style machine (`render/bg_styles.rs::BgStylePickInput`). Only
    /// `[0..3]` are rolled/persisted (`WorldFile.cs:1277-1279`) or sent
    /// (`NetMessage.cs:258-278`); `[3]` keeps its C# initial 0 forever. The
    /// FINAL keep-one (research/92 §2.1-FINAL) adopts g72's `[i32; 4]` shape.
    pub cave_back_x: [i32; 4],
    /// `Main.caveBackStyle[0..4]` (`Main.cs:678`): the four pairwise-distinct cave
    /// band styles (`Next(8)` + rejection loops, `WorldGen.cs:8147-8191`). Persisted
    /// (`WorldFile.cs:1280-1283`).
    pub cave_back_style: [i32; 4],
    /// `Main.iceBackStyle` (`Main.cs:680`, `Next(4)` `WorldGen.cs:8193`) and
    /// `Main.jungleBackStyle` (`Main.cs:684`, `Next(2)` `:8195`): the ice/jungle
    /// cavern back styles. Persisted (`WorldFile.cs:1284-1285`), full `Int32`
    /// in the C# (read `:2091-2092`).
    pub ice_back_style: i32,
    pub jungle_back_style: i32,
    /// `Main.treeX[0..3]` (`Main.cs:672`): the tile-x dividers between the four
    /// forest sets, rolled by `RandomizeTreeStyle` (`WorldGen.cs:8064-8137`) and
    /// consumed by `GetPreferredBGStyleForPlayer` (`Main.cs:64247-64254`) and the
    /// tree-top area pick (`TreeTopsInfo.cs:141`). The vanilla reset pins all three
    /// to `maxTilesX` (`WorldGen.cs:7073-7075`); the port keeps the reset values in
    /// `World::new` and rolls them in the wired tail. Persisted (`WorldFile.cs:1270-1272`).
    pub tree_x: [i32; 3],
    /// `Main.treeStyle[0..4]` (`Main.cs:674`): the four tree-top variations
    /// (`Next(6)` + rejection + the 0→4 promotion, `WorldGen.cs:8069-8136`), copied
    /// into `TreeTops._variations[0..4]` (`TreeTopsInfo.cs:224-227`). Persisted
    /// (`WorldFile.cs:1273-1276`). Distinct from `forest_bg_styles` (the treeBG1..4
    /// setBG styles) — the C# keeps them as two separate arrays.
    pub tree_style: [i32; 4],
    /// `WorldGen.TreeTops._variations` (`TreeTopsInfo.cs:40`, `int[]`, 13 areas —
    /// `AreaId.Count` `:37`). The C# keeps arbitrary `int32` through `Load`/`Save`
    /// (`:42-63`, no clamp), so the field is `[i32; 13]`; only the network
    /// `7 WorldInfo` body casts to one byte per area (`SyncSend`, `:65-71`).
    /// `CopyExistingWorldInfo` (`:217-232`) seeds 0..3 from `tree_style` and
    /// 4..12 from the biome `setBG` styles. Recorded by R-L7-2 so the wire
    /// value survives on a client and is the look-up source for
    /// [`crate::tree`]'s future variation render.
    pub tree_tops: [i32; 13],
    /// `WorldGen.treeBG1..4` (`setBG` slots 0/10/11/12): the four pairwise-distinct
    /// forest tree-set styles rolled by `RandomizeBackgrounds`
    /// (`WorldGen.cs:7895-7958`). `SetForestBGSet` (`WorldGen.cs:7639-7768`) expands
    /// each into its tree-line/hill ids — g70 owns that draw-side table; this lane
    /// owns the roll + the style bytes. Persisted (`WorldFile.cs:1335`, `:1394-1396`).
    pub forest_bg_styles: [u8; 4],
    /// `WorldGen.underworldBG` (`setBG` slot 9, `Next(3)` `WorldGen.cs:7957`): the
    /// underworld stack style — g72 owns the draw side (`render/underworld_bg.rs`);
    /// this lane owns the roll + the byte. Persisted (`WorldFile.cs:1393`).
    pub underworld_bg_style: u8,
    // Per-biome surface background *style* variants (`WorldGen.corruptBG`,
    // `jungleBG`, `hallowBG`, `crimsonBG`, `mushroomBG`). The `.wld` stores the
    // style byte (`IO/WorldFile.cs:1336-1340`, `:1392`) and `WorldGen.setBG`
    // expands it into the three `Background_<id>` textures — see
    // [`surface_bg_texture_ids`].
    pub corrupt_bg_style: u8,
    pub jungle_bg_style: u8,
    pub hallow_bg_style: u8,
    pub crimson_bg_style: u8,
    pub mushroom_bg_style: u8,
    /// `WorldGen.crimson` (`WorldGen.cs:4158`) — the WORLD evil type: true
    /// crimson, false corruption. Set at generation from `GenOptions.crimson`
    /// (the UI pick / `roll_crimson`), persisted in the `.wld` flags block
    /// (`WorldFile.cs:1298`/`:2106`) and the `.trwld` v18 tail. W4-g69: the
    /// cloud lane's `RollRareCloud` type-36 gate (`Cloud.cs:196`,
    /// `NPC.downedBoss2 && WorldGen.crimson`) reads it; the shop/lang/loot
    /// consumers still fold their own defaults (their lanes' rows).
    pub crimson: bool,
    /// `GenVars.crimsonLeft` (`WorldGen.cs:11242`, drawn `Next(2)` at the
    /// Reset): which world half carries the crimson. Independent of
    /// [`Self::crimson`] — a corrupt world still draws a crimson side. Read by
    /// `AddBuriedChest`'s side gate (`WorldGen.cs:36600`, ported in
    /// `buried_chest.rs`) and the dungeon chest flags.
    pub crimson_left: bool,
    /// `WorldGen.snowBG` (`setBG` slot 3), `desertBG` (slot 6) and `oceanBG`
    /// (slot 7) — the three style bytes the W4-g71 lane adopts. The snow slot
    /// also drives `Main.snowMntBG`, the desert slot the four
    /// `Main.desertBackgroundSet` variants and the ocean slot `Main.oceanBG`
    /// (a single texture id, not a triple).
    pub snow_bg_style: u8,
    pub desert_bg_style: u8,
    pub ocean_bg_style: u8,
    /// Runtime-only atlas-overflow mask (`build_atlas_inner`'s 8192 guard):
    /// bit `slot - 1` set means the surface bg slot was reverted to slot-0
    /// for atlas packing/rendering because its sheets overflow the strict
    /// 8192 px page layer. Never persisted: the `*_bg_style` bytes above stay
    /// the world's real styles (save.rs / `.wld` / net info round-trip them
    /// unchanged); only the render lookups fall back to the slot-0 sheets
    /// (`surface_bg_style`), matching the C# where surface bgs draw outside
    /// the tile atlas (S1-G-13).
    pub bg_atlas_revert: u16,
    /// Y of the first solid tile in each column (background/sky horizon).
    pub column_surface: Vec<i32>,
    /// Chunk grid size (`ceil(width / CHUNK) * ceil(height / CHUNK)`).
    pub chunks_x: i32,
    pub chunks_y: i32,
    /// One flag per chunk: contains at least one active tile, wall or liquid.
    pub chunk_has: Vec<bool>,
    /// Generation seed (`0` for worlds loaded from the original `.wld` format).
    pub seed: u64,
    /// The seed *text* (`Main.ActiveWorldFileData.SeedText`, the `.wld`
    /// header's `WorldFile.cs:1241` write / `:1982-1986` read) kept verbatim,
    /// so a text seed (a secret-seed spelling like `getfixedboi`) survives a
    /// re-save instead of being replaced by its derived number. [`World::seed`]
    /// is derived from it through `WorldFileData.TranslateSeed`
    /// (`WorldFileData.cs:380-397`). Empty with `seed_text_known == false`
    /// for a world that never came from a `.wld` header; the writer then
    /// falls back to `seed.to_string()`. `seed_text_known == true` with an
    /// empty string is a real `.wld` text (`SetSeedToEmpty`, or a pre-179
    /// file where `LoadHeader` calls `SetSeedToEmpty`) and must be written
    /// back verbatim (`WorldFile.cs:1241`).
    pub seed_text: String,
    /// Whether [`World::seed_text`] is authoritative (true for a `.wld` load
    /// and for the explicit setters) rather than the "no text" default of a
    /// generated world.
    pub seed_text_known: bool,
    /// The four world bounds the `.wld` header stores: `[left, right, top,
    /// bottom]` (`WorldFile.cs:1245-1248` write / `:1997-2000` read, the
    /// `Main.leftWorld/rightWorld/topWorld/bottomWorld` floats truncated to
    /// `int`). `None` = a world that never came from a header (a generated
    /// world): `WorldGen.setWorldSize` only assigns `right = maxTilesX * 16`
    /// and `bottom = maxTilesY * 16` (`WorldGen.cs:6497-6503`), so the writer
    /// falls back to that same derivation with `0` left/top. A loaded header's
    /// right/bottom are normalized the same way by `clearWorld` → `setWorldSize`
    /// (A05-0199); left/top stay as read.
    pub bounds: Option<[i32; 4]>,
    /// `Main.WorldFileMetadata` (`IO/WorldFile.cs:1936`/`:1192`): the `.wld`
    /// header's 20-byte metadata (revision + favourite bit) as the live world
    /// carries it. `None` = the `FromCurrentSettings(FileType.World)` state
    /// (revision 0, not favourite — a generated world, or a pre-135/pre-88
    /// load: `WorldFile.cs:605`, `:1947`, `:3487`). A v2 load stores the
    /// file's metadata here and `wld::save` bumps it in place like
    /// `IncrementAndWrite` (`:1192`) instead of re-reading the old file
    /// (A05-0201).
    pub wld_metadata: Option<crate::wld::FileMetadata>,
    /// `Main.GameMode` (`WorldFile.cs:1257` write / `:2011` read): the world's
    /// difficulty — 0 Classic / 1 Expert / 2 Master / 3 Journey
    /// (`GameModeID.cs:15-22`, `Main.IsJourneyMode` `:2634`). The expert/master
    /// scaling lane (W4-e25) reads it; the creation draft's `_optionDifficulty`
    /// (`UIWorldCreation.cs:129`) is its source. The `.wld` stores an i32 from
    /// v209; below that a bool (expert) plus the v208 master byte (`:2029-2040`).
    pub game_mode: i32,
    /// The classic secret-seed flags (`Main.drunkWorld` & friends — the
    /// `WorldGen.Reset()` set, `WorldGen.cs:11115-11123`): the world's
    /// special-world identity. Runtime readers (loot/fish/variant/wind
    /// conditions) and the save layers read them; the worldgen passes get
    /// them through [`crate::worldgen::GenOptions`]. Persisted in TRWLD v6
    /// and read from the `.wld` header flags block.
    pub seeds: crate::seeds::SeedFlags,
    /// M5-SEED-2: the 37 modular micro-seed flags (`WorldGen.SecretSeed`,
    /// `WorldGen.cs:341-413`) — the `activeSecretSeedCount` population and
    /// the per-seed gates the worldgen arms and the runtime readers read.
    /// Persisted in TRWLD v7; `.wld` worlds re-derive them from the seed
    /// text (`WorldFileData.SetSeed` + `CheckInputForSecretSeed`), because
    /// the C# stores no micro-seed bytes in the file.
    pub micro_seeds: crate::seeds::MicroSeedFlags,
    /// `WorldGen.Skyblock.lowTiles` (`WorldGen.cs:3079`) — the skyblock
    /// low-tile-density flag the scene thresholds read (`SceneMetrics
    /// .SnowTileThreshold`/`DesertTileThreshold`, `SceneMetrics.cs:154-176`:
    /// 300 when set, 1500 normal). Computed by [`World::scan_skyblock_low_tiles`]
    /// (the `Skyblock.ScanTiles` + `Calculate` lowTiles arm, `WorldGen.cs:3210-
    /// 3218`/`:3238-3265`) at world load (`WorldFile.cs:766`) and generation
    /// completion. Field shape adopted from W4-f24's `SkyblockState.low_tiles`
    /// (the runtime ledger lives on `World` here, not the generator state).
    /// Folded from g67 `f8c4b659` (research/134 R5).
    pub skyblock_low_tiles: bool,
    /// `WorldGen.Skyblock.noAltars` (`WorldGen.cs:3104-3122`, cached census):
    /// true when no active tile 26 (altar) is present in the `ScanTiles`
    /// 40-margin band (`WorldGen.cs:3191-3218`); seeded at load/generation by
    /// [`World::scan_skyblock_low_tiles`] and cleared to false (never
    /// re-derived at dusk) by the EoC altar drop (`NPC.cs:80572-80583`).
    pub skyblock_no_altars: bool,
    /// `WorldGen.Skyblock.noHellstone` (`WorldGen.cs:3154` / `:3174-3177`) —
    /// the runtime twin of the generator `SkyblockState` ledger, computed by
    /// [`World::scan_skyblock_low_tiles`]: NO active tile 58 (hellstone) in
    /// the 40-margin interior. The slime item-content init reads it
    /// (`NPC.cs:60393`).
    pub skyblock_no_hellstone: bool,
    /// `WorldGen.Skyblock.noFossils` (`:3155` / `:3178-3181`): no tile 404
    /// (fossil) in the interior. Read by the slime item-content init
    /// (`NPC.cs:60428`).
    pub skyblock_no_fossils: bool,
    /// `WorldGen.Skyblock.noLifeCrystals` (`:3156` / `:3182-3185`): no tile
    /// 12 (life crystal) in the interior. Read by the slime item-content
    /// init (`NPC.cs:60452`).
    pub skyblock_no_life_crystals: bool,
    /// `WorldGen.Skyblock.noDungeon` (`WorldGen.cs:3105` / `:3115-3118` /
    /// `:3153-3156`): no active `Main.tileDungeon` brick and no
    /// `Main.wallDungeon` wall in the 40-margin interior. Gates the dungeon
    /// loot drop (`NPC.cs:79836-79839`) and resets the dungeon anchor
    /// (`WorldGen.cs:3180-3184`).
    pub skyblock_no_dungeon: bool,
    /// `WorldGen.Skyblock.noTemple` (`:3106` / `:3123-3126` / `:3157-3160`):
    /// no active tile 226 and no wall 87 in the interior. Gates the Lihzahrd
    /// loot drop (`NPC.cs:79844-79847`).
    pub skyblock_no_temple: bool,
    /// `WorldGen.Skyblock.noHellforge` (`:3110` / `:3139-3146`): no active
    /// tile 77 or 133 in the interior. Gates the hellforge drop
    /// (`NPC.cs:79840-79843`).
    pub skyblock_no_hellforge: bool,
    /// `WorldGen.Skyblock.hasTile` (`WorldGen.cs:3113-3147` / `:3193-3196` /
    /// `:71982`) — C0651: the tile-kind census accumulated by `CountTiles`'s
    /// per-column sweep (`count_tiles`) or by `ScanTiles`
    /// (`scan_skyblock_low_tiles`) and consumed/cleared by `Calculate`
    /// (`skyblock_calculate`). Only booleans: `Calculate` walks this array,
    /// never the world grid.
    pub skyblock_has_tile: Vec<bool>,
    /// `WorldGen.Skyblock.hasWall` (`WorldGen.cs:3151-3161` / `:3198-3201` /
    /// `:71976`) — C0651: the wall census, set for every swept cell (inactive
    /// included), consumed/cleared by `skyblock_calculate`.
    pub skyblock_has_wall: Vec<bool>,
    /// `WorldGen.Skyblock.currentActiveTiles` (`WorldGen.cs:3164-3165` /
    /// `:3193` / `:71981`) — C0651: active tiles seen across the current
    /// census sweep; reset by `skyblock_calculate` and at the `ScanTiles`
    /// start.
    pub skyblock_active_tiles: i64,
    /// `NPC.AnyLifeCrystalSlimes()` (`NPC.cs:89861-89871`) — the per-tick
    /// snapshot of the C# `Main.npc` scan (an active type-1 slime already
    /// carrying `ai[1] == 29`). `world_sim::npcs::update_npcs` stamps it
    /// before the NPC loop (the C# static reads the live list); the slime
    /// item-content init reads it (`:60452`).
    pub any_life_crystal_slimes: bool,
    /// `NPC.CountNPCS(658)` (`NPC.cs:61985`) — the per-tick snapshot of the
    /// active type-658 (Queen Slime blue minion) NPC count, the caller
    /// included. `world_sim::npcs::update_npcs` stamps it before the NPC
    /// loop and refreshes it at each 658 slot turn (the C# static reads the
    /// live list); the 658 slime arm reads it via `SlimeCtx::count_npcs_658`.
    pub count_npcs_658: i32,
    /// `NPC.CountNPCS(32)` (`NPC.cs:22244`) — the per-tick snapshot of the
    /// active Dark Caster (32) NPC count. `world_sim::npcs::update_npcs`
    /// stamps it before the NPC loop (the C# static reads the live list);
    /// the For-the-Worthy / red-hat Skeletron spin's Dark-Caster spawn
    /// (`NPC.cs:22236-22274`, A02-0036) reads it.
    pub count_npcs_32: i32,
    /// Bumped by every tile/wall/liquid mutation; the light (D2) and instance (G6)
    /// caches key on it so an edit invalidates them. Loading does not bump it.
    pub revision: u64,
    /// `Main.eclipse` — the hardmode event flag (readers: `AmbienceServer
    /// .cs:34`, `:66`). Persisted in the flags block — the C# writes the
    /// save-time snapshot `_tempEclipse` (`WorldFile.cs:1295`).
    pub eclipse: bool,
    /// `Main.bloodMoon` (`AmbienceServer.cs:50`); persisted the same way
    /// (`_tempBloodMoon`, `WorldFile.cs:1294`).
    pub blood_moon: bool,
    /// `Main.AnnouncementBoxDisabled` (`Main.cs:3073`): the `-disableannouncementbox`
    /// launch switch gates the announcement box's case 425 (`Wiring.cs:1190`).
    pub announcement_box_disabled: bool,
    /// `Main.AnnouncementBoxRange` (`Main.cs:66530`, stock −1): the range in
    /// px inside which the box's text reaches the player (`Wiring.cs:1202`).
    pub announcement_box_range: i32,
    /// `Main.raining` / `Main.rainTime` / `Main.maxRaining` — the rain
    /// event's persisted state. The C#'s flag block writes the save-time
    /// snapshot (`_tempRaining`/`_tempRainTime`/`_tempMaxRain`,
    /// `WorldFile.cs:1329-1331`; `SetTempToOngoing` `:1073-1075` copies the
    /// live values before the write) and `SetOngoingToTemps` (`:160-162`)
    /// restores them on load — `Main.cloudAlpha` comes back as `maxRaining`.
    /// The live state lives on the App's `Rain` (`tr-app/src/rain.rs`);
    /// these are the file payload the save path syncs both ways (S1-J-7).
    pub raining: bool,
    pub rain_time: i32,
    pub max_raining: f32,
    /// `Main.cloudAlpha` as `SecretSeed.DoRainsForAYear` leaves it on a fresh
    /// `rainsForAYear` world (`WorldGen.cs:1872-1873`: the `moreLightning`
    /// arm pins 0.9 after `ChangeRain(instant, 1f)` set `maxRaining` to 1.0).
    /// 0 for ordinary worlds (the app then uses `max_raining`, the
    /// `SetOngoingToTemps` rule `cloudAlpha := maxRaining`), so it is not
    /// part of the `.wld` payload.
    pub cloud_alpha: f32,
    /// `Sandstorm.Happening` / `TimeLeft` / `Severity` / `IntendedSeverity`
    /// (`Sandstorm.cs:14-20`): the sandstorm event's persisted state. The
    /// C# writes the save-time snapshot `_tempSandstorm*` in the flags block
    /// (`WorldFile.cs:1386-1389`, filled by `SetTempToOngoing:1069-1072`) and
    /// restores it on load (`SetOngoingToTemps:170-173`). The live state lives
    /// on the App (`App.sandstorm`, `tr_core::scene::Sandstorm`); these are the
    /// file payload the save path syncs both ways.
    pub sandstorm_happening: bool,
    pub sandstorm_time_left: i32,
    pub sandstorm_severity: f32,
    pub sandstorm_intended_severity: f32,
    /// `CurrentFrameFlags.SleepingPlayersCount == ActivePlayersCount &&
    /// SleepingPlayersCount > 0` (`Main.cs:17856-17859` → `UpdateTimeRate`'s
    /// all-asleep flag, `Main.cs:6209`): every present player is fully asleep
    /// (`PlayerSleepingHelper.FullyFallenAsleep`, 120 ticks). The sim feeds it
    /// per frame — `Main.UpdateWorld_Players` computes the counts before
    /// `UpdateTime` reads them. Runtime-only, not saved.
    pub all_players_asleep: bool,
    /// The downed-boss flags (`NPC.downed*` statics, `NPC.cs:6340-6380`):
    /// the world-persistent boss states. The save wire rides the .wld
    /// flags block (M6-SAVE's world sections).
    pub downed_slime_king: bool,
    /// `NPC.downedQueenSlime` (`Chest.cs:3428`'s stock gate) — the vanilla
    /// `.wld` flags block carries it (`WorldFile.cs:1413`); the port's own
    /// save rides the v15 tail (S1-F-16).
    pub downed_queen_slime: bool,
    pub downed_eoc: bool,
    /// `NPC.EoCKilledToday` / `NPC.WoFKilledToday` (`NPC.cs:6611`/`:6613`):
    /// the daily boss-death latches the Badger's Hat drop reads
    /// (`DoDeathEvents_DropBossPotionsAndHearts`, `NPC.cs:79003-79015`);
    /// both reset at dusk (`NPC.ResetBadgerHatTime`, `Main.cs:65221`).
    /// Runtime-only, not saved.
    pub eoc_killed_today: bool,
    pub wof_killed_today: bool,
    pub downed_eow: bool,
    pub downed_skeletron: bool,
    pub downed_queen_bee: bool,
    pub downed_mech_boss1: bool,
    pub downed_mech_boss3: bool,
    pub downed_mech_boss2: bool,
    /// `NPC.downedMechBossAny` (`WorldFile.cs:1306` write / `:2114` read):
    /// the C# keeps this as its own saved byte (it is normally the OR of the
    /// three, but a hand-edited file can differ). The port writes the stored
    /// value and the runtime predicate ORs it (D5-8).
    pub downed_mech_boss_any: bool,
    pub downed_plant_boss: bool,
    /// `Main.ServerSideCharacter` (`MessageBuffer.cs:567`): the `7 WorldInfo`
    /// bit 6. Runtime-only, not saved. The port does not run SSC servers (the
    /// local-character save block / `MarkAsServerSide` is out of scope), but
    /// the wire flag lands here instead of being dropped silently.
    pub server_side_character: bool,
    /// The Goblin Army invasion (`Main.invasionType = 1`). Derived mirror of
    /// [`Self::invasion_type`] (kept in sync by the .wld/.trwld loaders and
    /// the invasion start/update paths).
    pub invasion_goblins: bool,
    /// The remaining invasion enemies (`Main.invasionSize`).
    pub invasion_size: i32,
    /// `World.downedGoblins` — the Goblin Tinkerer's gate.
    pub downed_goblins: bool,
    /// `NPC.downedFrost` (`NPC.cs:6339`): the defeated Frost Legion.
    pub downed_frost: bool,
    /// `NPC.downedPirates` (`NPC.cs:6343`): the defeated Pirate Invasion.
    pub downed_pirates: bool,
    /// `NPC.downedMartians` (`NPC.cs:6347`): the defeated Martian Madness.
    pub downed_martians: bool,
    /// `NPC.savedGoblin` — the rescue flag (`AI_007_TownEntities_
    /// UpdateSavedStates` case 107, `NPC.cs:52944-52946`).
    pub saved_goblin: bool,
    /// The Brain of Cthulhu's anchor (`NPC.crimsonBoss`'s centre) — the
    /// Creepers' orbit reads it (the WoF's write-through shape).
    pub brain_present: bool,
    pub brain_x: f32,
    pub brain_y: f32,
    /// `NPC.downedGolemBoss` (`:6365`) — the Golem's defeat (the event
    /// flag 6, `NPC.cs:79346`'s case 245).
    pub downed_golem: bool,
    /// `NPC.downedFishron` (`NPC.cs:6369`) — Duke Fishron's defeat (the
    /// event flag 7, `NPC.cs:79349`'s case 370). S1-D-3 W-9 fishron
    /// wiring.
    pub downed_fishron: bool,
    /// `NPC.downedEmpressOfLight` (`NPC.cs:6393`; `WorldFile.cs:1412`'s
    /// flags byte) — the Empress's defeat (the event flag 23,
    /// `NPC.cs:79351-79353`'s case 636). W4-d125 empress wiring; the
    /// .wld flags block owns it.
    pub downed_empress_of_light: bool,
    /// `NPC.empressRageMode` (`NPC.cs:6599`'s static) — the sticky remix
    /// enrage latch (`ShouldEmpressBeEnraged`, `:45929-45947`); cleared
    /// when no 636 lives (`Main.cs:17922-17924`). Runtime-only, not
    /// saved (the C# static is session state).
    pub empress_rage_mode: bool,
    /// `NPC.downedDeerclops` — the frozen boss's defeat (the event flag
    /// 25, `NPC.cs:79355`).
    pub downed_deerclops: bool,
    /// W4-f39: the five seasonal moon-boss downed flags (`NPC.cs:6371-6379`,
    /// the `DoDeathEvents` cases `:79210-79238` — `SetEventFlagCleared` under
    /// the running event's own flag). `downedHalloweenKing` (Pumpking 327,
    /// game event 5), `downedHalloweenTree` (Mourning Wood 325, event 4),
    /// `downedChristmasTree` (Everscream 344, event 21),
    /// `downedChristmasIceQueen` (Ice Queen 345, event 20),
    /// `downedChristmasSantank` (Santa-NK1 346, event 22). The C# saves them
    /// (`WorldFile.cs:1364-1368`); the emote wheel's boss rows
    /// (`UIEmotesMenu.cs:250-268`) and the help-text hints
    /// (`Main.cs:39752-39757`) read them. NOTE: they do NOT gate the season
    /// flags — `checkXMas`/`checkHalloween` read only the date + force flags.
    /// W4-c39 receipt: the lantern-night event edges read the same flags
    /// (ids 4/5/20/21/22 - research/114 s9's census; the default rows ARM).
    pub downed_halloween_king: bool,
    pub downed_halloween_tree: bool,
    pub downed_christmas_tree: bool,
    pub downed_christmas_ice_queen: bool,
    pub downed_christmas_santank: bool,
    /// W4-f39: `Main.xMas` / `Main.halloween` (`Main.cs:690`/`:692`) — the
    /// resolved season flags, re-derived at every dawn by `checkXMas` /
    /// `checkHalloween` (`Main.cs:67231-67232`) and at world load
    /// (`WorldFile.cs:651-652`). Runtime-only: the C# does not save them
    /// (they re-derive from the date + the saved force flags).
    pub xmas: bool,
    pub halloween: bool,
    /// W4-f39: `Main.forceXMasForToday` / `Main.forceHalloweenForToday`
    /// (`Main.cs:694`/`:696`) — the moon-event temporary season (wave >= 15),
    /// re-derived at dawn by `CheckForMoonEventsStartingTemporarySeasons`
    /// (`Main.cs:67230`, inside its `netMode != 1` guard `:11206`).
    /// The C# saves them (`WorldFile.cs:1403-1404` write / `:2360-2361` read)
    /// and the port persists them in the TRWLD world-flags block (`save.rs`).
    pub force_xmas_for_today: bool,
    pub force_halloween_for_today: bool,
    // --- W4-f45: the downed-flag census (`.wld` `SaveWorldFlags`) -----------
    /// `NPC.downedClown` (`NPC.cs:6361`): the first Clown kill
    /// (`DoDeathEvents` case 109, `:79376-79384`). The Clown kind is
    /// unported, so the latch has no live setter yet — the file round-trips.
    pub downed_clown: bool,
    /// The Skeletron Prime head's centre + the present flag (the limbs'
    /// tether reads — the WoF write-through shape).
    pub prime_present: bool,
    pub prime_x: f32,
    pub prime_y: f32,
    /// The head's `position.X` — the faithful limb arms' INTEGER
    /// half-width centres read it (`NPC.cs:28249` etc.); the legacy
    /// `prime_x` stays the FLOAT centre for the v1 saw arm.
    pub prime_head_x: f32,
    /// The head's `width` — an INT in the C# (`width / 2` is INTEGER
    /// division, `NPC.cs:28249`/`:28528`).
    pub prime_head_width: i32,
    /// The head's `velocity` — the vice's rise/fly X/Y blends read it
    /// (`NPC.cs:28446`/`:28489`).
    pub prime_head_vx: f32,
    pub prime_head_vy: f32,
    /// The head's `ai[1]` phase: 0 hover, 1 charge, 2 rage, 3 despawn
    /// (`NPC.cs:28326`/`:28537`/`:28772`'s limb gates).
    pub prime_head_ai1: f32,
    /// The Skeletron head's centre (`NPC.cs:21930`'s spawn point + the
    /// hands' tether reads) — the skeletron_x/y pair.
    pub skeletron_x: f32,
    pub skeletron_y: f32,
    /// `FindFirstNPC(35)`'s `ai[3]` mirror (S1-E-14b): the Dark Caster's
    /// `aiStyle 8` arm reads the first active Skeletron head's red-hat
    /// latch (`NPC.cs:20820-20827`); false with no live head. B-1 audit
    /// fix: this is the RAW `ai[3] == 1` latch ONLY — the hands count no
    /// longer rides `ai[3]` (it lives in `skeletron_hands_alive`), so the
    /// last-hand phase can never spuriously activate red-hat mode.
    pub skeletron_red_hat: bool,
    /// B-1 (S3): the head's live-hands count — the C#'s LOCAL `num168`
    /// (`NPC.cs:21963-21972`, the expert scan of active type+1). A World
    /// mirror, NOT `head.ai[3]`: the C# head's `ai[3]` is the red-hat
    /// latch (`RedHatSkeletronAdjustmentsEnabled`, `NPC.cs:66673`).
    pub skeletron_hands_alive: f32,
    /// B-1 (H1): `Main.npc[hand.ai[1]].active && aiStyle == 11` — the
    /// head-present check the hand's death cascade reads
    /// (`NPC.cs:22303-22312`; the prime limb's `prime_present` pattern).
    pub skeletron_head_present: bool,
    /// B-1 (H2): the head's `ai[1]` state mirror — the hand's dock-return
    /// gate (`NPC.cs:22324-22328`: 3 → EncourageDespawn(10), != 0 → the
    /// spin-dock steering, 0 → the 300-tick attack timer).
    pub skeletron_head_state: f32,
    /// B-1 (H11): the head's RAW `ai[3]` slot — the hand's
    /// `localAI[3] = head.ai[3]` copy (`NPC.cs:22315`) mirrors the value,
    /// not a bool-ised predicate.
    pub skeletron_head_ai3: f32,
    /// `NPC.golemBoss`'s anchor (the body's centre, `NPC.cs:19507`) — the
    /// head/fists/free-head tethers read it (the WoF write-through
    /// shape).
    pub golem_present: bool,
    /// `WorldGen.spawnMeteor` (`WorldGen.cs:4208`): the pending meteorite
    /// landing — the night bookend's `Next(50)` after the boss-2 downing
    /// (`Main.cs:65230`) and the orb-boss deaths (`NPC.cs:79450`) raise it;
    /// the 16200-tick resolution lands the ore (`HandleMeteorFall`).
    pub spawn_meteor: bool,
    /// `WorldGen.meteorShowerCount` (`WorldFile.cs:1422` write / `:2490` read,
    /// v291+, via `_tempMeteorShowerCount`): the falling-star shower's remaining
    /// spawns. `StartMeteorShower` (`WorldGen.cs:6239-6244`) rolls
    /// `Next(650,751)*4`; `SpawnFallingObjects` (`:72526-72570`) decrements it
    /// per star (the dial fast-forward zeroes it) and spawns projectile 1078
    /// (`world_sim/growth.rs` `spawn_falling_objects`, audit c25120-c25122).
    pub meteor_shower_count: i32,
    /// `Main.coinRain` (`WorldFile.cs:1423` write / `:2491` read, v291+, via
    /// `_tempCoinRain`): the coin-rain event's remaining value. `StartRain`
    /// (`Main.cs:64672-64673`) rolls `Next(75,151)*100*100 * maxTilesX/4200f`
    /// on a luck hit; `StopRain` (`:64651`) zeroes it; `SpawnFallingObjects`
    /// (`WorldGen.cs:72571-72620`) drains it per coin (items 71/72/73). The
    /// coin spawner is ported in `world_sim/growth.rs`
    /// (`spawn_falling_objects`, audit c25120-c25122).
    pub coin_rain: i32,
    /// `WorldGen._isRainingBoulders` (`WorldGen.cs:4327`, clearWorld `:6884`):
    /// the storm boulder rain latch (`drunkWorld && getGoodWorld &&
    /// !remixWorld && IsItStorming`, `:72454`). Runtime-only; cleared with
    /// the event schedulers. Readers: `SpawnFallingObjects` (`:72465`/`:72469`).
    pub is_raining_boulders: bool,
    /// `Star.starfallBoost` (`Star.cs:35`): the night's natural-starfall
    /// rate multiplier. `Star.NightSetup` (`Star.cs:41-60`, called from
    /// `UpdateTime_StartNight` `Main.cs:65223`) re-rolls it every dusk:
    /// 1-in-10 (1-in-5 tenth) → `Next(300,501) * 0.01` (3.0-5.0), else
    /// 1-in-3 (1-in-2 tenth) → `Next(100,151) * 0.01` (1.0-1.5), else 1.
    /// The static ctor pins 1 (`Star.cs:322`). Readers: the starfall
    /// gate (`WorldGen.cs:71834`, `world_sim/growth.rs`) and the
    /// boosted-night critter spawn (`NPC.cs:2406`, `> 3f` — unported
    /// kind 484). Runtime-only, not saved (a C# static, no .wld byte).
    /// W4-d15 final phase.
    pub starfall_boost: f32,
    /// The body's `life / lifeMax` (`Main.npc[NPC.golemBoss].life` reads
    /// of the fists' chase/dash tiers, `:19274`/`:19370`, and the free
    /// head's power tiers, `:31524-31548`) — the WoF write-through shape.
    pub golem_hp_ratio: f32,
    pub golem_x: f32,
    pub golem_y: f32,
    /// `NPC.unlockedSlimeRainbowSpawn` (`WorldItem.GetShimmered`'s 4986 arm,
    /// `WorldItem.cs:1720-1735`) — a `Main`-global in the C#; a world field is
    /// the port's standing-in (ANALYSIS "Shimmer transforms").
    pub unlocked_slime_rainbow_spawn: bool,
    /// `NPC.unlockedSlimeRedSpawn` (`Player.cs:52429-52432` — the fished-out
    /// 682 raises it; `Projectile.cs:20819`'s enemy roll gates on it) — the
    /// same Main-global standing-in (S1-P-i35).
    pub unlocked_slime_red_spawn: bool,
    /// `NPC.unlockedSlimeCopperSpawn` (`WorldItem.GetPickedUpByMonsters_Special`
    /// `WorldItem.cs:1091` — a dropped Copper Shortsword 89 / Chain Knife 3507
    /// touching a convertible NPC raises it; `NPC.TransformCopperSlime`
    /// `NPC.cs:19166-19180` gates on it) — the same Main-global standing-in
    /// (W4-g15 lane 5). The transform target (684 TownSlimeCopper) has no
    /// NpcKind row yet (the town-slime family is unported), so the flag is
    /// the port's observable half; the NPC-side transform is the roster gap.
    pub unlocked_slime_copper_spawn: bool,
    /// `NPC.unlockedSlimeOldSpawn` (`NPC.TransformElderSlime`,
    /// `NPC.cs:19142-19147` — the 685 → 679 transform raises it once, then
    /// re-pushes `7 WorldData`) — the same standing-in (W4-g51 id-140).
    pub unlocked_slime_old_spawn: bool,
    /// `CreditsRollEvent._creditsRollRemainingTime`
    /// (`CreditsRollEvent.cs:10`) — the end-game credits roll's remaining
    /// frames, clamped 0..28800 (`:8`'s MAX_TIME). A private static in the
    /// C#; a world field is the port's standing-in (W4-g51 id-140). The
    /// `140` kind-0 client arm writes it (`SetRemainingTimeDirect`,
    /// `:45-48`); `UpdateTime` decrements (`:35-38`, `Main.cs:64968`).
    pub credits_roll_remaining_time: i32,
    /// `NPC.unlockedSlimeGreenSpawn` (`WorldGen.cs:5606` — the Town Slime Green
    /// 678's arrival; the doom party clears it, `Main.cs:17940`). The town-slime
    /// kinds are unported, so the latch round-trips (W4-f45).
    pub unlocked_slime_green_spawn: bool,
    /// `NPC.unlockedSlimePurpleSpawn` (`NPC.cs:81774` — the bound 686's death
    /// transforms it to the Town Slime Purple 680). Unported; round-trips.
    pub unlocked_slime_purple_spawn: bool,
    /// `NPC.unlockedSlimeYellowSpawn` (`Projectile.cs:14750` — the shimmer
    /// projectile transforms the bound 687 to the Town Slime Yellow 683).
    /// Unported; the latch round-trips (W4-f45).
    pub unlocked_slime_yellow_spawn: bool,
    /// `NPC.combatBookWasUsed` (`WorldFile.cs`'s combatBookWasUsed flag;
    /// `FishingConditions.DidNotUseCombatBook` reads it, `Projectile.cs`'s
    /// `PrepareFishingContext` context) — the world-field standing-in
    /// (S1-P-i35). The 4382 use writes it (`powerups::use_combat_book`,
    /// W4-a6, `Player.cs:45324-45331`).
    pub combat_book_was_used: bool,
    /// `NPC.combatBookVolumeTwoWasUsed` (`WorldFile.cs:1424`, v259; the
    /// town stat ladder's second +250/+8 row, `NPC.cs:53025-53031`) — the
    /// same world-field standing-in. The 5336 use writes it
    /// (`powerups::use_combat_book`, W4-a6, `Player.cs:45337-45344`).
    pub combat_book_volume_two_was_used: bool,
    /// `NPC.peddlersSatchelWasUsed` (`WorldFile.cs:1425`, v260; the travel
    /// shop's extra stock slot, `Chest.SetupTravelShop`, `Chest.cs:1303-
    /// 1306`) — the same world-field standing-in. The 5343 use writes it
    /// (`powerups::use_peddlers_satchel`, W4-a6, `Player.cs:45368-45383`).
    pub peddlers_satchel_was_used: bool,
    /// `NPC.boughtCat` / `boughtDog` / `boughtBunny` (`WorldFile.cs:1409-
    /// 1411`, v217; the town-pet arrival gates, `Main.cs:65900-65911`) —
    /// the same world-field standing-in. The pet licenses 4829/4830/4910
    /// write them (`powerups::use_pet_license`, W4-a6,
    /// `Player.cs:45352-45365`). W4-f43b: the arrival consumer is LIVE —
    /// the g10 TownCat/TownDog/TownBunny kinds spawn through
    /// `town_arrival`'s tail arms (`Main.cs:65900-65911`).
    pub bought_cat: bool,
    pub bought_dog: bool,
    /// `NPC.boughtBunny` (`WorldFile.cs:1411` / `:2386`) — the 4910 Bunny
    /// License's town-pet unlock (`Player.cs:45362-45365`; item 4910 -> the
    /// Bunny 656; the doom party clears it, `Main.cs:17941`). W4-g87 + the
    /// f43 lane's consumer; round-trips (W4-f45).
    pub bought_bunny: bool,
    /// `NPC.unlockedSlimeBlueSpawn` (`WorldFile.cs:1415`, v250; the blue
    /// town slime's arrival gate, `Main.cs:65912-65915`) — the same
    /// Main-global standing-in as the rainbow/red pair above. W4-f43b:
    /// the eight-flag widening the town-slime arrival arms read
    /// (`town_arrival_pets::tail_can_spawn`, `Main.cs:65912-65943`).
    pub unlocked_slime_blue_spawn: bool,
    /// The body's `velocity.X` — the fists' tether anchor folds it in
    /// (`AI_047`'s `vector = Main.npc[golemBoss].Center + nPC.velocity +
    /// (0, -9 * scale)`, `NPC.cs:19258-19259`) — the WoF write-through
    /// shape. The head's tether (`aiStyle 46`, `:31148-31160`) does NOT
    /// carry the term.
    pub golem_vx: f32,
    /// The body's `velocity.Y` — the SAME anchor's Y term (S1-D-3: the
    /// v1 folded only X; `nPC.velocity` is the full vector,
    /// `NPC.cs:19258`).
    pub golem_vy: f32,
    /// The body's `life` / `lifeMax` — the free head's cadence ladders
    /// mix DOUBLE (`lifeMax * 0.8`, `:31420`) and INTEGER (`lifeMax / 2`,
    /// `:31477`) comparisons, so the ratio alone cannot carry them
    /// (S1-D-3). The sim's anchor pass writes both.
    pub golem_hp: i32,
    pub golem_max_hp: i32,
    /// The body's part scan (`AI_045`'s `flag`/`flag2`/`flag3`,
    /// `NPC.cs:19544-19566`): the attached head 246 / left fist 247 /
    /// right fist 248 alive — the charge ladder's +2-per-dead-part
    /// inputs (`:19646-19657`) and the shield's `dontTakeDamage = flag`
    /// (`:19567`). The sim's anchor pass scans the pool (S1-D-3).
    pub golem_head_alive: bool,
    pub golem_fist_left_alive: bool,
    pub golem_fist_right_alive: bool,
    /// `Main.slimeRain` — the Slime Rain event.
    pub slime_rain: bool,
    /// `Main.slimeRainTime` — the remaining event ticks (32400-54000 at
    /// the start, the dayRate-scaled decay).
    pub slime_rain_time: f64,
    /// `Main.slimeRainKillCount` — the kill counter (the negative half
    /// after the King spawns = the vanilla's hysteresis).
    pub slime_rain_kills: i32,
    /// `Main.slimeWarningTime` (`Main.cs:1150`) — the announcement
    /// countdown armed by `StartSlimeRain`/`StopSlimeRain`
    /// (`:66578`/`:66623`) and run down by `UpdateSlimeRainWarning`
    /// (`:65504-65522`); `slimeWarningDelay` is 420 (`:66802`).
    pub slime_warning_time: i32,
    /// `Main.pumpkinMoon` (`AmbienceServer.cs:50`). Runtime-only, not saved.
    pub pumpkin_moon: bool,
    /// `Main.snowMoon` (`AmbienceServer.cs:52`). Runtime-only, not saved.
    pub snow_moon: bool,
    /// `WorldGen.spawnEye` (`Main.cs:65069`/`:65281`): the Eye of Cthulhu
    /// was armed by a night-start roll and spawns at `Main.time > 4860`
    /// (cleared at day start, `Main.cs:65146`). Runtime-only, not saved.
    pub spawn_eye: bool,
    /// `WorldGen.spawnHardBoss` (`Main.cs:65081`): 0 none, 1 Destroyer,
    /// 2 Twins, 3 Skeletron Prime — the night-start mech roll's pending
    /// boss, spawned at `Main.time > 4860` and cleared at day start
    /// (`Main.cs:65145`). Runtime-only, not saved.
    pub spawn_hard_boss: i32,
    /// `NPC.waveNumber` (`NPC.cs:6067`, no initializer — 0 until an event
    /// starts, 1 at the start, 20 terminal): the running moon event's
    /// current wave. Runtime-only, not saved.
    pub wave_number: i32,
    /// `NPC.waveKills` (`NPC.cs:6065`): the current wave's points — the
    /// progress walk adds the per-kind table value × the scalar and zeroes
    /// it when the wave advances. Runtime-only, not saved.
    pub wave_kills: f32,
    /// `NPC.totalInvasionPoints` (`NPC.cs:6063`): the run's total points.
    /// Write-only in the port — its C# readers are the out-of-scope
    /// broadcast (`Main.cs:10949`) and the MP sync; kept for state parity.
    /// Runtime-only, not saved.
    pub total_invasion_points: f32,
    /// `Main.hardMode` (`AmbienceServer.cs:61`). Runtime-only, not saved.
    pub hard_mode: bool,
    /// `Main.afterPartyOfDoom` (`WorldFile.cs:1322` write / `:2135` read,
    /// v257+): the getfixedboi anniversary world's doom party — the C# arms it
    /// at generation (`WorldGen.cs:11128-11137`: tenth anniversary + get-good,
    /// not skyblock) and `UpdateWorld_NPCs` (`Main.cs:17926-17943`) kills every
    /// town NPC (minus the five exclusions) once the party ends, clearing the
    /// mech/party-girl/princess/rainbow/green unlocks + the bunny license.
    pub after_party_of_doom: bool,
    /// `WorldGen.altarCount` (`WorldGen.cs:4202`): the smashed altars drive
    /// the hardmode ore tiers.
    pub altars_smashed: i32,
    /// `WorldGen.shadowOrbSmashed` (`WorldGen.cs:4158`): the broken crimson/
    /// corruption orb arms the morning invasion rolls.
    pub shadow_orb_smashed: bool,
    /// `WorldGen.shadowOrbCount` (`WorldGen.cs:54293`): the shared
    /// orb/heart/mana-crystal smash counter — the third break in a world
    /// (a crimson heart = the Brain, a shadow orb = the Eater of Worlds)
    /// summons the boss (`:54294-54321`).
    pub shadow_orb_count: i32,
    /// W4-c36 — `WorldGen.CheckOrb`'s achievement tail (`WorldGen.cs:54331`):
    /// every completed orb/heart smash fires progression 7 (SMASHING_POPPET).
    /// The core kill plan sets the flag; the app's break seam drains it into
    /// the manager (the core carries no achievement system).
    /// W4-g85 final — `WorldGen.CheckOrb`'s summon-half selector
    /// (`WorldGen.cs:54296-54318`'s `flag` = `type == 31 && frameX >= 36`):
    /// the LAST completed case-31 smash's crimson bit (kept for the kill-plan
    /// witnesses; the summon itself reads the per-smash queue below).
    pub orb_smash_crimson: bool,
    /// Audit 4 c25857/c25858/c25859/c25860 — `WorldGen.CheckOrb`'s case-31
    /// summon queue (`WorldGen.cs:54846-54884`): each completed 31 smash
    /// pushes its own `(crimson flag, decoded orb anchor x, y)` in smash
    /// order; the app's NPC pass drains the queue once per tick and runs the
    /// C# threshold, living-boss gate, nearest-player `SpawnOnPlayer` and
    /// chat once per smash (the C# runs it synchronously inside CheckOrb).
    /// Runtime-only bookkeeping — no C# field, no save byte.
    pub orb_smash_queue: Vec<(bool, i32, i32)>,
    /// W4-g85 wiring round 2 — `WorldGen.CheckOrb`'s achievement tail
    /// (`WorldGen.cs:54331`, `AchievementsHelper.NotifyProgressionEvent(7)`
    /// = SMASHING_POPPET): the call sits INSIDE case 31 (after the
    /// `:54322-54330` chat arm, before the `:54332` break), so ONLY a 31
    /// smash queues it — the 12/639/696 cases break at `:54230`/`:54233`/
    /// `:54236` without reaching it. The core kill plan sets the flag; the
    /// app's `break_tile` seam drains it into `notify_progression_net(7)`
    /// (the core carries no achievement system). Co-lane keep-one: W4-c36
    /// batch 5 (`6c8eb75dd`) carries the same field + drain but sets it
    /// UNCONDITIONALLY (its base predates the four-case fix); at merge
    /// keep ONE field/drain and THIS case-31 gate.
    pub orb_smash_notify_pending: bool,
    /// `WorldGen.Check3x2`'s case-26 arm (`WorldGen.cs:49940-49945`): a real
    /// 3x2 altar (kind 26) reframed broken queues `SmashAltar`'s trigger cell
    /// here; the app's break seam drains it (ore seeding, chat, Wraiths,
    /// BEGONE_EVIL). Port-only bookkeeping — no C# field, no save byte.
    pub altar_smash_pending: Vec<(i32, i32)>,
    /// `DD2Event.Ongoing` (the Old One's Army) — the crystal summon
    /// raises it, the win/loss clears it.
    pub dd2_event_ongoing: bool,
    /// `NPC.waveNumber` (`NPC.cs:6067`) — the Old One's Army's wave (1-3
    /// tiers). Port-only split from [`Self::wave_number`]: the C# shares the
    /// one static with the moon events; the port keeps separate pairs so a
    /// DD2Event and a moon event never clobber each other.
    pub dd2_wave: i32,
    /// `NPC.waveKills` (`NPC.cs:6065`) — the current wave's kill count (the
    /// DD2 twin of [`Self::wave_kills`]).
    pub dd2_wave_kills: f32,
    /// `DD2Event.OngoingDifficulty` (`DD2Event.cs:254-267`, `:350-361`): the
    /// tier latched ONCE at `StartInvasion` (`FindProperDifficulty` + the
    /// optional `difficultyOverride`) and read by every later status, budget
    /// and roster path (`GetInvasionStatus` `:523`, `GetEnemiesForWave`
    /// `:539`, `GetMonsterPointsWorth` `:549`). `0` before the first invasion
    /// is the C# static default; `GetInvasionStatus`'s `default:` arm is
    /// Difficulty_1. Runtime-only: `DD2Event.Save` persists only the three
    /// downed flags (`:151-156`).
    pub dd2_difficulty: i32,
    /// `DD2Event._timeLeftUntilSpawningBegins` (`DD2Event.cs:102-113`) — the
    /// event's spawn hold. `TimeLeftBetweenWaves` is a property over this
    /// SAME storage, not a second counter: `SetEnemySpawningOnHold` writes it
    /// and sends 116 with that value (`DD2Event.cs:946-952`), the client's 116
    /// arm assigns it, and the overhead timer / skip gate read it
    /// (`:1781`/`:1797`). The decay and the wave-break latch write this field.
    /// W4-g50, a01-s64-2.
    pub dd2_spawn_hold: i32,
    /// `NPC.ShieldStrengthTower*` (`NPC.cs:6399-6405`): the four Lunar
    /// towers' shield strengths — raised at the spawn (`WorldGen.cs:86688`),
    /// spent by damage, zeroed at the reset (`NPC.cs:95247`).
    pub tower_shield_solar: i32,
    pub tower_shield_vortex: i32,
    pub tower_shield_nebula: i32,
    pub tower_shield_stardust: i32,
    /// `NPC.LunarShieldPowerNormal` (`NPC.cs:6407`) — the shields' max
    /// (100; `ShieldStrengthTowerMax` halves it post-Moon-Lord).
    pub lunar_shield_power_normal: i32,
    /// `NPC.downedMoonlord` — the final boss beaten (halves the shield max).
    pub downed_moon_lord: bool,
    /// `NPC.downedAncientCultist` (`NPC.cs:79393`): the cultist beaten.
    pub downed_ancient_cultist: bool,

    /// `NPC.LunarApocalypseIsUp` (`NPC.cs:6419`) — the towers' apocalypse
    /// phase (`WorldGen.cs:86687`'s write, `:86752`'s clear).
    pub lunar_apocalypse_is_up: bool,
    /// `NPC.MoonLordCountdown` / `NPC.MaxMoonLordCountdown`
    /// (`NPC.cs:6031-6033`) — the countdown to the Moon Lord's spawn
    /// (`StartImpendingDoom`'s writes, `Main.cs:64987`'s tick).
    pub moon_lord_countdown: i32,
    pub max_moon_lord_countdown: i32,
    /// `NPC.TowerActive*` (`NPC.cs:6411-6417`): the four towers alive.
    pub tower_active_solar: bool,
    pub tower_active_vortex: bool,
    pub tower_active_nebula: bool,
    pub tower_active_stardust: bool,
    /// `NPC.downedTower*` — the towers defeated.
    pub downed_tower_solar: bool,
    pub downed_tower_vortex: bool,
    pub downed_tower_nebula: bool,
    pub downed_tower_stardust: bool,
    /// `DD2Event.LostThisRun` — the crystal's death (`NPC.cs`'s case-548
    /// death-flag) sets it (`:79346`'s event-flag family); the weapon
    /// rosters clear with the event's stop.
    pub dd2_lost: bool,
    /// `DD2Event.LaneSpawnRate` (`:1813`) — the lane gate's spawn interval
    /// in frames (the wave roster's rate).
    pub dd2_lane_rate: i32,
    /// `NPC.AnyNPCs(548)` (`NPC.cs:41014`): whether the etherian crystal
    /// still stands — the lane gates' aiStyle-106 arm parks their fade while
    /// it does.
    pub dd2_crystal_alive: bool,
    /// `DD2Event._downedDarkMageT1` / `_downedOgreT2` (`:61-63`): the wave
    /// bosses' death latches — the tier tables' kill-worth rows set them and
    /// the wave-5/-7 kill caps read them (`:993`, `:1181`). The invasion's
    /// start clears them (`:268-269`); the C# never saves them (`Save`
    /// writes only the three tier flags, `:151-156`), so neither do we.
    pub dd2_latches: crate::dd2::DownedLatches,
    /// `DD2Event.WonThisRun` (`DD2Event.cs:57`) — `StartVictoryScene`
    /// (`:483`) latches it; `StartInvasion` clears it (`:272`). The win
    /// sentinel's `CheckProgress` refusal (`:364`) and the scene-end
    /// `StopInvasion(win: true)` read it.
    pub dd2_won: bool,
    /// `DD2Event.DownedInvasionT1/2/3` (`DD2Event.cs:49-53`) — the tier
    /// victory latches (`WinInvasionInternal`, `:316-327`), persisted by
    /// `DD2Event.Save` (`:151-156`). Distinct from `dd2_latches` (the
    /// per-run wave-boss deaths, never saved).
    pub dd2_downed_t1: bool,
    pub dd2_downed_t2: bool,
    pub dd2_downed_t3: bool,
    /// `DD2Event._crystalsDropping_lastWave/_toDrop/_alreadyDropped`
    /// (`DD2Event.cs:79-83`) — the per-kill energy-crystal budget
    /// (`ShouldDropCrystals`, `:815-912`); `StartInvasion` zeroes it
    /// (`:257-259`).
    pub dd2_crystal_drops: crate::dd2_victory::CrystalDropState,
    /// `DD2Event._spawnedBetsyT3` (`DD2Event.cs:65`) — the tier-3 wave-7
    /// Betsy summon latch (`SummonBetsy`, `:916`); `StartInvasion` clears
    /// it (`:270`).
    pub dd2_betsy_spawned: bool,
    /// `DD2Event._deadGoblinSpots` (`DD2Event.cs:78`): the dead goblins'
    /// `Bottom` points (`AnnounceGoblinDeath`, `:695-698`) that the Dark
    /// Mage's `CanRaiseGoblinsHere` / `RaiseGoblins` (`:700-752`) consume.
    /// Cleared at `StartInvasion` (`:268`), `StopInvasion` (`:303`) and on
    /// the tier-1 wave-4 status lookup (`:992`). Runtime-only.
    pub dd2_dead_goblin_spots: Vec<(f32, f32)>,
    /// `Main.invasionType` (`Main.cs:2015`): 1 = the Goblin Army, 2 = Frost
    /// Legion, 3 = Pirates, 4 = Martians ([`Self::invasion_goblins`] is the
    /// derived `== 1` mirror).
    pub invasion_type: i32,
    /// `Main.invasionSizeStart` (`Main.cs:64457`): the initial invasion
    /// points (`invasion_size` rides the Goblin Army block's field).
    pub invasion_size_start: i32,
    /// `Main.invasionX` (`Main.cs:64475`'s assign): the marching column
    /// (the tile X the army stands at).
    pub invasion_x: f64,
    /// `Main.invasionWarn` (`Main.cs:64422`'s 3600): the ticks between the
    /// approaching broadcasts.
    pub invasion_warn: i32,
    /// `Main.invasionDelay` (`UpdateTime_StartDay`'s decrement): the armed
    /// days before the invasion may start.
    pub invasion_delay: i32,
    /// The morning roll's `StartInvasion` request — the app resolves it
    /// wholesale (the players' life-max gate + the size/position assign).
    pub invasion_arm_pending: bool,
    /// The pending invasion's type (`Main.StartInvasion(type)`): 1 for the
    /// goblin dawn roll, 3 for the pirate roll (`Main.cs:65462-65465`).
    pub invasion_arm_pending_type: i32,
    /// `Main.wofDrawAreaTop`/`Bottom` (`Main.cs:757`/`:759`): the WoF's
    /// underworld draw band — INTs in the C#, written by the wall's
    /// aiStyle-27 arm (`npc_ai_style27::style27_step`, the ease + clamps +
    /// 160-px rule) and read by the eye/Hungry arms. Runtime-only.
    /// S1-D-3 W-1: converted f32 → i32 (the C# statics are `int`; the
    /// band midpoint `/2` is INTEGER division, `NPC.cs:25843`/`:26069`).
    pub wof_draw_top: i32,
    pub wof_draw_bottom: i32,
    /// `Main.wofNPCIndex` (`Main.cs:755`): the wall's slot, written every
    /// wall tick (`NPC.cs:25724`); -1 when no wall lives. `wof_present`
    /// is the port's living-wall mirror of `index >= 0`.
    pub wof_npc_index: i32,
    /// A WoF is alive (the Hungry deactivates without one) + its hp ratio
    /// and x (the Hungry's anchor reads).
    pub wof_present: bool,
    pub wof_hp_ratio: f32,
    pub wof_x: f32,
    /// The wall's raw life ints + box/velocity mirror (S1-D-3 W-1): the
    /// eye/Hungry ladders compare `(double)life < (double)lifeMax * k`
    /// (`NPC.cs:26061`/`:26225`/`:26238`), the Hungry anchor adds the
    /// wall's INTEGER half-width (`:26280`), the expert catch-up reads
    /// `velocity.X`/`Center.X` (`:26359`/`:26363`). Written per-NPC inside
    /// the update loop so later slots read the wall's fresh state, like
    /// the C#'s live `Main.npc[Main.wofNPCIndex]` reads.
    pub wof_life: i32,
    pub wof_life_max: i32,
    pub wof_width: i32,
    pub wof_vx: f32,
    pub wof_center_x: f32,
    /// The wall's `direction` — the eye's mirror copies it verbatim
    /// (`NPC.cs:26067-26068`: `direction = mainNpc.direction;
    /// spriteDirection = direction`). The `num391`-driven flip the port
    /// used to cite at `:26393` is aiStyle 29's HUNGRY, not the eye.
    pub wof_dir: i32,
    /// `NPC.savedAngler` (`NPC.cs:6307`): the Sleeping Angler has been
    /// talked into the Angler — the 376 spawn arms stop looking.
    pub saved_angler: bool,
    /// `NPC.savedWizard` (`NPC.cs:6303`): the bound Wizard's rescue flag
    /// (`:52948`/`:52951`).
    pub saved_wizard: bool,
    /// `NPC.savedStylist` (`NPC.cs:6309`).
    pub saved_stylist: bool,
    /// `NPC.savedTaxCollector` (`NPC.cs:6299`).
    pub saved_tax_collector: bool,
    /// `NPC.savedGolfer` (`NPC.cs:6313`): the sleeping Golfer has been
    /// talked into the Golfer — the 589 spawn arm stops looking.
    pub saved_golfer: bool,
    /// `NPC.unlockedPrincessSpawn` (`Main.cs:65948`): the debug override
    /// that opens the Princess's arrival without the full roster.
    pub unlocked_princess: bool,
    /// `NPC.unlockedPartyGirlSpawn` (`Main.cs:65792`): the debug
    /// override that opens the Party Girl's arrival without the roster.
    pub unlocked_party_girl: bool,
    /// `Player.taxMoney`/`taxTimer` (`Player.cs:814`/`:816`): the Tax
    /// Collector's purse + its `Player.taxRate` (`Player.cs:818`, 3600) clock.
    pub tax_money: i32,
    pub tax_timer: i32,
    /// The housed town-NPC count `Player.CollectTaxes` scans into `num3`
    /// (`Player.cs:24318-24325`): the sim computes it each pass. This is NOT
    /// `NPC.taxCollector` (that bool is [`Self::tax_collector`]).
    pub tax_payers: i32,
    /// `NPC.taxCollector` (`NPC.cs:6097`): a live Tax Collector exists — the
    /// tax gate (`Main.cs:66833-66839` runs `CollectTaxes` while true; reset
    /// at `Main.cs:18188`).
    pub tax_collector: bool,
    /// `NPC.savedMech` (`NPC.cs:6305`): the bound Mechanic's rescue flag.
    pub saved_mech: bool,
    /// `Main.anglerQuest` (`Main.cs:1886`): the INDEX into the 41-entry
    /// quest-fish pool (`Main.cs:1888`'s `anglerQuestItemNetIDs`). The C#
    /// field is a plain `int` (`WorldFile.cs:2192` `reader.ReadInt32()`), so
    /// the port keeps the full i32 — a `u8` narrowing dropped the top 24 bits
    /// (a15-tw03-3).
    pub angler_quest: i32,
    /// `Main.anglerQuestFinished` (`Main.cs:1884`): today's quest is
    /// handed in (`NPCChatText_DoAnglerQuest`, `Main.cs:40251`); the
    /// day reset clears it (`AnglerQuestSwap`, `Main.cs:3761`).
    pub angler_quest_finished: bool,
    /// `Main.anglerWhoFinishedToday` (`Main.cs:1882`) for the single-player
    /// path: the local player handed in today's quest. SP bool partner of
    /// [`Self::angler_who_finished_today`] — the app keeps both in step
    /// (`derive_angler_finished_from_list`), and the save uses this bool to
    /// rebuild the name list when the Vec is empty.
    pub angler_quest_turned_in: bool,
    /// `Main.anglerWhoFinishedToday` (`Main.cs:1882`): the player names that
    /// finished today's quest (the full C# list) — the `75 AnglerQuestFinished`
    /// host arm adds the sender's name (`MessageBuffer.cs:3154-3163`), the
    /// `74` join push checks membership (`NetMessage.cs:1147`). W4-g49.
    pub angler_who_finished_today: Vec<String>,
    /// `UpdateTime_StartDay`'s `Main.AnglerQuestSwap()` request
    /// (`Main.cs:67214`, def `:3967`): the clock arms it (the clock has no RNG), the
    /// world pass resolves it on `Main.rand`'s app stream (the
    /// `invasion_arm_pending` shape).
    pub angler_swap_pending: bool,
    /// `Main.travelShop` (`Main.cs:1880`; the 40 slots of
    /// `Main.TravelShopMaxSlots`, declared at `Main.cs:1878-1880`): the
    /// Travelling Merchant's per-visit stock — `Chest.SetupTravelShop`
    /// (`Chest.cs:1275-1358`) regenerates it for every visit, the shop
    /// index 19 (`Chest.cs:2791-2810`) reads it back. A `0` slot is
    /// an empty one.
    pub travel_shop: [u16; 40],
    /// `NetMessage.SendTravelShop(-1)` (`WorldGen.cs:5173` →
    /// `NetMessage.cs:2645-2651`): raised by `spawn_travel_npc` when the
    /// visit's stock is rolled (the host `72 TravelShop` broadcast, drained in
    /// `net_tick`'s `NetRole::Host` arm). Port-only bookkeeping — no C# field,
    /// no save byte.
    pub travel_shop_sync_pending: bool,

    /// `WorldGen.tGood/tEvil/tBlood` (`WorldGen.cs:4180-4184`): the dryad's
    /// world-status percentages, recomputed by `CountTiles` (`:71916-71947`,
    /// banker's `Math.Round` + the nonzero-total floor of 1) and pushed to
    /// the clients by the join arm (`MessageBuffer.cs:867`) and the recount
    /// (`WorldGen.cs:72286`) as `57 Unknown57`; the client stores the three
    /// bytes (`MessageBuffer.cs:2631-2638`). Written by
    /// [`World::count_tiles`] (`X == 0` publish) — A06-0004.
    pub t_good: u8,
    pub t_evil: u8,
    pub t_blood: u8,
    /// `WorldGen.totalD` / `totalX` (`WorldGen.cs:4090-4092`): the
    /// `UpdateWorld` census clock — every 30 ticks one column is scanned
    /// (`CountTiles(totalX)`, `:72280-72293`), [`World::count_tiles_tick`].
    /// Runtime-only (zeroed with `WorldGen.ClearWorld`, `:6965-6966`).
    pub total_d: i32,
    pub total_x: i32,
    /// `WorldGen.tileCounts` (`WorldGen.cs:4066`, `int[TileID.Count]`): the
    /// per-tile weighted column accumulator of `CountTiles` /
    /// `AddUpAlignmentCounts` (`:71916-72052`), also folded from every loaded
    /// save record (`WorldFile.cs:2719-2738`) and cleared after each fold.
    pub tile_counts: Vec<i32>,
    /// `WorldGen.totalGood2/totalEvil2/totalBlood2/totalSolid2`
    /// (`WorldGen.cs:4056-4074`): the running sweep totals `CountTiles(0)`
    /// turns into `t_good/t_evil/t_blood`. Seeded by the save loader
    /// (`WorldFile.cs:2747`/`:3876`), like the C# statics.
    pub total_good2: i32,
    pub total_evil2: i32,
    pub total_blood2: i32,
    pub total_solid2: i32,
    /// Port-only: `NetMessage.SendData(57)` from the `X == 0` recount
    /// (`WorldGen.cs:71939-71942`) on a host — armed by
    /// [`World::count_tiles_tick`] (`net_mode == 2`), drained by `net_tick`
    /// (`netglue.rs`) to broadcast `S2c::WorldEvilBytes`. No C# field.
    pub world_evil_sync_pending: bool,
    /// A06-0060 — port-only: `NetMessage.SendData(7)` from `Skyblock.Calculate`
    /// (`WorldGen.cs:3185-3188`: `if (lowTiles != flag) NetMessage.SendData(7);`).
    /// Armed by [`World::scan_skyblock_low_tiles`] only when `skyblock_low_tiles`
    /// flips; drained by `net_tick` (`netglue.rs`) to broadcast `S2c::WorldInfo`
    /// on a host (no C# field).
    pub world_info_sync_pending: bool,

    /// `NPC.butterflyChance` (`NPC.cs:6115`): the ambience Butterflies gate reads
    /// `< 6` (`AmbienceServer.cs:65`). Reset to 0 each world load/day
    /// (`NPC.cs:95172`); its update logic is NPC-spawn-owned (`NPC.cs:93378-93397`)
    /// and lands with M4 spawns, so the port keeps the reset value.
    pub butterfly_chance: i32,
    /// `NPC.fireFlyChance` / `NPC.fireFlyMultiple` (`NPC.cs:6115`-range statics):
    /// the per-dusk firefly chances `setFireFlyChance` rolls (`NPC.cs:94641-94681`);
    /// the night firefly arm reads them (`NPC.cs:4520-4545`).
    pub firefly_chance: i32,
    /// `NPC.fireFlyFriendly` (`NPC.cs:6123`): the per-dusk friendly-firefly
    /// chance `setFireFlyChance` rolls (`NPC.cs:94644`/`:94650`/`:94656`).
    pub firefly_friendly: i32,
    pub firefly_multiple: i32,
    /// `NPC.stinkBugChance` (`NPC.cs:6115`-range static): the per-dusk
    /// stink-bug chance `setFireFlyChance` rolls (`NPC.cs:94659-94675`);
    /// the day critter arm reads it (`NPC.cs:4225`).
    pub stink_bug_chance: i32,
    /// `WorldGen.SavedOreTiers` (`WorldGen.cs:3283-3297`): the seven metal
    /// tiers — the four pre-hardmode metals rolled once at the world setup
    /// (`Main.cs:11266-11297`) and the hardmode trio `-1` until an altar is
    /// smashed. The port's `ores.rs` owns the value; it rides the World so
    /// the save can carry it (M6-SAVE-1f — the vanilla writes it in the
    /// world-flags block, `WorldFile.cs:1315-1321` + `:1444-1450`).
    pub ore_tiers: crate::ores::SavedOreTiers,
    /// `GenVars.lavaLine` (`TerrainPass.cs:211-236`, drawn at the terrain
    /// step `pipeline.rs`): the chest-stocking deep band's lava-charm gate
    /// (`WorldGen.cs:36882/:36892`) reads it through the `ChestSiteEvent`.
    /// Runtime-only like the other `GenVars` reads — the vanilla never
    /// saves it; `World::new`'s stock is the no-terrain estimate
    /// `(rockLayer + maxTilesY)/2 + 25` (the C# `Next(-100,20)`/`Next(50,80)`
    /// draws' midpoints, ≈ −40 + 65), overwritten by the terrain step at
    /// generation.
    pub lava_line: i32,
    /// `Main.chest[]` as it exists at the end of generation — the vanilla
    /// stocks every chest's inventory **inline with its placement** inside
    /// `AddBuriedChest` (`WorldGen.cs:35871-37580`), and the records save
    /// with the world. S1-A-4 moved the port's stocking from the load-time
    /// re-roll to these gen-time rolls: a freshly generated world carries
    /// its own loot, a `.wld` load's records come from the file (the C#'s
    /// `LoadChests` — `Main.chest` is the file, nothing rolls), and the
    /// empty list simply means "no chest placed yet". The App's runtime
    /// store materialises from these at `enter_loaded_world`.
    pub chests: Vec<crate::save::ChestRecord>,
    /// The live `Chest.CanDestroyChest` occupancy snapshot (`Chest.cs:609-623`):
    /// the top-left anchors of the chests (21/467) holding at least one real
    /// stack. The app rebuilds it from its runtime `world_chests` store at the
    /// top of every fixed edit tick (`sync_stocked_chests`), so every
    /// destruction source — the pickaxe break, the `KillTile` cascade, a bomb,
    /// liquid, an NPC or wiring — can consult the gate through `check_chest`
    /// without threading the store through `kill_tile`. Runtime-only (never
    /// serialized; the `.wld` `ChestRecord` list above is the persisted form).
    pub stocked_chests: std::collections::HashSet<(i32, i32)>,
    /// The gen-time starter-NPC ledger — the `Guide` pass
    /// (`GenPassNameID.SpawnStarterNPCs`, `WorldGen.cs:19685-19897`) spawns
    /// the world's starter town NPCs with `NPC.NewNPC`; the port's `World`
    /// is tiles + save state, so the spawns land here (W4-d105 lane 5) and
    /// the App materialises them at `enter_loaded_world` — the same seam the
    /// `.trwld` town roster rides. The records carry the VANILLA netID (the
    /// `NewNPC` `Type` argument); the App decodes through `kind_from_net_id`.
    /// This is the SINGLE gen-time starter roster: every save path decodes it
    /// with `starter_npc_records` at its save boundary
    /// (`ui/world_creation.rs`, `app/worldgen_job.rs`) into the file's
    /// `NpcRecord` town roster.
    /// A freshly generated classic world carries exactly one homeless Guide
    /// at the spawn point; an empty list means "no starter spawns" (a loaded
    /// file's roster replaces them outright).
    pub gen_npcs: Vec<crate::worldgen::starter_npcs::StarterNpc>,

    // --- world identity / file metadata (S1-J-2, `IO/WorldFile.cs`) ---------
    /// `Main.ActiveWorldFileData.WorldGeneratorVersion` (`WorldFile.cs:1225`).
    pub generator_version: u64,
    /// `Main.ActiveWorldFileData.UniqueId` (`WorldFile.cs:1226`), 16 bytes.
    pub unique_id: [u8; 16],
    /// `Main.ActiveWorldFileData.WorldId` (`WorldFile.cs:1227`, footer `:1756`).
    pub world_id: i32,
    /// `NPC.cavernMonsterType` (`NPC.cs:6585`, `new int[2, 3]` at `:95268`) —
    /// the world-id-seeded cavern roster the deep-cavern spawn roll reads
    /// (`NPC.cs:5099`'s `[rand.Next(2), rand.Next(3)]`). A `Main`-global in
    /// the C#; a world field is the port's standing-in (the
    /// `unlocked_slime_red_spawn` precedent). Rolled by
    /// [`World::set_world_specific_monsters`] at the world-load tail
    /// (`WorldFile.cs:787`); the `136 SyncCavernMonsterType` client arm
    /// overwrites it verbatim (`MessageBuffer.cs:4210-4216`).
    pub cavern_monster_type: [[i32; 3]; 2],
    /// `Main.ActiveWorldFileData.LastPlayed` as `DateTime.ToBinary` ticks
    /// (`WorldFile.cs:1251` write, `:2048`/`:313` read). The save funnel
    /// stamps `UtcNow` on every save (`SaveWorldFlags:1251`); 0 = unset/min
    /// for a world that never went through a save.
    pub last_played: i64,
    /// `Main.ActiveWorldFileData.CreationTime` as `DateTime.ToBinary` ticks
    /// (`WorldFile.cs:1250` write, `:2044` read; S1-J-3b). 0 = unset/min —
    /// the port stamps no wall clock; a loaded file's value round-trips.
    pub creation_time: i64,

    // --- W4-f45: the event snapshots + flavour (`.wld` flags block) ---------
    /// `WorldFile._tempCultistDelay` = `CultistRitual.delay`
    /// (`WorldFile.cs:1340` write / `:2197` read, `SetTempToOngoing:1047` /
    /// `SetOngoingToTemps:163`). The live owner is `App.world_events`
    /// (`world_events.rs`); the save snapshots it here, the load restores it.
    pub cultist_delay: i32,
    /// `WorldFile._tempPartyManual` = `BirthdayParty.ManualParty` (`:1361`).
    pub party_manual: bool,
    /// `WorldFile._tempPartyGenuine` = `BirthdayParty.GenuineParty` (`:1362`).
    pub party_genuine: bool,
    /// `WorldFile._tempPartyCooldown` = `BirthdayParty.PartyDaysOnCooldown`
    /// (`:1363`).
    pub party_cooldown: i32,
    /// `WorldFile.TempPartyCelebratingNPCs` = `BirthdayParty.CelebratingNPCs`
    /// (`:1364-1368`): the celebrating NPC slots. The port's live list indexes
    /// the compacted `Vec<Npc>` (the recorded `world_events.rs` deviation);
    /// the file carries the C#'s stable `Main.npc` slots.
    pub party_celebrants: Vec<i32>,
    /// `WorldFile._tempLanternNightCooldown` = `LanternNight.
    /// LanternNightsOnCooldown` (`:1381`).
    pub lantern_night_cooldown: i32,
    /// `WorldFile._tempLanternNightGenuine` = `LanternNight.GenuineLanterns`
    /// (`:1382`).
    pub lantern_night_genuine: bool,
    /// `WorldFile._tempLanternNightManual` = `LanternNight.ManualLanterns`
    /// (`:1383`).
    pub lantern_night_manual: bool,
    /// `WorldFile._tempLanternNightNextNightIsGenuine` = `LanternNight.
    /// NextNightIsLanternNight` (`:1384`).
    pub lantern_night_next_night_is_genuine: bool,
    /// `Main.windSpeedTarget` (`WorldFile.cs:1328` write / `:2146` read):
    /// the live owner is `App.wind.speed_target` (`wind.rs`); the save
    /// snapshots it here, the load restores both target and current
    /// (`:2147` `windSpeedCurrent = windSpeedTarget`).
    pub wind_speed_target: f32,
    /// `Main.cloudBGActive` (`WorldFile.cs:1326` write / `:2142` read): the
    /// overcast state machine's timer — negative counts down to the next
    /// overcast, >= 1 is the active bank. The C# writes the live value but the
    /// load re-rolls it (`:2144` `-genRand.Next(8640, 86400)`), so the stored
    /// value is informational; the g69 CloudField lane owns the live machine.
    pub cloud_bg_active: i32,
    /// `Main.noSpidersSeed` (`WorldFile.cs:1446` write / `:2537` read, gate
    /// `version >= 328`): the persisted derived flag of the
    /// `noSpiderCaves`/`manySpiderCaves` pair
    /// (`WorldGen.noSpiders`, `WorldGen.cs:305-315`). The port's
    /// `FORMAT_VERSION` is 329 (`wld/mod.rs:29`), so the byte is written and
    /// read for `version >= 328` and round-trips (`wld/mod.rs:2505` read,
    /// `:4803` tail write); a retail 1.4.6.x `.wld` (version 328+) sets it
    /// here on import.
    pub no_spiders_seed: bool,
    /// `Main.numClouds` (`WorldFile.cs:1327` write / `:2145` read): the cloud
    /// count (the C# casts to a short on write). The g69 CloudField lane's
    /// `update_num_clouds` walk owns the live value; the file round-trips it.
    pub num_clouds: i32,
    /// `WorldGen.Manifest` (`WorldFile.cs:1429` write / `:2503` read): the
    /// world-generation manifest JSON. `WorldFile.SaveWorldFlags` writes
    /// `WorldGen.Manifest.Serialize()`; the port has no generator manifest for
    /// its own worlds (the empty string, the fresh-world arm), but a retail
    /// `.wld`'s manifest must survive an import/re-save (D5-6).
    pub manifest_json: String,
    /// `NPC.savedBartender` (`NPC.cs:6283`, set at `:52960`'s
    /// `AI_007_TownEntities_UpdateSavedStates`): the bound bartender's
    /// rescue flag. The rescue path is unported, so the file round-trips.
    pub saved_bartender: bool,

    // --- W4-f45 Ph4: the banner tally, the angler list, the spawn unlocks ---
    /// `BannerSystem.killCount[]` (`BannerSystem.cs:172-186`'s `Save`): the
    /// per-banner kill counts as the C#'s dense 293-entry array. The live
    /// owner is `App.banners` (the sparse map); the save densifies it here,
    /// the load reads it back and the App re-sparsifies (`app/mod.rs`).
    pub banner_kill_counts: Vec<i32>,
    /// `BannerSystem.claimableBanners[]` (`BannerSystem.cs:172-186`'s `Save`,
    /// read at `:203-211`): the per-banner unclaimed pool as the C#'s dense
    /// 293-entry array. The live owner is `App.banners` (the sparse map); the
    /// save densifies it here and the load reads it back (`app/mod.rs`).
    pub banner_claimable: Vec<u16>,
    /// `NPC.unlockedMerchantSpawn` (`WorldGen.cs:5585`): the Merchant's
    /// arrival unlock — overrides his 5000-copper gate (`NPC.cs:7177`).
    pub unlocked_merchant_spawn: bool,
    /// `NPC.unlockedDemolitionistSpawn` (`WorldGen.cs:5597`, override
    /// `NPC.cs:7069`).
    pub unlocked_demolitionist_spawn: bool,
    /// `NPC.unlockedDyeTraderSpawn` (`WorldGen.cs:5588`, override
    /// `NPC.cs:7119`).
    pub unlocked_dye_trader_spawn: bool,
    /// `NPC.unlockedTruffleSpawn` (`WorldGen.cs:5581`): the Truffle's arrival
    /// unlock — the housing gate reads it (`housing.rs:456`).
    pub unlocked_truffle_spawn: bool,
    /// `NPC.unlockedArmsDealerSpawn` (`WorldGen.cs:5594`, override
    /// `NPC.cs:7094`).
    pub unlocked_arms_dealer_spawn: bool,
    /// `NPC.unlockedNurseSpawn` (`WorldGen.cs:5591`, override `NPC.cs:7160`).
    pub unlocked_nurse_spawn: bool,
    /// `Main.dayRate` (`Main.cs:6482-6509`, `Main.UpdateTimeRate`): the folded
    /// effective day rate the App stamps each tick from
    /// `world_sim::weather::weather_day_rate` (fast-forward 60, `gameMenu` 1,
    /// `FreezeTime` 0, else `ModifyTimeRate` target ×5 asleep). `None` = not
    /// stamped (bare `World`/tests), so [`World::day_rate`] derives the base
    /// 60/5/1 itself. Runtime-only (not persisted).
    pub main_day_rate: Option<i32>,
}

/// The per-kill event-walk result (`CheckProgressFrostMoon`/
/// `CheckProgressPumpkinMoon`, `NPC.cs:79399-79675`): the wave-text
/// broadcast owed on an advance, the `ReportInvasionProgress` tuple
/// `(progress, max, icon, wave)` owed on a scored kill, and the
/// advance-to-wave-15 achievement hook.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MoonEventTick {
    pub advanced_to_15: bool,
    pub wave_text: Option<(i32, &'static [u16])>,
    pub report: Option<(i32, i32, i32, i32)>,
}

impl World {
    /// Records the `.wld` seed text (`WorldFileData.SetSeed`): the text is
    /// authoritative and is written back verbatim (`WorldFile.cs:1224`), even
    /// when it is empty (`SetSeedToEmpty`, or a pre-179 header's
    /// `SetSeedToEmpty` at `WorldFile.cs:219-224`).
    pub fn set_seed_text(&mut self, text: impl Into<String>) {
        self.seed_text = text.into();
        self.seed_text_known = true;
    }

    /// `Tile.checkingLiquid()`: the transient "the liquid pass still owes
    /// this cell a check" flag (`LiquidSystem::checking`, snapshotted into
    /// [`World::checking_liquid`] by the runtime liquid/growth ticks). False
    /// out of bounds or when no snapshot is published (worldgen/tests).
    #[inline]
    pub fn is_checking_liquid(&self, x: i32, y: i32) -> bool {
        if self.checking_liquid.is_empty()
            || x < 0
            || y < 0
            || x >= self.width
            || y >= self.height
        {
            return false;
        }
        self.checking_liquid
            .binary_search(&(self.index(x, y) as u32))
            .is_ok()
    }

    pub fn new(name: String, width: i32, height: i32) -> Self {
        Self {
            name,
            width,
            height,
            tiles: vec![Tile::default(); (width as usize) * (height as usize)],
            variants: vec![0; (width as usize) * (height as usize)],
            variants_from_save: false,
            frame_rng: crate::unified_random::UnifiedRandom::new(0),
            place_rng: crate::unified_random::UnifiedRandom::new(0),
            tile_object_random_cache: None,
            allowed_to_spread_infections: true,
            difficulty_override: None,
            journey_spawn_rate: None,
            grow_grass_underground: false,
            checking_liquid: Vec::new(),
            ignore_solids: false,
            // `Main.cs:7750` — the boot table holds the RollingCactus 484
            // solid; the worldgen settle tails clear it (`tile_solid_484`).
            tile_solid_484: true,
            tile_solid_225: true,
            // `Main.cs:7431` — boot table holds BreakableIce 162 solid.
            tile_solid_162: true,
            tile_solid_190: true,
            tile_solid_192: true,
            tile_solid_10: true,
            tile_solid_191: true,
            // Boot table holds Traps 137 solid (`Main.cs:7731`); the
            // JungleShrines tail clears it until SmoothWorld restores it.
            tile_solid_137: true,
            // Boot table holds ShimmerBlock 659 solid; `WorldGen.Reset`
            // (`:11511`) clears it for the pass loop.
            tile_solid_659: true,
            tile_solid_226: true,
            tile_solid_229: true,
            tile_solid_232: true,
            tile_solid_56: true,
            tile_solid_481: true,
            // `Main.cs:9754` — the boot table holds Bubble 379 solid; the
            // tick head clears it for the entity half (`Main.cs:18033`).
            tile_solid_379: true,
            // `Liquid.ReInit` (`Liquid.cs:83-102`): the settle statics start
            // zeroed at generation entry (`WorldGen.cs:11253`), `A06-0109`.
            liquid_wet_counter: 0,
            liquid_stuck_count: 0,
            liquid_stuck_amount: 0,
            tree_shakes: Vec::new(),
            // `Main.AnnouncementBoxDisabled`'s stock is false (the launch
            // switch off) and `Main.AnnouncementBoxRange`'s stock is -1
            // (`Main.cs:66530`).
            announcement_box_disabled: false,
            announcement_box_range: -1,
            wires: crate::wiring::WireState::default(),
            tile_entities: crate::tile_entities::TileEntities::default(),
            signs: Vec::new(),
            pressure_plates: Vec::new(),
            frame_important: Vec::new(),
            ore_tiers: crate::ores::SavedOreTiers::new(),
            // The no-terrain estimate (the field note): the terrain step
            // overwrites it with the drawn `GenVars.lavaLine`.
            lava_line: (height as f64 * 0.45 + height as f64) as i32 / 2 + 25,
            chests: Vec::new(),
            stocked_chests: std::collections::HashSet::new(),
            gen_npcs: Vec::new(),
            // The single gen-time starter-NPC ledger starts empty; the
            // worldgen pass fills it (W4-d105/g38 seam).
            spawn_y: height / 4,
            bed_spawn: None,
            extra_spawn_points: Vec::new(),
            spawn_x: width / 2,
            // `WorldGen.Reset` (`WorldGen.cs:7047-7048`): both 0 until the
            // dungeon pass publishes the anchor.
            dungeon_x: 0,
            dungeon_y: 0,
            world_surface: height as f64 * 0.25,
            surface_high: height as f64 * 0.25,
            rock_layer: height as f64 * 0.45,
            rock_raw: height as f64 * 0.45,
            dirt_wall_band: Vec::new(),
            // `WorldGen.Reset` (`WorldGen.cs:11147-11148`): the desert-hive
            // sentinels maxTilesY / 0 until a hive narrows them.
            desert_hive_high: height,
            desert_hive_low: 0,
            desert_chest_loot_state: false,
            boulder_pets_placed: 0,
            time: 0.0,
            day_time: true,
            moon_type: 0,
            moon_phase: 0,
            sun_mod_y: 0,
            moon_mod_y: 0,
            downed_slime_king: false,
            downed_queen_slime: false,
            downed_eoc: false,
            eoc_killed_today: false,
            wof_killed_today: false,
            downed_eow: false,
            downed_skeletron: false,
            downed_queen_bee: false,
            downed_mech_boss1: false,
            downed_mech_boss3: false,
            downed_mech_boss2: false,
            downed_mech_boss_any: false,
            downed_plant_boss: false,
            server_side_character: false,
            invasion_goblins: false,
            invasion_size: 0,

            saved_goblin: false,
            brain_present: false,
            brain_x: 0.0,
            brain_y: 0.0,
            downed_golem: false,
            downed_fishron: false,
            downed_empress_of_light: false,
            empress_rage_mode: false,
            downed_deerclops: false,
            downed_halloween_king: false,
            downed_halloween_tree: false,
            downed_christmas_tree: false,
            downed_christmas_ice_queen: false,
            downed_christmas_santank: false,
            xmas: false,
            halloween: false,
            force_xmas_for_today: false,
            force_halloween_for_today: false,
            // W4-f45: the downed-flag census (the C# statics start false,
            // `NPC.cs:95228-95244`'s WorldClear family).
            downed_clown: false,
            golem_present: false,
            golem_hp_ratio: 1.0,
            spawn_meteor: false,
            meteor_shower_count: 0,
            coin_rain: 0,
            is_raining_boulders: false,
            starfall_boost: 1.0,
            golem_x: 0.0,
            skeletron_x: 0.0,
            prime_present: false,
            prime_x: 0.0,
            prime_y: 0.0,
            prime_head_x: 0.0,
            prime_head_width: 0,
            prime_head_vx: 0.0,
            prime_head_vy: 0.0,
            prime_head_ai1: 0.0,
            skeletron_y: 0.0,
            skeletron_red_hat: false,
            skeletron_hands_alive: 0.0,
            skeletron_head_present: false,
            skeletron_head_state: 0.0,
            skeletron_head_ai3: 0.0,
            golem_y: 0.0,
            golem_vy: 0.0,
            golem_hp: 0,
            golem_max_hp: 0,
            golem_head_alive: false,
            golem_fist_left_alive: false,
            golem_fist_right_alive: false,
            unlocked_slime_rainbow_spawn: false,
            unlocked_slime_red_spawn: false,
            unlocked_slime_copper_spawn: false,
            unlocked_slime_old_spawn: false,
            credits_roll_remaining_time: 0,
            unlocked_slime_green_spawn: false,
            unlocked_slime_purple_spawn: false,
            unlocked_slime_yellow_spawn: false,
            combat_book_was_used: false,
            combat_book_volume_two_was_used: false,
            peddlers_satchel_was_used: false,
            bought_cat: false,
            bought_dog: false,
            bought_bunny: false,
            unlocked_slime_blue_spawn: false,
            golem_vx: 0.0,
            slime_rain: false,
            slime_rain_time: 0.0,
            slime_rain_kills: 0,
            slime_warning_time: 0,
            sundial_cooldown: 0,
            moondial_cooldown: 0,
            fast_forward_to_dawn: false,
            fast_forward_to_dusk: false,
            hell_back_style: 0,
            cave_back_x: [0; 4],
            cave_back_style: [0; 4],
            ice_back_style: 0,
            jungle_back_style: 0,
            // `WorldGen.Reset` pins the treeX dividers to maxTilesX
            // (`WorldGen.cs:7125-7127`) — one forest set everywhere until the
            // wired tail rolls them. treeStyle starts at 0 (`:7128-7131`).
            tree_x: [width, width, width],
            tree_style: [0; 4],
            tree_tops: [0; 13],
            forest_bg_styles: [0; 4],
            underworld_bg_style: 0,
            corrupt_bg_style: 0,
            jungle_bg_style: 0,
            hallow_bg_style: 0,
            crimson_bg_style: 0,
            crimson: false,
            crimson_left: false,
            mushroom_bg_style: 0,
            snow_bg_style: 0,
            desert_bg_style: 0,
            ocean_bg_style: 0,
            bg_atlas_revert: 0,
            column_surface: Vec::new(),
            chunks_x: 0,
            chunks_y: 0,
            chunk_has: Vec::new(),
            seed: 0,
            seed_text: String::new(),
            seed_text_known: false,
            bounds: None,
            wld_metadata: None,
            // `Main.GameMode`'s classic default (`WorldFile.cs:2035`'s pre-112
            // arm, `GameModeID.Normal`).
            game_mode: 0,
            seeds: crate::seeds::SeedFlags::default(),
            micro_seeds: crate::seeds::MicroSeedFlags::default(),
            skyblock_low_tiles: false,
            skyblock_no_altars: false,
            skyblock_no_dungeon: false,
            skyblock_no_temple: false,
            skyblock_no_hellstone: false,
            skyblock_no_fossils: false,
            skyblock_no_life_crystals: false,
            skyblock_no_hellforge: false,
            skyblock_has_tile: vec![false; crate::tiledata::TILE_COUNT],
            skyblock_has_wall: vec![false; crate::tiledata::WALL_COUNT],
            skyblock_active_tiles: 0,
            any_life_crystal_slimes: false,
            count_npcs_658: 0,
            count_npcs_32: 0,
            revision: 0,
            extras: std::collections::HashMap::new(),
            eclipse: false,
            blood_moon: false,
            raining: false,
            rain_time: 0,
            max_raining: 0.0,
            cloud_alpha: 0.0,
            sandstorm_happening: false,
            sandstorm_time_left: 0,
            sandstorm_severity: 0.0,
            sandstorm_intended_severity: 0.0,
            all_players_asleep: false,
            pumpkin_moon: false,
            snow_moon: false,
            spawn_eye: false,
            spawn_hard_boss: 0,
            wave_number: 0,
            wave_kills: 0.0,
            total_invasion_points: 0.0,
            hard_mode: false,
            after_party_of_doom: false,

            altars_smashed: 0,
            shadow_orb_smashed: false,
            shadow_orb_count: 0,
            orb_smash_crimson: false,
            orb_smash_queue: Vec::new(),
            orb_smash_notify_pending: false,
            altar_smash_pending: Vec::new(),
            downed_goblins: false,
            downed_frost: false,
            downed_pirates: false,
            downed_martians: false,
            dd2_event_ongoing: false,
            // `DD2Event`'s statics start 0/0; `StartInvasion` writes
            // `waveNumber = 1` (`DD2Event.cs:275`) and the 300-tick hold
            // (`:288`, `SetEnemySpawningOnHold`), so a fresh world is 0.
            dd2_wave: 0,
            dd2_wave_kills: 0.0,
            dd2_difficulty: 0,
            dd2_spawn_hold: 0,
            dd2_lost: false,
            dd2_lane_rate: crate::dd2::LANE_SPAWN_RATE,
            dd2_crystal_alive: false,
            dd2_latches: crate::dd2::DownedLatches::default(),
            dd2_won: false,
            dd2_downed_t1: false,
            dd2_downed_t2: false,
            dd2_downed_t3: false,
            dd2_crystal_drops: crate::dd2_victory::CrystalDropState::default(),
            dd2_betsy_spawned: false,
            dd2_dead_goblin_spots: Vec::new(),
            tower_shield_solar: 0,
            tower_shield_vortex: 0,
            tower_shield_nebula: 0,
            tower_shield_stardust: 0,
            lunar_shield_power_normal: 100,
            downed_moon_lord: false,
            downed_ancient_cultist: false,
            lunar_apocalypse_is_up: false,
            moon_lord_countdown: 0,
            max_moon_lord_countdown: 3600,
            tower_active_solar: false,
            tower_active_vortex: false,
            tower_active_nebula: false,
            tower_active_stardust: false,
            downed_tower_solar: false,
            downed_tower_vortex: false,
            downed_tower_nebula: false,
            downed_tower_stardust: false,
            invasion_type: 0,
            invasion_size_start: 0,
            invasion_x: 0.0,
            invasion_warn: 0,
            invasion_delay: 0,
            invasion_arm_pending: false,
            invasion_arm_pending_type: 0,
            // `Main.cs:840`/`:842`: the C# statics boot at 0 — `-1` is written
            // only on WoF spawn/death (`NPC.cs:8445-8446`, `:25815-25816`).
            wof_draw_top: 0,
            wof_draw_bottom: 0,
            wof_npc_index: -1,
            wof_present: false,
            wof_hp_ratio: 1.0,
            wof_x: 0.0,
            wof_life: 0,
            wof_life_max: 0,
            wof_width: 0,
            wof_vx: 0.0,
            wof_center_x: 0.0,
            wof_dir: 1,
            saved_angler: false,
            saved_wizard: false,
            saved_stylist: false,
            saved_tax_collector: false,
            saved_golfer: false,
            unlocked_princess: false,
            unlocked_party_girl: false,
            tax_money: 0,
            tax_timer: 0,
            tax_collector: false,
            tax_payers: 0,
            saved_mech: false,
            angler_quest: 0,
            angler_quest_finished: false,
            angler_quest_turned_in: false,
            angler_who_finished_today: Vec::new(),
            angler_swap_pending: false,
            travel_shop: [0; 40],
            travel_shop_sync_pending: false,
            t_good: 0,
            t_evil: 0,
            t_blood: 0,
            // `WorldGen.ClearWorld` (`WorldGen.cs:6955-6969`): the census
            // clock and totals boot at zero; `tileCounts` is cleared.
            total_d: 0,
            total_x: 0,
            tile_counts: vec![0; crate::tiledata::TILE_COUNT],
            total_good2: 0,
            total_evil2: 0,
            total_blood2: 0,
            total_solid2: 0,
            world_evil_sync_pending: false,
            world_info_sync_pending: false,
            butterfly_chance: 0,
            firefly_chance: 0,
            firefly_friendly: 0,
            firefly_multiple: 0,
            stink_bug_chance: 0,
            generator_version: 0,
            unique_id: [0u8; 16],
            world_id: 0,
            cavern_monster_type: [[0; 3]; 2],
            last_played: 0,
            creation_time: 0,
            // W4-f45: the event snapshots start at their `World::new` zeros
            // (the C# temps' file-absent defaults, `WorldFile.cs:1030-1037`);
            // the cultist delay's pre-108 load fallback is 86400 (`:2193`).
            // I9-27: a NEW world's `_tempCultistDelay` is `delayStart`
            // (86400, `WorldFile.cs:1013`), so the fresh world payload
            // starts there too (the runtime scheduler is `WorldEvents`).
            cultist_delay: 86400,
            party_manual: false,
            party_genuine: false,
            party_cooldown: 0,
            party_celebrants: Vec::new(),
            lantern_night_cooldown: 0,
            lantern_night_genuine: false,
            lantern_night_manual: false,
            lantern_night_next_night_is_genuine: false,
            wind_speed_target: 0.0,
            cloud_bg_active: 0,
            no_spiders_seed: false,
            num_clouds: 0,
            manifest_json: String::new(),
            saved_bartender: false,
            // W4-f45 Ph4: the dense banner array starts at the C# length, all
            // zero (`BannerSystem.cs:1454`'s cctor); the angler list empty;
            // the spawn unlocks false.
            banner_kill_counts: vec![0; 293],
            banner_claimable: vec![0; 293],
            unlocked_merchant_spawn: false,
            unlocked_demolitionist_spawn: false,
            unlocked_dye_trader_spawn: false,
            unlocked_truffle_spawn: false,
            unlocked_arms_dealer_spawn: false,
            unlocked_nurse_spawn: false,
            main_day_rate: None,
        }
    }

    /// `NPC.SetWorldSpecificMonstersByWorldID` (`NPC.cs:18146-18178`): a
    /// fresh `UnifiedRandom(Main.worldID)` picks two DISTINCT column bands
    /// (`Next(3)` twice, re-rolling the first while equal — the re-roll
    /// draws only `num`, `:18151-18154`), then each row's three cells roll
    /// the band's range: 0 → `Next(494, 496)` (Crawdads), 1 →
    /// `Next(496, 498)` (Giant Shellies), else `Next(498, 507)`
    /// (Salamanders). Called at the world-load tail (`WorldFile.cs:787`).
    pub fn set_world_specific_monsters(&mut self) {
        let mut rng = crate::unified_random::UnifiedRandom::new(self.world_id);
        let mut num = rng.next_max(3);
        let num2 = rng.next_max(3);
        while num == num2 {
            num = rng.next_max(3);
        }
        for i in 0..2 {
            let band = if i == 1 { num2 } else { num };
            for j in 0..3 {
                self.cavern_monster_type[i][j] = match band {
                    0 => rng.next_range(494, 496),
                    1 => rng.next_range(496, 498),
                    _ => rng.next_range(498, 507),
                };
            }
        }
    }

    /// `CreditsRollEvent.MAX_TIME_FOR_CREDITS_ROLL_IN_FRAMES`
    /// (`CreditsRollEvent.cs:8`).
    pub const CREDITS_ROLL_MAX_TIME: i32 = 28800;

    /// `CreditsRollEvent.IsEventOngoing` (`CreditsRollEvent.cs:12`).
    pub fn credits_roll_ongoing(&self) -> bool {
        self.credits_roll_remaining_time > 0
    }

    /// `CreditsRollEvent.SetRemainingTimeDirect` (`CreditsRollEvent.cs:45-48`):
    /// `Utils.Clamp(time, 0, 28800)` — the `140` kind-0 client arm.
    pub fn set_credits_roll_remaining_time(&mut self, time: i32) {
        self.credits_roll_remaining_time = time.clamp(0, Self::CREDITS_ROLL_MAX_TIME);
    }

    /// `CreditsRollEvent.UpdateTime` (`CreditsRollEvent.cs:35-38`):
    /// `Clamp(remaining - 1, 0, 28800)` — one tick, called from
    /// `Main.UpdateTime` (`Main.cs:64968`) regardless of the day rate.
    pub fn tick_credits_roll(&mut self) {
        self.credits_roll_remaining_time =
            (self.credits_roll_remaining_time - 1).clamp(0, Self::CREDITS_ROLL_MAX_TIME);
    }

    /// `Main.IsFastForwardingTime` (`Main.cs:6443-6450`): a dial fast-forward is
    /// armed.
    pub fn is_fast_forwarding(&self) -> bool {
        // C# shape: `if (!fastForwardTimeToDawn) return fastForwardTimeToDusk; return true;`
        self.fast_forward_to_dawn || self.fast_forward_to_dusk
    }

    /// `Main.dayRate` (`Main.UpdateTimeRate`, `Main.cs:6482-6509`): the
    /// effective rate every consumer reads. The App stamps the folded value
    /// each tick into [`Self::main_day_rate`] (fast-forward 60, `gameMenu` 1,
    /// `FreezeTime` 0, else `ModifyTimeRate` target ×5 asleep — the creative
    /// half lives in `tr-app`'s `weather_day_rate`). An unstamped world (bare
    /// `World` / tests) falls back to [`Self::base_day_rate`].
    pub fn day_rate(&self) -> i32 {
        if let Some(rate) = self.main_day_rate {
            return rate;
        }
        self.base_day_rate()
    }

    /// `Main.UpdateTimeRate` (`Main.cs:6482-6509`) — the **base** rate before
    /// the `tr-app` creative-power fold: 60 while a dial is fast-forwarding
    /// (`:6484-6488`), **×5 while every player is fully asleep**
    /// (`:6492-6497` — the `SleepingPlayersCount == ActivePlayersCount && > 0`
    /// flag; the port pins `ModifyTimeRate.TargetTimeRate` to 1 here, so the
    /// asleep arm is the `1 * 5` default), 1 otherwise.
    ///
    /// The creative-power terms are NOT part of this method: `tr-core` holds
    /// no `CreativePowers` handle, so `Main.dayRate`'s `ModifyTimeRate`
    /// target (`:6491`) and `FreezeTime` → 0 (`:6498-6500`) are folded in
    /// `weather_day_rate` (`world_sim/weather.rs`) and stamped on the World's
    /// `main_day_rate` every tick for every consumer.
    pub fn base_day_rate(&self) -> i32 {
        // `Main.cs:6484-6488`: `if (IsFastForwardingTime()) { dayRate = 60; return; }`
        if self.is_fast_forwarding() {
            return 60;
        }
        // `:6492-6497`: `if (!Main.gameMenu && flag) num *= 5` — the SP port
        // has no gameMenu state here; the flag is the all-asleep input.
        if self.all_players_asleep {
            return 5;
        }
        // `:6504-6508`: the gameMenu arm pins 1.
        1
    }

    /// `WorldFile.ResetTempsToDayTime` (`WorldFile.cs:1022-1054`): the
    /// new-world save (`SaveNewWorld` → `SaveWorld(resetTime: true)`,
    /// `:851-855`; applied before the write at `InternalSaveWorld:915-918`)
    /// forces the clock to 8:15 am (13500), moon phase 0, no blood moon /
    /// eclipse, the 86400-tick cultist delay, and clears every party/lantern/
    /// sandstorm/meteor/coin-rain residue the generator may have left.
    ///
    /// The two special worlds are the C# branches: the graveyardBloodmoonStart
    /// micro seed starts at dusk under a blood moon (`:1030-1035`), and the
    /// tenth anniversary's genuine party survives except on skyblock
    /// (`:1038-1041`). The rain snapshot is deliberately NOT reset — C#'s
    /// `SetTempToOngoing` (`:1056`) supplies it.
    ///
    /// The scheduler half is split out into [`Self::reset_event_schedulers`]
    /// because the native `.trwld` stores the clock and the seed masks but
    /// no scheduler block (`tr-core/save.rs`); the load re-derives those
    /// values with the same table (a4 review P2 #1).
    pub fn reset_temps_to_day_time(&mut self) {
        self.day_time = true;
        self.time = 13500.0;
        self.moon_phase = 0;
        self.blood_moon = false;
        self.eclipse = false;
        if self
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::GRAVEYARD_BLOODMOON_START)
        {
            self.day_time = false;
            self.blood_moon = true;
            self.time = 1.0;
        }
        self.reset_event_schedulers();
    }

    /// The scheduler half of `WorldFile.ResetTempsToDayTime` (`WorldFile.cs:
    /// 1022-1054`): the 86400-tick cultist delay, the party quad, the
    /// sandstorm quad, the lantern quad and the meteor/coin-rain residue.
    ///
    /// The tenth anniversary keeps the genuine party except on skyblock
    /// (`:1038-1041`). This is the `SaveWorld(resetTime: true)` table: the C#
    /// runs it only from `SaveNewWorld` (`WorldFile.cs:933`), never on the
    /// load path, which restores the saved temps (`WorldFile.cs:1056`
    /// SetTempToOngoing). The v23 `.trwld` flags block persists and restores
    /// every one of these fields ([`crate::save`] writer/reader), exactly like
    /// the `.wld` flags block, so a load must NOT call this — it would clobber
    /// the saved scheduler state.
    pub fn reset_event_schedulers(&mut self) {
        self.cultist_delay = 86400;
        self.party_manual = false;
        self.party_genuine = self
            .seeds
            .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
            && !self.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK);
        self.party_cooldown = 0;
        self.party_celebrants.clear();
        self.sandstorm_happening = false;
        self.sandstorm_time_left = 0;
        self.sandstorm_severity = 0.0;
        self.sandstorm_intended_severity = 0.0;
        self.lantern_night_cooldown = 0;
        self.lantern_night_genuine = false;
        self.lantern_night_manual = false;
        self.lantern_night_next_night_is_genuine = false;
        self.meteor_shower_count = 0;
        self.coin_rain = 0;
        self.is_raining_boulders = false;
    }

    /// `NPC.MoonEventRequiredPointsPerWaveLookup` (`NPC.cs:6635-6640`):
    /// the per-wave `waveKills` requirement, indexed by `waveNumber`. The
    /// index-0 and index-20 entries are 0 — the terminal waves carry no
    /// requirement and never advance.
    pub const MOON_WAVE_REQUIREMENTS: [i32; 21] = [
        0, 25, 40, 50, 80, 100, 160, 180, 200, 250, 300, 375, 450, 525, 675, 850, 1025, 1325,
        1550, 2000, 0,
    ];

    /// `CheckProgressFrostMoon`'s wave-text table (`NPC.cs:79408-79467`):
    /// `(display_wave, npc ids)` indexed by the PRE-advance `waveNumber`
    /// (1..=19). The C# builds `Lang.GetInvasionWaveText(display, ids)`.
    pub const FROST_WAVE_TEXT: [(i32, &'static [u16]); 19] = [
        (2, &[338, 350]),
        (3, &[338, 350, 342, 348]),
        (4, &[344, 338, 350, 342]),
        (5, &[344, 338, 350, 348]),
        (6, &[344, 350, 348, 347]),
        (7, &[346, 342, 350, 338]),
        (8, &[346, 347, 350, 348, 351]),
        (9, &[346, 344, 348, 347, 342]),
        (10, &[346, 344, 351, 338, 347]),
        (11, &[345, 352, 338, 342]),
        (12, &[345, 344, 342, 343, 338]),
        (13, &[345, 346, 342, 352, 343, 347]),
        (14, &[345, 346, 344, 343, 351]),
        (15, &[345, 346, 344, 343, 347]),
        (16, &[345, 346, 344, 343, 352]),
        (17, &[345, 346, 344, 343, 351, 347]),
        (18, &[345, 346, 344, 343, 348, 351]),
        (19, &[345, 346, 344, 343]),
        (-1, &[345, 346, 344]),
    ];

    /// `CheckProgressPumpkinMoon`'s wave-text table (`NPC.cs:79551-79610`).
    pub const PUMPKIN_WAVE_TEXT: [(i32, &'static [u16]); 19] = [
        (2, &[326, 305]),
        (3, &[329, 326]),
        (4, &[330, 326, 305]),
        (5, &[315, 329]),
        (6, &[325, 326, 305]),
        (7, &[325, 330, 329]),
        (8, &[315, 330, 329]),
        (9, &[325, 330, 329, 326, 305]),
        (10, &[327, 329, 326]),
        (11, &[325, 330, 326]),
        (12, &[327, 330]),
        (13, &[325, 315, 330, 329, 326]),
        (14, &[327, 325, 315, 330, 329, 326, 305]),
        (15, &[327, 325, 330, 326, 305]),
        (16, &[327, 315, 330, 329, 326]),
        (17, &[327, 325, 315, 330, 329]),
        (18, &[327, 325, 315, 330]),
        (19, &[327, 325, 315]),
        (-1, &[327, 325, 315]),
    ];

    /// The wave text for a pre-advance `wave_number` (1..=19), if the C#
    /// switch has a row.
    fn moon_wave_text(table: &'static [(i32, &'static [u16]); 19], wave: i32) -> Option<(i32, &'static [u16])> {
        if (1..=19).contains(&wave) {
            let (display, ids) = table[(wave - 1) as usize];
            Some((display, ids))
        } else {
            None
        }
    }

    /// `Main.startPumpkinMoon` (`Main.cs:11282-11299`): the flag, the twin's
    /// clear, the blood moon's clear, then the single-player arm — the points
    /// reset and `waveNumber = 1`. The wave-1 broadcast and the damage
    /// tracker are UI/MP (out). Draws nothing.
    pub fn start_pumpkin_moon(&mut self) {
        self.pumpkin_moon = true;
        self.snow_moon = false;
        self.blood_moon = false;
        self.total_invasion_points = 0.0;
        self.wave_kills = 0.0;
        self.wave_number = 1;
    }

    /// `Main.startSnowMoon` (`Main.cs:11301-11318`): the snow twin — same
    /// shape, the flags mirrored.
    pub fn start_snow_moon(&mut self) {
        self.snow_moon = true;
        self.pumpkin_moon = false;
        self.blood_moon = false;
        self.total_invasion_points = 0.0;
        self.wave_kills = 0.0;
        self.wave_number = 1;
    }

    /// `Main.stopMoonEvent` (`Main.cs:11256-11280`): each flag's clear is
    /// unconditional and carries the `netMode != 1` point/wave resets — the
    /// port is single-player, so both arms run; with no event running the
    /// whole call is a no-op (the C# guards on the flag too).
    pub fn stop_moon_event(&mut self) {
        if self.pumpkin_moon || self.snow_moon {
            self.pumpkin_moon = false;
            self.snow_moon = false;
            self.total_invasion_points = 0.0;
            self.wave_kills = 0.0;
            self.wave_number = 0;
        }
    }

    /// W4-f39: `UpdateTime_StartDay`'s season trio (`Main.cs:67230-67232`):
    /// `CheckForMoonEventsStartingTemporarySeasons()` then `checkXMas()` then
    /// `checkHalloween()`, ahead of `stopMoonEvent` (`:67233`) — the moon
    /// state is sampled BEFORE the caller's stop clears it. `(month, day)`
    /// is the caller-pinned wall-clock date (the `FixtureClock` seam —
    /// `tr_core::season::now_month_day()` at runtime, a fixed date in tests).
    /// The `*Forever` flags are the endless micro seeds
    /// (`WorldGen.cs:554-561`'s `InitializeSecretSeeds` writes). Draw-free.
    ///
    /// Single-player (`Main.netMode == 0`), so the C# `netMode != 1` guard
    /// (`Main.cs:11206`) passes and the temporary-season pair IS re-derived;
    /// the multiplayer-client arm is [`Self::refresh_seasons_with_client`].
    pub fn refresh_seasons(&mut self, month: u32, day: u32) {
        self.refresh_seasons_with_client(month, day, false);
    }

    /// [`Self::refresh_seasons`] with the `Main.netMode == 1` client arm:
    /// `Main.CheckForMoonEventsStartingTemporarySeasons` (`Main.cs:11204-11240`)
    /// wraps the WHOLE `force*ForToday` re-derivation in `if (netMode != 1)`,
    /// so a client keeps the pair the server sent (`MessageBuffer` 57/58) and
    /// only the two date checks (`:67231-67232`, outside the guard) run.
    /// Draw-free; the flip broadcast is the caller's.
    pub fn refresh_seasons_with_client(&mut self, month: u32, day: u32, client: bool) {
        let force_halloween_forever = self
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::ENDLESS_HALLOWEEN);
        let force_xmas_forever = self
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::ENDLESS_CHRISTMAS);
        // `Main.cs:11206` — the `netMode != 1` guard: only the deriving arm
        // rewrites the pair. `:67230` — the re-derivation reads the RUNNING
        // event (the caller runs this before `stop_moon_event`).
        if !client {
            let (h, x) = crate::season::moon_event_temporary_seasons(
                self.pumpkin_moon,
                self.snow_moon,
                self.wave_number,
                force_halloween_forever,
                force_xmas_forever,
            );
            self.force_halloween_for_today = h;
            self.force_xmas_for_today = x;
        }
        // `Main.cs:67231-67232` — the two checks, xMas first, both OUTSIDE the
        // guard: they read whatever pair the deriving arm or the server left.
        self.xmas = crate::season::check_xmas(
            month,
            day,
            self.force_xmas_for_today,
            force_xmas_forever,
        );
        self.halloween = crate::season::check_halloween(
            month,
            day,
            self.force_halloween_for_today,
            force_halloween_forever,
        );
    }

    /// `NPC.GetMoonEventPointScalar` (`NPC.cs:79386-79397`): master 2.5 /
    /// expert 2 / classic 1. The per-kill scalar the moon-event walks
    /// multiply their table points by (`NPC.cs:79511`, `:79645`); this
    /// constant is the classic arm, kept as the fallback in
    /// [`World::moon_point_scalar`].
    pub const MOON_POINT_SCALAR: f32 = 1.0;

    /// `Main.Difficulty` (`Main.cs:2901-2927`) reduced to the three
    /// `NPC.GetMoonEventPointScalar` thresholds (`NPC.cs:79388-79396`).
    /// `Difficulty` prefers `_gameModeDifficultyOverride`
    /// (`Main.cs:2908-2911`, the Journey slider, mirrored by the runtime
    /// `World::difficulty_override` sync), else `Main.GameMode` 1 = Expert 2.0
    /// / 2 = Master 3.0 (`:2912-2919`), then the For-the-Worthy seed's
    /// `getGoodWorld` raises it by 1.0 (`:2920-2923`).
    fn moon_point_scalar(&self) -> f32 {
        let mut difficulty = match self.difficulty_override {
            Some(over) => over, // `_gameModeDifficultyOverride` (`Main.cs:2908-2911`)
            None => match self.game_mode {
                1 => 2.0, // `Main.GameMode == 1` ⇒ `GameDifficultyLevel.Expert`
                2 => 3.0, // `Main.GameMode == 2` ⇒ `GameDifficultyLevel.Master`
                _ => 1.0, // `GameDifficultyLevel.Classic`
            },
        };
        if self.seeds.contains(crate::seeds::SeedFlags::FOR_THE_WORTHY) {
            difficulty += 1.0; // `Main.cs:2920-2923` `if (Main.getGoodWorld) num++`
        }
        // `Main.masterMode` / `Main.expertMode` are `Difficulty >= Master` /
        // `>= Expert` (`Main.cs:2899`, `NPC.cs:79388-79396`).
        if difficulty >= 3.0 {
            2.5
        } else if difficulty >= 2.0 {
            2.0
        } else {
            Self::MOON_POINT_SCALAR
        }
    }

    /// `CheckProgressFrostMoon`'s per-type table (`NPC.cs:79469-79510`) —
    /// the Snow/Frost Moon family's kill points, 0 for every other type.
    fn frost_moon_points(npc_type: u16) -> f32 {
        match npc_type {
            338 | 339 | 340 => 1.0,
            341 => 20.0,
            342 => 2.0,
            343 => 18.0,
            344 => 50.0,
            345 => 150.0,
            346 => 100.0,
            347 => 8.0,
            348 | 349 => 4.0,
            350 => 3.0,
            351 => 10.0,
            352 => 5.0,
            _ => 0.0,
        }
    }

    /// `CheckProgressPumpkinMoon`'s per-type table (`NPC.cs:79612-79644`) —
    /// the Pumpkin Moon family's kill points, 0 for every other type.
    fn pumpkin_moon_points(npc_type: u16) -> f32 {
        match npc_type {
            305..=314 => 1.0,
            315 => 50.0,
            325 => 75.0,
            326 => 2.0,
            327 => 150.0,
            329 => 5.0,
            330 => 10.0,
            _ => 0.0,
        }
    }

    /// The shared walk body — `CheckProgressFrostMoon`/`CheckProgressPumpkinMoon`
    /// (`NPC.cs:79407-79540`, `:79550-79674`): the requirement read at the
    /// kill's wave, the points added, the advance when the requirement is met
    /// and non-zero, then the wave text (`Lang.GetInvasionWaveText` of the
    /// PRE-advance wave) and the per-kill `ReportInvasionProgress` payload.
    /// Draws nothing.
    fn moon_event_kill_walk(
        &mut self,
        npc_type: u16,
        points: fn(u16) -> f32,
        table: &'static [(i32, &'static [u16]); 19],
        icon: i32,
    ) -> MoonEventTick {
        // `MoonEventRequiredPointsPerWaveLookup[NPC.waveNumber]` — the C# index
        // runs 0..20 (the start's 1 and the stop's 0 are both valid, the table
        // has 21 rows); an out-of-range wave reads the terminal 0 rather than
        // panicking.
        let mut requirement = Self::MOON_WAVE_REQUIREMENTS
            .get(self.wave_number as usize)
            .copied()
            .unwrap_or(0);
        let gained = points(npc_type) * self.moon_point_scalar();
        let before = self.wave_kills;
        self.wave_kills += gained;
        self.total_invasion_points += gained;
        let mut out = MoonEventTick::default();
        if self.wave_kills >= requirement as f32 && requirement != 0 {
            // The C# builds `networkText` from the PRE-advance wave, then
            // zeroes the kills and increments; `num` is re-read for the
            // report below.
            out.wave_text = Self::moon_wave_text(table, self.wave_number);
            self.wave_kills = 0.0;
            self.wave_number += 1;
            requirement = Self::MOON_WAVE_REQUIREMENTS
                .get(self.wave_number as usize)
                .copied()
                .unwrap_or(0);
            out.advanced_to_15 = self.wave_number == 15;
        }
        if self.wave_kills != before && gained != 0.0 {
            out.report = Some((self.wave_kills as i32, requirement, icon, self.wave_number));
        }
        out
    }

    /// `NPC.CheckProgressFrostMoon` (`NPC.cs:79399-79540`) on the kill of
    /// `npc_type` — self-gates on `Main.snowMoon`, so a kill under any other
    /// state (or another event's family) scores nothing. Returns true when
    /// the walk advanced onto wave 15 (the progression-14 hook).
    pub fn report_frost_moon_kill(&mut self, npc_type: u16) -> bool {
        self.report_frost_moon_kill_full(npc_type).advanced_to_15
    }

    /// The full [`MoonEventTick`] form (wave text + progress payload) the
    /// app layer consumes for the HUD/broadcast (I9-19).
    pub fn report_frost_moon_kill_full(&mut self, npc_type: u16) -> MoonEventTick {
        if !self.snow_moon {
            return MoonEventTick::default();
        }
        self.moon_event_kill_walk(npc_type, Self::frost_moon_points, &Self::FROST_WAVE_TEXT, 1)
    }

    /// `NPC.CheckProgressPumpkinMoon` (`NPC.cs:79542-79674`) on the kill of
    /// `npc_type` — self-gates on `Main.pumpkinMoon`. Returns true when the
    /// walk advanced onto wave 15 (the progression-15 hook).
    pub fn report_pumpkin_moon_kill(&mut self, npc_type: u16) -> bool {
        self.report_pumpkin_moon_kill_full(npc_type).advanced_to_15
    }

    /// The full [`MoonEventTick`] form for the Pumpkin Moon (icon 2).
    pub fn report_pumpkin_moon_kill_full(&mut self, npc_type: u16) -> MoonEventTick {
        if !self.pumpkin_moon {
            return MoonEventTick::default();
        }
        self.moon_event_kill_walk(
            npc_type,
            Self::pumpkin_moon_points,
            &Self::PUMPKIN_WAVE_TEXT,
            2,
        )
    }

    /// `UpdateTime_StartDay`'s invasion cluster (`Main.cs:67283-67307`), the
    /// C# `else` arm of the solar-eclipse branch. A running moon event or an
    /// ongoing DD2 event refuses the whole block (`:67285-67288`) **before
    /// any draw**. The smashed orb arms the goblin roll — `Next(3)` before
    /// the first defeat, `Next(60)` (hardmode) / `Next(30)` (classic) after.
    /// The pirate roll (`StartInvasion(3)`, `:67303-67305`) then draws its
    /// `Next(60)`/`Next(30)` while `Main.invasionType == 0`: the C# goblin
    /// `StartInvasion` runs inline but only sets the type when
    /// `can_start_invasion` (a living 200-life player, `:66244-66251`), so
    /// the roll DRAWS even when no invasion can start and the type stays 0.
    /// `can_start_invasion` therefore gates the ARM only, never the draw.
    pub fn roll_morning_invasion(
        &mut self,
        rng: &mut crate::UnifiedRandom,
        can_start_invasion: bool,
    ) {
        // `:67285-67288`: `snowMoon || pumpkinMoon || DD2Event.Ongoing` ->
        // return (0 draws).
        if self.snow_moon || self.pumpkin_moon || self.dd2_event_ongoing {
            return;
        }
        // `:67289-67302`: the goblin roll. `StartInvasion` arms the march
        // only on a successful life census; the `Next(3/60/30)` draws either
        // way (the port defers the arm to the next NPC pass).
        if self.shadow_orb_smashed {
            if !self.downed_goblins {
                if rng.next_max(3) == 0 && can_start_invasion {
                    self.arm_morning_invasion(1);
                }
            } else {
                let max = if self.hard_mode { 60 } else { 30 };
                if rng.next_max(max) == 0 && can_start_invasion {
                    self.arm_morning_invasion(1);
                }
            }
        }
        // `:67303-67306`: the pirate roll — `invasionType == 0 &&
        // hardMode && (altarCount > 0 || Skyblock.lowTiles)`. The draw is
        // unconditional on the life census; only the arm is gated (a hit
        // with no qualifying player leaves `invasionType` at 0, exactly the
        // C# `StartInvasion` no-op).
        if self.invasion_type == 0
            && !self.invasion_arm_pending
            && self.hard_mode
            && (self.altars_smashed > 0 || self.skyblock_low_tiles)
        {
            let max = if self.downed_pirates { 60 } else { 30 };
            if rng.next_max(max) == 0 && can_start_invasion {
                self.arm_morning_invasion(3);
            }
        }
    }

    /// The `StartInvasion(type)` request (`Main.cs:66254-66305`): the app
    /// resolves it at the next NPC pass (the players' 200-life gate + the
    /// size/position assign). `StartInvasion` never writes `invasionDelay`
    /// (`:66254-66305`); only the dawn decrement (`:67217-67220`) and the
    /// invasion-end clear (`:66118-66119`) do, so a loaded delay survives the arm.
    fn arm_morning_invasion(&mut self, invasion_type: i32) {
        self.invasion_arm_pending = true;
        self.invasion_arm_pending_type = invasion_type;
    }

    /// `Star.NightSetup` (`Star.cs:41-60`, called from
    /// `UpdateTime_StartNight` `Main.cs:65223`): the per-dusk starfall
    /// boost roll. `Next(10)` (5 on the tenth-anniversary world) == 0 →
    /// `Next(300,501) * 0.01f` (3.0..5.0); ELSE `Next(3)` (2 tenth) == 0
    /// → `Next(100,151) * 0.01f` (1.0..1.5); else the stock 1. The
    /// draws ride the caller's stream in C# order (the second gate
    /// draw runs ONLY when the first missed). `starFallCount = 0`
    /// (`:59`) is the background-star census — no port state (the
    /// `Star.StarFall` layer skip, `projectile_ai_dd2`). The C#
    /// `(float)Next(...) * 0.01f` multiplies in f32 — kept exact.
    pub fn roll_starfall_night_setup(
        &mut self,
        tenth_anniversary: bool,
        rng: &mut crate::UnifiedRandom,
    ) {
        self.starfall_boost = 1.0;
        let (max_value, max_value2) = if tenth_anniversary { (5, 2) } else { (10, 3) };
        if rng.next_max(max_value) == 0 {
            self.starfall_boost = rng.next_range(300, 501) as f32 * 0.01;
        } else if rng.next_max(max_value2) == 0 {
            self.starfall_boost = rng.next_range(100, 151) as f32 * 0.01;
        }
    }

    /// `UpdateTime_StartNight`'s blood-moon roll
    /// (`Main.cs:67174-67196`): 1-in-9 (1-in-6 on the tenth-anniversary
    /// world) at every dusk, gated on no eye spawn and a moon phase other
    /// than the new moon, and only when a player with more than 120 max
    /// life exists. On a hit the flag raises and both dial cooldowns
    /// force-reset (`:67191-67192`).
    pub fn roll_blood_moon(
        &mut self,
        rng01: f64,
        tenth_anniversary: bool,
        any_player_life_over_120: bool,
        spawn_eye: bool,
    ) -> bool {
        // `:67174-67179` — the roll gate.
        if spawn_eye || self.moon_phase == 4 {
            return false;
        }
        if rng01 >= 1.0 / f64::from(if tenth_anniversary { 6 } else { 9 }) {
            return false;
        }
        // `:67181-67190` — the 120-HP player gate.
        if !any_player_life_over_120 {
            return false;
        }
        self.start_blood_moon();
        true
    }

    /// The blood-moon hit body (`Main.cs:67189-67192`), the roll factored out:
    /// the flag up and both dial cooldowns force-reset ("instantly reusable
    /// after certain celestial events"). `roll_blood_moon`'s success path and
    /// the F3 panel's start row share it (S1-E-37).
    pub fn start_blood_moon(&mut self) {
        self.blood_moon = true;
        self.sundial_cooldown = 0;
        self.moondial_cooldown = 0;
    }

    /// `UpdateTime_StartDay`'s solar-eclipse roll (`Main.cs:67261-67282`):
    /// the caller passes `Main.rand.Next(20)`; a zero raises the eclipse,
    /// hardmode with any mech boss down, and force-resets both dial
    /// cooldowns (`:67263-67265`).
    pub fn roll_eclipse(
        &mut self,
        roll: i32,
        hard_mode: bool,
        downed_mech_boss_any: bool,
    ) -> bool {
        // `:67261` — the roll gate.
        if !(hard_mode && downed_mech_boss_any) {
            return false;
        }
        if roll != 0 {
            return false;
        }
        self.eclipse = true;
        self.sundial_cooldown = 0;
        self.moondial_cooldown = 0;
        true
    }

    /// `UpdateTime_StartDay`'s dawn event cluster (`Main.cs:67261-67307`):
    /// an `if/else`. On a hardmode dawn with any mech boss down the eclipse
    /// roll (`Next(20)`, one draw) runs first; a hit ends the block, a miss
    /// falls through to the invasion rolls. Elsewhere (classic / no mech)
    /// the eclipse roll draws nothing and only the invasion cluster runs.
    /// Returns whether an eclipse started. `can_start_invasion` is
    /// `Main.CanStartInvasion`'s 200-life census (`:66244-66251`); it gates
    /// only the `StartInvasion` arm, never the `UpdateTime` draws.
    pub fn roll_dawn_events(
        &mut self,
        rng: &mut crate::UnifiedRandom,
        can_start_invasion: bool,
    ) -> bool {
        if self.hard_mode && self.downed_mech_boss_any() {
            // `:67261`: `Next(20) == 0`.
            if self.roll_eclipse(rng.next_max(20), true, true) {
                return true;
            }
        }
        // `:67283-67307` — the `else` arm.
        self.roll_morning_invasion(rng, can_start_invasion);
        false
    }

    /// `NPC.downedMechBossAny` (`NPC.cs:6421`) — "any of the three mech
    /// bosses down". The C# reads the single saved byte (`WorldFile.cs:2088`),
    /// which the port persists too (`save.rs:1427`/`:2136`) and which the mech
    /// kill arms set beside the per-boss flags (`world_sim/npcs.rs:16218-
    /// 16305`, as `NPC.cs:80384`/`:80427`/`:80434` do). The getter is the
    /// stored byte ALONE (a01-s66-1) — the per-boss flags are separate C#
    /// statics (`:6431-6433`) and are not ORed in.
    pub fn downed_mech_boss_any(&self) -> bool {
        self.downed_mech_boss_any
    }

    /// `DD2Event.DownedInvasionAnyDifficulty` (`DD2Event.cs:89-99`):
    /// T1 ‖ T2 ‖ T3 — the getter returns true when either of the first two
    /// tiers is down, else the T3 latch. `Player.cs:24450-24453` copies it
    /// into the .plr `downedDD2EventAnyDifficulty` flag the crystal-gear
    /// tooltip reads (`Main.cs:21000`); the win sentinel `dd2_won` is the
    /// WRONG granularity (research/128 §4.2 — a T1 win already satisfies
    /// the getter while `dd2_won` only latches the current invasion).
    pub fn downed_dd2_any(&self) -> bool {
        self.dd2_downed_t1 || self.dd2_downed_t2 || self.dd2_downed_t3
    }

    /// `Main.Sundialing` (`Main.cs:6452-6465`), single-player/host branch
    /// (`netMode != 1`): arm the fast-forward to dawn and start the 8-day
    /// cooldown. The `netMode == 1` message branch (`SendData(51, …, 3f)` at
    /// `:6456-6460`) is app-side (A06-0026, `doors.rs`), never this local arm.
    pub fn sundialing(&mut self) {
        if self.sundial_cooldown == 0 {
            // `Main.cs:6461-6462`: `fastForwardTimeToDawn = true;
            // sundialCooldown = 8;` (the SP arm; `SendData(7)` is net-only).
            self.fast_forward_to_dawn = true;
            self.sundial_cooldown = 8;
        }
    }

    /// `Main.Moondialing` (`Main.cs:6467-6480`), single-player/host branch
    /// (`netMode != 1`): arm the fast-forward to dusk and start the 8-day
    /// cooldown. The `netMode == 1` message branch (`SendData(51, …, 6f)` at
    /// `:6471-6475`) is app-side (A06-0026, `doors.rs`), never this local arm.
    pub fn moondialing(&mut self) {
        if self.moondial_cooldown == 0 {
            // `Main.cs:6476-6477`: `fastForwardTimeToDusk = true;
            // moondialCooldown = 8;` (the SP arm).
            self.fast_forward_to_dusk = true;
            self.moondial_cooldown = 8;
        }
    }

    /// Finds the first solid tile per column, used to place the sky horizon and the
    /// underground background. Trees and plants are not solid, so they do not count.
    pub fn compute_column_surface(&mut self) {
        use crate::tiledata as td;
        self.column_surface.resize(self.width as usize, self.height);
        for x in 0..self.width {
            let mut top = self.height;
            for y in 0..self.height {
                let t = &self.tiles[self.index(x, y)];
                // `WorldGen.cs:15715`: leaf blocks (192) go non-solid after the
                // Living Trees pass — they never cut the column surface.
                if t.active()
                    && (t.kind as usize) < td::TILE_COUNT
                    && td::TILE_SOLID.has(t.kind)
                    && t.kind != 192
                {
                    top = y;
                    break;
                }
            }
            self.column_surface[x as usize] = top;
        }
    }

    /// `WorldGen.Skyblock.ScanTiles` (`WorldGen.cs:3191-3218`) + `Calculate`
    /// (`WorldGen.cs:3102-3189`): count the active tiles and the `hasTile`/
    /// `hasWall` census over the 40-margin interior
    /// (`[40, maxTilesX-40) × [40, maxTilesY-40)`), then derive all seven
    /// `no*` ledgers (`noDungeon` = no `Main.tileDungeon` tile and no
    /// `Main.wallDungeon` wall, `:3115-3118`/`:3153-3156`; `noAltars` = no 26,
    /// `:3119-3122`; `noTemple` = no 226 and no wall 87, `:3123-3126`/
    /// `:3157-3160`; `noHellstone` = no 58, `:3127-3130`; `noFossils` = no 404,
    /// `:3131-3134`; `noLifeCrystals` = no 12, `:3135-3138`; `noHellforge` =
    /// no 77/133, `:3139-3146`), then `lowTiles = (count /
    /// (maxTilesX*maxTilesY)) < 0.1 && Main.skyblockWorld` (`:3163-3171`) and
    /// the `noDungeon` dungeon-anchor reset (`:3180-3184`). The runtime slime
    /// item-content init reads the hellstone/fossil/life-crystal ledgers
    /// (`NPC.cs:60393`/`:60428`/`:60452`); the EoC noAltars gate and the
    /// loot-drop gates read the rest (`NPC.cs:79832-79851`, `Main.cs:67094`).
    /// Called at world load (`WorldFile.cs:782`) and generation completion;
    /// the `CountTiles` sweep tail (`WorldGen.cs:72002-72005`) runs the same
    /// ledger pass over every swept column (`scan_skyblock_low_tiles_cols(0,
    /// width)`). A06-0060: a `lowTiles` flip arms
    /// [`Self::world_info_sync_pending`]
    /// (`if (lowTiles != flag) NetMessage.SendData(7);`, `:3185-3188`).
    /// (g67 `f8c4b659` fold, research/134 R5; I6-2 extends the ledger.)
    pub fn scan_skyblock_low_tiles(&mut self) {
        // `Skyblock.ScanTiles` (`WorldGen.cs:3193-3201`): the census arrays
        // and the active count restart here, then the 40-margin interior is
        // folded and `Calculate()` consumes it.
        self.skyblock_has_tile.fill(false);
        self.skyblock_has_wall.fill(false);
        self.skyblock_active_tiles = 0;
        let x_end = self.width - 40;
        self.skyblock_accumulate_cols(40, x_end);
        self.skyblock_calculate();
    }

    /// `Skyblock.ScanTiles`'s inner fold (`WorldGen.cs:3205-3216`) and the
    /// `CountTiles` per-cell fold (`:71976-71982`) over columns
    /// `x_start..x_end`, rows `40..height-40`: EVERY cell sets
    /// `hasWall[wall]`; an active tile bumps `currentActiveTiles` and sets
    /// `hasTile[type]`. C0651: the census is accumulated in the persistent
    /// arrays over the sweep instead of re-scanning the whole world at the
    /// sweep tail.
    fn skyblock_accumulate_cols(&mut self, x_start: i32, x_end: i32) {
        let y_end = self.height - 40;
        for x in x_start..x_end {
            for y in 40..y_end {
                let t = self.tiles[self.index(x, y)];
                self.skyblock_note_cell(&t);
            }
        }
    }

    /// One cell of the `CountTiles` census fold (`WorldGen.cs:71976-71982`):
    /// `hasWall[wall] = true` unconditionally, then for an active tile
    /// `currentActiveTiles++` and `hasTile[type] = true`. Out-of-table ids
    /// are ignored (the C# would index out of bounds; the port guards).
    #[inline]
    fn skyblock_note_cell(&mut self, t: &Tile) {
        if (t.wall as usize) < self.skyblock_has_wall.len() {
            self.skyblock_has_wall[t.wall as usize] = true;
        }
        if !t.active() {
            return;
        }
        self.skyblock_active_tiles += 1;
        if (t.kind as usize) < self.skyblock_has_tile.len() {
            self.skyblock_has_tile[t.kind as usize] = true;
        }
    }

    /// `WorldGen.Skyblock.Calculate` (`WorldGen.cs:3102-3189`): derive the
    /// seven `no*` ledgers from the accumulated `hasTile`/`hasWall` booleans
    /// only (O(TileID.Count + WallID.Count), C0651 — the old port re-scanned
    /// the dumped world grid here at the last column), compute `lowTiles`,
    /// clear the census and arm the host `SendData(7)` re-push on a flip.
    fn skyblock_calculate(&mut self) {
        // `Main.tileDungeon` (`Main.cs:8278-8283`) and `Main.wallDungeon`
        // (`Main.cs:10884-10892`).
        const TILE_DUNGEON: [u16; 6] = [41, 43, 44, 677, 678, 679];
        const WALL_DUNGEON: [u16; 9] = [7, 8, 9, 94, 95, 96, 97, 98, 99];
        let mut has_altars = false;
        let mut has_dungeon = false;
        let mut has_temple = false;
        let mut has_hellstone = false;
        let mut has_fossils = false;
        let mut has_life_crystals = false;
        let mut has_hellforge = false;
        // `:3111-3148`: the hasTile walk.
        for (i, &has) in self.skyblock_has_tile.iter().enumerate() {
            if !has {
                continue;
            }
            let kind = i as u16;
            if TILE_DUNGEON.contains(&kind) {
                has_dungeon = true;
            }
            match kind {
                26 => has_altars = true,
                226 => has_temple = true,
                58 => has_hellstone = true,
                404 => has_fossils = true,
                12 => has_life_crystals = true,
                77 | 133 => has_hellforge = true,
                _ => {}
            }
        }
        // `:3149-3162`: the hasWall walk.
        for (j, &has) in self.skyblock_has_wall.iter().enumerate() {
            if !has {
                continue;
            }
            let wall = j as u16;
            if WALL_DUNGEON.contains(&wall) {
                has_dungeon = true;
            }
            if wall == 87 {
                has_temple = true;
            }
        }
        // `:3102-3162`: the no* flags start true and a matching hasTile /
        // hasWall unsets them.
        self.skyblock_no_altars = !has_altars;
        self.skyblock_no_dungeon = !has_dungeon;
        self.skyblock_no_temple = !has_temple;
        self.skyblock_no_hellstone = !has_hellstone;
        self.skyblock_no_fossils = !has_fossils;
        self.skyblock_no_life_crystals = !has_life_crystals;
        self.skyblock_no_hellforge = !has_hellforge;
        // `:3163-3171`: the fraction is f32 in the C# (`(float)count / (float)num`).
        let num = (self.width as i64) * (self.height as i64);
        let num2 = self.skyblock_active_tiles as f32 / num as f32;
        self.skyblock_active_tiles = 0;
        // `:3166-3170`: `bool flag = lowTiles; lowTiles = false; if (num2 < 0.1f
        // && Main.skyblockWorld) lowTiles = true;`
        let flag = self.skyblock_low_tiles;
        self.skyblock_low_tiles =
            num2 < 0.1 && self.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK);
        // `:3172-3179`: `hasTile` / `hasWall` are cleared for the next sweep.
        self.skyblock_has_tile.fill(false);
        self.skyblock_has_wall.fill(false);
        // `:3185-3188`: `if (lowTiles != flag) NetMessage.SendData(7);` — the
        // host broadcast is armed here and sent by `net_tick` (A06-0060).
        if self.skyblock_low_tiles != flag {
            self.world_info_sync_pending = true;
        }
        // `:3180-3184`: `if (noDungeon) { Main.dungeonX = -1; Main.dungeonY = -1; }`.
        if self.skyblock_no_dungeon {
            self.dungeon_x = -1;
            self.dungeon_y = -1;
        }
    }

    /// `(byte)Math.Round((double)total / (double)solid * 100.0)`
    /// (`WorldGen.cs:71924-71926`): C# `Math.Round` is banker's rounding
    /// (`round_ties_even`); `0.0 / 0.0` is NaN and casts to 0 (Rust's
    /// saturating float cast agrees with the C#'s x64 `(byte)` NaN cast).
    fn alignment_percent(total: i32, solid: i32) -> u8 {
        ((total as f64 / solid as f64) * 100.0).round_ties_even() as u8
    }

    /// `WorldGen.CountTiles` (`WorldGen.cs:71916-72006`) — A06-0004: the
    /// periodic world-evil census. Scans column `x` over the two bands
    /// `40..(int)(worldSurface + 1)` (weight 5) and `..maxTilesY - 40`
    /// (weight 1) through the C# run-length accumulator, folds the weighted
    /// per-tile counts (`AddUpAlignmentCounts`, `:72008-72052`) into the
    /// running `total*2` totals and — on the wrap call `X == 0` — publishes
    /// the previous sweep's totals as banker's-rounded `t_good/t_evil/t_blood`
    /// with the nonzero-total floor of 1, then clears the totals. The host
    /// `SendData(57)` arm (`:71939-71942`) is armed by [`Self::count_tiles_tick`].
    pub fn count_tiles(&mut self, x: i32) {
        if x == 0 {
            let (total_good, total_evil, total_blood, total_solid) = (
                self.total_good2,
                self.total_evil2,
                self.total_blood2,
                self.total_solid2,
            );
            self.t_good = Self::alignment_percent(total_good, total_solid);
            self.t_evil = Self::alignment_percent(total_evil, total_solid);
            self.t_blood = Self::alignment_percent(total_blood, total_solid);
            if self.t_good == 0 && total_good > 0 {
                self.t_good = 1;
            }
            if self.t_evil == 0 && total_evil > 0 {
                self.t_evil = 1;
            }
            if self.t_blood == 0 && total_blood > 0 {
                self.t_blood = 1;
            }
            // `:71943-71946`: the next sweep's running totals restart here.
            self.total_good2 = 0;
            self.total_evil2 = 0;
            self.total_blood2 = 0;
            self.total_solid2 = 0;
        }
        // `:71948-72000`: `num2` holds the kind of the current run, `num3`
        // its weighted length; the run is flushed to `tileCounts[num2]` on a
        // kind change and at each band's end (the accumulators span both
        // bands, as in the C#). An active kind 0 is skipped without breaking
        // the run.
        let mut num2 = 0u16;
        let mut num3 = 0i32;
        let mut num4 = 0;
        let mut num5 = 0i32;
        while num4 < 2 {
            let num6;
            let num7;
            if num4 == 0 {
                num6 = 40;
                num5 = (self.world_surface + 1.0) as i32;
                num7 = 5;
            } else {
                num6 = num5;
                num5 = self.height - 40;
                num7 = 1;
            }
            for i in num6..num5 {
                // `:71976-71982`: every visited cell folds into the skyblock
                // census (`hasWall`, active count and `hasTile`) BEFORE the
                // active/alignment arms; `Calculate` at the last column then
                // walks only these booleans (C0651).
                let Some(t) = self.tile(x, i).copied() else {
                    continue;
                };
                self.skyblock_note_cell(&t);
                if !t.active() {
                    continue;
                }
                let kind = t.kind;
                if kind != 0 {
                    if kind == num2 {
                        num3 += num7;
                        continue;
                    }
                    if (num2 as usize) < self.tile_counts.len() {
                        self.tile_counts[num2 as usize] += num3;
                    }
                    num2 = kind;
                    num3 = num7;
                }
            }
            if (num2 as usize) < self.tile_counts.len() {
                self.tile_counts[num2 as usize] += num3;
            }
            num3 = 0;
            num4 += 1;
        }
        self.add_up_alignment_counts(false);
        // `:72002-72005`: `if (X == Main.maxTilesX - 1) Skyblock.Calculate();`
        // — every column `0..maxTilesX` has already folded its rows
        // `40..maxTilesY-40` into the persistent census during its own call,
        // so the tail only runs the O(table) `Calculate` (C0651).
        if x == self.width - 1 {
            self.skyblock_calculate();
        }
    }

    /// `WorldFile.LoadWorldTiles`'s per-record fold into `WorldGen.tileCounts`
    /// (`WorldFile.cs:2719-2738`; old format `:3846-3865`) — A06-0004: a run
    /// of `run + 1` tiles of `kind` starting at row `y`, weighted ×5 above
    /// `worldSurface` and ×1 below, the boundary row split at
    /// `(int)(worldSurface - y + 1.0)`. `kind == u16::MAX` is the C# `num2 == -1`
    /// (inactive record). A negative `run` is folded exactly as the C# does
    /// (the caller separately clamps the copy count for the fill walk).
    pub fn count_tile_run(&mut self, kind: u16, y: i32, run: i32) {
        if kind == u16::MAX || (kind as usize) >= self.tile_counts.len() {
            return;
        }
        let k = kind as usize;
        if (y as f64) <= self.world_surface {
            if ((y + run) as f64) <= self.world_surface {
                self.tile_counts[k] += (run + 1) * 5;
            } else {
                let num4 = (self.world_surface - y as f64 + 1.0) as i32;
                let num5 = run + 1 - num4;
                self.tile_counts[k] += num4 * 5 + num5;
            }
        } else {
            self.tile_counts[k] += run + 1;
        }
    }

    /// `WorldGen.AddUpAlignmentCounts(bool clearCounts = false)`
    /// (`WorldGen.cs:72008-72052`) — A06-0004: fold the per-tile
    /// `tile_counts` into the running totals — the Hallow/Corrupt/Crimson
    /// `TileID.Sets.*CountCollection` families (`TileID.cs:329/337/347`),
    /// the remix 474→evil / 195→blood swap, and the solid bases
    /// `2 + 477 + 1 + 60 + 53 + 161` plus the three alignment sums, then
    /// `Array.Clear(tileCounts)`.
    pub fn add_up_alignment_counts(&mut self, clear_counts: bool) {
        use crate::tiledata::{
            SET_CORRUPT_COUNT_COLLECTION, SET_CRIMSON_COUNT_COLLECTION,
            SET_HALLOW_COUNT_COLLECTION,
        };
        if clear_counts {
            self.total_good2 = 0;
            self.total_evil2 = 0;
            self.total_blood2 = 0;
            self.total_solid2 = 0;
        }
        let mut num = 0;
        let mut num2 = 0;
        let mut num3 = 0;
        for id in 0..crate::tiledata::TILE_COUNT {
            let n = self.tile_counts[id];
            if n == 0 {
                continue;
            }
            if SET_HALLOW_COUNT_COLLECTION[id] != 0 {
                self.total_good2 += n;
                num += n;
            }
            if SET_CORRUPT_COUNT_COLLECTION[id] != 0 {
                self.total_evil2 += n;
                num2 += n;
            }
            if SET_CRIMSON_COUNT_COLLECTION[id] != 0 {
                self.total_blood2 += n;
                num3 += n;
            }
        }
        if self.seeds.contains(crate::seeds::SeedFlags::REMIX) {
            // `:72038-72046`: remix swaps the surface evil tiles 474/195 in.
            let n = self.tile_counts[474];
            self.total_evil2 += n;
            num2 += n;
            let n = self.tile_counts[195];
            self.total_blood2 += n;
            num3 += n;
        }
        // `:72047-72050`.
        let solid_base = self.tile_counts[2]
            + self.tile_counts[477]
            + self.tile_counts[1]
            + self.tile_counts[60]
            + self.tile_counts[53]
            + self.tile_counts[161];
        self.total_solid2 += solid_base + num + num2 + num3;
        // `:72051`: `Array.Clear(tileCounts, 0, tileCounts.Length)`.
        self.tile_counts.fill(0);
    }

    /// `WorldGen.UpdateWorld`'s census clock (`WorldGen.cs:72280-72293`) —
    /// A06-0004: `totalD++; if (totalD >= 30) { totalD = 0;
    /// CountTiles(totalX); totalX++; if (totalX >= maxTilesX) totalX = 0; }`
    /// on the `Main.netMode != 1` arm (SP and host only). `net_mode == 2`
    /// arms the host `57 Unknown57` broadcast (`:71939-71942`) through
    /// `world_evil_sync_pending` when the `X == 0` share-out ran.
    pub fn count_tiles_tick(&mut self, net_mode: u8) {
        if net_mode == 1 {
            return;
        }
        self.total_d += 1;
        if self.total_d < 30 {
            return;
        }
        self.total_d = 0;
        let x = self.total_x;
        self.count_tiles(x);
        if x == 0 && net_mode == 2 {
            self.world_evil_sync_pending = true;
        }
        self.total_x += 1;
        if self.total_x >= self.width {
            self.total_x = 0;
        }
    }

    /// Recomputes chunk occupancy. Must be called after loading/framing and after any
    /// bulk edit; per-tile edits can call [`World::mark_chunk`].
    pub fn compute_chunks(&mut self) {
        self.chunks_x = (self.width + CHUNK - 1) / CHUNK;
        self.chunks_y = (self.height + CHUNK - 1) / CHUNK;
        self.chunk_has.clear();
        self.chunk_has
            .resize((self.chunks_x as usize) * (self.chunks_y as usize), false);
        let w = self.width as usize;
        for y in 0..self.height {
            let cy = (y / CHUNK) as usize;
            let row = y as usize * w;
            for x in 0..self.width {
                let t = &self.tiles[row + x as usize];
                if t.active() || t.wall != 0 || t.liquid != 0 {
                    self.chunk_has[cy * self.chunks_x as usize + (x / CHUNK) as usize] = true;
                }
            }
        }
    }

    /// Recomputes the first solid tile of one column after a block edit.
    pub fn recompute_column_surface(&mut self, x: i32) {
        use crate::tiledata as td;
        if x < 0 || x >= self.width {
            return;
        }
        let mut top = self.height;
        for y in 0..self.height {
            let t = &self.tiles[self.index(x, y)];
            if t.active()
                && (t.kind as usize) < td::TILE_COUNT
                && td::TILE_SOLID.has(t.kind)
                && t.kind != 192
            {
                top = y;
                break;
            }
        }
        if let Some(slot) = self.column_surface.get_mut(x as usize) {
            *slot = top;
        }
    }

    /// Marks the chunk owning `(x, y)` as occupied (after placing a tile/wall).
    #[inline]
    pub fn mark_chunk(&mut self, x: i32, y: i32) {
        if self.chunks_x == 0 || self.chunks_y == 0 || !self.in_bounds(x, y) {
            return;
        }
        let cx = (x / CHUNK) as usize;
        let cy = (y / CHUNK) as usize;
        self.chunk_has[cy * self.chunks_x as usize + cx] = true;
    }

    /// True when the chunk contains nothing at all (fully empty air).
    #[inline]
    pub fn chunk_has(&self, cx: i32, cy: i32) -> bool {
        if cx < 0 || cy < 0 || cx >= self.chunks_x || cy >= self.chunks_y {
            return false;
        }
        self.chunk_has[(cy as usize) * (self.chunks_x as usize) + cx as usize]
    }

    /// Surface row of a column, falling back to the map bottom outside the world.
    #[inline]
    pub fn surface_of(&self, x: i32) -> i32 {
        if x < 0 || x >= self.width {
            return self.height;
        }
        self.column_surface
            .get(x as usize)
            .copied()
            .unwrap_or(self.height)
    }

    #[inline]
    pub fn index(&self, x: i32, y: i32) -> usize {
        (y as usize) * (self.width as usize) + (x as usize)
    }

    /// Raw extras byte for a tile index (0 when absent).
    #[inline]
    pub fn extras_at(&self, idx: usize) -> u8 {
        self.extras.get(&(idx as u32)).copied().unwrap_or(0)
    }

    /// Seeds the framing reset-roll stream from the world seed (the port's
    /// `genRand` stand-in — vanilla seeds `Main.rand` from the clock on load,
    /// `Main.cs:6461-6463`, so its runtime rolls are not reproducible; the
    /// wiring engine carries the same world-seeded shape). Call once per
    /// generated or loaded world, before any edit can reframe.
    pub fn seed_frame_rng(&mut self) {
        self.frame_rng = crate::unified_random::UnifiedRandom::new(self.seed as i32);
        // S1-F-7b: the placement random-style stream (`TileObject.cs:787`/
        // :819) seeds from the same world seed — a distinct `UnifiedRandom`
        // instance, so its draws never interleave with the framing rolls.
        self.place_rng = crate::unified_random::UnifiedRandom::new(self.seed as i32);
    }

    /// `Tile.frameNumber()` (`Tile.cs:464-470`, `bTileHeader2` bits 4-5).
    #[inline]
    pub fn frame_number(&self, idx: usize) -> u8 {
        self.variants.get(idx).copied().unwrap_or(0) & 0x3
    }

    /// `Tile.frameNumber(byte)` (`Tile.cs:468-470`).
    #[inline]
    pub fn set_frame_number(&mut self, idx: usize, n: u8) {
        // The frame numbers live outside `Tile`, so this setter has to bump
        // the revision the way `tile_mut` does (the caches key on it).
        self.revision = self.revision.wrapping_add(1);
        let slot = self
            .variants
            .get_mut(idx)
            .expect("variants sized with the tile grid");
        *slot = (*slot & !0x3) | (n & 0x3);
    }

    /// `Tile.wallFrameNumber()` (`Tile.cs:472-478`, `bTileHeader2` bits 6-7).
    #[inline]
    pub fn wall_frame_number(&self, idx: usize) -> u8 {
        (self.variants.get(idx).copied().unwrap_or(0) >> 2) & 0x3
    }

    /// `Tile.wallFrameNumber(byte)` (`Tile.cs:476-478`).
    #[inline]
    pub fn set_wall_frame_number(&mut self, idx: usize, n: u8) {
        // The wall frame bytes live outside `Tile`; bump the revision like
        // `tile_mut` so the instance/light caches invalidate (`:315-317`).
        self.revision = self.revision.wrapping_add(1);
        let slot = self
            .variants
            .get_mut(idx)
            .expect("variants sized with the tile grid");
        *slot = (*slot & !0xC) | ((n & 0x3) << 2);
    }

    #[inline]
    pub fn set_extras_at(&mut self, idx: usize, byte: u8) {
        // `Tile.wallColor` / the Echo/Glow coatings ride `extras`, not the
        // `Tile` struct, so this write must bump the revision itself — every
        // other tile mutation does (`:315-317`).
        self.revision = self.revision.wrapping_add(1);
        if byte == 0 {
            self.extras.remove(&(idx as u32));
        } else {
            self.extras.insert(idx as u32, byte);
        }
    }

    /// `Tile.wallColor()` (`Tile.cs:335-343`, `bTileHeader & 0x1F`).
    #[inline]
    pub fn wall_paint(&self, x: i32, y: i32) -> u8 {
        if !self.in_bounds(x, y) {
            return 0;
        }
        self.extras_at(self.index(x, y)) & 0x1f
    }

    #[inline]
    pub fn set_wall_paint(&mut self, x: i32, y: i32, paint: u8) {
        if !self.in_bounds(x, y) {
            return;
        }
        let idx = self.index(x, y);
        let b = self.extras_at(idx);
        self.set_extras_at(idx, (b & !0x1f) | (paint & 0x1f));
    }

    /// `Tile.invisibleBlock()` (`Tile.cs:528-531`, Echo coating).
    #[inline]
    pub fn invisible_block(&self, x: i32, y: i32) -> bool {
        if !self.in_bounds(x, y) {
            return false;
        }
        self.extras_at(self.index(x, y)) & 0x20 != 0
    }

    #[inline]
    pub fn set_invisible_block(&mut self, x: i32, y: i32, on: bool) {
        if !self.in_bounds(x, y) {
            return;
        }
        let idx = self.index(x, y);
        let b = self.extras_at(idx);
        self.set_extras_at(idx, if on { b | 0x20 } else { b & !0x20 });
    }

    /// `Tile.invisibleWall()` (`Tile.cs:545-548`, Echo coating).
    #[inline]
    pub fn invisible_wall(&self, x: i32, y: i32) -> bool {
        if !self.in_bounds(x, y) {
            return false;
        }
        self.extras_at(self.index(x, y)) & 0x40 != 0
    }

    #[inline]
    pub fn set_invisible_wall(&mut self, x: i32, y: i32, on: bool) {
        if !self.in_bounds(x, y) {
            return;
        }
        let idx = self.index(x, y);
        let b = self.extras_at(idx);
        self.set_extras_at(idx, if on { b | 0x40 } else { b & !0x40 });
    }

    /// `Tile.fullbrightWall()` (`Tile.cs:718-721`, Glow coating).
    #[inline]
    pub fn fullbright_wall(&self, x: i32, y: i32) -> bool {
        if !self.in_bounds(x, y) {
            return false;
        }
        self.extras_at(self.index(x, y)) & 0x80 != 0
    }

    #[inline]
    pub fn set_fullbright_wall(&mut self, x: i32, y: i32, on: bool) {
        if !self.in_bounds(x, y) {
            return;
        }
        let idx = self.index(x, y);
        let b = self.extras_at(idx);
        self.set_extras_at(idx, if on { b | 0x80 } else { b & !0x80 });
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }

    #[inline]
    pub fn tile(&self, x: i32, y: i32) -> Option<&Tile> {
        if self.in_bounds(x, y) {
            Some(&self.tiles[self.index(x, y)])
        } else {
            None
        }
    }

    /// Live `Main.tileSolid[kind]` for the worldgen pass loop / runtime
    /// (`A06-0015`): the static `TILE_SOLID` boot table plus the live slots the
    /// C# passes poke (`WorldGen.cs:11511,15800,16223,16303,16335,16706-16709,
    /// 16716,16796-16797,16871,16958,17090-17093,17234-17237,17495-17498,
    /// 17531-17535,17827-17837,18011-18119,18555-18570,18923-18936,19608-19619,
    /// 21039-21076,21419-21484,21703-22337`). Kind 379 also rides the live
    /// `tile_solid_379` slot (the entity window of `Main.cs:18033`/`:18079`,
    /// `A06-0023`); the worldgen passes still carry their own pass-local
    /// `bubble_solid` and exclude 379 explicitly inside its false windows.
    #[inline]
    pub fn tile_solid_live(&self, kind: u16) -> bool {
        match kind {
            10 => self.tile_solid_10,
            56 => self.tile_solid_56,
            137 => self.tile_solid_137,
            162 => self.tile_solid_162,
            190 => self.tile_solid_190,
            191 => self.tile_solid_191,
            192 => self.tile_solid_192,
            225 => self.tile_solid_225,
            226 => self.tile_solid_226,
            229 => self.tile_solid_229,
            232 => self.tile_solid_232,
            379 => self.tile_solid_379,
            481..=483 => self.tile_solid_481,
            484 => self.tile_solid_484,
            659 => self.tile_solid_659,
            _ => crate::tiledata::TILE_SOLID.has(kind),
        }
    }

    /// `WorldGen.RestoreTemporaryStateChanges` (`WorldGen.cs:22709-22715`):
    /// every boot-solid kind the pass loop poked is restored after
    /// `GenerateWorld` (the port's `tile_solid_*` slots all boot true).
    pub fn restore_tile_solid_boot(&mut self) {
        self.tile_solid_484 = true;
        self.tile_solid_225 = true;
        self.tile_solid_162 = true;
        self.tile_solid_190 = true;
        self.tile_solid_192 = true;
        self.tile_solid_10 = true;
        self.tile_solid_191 = true;
        self.tile_solid_137 = true;
        self.tile_solid_659 = true;
        self.tile_solid_226 = true;
        self.tile_solid_229 = true;
        self.tile_solid_232 = true;
        self.tile_solid_56 = true;
        self.tile_solid_481 = true;
        self.tile_solid_379 = true;
    }

    #[inline]
    /// `tile.active()` at a coordinate (false out of bounds).
    pub fn tile_active(&self, x: i32, y: i32) -> bool {
        self.tile(x, y).is_some_and(|t| t.active())
    }

    /// `tile.frameX` at a coordinate (0 out of bounds).
    pub fn tile_frame_x(&self, x: i32, y: i32) -> i32 {
        self.tile(x, y).map(|t| t.frame_x as i32).unwrap_or(0)
    }

    /// `tile.frameY` at a coordinate (0 out of bounds).
    pub fn tile_frame_y(&self, x: i32, y: i32) -> i32 {
        self.tile(x, y).map(|t| t.frame_y as i32).unwrap_or(0)
    }

    pub fn set_tile_frame_x(&mut self, x: i32, y: i32, v: i32) {
        if let Some(t) = self.tile_mut(x, y) {
            t.frame_x = v as i16;
        }
    }

    pub fn set_tile_frame_y(&mut self, x: i32, y: i32, v: i32) {
        if let Some(t) = self.tile_mut(x, y) {
            t.frame_y = v as i16;
        }
    }

    /// Sets the tile's kind to `other` when it differs (no `expected` guard —
    /// the caller picks the 421/422 target and applies the actuator gate,
    /// `Wiring.cs:1017-1031`).
    pub fn swap_tile_kind(&mut self, x: i32, y: i32, other: u16) {
        if let Some(t) = self.tile_mut(x, y) {
            if t.kind != other {
                t.kind = other;
            }
        }
    }

    pub fn tile_mut(&mut self, x: i32, y: i32) -> Option<&mut Tile> {
        if self.in_bounds(x, y) {
            let i = self.index(x, y);
            self.revision = self.revision.wrapping_add(1);
            Some(&mut self.tiles[i])
        } else {
            None
        }
    }

    #[inline]
    pub fn is_active(&self, x: i32, y: i32) -> bool {
        self.tile(x, y).is_some_and(|t| t.active())
    }

    pub fn memory_bytes(&self) -> usize {
        self.tiles.len() * std::mem::size_of::<Tile>()
    }
}

/// `WorldGen.setBG` cases 1/2/3/4/5/8 (`WorldGen.cs:7235-7274`, `7276-7316`,
/// `7317-7423`, `7424-7459`, `7460-7500`, `7578-7608`): the three
/// `Background_<id>` texture ids for a surface style, `-1` meaning "this
/// layer is not drawn".
///
/// `bg` is the `setBG` slot: 1 corrupt, 2 jungle, 3 snow, 4 hallow, 5 crimson,
/// 8 mushroom. The other slots (forest tree sets, desert, ocean, underworld)
/// have their own tables and are not covered here.
pub fn surface_bg_texture_ids(bg: i32, style: i32) -> Option<[i32; 3]> {
    Some(match bg {
        1 => match style {
            1 => [56, 57, 58],
            2 => [211, 212, 213],
            3 => [225, 226, 227],
            4 => [240, 241, 242],
            51 => [324, 323, 322],
            52 => [324, 226, 322],
            _ => [12, 13, 14],
        },
        2 => match style {
            1 => [59, 60, 61],
            2 => [222, 223, 224],
            3 => [237, 238, 239],
            4 => [284, 285, 286],
            5 => [271, 272, 273],
            6 => [302, 301, 300],
            _ => [15, 16, 17],
        },
        // `WorldGen.cs:7317-7423` — case 3. The `default:` arm resets the
        // mountains to 35/36 first (`:7319-7320`); every listed style below
        // overrides them. Styles 8 (`:7417-7421`) leaves the mountains alone.
        3 => match style {
            1 => [97, 96, 95],
            2 | 3 | 4 => [-1, -1, -1],
            21 | 31 | 41 => [95, 96, 97],
            22 | 32 | 42 => [37, 38, 39],
            5 => [258, 259, 260],
            6 => [263, 264, 265],
            7 => [267, 266, 268],
            8 => [299, 298, -1],
            _ => [37, 38, 39],
        },
        4 => match style {
            1 => [102, 103, 104],
            2 => [219, 220, 221],
            3 => [243, 244, 245],
            4 => [-1, 261, 262],
            5 => [327, 326, 325],
            _ => [29, 30, 31],
        },
        5 => match style {
            1 => [105, 106, 107],
            2 => [174, -1, 175],
            3 => [214, 215, 216],
            4 => [-1, 229, 230],
            5 => [255, 256, 257],
            6 => [339, 338, 337],
            _ => [43, 44, 45],
        },
        8 => match style {
            1 => [231, 232, 233],
            2 => [234, 235, 236],
            3 => [287, 288, 289],
            4 => [321, 320, 319],
            _ => [46, 47, 48],
        },
        _ => return None,
    })
}

/// `WorldGen.setBG` case 3's mountain pair (`WorldGen.cs:7319-7320` reset to
/// 35/36 before the style switch, then the per-style overrides):
/// `Main.snowMntBG[0]` (far, Step1) and `[1]` (near, Step2).
pub fn snow_mountain_texture_ids(style: i32) -> [i32; 2] {
    match style {
        2 | 21 | 22 => [98, 99],
        3 | 31 | 32 => [98, 100],
        4 | 41 | 42 => [98, 101],
        5 | 6 => [-1, -1],
        7 => [269, 270],
        _ => [35, 36],
    }
}

/// `WorldGen.setBG` case 6 (`WorldGen.cs:7501-7546`): the four
/// `Main.desertBackgroundSet` variants, in the C# field order
/// (`DataStructures/BackgroundVariantSet.cs:5-11`) — Pure, Corrupt, Crimson,
/// Hallow. Each row is a `BackgroundVariant` triple (far, middle, near);
/// `-1` layers are skipped by `DrawSurfaceBG_Desert`.
pub fn desert_bg_set(style: i32) -> [[i32; 3]; 4] {
    let cleared = [-1, -1, -1];
    match style {
        1 => [[108, 109, -1], cleared, cleared, cleared],
        2 => [[207, 208, -1], cleared, cleared, cleared],
        3 => [[217, 218, -1], cleared, cleared, cleared],
        4 => [[248, 249, 250], cleared, cleared, cleared],
        51 => [
            [306, 303, -1],
            [310, 307, -1],
            [318, 315, -1],
            [314, 311, -1],
        ],
        52 => [
            [306, 304, -1],
            [310, 308, -1],
            [318, 316, -1],
            [314, 312, -1],
        ],
        53 => [
            [306, 305, -1],
            [310, 309, -1],
            [318, 317, -1],
            [314, 313, -1],
        ],
        _ => [[21, 20, -1], cleared, cleared, cleared],
    }
}

/// `BackgroundVariant.HasAny` (`DataStructures/BackgroundVariant.cs:9-19`):
/// any of the three layers set.
pub fn desert_variant_has_any(v: [i32; 3]) -> bool {
    v[0] != -1 || v[1] != -1 || v[2] != -1
}

/// `WorldGen.setBG` case 7 (`WorldGen.cs:7548-7576`): `Main.oceanBG`, a single
/// far-layer texture id drawn by `DrawSurfaceBG_BackMountainsStep2`.
pub fn ocean_bg_texture_id(style: i32) -> i32 {
    match style {
        1 => 110,
        2 => 111,
        3 => 209,
        4 => 210,
        5 => 283,
        6 => 332,
        7 => 340,
        _ => 28,
    }
}

impl World {
    /// `WorldGen.SetForestBGSet(style, mountainSet, treeSet)`
    /// (`WorldGen.cs:7639-7768`): the two hill ids (`Main.treeMntBGSetN`)
    /// and three tree-line ids (`Main.treeBGSetN`) of one forest style.
    /// Both sets start at `[7, 8]`; the switch replaces them per style.
    /// `-1` is a layer the C# never draws.
    pub fn forest_bg_set(style: i32) -> ([i32; 2], [i32; 3]) {
        let mut mnt = [7, 8];
        let tree = match style {
            1 => [50, 51, 52],
            2 => [53, 54, 55],
            3 => {
                mnt[1] = 90;
                [91, -1, 92]
            }
            31 => {
                mnt[1] = 90;
                [91, -1, 11]
            }
            4 => {
                mnt = [93, 94];
                [-1, -1, -1]
            }
            5 => {
                mnt = [93, 94];
                [-1, -1, 55]
            }
            51 => {
                mnt = [93, 94];
                [-1, -1, 11]
            }
            6 => {
                mnt = [171, 172];
                [173, -1, -1]
            }
            7 => {
                mnt = [176, 177];
                [178, -1, -1]
            }
            71 => {
                mnt = [176, 177];
                [178, -1, 11]
            }
            72 => {
                mnt = [176, 177];
                [178, -1, 52]
            }
            73 => {
                mnt = [176, 177];
                [178, -1, 55]
            }
            8 => {
                mnt = [179, 180];
                [184, -1, -1]
            }
            9 => {
                mnt = [277, 278];
                [279, -1, -1]
            }
            10 => {
                mnt = [280, 281];
                [282, -1, -1]
            }
            11 => {
                mnt[1] = 331;
                [330, 329, 328]
            }
            12 => {
                mnt[1] = 336;
                [335, 334, 333]
            }
            13 => {
                mnt[1] = -1;
                [343, 342, 341]
            }
            _ => [9, 10, 11],
        };
        (mnt, tree)
    }

    /// The forest set of `setBG` slot `n` (0/1/2/3 ↔ `treeBG1..4`, i.e.
    /// `setBG(0/10/11/12)`): `(hill ids, tree ids)` for this world's style.
    pub fn forest_bg(&self, n: usize) -> ([i32; 2], [i32; 3]) {
        Self::forest_bg_set(self.forest_bg_styles[n] as i32)
    }

    /// `WorldGen.setBG(bg, style)` for the style slots the port owns
    /// (`WorldGen.cs:7235-7274`, `7276-7316`, `7317-7423`, `7424-7459`,
    /// `7460-7500`, `7501-7546`, `7548-7576`, `7578-7608`, `7609-7635`, and the
    /// forest `SetForestBGSet` slots 0/10/11/12 `:7639-7768`). The forest slots
    /// store the style byte — the `SetForestBGSet` draw-side table above
    /// ([`World::forest_bg_set`], W4-g70) expands them.
    /// Unknown slots are ignored — their tables are unported.
    pub fn set_surface_bg_style(&mut self, bg: i32, style: i32) {
        let style = style as u8;
        match bg {
            0 => self.forest_bg_styles[0] = style,
            1 => self.corrupt_bg_style = style,
            2 => self.jungle_bg_style = style,
            3 => self.snow_bg_style = style,
            4 => self.hallow_bg_style = style,
            5 => self.crimson_bg_style = style,
            6 => self.desert_bg_style = style,
            7 => self.ocean_bg_style = style,
            8 => self.mushroom_bg_style = style,
            9 => self.underworld_bg_style = style,
            10 => self.forest_bg_styles[1] = style,
            11 => self.forest_bg_styles[2] = style,
            12 => self.forest_bg_styles[3] = style,
            _ => {}
        }
    }

    /// The runtime `setBG` style this world renders with: the persisted byte,
    /// or 0 when the atlas-overflow guard reverted the slot for this world
    /// (`bg_atlas_revert`). The persisted `*_bg_style` fields are never
    /// touched by the guard, so saves keep the real styles.
    pub fn surface_bg_style(&self, slot: i32) -> u8 {
        if (1..=8).contains(&slot) && self.bg_atlas_revert & (1 << (slot - 1)) != 0 {
            return 0;
        }
        match slot {
            1 => self.corrupt_bg_style,
            2 => self.jungle_bg_style,
            3 => self.snow_bg_style,
            4 => self.hallow_bg_style,
            5 => self.crimson_bg_style,
            6 => self.desert_bg_style,
            7 => self.ocean_bg_style,
            8 => self.mushroom_bg_style,
            _ => 0,
        }
    }

    /// Applies the atlas-overflow guard's slot-0 revert to the render lookups
    /// only (never the persisted style bytes).
    pub fn revert_surface_bg_for_atlas(&mut self, slots: &[i32]) {
        for &slot in slots {
            if (1..=8).contains(&slot) {
                self.bg_atlas_revert |= 1 << (slot - 1);
            }
        }
    }

    /// The three `Background_<id>` textures of the corrupt surface style
    /// (`WorldGen.setBG` case 1).
    pub fn corrupt_bg(&self) -> [i32; 3] {
        surface_bg_texture_ids(1, self.surface_bg_style(1) as i32).unwrap()
    }
    pub fn jungle_bg(&self) -> [i32; 3] {
        surface_bg_texture_ids(2, self.surface_bg_style(2) as i32).unwrap()
    }
    pub fn hallow_bg(&self) -> [i32; 3] {
        surface_bg_texture_ids(4, self.surface_bg_style(4) as i32).unwrap()
    }
    pub fn crimson_bg(&self) -> [i32; 3] {
        surface_bg_texture_ids(5, self.surface_bg_style(5) as i32).unwrap()
    }
    pub fn mushroom_bg(&self) -> [i32; 3] {
        surface_bg_texture_ids(8, self.surface_bg_style(8) as i32).unwrap()
    }
    /// The three pine-line textures of the snow surface style
    /// (`WorldGen.setBG` case 3).
    pub fn snow_bg(&self) -> [i32; 3] {
        surface_bg_texture_ids(3, self.surface_bg_style(3) as i32).unwrap()
    }
    /// The snow far/near mountain pair (`Main.snowMntBG`).
    pub fn snow_mountains(&self) -> [i32; 2] {
        snow_mountain_texture_ids(self.surface_bg_style(3) as i32)
    }
    /// The four desert variants (`Main.desertBackgroundSet`): Pure, Corrupt,
    /// Crimson, Hallow.
    pub fn desert_bg_set(&self) -> [[i32; 3]; 4] {
        desert_bg_set(self.surface_bg_style(6) as i32)
    }
    /// `Main.oceanBG` for this world's ocean style.
    pub fn ocean_bg(&self) -> i32 {
        ocean_bg_texture_id(self.surface_bg_style(7) as i32)
    }
}

#[cfg(test)]
mod tests {
    /// W4-f28 salvage (research/128 §4.2): `DD2Event.DownedInvasionAnyDifficulty`
    /// (`DD2Event.cs:89-99`) is T1 ‖ T2 ‖ T3 — each single tier satisfies it,
    /// and the `dd2_won` sentinel (the CURRENT invasion's win) never feeds it.
    #[test]
    fn w4_f28_the_dd2_any_getter_is_the_three_tier_disjunction() {
        let mut w = World::new("t".into(), 40, 40);
        assert!(!w.downed_dd2_any());
        for tier in 0..3 {
            let mut w = World::new("t".into(), 40, 40);
            match tier {
                0 => w.dd2_downed_t1 = true,
                1 => w.dd2_downed_t2 = true,
                _ => w.dd2_downed_t3 = true,
            }
            assert!(w.downed_dd2_any(), "tier {tier} alone satisfies the getter");
        }
        // A won CURRENT invasion with no tier latch is NOT the getter's
        // input (`dd2_won` latches at DD2Event.cs:483 and resets on start).
        w.dd2_won = true;
        assert!(!w.downed_dd2_any());
    }

    /// W4-g51 id-136: `NPC.SetWorldSpecificMonstersByWorldID`
    /// (`NPC.cs:18146-18178`) — the two rows carry DISTINCT bands, every
    /// cell lands in its band's range, and the roll is a pure function of
    /// the world id (the same id replays the same grid).
    #[test]
    fn w4_g51_the_cavern_grid_rolls_two_distinct_bands_from_the_world_id() {
        for id in [0i32, 1, 7, 4242, 0x1234_5678, -3] {
            let mut w = super::World::new("t".into(), 8, 8);
            w.world_id = id;
            w.set_world_specific_monsters();
            let band = |t: i32| match t {
                494..=495 => 0,
                496..=497 => 1,
                498..=506 => 2,
                _ => panic!("cell {t} outside every band range"),
            };
            let b0 = band(w.cavern_monster_type[0][0]);
            let b1 = band(w.cavern_monster_type[1][0]);
            assert_ne!(b0, b1, "id {id}: the two rows must differ");
            for row in 0..2 {
                for col in 0..3 {
                    assert_eq!(
                        band(w.cavern_monster_type[row][col]),
                        if row == 0 { b0 } else { b1 },
                        "id {id}: row {row} stays in its band"
                    );
                }
            }
            let mut again = super::World::new("t".into(), 8, 8);
            again.world_id = id;
            again.set_world_specific_monsters();
            assert_eq!(
                again.cavern_monster_type, w.cavern_monster_type,
                "id {id}: the roll replays"
            );
        }
    }

    /// W4-g67 (folded `f8c4b659`) — `Skyblock.ScanTiles`/`Calculate`'s lowTiles
    /// arm (`WorldGen.cs:3163-3171`; ScanTiles `:3191-3218`, Calculate
    /// `:3102-3189`): the 40-margin interior active
    /// count over `maxTilesX*maxTilesY`, `< 0.1` AND the skyblock seed.
    /// WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_g67_skyblock_low_tiles_census() {
        // 100×100 world: interior [40,60)×[40,60) = 400 cells, num = 10000.
        let mut w = super::World::new("sky".into(), 100, 100);
        w.seeds |= crate::seeds::SeedFlags::SKYBLOCK;
        // Empty interior → 0/10000 = 0 < 0.1 → lowTiles on a skyblock world.
        w.scan_skyblock_low_tiles();
        assert!(w.skyblock_low_tiles, "empty skyblock interior is low-tiles");
        // The margin is excluded: a tile at x=39 (outside) never counts.
        let i = w.index(39, 50);
        w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
        w.scan_skyblock_low_tiles();
        assert!(w.skyblock_low_tiles, "the 40-margin band is not scanned");
        // A 200×200 world: interior 120×120 = 14400 cells, num = 40000, so the
        // 0.1 cut is 4000 active cells. Fill the interior whole → 0.36 ≥ 0.1.
        let mut big = super::World::new("sky".into(), 200, 200);
        big.seeds |= crate::seeds::SeedFlags::SKYBLOCK;
        for y in 40..160 {
            for x in 40..160 {
                let i = big.index(x, y);
                big.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            }
        }
        // 14400/40000 = 0.36 ≥ 0.1 → not low-tiles even on skyblock.
        big.scan_skyblock_low_tiles();
        assert!(!big.skyblock_low_tiles, "a dense interior is not low-tiles");
        // Exactly at the cut: 4000 active cells / 40000 = 0.1 → NOT < 0.1.
        // Row-major fill: cell k sits at (40 + k%120, 40 + k/120).
        let mut edge = super::World::new("sky".into(), 200, 200);
        edge.seeds |= crate::seeds::SeedFlags::SKYBLOCK;
        let mut placed = 0;
        'outer: for y in 40..160 {
            for x in 40..160 {
                let i = edge.index(x, y);
                edge.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
                placed += 1;
                if placed == 4000 {
                    break 'outer;
                }
            }
        }
        edge.scan_skyblock_low_tiles();
        assert!(!edge.skyblock_low_tiles, "0.1 exactly is not < 0.1");
        // 3999 cells → 0.099975 < 0.1 → low-tiles. Clear the LAST placed cell
        // (index 3999 in the row-major fill above).
        let i = edge.index(40 + (3999 % 120), 40 + (3999 / 120));
        edge.tiles[i].flags &= !crate::tile::FLAG_ACTIVE;
        edge.scan_skyblock_low_tiles();
        assert!(edge.skyblock_low_tiles, "just under the cut is low-tiles");
        // A NON-skyblock world with an empty interior stays false (the
        // `&& Main.skyblockWorld` term, `:3168`).
        let mut classic = super::World::new("classic".into(), 100, 100);
        classic.scan_skyblock_low_tiles();
        assert!(!classic.skyblock_low_tiles, "classic worlds never low-tiles");
    }

    /// A06-0004 — `WorldGen.CountTiles` / `AddUpAlignmentCounts` and the
    /// `UpdateWorld` 30-tick column clock (`WorldGen.cs:71916-72052,72080,
    /// 72280-72293`), plus the load-time `tileCounts` fold
    /// (`WorldFile.cs:2719-2747`). WRITTEN NOT RUN (code-only).
    #[test]
    fn a06_0004_count_tiles_census_fills_dryad_bytes() {
        fn put(w: &mut super::World, x: i32, y: i32, kind: u16) {
            let i = w.index(x, y);
            w.tiles[i].kind = kind;
            w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
        }

        // 8×120 world, surface 60 → band 1 = y 40..61 (weight 5),
        // band 2 = y 61..80 (weight 1).
        let mut w = super::World::new("census".into(), 8, 120);
        w.world_surface = 60.0;
        // Column 0: y 40..60 dirt (2) → 20×5 = 100; y 61..80 corrupt grass
        // (23) → 19×1 = 19.
        for y in 40..60 {
            put(&mut w, 0, y, 2);
        }
        for y in 61..80 {
            put(&mut w, 0, y, 23);
        }
        // Column 1: y 45..55 crimson (199) → 10×5 = 50;
        // y 62..72 hallow (109) → 10×1 = 10.
        for y in 45..55 {
            put(&mut w, 1, y, 199);
        }
        for y in 62..72 {
            put(&mut w, 1, y, 109);
        }

        // 29 ticks: nothing scanned yet.
        for _ in 0..29 {
            w.count_tiles_tick(0);
        }
        assert_eq!((w.total_d, w.total_x), (29, 0));
        // 30th tick: column 0 folded into the sweep totals, table cleared,
        // published bytes untouched until the X == 0 wrap call.
        w.count_tiles_tick(0);
        assert_eq!((w.total_d, w.total_x), (0, 1));
        assert_eq!(
            (w.total_good2, w.total_evil2, w.total_blood2, w.total_solid2),
            (0, 19, 0, 119)
        );
        assert!(
            w.tile_counts.iter().all(|&c| c == 0),
            "AddUpAlignmentCounts clears tileCounts"
        );
        assert_eq!((w.t_good, w.t_evil, w.t_blood), (0, 0, 0));

        // 30th..60th tick: column 1 (crimson above the surface, hallow below).
        for _ in 0..30 {
            w.count_tiles_tick(0);
        }
        assert_eq!(
            (
                w.total_x,
                w.total_good2,
                w.total_evil2,
                w.total_blood2,
                w.total_solid2
            ),
            (2, 10, 19, 50, 179)
        );

        // Columns 2..7 are empty: 6×30 ticks wrap totalX to 0; the publish
        // only happens on the NEXT CountTiles(0).
        for _ in 0..(6 * 30) {
            w.count_tiles_tick(0);
        }
        assert_eq!(w.total_x, 0);
        assert_eq!((w.t_good, w.t_evil, w.t_blood), (0, 0, 0));
        // The wrap call publishes the completed sweep:
        // good 10/179 = 5.59 → 6, evil 19/179 = 10.61 → 11,
        // blood 50/179 = 27.93 → 28; totals restart, column 0 re-counts.
        for _ in 0..30 {
            w.count_tiles_tick(0);
        }
        assert_eq!(w.total_x, 1);
        assert_eq!((w.t_good, w.t_evil, w.t_blood), (6, 11, 28));
        assert_eq!(w.total_solid2, 119);
        assert_eq!(w.total_evil2, 19);

        // A client (`netMode == 1`) never ticks the census.
        let mut client = super::World::new("client".into(), 8, 120);
        client.world_surface = 60.0;
        for _ in 0..300 {
            client.count_tiles_tick(1);
        }
        assert_eq!((client.total_d, client.total_x), (0, 0));
        assert_eq!(client.total_solid2, 0);

        // `Math.Round` is banker's rounding and the nonzero-total floor is 1:
        // 5/200 = 2.5 → 2 (not 3), 3/200 = 1.5 → 2, 1/200 = 0.5 → 0 → floor 1.
        let mut r = super::World::new("round".into(), 4, 40);
        r.total_good2 = 5;
        r.total_evil2 = 3;
        r.total_blood2 = 1;
        r.total_solid2 = 200;
        r.count_tiles(0);
        assert_eq!((r.t_good, r.t_evil, r.t_blood), (2, 2, 1));

        // Load-time fold (`WorldFile.cs:2719-2747`): a run straddling
        // worldSurface splits at `(int)(worldSurface - y + 1.0)`.
        let mut l = super::World::new("load".into(), 4, 120);
        l.world_surface = 50.5;
        l.count_tile_run(23, 49, 2); // rows 49..=51: 2 rows ×5 + 1 row ×1 = 11
        l.count_tile_run(109, 51, 0); // one hallow tile below the surface
        l.add_up_alignment_counts(true);
        assert_eq!((l.total_good2, l.total_evil2, l.total_solid2), (1, 11, 12));
        l.count_tiles(0);
        assert_eq!((l.t_good, l.t_evil, l.t_blood), (8, 92, 0));

        // Host (`netMode == 2`): the X == 0 recount arms the 57 broadcast;
        // the first sweep converts the seed totals on the next wrap.
        let mut host = super::World::new("host".into(), 1, 120);
        host.world_surface = 60.0;
        put(&mut host, 0, 61, 23);
        for _ in 0..30 {
            host.count_tiles_tick(2);
        }
        assert!(host.world_evil_sync_pending, "host recount arms SendData(57)");
        assert_eq!((host.t_good, host.t_evil, host.t_blood), (0, 0, 0));
        host.world_evil_sync_pending = false;
        for _ in 0..30 {
            host.count_tiles_tick(2);
        }
        assert_eq!((host.t_good, host.t_evil, host.t_blood), (0, 100, 0));
        assert!(host.world_evil_sync_pending);
        // Single-player runs the same census but never arms a packet.
        let mut sp = super::World::new("sp".into(), 1, 120);
        sp.world_surface = 60.0;
        put(&mut sp, 0, 61, 23);
        for _ in 0..60 {
            sp.count_tiles_tick(0);
        }
        assert_eq!((sp.t_good, sp.t_evil, sp.t_blood), (0, 100, 0));
        assert!(!sp.world_evil_sync_pending);
    }

    /// I6-2 — `Skyblock.Calculate`'s no* ledgers (`WorldGen.cs:3102-3189`
    /// — the 58/404/12 checks at `:3127-3138`) now land on the runtime
    /// `World`: an active tile 26/226/58/404/12/77/133, a `Main.tileDungeon`
    /// brick (`:3115-3118`) or a `Main.wallDungeon` wall (`:3153-3156`) in the
    /// 40-margin interior clears its ledger.
    #[test]
    fn i6_2_the_skyblock_no_ledgers_track_their_tiles() {
        let mut w = super::World::new("sky".into(), 100, 100);
        w.seeds |= crate::seeds::SeedFlags::SKYBLOCK;
        // Empty interior → all no* flags set (tile 26 included: noAltars).
        w.scan_skyblock_low_tiles();
        assert!(w.skyblock_no_altars, "no altars (26)");
        assert!(w.skyblock_no_hellstone, "no hellstone (58)");
        assert!(w.skyblock_no_fossils, "no fossils (404)");
        assert!(w.skyblock_no_life_crystals, "no life crystals (12)");
        assert!(w.skyblock_no_dungeon, "no dungeon tiles/walls");
        assert!(w.skyblock_no_temple, "no temple tiles/wall 87");
        assert!(w.skyblock_no_hellforge, "no hellforge (77/133)");
        // Place one of each inside the interior and re-scan.
        for (x, kind) in [
            (50, 58u16),
            (51, 404),
            (52, 12),
            (53, 26),
            (54, 41),
            (55, 226),
            (56, 77),
            (57, 133),
        ] {
            let i = w.index(x, 50);
            w.tiles[i].kind = kind;
            w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
        }
        w.scan_skyblock_low_tiles();
        assert!(!w.skyblock_no_altars, "the 26 tile clears it");
        assert!(!w.skyblock_no_hellstone, "the 58 tile clears it");
        assert!(!w.skyblock_no_fossils, "the 404 tile clears it");
        assert!(!w.skyblock_no_life_crystals, "the 12 tile clears it");
        assert!(!w.skyblock_no_dungeon, "the 41 dungeon brick clears it");
        assert!(!w.skyblock_no_temple, "the 226 tile clears it");
        assert!(!w.skyblock_no_hellforge, "the 77/133 tile clears it");
        // The 40-margin band is excluded: a hellstone tile at x=39 does not
        // clear the ledger.
        let mut margin = super::World::new("sky".into(), 100, 100);
        margin.seeds |= crate::seeds::SeedFlags::SKYBLOCK;
        let i = margin.index(39, 50);
        margin.tiles[i].kind = 58;
        margin.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
        margin.scan_skyblock_low_tiles();
        assert!(margin.skyblock_no_hellstone, "the margin is not scanned");
    }

    /// Audit c29913/c29914 — the `hasWall` census (`WorldGen.cs:3214`) and
    /// the `noDungeon` anchor reset (`WorldGen.cs:3180-3184`): a dungeon wall
    /// or temple wall 87 in the interior clears its ledger (the wall arm runs
    /// for every cell, active or not), and only a dungeon-free rescan resets
    /// `dungeon_x`/`dungeon_y` to the C# `-1` sentinel.
    #[test]
    fn c29913_skyblock_has_wall_census_and_no_dungeon_anchor_reset() {
        let mut w = super::World::new("sky".into(), 100, 100);
        w.seeds |= crate::seeds::SeedFlags::SKYBLOCK;
        w.dungeon_x = 50;
        w.dungeon_y = 60;
        // An inactive cell carrying dungeon wall 7 keeps noDungeon false.
        let wi = w.index(45, 45);
        w.tiles[wi].wall = 7;
        w.scan_skyblock_low_tiles();
        assert!(!w.skyblock_no_dungeon, "wall 7 is a Main.wallDungeon wall");
        assert_eq!((w.dungeon_x, w.dungeon_y), (50, 60), "dungeon present keeps the anchor");
        // Inactive cells: temple wall 87 and a second dungeon wall 99.
        let ti = w.index(46, 45);
        w.tiles[ti].wall = 87;
        let di = w.index(46, 46);
        w.tiles[di].wall = 99;
        w.scan_skyblock_low_tiles();
        assert!(!w.skyblock_no_temple, "wall 87 clears noTemple");
        assert!(!w.skyblock_no_dungeon, "wall 99 is a dungeon wall");
        // Clear every dungeon wall: noDungeon re-arms and resets the anchor.
        w.tiles[wi].wall = 0;
        w.tiles[di].wall = 0;
        w.scan_skyblock_low_tiles();
        assert!(w.skyblock_no_dungeon);
        assert_eq!(
            (w.dungeon_x, w.dungeon_y),
            (-1, -1),
            "noDungeon clears dungeonX/dungeonY (`WorldGen.cs:3180-3184`)"
        );
    }

    /// A06-0060 — `Skyblock.Calculate`'s `lowTiles` flip arms the host
    /// `NetMessage.SendData(7)` (`WorldGen.cs:3166-3170,3185-3188`), and the
    /// `CountTiles` sweep tail (`:72002-72005`) re-derives the ledgers over
    /// every swept column `0..maxTilesX-1` (not only the `ScanTiles` interior).
    #[test]
    fn a06_0060_skyblock_low_tiles_flip_arms_world_info_sync() {
        let mut w = super::World::new("sky".into(), 200, 200);
        w.seeds |= crate::seeds::SeedFlags::SKYBLOCK;
        w.world_surface = 100.0;
        // Empty interior: lowTiles false -> true flips and arms SendData(7).
        w.scan_skyblock_low_tiles();
        assert!(w.skyblock_low_tiles);
        assert!(w.world_info_sync_pending, "lowTiles false -> true arms the 7 re-push");
        // No flip -> no packet.
        w.world_info_sync_pending = false;
        w.scan_skyblock_low_tiles();
        assert!(w.skyblock_low_tiles);
        assert!(!w.world_info_sync_pending, "an unchanged lowTiles sends nothing");
        // 4000 active cells of num = 200*200 = 40000: fraction 0.1, not < 0.1,
        // so lowTiles flips true -> false.
        let mut placed = 0;
        'fill: for y in 40..160 {
            for x in 40..160 {
                let i = w.index(x, y);
                w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
                placed += 1;
                if placed == 4000 {
                    break 'fill;
                }
            }
        }
        w.scan_skyblock_low_tiles();
        assert!(!w.skyblock_low_tiles, "0.1 exactly is not < 0.1");
        assert!(w.world_info_sync_pending, "lowTiles true -> false arms the 7 re-push");
        w.world_info_sync_pending = false;
        w.scan_skyblock_low_tiles();
        assert!(!w.skyblock_low_tiles);
        assert!(!w.world_info_sync_pending);
        // `CountTiles` sweep tail (`X == width - 1`): an altar at x=5 (outside
        // the 40-margin ScanTiles interior) sits in the swept columns
        // (0..width, rows 40..height-40), so Calculate clears noAltars.
        let mut sweep = super::World::new("sweep".into(), 100, 100);
        sweep.seeds |= crate::seeds::SeedFlags::SKYBLOCK;
        sweep.world_surface = 50.0;
        let i = sweep.index(5, 50);
        sweep.tiles[i].kind = 26;
        sweep.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
        sweep.scan_skyblock_low_tiles();
        assert!(sweep.skyblock_no_altars, "the 40-margin interior ignores x=5");
        sweep.world_info_sync_pending = false;
        // One full column-by-column sweep (`CountTiles(0..width)`): the
        // census folds each column during its own call, and the last column
        // runs only `Calculate` (C0651).
        for x in 0..sweep.width {
            sweep.count_tiles(x);
        }
        assert!(
            !sweep.skyblock_no_altars,
            "the CountTiles sweep tail covers columns 0..width"
        );
        assert!(sweep.skyblock_low_tiles, "one tile of 10000 stays below 0.1");
        assert!(!sweep.world_info_sync_pending, "lowTiles did not flip in the sweep");
    }

    /// C0651 — `CountTiles` folds the skyblock census (`WorldGen.cs:71976-71982`)
    /// column by column inside each call: `hasWall` for every visited cell
    /// (inactive included), `currentActiveTiles++` and `hasTile[type]` only for
    /// active ones. The last column (`:72002-72005`) runs only the O(table)
    /// `Calculate` (`:3102-3189`) — it does not rescan the world.
    #[test]
    fn a5_c0651_count_tiles_accumulates_skyblock_census_per_column() {
        let put = |w: &mut super::World, x: i32, y: i32, kind: u16| {
            let i = w.index(x, y);
            w.tiles[i].kind = kind;
            w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
        };
        let mut w = super::World::new("census-sky".into(), 8, 120);
        w.seeds |= crate::seeds::SeedFlags::SKYBLOCK;
        w.world_surface = 60.0;
        put(&mut w, 1, 50, 26); // altar, band 1
        put(&mut w, 5, 50, 58); // hellstone, band 1
        let idx = w.index(2, 70);
        w.tiles[idx].wall = 7; // inactive cell, dungeon wall, band 2
        // Column 0: only empty cells → walls 0 noted, no active tiles.
        w.count_tiles(0);
        assert_eq!(w.skyblock_active_tiles, 0);
        assert!(w.skyblock_has_wall[0]);
        assert!(!w.skyblock_has_tile[26]);
        // Column 1: the altar folds now; Calculate has not run yet.
        w.count_tiles(1);
        assert_eq!(w.skyblock_active_tiles, 1);
        assert!(w.skyblock_has_tile[26]);
        assert!(!w.skyblock_has_tile[58], "column 5 is not visited yet");
        assert!(
            !w.skyblock_no_altars,
            "Calculate has not run before the last column"
        );
        // Column 2: the inactive wall cell folds without bumping the active count.
        w.count_tiles(2);
        assert_eq!(w.skyblock_active_tiles, 1);
        assert!(w.skyblock_has_wall[7], "hasWall is set for inactive cells too");
        // Columns 3..6: column 5 folds the hellstone.
        for x in 3..7 {
            w.count_tiles(x);
        }
        assert_eq!(w.skyblock_active_tiles, 2);
        assert!(w.skyblock_has_tile[58]);
        assert!(
            !w.skyblock_no_hellstone,
            "Calculate has not run before the last column"
        );
        // Last column: Calculate consumes the census and clears it.
        w.count_tiles(7);
        assert!(!w.skyblock_no_altars);
        assert!(!w.skyblock_no_hellstone);
        assert!(!w.skyblock_no_dungeon, "inactive wall 7 in the sweep");
        assert!(w.skyblock_low_tiles, "2 / 960 < 0.1 on a skyblock world");
        assert_eq!(w.skyblock_active_tiles, 0);
        assert!(w.skyblock_has_tile.iter().all(|&b| !b));
        assert!(w.skyblock_has_wall.iter().all(|&b| !b));
        // A direct last-column call does not rescan columns 0..width-1
        // (the old port bug): the altar in column 1 is never folded.
        let mut direct = super::World::new("direct".into(), 8, 120);
        direct.seeds |= crate::seeds::SeedFlags::SKYBLOCK;
        direct.world_surface = 60.0;
        put(&mut direct, 1, 50, 26);
        direct.count_tiles(7);
        assert!(
            direct.skyblock_no_altars,
            "the sweep tail must not rescan the whole world"
        );
    }
    use super::*;

    #[test]
    fn surface_bg_style_tables_match_set_bg() {
        // Spot rows from `WorldGen.setBG`, including the `default:` rows and
        // the `-1` layers that `DrawSurfaceBG_*` skips.
        assert_eq!(surface_bg_texture_ids(1, 1), Some([56, 57, 58]));
        assert_eq!(surface_bg_texture_ids(1, 51), Some([324, 323, 322]));
        assert_eq!(surface_bg_texture_ids(1, 0), Some([12, 13, 14]));
        assert_eq!(surface_bg_texture_ids(2, 6), Some([302, 301, 300]));
        assert_eq!(surface_bg_texture_ids(4, 4), Some([-1, 261, 262]));
        assert_eq!(surface_bg_texture_ids(5, 2), Some([174, -1, 175]));
        assert_eq!(surface_bg_texture_ids(5, 6), Some([339, 338, 337]));
        assert_eq!(surface_bg_texture_ids(8, 4), Some([321, 320, 319]));
        // Slots with their own tables (desert/ocean/forest/underworld).
        assert_eq!(surface_bg_texture_ids(6, 0), None);
        assert_eq!(surface_bg_texture_ids(7, 0), None);
        assert_eq!(surface_bg_texture_ids(9, 0), None);

        let mut w = World::new("t".into(), 40, 40);
        w.set_surface_bg_style(5, 6);
        assert_eq!(w.crimson_bg(), [339, 338, 337]);
        assert_eq!(w.crimson_bg_style, 6);
        // W4-g71 wiring: slot 0 (treeBG1) is owned now — the forest roll writes
        // it. The crimson style is untouched by a forest-slot write.
        w.set_surface_bg_style(0, 1);
        assert_eq!(w.forest_bg_styles[0], 1);
        assert_eq!(w.crimson_bg_style, 6);
        // The other forest slots + the underworld slot route to their bytes.
        w.set_surface_bg_style(10, 11);
        w.set_surface_bg_style(11, 12);
        w.set_surface_bg_style(12, 13);
        w.set_surface_bg_style(9, 2);
        assert_eq!(w.forest_bg_styles, [1, 11, 12, 13]);
        assert_eq!(w.underworld_bg_style, 2);
        // An unknown slot is still ignored.
        w.set_surface_bg_style(99, 7);
        assert_eq!(w.forest_bg_styles, [1, 11, 12, 13]);
    }

    #[test]
    fn w4_g71_snow_style_table_matches_set_bg_case_3() {
        // `WorldGen.cs:7317-7423`: every arm, incl the -1 triplets and the
        // default mountain reset (35/36).
        let cases: [(i32, [i32; 3], [i32; 2]); 16] = [
            (0, [37, 38, 39], [35, 36]),
            (1, [97, 96, 95], [35, 36]),
            (2, [-1, -1, -1], [98, 99]),
            (21, [95, 96, 97], [98, 99]),
            (22, [37, 38, 39], [98, 99]),
            (3, [-1, -1, -1], [98, 100]),
            (31, [95, 96, 97], [98, 100]),
            (32, [37, 38, 39], [98, 100]),
            (4, [-1, -1, -1], [98, 101]),
            (41, [95, 96, 97], [98, 101]),
            (42, [37, 38, 39], [98, 101]),
            (5, [258, 259, 260], [-1, -1]),
            (6, [263, 264, 265], [-1, -1]),
            (7, [267, 266, 268], [269, 270]),
            (8, [299, 298, -1], [35, 36]),
            (99, [37, 38, 39], [35, 36]),
        ];
        for (style, trees, mnts) in cases {
            assert_eq!(surface_bg_texture_ids(3, style), Some(trees), "snow {style}");
            assert_eq!(snow_mountain_texture_ids(style), mnts, "snow mnt {style}");
        }
    }

    #[test]
    fn w4_g71_desert_set_matches_set_bg_case_6() {
        // `WorldGen.cs:7501-7546` — Pure/Corrupt/Crimson/Hallow order per
        // `BackgroundVariantSet.cs:5-11`; `Clear()` empties the other three.
        let none = [-1, -1, -1];
        assert_eq!(desert_bg_set(0), [[21, 20, -1], none, none, none]);
        assert_eq!(desert_bg_set(1), [[108, 109, -1], none, none, none]);
        assert_eq!(desert_bg_set(2), [[207, 208, -1], none, none, none]);
        assert_eq!(desert_bg_set(3), [[217, 218, -1], none, none, none]);
        assert_eq!(desert_bg_set(4), [[248, 249, 250], none, none, none]);
        assert_eq!(
            desert_bg_set(51),
            [[306, 303, -1], [310, 307, -1], [318, 315, -1], [314, 311, -1]]
        );
        assert_eq!(
            desert_bg_set(52),
            [[306, 304, -1], [310, 308, -1], [318, 316, -1], [314, 312, -1]]
        );
        assert_eq!(
            desert_bg_set(53),
            [[306, 305, -1], [310, 309, -1], [318, 317, -1], [314, 313, -1]]
        );
        assert_eq!(desert_bg_set(77), desert_bg_set(0)); // `default:` arm
        // `HasAny` (`BackgroundVariant.cs:9-19`): any layer set counts.
        assert!(desert_variant_has_any([21, 20, -1]));
        assert!(desert_variant_has_any([-1, -1, 250]));
        assert!(!desert_variant_has_any(none));
    }

    #[test]
    fn w4_g71_ocean_style_table_matches_set_bg_case_7() {
        // `WorldGen.cs:7548-7576`.
        for (style, id) in [
            (0, 28),
            (1, 110),
            (2, 111),
            (3, 209),
            (4, 210),
            (5, 283),
            (6, 332),
            (7, 340),
            (42, 28),
        ] {
            assert_eq!(ocean_bg_texture_id(style), id, "ocean {style}");
        }
        let mut w = World::new("t".into(), 40, 40);
        w.set_surface_bg_style(3, 7);
        w.set_surface_bg_style(6, 52);
        w.set_surface_bg_style(7, 5);
        assert_eq!(w.snow_bg(), [267, 266, 268]);
        assert_eq!(w.snow_mountains(), [269, 270]);
        assert_eq!(w.desert_bg_set()[0], [306, 304, -1]);
        assert_eq!(w.ocean_bg(), 283);
    }

    /// a4 L6-4 — `WorldFile.ResetTempsToDayTime` (`WorldFile.cs:1006-1038`):
    /// the new-world save's reset forces 8:15 am and clears every event
    /// residue, with the graveyardBloodmoonStart and tenth-anniversary
    /// branches. (Only the clock/moon/blood/eclipse fields round-trip through
    /// the native `.trwld`; the rest are the in-memory reset the `.wld` flags
    /// block would carry — the format's known tail.)
    #[test]
    fn l6_4_the_new_world_reset_forces_the_day_clock() {
        let mut w = World::new("t".into(), 40, 40);
        w.time = 27000.0;
        w.day_time = true;
        w.moon_phase = 5;
        w.blood_moon = true;
        w.eclipse = true;
        w.cultist_delay = 7;
        w.party_manual = true;
        w.party_genuine = true;
        w.party_cooldown = 9;
        w.party_celebrants = vec![3];
        w.sandstorm_happening = true;
        w.sandstorm_time_left = 40;
        w.sandstorm_severity = 1.0;
        w.sandstorm_intended_severity = 1.0;
        w.lantern_night_cooldown = 4;
        w.lantern_night_genuine = true;
        w.lantern_night_manual = true;
        w.lantern_night_next_night_is_genuine = true;
        w.meteor_shower_count = 5;
        w.coin_rain = 5;
        w.reset_temps_to_day_time();
        assert_eq!(w.time, 13500.0, "the 8:15 am clock (`:1009`)");
        assert!(w.day_time, "day (`:1008`)");
        assert_eq!(w.moon_phase, 0, "moon phase 0 (`:1010`)");
        assert!(!w.blood_moon && !w.eclipse, "no blood moon / eclipse");
        assert_eq!(w.cultist_delay, 86400, "`CultistRitual.delayStart` (`:1013`)");
        assert!(
            !w.party_manual && !w.party_genuine && w.party_cooldown == 0,
            "party flags/cooldown cleared (`:1020-1026`)"
        );
        assert!(w.party_celebrants.is_empty(), "celebrants cleared (`:1027`)");
        assert!(
            !w.sandstorm_happening
                && w.sandstorm_time_left == 0
                && w.sandstorm_severity == 0.0
                && w.sandstorm_intended_severity == 0.0,
            "sandstorm cleared (`:1028-1031`)"
        );
        assert_eq!(w.lantern_night_cooldown, 0, "lantern cooldown (`:1032`)");
        assert!(
            !w.lantern_night_genuine
                && !w.lantern_night_manual
                && !w.lantern_night_next_night_is_genuine,
            "lantern flags cleared (`:1033-1035`)"
        );
        assert_eq!((w.meteor_shower_count, w.coin_rain), (0, 0), "weather (`:1036-1037`)");

        // `:1014-1019`: the graveyardBloodmoonStart micro seed starts at dusk
        // under a blood moon.
        let mut g = World::new("t".into(), 40, 40);
        g.micro_seeds
            .insert(crate::seeds::MicroSeedFlags::GRAVEYARD_BLOODMOON_START);
        g.reset_temps_to_day_time();
        assert!(!g.day_time && g.blood_moon);
        assert_eq!(g.time, 1.0);

        // `:1022-1025`: the tenth anniversary keeps the genuine party except
        // on skyblock.
        let mut a = World::new("t".into(), 40, 40);
        a.seeds.insert(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        a.reset_temps_to_day_time();
        assert!(a.party_genuine, "the tenth anniversary's genuine party");
        a.seeds.insert(crate::seeds::SeedFlags::SKYBLOCK);
        a.reset_temps_to_day_time();
        assert!(!a.party_genuine, "skyblock suppresses it");
    }

    #[test]
    fn forest_bg_sets_match_set_forest_bg_set() {
        // `WorldGen.SetForestBGSet` (`WorldGen.cs:7639-7768`), every arm.
        // The `[7, 8]` reset survives wherever the switch leaves it alone.
        let f = World::forest_bg_set;
        assert_eq!(f(0), ([7, 8], [9, 10, 11]));
        assert_eq!(f(1), ([7, 8], [50, 51, 52]));
        assert_eq!(f(2), ([7, 8], [53, 54, 55]));
        assert_eq!(f(3), ([7, 90], [91, -1, 92]));
        assert_eq!(f(31), ([7, 90], [91, -1, 11]));
        assert_eq!(f(4), ([93, 94], [-1, -1, -1]));
        assert_eq!(f(5), ([93, 94], [-1, -1, 55]));
        assert_eq!(f(51), ([93, 94], [-1, -1, 11]));
        assert_eq!(f(6), ([171, 172], [173, -1, -1]));
        assert_eq!(f(7), ([176, 177], [178, -1, -1]));
        assert_eq!(f(71), ([176, 177], [178, -1, 11]));
        assert_eq!(f(72), ([176, 177], [178, -1, 52]));
        assert_eq!(f(73), ([176, 177], [178, -1, 55]));
        assert_eq!(f(8), ([179, 180], [184, -1, -1]));
        assert_eq!(f(9), ([277, 278], [279, -1, -1]));
        assert_eq!(f(10), ([280, 281], [282, -1, -1]));
        assert_eq!(f(11), ([7, 331], [330, 329, 328]));
        assert_eq!(f(12), ([7, 336], [335, 334, 333]));
        assert_eq!(f(13), ([7, -1], [343, 342, 341]));
        // `default:` — unknown styles keep the reset hills and the 9/10/11 row.
        assert_eq!(f(99), ([7, 8], [9, 10, 11]));

        // `setBG(0/10/11/12)` slots write the four styles (`WorldGen.cs:7219-7234`).
        let mut w = World::new("t".into(), 40, 40);
        w.set_surface_bg_style(0, 1);
        w.set_surface_bg_style(10, 11);
        w.set_surface_bg_style(11, 12);
        w.set_surface_bg_style(12, 13);
        assert_eq!(w.forest_bg(0), ([7, 8], [50, 51, 52]));
        assert_eq!(w.forest_bg(1), ([7, 331], [330, 329, 328]));
        assert_eq!(w.forest_bg(2), ([7, 336], [335, 334, 333]));
        assert_eq!(w.forest_bg(3), ([7, -1], [343, 342, 341]));
    }

    #[test]
    fn tree_x_defaults_to_the_reset_max_tiles() {
        // `WorldGen.Reset` pins all three dividers to `maxTilesX`
        // (`WorldGen.cs:7125-7127`): every column resolves to forest set 0.
        let w = World::new("t".into(), 8400, 2400);
        assert_eq!(w.tree_x, [8400, 8400, 8400]);
        assert_eq!(w.forest_bg_styles, [0; 4]);
    }

    #[test]
    fn the_blood_moon_roll_matches_the_dusk_gate() {
        // `Main.cs:67174-67196`: 1-in-9 (1-in-6 on the tenth-anniversary
        // world), the new moon and the eye spawn skip it, the 120-HP player
        // gate, both dial cooldowns force-reset.
        let mut w = World::new("t".into(), 40, 40);
        w.sundial_cooldown = 3;
        w.moondial_cooldown = 5;
        assert!(w.roll_blood_moon(1.0 / 18.0, false, true, false));
        assert!(w.blood_moon);
        assert_eq!((w.sundial_cooldown, w.moondial_cooldown), (0, 0));
        // Outside the window nothing happens.
        let mut w = World::new("t".into(), 40, 40);
        assert!(!w.roll_blood_moon(0.5, false, true, false));
        assert!(!w.blood_moon);
        // The phase-4 moon and the eye spawn gate it off.
        let mut w = World::new("t".into(), 40, 40);
        w.moon_phase = 4;
        assert!(!w.roll_blood_moon(0.0, false, true, false));
        let mut w = World::new("t".into(), 40, 40);
        assert!(!w.roll_blood_moon(0.0, false, true, true));
        // Without a 120+ HP player it never raises.
        let mut w = World::new("t".into(), 40, 40);
        assert!(!w.roll_blood_moon(0.0, false, false, false));
        // The anniversary world's 1-in-6 window is wider than the normal
        // 1-in-9, so 1/9 fits it and 1/12 fits too.
        let mut w = World::new("t".into(), 40, 40);
        assert!(w.roll_blood_moon(1.0 / 9.0, true, true, false));
        assert!(w.roll_blood_moon(1.0 / 12.0, true, true, false));
        // And the same 1/9 rolls in the normal window.
        let mut w = World::new("t".into(), 40, 40);
        assert!(w.roll_blood_moon(0.11, false, true, false));
        // The 1-in-9 gate is exact: a hair below hits, the boundary misses
        // (`:67179`).
        let mut w = World::new("t".into(), 40, 40);
        assert!(w.roll_blood_moon(1.0 / 9.0 - 1e-12, false, true, false));
        let mut w = World::new("t".into(), 40, 40);
        assert!(!w.roll_blood_moon(1.0 / 9.0, false, true, false));
        // The anniversary gate is 1-in-6 with the same boundary rule.
        let mut w = World::new("t".into(), 40, 40);
        assert!(w.roll_blood_moon(1.0 / 6.0 - 1e-12, true, true, false));
        let mut w = World::new("t".into(), 40, 40);
        assert!(!w.roll_blood_moon(1.0 / 6.0, true, true, false));
    }

    #[test]
    fn the_eclipse_roll_needs_hardmode_and_a_mech_boss() {
        // `Main.cs:67261-67282`: 1-in-20, hardmode with a mech down, the same
        // dial-cooldown force-reset.
        let mut w = World::new("t".into(), 40, 40);
        w.sundial_cooldown = 8;
        w.hard_mode = true;
        w.downed_mech_boss_any = true; // the kill arms set the stored byte
        assert!(w.roll_eclipse(0, true, w.downed_mech_boss_any()));
        assert!(w.eclipse);
        assert_eq!((w.sundial_cooldown, w.moondial_cooldown), (0, 0));
        // Early mode, or no mechs: never.
        let mut w = World::new("t".into(), 40, 40);
        w.hard_mode = true;
        assert!(!w.roll_eclipse(0, true, false));
        assert!(!w.roll_eclipse(0, false, true));
        // Any non-zero roll is a miss (`Main.cs:67261`: `Next(20) == 0`).
        let mut w = World::new("t".into(), 40, 40);
        w.hard_mode = true;
        assert!(!w.roll_eclipse(1, true, true));
        assert!(!w.roll_eclipse(19, true, true));
    }

    use super::*;

    // --- S1-F-13 Phase 1: the moon-event state, the start/stop, the walks ---

    /// DW-1.3 (dirty): the wave-advance thresholds, transcribed from the C#
    /// `MoonEventRequiredPointsPerWaveLookup` table (`NPC.cs:6635-6640`):
    /// wave 1 requires 25, wave 2 requires 40,
    /// wave 3 requires 50. A 1-point Snow-Frost kill (338) leaves 24 and
    /// holds wave 1; the next 2-point kill (342) reaches 26 >= 25 and the wave
    /// advances to 2 with `waveKills` back at 0. The Pumpkin Moon's 315 is
    /// 50 points and clears wave 1's 25 in one kill.
    #[test]
    fn the_wave_advances_at_the_c_sharp_thresholds() {
        // Snow: wave 1's requirement is 25 — 352's 5 points reach 20 in four
        // kills (holding wave 1) and the fifth takes 25 >= 25 into wave 2.
        let mut w = World::new("t".into(), 40, 40);
        w.start_snow_moon();
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (1, 0.0, 0.0)
        );
        for _ in 0..4 {
            w.report_frost_moon_kill(352);
        }
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (1, 20.0, 20.0),
            "20 < 25 holds wave 1"
        );
        w.report_frost_moon_kill(352);
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (2, 0.0, 25.0),
            "25 >= 25 advances to wave 2 and zeroes the wave's points"
        );
        // Wave 2's requirement is 40: 343 (18) + 341 (20) = 38 < 40 holds,
        // one more 344 (50) clears it into wave 3.
        w.report_frost_moon_kill(343);
        w.report_frost_moon_kill(341);
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (2, 38.0, 63.0),
            "38 < 40 holds wave 2 (the run's points keep accruing: 25+18+20)"
        );
        w.report_frost_moon_kill(344);
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (3, 0.0, 113.0),
            "88 >= 40 advances to wave 3 (25+18+20+50)"
        );
        // Pumpkin: 315's 50 clears wave 1's 25 in a single kill.
        let mut w = World::new("t".into(), 40, 40);
        w.start_pumpkin_moon();
        w.report_pumpkin_moon_kill(315);
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (2, 0.0, 50.0),
            "50 >= 25 advances the pumpkin wave"
        );
    }

    /// DW-1.3: the per-kind points tables — the Frost Moon's
    /// `NPC.cs:79469-79510` switch and the Pumpkin Moon's `:79612-79644`
    /// switch, times the single-mode 1x scalar.
    #[test]
    fn the_wave_kind_tables_match_the_c_sharp_points() {
        let mut w = World::new("t".into(), 40, 40);
        w.start_snow_moon();
        // (type, points) in the C# switch's own order.
        let snow = [
            (338, 1.0),
            (339, 1.0),
            (340, 1.0),
            (341, 20.0),
            (342, 2.0),
            (343, 18.0),
            (344, 50.0),
            (345, 150.0),
            (346, 100.0),
            (347, 8.0),
            (348, 4.0),
            (349, 4.0),
            (350, 3.0),
            (351, 10.0),
            (352, 5.0),
        ];
        let mut expected_total = 0.0;
        // Wave 20 is terminal (requirement 0), so a single kill holds its
        // points and every row's table value reads off `waveKills` directly —
        // the family's big kinds (344/345/346) would otherwise advance past
        // wave 1's 25 on the very first kill.
        for (npc_type, points) in snow {
            let mut w = World::new("t".into(), 40, 40);
            w.start_snow_moon();
            w.wave_number = 20;
            w.report_frost_moon_kill(npc_type);
            assert_eq!(
                (w.wave_kills, w.total_invasion_points),
                (points, points),
                "snow {npc_type} must be worth {points}"
            );
            expected_total += points;
        }
        // One fresh world summing the whole snow family keeps the total: the
        // 1-point kinds hold wave 1 while the big ones advance it, and the
        // run's `totalInvasionPoints` is the sum either way.
        let mut w = World::new("t".into(), 40, 40);
        w.start_snow_moon();
        for (npc_type, _) in snow {
            w.report_frost_moon_kill(npc_type);
        }
        assert_eq!(w.total_invasion_points, expected_total);
        let pumpkin = [
            (305, 1.0),
            (306, 1.0),
            (307, 1.0),
            (308, 1.0),
            (309, 1.0),
            (310, 1.0),
            (311, 1.0),
            (312, 1.0),
            (313, 1.0),
            (314, 1.0),
            (315, 50.0),
            (325, 75.0),
            (326, 2.0),
            (327, 150.0),
            (329, 5.0),
            (330, 10.0),
        ];
        for (npc_type, points) in pumpkin {
            let mut w = World::new("t".into(), 40, 40);
            w.start_pumpkin_moon();
            w.wave_number = 20;
            w.report_pumpkin_moon_kill(npc_type);
            assert_eq!(
                (w.wave_kills, w.total_invasion_points),
                (points, points),
                "pumpkin {npc_type} must be worth {points}"
            );
        }
    }

    /// DW-1.3: the walk only runs for the ACTIVE event's family — a pumpkin
    /// kill during a snow moon (and the twin) adds nothing.
    #[test]
    fn a_non_family_kill_adds_nothing() {
        let mut w = World::new("t".into(), 40, 40);
        w.start_snow_moon();
        w.report_frost_moon_kill(305);
        assert_eq!(
            (w.wave_kills, w.total_invasion_points, w.wave_number),
            (0.0, 0.0, 1),
            "a pumpkin kind during the snow moon scores nothing"
        );
        let mut w = World::new("t".into(), 40, 40);
        w.start_pumpkin_moon();
        w.report_pumpkin_moon_kill(344);
        assert_eq!(
            (w.wave_kills, w.total_invasion_points, w.wave_number),
            (0.0, 0.0, 1),
            "a snow kind during the pumpkin moon scores nothing"
        );
        // And while no event runs neither walk moves.
        let mut w = World::new("t".into(), 40, 40);
        w.report_frost_moon_kill(344);
        w.report_pumpkin_moon_kill(315);
        assert_eq!(
            (w.wave_kills, w.total_invasion_points, w.wave_number),
            (0.0, 0.0, 0)
        );
    }

    /// W4-c36 — the wave-15 hook (`NPC.cs:79523-79526`/`:79657-79660`): the
    /// walk returns true exactly when the advance lands ON wave 15 — the
    /// caller fires progression 14 (frost) / 15 (pumpkin).
    #[test]
    fn w4_c36_the_wave_fifteen_advance_returns_the_hook() {
        // Wave 14's requirement is 675; a 150-point kill at 600 advances
        // onto 15 → the hook fires once.
        let mut w = World::new("t".into(), 40, 40);
        w.start_snow_moon();
        w.wave_number = 14;
        w.wave_kills = 600.0;
        assert!(w.report_frost_moon_kill(345), "the 150-point kill clears wave 14");
        assert_eq!(w.wave_number, 15);
        // The next advance (15 → 16, requirement 850) fires nothing.
        w.wave_kills = 800.0;
        assert!(!w.report_frost_moon_kill(345));
        assert_eq!(w.wave_number, 16);
        // The pumpkin twin.
        let mut w = World::new("t".into(), 40, 40);
        w.start_pumpkin_moon();
        w.wave_number = 14;
        w.wave_kills = 600.0;
        assert!(w.report_pumpkin_moon_kill(327), "the 150-point pumpking");
        assert_eq!(w.wave_number, 15);
        w.wave_kills = 800.0;
        assert!(!w.report_pumpkin_moon_kill(327));
        // A non-advancing kill at wave 14 fires nothing.
        let mut w = World::new("t".into(), 40, 40);
        w.start_snow_moon();
        w.wave_number = 14;
        assert!(!w.report_frost_moon_kill(349), "4 points hold wave 14");
        assert_eq!(w.wave_number, 14);
    }

    /// DW-1.3: the `requirement == 0` terminal waves never advance — wave 20
    /// (lookup index 20) and the post-stop wave 0 (index 0) both hold.
    #[test]
    fn the_terminal_waves_never_advance() {
        for terminal in [0, 20] {
            let mut w = World::new("t".into(), 40, 40);
            w.start_snow_moon();
            w.wave_number = terminal;
            w.report_frost_moon_kill(345);
            assert_eq!(
                (w.wave_number, w.wave_kills, w.total_invasion_points),
                (terminal, 150.0, 150.0),
                "wave {terminal} carries no requirement and never advances"
            );
            let mut w = World::new("t".into(), 40, 40);
            w.start_pumpkin_moon();
            w.wave_number = terminal;
            w.report_pumpkin_moon_kill(327);
            assert_eq!(
                (w.wave_number, w.wave_kills, w.total_invasion_points),
                (terminal, 150.0, 150.0),
                "wave {terminal} carries no requirement and never advances"
            );
        }
    }

    /// DW-1.1 (state half): `Main.startPumpkinMoon`/`startSnowMoon`
    /// (`Main.cs:11282-11318`) — the flags, the mutual clear, the blood
    /// moon's clear and the single-player resets with `waveNumber = 1`.
    #[test]
    fn the_start_functions_raise_one_flag_and_reset_the_waves() {
        let mut w = World::new("t".into(), 40, 40);
        w.snow_moon = true;
        w.blood_moon = true;
        w.wave_number = 9;
        w.wave_kills = 123.0;
        w.total_invasion_points = 456.0;
        w.start_pumpkin_moon();
        assert!(w.pumpkin_moon && !w.snow_moon && !w.blood_moon);
        assert_eq!((w.wave_number, w.wave_kills, w.total_invasion_points), (1, 0.0, 0.0));
        // The twin: the snow start clears the pumpkin's flag and inherits the
        // same resets.
        w.wave_number = 9;
        w.wave_kills = 12.0;
        w.total_invasion_points = 34.0;
        w.start_snow_moon();
        assert!(!w.pumpkin_moon && w.snow_moon && !w.blood_moon);
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (1, 0.0, 0.0)
        );
        // A fresh world has no wave state until an event starts.
        let w = World::new("t".into(), 40, 40);
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (0, 0.0, 0.0)
        );
    }

    /// DW-1.2 (state half): `Main.stopMoonEvent` (`Main.cs:11256-11280`) — the
    /// flag clears are unconditional, the point/wave resets ride the
    /// single-player arm (only when a flag was up), and the blood moon is
    /// NOT the stop's target.
    #[test]
    fn the_stop_clears_both_flags_and_zeroes_the_waves() {
        let mut w = World::new("t".into(), 40, 40);
        w.start_snow_moon();
        w.report_frost_moon_kill(344);
        w.wave_number = 7;
        w.stop_moon_event();
        assert!(!w.pumpkin_moon && !w.snow_moon);
        assert_eq!(
            (w.wave_number, w.wave_kills, w.total_invasion_points),
            (0, 0.0, 0.0)
        );
        // A stop with no event running touches nothing else.
        let mut w = World::new("t".into(), 40, 40);
        w.blood_moon = true;
        w.stop_moon_event();
        assert!(w.blood_moon, "the stop does not clear the blood moon");
        assert_eq!((w.wave_number, w.wave_kills, w.total_invasion_points), (0, 0.0, 0.0));
    }

    #[test]
    fn event_flags_default_false_and_stay_out_of_the_save() {
        // `Main.eclipse/bloodMoon/pumpkinMoon/snowMoon/hardMode` start false
        // (`AmbienceServer.cs` reads them at :34-:76); no M1 event sets them.
        // `NPC.butterflyChance` resets to 0 (`NPC.cs:95172`).
        let w = World::new("t".into(), 100, 100);
        assert!(!w.eclipse);
        assert!(!w.blood_moon);
        assert!(!w.pumpkin_moon);
        assert!(!w.snow_moon);
        assert!(!w.hard_mode);
        assert_eq!(w.butterfly_chance, 0);
    }

    #[test]
    fn dialing_arms_ff_and_starts_cooldown_when_ready() {
        // `Main.Sundialing`'s SP arm (`Main.cs:6452-6465`): cooldown 0 arms the
        // fast-forward and starts the 8-day cooldown.
        let mut w = World::new("t".into(), 8, 8);
        w.sundialing();
        assert!(w.fast_forward_to_dawn);
        assert_eq!(w.sundial_cooldown, 8);
        // A running cooldown gates the re-arm (`Main.cs:6454`).
        w.fast_forward_to_dawn = false;
        w.sundialing();
        assert!(!w.fast_forward_to_dawn, "cooldown 8 blocks the re-arm");
        assert_eq!(w.sundial_cooldown, 8);
        // `Main.Moondialing` mirrors it (`Main.cs:6467-6480`).
        let mut w = World::new("t".into(), 8, 8);
        w.moondialing();
        assert!(w.fast_forward_to_dusk);
        assert_eq!(w.moondial_cooldown, 8);
    }

    /// a17-seas-01-3: `Main.CheckForMoonEventsStartingTemporarySeasons`
    /// (`Main.cs:11204-11240`) puts the WHOLE `force*ForToday` re-derivation
    /// behind `if (netMode != 1)`; the two date checks (`:67231-67232`) sit
    /// outside it. Single-player is the guard-passes arm.
    #[test]
    fn a17_seas_01_3_the_client_arm_keeps_the_force_pair_it_was_sent() {
        // Client (`netMode == 1`): the stale `true` the server pushed survives
        // a dawn that would re-derive `false` (no moon event running), and the
        // kept pair still feeds `checkHalloween` (`:67232`).
        let mut c = World::new("t".into(), 8, 8);
        c.force_halloween_for_today = true;
        c.refresh_seasons_with_client(3, 3, true);
        assert!(
            c.force_halloween_for_today,
            "the netMode != 1 guard skips the re-derivation"
        );
        assert!(c.halloween, "the kept pair still feeds checkHalloween");
        // Single-player (`netMode == 0`): the same dawn re-derives `false`.
        let mut s = World::new("t".into(), 8, 8);
        s.force_halloween_for_today = true;
        s.refresh_seasons(3, 3);
        assert!(!s.force_halloween_for_today, "the guard passes: re-derived");
        assert!(!s.halloween, "Mar 3 is outside every season window");
        // The deriving arm itself (`:11214`): a wave-15 pumpkin moon latches.
        let mut m = World::new("t".into(), 8, 8);
        m.pumpkin_moon = true;
        m.wave_number = 15;
        m.refresh_seasons(3, 3);
        assert!(m.force_halloween_for_today && m.halloween, "wave 15 latches");
    }

    /// Audit c29905 — `GetMoonEventPointScalar` (`NPC.cs:79386-79397`) reads
    /// `Main.Difficulty`, so a Journey world follows the slider override
    /// (`Main.cs:2901-2927`; `CreativePowers.cs:1027-1034`): classic below 2.0,
    /// expert 2.0 at >= 2.0, master 2.5 at >= 3.0, plus the For-the-Worthy +1.
    #[test]
    fn c29905_moon_point_scalar_follows_the_journey_difficulty_override() {
        let mut w = World::new("t".into(), 40, 40);
        w.game_mode = 3; // Journey, override unset → Difficulty 1.0 (Classic)
        assert_eq!(w.moon_point_scalar(), 1.0);
        w.difficulty_override = Some(0.5); // the default slider strength
        assert_eq!(w.moon_point_scalar(), 1.0, "slider x0.5 is still classic");
        w.difficulty_override = Some(2.0);
        assert_eq!(w.moon_point_scalar(), 2.0, "expertMode at Difficulty >= 2.0");
        w.difficulty_override = Some(3.0);
        assert_eq!(w.moon_point_scalar(), 2.5, "masterMode at Difficulty >= 3.0");
        w.seeds |= crate::seeds::SeedFlags::FOR_THE_WORTHY;
        w.difficulty_override = Some(2.0);
        assert_eq!(w.moon_point_scalar(), 2.5, "getGoodWorld adds +1 (`:2920-2923`)");
        // A Journey world with no override uses the overridden state only.
        w.difficulty_override = None;
        assert_eq!(w.moon_point_scalar(), 2.0, "Classic 1.0 + FTW 1.0");
    }
}

#[cfg(test)]
mod boss_tests {
    use super::*;

    #[test]
    fn the_downed_flags_default_false() {
        let w = World::new("t".into(), 100, 100);
        assert!(!w.downed_slime_king);
        assert!(!w.downed_eoc);
        assert!(!w.downed_eow);
        assert!(!w.downed_skeletron);
        assert!(!w.downed_queen_bee);
    }
}

/// W4-d15 final phase — `Star.NightSetup` (`Star.cs:41-60`) witnesses.
/// WRITTEN NOT RUN (code-only round).
#[cfg(test)]
mod w4_d15_starfall_boost_tests {
    use super::*;
    use crate::UnifiedRandom;

    /// A fresh world pins the stock boost (`Star.cs:322`'s static ctor).
    #[test]
    fn the_stock_boost_is_one() {
        let w = World::new("t".into(), 8, 8);
        assert_eq!(w.starfall_boost, 1.0);
    }

    /// The three arms + the draw census, mirrored by hand on a twin
    /// stream: `Next(10)` hit → `Next(300,501)`; miss + `Next(3)` hit →
    /// `Next(100,151)`; both miss → 1 with exactly TWO draws. The twin
    /// equality proves the order and the count per arm.
    #[test]
    fn the_night_setup_arms_and_draw_counts() {
        // Scan seeds for each outcome (the first Next(10) / the second
        // Next(3) decide the arm).
        let mut big_hit = None;
        let mut small_hit = None;
        let mut miss = None;
        for seed in 0..100_000i32 {
            let mut r = UnifiedRandom::new(seed);
            let first = r.next_max(10);
            if first == 0 && big_hit.is_none() {
                big_hit = Some(seed);
            } else if first != 0 {
                let second = r.next_max(3);
                if second == 0 && small_hit.is_none() {
                    small_hit = Some(seed);
                } else if second != 0 && miss.is_none() {
                    miss = Some(seed);
                }
            }
            if big_hit.is_some() && small_hit.is_some() && miss.is_some() {
                break;
            }
        }
        for (seed, arm) in [
            (big_hit.expect("a Next(10) hit seed"), 0),
            (small_hit.expect("a Next(3) hit seed"), 1),
            (miss.expect("a both-miss seed"), 2),
        ] {
            let mut w = World::new("t".into(), 8, 8);
            let mut rng = UnifiedRandom::new(seed);
            w.roll_starfall_night_setup(false, &mut rng);
            let mut twin = UnifiedRandom::new(seed);
            let want = if twin.next_max(10) == 0 {
                assert_eq!(arm, 0);
                twin.next_range(300, 501) as f32 * 0.01
            } else if twin.next_max(3) == 0 {
                assert_eq!(arm, 1);
                twin.next_range(100, 151) as f32 * 0.01
            } else {
                assert_eq!(arm, 2);
                1.0
            };
            assert_eq!(w.starfall_boost, want, "seed {seed} arm {arm}");
            assert_eq!(rng, twin, "seed {seed}: the draw count + order");
            match arm {
                0 => assert!((3.0..=5.0).contains(&w.starfall_boost)),
                1 => assert!((1.0..=1.5).contains(&w.starfall_boost)),
                _ => assert_eq!(w.starfall_boost, 1.0),
            }
        }
    }

    /// The tenth-anniversary gates: `Next(5)` / `Next(3→2)` (`Star.cs:
    /// 46-50`). A seed whose first `Next(5)` hits but `Next(10)` misses
    /// proves the widened gate; the twin mirrors the (5, 2) pair.
    #[test]
    fn the_tenth_anniversary_widens_both_gates() {
        let seed = (0..100_000i32)
            .find(|&s| {
                let mut r = UnifiedRandom::new(s);
                r.next_max(5) == 0 && UnifiedRandom::new(s).next_max(10) != 0
            })
            .expect("a tenth-only hit seed");
        let mut w = World::new("t".into(), 8, 8);
        let mut rng = UnifiedRandom::new(seed);
        w.roll_starfall_night_setup(true, &mut rng);
        let mut twin = UnifiedRandom::new(seed);
        assert_eq!(twin.next_max(5), 0);
        let want = twin.next_range(300, 501) as f32 * 0.01;
        assert_eq!(w.starfall_boost, want);
        assert_eq!(rng, twin, "the (5, 2) gate pair's draw order");
        // The classic gate on the SAME seed misses both arms (the
        // Next(10) miss above + a Next(3) draw) and lands 1.
        let mut w = World::new("t".into(), 8, 8);
        let mut rng = UnifiedRandom::new(seed);
        w.roll_starfall_night_setup(false, &mut rng);
        let mut twin = UnifiedRandom::new(seed);
        assert_ne!(twin.next_max(10), 0);
        let small = twin.next_max(3) == 0;
        let want = if small { twin.next_range(100, 151) as f32 * 0.01 } else { 1.0 };
        assert_eq!(w.starfall_boost, want);
        assert_eq!(rng, twin);
    }

    /// I9-13 — the natural pirate invasion roll (`Main.cs:67303-67306`):
    /// hardmode + a smashed altar + `invasionType == 0` draws `Next(30)`
    /// (no pirates down yet) and arms type 3.
    #[test]
    fn i9_13_the_natural_pirate_roll_arms_type_three() {
        let seed = (0..20_000i32)
            .find(|s| UnifiedRandom::new(*s).next_max(30) == 0)
            .expect("a Next(30) hit seed");
        let mut w = World::new("t".into(), 8, 8);
        w.hard_mode = true;
        w.altars_smashed = 1;
        let mut rng = UnifiedRandom::new(seed);
        w.roll_morning_invasion(&mut rng, true);
        assert!(w.invasion_arm_pending, "the pirate march armed");
        assert_eq!(w.invasion_arm_pending_type, 3, "`StartInvasion(3)`");
        // The draw still happens with no qualifying player; the arm does not.
        let mut w2 = World::new("t".into(), 8, 8);
        w2.hard_mode = true;
        w2.altars_smashed = 1;
        let mut rng2 = UnifiedRandom::new(seed);
        w2.roll_morning_invasion(&mut rng2, false);
        assert!(!w2.invasion_arm_pending, "the census gates the arm only");
        assert_eq!(w2.invasion_type, 0);
        // The draw still happened on the failed census: a twin advanced by
        // exactly one `Next(30)` must match. A regression to
        // `can_start_invasion && rng.next_max(max) == 0` (C# draws first,
        // `Main.cs:67303`) would skip the draw and leave `rng2` at the seed.
        let mut twin = UnifiedRandom::new(seed);
        let _ = twin.next_max(30);
        assert_eq!(rng2, twin, "the draw rides the stream; only the arm is gated");
    }

    /// I9-19 — the Frost Moon wave advance carries the C# wave text
    /// (`Lang.GetInvasionWaveText`) and the `ReportInvasionProgress`
    /// payload on the same kill.
    #[test]
    fn i9_19_the_frost_moon_wave_advance_broadcasts_and_reports() {
        let mut w = World::new("t".into(), 8, 8);
        w.snow_moon = true;
        w.wave_number = 1;
        w.wave_kills = 24.0;
        // 338 (Zombie) scores 1 → 25 reaches the wave-1 requirement.
        let tick = w.report_frost_moon_kill_full(338);
        assert_eq!(w.wave_number, 2, "the wave advanced");
        let (display, ids) = tick.wave_text.expect("the wave-2 broadcast");
        assert_eq!(display, 2, "`GetInvasionWaveText(2, ...)`");
        assert_eq!(ids, &[338, 350]);
        assert_eq!(
            tick.report,
            Some((0, 40, 1, 2)),
            "waveKills 0 against wave 2's 40, icon 1 (frost)"
        );
        // A non-scoring kind draws no report and advances nothing.
        let tick = w.report_frost_moon_kill_full(1);
        assert!(tick.report.is_none());
        assert!(tick.wave_text.is_none());
    }

    /// I9-19b — the Pumpkin Moon walk carries its own wave text and icon 2
    /// (`NPC.cs:79551-79610`, `ReportInvasionProgress(..., 2, wave)`,
    /// `NPC.cs:79667`).
    #[test]
    fn i9_19b_the_pumpkin_walk_broadcasts_icon_two() {
        let mut w = World::new("t".into(), 8, 8);
        w.pumpkin_moon = true;
        w.wave_number = 1;
        w.wave_kills = 24.0;
        // 305 (Scarecrow) scores 1 → 25 reaches wave 1's requirement.
        let tick = w.report_pumpkin_moon_kill_full(305);
        assert_eq!(w.wave_number, 2, "the wave advanced");
        let (display, ids) = tick.wave_text.expect("the wave-2 broadcast");
        assert_eq!(display, 2, "`GetInvasionWaveText(2, ...)`");
        assert_eq!(ids, &[326, 305]);
        assert_eq!(
            tick.report,
            Some((0, 40, 2, 2)),
            "waveKills 0 against wave 2's 40, icon 2 (pumpkin)"
        );
    }

    /// I9-19c — both wave-text tables are wired in pre-advance order (the
    /// switch runs on `waveNumber` BEFORE the increment, `NPC.cs:79408-79467`
    /// / `:79551-79610`), zero-index rows are unreachable, and spot rows
    /// (including the terminal `-1` row) match the C# argument lists.
    #[test]
    fn i9_19c_the_wave_text_tables_are_wired_in_order() {
        for wave in 1..=19i32 {
            assert_eq!(
                World::moon_wave_text(&World::FROST_WAVE_TEXT, wave),
                Some(World::FROST_WAVE_TEXT[wave as usize - 1]),
                "frost wave {wave}"
            );
            assert_eq!(
                World::moon_wave_text(&World::PUMPKIN_WAVE_TEXT, wave),
                Some(World::PUMPKIN_WAVE_TEXT[wave as usize - 1]),
                "pumpkin wave {wave}"
            );
        }
        assert!(World::moon_wave_text(&World::FROST_WAVE_TEXT, 0).is_none());
        assert!(World::moon_wave_text(&World::FROST_WAVE_TEXT, 20).is_none());
        // Spot rows against the C# switch argument lists. The table index is
        // `case - 1` (index 0 holds `case 1`, `NPC.cs:79410-79412`), so
        // `case 9` (`:79434-79436`) sits at index 8 and `case 10`
        // (`:79437-79439`) at index 9.
        assert_eq!(
            World::FROST_WAVE_TEXT[8],
            (10, &[346u16, 344, 351, 338, 347][..])
        );
        assert_eq!(
            World::FROST_WAVE_TEXT[9],
            (11, &[345u16, 352, 338, 342][..])
        );
        assert_eq!(World::FROST_WAVE_TEXT[18], (-1, &[345u16, 346, 344][..]));
        assert_eq!(
            World::PUMPKIN_WAVE_TEXT[8],
            (10, &[327u16, 329, 326][..])
        );
        assert_eq!(
            World::PUMPKIN_WAVE_TEXT[9],
            (11, &[325u16, 330, 326][..])
        );
        assert_eq!(World::PUMPKIN_WAVE_TEXT[18], (-1, &[327u16, 325, 315][..]));
    }
}
