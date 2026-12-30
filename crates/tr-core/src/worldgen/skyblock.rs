//! The Skyblock generator's statics + gate census — `WorldGen.Skyblock`
//! (`WorldGen.cs:3016-3219`) and the `denyAllGeneration` /
//! `denySomeGeneration` pass gates the C# reads inside each pass body.
//!
//! W4-f24 lane A (the gated `Skyblock` pass, `WorldGen.cs:11545-11549`). The C#
//! `Skyblock.denyAllGeneration => WorldGen.skyblockWorldGen` (`WorldGen.cs:3084`) is
//! true for EVERY skyblock world, so the 75 passes whose body opens with
//! `if (!Skyblock.denyAllGeneration …)` never run; the 21 `denySomeGeneration`
//! passes (`WorldGen.cs:3086-3100`) run only when one of the eight listed micro-seeds
//! is on (or extraLivingTrees with none of them). The port models this as a
//! pruning table consulted by `pass_disabled_by_special_seeds` — the same
//! seam the dualDungeons pruning uses (`pipeline.rs`).
//!
//! The `Skyblock` statics (`noAltars`/`noDungeon`/…/`hasTile`/`hasWall`/
//! `lowTiles`) are the runtime tile-presence scan (`ScanTiles`/`Calculate`,
//! `:3191-3218`/`:3102-3189`) the skyblock shop/spawn conditions read; the port carries
//! them on a struct the generator owns (the C# statics are world-global).
//! `Calculate`'s `NetMessage.SendData(7)` (`:3187`) lowTiles-change sync: the
//! runtime twin on `World` arms `world_info_sync_pending` when `low_tiles`
//! flips (`World::scan_skyblock_low_tiles`, A06-0060) and `net_tick` broadcasts
//! `7 WorldInfo`; `SkyblockState::calculate` returns whether `lowTiles` flipped.
//!
//! Wired: the pruning tables are consulted by `pipeline.rs:1627`
//! (`pass_disabled_by_special_seeds`) and `pipeline.rs:10498` (`run_pass`).
//! They only fire under `SeedFlags::SKYBLOCK`, so a classic world runs the
//! byte-identical ledger — both classic world-hash pins stay; `a == b` untouched.

use crate::seeds::{MicroSeedFlags, SeedFlags};
use crate::tile::{FLAG_ACTIVE, FLAG_FULLBRIGHT, FLAG_HALF_BRICK};
use crate::tiledata::{TILE_COUNT, WALL_COUNT};
use crate::world::World;

/// `Skyblock.denyAllGeneration` (`WorldGen.cs:3084`) — true for every
/// skyblock world. The 73 passes whose body gates on it (the C# anchor
/// census, `AddPasses` `:11536-22689`, mapped to the port's `VANILLA_CHAIN`
/// names). TerrainPass is a class pass with no inline gate (it always runs;
/// the Skyblock pass clears its tiles), so it is NOT here; the `Dunes` pass is
/// added unconditionally and runs its dungeon-setup prefix before its own
/// `!Skyblock.denyAllGeneration` gate (`WorldGen.cs:11551-11560`), so it is
/// body-gated in `step_dunes`, not pruned here. `Cave Walls` (`:17833-17838`)
/// pokes `Main.tileSolid` 162/226/232 before its `!denyAllGeneration` gate
/// (A06-0116), so it is body-gated in `step_cave_walls`, not pruned here.
pub(crate) const SKYBLOCK_DENY_ALL_PASSES: &[&str] = &[
    "Ocean Sand",                     // :11614
    "Sand Patches",                   // :11689
    "Tunnels",                        // :11718
    "Mount Caves",                    // :11784
    "Dirt Wall Backgrounds",          // :11858
    "Rocks In Dirt",                  // :11896
    "Dirt In Rocks",                  // :11926
    "Clay",                           // :11959
    "Small Holes",                    // :12008
    "Dirt Layer Caves",               // :12067
    "Rock Layer Caves",               // :12107
    "Surface Caves",                  // :12162
    "Wavy Caves",                     // :12271
    "Generate Ice Biome",             // :12312
    "Grass",                          // :12423
    "Mud Caves To Grass",             // :12468
    "Full Desert",                    // :12500
    "Mushroom Patches",               // :12544
    "Marble",                         // :12757
    "Granite",                        // :12839
    "Dirt To Mud",                    // :13123
    "Silt",                           // :13143
    "Shinies",                        // :13182
    "Webs",                           // :13607
    "Underworld",                     // :13645
    "Corruption",                     // :13866
    "Lakes",                          // :14556
    "Slush",                          // :14697
    "Dungeon",                        // :14757
    "Mountain Caves",                 // :14873
    "Beaches",                        // :14888
    "Gems",                           // :15050
    "Gravitating Sand",               // :15138
    "Create Ocean Caves",             // :15167
    "Shimmer",                        // :15195
    "Clean Up Dirt",                  // :15246
    "Pyramids",                       // :15360
    "Dirt Rock Wall Runner",          // :15461
    "Living Trees",                   // :15476
    "Wood Tree Walls",                // :15717
    "Altars",                         // :15750
    "Wet Jungle",                     // :15810
    "Jungle Temple",                  // :15834
    "Hives",                          // :15927
    "Jungle Chests",                  // :15977
    "Settle Liquids",                 // :16132
    "Remove Water From Sand",         // :16211
    "Oasis",                          // :16243
    "Shell Piles",                    // :16266
    "Wall Variety",                   // :16697
    "Jungle Chests Placement",        // :17211
    "Water Chests",                   // :17245
    "Spider Caves",                   // :17356
    "Gem Caves",                      // :17428
    "Moss",                           // :17472
    "Temple",                         // :17701
    "Jungle Trees",                   // :17840
    "Quick Cleanup",                  // :17875
    "Hellforge",                      // :18187
    "Spreading Grass",                // :18237
    "Surface Ore and Stone",          // :18447
    "Grass Wall",                     // :19589
    "Herbs",                          // :19964
    "Dye Plants",                     // :19981
    "Gems In Ice Biome",              // :20697
    "Random Gems",                    // :20729
    "Muds Walls In Jungle",           // :20813
    "Larva",                          // :20868
    "Micro Biomes",                   // :20901
    "Settle Liquids Again",           // :21246
    "Cactus, Palm Trees, & Coral",    // :21310
    "Lihzahrd Altars",                // :21943
    "Water Plants",                   // :21973
];

/// `Skyblock.denySomeGeneration` (`WorldGen.cs:3086-3100`) — the 21 passes
/// whose body gates on it. They run under a skyblock world ONLY when one of
/// the eight micro-seeds below is on, or extraLivingTrees with none of them.
/// `SmoothWorld` (`:16518`) is NOT one of them: its body has no
/// `denySomeGeneration` wrapper (only its `addTeleporters` sub-branch does),
/// so it runs on every skyblock world.
pub(crate) const SKYBLOCK_DENY_SOME_PASSES: &[&str] = &[
    "Waterfalls",                         // :16610
    "Ice",                                // :16667
    "Life Crystals",                      // :16755
    "Statues",                            // :16853
    "Buried Chests",                      // :16971
    "Surface Chests",                     // :17130
    "Pots",                               // :17996
    "Place Fallen Log",                   // :18513
    "Traps",                              // :18657
    "Piles",                              // :18788
    "Sunflowers",                         // :19898
    "Planting Trees",                     // :19940
    "Webs And Honey",                     // :19995
    "Weeds",                              // :20064
    "Glowing Mushrooms and Jungle Plants", // :20122
    "Jungle Plants",                      // :20165
    "Vines",                              // :20193
    "Flowers",                            // :20447
    "Mushrooms",                          // :20599
    "Moss Grass",                         // :20769
    "Tile Cleanup",                       // :21520
];

/// `Skyblock.denySomeGeneration` (`WorldGen.cs:3086-3100`): true when
/// skyblock AND none of the eight listed micro-seeds is on AND
/// extraLivingTrees is off. The eight: worldIsFrozen, surfaceIsDesert,
/// surfaceIsMushrooms, worldIsInfected, hallowOnTheSurface, noInfection,
/// extraFloatingIslands, extraLiquid.
pub(crate) fn deny_some_generation(flags: SeedFlags, micro: MicroSeedFlags) -> bool {
    if !flags.contains(SeedFlags::SKYBLOCK) {
        return false;
    }
    let any_of_eight = micro.intersects(
        MicroSeedFlags::WORLD_IS_FROZEN
            | MicroSeedFlags::SURFACE_IS_DESERT
            | MicroSeedFlags::SURFACE_IS_MUSHROOMS
            | MicroSeedFlags::WORLD_IS_INFECTED
            | MicroSeedFlags::HALLOW_ON_THE_SURFACE
            | MicroSeedFlags::NO_INFECTION
            | MicroSeedFlags::EXTRA_FLOATING_ISLANDS
            | MicroSeedFlags::EXTRA_LIQUID,
    );
    if any_of_eight {
        return false;
    }
    !micro.contains(MicroSeedFlags::EXTRA_LIVING_TREES)
}

/// `Skyblock.denyFloatingIslands` (`WorldGen.cs:3040-3050`): skyblock AND
/// NOT extraFloatingIslands.
pub(crate) fn deny_floating_islands(flags: SeedFlags, micro: MicroSeedFlags) -> bool {
    flags.contains(SeedFlags::SKYBLOCK) && !micro.contains(MicroSeedFlags::EXTRA_FLOATING_ISLANDS)
}

/// `Skyblock.spawnSolidifier` (`WorldGen.cs:3052-3066`): skyblock AND
/// (tenthAnniversary OR NOT getGoodWorld).
pub(crate) fn spawn_solidifier(flags: SeedFlags) -> bool {
    if !flags.contains(SeedFlags::SKYBLOCK) {
        return false;
    }
    if flags.contains(SeedFlags::TENTH_ANNIVERSARY) {
        return true;
    }
    !flags.contains(SeedFlags::FOR_THE_WORTHY)
}

/// `Skyblock.spawnShimmerPool` (`WorldGen.cs:3068-3082`): the same gate as
/// spawnSolidifier (the C# bodies are identical).
pub(crate) fn spawn_shimmer_pool(flags: SeedFlags) -> bool {
    spawn_solidifier(flags)
}

/// Is `vanilla` pruned by the skyblock gates? The denyAll list always prunes
/// under skyblock; the denySome list prunes when `denySomeGeneration` holds.
/// Called from `pass_disabled_by_special_seeds` (the classic/dualDungeons
/// arms run first; this is the skyblock arm).
pub(crate) fn skyblock_prunes(vanilla: &str, flags: SeedFlags, micro: MicroSeedFlags) -> bool {
    if !flags.contains(SeedFlags::SKYBLOCK) {
        return false;
    }
    if SKYBLOCK_DENY_ALL_PASSES.contains(&vanilla) {
        return true;
    }
    if SKYBLOCK_DENY_SOME_PASSES.contains(&vanilla) {
        return deny_some_generation(flags, micro);
    }
    false
}

/// The `WorldGen.Skyblock` statics (`WorldGen.cs:3016-3219`) — the runtime
/// tile-presence ledger the skyblock shop/spawn conditions read. The C#
/// statics are world-global; the port carries them on the generator's world
/// state. `ScanTiles` (`:3191-3218`) fills `hasTile`/`hasWall`/
/// `currentActiveTiles` from the 40-margin interior; `Calculate`
/// (`:3102-3189`) derives the no* flags + lowTiles from them.
#[derive(Clone, Debug)]
pub(crate) struct SkyblockState {
    pub no_altars: bool,
    pub no_dungeon: bool,
    pub no_temple: bool,
    pub no_hellstone: bool,
    pub no_fossils: bool,
    pub no_life_crystals: bool,
    pub no_hellforge: bool,
    pub low_tiles: bool,
    pub has_tile: Vec<bool>,
    pub has_wall: Vec<bool>,
    pub current_active_tiles: i32,
}

impl Default for SkyblockState {
    /// The field initialisers (`WorldGen.cs:3018-3038`): all no* false, lowTiles
    /// false, the has* arrays sized to the ID counts, currentActiveTiles 0.
    fn default() -> Self {
        SkyblockState {
            no_altars: false,
            no_dungeon: false,
            no_temple: false,
            no_hellstone: false,
            no_fossils: false,
            no_life_crystals: false,
            no_hellforge: false,
            low_tiles: false,
            has_tile: vec![false; TILE_COUNT],
            has_wall: vec![false; WALL_COUNT],
            current_active_tiles: 0,
        }
    }
}

impl SkyblockState {
    /// `Skyblock.Calculate` (`WorldGen.cs:3102-3189`) — derive the no* flags
    /// from the scanned has* arrays, then lowTiles from the active-tile
    /// fraction, and clear the dungeon anchor when `noDungeon`
    /// (`:3180-3184`: `Main.dungeonX = -1; Main.dungeonY = -1;`).
    /// `is_dungeon_tile`/`is_dungeon_wall` are the `Main.tileDungeon`/
    /// `Main.wallDungeon` sets; `skyblock_world` is `Main.skyblockWorld`.
    /// Returns whether `lowTiles` flipped (`:3166-3170` `bool flag = lowTiles;
    /// ...` and `:3185-3188` `if (lowTiles != flag) NetMessage.SendData(7);`);
    /// the runtime twin (`World::scan_skyblock_low_tiles`) arms
    /// `World::world_info_sync_pending` on that flip (A06-0060).
    pub fn calculate(
        &mut self,
        world: &mut World,
        max_x: i32,
        max_y: i32,
        skyblock_world: bool,
        is_dungeon_tile: impl Fn(u16) -> bool,
        is_dungeon_wall: impl Fn(u16) -> bool,
    ) -> bool {
        // `:3104-3110`: reset the no* flags to true.
        self.no_altars = true;
        self.no_dungeon = true;
        self.no_temple = true;
        self.no_hellstone = true;
        self.no_fossils = true;
        self.no_life_crystals = true;
        self.no_hellforge = true;
        // `:3111-3148`: the tile scan unsets the matching no* flag.
        for i in 0..TILE_COUNT {
            if self.has_tile[i] {
                let t = i as u16;
                if is_dungeon_tile(t) {
                    self.no_dungeon = false;
                }
                if t == 26 {
                    self.no_altars = false;
                }
                if t == 226 {
                    self.no_temple = false;
                }
                if t == 58 {
                    self.no_hellstone = false;
                }
                if t == 404 {
                    self.no_fossils = false;
                }
                if t == 12 {
                    self.no_life_crystals = false;
                }
                if t == 77 || t == 133 {
                    self.no_hellforge = false;
                }
            }
        }
        // `:3149-3162`: the wall scan.
        for j in 0..WALL_COUNT {
            if self.has_wall[j] {
                let w = j as u16;
                if is_dungeon_wall(w) {
                    self.no_dungeon = false;
                }
                if w == 87 {
                    self.no_temple = false;
                }
            }
        }
        // `:3163-3171`: lowTiles from the active fraction (< 0.1).
        let num = max_x * max_y;
        let num2 = self.current_active_tiles as f32 / num as f32;
        self.current_active_tiles = 0;
        let flag = self.low_tiles;
        self.low_tiles = false;
        if num2 < 0.1 && skyblock_world {
            self.low_tiles = true;
        }
        let low_tiles_changed = self.low_tiles != flag;
        // `:3172-3179`: clear the has* arrays.
        for t in self.has_tile.iter_mut() {
            *t = false;
        }
        for w in self.has_wall.iter_mut() {
            *w = false;
        }
        // `:3180-3184`: `if (noDungeon) { Main.dungeonX = -1; Main.dungeonY = -1; }`
        // — no dungeon on this world clears the dungeon anchor.
        if self.no_dungeon {
            world.dungeon_x = -1;
            world.dungeon_y = -1;
        }
        low_tiles_changed
    }

    /// `Skyblock.ScanTiles` (`WorldGen.cs:3191-3218`) — count the active
    /// tiles + record the has* presence over the 40-margin interior.
    pub fn scan_tiles(&mut self, world: &crate::world::World) {
        self.current_active_tiles = 0;
        for t in self.has_tile.iter_mut() {
            *t = false;
        }
        for w in self.has_wall.iter_mut() {
            *w = false;
        }
        let num = world.width - 40;
        let num3 = world.height - 40;
        for k in 40..num {
            for l in 40..num3 {
                if let Some(t) = world.tile(k, l) {
                    if t.active() {
                        self.current_active_tiles += 1;
                        self.has_tile[t.kind as usize] = true;
                    }
                    self.has_wall[t.wall as usize] = true;
                }
            }
        }
    }
}

/// `WorldGen.beachDistance` (`WorldGen.cs:4058`) = 380.
const BEACH_DISTANCE: i32 = 380;

/// `LandmassDataType` (`WorldBuilding/LandmassDataType.cs:3-8`) — the kind
/// tag on a [`LandmassData`] ledger entry.
#[allow(clippy::enum_variant_names)]
#[allow(dead_code)] // `ExtraLiquidBubbleSquare` belongs to the bubble pass, not this lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LandmassDataType {
    /// `LandmassDataType.RoundLandmass` (`:5`) — the `DoRoundLandMasses`
    /// circles (`WorldGen.cs:2878`, `:2926`; the pushes in
    /// [`super::micro_grass`]).
    RoundLandmass,
    /// `LandmassDataType.SkyblockIsland` (`:6`) — the island placer
    /// (`WorldGen.cs:23812`; the push in `skyblock_island`).
    SkyblockIsland,
    /// `LandmassDataType.ExtraLiquidBubbleSquare` (`:7`) — the extra-liquid
    /// pass (`WorldGen.cs:1784`), not written by this lane.
    ExtraLiquidBubbleSquare,
}

/// `LandmassData` (`WorldBuilding/LandmassData.cs:5-28`) — the skyblock
/// island ledger entry (`GenVars.landmassData`, `WorldGen.cs:23810-23818`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct LandmassData {
    /// `LandmassData.DataType` (`LandmassData.cs:7`) — which pass wrote the
    /// entry: the island placer writes
    /// [`LandmassDataType::SkyblockIsland`] (`WorldGen.cs:23812`), the
    /// round-mass pass [`LandmassDataType::RoundLandmass`] (`:2878`, `:2926`).
    pub data_type: LandmassDataType,
    pub position: (f32, f32),
    pub radius_or_half_size: i32,
    pub style: i32,
    pub extra_data: i32,
}

/// `WorldGen.InWorld(int, int, int fluff)` (`WorldGen.cs:9640-9647`).
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// `WorldGen.SolidTile(int, int)` (`WorldGen.cs:70872-70893`) — the strict
/// solid test (active + tileSolid + !tileSolidTop + !halfBrick + slope 0 +
/// !inActive); an out-of-bounds tile reads as not solid (`World.tile` returns
/// `None` only outside the grid; the C# index throw is caught and falls
/// through to `return false`, and the dense Rust grid has no null tiles).
fn solid_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && crate::tiledata::TILE_SOLID.has(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
}

/// `WorldGen.isTileSurroundedBySolidTiles` (`WorldGen.cs:23921-23934`) — the
/// 3×3 `SolidTile3` test (the loose solid: active + !inactive + tileSolid +
/// !tileSolidTop, no slope/half-brick term).
fn tile_surrounded_by_solid(world: &World, i: i32, j: i32) -> bool {
    for k in i - 1..=i + 1 {
        for l in j - 1..=j + 1 {
            let ok = world.tile(k, l).is_some_and(|t| {
                t.active()
                    && !t.inactive()
                    && crate::tiledata::TILE_SOLID.has(t.kind)
                    && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
            });
            if !ok {
                return false;
            }
        }
    }
    true
}

/// `Tile.anyShimmer()` (`Tile.cs:428-435`) — liquid > 0 AND the shimmer bit.
fn any_shimmer(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Shimmer
    })
}

/// `WorldGen.IsTileNearby` (`WorldGen.cs:8810-8832`) — any active `kind` in
/// the square radius (the 235 stride-3 special case kept).
fn is_tile_nearby(world: &World, x: i32, y: i32, kind: u16, distance: i32) -> bool {
    let stride = if kind == 235 { 3 } else { 1 };
    let mut i = x - distance;
    while i <= x + distance {
        for j in y - distance..=y + distance {
            if in_world(world, i, j, 0)
                && world.tile(i, j).is_some_and(|t| t.active() && t.kind == kind)
            {
                return true;
            }
        }
        i += stride;
    }
    false
}

/// The island's tile write — `Main.tile[m,n].active(true); type = …` then
/// `SquareTileFrame` (the port's deferred post-pipeline framing seam; the
/// dirt/stone/sand kinds merge through their sets, so the stored frames stay
/// 0 until the framer runs — the mini_biomes/temple convention).
fn set_island_tile(world: &mut World, x: i32, y: i32, kind: u16) {
    if let Some(t) = world.tile_mut(x, y) {
        t.flags |= FLAG_ACTIVE;
        t.kind = kind;
    }
}

/// `WorldGen.SkyblockIsland` (`WorldGen.cs:23021-23820`) — place one skyblock
/// island: the proximity veto, the style-dependent tile/wall palette, the
/// two drifting ellipsoid blobs (the dirt body + the inner retype/liquid
/// core), the stalactite drip, the shimmer pool (style 1), the wall backing,
/// the solidifier/monolith/music-box objects, the cloud puffs and the grass
/// fringe. Returns false when the proximity check vetoes the site.
///
/// `rng` is the pass stream (`WorldGen.genRand`); `flags`/`micro` gate the
/// notTheBees/crimson/drunk palette arms and the spawnSolidifier object;
/// `underworld_layer` is `Main.UnderworldLayer` (`maxTilesY - 200`).
pub(crate) fn skyblock_island(
    world: &mut World,
    rng: &mut super::Rng,
    flags: SeedFlags,
    micro: MicroSeedFlags,
    i: i32,
    j: i32,
    island_style: i32,
    extra_data: i32,
    force_proximity_check: bool,
    landmass: &mut Vec<LandmassData>,
) -> bool {
    let max_x = world.width;
    let max_y = world.height;
    let world_surface = world.world_surface;
    let underworld_layer = max_y - 200;
    // `:23080-23092`: the proximity veto (forced, or any style > 1).
    if force_proximity_check || island_style > 1 {
        for k in i - 200..=i + 200 {
            for l in j - 100..=j + 100 {
                if in_world(world, k, l, 0) && world.tile(k, l).is_some_and(|t| t.active()) {
                    return false;
                }
            }
        }
    }
    // `:23093-23103`: the palette defaults.
    let mut num = rng.range(220, 250) as f64; // the blob budget
    let mut num2 = 4.5f64; // the x ellipse scale
    let mut num3 = 4.0f64; // the y ellipse scale
    let mut num4 = 0u16; // the inner retype kind
    let mut num5 = -1i32; // the liquid type (-1 = no liquid)
    let mut num6 = -1i32; // the grass-fringe kind (-1 = none)
    let mut num7 = 189u16; // the body tile (cloud)
    let mut num8 = 189u16; // the cloud-puff tile A
    let mut num9 = 196u16; // the cloud-puff tile B
    let mut num10 = 73u16; // the backing wall
    let num11 = 56u16; // the shimmer-rim tile
    // `:23104-23116`: the underworld / notTheBees overrides.
    if island_style <= 1 || island_style == 13 {
        if j > underworld_layer {
            num4 = 57;
        } else if flags.contains(SeedFlags::NOT_THE_BEES) && (island_style == 0 || island_style == 13) {
            num4 = 59;
            num7 = 225;
            num10 = 86;
        }
    }
    // `:23117-23132`: the style switch (the budget + ellipse scales).
    match island_style {
        1 => {
            num = rng.range(145, 156) as f64;
            num2 = 2.25;
            num3 = 1.75;
        }
        0 | 13 => {}
        _ => {
            num = rng.range(145, 156) as f64;
            num2 = 2.5;
            num3 = 2.5;
        }
    }
    // `:23133-23220`: the per-style palette.
    if island_style == 2 {
        num4 = if (j as f64) > world_surface { 161 } else { 147 };
        num9 = 460;
    }
    if island_style == 3 {
        num4 = 53;
        num9 = 189;
    }
    if island_style == 4 {
        if j > underworld_layer {
            num4 = 57;
            num6 = 633;
            num9 = 717;
        } else if (j as f64) > world_surface {
            num4 = 1;
        } else {
            num6 = 2;
        }
    }
    if island_style == 5 {
        if (j as f64) > world_surface {
            num4 = 117;
        } else {
            num6 = 109;
        }
    }
    if island_style == 6 {
        if (j as f64) > world_surface {
            num4 = 25;
        } else {
            num6 = 23;
        }
    }
    if island_style == 7 {
        if (j as f64) > world_surface {
            num4 = 203;
        } else {
            num6 = 199;
        }
    }
    if island_style == 8 {
        num4 = 59;
        num6 = 70;
    }
    if island_style == 9 {
        num5 = 0;
        num7 = 196;
        num8 = 196;
        num9 = 189;
    }
    if island_style == 10 {
        num5 = 1;
        num9 = 189;
        num7 = 717;
    }
    if island_style == 11 {
        num5 = 2;
        num9 = 189;
    }
    if island_style == 12 {
        num5 = 3;
        num9 = 189;
    }
    // `:23221-23224`: the deep cloud-puff swap.
    if num9 == 196 && (j as f64) > (world.rock_layer + underworld_layer as f64) / 2.0 {
        num9 = 717;
    }
    // `:23225-23241`: the blob drift setup.
    let mut num12 = num;
    let mut num13 = rng.range(20, 30) as f64;
    let num14 = num;
    let mut num15 = i; // min x
    let mut num16 = i; // max x
    let mut num17 = j; // min y
    let mut num18 = j; // max y
    let mut pos = super::snake_math::Vec2::new(i as f64, j as f64);
    let mut vel = super::snake_math::Vec2::new(rng.range(-20, 21) as f64 * 0.2, 0.0);
    while vel.x > -2.0 && vel.x < 2.0 {
        vel.x = rng.range(-20, 21) as f64 * 0.2;
    }
    vel.y = rng.range(-20, -10) as f64 * 0.02;
    // `:23242-23332`: the first blob (the dirt/cloud body).
    while num > 0.0 && num13 > 0.0 {
        num -= rng.range(0, 4) as f64;
        num13 -= 1.0;
        let mut x_lo = (pos.x - num * 0.5) as i32;
        let mut x_hi = (pos.x + num * 0.5) as i32;
        let mut y_lo = (pos.y - num * 0.5) as i32;
        let mut y_hi = (pos.y + num * 0.5) as i32;
        if x_lo < 0 {
            x_lo = 0;
        }
        if x_hi > max_x {
            x_hi = max_x;
        }
        if y_lo < 0 {
            y_lo = 0;
        }
        if y_hi > max_y {
            y_hi = max_y;
        }
        num12 = num * rng.range(80, 120) as f64 * 0.01;
        let mut surface = pos.y + 1.0;
        for m in x_lo..x_hi {
            if rng.range(0, 2) == 0 {
                surface += rng.range(-1, 2) as f64;
            }
            if surface < pos.y {
                surface = pos.y;
            }
            if surface > pos.y + 2.0 {
                surface = pos.y + 2.0;
            }
            for n in y_lo..y_hi {
                if !in_world(world, m, n, 5) || !((n as f64) > surface + 1.0) {
                    continue;
                }
                let dx = (m as f64 - pos.x).abs();
                let dy = (n as f64 - pos.y).abs() * num2;
                if (dx * dx + dy * dy).sqrt() < num12 * 0.4 {
                    if m < num15 {
                        num15 = m;
                    }
                    if m > num16 {
                        num16 = m;
                    }
                    if n < num17 {
                        num17 = n;
                    }
                    if n > num18 {
                        num18 = n;
                    }
                    set_island_tile(world, m, n, num7);
                }
            }
        }
        pos = pos + vel;
        vel.x += rng.range(-20, 21) as f64 * 0.05;
        if vel.x > 1.0 {
            vel.x = 1.0;
        }
        if vel.x < -1.0 {
            vel.x = -1.0;
        }
        if vel.y > 0.2 {
            vel.y = -0.2;
        }
        if vel.y < -0.2 {
            vel.y = -0.2;
        }
    }
    // `:23333-23377`: the stalactite drip under the body.
    let mut num26 = num15 + rng.range(0, 5);
    while num26 < num16 {
        let mut num27 = num18 + 10;
        while !world.tile(num26, num27).is_some_and(|t| t.active()) {
            num27 -= 1;
            if num27 <= 0 {
                break;
            }
        }
        if num27 <= 0 {
            num26 += rng.range(0, 5);
            continue;
        }
        num27 += rng.range(-3, 4);
        let num28 = rng.range(4, 8);
        let mut num29 = num7;
        if rng.range(0, 4) == 0 {
            num29 = num9;
        }
        for x in num26 - num28..=num26 + num28 {
            for y in num27 - num28..=num27 + num28 {
                if in_world(world, x, y, 5) && y > num17 {
                    let dx = (x - num26).abs() as f64;
                    let dy = (y - num27).abs() as f64 * 2.0;
                    if (dx * dx + dy * dy).sqrt() < (num28 + rng.range(0, 2)) as f64 {
                        set_island_tile(world, x, y, num29);
                    }
                }
            }
        }
        num26 += rng.range(num28, (num28 as f64 * 1.5) as i32);
    }
    // `:23378-23479`: the second blob (the inner retype / liquid core).
    num = num14 * 0.800000011920929;
    num12 = num;
    num13 = rng.range(10, 15) as f64;
    pos.x = i as f64;
    pos.y = num17 as f64;
    vel.x = rng.range(-20, 21) as f64 * 0.2;
    while vel.x > -2.0 && vel.x < 2.0 {
        vel.x = rng.range(-20, 21) as f64 * 0.2;
    }
    vel.y = rng.range(-20, -10) as f64 * 0.02;
    while num > 0.0 && num13 > 0.0 {
        num -= rng.range(0, 4) as f64;
        num13 -= 1.0;
        let mut x_lo = (pos.x - num * 0.5) as i32;
        let mut x_hi = (pos.x + num * 0.5) as i32;
        let y_lo = num17 - 1;
        let mut y_hi = (pos.y + num * 0.5) as i32;
        if x_lo < 0 {
            x_lo = 0;
        }
        if x_hi > max_x {
            x_hi = max_x;
        }
        let y_lo = if y_lo < 0 { 0 } else { y_lo };
        if y_hi > max_y {
            y_hi = max_y;
        }
        num12 = num * rng.range(80, 120) as f64 * 0.01;
        let mut surface = pos.y + 1.0;
        for m in x_lo..x_hi {
            if rng.range(0, 2) == 0 {
                surface += rng.range(-1, 2) as f64;
            }
            if surface < pos.y {
                surface = pos.y;
            }
            if surface > pos.y + 2.0 {
                surface = pos.y + 2.0;
            }
            for n in y_lo..y_hi {
                if !in_world(world, m, n, 5) || !((n as f64) > surface) {
                    continue;
                }
                let dx = (m as f64 - pos.x).abs();
                let dy = (n as f64 - pos.y).abs() * num3;
                if (dx * dx + dy * dy).sqrt() < num12 * 0.4
                    && world.tile(m, n).is_some_and(|t| t.kind == num7)
                {
                    if num5 >= 0 {
                        if let Some(t) = world.tile_mut(m, n) {
                            t.liquid = u8::MAX;
                            t.set_liquid_kind(match num5 {
                                1 => crate::tile::LiquidKind::Lava,
                                2 => crate::tile::LiquidKind::Honey,
                                3 => crate::tile::LiquidKind::Shimmer,
                                _ => crate::tile::LiquidKind::Water,
                            });
                            t.flags &= !FLAG_ACTIVE;
                        }
                    } else if let Some(t) = world.tile_mut(m, n) {
                        t.kind = num4;
                    }
                }
            }
        }
        if num5 >= 0 {
            pos.x += vel.x;
            pos.y -= 0.5;
        } else {
            pos = pos + vel;
            vel.x += rng.range(-20, 21) as f64 * 0.05;
        }
        if vel.x > 1.0 {
            vel.x = 1.0;
        }
        if vel.x < -1.0 {
            vel.x = -1.0;
        }
        if vel.y > 0.2 {
            vel.y = -0.2;
        }
        if vel.y < -0.2 {
            vel.y = -0.2;
        }
    }
    // `:23480-23538`: the liquid-surface / retype tidy sweep.
    let mut num39 = num15 + rng.range(0, 5);
    while num39 < num16 {
        let mut num40 = num18;
        if num5 >= 0 {
            while world.tile(num39, num40).is_some_and(|t| t.liquid == 0) && num39 < num16 {
                num40 -= 1;
                if num40 < num17 {
                    num40 = num18;
                    num39 += rng.range(1, 4);
                }
            }
        } else {
            while world
                .tile(num39, num40)
                .is_some_and(|t| !t.active() || t.kind != num4)
                && num39 < num16
            {
                num40 -= 1;
                if num40 < num17 {
                    num40 = num18;
                    num39 += rng.range(1, 4);
                }
            }
        }
        if num39 >= num16 {
            continue;
        }
        num40 += rng.range(0, 4);
        let num41 = rng.range(2, 8);
        let num42 = num7;
        for x in num39 - num41..=num39 + num41 {
            for y in num40 - num41..=num40 + num41 {
                if !in_world(world, x, y, 5) || y <= num17 {
                    continue;
                }
                let dx = (x - num39).abs() as f64;
                let dy = (y - num40).abs() as f64 * 2.0;
                if (dx * dx + dy * dy).sqrt() < num41 as f64 {
                    if let Some(t) = world.tile_mut(x, y) {
                        t.kind = num42;
                        if num5 >= 0 {
                            t.flags |= FLAG_ACTIVE;
                        }
                    }
                }
            }
        }
        num39 += rng.range(num41, (num41 as f64 * 1.5) as i32);
    }
    // `:23539-23643`: the shimmer pool (style 1 only).
    if island_style == 1 {
        num = rng.range(40, 51) as f64;
        num12 = num;
        num13 = rng.range(3, 5) as f64;
        pos.x = i as f64;
        pos.y = num17 as f64;
        vel.x = rng.range(-20, 21) as f64 * 0.2;
        while vel.x > -2.0 && vel.x < 2.0 {
            vel.x = rng.range(-20, 21) as f64 * 0.2;
        }
        while num > 0.0 && num13 > 0.0 {
            num -= rng.range(0, 4) as f64;
            num13 -= 1.0;
            let mut x_lo = (pos.x - num * 0.5) as i32;
            let mut x_hi = (pos.x + num * 0.5) as i32;
            let y_lo = num17 - 1;
            let mut y_hi = (pos.y + num * 0.5) as i32;
            if x_lo < 0 {
                x_lo = 0;
            }
            if x_hi > max_x {
                x_hi = max_x;
            }
            let y_lo = if y_lo < 0 { 0 } else { y_lo };
            if y_hi > max_y {
                y_hi = max_y;
            }
            num12 = num * rng.range(80, 120) as f64 * 0.01;
            let mut surface = pos.y + 1.0;
            for m in x_lo..x_hi {
                if surface < pos.y {
                    surface = pos.y;
                }
                if surface > pos.y + 2.0 {
                    surface = pos.y + 2.0;
                }
                for n in y_lo..y_hi {
                    if !in_world(world, m, n, 5) {
                        continue;
                    }
                    if (n as f64) > surface {
                        let dx = (m as f64 - pos.x).abs();
                        let dy = (n as f64 - pos.y).abs() * 1.3;
                        let dist = (dx * dx + dy * dy).sqrt();
                        if dist < num12 * 0.4 {
                            if !any_shimmer(world, m, n) {
                                set_island_tile(world, m, n, num11);
                            }
                            if !any_shimmer(world, m, n + 1) {
                                set_island_tile(world, m, n + 1, num11);
                            }
                        }
                        if dist < num12 * 0.3 {
                            if let Some(t) = world.tile_mut(m, n) {
                                t.flags &= !FLAG_ACTIVE;
                                t.liquid = u8::MAX;
                                t.set_liquid_kind(crate::tile::LiquidKind::Shimmer);
                            }
                            if world.tile(m, n - 1).is_some_and(|t| t.active()) {
                                if let Some(t) = world.tile_mut(m, n - 1) {
                                    t.flags &= !FLAG_ACTIVE;
                                    t.liquid = u8::MAX;
                                    t.set_liquid_kind(crate::tile::LiquidKind::Shimmer);
                                }
                            }
                        }
                    }
                    if (n as f64) > surface - 5.0 && (n as f64) <= surface {
                        if let Some(t) = world.tile_mut(m, n) {
                            t.flags &= !FLAG_ACTIVE;
                        }
                    }
                }
            }
            pos.x += vel.x;
            vel.x += rng.range(-20, 21) as f64 * 0.05;
            if vel.x > 1.0 {
                vel.x = 1.0;
            }
            if vel.x < -1.0 {
                vel.x = -1.0;
            }
        }
    }
    // `:23644-23669`: the wall backing (the 3×3 all-active-or-num10 test).
    for x in num15 - 20..=num16 + 20 {
        for y in num17 - 20..=num18 + 20 {
            if !in_world(world, x, y, 5) {
                continue;
            }
            let mut ok = true;
            for dx in x - 1..=x + 1 {
                for dy in y - 1..=y + 1 {
                    if in_world(world, dx, dy, 0) {
                        let t = world.tile(dx, dy);
                        if t.is_some_and(|t| !t.active() || (t.wall > 0 && t.wall != num10)) {
                            ok = false;
                        }
                    }
                }
            }
            if ok {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = num10;
                }
                // `:23666` `SquareWallFrame(x, y)`: `Framing.WallFrame` has no
                // generatingWorld guard — its centre reset roll rides the pass
                // stream (A06-0016). Tile half stays deferred.
                let _ = crate::framing::reframe_walls_area_with_rng(world, x, y, 1, true, &mut rng.0);
            }
        }
    }
    // `:23408-23440`: the solidifier (style 0/13, spawnSolidifier gate).
    if (island_style == 0 || island_style == 13) && spawn_solidifier(flags) {
        let mut placing = true;
        let mut budget = 10000;
        let mut radius = 20;
        while placing && budget > 0 {
            budget -= 1;
            if budget % 20 == 0 {
                radius += 1;
            }
            let x = super::snake_math::clamp_i(rng.range(i - radius, i + radius), num15, num16);
            let mut y = 6;
            if !in_world(world, x, y, 5) {
                continue;
            }
            while !world.tile(x, y).is_some_and(|t| t.active()) && y < max_y - 10 {
                y += 1;
            }
            if world.tile(x, y).is_some_and(|t| t.kind == num4) {
                y -= 1;
                place_object(world, rng, x, y, 220, 0);
                if world.tile(x, y - 1).is_some_and(|t| t.kind == 220) {
                    placing = false;
                }
            }
        }
    }
    // `:23441-23497`: the shimmer monolith + music box (style 1).
    if island_style == 1 {
        for pass in 0..2 {
            let mut placing = true;
            let mut budget = 10000;
            let mut radius = 10;
            while placing && budget > 0 {
                budget -= 1;
                if budget % 50 == 0 {
                    radius += 1;
                }
                let x = super::snake_math::clamp_i(rng.range(i - radius, i + radius), num15, num16);
                let mut y = num17 - 30;
                if !in_world(world, x, y, 5) {
                    continue;
                }
                while !world.tile(x, y).is_some_and(|t| t.active()) && y < max_y - 10 {
                    y += 1;
                }
                if !world.tile(x, y).is_some_and(|t| t.kind == num4 || t.kind == num11) {
                    continue;
                }
                y -= 1;
                if world.tile(x, y).is_some_and(|t| t.liquid != 0)
                    || world.tile(x + 2, y + 1).is_some_and(|t| t.liquid != 0)
                    || world.tile(x - 1, y + 1).is_some_and(|t| t.liquid != 0)
                {
                    continue;
                }
                match pass {
                    0 => {
                        place_object(world, rng, x, y, 658, 0);
                        if world.tile(x, y).is_some_and(|t| t.kind == 658) {
                            switch_monolith(world, x, y);
                            placing = false;
                        }
                    }
                    _ => {
                        if budget <= 2000 || !is_tile_nearby(world, x, y, 658, 10) {
                            place_object(world, rng, x, y, 139, 87);
                            if world.tile(x, y).is_some_and(|t| t.kind == 139) {
                                switch_mb(world, x, y);
                                placing = false;
                            }
                        }
                    }
                }
            }
        }
    }
    // `:23498-23523`: the cloud puffs above the island.
    let num67 = rng.range(0, 4);
    for _ in 0..=num67 {
        let x = rng.range(num15 - 5, num16 + 5);
        let y = num17 - rng.range(20, 40);
        let r = rng.range(4, 8);
        let mut kind = num8;
        if rng.range(0, 2) == 0 {
            kind = num9;
        }
        for px in x - r..=x + r {
            for py in y - r..=y + r {
                let dx = (px - x).abs() as f64;
                let dy = (py - y).abs() as f64 * 2.0;
                if (dx * dx + dy * dy).sqrt() < (r + rng.range(-1, 2)) as f64
                    && in_world(world, px, py, 0)
                {
                    set_island_tile(world, px, py, kind);
                }
            }
        }
    }
    // `:23524-23545`: the grass fringe (the num6 > 0 styles).
    if num6 > 0 {
        let mut target = 0u16;
        if num6 == 60 || num6 == 70 {
            target = 59;
        }
        if num6 == 633 {
            target = 57;
        }
        for x in num15 - 20..=num16 + 20 {
            for y in j - 50..=j + 50 {
                if in_world(world, x, y, 5)
                    && world.tile(x, y).is_some_and(|t| t.active() && t.kind == target)
                    && !tile_surrounded_by_solid(world, x, y)
                {
                    if let Some(t) = world.tile_mut(x, y) {
                        t.kind = num6 as u16;
                    }
                }
            }
        }
    }
    // `:23546-23554`: the landmass ledger entry.
    landmass.push(LandmassData {
        data_type: LandmassDataType::SkyblockIsland, // `:23812`.
        position: (i as f32, j as f32),
        radius_or_half_size: 10,
        style: island_style,
        extra_data,
    });
    true
}

/// `WorldGen.PlaceTile`'s object arm for the skyblock objects — the
/// solidifier 220 (`Place3x3`, `WorldGen.cs:60564-60568` -> `:54074-54174`),
/// the shimmer monolith 658 (`Place2xX`, `:60690-60696` -> `:40098-40157`)
/// and the music box 139 (`PlaceMB`, `:60520-60524` -> `:51808-51857`).
/// 220 and 139 are ported directly (the `Place3x3` / `PlaceMB` bodies) with
/// the `Tile.Clear` pre-clear (`:60070-60073`) and the `SquareTileFrame(i, j)`
/// tail, since the registry's `TileObject.CanPlace`/`Place` treats active
/// cut/breakable cells as free and uses broader anchor sets. 658 is
/// dispatched to [`place_2xx_monolith`] because `Place2xX`'s left-column
/// anchor ignores the registry's `TileObjectData` origin (1,2). `style` is
/// the C# `style` argument. The placement RNG is the pass `genRand` stream
/// (`rng`, `WorldGen.genRand` IS `Main.rand`, `WorldGen.cs:4445`); A06-0046
/// threads it into `TileObject.Place`'s KillTile / SlopeTile draws too.
fn place_object(world: &mut World, rng: &mut super::Rng, x: i32, y: i32, kind: u16, style: i32) {
    // `:60070-60073` — `PlaceTile`'s pre-clear of the inactive target cell
    // (`Tile.Clear(Tile | TilePaint | Slope)`, `Tile.cs:744-790` +
    // `ClearBlockPaintAndCoating` `:904-909`), before the dispatch. The 658
    // path repeats the same clear inside `place_2xx_monolith`.
    if !world.tile(x, y).is_some_and(|t| t.active()) {
        world.set_invisible_block(x, y, false);
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = 0;
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_paint(0);
            t.flags &= !FLAG_FULLBRIGHT;
            t.set_slope(0);
            t.flags &= !FLAG_HALF_BRICK;
        }
    }
    if kind == 658 {
        place_2xx_monolith(world, x, y);
        return;
    }
    match kind {
        220 => {
            place_3x3(world, x, y, kind, style);
            crate::edit::square_tile_frame_gen_legacy(world, x, y);
            return;
        }
        139 => {
            place_mb(world, x, y, kind, style);
            crate::edit::square_tile_frame_gen_legacy(world, x, y);
            return;
        }
        _ => {}
    }
    let Some(def) = crate::tileobject::def_for_tile(kind) else {
        return;
    };
    let instance = crate::tileobject::can_place(
        world,
        x,
        y,
        def,
        style,
        1,
        None,
        &mut rng.0,
        world.tile_object_random_cache,
    );
    if let Some(instance) = instance {
        crate::tileobject::place(world, &instance, &mut rng.0);
    }
}

/// `WorldGen.Place3x3` (`WorldGen.cs:54074-54174`) for the solidifier 220
/// (style 0): the 3×3 clearance box at cols `x-1..=x+1`, rows `y-2..=y` all
/// `!active`, the `SolidTile2` floor under all three columns (`:54095-54107`),
/// then the nine writes with `frameX = style*54 + col*18` and
/// `frameY = row*18`.
fn place_3x3(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    let mut flag = true;
    for col in x - 1..=x + 1 {
        for row in y - 2..=y {
            if world.tile(col, row).is_some_and(|t| t.active()) {
                flag = false;
            }
        }
    }
    for col in x - 1..=x + 1 {
        if !crate::edit::solid_tile2(world, col, y + 1) {
            flag = false;
            break;
        }
    }
    if !flag {
        return;
    }
    let num2 = (style * 18 * 3) as i16;
    for row in 0..3 {
        for col in 0..3 {
            if let Some(t) = world.tile_mut(x - 1 + col, y - 2 + row) {
                t.flags |= FLAG_ACTIVE;
                t.frame_y = (row * 18) as i16;
                t.frame_x = num2 + (col * 18) as i16;
                t.kind = kind;
            }
        }
    }
}

/// `WorldGen.PlaceMB` (`WorldGen.cs:51808-51857`) for the music box 139
/// (style 87): the 2×2 clearance box at cols `x..=x+1`, rows `y-1..=y` all
/// `!active`, the floor under both columns `active && !halfBrick &&
/// (tileSolid || tileTable)` (`:51833`), then the four writes with
/// `frameY = style*36 (+18)` and `frameX` 0/18.
fn place_mb(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    let num = x + 1;
    if num < 5 || num > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    let mut flag = true;
    for col in num - 1..=num {
        for row in y - 1..=y {
            if world.tile(col, row).is_some_and(|t| t.active()) {
                flag = false;
            }
        }
        let floor_ok = world.tile(col, y + 1).is_some_and(|t| {
            t.active()
                && !t.half_brick()
                && (crate::tiledata::TILE_SOLID.has(t.kind)
                    || crate::tileobject::is_tile_table(t.kind))
        });
        if !floor_ok {
            flag = false;
        }
    }
    if !flag {
        return;
    }
    let fy = (style * 36) as i16;
    for row in 0..2 {
        for col in 0..2 {
            if let Some(t) = world.tile_mut(x + col, y - 1 + row) {
                t.flags |= FLAG_ACTIVE;
                t.frame_y = fy + (row * 18) as i16;
                t.frame_x = (col * 18) as i16;
                t.kind = kind;
            }
        }
    }
}

/// `WorldGen.Place2xX` (`WorldGen.cs:40098-40157`) for the shimmer monolith
/// 658 (style 0), reached through `PlaceTile`'s 2xX arm (`:60690-60695`): the
/// 3×2 clearance box at cols `x..x+1`, rows `y-2..y`, the `SolidTile2` floor
/// under both columns, then the six writes with `frameX` 0/18 and `frameY`
/// `row*18`. `Place2xX` ignores `Origin`, so the port must not use the
/// registry's `TileObjectData` origin (1,2) — that anchors the right column
/// and shifts the monolith one tile west. `PlaceTile`'s clear of the inactive
/// target cell (`:60070-60073`) runs first, as in the C#.
fn place_2xx_monolith(world: &mut World, x: i32, y: i32) {
    // `:60070-60073` — `tile.Clear(Tile | TilePaint | Slope)` on the inactive
    // target cell (the monolith's bottom-left), before the dispatch.
    // `ClearBlockPaintAndCoating` (`Tile.cs:904-909`) carries the invisible
    // block bit in the world side table.
    if !world.tile(x, y).is_some_and(|t| t.active()) {
        world.set_invisible_block(x, y, false);
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = 0;
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_paint(0);
            t.flags &= !FLAG_FULLBRIGHT; // `fullbrightBlock(false)`
            t.set_slope(0);
            t.flags &= !FLAG_HALF_BRICK;
        }
    }
    let num3 = 3;
    // `:40123-40142` — the 3×2 clearance.
    let mut flag = true;
    for row in (y - num3 + 1)..(y + 1) {
        for col in x..x + 2 {
            if world.tile(col, row).is_some_and(|t| t.active()) {
                flag = false;
            }
        }
    }
    // `:40143-40155` — the floor gate and the writes.
    if flag
        && crate::edit::solid_tile2(world, x, y + 1)
        && crate::edit::solid_tile2(world, x + 1, y + 1)
    {
        for j in 0..num3 {
            for (col, fx) in [(x, 0i16), (x + 1, 18)] {
                if let Some(t) = world.tile_mut(col, y - num3 + 1 + j) {
                    t.flags |= FLAG_ACTIVE;
                    t.frame_y = (j * 18) as i16;
                    t.frame_x = fx;
                    t.kind = 658;
                }
            }
        }
    }
}

/// `WorldGen.SwitchMonolith` (`WorldGen.cs:51004-51148`) — toggle the
/// monolith family's frameY band (the 658 shimmer monolith's +54 mod 162,
/// the 410/480/509/657/720/721/725/733 ±54/56 flips). The `Wiring.SkipWire`
/// + `NetMessage.SendTileSquare` tails are runtime sync — no worldgen effect,
/// cited skip.
fn switch_monolith(world: &mut World, i: i32, j: i32) {
    let kind = world.tile(i, j).map(|t| t.kind).unwrap_or(0);
    let mut num = 2;
    let num2 = 3;
    if kind == 733 {
        num = 3;
    }
    let mut num5 = world.tile_frame_x(i, j) / 18;
    while num5 >= num {
        num5 -= num;
    }
    let mut num6 = world.tile_frame_y(i, j) / 18;
    while num6 >= num2 {
        num6 -= num2;
    }
    let (x0, y0) = (i - num5, j - num6);
    for x in x0..x0 + num {
        for y in y0..y0 + num2 {
            let Some(t) = world.tile(x, y).copied() else {
                continue;
            };
            if !t.active() {
                continue;
            }
            let f = world.tile_frame_y(x, y);
            match t.kind {
                410 => {
                    world.set_tile_frame_y(x, y, if f < 56 { f + 56 } else { f - 56 });
                }
                658 => {
                    let mut nf = f + 54;
                    if nf >= 162 {
                        nf -= 162;
                    }
                    world.set_tile_frame_y(x, y, nf);
                }
                480 | 509 | 657 | 720 | 721 | 725 | 733 => {
                    world.set_tile_frame_y(x, y, if f < 54 { f + 54 } else { f - 54 });
                }
                _ => {}
            }
        }
    }
}

/// `WorldGen.SwitchMB` (`WorldGen.cs:50958-51002`) — toggle the music box
/// 139/35's frameX ±36 band. The `Wiring.SkipWire` + `NetMessage` tails are
/// runtime sync — cited skip.
fn switch_mb(world: &mut World, i: i32, j: i32) {
    let mut num3 = world.tile_frame_y(i, j) / 18;
    while num3 >= 2 {
        num3 -= 2;
    }
    let mut num4 = world.tile_frame_x(i, j) / 18;
    if num4 >= 2 {
        num4 -= 2;
    }
    let (x0, y0) = (i - num4, j - num3);
    for x in x0..x0 + 2 {
        for y in y0..y0 + 2 {
            if world.tile(x, y).is_some_and(|t| t.active() && (t.kind == 139 || t.kind == 35)) {
                let f = world.tile_frame_x(x, y);
                world.set_tile_frame_x(x, y, if f < 36 { f + 36 } else { f - 36 });
            }
        }
    }
}

/// `WorldGen.GenerateSkyBlockWorld` (`WorldGen.cs:22724-23019`) - the
/// skyblock generator: clear every tile, roll the spawn island's centre
/// (the randomSpawn/vampire/remix/noSurface/surfaceIsInSpace bands), place
/// the spawn island (style 0), the team-based spawn islands (style 13), the
/// shimmer pool island (style 1, the spawnShimmerPool gate), the per-seed
/// extra islands (the `flag2` loop: extraLiquid 9/10/11, noInfection 4,
/// surfaceIsDesert 3, worldIsFrozen 2, hallowOnTheSurface 5, worldIsInfected
/// 6/7, surfaceIsMushrooms 8), find the spawn surface, the extraLivingTrees
/// tree, the poo/error-world tails, and the spawn-tail torches.
///
/// `rng` is the pass stream (`WorldGen.genRand`); `crimson` is
/// `WorldGen.crimson` (the evil flavour); `gv` carries the landmass ledger +
/// the spawn-randomized flag + the dungeon anchor the C# statics write. The
/// progress fractions (`num4`) are loading-screen-only — no behavioural
/// role, cited skip.
pub(crate) fn generate_skyblock_world(
    world: &mut World,
    rng: &mut super::Rng,
    flags: SeedFlags,
    micro: MicroSeedFlags,
    crimson: bool,
    gv: &mut super::pipeline::GenVars,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) {
    let max_x = world.width;
    let max_y = world.height;
    let world_surface = world.world_surface;
    let rock_layer = world.rock_layer;
    let underworld_layer = max_y - 200;
    let num = max_x / 420;
    // `:22731-22735`: the flag2 gate (any of the seven island micro-seeds).
    let flag2 = micro.intersects(
        MicroSeedFlags::EXTRA_LIQUID
            | MicroSeedFlags::NO_INFECTION
            | MicroSeedFlags::SURFACE_IS_DESERT
            | MicroSeedFlags::WORLD_IS_FROZEN
            | MicroSeedFlags::HALLOW_ON_THE_SURFACE
            | MicroSeedFlags::WORLD_IS_INFECTED
            | MicroSeedFlags::SURFACE_IS_MUSHROOMS,
    );
    // `:22738-22745`: clear every tile (active false, type 0). C# has no walls
    // yet (TerrainPass.FillColumn never writes them); the port's `fill_terrain`
    // pre-lays the baseline dirt/stone wall layer (terrain.rs "Terrain hybrid"
    // deviation), so reset the wall and its frame here too (A5-C0153) — the C#
    // loop starts from wall 0 and the Dirt Wall Backgrounds pass is pruned
    // under skyblock.
    for x in 0..max_x {
        for y in 0..max_y {
            if let Some(t) = world.tile_mut(x, y) {
                t.flags &= !FLAG_ACTIVE;
                t.kind = 0;
                t.wall = 0;
                t.wall_frame = 0;
            }
        }
    }
    // Wall extras (`0x1f` paint, `0x40` Echo, `0x80` Glow); keep the block
    // Echo bit `0x20`. Sparse map — only walk it when something is set.
    if !world.extras.is_empty() {
        let extras: Vec<(u32, u8)> = world
            .extras
            .iter()
            .map(|(&idx, &b)| (idx, b & 0x20))
            .collect();
        for (idx, b) in extras {
            world.set_extras_at(idx as usize, b);
        }
    }
    // `:22749-22783`: the spawn-centre roll (the seed bands).
    let vampire = micro.contains(MicroSeedFlags::VAMPIRISM);
    let (num5, num6) = if micro.contains(MicroSeedFlags::RANDOM_SPAWN) || vampire {
        (
            rng.range((max_x as f64 * 0.2) as i32, (max_x as f64 * 0.8) as i32),
            rng.range((world_surface + 200.0) as i32, max_y - 400),
        )
    } else if flags.contains(SeedFlags::REMIX) {
        (
            rng.range((max_x as f64 * 0.45) as i32, (max_x as f64 * 0.55) as i32),
            rng.range(underworld_layer + 80, underworld_layer + 120),
        )
    } else if micro.contains(MicroSeedFlags::NO_SURFACE) {
        (
            rng.range((max_x as f64 * 0.45) as i32, (max_x as f64 * 0.55) as i32),
            rng.range((rock_layer * 0.3) as i32, (rock_layer * 0.8) as i32),
        )
    } else if micro.contains(MicroSeedFlags::SURFACE_IS_IN_SPACE) {
        let mut lo = (max_y as f64 * 0.05) as i32;
        if lo < 100 {
            lo = 100;
        }
        let mut hi = (max_y as f64 * 0.08) as i32;
        if hi < 130 {
            hi = 130;
        }
        (
            rng.range((max_x as f64 * 0.45) as i32, (max_x as f64 * 0.55) as i32),
            rng.range(lo, hi),
        )
    } else {
        (
            rng.range((max_x as f64 * 0.45) as i32, (max_x as f64 * 0.55) as i32),
            rng.range((world_surface * 0.6) as i32, (world_surface * 0.8) as i32),
        )
    };
    // `:22785`: the spawn island (style 0).
    skyblock_island(world, rng, flags, micro, num5, num6, 0, -1, false, &mut gv.landmass_data);
    // `:22787-22806`: the team-based spawn islands (style 13, one per team).
    let mut force_proximity = false;
    if micro.contains(MicroSeedFlags::TEAM_BASED_SPAWNS) {
        force_proximity = true;
        // PlayerTeamID.Count = 6 (PlayerTeamID.cs:21); teams 1..5.
        for k in 1..6 {
            let num9 = (k - 1) as f32 / 6.0;
            let num10 = if num9 < 0.5 {
                remap_f32(num9, 0.0, 0.5, 0.1, 0.4)
            } else {
                remap_f32(num9, 0.5, 1.0, 0.6, 0.9)
            };
            let mut num13 = (max_x as f32 * num10) as i32;
            let mut budget = 100;
            loop {
                if budget < 0 {
                    break;
                }
                let yy = num6 + rng.range(-30, 30);
                let placed = skyblock_island(
                    world, rng, flags, micro, num13, yy, 13, k,
                    force_proximity, &mut gv.landmass_data,
                );
                if placed || !in_world(world, num13, num6, 100) {
                    break;
                }
                budget -= 1;
                num13 += 5 * if num13 > max_x / 2 { 1 } else { -1 };
            }
        }
    }
    // `:22809-22843`: the shimmer pool island (style 1, spawnShimmerPool).
    if spawn_shimmer_pool(flags) {
        let mut placed = false;
        let mut num16;
        for attempt in (1..=200).rev() {
            num16 = num6 + rng.range(-50, 50);
            if attempt < 25 {
                num16 = 90 + rng.range(0, 30);
            }
            let mut i2 = if num5 >= max_x / 2 {
                rng.range(BEACH_DISTANCE + 200, (max_x as f32 * 0.3) as i32)
            } else {
                rng.range((max_x as f32 * 0.7) as i32, max_x - BEACH_DISTANCE - 200)
            };
            i2 = super::snake_math::clamp_i(i2, BEACH_DISTANCE + 200, max_x - BEACH_DISTANCE - 200);
            num16 = super::snake_math::clamp_i(num16, 80, max_y - 80);
            if attempt < 100 {
                let mut num17 = rng.next_f64() as f32;
                num17 = if num17 < 0.5 {
                    remap_f32(num17, 0.0, 0.5, 0.05, 0.4)
                } else {
                    remap_f32(num17, 0.5, 1.0, 0.6, 0.95)
                };
                i2 = (max_x as f32 * num17) as i32;
            }
            if skyblock_island(world, rng, flags, micro, i2, num16, 1, -1, force_proximity, &mut gv.landmass_data) {
                placed = true;
                break;
            }
        }
        if !placed {
            let x = if num5 >= max_x / 2 {
                rng.range(BEACH_DISTANCE + 200, (max_x as f32 * 0.3) as i32)
            } else {
                rng.range((max_x as f32 * 0.7) as i32, max_x - BEACH_DISTANCE - 200)
            };
            skyblock_island(world, rng, flags, micro, x, 90, 1, -1, false, &mut gv.landmass_data);
        }
    }
    // `:22845-22859`: find the spawn surface (the first dirt-0 tile below the
    // island centre, the two fallback scans).
    let mut num16 = num6;
    while (!world.tile(num5, num16).is_some_and(|t| t.active() && t.kind == 0))
        && num16 < max_y - 1
    {
        num16 += 1;
    }
    if num16 > max_y - 10 {
        num16 = 0;
        while !world.tile(num5, num16).is_some_and(|t| t.active()) && num16 < max_y {
            num16 += 1;
        }
    }
    if num16 > max_y - 10 {
        num16 = num6;
    }
    world.spawn_x = num5;
    world.spawn_y = num16;
    // `:22861-22866`: the extra-island band ceiling.
    let mut num22 = world_surface as i32;
    if num22 < 200 {
        num22 = (200.0 + rock_layer / 2.0) as i32 / 2;
    }
    // `:22867-22992`: the per-seed extra islands (the flag2 loop).
    if flag2 {
        for l in 0..num {
            // extraLiquid: the 9/10/11 water/lava/honey islands.
            if micro.contains(MicroSeedFlags::EXTRA_LIQUID) {
                match l {
                    0 => {
                        let range0 = rng.range(BEACH_DISTANCE, max_x - BEACH_DISTANCE);
                        let range1 = rng.range(100, num22 - 50);
                        skyblock_island(world, rng, flags, micro,
                            range0,
                            range1, 9, -1, false, &mut gv.landmass_data);
                    }
                    1 => {
                        let range0 = rng.range(BEACH_DISTANCE, max_x - BEACH_DISTANCE);
                        let range1 = rng.range(num22 + 200, max_y - 70);
                        skyblock_island(world, rng, flags, micro,
                            range0,
                            range1, 10, -1, false, &mut gv.landmass_data);
                    }
                    _ => {
                        if flags.contains(SeedFlags::NOT_THE_BEES) && l == 2 {
                            let range0 = rng.range(BEACH_DISTANCE, max_x - BEACH_DISTANCE);
                            let range1 = rng.range(100, underworld_layer - 100);
                            skyblock_island(world, rng, flags, micro,
                                range0,
                                range1, 11, -1, false, &mut gv.landmass_data);
                        } else if flags.contains(SeedFlags::TENTH_ANNIVERSARY)
                            && flags.contains(SeedFlags::DRUNK) && l == 3
                        {
                            let range0 = rng.range(BEACH_DISTANCE, max_x - BEACH_DISTANCE);
                            let range1 = rng.range(num22 + 200, underworld_layer - 100);
                            skyblock_island(world, rng, flags, micro,
                                range0,
                                range1, 11, -1, false, &mut gv.landmass_data);
                        } else {
                            let mut kind_roll = rng.range(0, 4);
                            while (kind_roll == 2 && !flags.contains(SeedFlags::NOT_THE_BEES))
                                || (kind_roll == 3
                                    && (!flags.contains(SeedFlags::TENTH_ANNIVERSARY)
                                        || !flags.contains(SeedFlags::DRUNK)))
                            {
                                kind_roll = rng.range(0, 4);
                            }
                            let y = rng.range(100, underworld_layer - 100);
                            if kind_roll <= 1 {
                                kind_roll = if (y as f64) > (rock_layer + underworld_layer as f64) / 2.0 { 1 } else { 0 };
                            }
                            let range0 = rng.range(BEACH_DISTANCE, max_x - BEACH_DISTANCE);
                            skyblock_island(world, rng, flags, micro,
                                range0,
                                y, 9 + kind_roll, -1, false, &mut gv.landmass_data);
                        }
                    }
                }
            }
            // noInfection: the style-4 dirt islands. The C# call evaluates the
            // x argument first, then y (`:22908-22922`), so the x draw leads.
            if micro.contains(MicroSeedFlags::NO_INFECTION) {
                let range0 = rng.range(BEACH_DISTANCE, max_x - BEACH_DISTANCE);
                let y = if l == 0 {
                    rng.range(100, num22 - 50)
                } else if l <= num / 5 + 1 {
                    rng.range(underworld_layer + 30, max_y - 70)
                } else {
                    rng.range(100, max_y - 100)
                };
                skyblock_island(world, rng, flags, micro,
                    range0, y, 4, -1, false, &mut gv.landmass_data);
            }
            // surfaceIsDesert: the style-3 sand islands (x drawn before y).
            if micro.contains(MicroSeedFlags::SURFACE_IS_DESERT) {
                let range0 = rng.range(BEACH_DISTANCE, max_x - BEACH_DISTANCE);
                let y = if l == 0 {
                    rng.range(100, num22 - 50)
                } else {
                    rng.range(100, underworld_layer - 100)
                };
                skyblock_island(world, rng, flags, micro,
                    range0, y, 3, -1, false, &mut gv.landmass_data);
            }
            // worldIsFrozen: the style-2 snow islands (x drawn before y).
            if micro.contains(MicroSeedFlags::WORLD_IS_FROZEN) {
                let range0 = rng.range(BEACH_DISTANCE, max_x - BEACH_DISTANCE);
                let y = if l == 0 {
                    rng.range(100, num22 - 50)
                } else {
                    rng.range(100, underworld_layer - 100)
                };
                skyblock_island(world, rng, flags, micro,
                    range0, y, 2, -1, false, &mut gv.landmass_data);
            }
            // hallowOnTheSurface: the style-5 hallow islands (x drawn before y).
            if micro.contains(MicroSeedFlags::HALLOW_ON_THE_SURFACE) {
                let range0 = rng.range(BEACH_DISTANCE, max_x - BEACH_DISTANCE);
                let y = if l == 0 {
                    rng.range(100, num22 - 50)
                } else {
                    rng.range(100, underworld_layer - 100)
                };
                skyblock_island(world, rng, flags, micro,
                    range0, y, 5, -1, false, &mut gv.landmass_data);
            }
            // worldIsInfected: the style-6/7 evil islands (drunk rolls 6-8;
            // the C# argument order is x, y, style — `:22956-22985`).
            if micro.contains(MicroSeedFlags::WORLD_IS_INFECTED) {
                let drunk = flags.contains(SeedFlags::DRUNK);
                if l == 0 {
                    let range0 = rng.range(BEACH_DISTANCE, max_x - BEACH_DISTANCE);
                    let range1 = rng.range(100, num22 - 50);
                    let style = if drunk {
                        rng.range(6, 8)
                    } else if crimson {
                        7
                    } else {
                        6
                    };
                    skyblock_island(world, rng, flags, micro,
                        range0,
                        range1, style, -1, false, &mut gv.landmass_data);
                } else {
                    let range0 = rng.range(BEACH_DISTANCE, max_x - BEACH_DISTANCE);
                    let range1 = rng.range(100, underworld_layer - 100);
                    let style = if drunk {
                        rng.range(6, 8)
                    } else if crimson {
                        7
                    } else {
                        6
                    };
                    skyblock_island(world, rng, flags, micro,
                        range0,
                        range1, style, -1, false, &mut gv.landmass_data);
                }
            }
            // surfaceIsMushrooms: the style-8 mushroom islands.
            if micro.contains(MicroSeedFlags::SURFACE_IS_MUSHROOMS) {
                let range0 = rng.range(BEACH_DISTANCE, max_x - BEACH_DISTANCE);
                let range1 = rng.range(num22 + 200, underworld_layer - 100);
                skyblock_island(world, rng, flags, micro,
                    range0,
                    range1, 8, -1, false, &mut gv.landmass_data);
            }
        }
    }
    // `:22993-22994`: `Main.dungeonX = -1; Main.dungeonY = -1;` — no dungeon
    // on a skyblock world. The `GenVars` mirror keeps the same sentinel.
    world.dungeon_x = -1;
    world.dungeon_y = -1;
    gv.dungeon_x = -1;
    gv.dungeon_y = -1;
    // `:22995-23005`: the extraLivingTrees tree beside the spawn.
    if micro.contains(MicroSeedFlags::EXTRA_LIVING_TREES) {
        let mut offset = rng.range(40, 80);
        if rng.range(0, 2) == 0 {
            offset *= -1;
        }
        super::living_trees::grow_living_tree(
            world,
            rng,
            num5 + offset,
            num6,
            false,
            stock.as_deref_mut(),
        );
    }
    // `:23006-23013`: the poo / error-world tails.
    if micro.contains(MicroSeedFlags::POO_EVERYWHERE) {
        super::seed_tails::do_poo_everywhere(world, rng, flags, micro);
    }
    if micro.contains(MicroSeedFlags::ERROR_WORLD) {
        super::seed_tails::do_error_world_shuffle_blocks(world, rng, flags, micro);
    }
    // `:23014-23018`: the spawn-randomized flag + the spawn-tail torches.
    gv.world_spawn_has_been_randomized = true;
    if (num6 as f64) > world_surface && (num6 as f64) < underworld_layer as f64 {
        super::seed_tails::do_additional_changes_around_spawn_if_needed(world, rng, flags);
    }
}

/// `Utils.Remap(float, …)` — the f32 remap the team/spawn-island x bands use
/// (`WorldGen.cs:22797/:22827`, the clamped float overload `Utils.cs:345-348`).
fn remap_f32(from: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = if from < from_min {
        0.0
    } else if from > from_max {
        1.0
    } else {
        (from - from_min) / (from_max - from_min)
    };
    to_min + (to_max - to_min) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The denyAll gate prunes every listed pass under skyblock and nothing
    /// on a classic world (`WorldGen.cs:3084`).
    #[test]
    fn w4_f24_deny_all_prunes_under_skyblock() {
        let sky = SeedFlags::from(SeedFlags::SKYBLOCK);
        let classic = SeedFlags::none();
        let micro = MicroSeedFlags::none();
        for name in SKYBLOCK_DENY_ALL_PASSES {
            assert!(skyblock_prunes(name, sky, micro), "{name} should prune");
            assert!(!skyblock_prunes(name, classic, micro), "{name} classic");
        }
        assert_eq!(SKYBLOCK_DENY_ALL_PASSES.len(), 73);
        // Terrain is a class pass — never pruned by the skyblock arm.
        assert!(!skyblock_prunes("Terrain", sky, micro));
        // Dunes runs its unconditional dungeon-setup prefix (`WorldGen.cs:
        // 11553-11559`) before its body gate, so it is body-gated in
        // `step_dunes`, not pruned here.
        assert!(!SKYBLOCK_DENY_ALL_PASSES.contains(&"Dunes"));
        assert!(!skyblock_prunes("Dunes", sky, micro));
        // A06-0116: Cave Walls pokes `Main.tileSolid` 162/226/232 before its
        // `!Skyblock.denyAllGeneration` gate (`WorldGen.cs:17833-17838`), so
        // it is body-gated in `step_cave_walls`, not pruned here.
        assert!(!SKYBLOCK_DENY_ALL_PASSES.contains(&"Cave Walls"));
        assert!(!skyblock_prunes("Cave Walls", sky, micro));
    }

    /// denySomeGeneration: the eight micro-seeds each open the denySome
    /// passes; extraLivingTrees alone opens them; none of them prunes
    /// (`WorldGen.cs:3086-3100`).
    #[test]
    fn w4_f24_deny_some_reads_the_eight_seeds() {
        let sky = SeedFlags::from(SeedFlags::SKYBLOCK);
        // No micro-seed: denySome holds -> the denySome passes prune.
        assert!(deny_some_generation(sky, MicroSeedFlags::none()));
        assert!(skyblock_prunes("Flowers", sky, MicroSeedFlags::none()));
        // Each of the eight opens them.
        for bit in [
            MicroSeedFlags::WORLD_IS_FROZEN,
            MicroSeedFlags::SURFACE_IS_DESERT,
            MicroSeedFlags::SURFACE_IS_MUSHROOMS,
            MicroSeedFlags::WORLD_IS_INFECTED,
            MicroSeedFlags::HALLOW_ON_THE_SURFACE,
            MicroSeedFlags::NO_INFECTION,
            MicroSeedFlags::EXTRA_FLOATING_ISLANDS,
            MicroSeedFlags::EXTRA_LIQUID,
        ] {
            let m = MicroSeedFlags::from(bit);
            assert!(!deny_some_generation(sky, m));
            assert!(!skyblock_prunes("Flowers", sky, m));
        }
        // extraLivingTrees alone (none of the eight) also opens them.
        let trees = MicroSeedFlags::from(MicroSeedFlags::EXTRA_LIVING_TREES);
        assert!(!deny_some_generation(sky, trees));
        // A classic world never prunes via denySome.
        assert!(!deny_some_generation(SeedFlags::none(), MicroSeedFlags::none()));
        assert_eq!(SKYBLOCK_DENY_SOME_PASSES.len(), 21);
    }

    /// spawnSolidifier/spawnShimmerPool: tenthAnniversary forces true,
    /// getGoodWorld forces false, else true (`WorldGen.cs:3099-3129`).
    #[test]
    fn w4_f24_spawn_solidifier_gate() {
        let sky = SeedFlags::from(SeedFlags::SKYBLOCK);
        assert!(spawn_solidifier(sky));
        assert!(spawn_shimmer_pool(sky));
        let good = SeedFlags::from(SeedFlags::SKYBLOCK | SeedFlags::FOR_THE_WORTHY);
        assert!(!spawn_solidifier(good));
        let tenth = SeedFlags::from(SeedFlags::SKYBLOCK | SeedFlags::TENTH_ANNIVERSARY | SeedFlags::FOR_THE_WORTHY);
        assert!(spawn_solidifier(tenth));
        assert!(!spawn_solidifier(SeedFlags::none()));
        // denyFloatingIslands: skyblock without extraFloatingIslands.
        assert!(deny_floating_islands(sky, MicroSeedFlags::none()));
        assert!(!deny_floating_islands(sky, MicroSeedFlags::from(MicroSeedFlags::EXTRA_FLOATING_ISLANDS)));
    }

    /// Calculate derives the no* flags from the scanned presence
    /// (`WorldGen.cs:3102-3189`); lowTiles from the < 0.1 active fraction,
    /// and noDungeon clears the dungeon anchor (`:3180-3184`).
    #[test]
    fn w4_f24_calculate_derives_no_flags() {
        let mut world = World::new("sky".into(), 100, 100);
        world.dungeon_x = 42;
        world.dungeon_y = 43;
        let mut s = SkyblockState::default();
        // An empty world: every no* flag stays true, lowTiles true (0 < 0.1).
        s.calculate(&mut world, 100, 100, true, |_| false, |_| false);
        assert!(s.no_dungeon && s.no_altars && s.no_temple && s.no_hellstone);
        assert!(s.no_fossils && s.no_life_crystals && s.no_hellforge);
        assert!(s.low_tiles);
        assert_eq!((world.dungeon_x, world.dungeon_y), (-1, -1), "noDungeon clears the anchor");
        // Presence unsets the matching flag.
        let mut s2 = SkyblockState::default();
        s2.has_tile[26] = true; // altar
        s2.has_tile[58] = true; // hellstone
        s2.has_tile[12] = true; // life crystal
        s2.has_tile[41] = true; // dungeon tile
        s2.has_wall[87] = true; // temple wall
        s2.current_active_tiles = 5000; // 5000/10000 = 0.5 >= 0.1
        world.dungeon_x = 42;
        world.dungeon_y = 43;
        s2.calculate(&mut world, 100, 100, true, |t| t == 41, |_| false);
        assert!(!s2.no_altars);
        assert!(!s2.no_dungeon);
        assert!(!s2.no_hellstone);
        assert!(!s2.no_life_crystals);
        assert!(!s2.no_temple);
        assert!(!s2.low_tiles);
        assert_eq!((world.dungeon_x, world.dungeon_y), (42, 43), "dungeon present keeps the anchor");
        // The has* arrays clear after Calculate.
        assert!(!s2.has_tile[26]);
    }

    /// A06-0060 — `Skyblock.Calculate` reports a `lowTiles` flip
    /// (`WorldGen.cs:3166-3170,3185-3188`), so the caller knows when
    /// `NetMessage.SendData(7)` is due.
    #[test]
    fn a06_0060_calculate_reports_low_tiles_flip() {
        let mut world = World::new("sky".into(), 100, 100);
        let mut s = SkyblockState::default();
        // Empty world: false -> true.
        assert!(s.calculate(&mut world, 100, 100, true, |_| false, |_| false));
        assert!(s.low_tiles);
        // Unchanged: true -> true.
        assert!(!s.calculate(&mut world, 100, 100, true, |_| false, |_| false));
        // Dense (5000/10000 = 0.5 >= 0.1): true -> false.
        s.current_active_tiles = 5000;
        assert!(s.calculate(&mut world, 100, 100, true, |_| false, |_| false));
        assert!(!s.low_tiles);
        // Unchanged: false -> false.
        s.current_active_tiles = 5000;
        assert!(!s.calculate(&mut world, 100, 100, true, |_| false, |_| false));
    }

    /// c3369 / `WorldGen.cs:22993-22994`: `GenerateSkyBlockWorld` writes
    /// `Main.dungeonX = -1; Main.dungeonY = -1;` — the port's
    /// `World.dungeon_x/y` (and the `GenVars` mirror) take the sentinel.
    #[test]
    fn c3369_generate_skyblock_world_clears_the_dungeon_anchor() {
        use crate::worldgen::pipeline::GenVars;
        let mut world = World::new("sky".into(), 512, 512);
        world.seeds = SeedFlags::from(SeedFlags::SKYBLOCK | SeedFlags::FOR_THE_WORTHY);
        world.world_surface = 128.0;
        world.rock_layer = 256.0;
        world.dungeon_x = 123;
        world.dungeon_y = 456;
        let mut gv = GenVars::default();
        let mut rng = crate::worldgen::noise::Rng::from_seed(7);
        let flags = world.seeds;
        generate_skyblock_world(
            &mut world,
            &mut rng,
            flags,
            MicroSeedFlags::none(),
            false,
            &mut gv,
            None,
        );
        assert_eq!((world.dungeon_x, world.dungeon_y), (-1, -1));
        assert_eq!((gv.dungeon_x, gv.dungeon_y), (-1, -1));
    }

    /// A5-C0153 / `WorldGen.cs:22738-22745`: the skyblock clear loop leaves
    /// wall 0 like C# (TerrainPass never writes walls); the port's pre-laid
    /// baseline dirt/stone walls, wall frames and wall extras must be reset
    /// by `generate_skyblock_world`.
    #[test]
    fn a5_c0153_skyblock_clear_resets_prelaid_walls() {
        use crate::worldgen::pipeline::GenVars;
        let mut world = World::new("sky".into(), 512, 512);
        world.seeds = SeedFlags::from(SeedFlags::SKYBLOCK | SeedFlags::FOR_THE_WORTHY);
        world.world_surface = 128.0;
        world.rock_layer = 256.0;
        // Pre-lay the terrain baseline walls (`terrain.rs:199-220`) plus a
        // tile and wall extras on a few cells.
        for y in 0..512 {
            for x in 0..512 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = if y < 256 { 2 } else { 1 };
                    t.set_wall_frame(3, 2);
                    if y < 120 {
                        t.flags |= FLAG_ACTIVE;
                        t.kind = 1;
                    }
                }
            }
        }
        world.set_extras_at(world.index(5, 5), 0x1f | 0x20 | 0x40 | 0x80);
        world.set_extras_at(world.index(6, 6), 0x1f);
        world.set_extras_at(world.index(7, 7), 0x20);
        let mut gv = GenVars::default();
        let mut rng = crate::worldgen::noise::Rng::from_seed(7);
        let flags = world.seeds;
        generate_skyblock_world(
            &mut world,
            &mut rng,
            flags,
            MicroSeedFlags::none(),
            false,
            &mut gv,
            None,
        );
        // The spawn island sits near the centre; the corners stay empty.
        for (x, y) in (0..40)
            .flat_map(|y| (0..40).map(move |x| (x, y)))
            .chain((472..512).flat_map(|y| (0..512).map(move |x| (x, y))))
        {
            let t = world.tile(x, y).unwrap();
            assert!(!t.active(), "tile active at ({x},{y})");
            assert_eq!(t.kind, 0, "kind at ({x},{y})");
            assert_eq!(t.wall, 0, "wall survived at ({x},{y})");
            assert_eq!(t.wall_frame, 0, "wall frame survived at ({x},{y})");
        }
        // Wall extras (paint/Echo/Glow) cleared; block Echo bit 0x20 kept.
        assert_eq!(world.extras_at(world.index(5, 5)), 0x20);
        assert_eq!(world.wall_paint(5, 5), 0);
        assert!(!world.invisible_wall(5, 5));
        assert!(!world.fullbright_wall(5, 5));
        assert_eq!(world.extras_at(world.index(6, 6)), 0);
        assert_eq!(world.extras_at(world.index(7, 7)), 0x20);
    }

    /// `SkyblockIsland` places a deterministic island (a == b replay) and
    /// records the landmass entry; the proximity veto refuses a site next to
    /// an active tile (`WorldGen.cs:23021-23820`). Written NOT run.
    #[test]
    fn w4_f24_skyblock_island_is_deterministic_and_vetoes() {
        use crate::worldgen::GenOptions;
        let build = || {
            let mut w = crate::worldgen::generate(&GenOptions {
                width: 512,
                height: 512,
                seed: 42,
                ..Default::default()
            });
            // Clear a region so the island has room (the classic world is
            // full; the skyblock generator clears everything first).
            for y in 100..400 {
                for x in 100..400 {
                    if let Some(t) = w.tile_mut(x, y) {
                        *t = Default::default();
                    }
                }
            }
            let mut rng = crate::worldgen::noise::Rng::from_seed(7);
            let mut landmass = Vec::new();
            let ok = skyblock_island(
                &mut w,
                &mut rng,
                SeedFlags::none(),
                MicroSeedFlags::none(),
                250,
                250,
                0,
                -1,
                false,
                &mut landmass,
            );
            (w, ok, landmass)
        };
        let (wa, oka, la) = build();
        let (wb, okb, lb) = build();
        assert!(oka && okb);
        assert_eq!(la.len(), 1);
        assert_eq!(lb.len(), 1);
        assert_eq!(la[0].style, 0);
        assert_eq!(la[0].radius_or_half_size, 10);
        // a == b: the island tiles replay identically.
        for y in 100..400 {
            for x in 100..400 {
                let ta = wa.tile(x, y).unwrap();
                let tb = wb.tile(x, y).unwrap();
                assert_eq!(
                    (ta.kind, ta.wall, ta.flags, ta.liquid),
                    (tb.kind, tb.wall, tb.flags, tb.liquid)
                );
            }
        }
        // The island placed some cloud tiles (kind 189).
        let clouds = (100..400)
            .flat_map(|y| (100..400).map(move |x| (x, y)))
            .filter(|&(x, y)| wa.tile(x, y).is_some_and(|t| t.active() && t.kind == 189))
            .count();
        assert!(clouds > 0);
        // The proximity veto: a style-2 island next to an active tile refuses.
        let mut w = crate::worldgen::generate(&GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            ..Default::default()
        });
        let mut rng = crate::worldgen::noise::Rng::from_seed(7);
        let mut landmass = Vec::new();
        // The classic world is full of active tiles -> the veto fires.
        let ok = skyblock_island(
            &mut w, &mut rng, SeedFlags::none(), MicroSeedFlags::none(),
            250, 250, 2, -1, false, &mut landmass,
        );
        assert!(!ok);
        assert!(landmass.is_empty());
    }

    /// `WorldGen.Place2xX` (`WorldGen.cs:40098-40157`) anchors the LEFT
    /// column (cols `x..x+1`, rows `y-2..y`), unlike the `TileObjectData`
    /// origin (1,2) the registry path used (the monolith landed one tile
    /// west): the 658 write is at cols 30..=31, never col 29, with frameX
    /// 0/18 and frameY 0/18/36, and `SwitchMonolith(x, y)` on the bottom-left
    /// cell flips all six cells (`WorldGen.cs:23740-23744`).
    #[test]
    fn w4_f24_monolith_658_uses_place2xx_left_anchor() {
        let mut w = crate::world::World::new("sky".into(), 64, 64);
        for x in 0..64 {
            let i = w.index(x, 40);
            w.tiles[i] = crate::tile::Tile {
                kind: 1,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        let mut rng = crate::worldgen::noise::Rng::from_seed(7);
        place_object(&mut w, &mut rng, 30, 39, 658, 0);
        for (j, fy) in [(0i16, 0i16), (1, 18), (2, 36)] {
            for (col, fx) in [(30i32, 0i16), (31, 18)] {
                let t = w.tile(col, 37 + j as i32).unwrap();
                assert!(t.active(), "cell ({col}, {}) inactive", 37 + j);
                assert_eq!(t.kind, 658);
                assert_eq!((t.frame_x, t.frame_y), (fx, fy));
            }
        }
        // Nothing at the old registry-origin column 29 nor above the box.
        // Row 40 is the fixture's stone floor (not part of the object box).
        for row in 35..=39 {
            assert!(!w.tile(29, row).unwrap().active(), "col 29 row {row}");
        }
        assert!(!w.tile(29, 41).unwrap().active(), "col 29 row 41");
        assert!(!w.tile(30, 36).unwrap().active());
        assert!(!w.tile(31, 36).unwrap().active());
        // `WorldGen.cs:23743` — `SwitchMonolith(x, y)` on the C# cell.
        switch_monolith(&mut w, 30, 39);
        assert_eq!(w.tile_frame_y(30, 39), 90);
        assert_eq!(w.tile_frame_y(31, 37), 54);
        assert_eq!(w.tile_frame_y(30, 37), 54);
        // The `SolidTile2` floor gate: with no floor, nothing is written.
        let mut w2 = crate::world::World::new("sky".into(), 64, 64);
        let mut rng2 = crate::worldgen::noise::Rng::from_seed(7);
        place_object(&mut w2, &mut rng2, 30, 39, 658, 0);
        assert!(
            w2.tiles.iter().all(|t| !t.active()),
            "no floor, nothing placed"
        );
    }

    /// Audit 4 c31520: `place_object` 220/139 follow `Place3x3`/`PlaceMB`
    /// (`WorldGen.cs:54074-54174` / `:51808-51857`) with the strict floor
    /// gates and exact frames (the registry's anchors were looser).
    #[test]
    fn c31520_place_object_220_139_use_place3x3_and_placemb() {
        let mut rng = crate::worldgen::noise::Rng::from_seed(7);
        // 220 (style 0): 3x3 at cols 29..=31, rows 37..=39, stone floor row 40.
        let mut w = crate::world::World::new("sky".into(), 64, 64);
        for x in 0..64 {
            let i = w.index(x, 40);
            w.tiles[i] = crate::tile::Tile {
                kind: 1,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        place_object(&mut w, &mut rng, 30, 39, 220, 0);
        for row in 0..3 {
            for col in 0..3 {
                let t = w.tile(29 + col, 37 + row).unwrap();
                assert!(t.active());
                assert_eq!(t.kind, 220);
                assert_eq!((t.frame_x, t.frame_y), ((col * 18) as i16, (row * 18) as i16));
            }
        }
        // 139 (style 87): 2x2 at cols 30..=31, rows 38..=39.
        let mut w = crate::world::World::new("sky".into(), 64, 64);
        for x in 0..64 {
            let i = w.index(x, 40);
            w.tiles[i] = crate::tile::Tile {
                kind: 1,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        place_object(&mut w, &mut rng, 30, 39, 139, 87);
        for row in 0..2 {
            for col in 0..2 {
                let t = w.tile(30 + col, 38 + row).unwrap();
                assert!(t.active());
                assert_eq!(t.kind, 139);
                assert_eq!(t.frame_x, (col * 18) as i16);
                assert_eq!(t.frame_y, (87 * 36 + row * 18) as i16);
            }
        }
        // A floor that is neither solid nor a table refuses the music box.
        let mut w = crate::world::World::new("sky".into(), 64, 64);
        for x in 0..64 {
            let i = w.index(x, 40);
            w.tiles[i] = crate::tile::Tile {
                kind: 3,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        place_object(&mut w, &mut rng, 30, 39, 139, 87);
        assert!(
            !(38..=39).any(|y| (30..=31).any(|x| w.tile(x, y).is_some_and(|t| t.kind == 139)))
        );
    }
}
