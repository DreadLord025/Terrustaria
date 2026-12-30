//! The not-the-bees world-conversion machinery (W4-g41 follow-up): the
//! `NotTheBees` hive-cluster conversion (`WorldGen.cs:25381-25634`) and its
//! `FinishNotTheBees` host (`:25662-26071`), dispatched from `Finish()` at
//! `:22629-22641` BETWEEN `FinishDrunkGen` and `FinishGetGoodWorld` — the
//! `pipeline.rs::step_seed_finish` slot this module fills. The host wires the
//! W4-g41 `spider_wall_remover` (`spider_gem_moss.rs`, `:78435-78514`) at its
//! two C# search-loop call sites (`:25694`, `:25707`).
//!
//! Also ported here: `Spread.Wall2` (`:3343-3451`, the DST spider-web flood)
//! and `OverGrownDungeon` (`:24236-24300`, the host's `!remix` tail). Census:
//! `docs/research/94-not-the-bees-host-census.md`.
//!
//! Deviations from the C#, all deliberate and pinned here (the
//! `finish_seeds.rs` / `spider_gem_moss.rs` precedent):
//!
//! - **`PlaceTile`-shaped writes use the port's single-tile idiom**
//!   (`spider_gem_moss.rs:54`): kind + active + `frame_x/y = -1` (the framer
//!   recomputes at the pipeline end). The exceptions are the flower arm
//!   (`:60104-60177`, `IsFitToPlaceFlowerIn` / the `Next(13)` thorn rolls /
//!   the wall style draws): the two plant call sites ride the shared
//!   `growth::place_flower_tile` so their `genRand` chain matches the C#;
//!   the type-61 arm (`:60179-60227`, the jungle plant/thorns chain with the
//!   `Next(16)`/`Next(60)`/`Next(230)`/`Next(15)`/`Next(6)` draws and the
//!   thorns 69 branch) is ported verbatim in [`place_tile_jungle_plant`] and
//!   called from `OverGrownDungeon`; the larva 231 rides a verbatim
//!   `Place3x3` (`:54074-54174`, draw-free).
//! - **`TileFrame(571)` / `SquareTileFrame` ride the post-pipeline framing
//!   seam** (the M5-STRUCT-5 idiom) — no in-pass framing.
//! - **The `tileSolid[379]` window** (`:25668` false / `:26066` true): the
//!   port's `TILE_SOLID` boot table is immutable, so the in-window solid
//!   tests veto 379 explicitly (`bubble_solid = false`) — the DST
//!   `Spread.Wall2` flood included. `OverGrownDungeon` runs after the restore,
//!   so its `SolidTile3` read (`:24261`) tests the boot table as-is; that read
//!   only feeds the `dualDungeons.Enabled` disjunct, which fires on the
//!   `MicroSeedFlags::DUAL_DUNGEONS` flag.
//! - **Tree growth shares the pass stream**: `growth::{grow_tree,
//!   try_growing_tree_by_type}` are generic over `WorldGenRand`, so the host
//!   passes its own `Rng` and the tree draws land on the same
//!   `pass_rng("FinishNotTheBees")` sequence as the C# `genRand`
//!   (`WorldGen.cs:4349`, `Main.rand`). No bridge and no extra draw.
//! - **The dungeon side is `gv.dungeon_side_left`** (M5-BIOME): the
//!   `dungeonSide <= Left` arms read the drawn side, `>= Right` its opposite;
//!   `OverGrownDungeon`'s Right anchor draw/overwrite runs only on a Right
//!   dungeon (`WorldGen.cs:24241-24245`).
//! - **Sub-vanilla band guards**: the remover search bands and the
//!   `OverGrownDungeon` anchors collapse on tiny worlds (the C# throws); the
//!   port skips an inverted band before any draw (the `mini_biomes.rs`
//!   sub-vanilla idiom). Real worlds (4200×1200) never hit them.
//!
//! A classic world reads no flag and never enters either function — both
//! world-hash pins are UNCHANGED (the g41 egg-sac re-pin deferral stands).

use std::collections::{HashSet, VecDeque};

use super::dungeon::DungeonColor;
use super::dungeon_room_content as room;
use super::dungeon_room_content::DungeonTileSets;
use super::micro_surface::solid_tile3;
use super::noise::Rng;
use super::pipeline::{GenVars, Streams};
use super::spider_gem_moss::spider_wall_remover;
use super::GenOptions;
use crate::edit::kill_tile;
use crate::growth::{
    grow_tree, place_flower_tile, spread_grass_bubble_rng, try_growing_tree_by_type,
};
use crate::seeds::{MicroSeedFlags, SeedFlags};
use crate::tile::{FLAG_ACTIVE, FLAG_HALF_BRICK, FLAG_LIQUID_HONEY, FLAG_LIQUID_LAVA};
use crate::tiledata as td;
use crate::world::World;

// --- the ids the conversion paints (TileID.cs / WallID.cs) ------------------

const TILE_DIRT: u16 = 0;
const TILE_STONE: u16 = 1;
const TILE_GRASS: u16 = 2;
const TILE_PLANTS: u16 = 3;
const TILE_IRON: u16 = 6;
const TILE_COPPER: u16 = 7;
const TILE_CORRUPT_GRASS: u16 = 23;
const TILE_CORRUPT_PLANTS: u16 = 24;
const TILE_EBONSTONE: u16 = 25;
const TILE_MUD: u16 = 59;
const TILE_JUNGLE_GRASS: u16 = 60;
const TILE_JUNGLE_PLANTS: u16 = 61;
const TILE_JUNGLE_THORNS: u16 = 69;
const TILE_JUNGLE_VINES: u16 = 62;
const TILE_JUNGLE_PLANTS2: u16 = 74;
const TILE_HELLSTONE_BRICK: u16 = 76;
const TILE_IMMATURE_HERBS: u16 = 82;
const TILE_SILT: u16 = 123;
const TILE_CLAY: u16 = 40;
const TILE_SPIKES: u16 = 48;
const TILE_COBWEB: u16 = 51;
const TILE_VINES: u16 = 52;
const TILE_SAND: u16 = 53;
const TILE_TIN: u16 = 166;
const TILE_LEAD: u16 = 167;
const TILE_ICE: u16 = 161;
const TILE_SNOW: u16 = 147;
const TILE_CRIMSON_GRASS: u16 = 199;
const TILE_CRIMSON_PLANTS: u16 = 201;
const TILE_CRIMSTONE: u16 = 203;
const TILE_SLUSH: u16 = 224;
const TILE_HIVE: u16 = 225;
const TILE_LIHZAHRD_BRICK: u16 = 226;
const TILE_HONEY_BLOCK: u16 = 229;
const TILE_CRISPY_HONEY: u16 = 230;
const TILE_LARVA: u16 = 231;
const TILE_WOODEN_SPIKES: u16 = 232;
const TILE_PLANT_DETRITUS: u16 = 233;
const TILE_WATER_DRIP: u16 = 373;
const TILE_HONEY_DRIP: u16 = 375;
const TILE_BUBBLE: u16 = 379;
const TILE_VINE_FLOWERS: u16 = 382;
const TILE_LIVING_MAHOGANY: u16 = 383;
const TILE_MAHOGANY_LEAF: u16 = 384;
const TILE_BEE_HIVE: u16 = 444;
const TILE_BAMBOO: u16 = 571;
const TILE_CORRUPT_JUNGLE: u16 = 661;
const TILE_CRIMSON_JUNGLE: u16 = 662;

const WALL_MUD: u16 = 15;
const WALL_GRASS: u16 = 63;
const WALL_JUNGLE: u16 = 64;
const WALL_FLOWER: u16 = 65;
const WALL_HIVE: u16 = 86;
const WALL_LIHZAHRD: u16 = 87;
const WALL_SPIDER: u16 = 62;

/// `WorldGen.beachDistance` (`WorldGen.cs:4058`).
const BEACH_DISTANCE: i32 = 380;
/// `WorldGen.maxWallOut2` (`WorldGen.cs:4154`).
const MAX_WALL_OUT2: i32 = 5000;
/// `Main.tileDungeon` (`Main.cs:8278-8283`) — the six dungeon bricks.
const TILE_DUNGEON: [u16; 6] = [41, 43, 44, 677, 678, 679];
/// `Main.wallDungeon` (`Main.cs:10884-10892`) — the nine dungeon walls.
const WALL_DUNGEON: [u16; 9] = [7, 8, 9, 94, 95, 96, 97, 98, 99];
/// `TileID.Sets.Conversion.Grass` (`TileID.cs:86`) — hand-transcribed (the
/// generated tables carry no Conversion.Grass set; the `trees.rs`
/// `ALLOWS_PLANTS_TO_GROW` precedent).
const CONVERSION_GRASS: [u16; 6] = [2, 23, 199, 109, 477, 492];
/// `WallID.Sets.Glass` (`WallID.cs:91`) — hand-transcribed.
const WALL_GLASS: [u16; 10] = [21, 88, 89, 90, 91, 92, 241, 93, 243, 242];
/// `WallID.Sets.CannotBeReplacedByWallSpread` (`WallID.cs:98`).
const WALL_NO_SPREAD: [u16; 7] = [4, 40, 3, 83, 87, 244, 34];

/// The bamboo 571 `TileFrame` arm (`:25733-25736`) rides the post-pipeline
/// framer, so the id is kept as a real dependency of the const block (the
/// `spider_gem_moss.rs` idiom).
const _: u16 = TILE_BAMBOO;

// --- small helpers ----------------------------------------------------------

fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && y >= fluff && x < world.width - fluff && y < world.height - fluff
}

fn kind_at(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map_or(0, |t| t.kind)
}

fn wall_at(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map_or(0, |t| t.wall)
}

fn active_at(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.active())
}

/// `WorldGen.SolidTile` (`:70872-70893`) — `bubble_solid` models the
/// `tileSolid[379]` window (false inside `FinishNotTheBees`).
fn solid_tile(world: &World, x: i32, y: i32, bubble_solid: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        // `A06-0015`: live `Main.tileSolid` (192/162/225/56/190/481-483/484/
        // 659 windows ride the World slots).
        && world.tile_solid_live(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
        && (bubble_solid || t.kind != TILE_BUBBLE)
}

/// `WorldGen.SolidTile2` (`:71253-71270`) — no solidTop veto.
fn solid_tile2(world: &World, x: i32, y: i32, bubble_solid: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && world.tile_solid_live(t.kind)
        && ((td::SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope()))
            || t.slope() == 0)
        && !t.half_brick()
        && !t.inactive()
        && (bubble_solid || t.kind != TILE_BUBBLE)
}

/// `WorldGen.SolidOrSlopedTile` (`:70745-70784`, includePlatforms=false) —
/// active, tileSolid, !tileSolidTop, !inActive (no slope/half-brick veto).
/// Used by `NotTheBees` (boot state, 379 solid). `obsidian_non_solid` models
/// the For-the-Worthy `Main.tileSolid[56] = false` window (`WorldGen.cs:16869-16872`)
/// that is active for the LifeCrystals pass-head call only.
fn solid_or_sloped(world: &World, x: i32, y: i32, obsidian_non_solid: bool) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active()
            // `A06-0015`: live `Main.tileSolid`; `obsidian_non_solid` stays as
            // the explicit FTW LifeCrystals window marker.
            && world.tile_solid_live(t.kind)
            && !(obsidian_non_solid && t.kind == 56)
            && !td::TILE_SOLID_TOP.has(t.kind)
            && !t.inactive()
    })
}

/// The `allDungeons: true` membership sets the dual-dungeon skip reads
/// (`DungeonCrawler.cs:133-183`): the base `Main.tileDungeon` /
/// `Main.wallDungeon` / `WallID.Sets.Glass` statics plus every style row of
/// both f24 style quads (and their SubStyles) — `DungeonTileSets::build`
/// (`dungeon_room_content.rs`) walks the same list and ORs the
/// brick/grass/cracked/extra tile ids and the brick/extra/edge/glass wall
/// ids. The setup carries only the snake paint fields (`SnakeStyle`: brick
/// tile/wall), so the full row is recovered by the brick tile id; the rolled
/// style-0 row is rebuilt from its brick tile and effective brick wall
/// (`GetCurrentDungeonStyle`, `DungeonGenerationStyles.cs:680-720`).
pub(crate) fn dual_dungeon_tile_sets(gv: &GenVars) -> Option<DungeonTileSets> {
    let setup = gv.dual_dungeons.as_ref()?;
    let mut styles: Vec<room::RoomStyle> = Vec::new();
    for style in setup.styles.iter().flatten() {
        let row = match style.brick_tile {
            38 => room::CAVERN,
            25 => room::CORRUPTION,
            203 => room::CRIMSON,
            59 => room::JUNGLE,
            161 => room::SNOW,
            396 => room::DESERT,
            117 => room::HALLOW,
            226 => room::TEMPLE,
            tile => {
                // The style-0 row: the rolled colour's brick/cracked/window
                // walls (`DungeonCrawler.cs:63-92`) with the effective
                // (drunk-rolled) brick wall.
                let color = match tile {
                    43 => DungeonColor::Green,
                    44 => DungeonColor::Pink,
                    _ => DungeonColor::Blue,
                };
                room::current_dungeon_style(
                    tile,
                    color.cracked_tile(),
                    style.brick_wall,
                    color.window_glass_wall(),
                    color.window_closed_glass_wall(),
                    color.window_edge_wall(),
                )
            }
        };
        styles.push(row);
    }
    Some(DungeonTileSets::build(&styles, true))
}

/// `WorldGen.SkipOnDualDungeons` (`WorldGen.cs:25363-25379`): true when a
/// dual-dungeon world's cell sits inside a potential outer dungeon rect and
/// carries a considered dungeon tile/cracked tile or a considered dungeon
/// wall/edge/glass wall (`allDungeons: true`, the prebuilt `sets`).
pub(crate) fn skip_on_dual_dungeons(
    world: &World,
    gv: &GenVars,
    x: i32,
    y: i32,
    dual: bool,
    sets: Option<&DungeonTileSets>,
) -> bool {
    if !dual {
        return false;
    }
    let Some(setup) = gv.dual_dungeons.as_ref() else {
        return false;
    };
    let Some(sets) = sets else {
        return false;
    };
    // `DungeonUtils.InAnyPotentialDungeonBounds(x, y)` — the OUTER rects.
    if !setup.dungeons.iter().any(|d| d.outer.contains(x, y)) {
        return false;
    }
    let all = std::slice::from_ref(sets);
    let kind = kind_at(world, x, y);
    if active_at(world, x, y)
        && (room::is_considered_dungeon_tile(all, 0, kind, true)
            || room::is_considered_cracked_dungeon_tile(all, 0, kind, true))
    {
        return true;
    }
    let wall = wall_at(world, x, y);
    room::is_considered_dungeon_wall(all, 0, wall, true)
        || room::is_considered_dungeon_wall_edge(all, 0, wall, true)
        || room::is_considered_dungeon_wall_glass(all, 0, wall, true)
}

/// The single-tile placement idiom (the module note): kind + active, frames
/// left to the framer. Refuses an occupied cell (the C# `EmptyTile` gate).
fn place_single(world: &mut World, x: i32, y: i32, kind: u16) -> bool {
    if !in_world(world, x, y, 0) || active_at(world, x, y) {
        return false;
    }
    // `PlaceTile`'s wet-cell refusal (`WorldGen.cs:60065-60068`): the kinds
    // 3/20/24/27/32/51/69/72/201/352/529/624/637/656/697/700/701 refuse a
    // cell that already holds liquid (the plant arms ride
    // `place_flower_tile`, so the cobweb 51 is the one live reader here).
    const WET_REFUSED: [u16; 17] = [
        3, 20, 24, 27, 32, 51, 69, 72, 201, 352, 529, 624, 637, 656, 697, 700, 701,
    ];
    if WET_REFUSED.contains(&kind) && world.tile(x, y).is_some_and(|t| t.liquid > 0) {
        return false;
    }
    // `PlaceTile`'s pre-dispatch `Clear(Tile | TilePaint | Slope)`
    // (`WorldGen.cs:60070-60073`, `Tile.cs:744-790`): the inactive target's
    // kind/frames/paint/Glow/Echo/slope/halfBrick reset; wall, liquid, wiring
    // and the actuator bits survive.
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = 0;
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_paint(0);
        t.set_slope(0);
        t.flags &= !(FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
    }
    world.set_invisible_block(x, y, false);
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = kind;
        t.flags |= FLAG_ACTIVE;
        t.frame_x = -1;
        t.frame_y = -1;
    }
    true
}

fn set_kind(world: &mut World, x: i32, y: i32, kind: u16) {
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = kind;
    }
}

fn deactivate(world: &mut World, x: i32, y: i32) {
    if let Some(t) = world.tile_mut(x, y) {
        t.flags &= !FLAG_ACTIVE;
    }
}

/// `Tile.honey(false)` (`Tile.cs:367-377`) — `bTileHeader &= 0xBF` on the C#
/// packed 0x60 liquid-kind mask (lava `0x20`, honey `0x40`, shimmer `0x60`):
/// Shimmer becomes Lava (`0x60 & !0x40 = 0x20`), Honey becomes Water; Lava
/// and Water are unchanged. The amount is kept.
fn clear_honey(world: &mut World, x: i32, y: i32) {
    if let Some(t) = world.tile_mut(x, y) {
        match t.liquid_kind() {
            crate::tile::LiquidKind::Shimmer => {
                t.set_liquid_kind(crate::tile::LiquidKind::Lava)
            }
            crate::tile::LiquidKind::Honey => t.flags &= !FLAG_LIQUID_HONEY,
            _ => {}
        }
    }
}

/// `Tile.lava(false)` (`Tile.cs:350-360`) — `bTileHeader &= 0xDF`: Shimmer
/// becomes Honey (`0x60 & !0x20 = 0x40`), Lava becomes Water; Honey and Water
/// are unchanged. The amount is kept.
fn clear_lava(world: &mut World, x: i32, y: i32) {
    if let Some(t) = world.tile_mut(x, y) {
        match t.liquid_kind() {
            crate::tile::LiquidKind::Shimmer => {
                t.set_liquid_kind(crate::tile::LiquidKind::Honey)
            }
            crate::tile::LiquidKind::Lava => t.flags &= !FLAG_LIQUID_LAVA,
            _ => {}
        }
    }
}

/// `Tile.honey(true)` (`Tile.cs:367-377`): `(bTileHeader & 0x9F) | 0x40`
/// clears the whole 0x60 liquid-kind mask (lava and shimmer included) before
/// setting honey. The port keeps one bit per kind (`tile.rs:15-17`), so
/// `set_liquid_kind(Honey)` is the same clear-then-set with the amount kept.
fn set_honey(world: &mut World, x: i32, y: i32) {
    if let Some(t) = world.tile_mut(x, y) {
        t.set_liquid_kind(crate::tile::LiquidKind::Honey);
    }
}

/// `SecretSeed.Variations.noSpiders` (`WorldGen.cs:305-315`) — the gate the
/// DST spider-web arm reads at `WorldGen.cs:25906`. 1.4.6.2 dropped the 1.4.5
/// `noSpiderCavesActuallyNoSpiderCaves` short-list (`activeSecretSeedCount < 4`)
/// in favour of `noSpiderCaves.Enabled && !manySpiderCaves.Enabled`, i.e.
/// [`MicroSeedFlags::no_spiders`] (`seeds.rs`), so the count no longer matters
/// and `manySpiderCaves` now re-enables the arm.
fn no_spider_caves_actually(micro: MicroSeedFlags) -> bool {
    micro.no_spiders()
}

/// The `NotTheBees` solid-tile conversion cascade (`WorldGen.cs:25471-25541`):
/// the living-wood/leaf arms, then the big exclusion list, then the
/// slush/sand → honey-block arms, the beach-band gate, the dungeon paint, and
/// the grass/dirt/deep-hive conversions. `num2` is the deep-hive band line.
/// Returns nothing; the draws ride `rng` in the C# statement order.
#[allow(clippy::too_many_arguments)]
fn convert_solid_cell(
    world: &mut World,
    rng: &mut Rng,
    i: i32,
    j: i32,
    num2: i32,
    lava_line: i32,
    flags: SeedFlags,
) {
    let remix = flags.contains(SeedFlags::REMIX);
    let dst = flags.contains(SeedFlags::DONT_STARVE);
    let kind = kind_at(world, i, j);
    // `:25197-25210` — the living wood / leaf arms (the !remix gate).
    if kind == 191 || kind == TILE_LIVING_MAHOGANY {
        if !remix {
            set_kind(world, i, j, TILE_LIVING_MAHOGANY);
        }
        return;
    }
    if kind == 192 || kind == TILE_MAHOGANY_LEAF {
        if !remix {
            set_kind(world, i, j, TILE_MAHOGANY_LEAF);
        }
        return;
    }
    // `:25211` — the exclusion list (the clouds set + the named bricks).
    if matches!(kind, 151 | 662 | 661 | 120 | 158 | 175 | 45 | 119 | 57 | 76 | 75 | 229 | 230 | 407 | 404)
        || td::SET_CLOUDS.has(kind)
        || (63..=68).contains(&kind)
    {
        return;
    }
    // `:25213-25226` — slush 224 → honey block, sand 53 → honey block on the
    // beach band (both gated on !dst || remix).
    if kind == TILE_SLUSH {
        if !dst || remix {
            set_kind(world, i, j, TILE_HONEY_BLOCK);
        }
        return;
    }
    if kind == TILE_SAND {
        if (!dst || remix)
            && (i < BEACH_DISTANCE + rng.range(0, 3) || i > world.width - BEACH_DISTANCE - rng.range(0, 3))
        {
            set_kind(world, i, j, TILE_HONEY_BLOCK);
        }
        return;
    }
    // `:25227` — the beach-band / sandstone / door / crimstone / corrupt /
    // trap / boulder / explosives gate. The two beach draws run only when the
    // first two disjuncts are false (the C# `||` short-circuit).
    let beach_ok = i <= BEACH_DISTANCE - rng.range(0, 3) || i >= world.width - BEACH_DISTANCE + rng.range(0, 3);
    if !(beach_ok || (kind != 397 && kind != 396))
        || matches!(kind, 10 | 203 | 25 | 137 | 141)
        || td::SET_BOULDERS.has(kind)
    {
        return;
    }
    // `:25229-25232` — the dungeon bricks take paint 14, not a conversion.
    if TILE_DUNGEON.contains(&kind) || td::SET_CRACKED_BRICKS.has(kind) {
        if let Some(t) = world.tile_mut(i, j) {
            t.set_paint(14);
        }
        return;
    }
    // `:25233` — the second exclusion list.
    if matches!(kind, TILE_LIHZAHRD_BRICK | 202 | 70 | 48 | 232) {
        return;
    }
    // `:25235-25245` — the grass conversion (the lava-line band).
    if CONVERSION_GRASS.contains(&kind) || kind == TILE_JUNGLE_GRASS || kind == 70 {
        if j > lava_line + rng.range(-2, 3) + 2 {
            set_kind(world, i, j, 70);
        } else {
            set_kind(world, i, j, TILE_JUNGLE_GRASS);
        }
        return;
    }
    // `:25246-25249` — dirt / mud → mud.
    if kind == TILE_DIRT || kind == TILE_MUD {
        set_kind(world, i, j, TILE_MUD);
        return;
    }
    // `:25250-25263` — the deep-hive / shallow-hive band (the bamboo-block
    // exclusions + the !dst || remix gate).
    if matches!(kind, 633 | 562 | 563) || (dst && !remix) {
        return;
    }
    if j > lava_line + rng.range(-2, 3) + 2 {
        if j <= num2 + rng.range(0, 3) {
            set_kind(world, i, j, TILE_CRISPY_HONEY);
        }
    } else if !remix || j as f64 > world.world_surface + rng.range(-1, 2) as f64 {
        set_kind(world, i, j, TILE_HIVE);
    }
}

/// The exposed-hive grass skirt (`WorldGen.cs:25268-25296`): an exposed
/// honey/crispy-honey cell on the inland band grows a grass cap and pocks up
/// to 8 mud cells. `from`/`cap` are (225, 60) or (230, 70). The 8-neighbour
/// active/wall tests carry the C#'s own quirk — the last term re-reads
/// `(x+1, y-1)` instead of `(x+1, y+1)` (`:25270`/`:25277`), ported verbatim.
fn hive_skirt(world: &mut World, rng: &mut Rng, i: i32, j: i32, from: u16, cap: u16) {
    let any_open = [(i - 1, j - 1), (i, j - 1), (i + 1, j - 1), (i - 1, j), (i + 1, j), (i - 1, j + 1), (i, j + 1), (i + 1, j - 1)]
        .iter()
        .any(|&(x, y)| !active_at(world, x, y));
    let walls_clear = (j as f64) < world.world_surface
        || [(i - 1, j - 1), (i, j - 1), (i + 1, j - 1), (i - 1, j), (i + 1, j), (i - 1, j + 1), (i, j + 1), (i + 1, j - 1)]
            .iter()
            .all(|&(x, y)| wall_at(world, x, y) == 0);
    if !(active_at(world, i, j) && kind_at(world, i, j) == from && any_open && walls_clear) {
        return;
    }
    set_kind(world, i, j, cap);
    for _ in 0..8 {
        let x = i + rng.range(-2, 3);
        let y = j + rng.range(-2, 3);
        let enclosed = active_at(world, x, y)
            && kind_at(world, x, y) == from
            && [(x - 1, y - 1), (x, y - 1), (x + 1, y - 1), (x - 1, y), (x + 1, y), (x - 1, y + 1), (x, y + 1), (x + 1, y - 1)]
                .iter()
                .all(|&(nx, ny)| active_at(world, nx, ny));
        if enclosed {
            set_kind(world, x, y, TILE_MUD);
        }
    }
}

/// The `NotTheBees` wall-conversion arm (`WorldGen.cs:25301-25338`). The
/// centre-strip gate's two `Next(3)` draws short-circuit exactly as the C#
/// `||` chain; the deep-hive `Next(-1,2)` draw runs only on remix.
fn convert_wall(world: &mut World, rng: &mut Rng, i: i32, j: i32, num2: i32, flags: SeedFlags) {
    let remix = flags.contains(SeedFlags::REMIX);
    let dst = flags.contains(SeedFlags::DONT_STARVE);
    let tenth = flags.contains(SeedFlags::TENTH_ANNIVERSARY);
    let drunk = flags.contains(SeedFlags::DRUNK);
    let wall = wall_at(world, i, j);
    if matches!(wall, 15 | 64 | 204 | 205 | 206 | 207 | WALL_LIHZAHRD) {
        return;
    }
    if WALL_DUNGEON.contains(&wall) {
        world.set_wall_paint(i, j, 14);
        return;
    }
    // `:25307` — the centre-strip / seed gate (the two Next(3) draws are the
    // 3rd/4th disjuncts, reached only when remix and the classic-seed arm are
    // both false).
    let centre_ok = remix
        || (!tenth && !dst && !drunk)
        || !((i as f64) > world.width as f64 * 0.4 - rng.range(0, 3) as f64)
        || !((i as f64) < world.width as f64 * 0.6 + rng.range(0, 3) as f64);
    if !centre_ok
        || (dst && !remix)
        || matches!(wall, 23 | 24 | 42 | 10 | 82 | 187 | 216 | 34 | 244)
        || WALL_GLASS.contains(&wall)
    {
        return;
    }
    // `:25309-25336` — the identity walls, the grass → jungle arm, then the
    // deep-hive wall band.
    if matches!(wall, 2 | 196 | 197 | 198 | 199) {
        return; // the C# re-assigns the same id (no-op)
    }
    if wall == WALL_GRASS {
        if let Some(t) = world.tile_mut(i, j) {
            t.wall = WALL_JUNGLE;
        }
        return;
    }
    if matches!(wall, 3 | 83 | 73 | 62 | 180 | 178 | 13 | 14 | 312 | 313) || wall == 0 {
        return;
    }
    let depth_ok = !remix || (j as f64) > world.world_surface + rng.range(-1, 2) as f64;
    if depth_ok && j <= num2 + rng.range(0, 3) {
        if let Some(t) = world.tile_mut(i, j) {
            t.wall = WALL_HIVE;
        }
    }
}

/// The `NotTheBees` ocean/dungeon-side arm (`WorldGen.cs:25132-25149`): the
/// honey-block → water conversion + the dungeon paint 14, then `continue`.
fn ocean_side_arm(world: &mut World, i: i32, j: i32) {
    if active_at(world, i, j) && kind_at(world, i, j) == TILE_HONEY_BLOCK {
        deactivate(world, i, j);
        if let Some(t) = world.tile_mut(i, j) {
            t.clear_liquid_kind(); // liquidType(0)
            t.liquid = 255;
        }
    }
    let kind = kind_at(world, i, j);
    if active_at(world, i, j) && (TILE_DUNGEON.contains(&kind) || td::SET_CRACKED_BRICKS.has(kind)) {
        if let Some(t) = world.tile_mut(i, j) {
            t.set_paint(14);
        }
    }
    if WALL_DUNGEON.contains(&wall_at(world, i, j)) {
        world.set_wall_paint(i, j, 14);
    }
}

/// The `NotTheBees` centre-strip arm (`WorldGen.cs:25150-25181`): the
/// drunk/anniversary/DST worlds keep a dirt/mud centre column — the exposed
/// dirt → dirt-2 fill, the mud-wall → flower/grass wall roll, the jungle grass
/// → mud conversion, then `continue`.
fn centre_strip_arm(world: &mut World, rng: &mut Rng, i: i32, j: i32, flags: SeedFlags) {
    let dst = flags.contains(SeedFlags::DONT_STARVE);
    let tenth = flags.contains(SeedFlags::TENTH_ANNIVERSARY);
    if (j as f64) < world.rock_layer - 1.0 {
        // `:25154` — the exposed-dirt fill (the 8-neighbour active test, the
        // C#'s own (x+1, y-1) duplicate quirk).
        if kind_at(world, i, j) == TILE_DIRT {
            let any_open = [(i - 1, j - 1), (i, j - 1), (i + 1, j - 1), (i - 1, j), (i + 1, j), (i - 1, j + 1), (i, j + 1), (i + 1, j - 1)]
                .iter()
                .any(|&(x, y)| !active_at(world, x, y));
            if any_open {
                set_kind(world, i, j, TILE_GRASS);
            }
        }
        // `:25158-25174` — the mud wall → flower/grass wall.
        if wall_at(world, i, j) == WALL_MUD {
            let mut wall = WALL_FLOWER;
            if rng.range(0, 2) == 0 {
                wall = WALL_GRASS;
            }
            if dst {
                wall = WALL_GRASS;
            } else if tenth {
                wall = WALL_FLOWER;
            }
            if let Some(t) = world.tile_mut(i, j) {
                t.wall = wall;
            }
        }
    }
    if kind_at(world, i, j) == TILE_JUNGLE_GRASS {
        set_kind(world, i, j, TILE_MUD);
    }
}

/// `WorldGen.NotTheBees` (`WorldGen.cs:25381-25634`): the hive-cluster world
/// conversion. Draws exclusively on `pass_rng("NotTheBees")`.
pub(crate) fn not_the_bees(world: &mut World, gv: &GenVars, rng: &mut Rng, opts: &GenOptions) {
    not_the_bees_with(world, gv, rng, opts, false);
}

/// `NotTheBees` under the For-the-Worthy `Main.tileSolid[56] = false` window
/// (`WorldGen.cs:16869-16876`): obsidian reads non-solid for the pass-head
/// call from the LifeCrystals pass only (C# restores 56 at `:21429` before
/// the later `Finish()` call, which uses plain [`not_the_bees`]).
pub(crate) fn not_the_bees_obsidian_non_solid(
    world: &mut World,
    gv: &GenVars,
    rng: &mut Rng,
    opts: &GenOptions,
) {
    not_the_bees_with(world, gv, rng, opts, true);
}

fn not_the_bees_with(
    world: &mut World,
    gv: &GenVars,
    rng: &mut Rng,
    opts: &GenOptions,
    obsidian_non_solid: bool,
) {
    let flags = opts.flags;
    if flags.contains(SeedFlags::SKYBLOCK) || !flags.contains(SeedFlags::NOT_THE_BEES) {
        return;
    }
    let (width, height) = (world.width, world.height);
    let lava_line = gv.lava_line;
    let remix = flags.contains(SeedFlags::REMIX);
    let tenth = flags.contains(SeedFlags::TENTH_ANNIVERSARY);
    let dst = flags.contains(SeedFlags::DONT_STARVE);
    let drunk = flags.contains(SeedFlags::DRUNK);
    let dual = opts.micro_flags.contains(MicroSeedFlags::DUAL_DUNGEONS);
    let dual_sets = if dual { dual_dungeon_tile_sets(gv) } else { None };
    // `:25113-25122` — the side band + the deep-hive line.
    let num = width / 7;
    let num2 = if remix { height - 180 } else { (lava_line + height - 180) / 2 };
    // The dungeon side is `gv.dungeon_side_left` (`GenVars.CurrentDungeonGenVars
    // .dungeonSide`, M5-BIOME): the `<= Left` arm reads `i < width/2`,
    // `>= Right` reads `i > width/2`; on a dual-dungeon world this is still
    // dungeon 0's side (see `not_the_bees_cell`, A06-0055).
    for i in 5..width - 5 {
        for j in 5..height - 180 {
            not_the_bees_cell(
                world, gv, rng, i, j, num, num2, lava_line, flags, remix, tenth, dst, drunk, dual,
                dual_sets.as_ref(), obsidian_non_solid,
            );
        }
    }
}

/// One cell of the `NotTheBees` sweep — the C#'s per-tile body, in order.
#[allow(clippy::too_many_arguments)]
fn not_the_bees_cell(
    world: &mut World,
    gv: &GenVars,
    rng: &mut Rng,
    i: i32,
    j: i32,
    num: i32,
    num2: i32,
    lava_line: i32,
    flags: SeedFlags,
    remix: bool,
    tenth: bool,
    dst: bool,
    drunk: bool,
    dual: bool,
    dual_sets: Option<&DungeonTileSets>,
    obsidian_non_solid: bool,
) {
    let width = world.width;
    let height = world.height;
    // `:25127` — the ocean/beach flag (the two Next(3) draws short-circuit:
    // ocean_depths true skips both).
    let flag = crate::scene::ocean_depths(world.world_surface, world.rock_layer, i, width, j)
        || ((j as f64) < (world.world_surface + world.rock_layer * 2.0) / 3.0 + rng.range(0, 3) as f64
            && (i < BEACH_DISTANCE - 50 - rng.range(0, 3) || i > width - BEACH_DISTANCE + 50 + rng.range(0, 3)));
    // `:25128-25131` — the remix side/depth skip (the three Next(3) draws).
    if remix
        && (i < num + rng.range(0, 3)
            || i >= width - num - rng.range(0, 3)
            || ((j as f64) > (world.world_surface * 2.0 + world.rock_layer) / 3.0 + rng.range(0, 3) as f64
                && j < height - 350 - rng.range(0, 3)))
    {
        return;
    }
    // `:25132-25149` — the ocean/dungeon-side arm (the C# `&` is
    // non-short-circuit, but `flag` is already computed). The side is
    // `GenVars.CurrentDungeonGenVars.dungeonSide` (`:25406`; A06-0055):
    // `CurrentDungeon` is reset to 0 at the end of the Dungeon pass
    // (`:14934`), so Final Cleanup's `NotTheBees` reads dungeon 0's side
    // (`gv.dungeon_side_left`) even on a dual-dungeon world — the `:11486`
    // flip only applies to dungeon 1's vars.
    let side_left = gv.dungeon_side_left;
    let side_hit = if side_left { i < width / 2 } else { i > width / 2 };
    if ((tenth || dst || side_hit) && !remix) && flag {
        ocean_side_arm(world, i, j);
        return;
    }
    // `:25150-25181` — the centre-strip arm (the two Next(3) draws).
    if !remix
        && (tenth || dst || drunk)
        && (i as f64) > width as f64 * 0.4 - rng.range(0, 3) as f64
        && (i as f64) < width as f64 * 0.6 + rng.range(0, 3) as f64
    {
        centre_strip_arm(world, rng, i, j, flags);
        return;
    }
    // `:25456-25460` / `:25363-25379` — the dual-dungeon skip: a considered
    // dungeon tile/cracked tile or a considered dungeon wall/edge/glass wall
    // inside the potential outer bounds keeps its conversion back (only the
    // paint-14 arms fire on it).
    let skip_dual = skip_on_dual_dungeons(world, gv, i, j, dual, dual_sets);
    // `:25182-25190` — the vines → hive conversion (`52` is skipped on dual;
    // vine flowers `382` still convert).
    let kind = kind_at(world, i, j);
    if (!skip_dual && kind == TILE_VINES) || kind == TILE_VINE_FLOWERS {
        set_kind(world, i, j, TILE_JUNGLE_VINES);
    }
    // `:25191-25194` — the dual-dungeon paint (needs no bounds).
    let kind = kind_at(world, i, j);
    if dual && active_at(world, i, j) && (TILE_DUNGEON.contains(&kind) || td::SET_CRACKED_BRICKS.has(kind)) {
        if let Some(t) = world.tile_mut(i, j) {
            t.set_paint(14);
        }
    }
    // `:25471-25541` — the solid-tile conversion cascade (the DST exclusion
    // list + the ore/marble/granite/silt/clay/bubble vetoes).
    let kind = kind_at(world, i, j);
    let dst_ok = !dst
        || remix
        || !matches!(kind, 1 | 147 | 161 | 30 | 321 | 158 | 190 | 162);
    if !skip_dual
        && (solid_or_sloped(world, i, j, obsidian_non_solid) || (active_at(world, i, j) && td::SET_CRACKED_BRICKS.has(kind)))
        && dst_ok
        && !td::SET_ORE.has(kind)
        && !matches!(kind, 368 | 367 | 123 | 40 | 379)
    {
        convert_solid_cell(world, rng, i, j, num2, lava_line, flags);
    }
    // `:25268-25296` — the exposed-hive grass skirts (inland band).
    if !skip_dual && !remix && j < height - 50 && j > 50 && i > BEACH_DISTANCE + 220 && i < width - BEACH_DISTANCE - 220 {
        hive_skirt(world, rng, i, j, TILE_HIVE, TILE_JUNGLE_GRASS);
        hive_skirt(world, rng, i, j, TILE_CRISPY_HONEY, 70);
    }
    // `:25297-25300` — the dual-dungeon wall paint.
    if dual && WALL_DUNGEON.contains(&wall_at(world, i, j)) {
        world.set_wall_paint(i, j, 14);
    }
    // `:25301-25338` — the wall conversion.
    if !skip_dual {
        convert_wall(world, rng, i, j, num2, flags);
    }
    // `:25339-25357` — the liquid honey arm.
    let liquid = world.tile(i, j).map_or(0, |t| t.liquid);
    if !skip_dual
        && (!tenth || remix || !((j as f64) < world.world_surface))
        && (!dst || remix)
        && liquid > 0
        && j <= lava_line + 2
    {
        if (i as f64) > width as f64 * 0.4 && (i as f64) < width as f64 * 0.6 {
            clear_honey(world, i, j);
        } else if (j as f64) > world.rock_layer && (i < BEACH_DISTANCE + 200 || i > width - BEACH_DISTANCE - 200) {
            clear_honey(world, i, j);
        } else if WALL_DUNGEON.contains(&wall_at(world, i, j)) {
            clear_honey(world, i, j);
        } else {
            set_honey(world, i, j);
        }
    }
}

/// The evil-radius conversion (`WorldGen.cs:25468-25519`): around an
/// ebonstone/crimstone (or remix surface corrupt/crimson grass) seed, the
/// jungle grass converts to corrupt/crimson jungle, the bee hive below dies,
/// and the plant above swaps to the evil plant (or dies if detritus/herbs).
/// `radius` is 20 (10 on remix); `crimson` picks the 662/201 pair over 661/24.
/// The plant swap is `PlaceTile`'s flower arm (`:60104-60166`), so its
/// `genRand` draws ride `rng`. A06-0010 / `WorldGen.cs:25752/25763/25778/25788`:
/// the `KillTile` calls likewise draw on that same pass `genRand` (`Main.rand`),
/// so the kills ride `rng` instead of a seed-fresh stand-in stream.
fn evil_radius(world: &mut World, rng: &mut Rng, m: i32, n: i32, radius: i32, crimson: bool) {
    let (jungle, plant) = if crimson {
        (TILE_CRIMSON_JUNGLE, TILE_CRIMSON_PLANTS)
    } else {
        (TILE_CORRUPT_JUNGLE, TILE_CORRUPT_PLANTS)
    };
    for x in m - radius..=m + radius {
        for y in n - radius..=n + radius {
            if active_at(world, x, y) && kind_at(world, x, y) == TILE_JUNGLE_GRASS {
                if kind_at(world, x, y + 1) == TILE_BEE_HIVE {
                    kill_tile(world, x, y + 1, true, &mut rng.0);
                }
                set_kind(world, x, y, jungle);
                let above = kind_at(world, x, y - 1);
                if active_at(world, x, y - 1) && (above == TILE_JUNGLE_PLANTS || above == TILE_JUNGLE_PLANTS2) {
                    deactivate(world, x, y - 1);
                    // `:25504-25506` / `:25517-25519` — `PlaceTile(…, 24/201)`:
                    // the flower arm (fit gate + the `Next(13)` thorn roll).
                    place_flower_tile(world, x, y - 1, plant, &mut rng.0);
                } else if crimson && (above == TILE_PLANT_DETRITUS || above == TILE_IMMATURE_HERBS) {
                    // `:25507-25515` — the CRIMSON arm nests this else-if
                    // inside the `active && type == 60` block.
                    kill_tile(world, x, y - 1, true, &mut rng.0);
                }
            } else if !crimson {
                // `:25487-25490` — the CORRUPT arm's else-if hangs off the
                // 60 test itself (every non-60 cell in the radius).
                let above = kind_at(world, x, y - 1);
                if above == TILE_PLANT_DETRITUS || above == TILE_IMMATURE_HERBS {
                    kill_tile(world, x, y - 1, true, &mut rng.0);
                }
            }
        }
    }
}

/// One cell of the `FinishNotTheBees` main sweep (`WorldGen.cs:25436-25630`).
/// `cloud_row` is the last cloud row (`num`); `bubble_solid` is false (the
/// `tileSolid[379]` window). The larva roll at the tail is the C#'s `continue`
/// gate — the per-cell draws ride `rng` in statement order.
#[allow(clippy::too_many_arguments)]
fn finish_cell(
    world: &mut World,
    rng: &mut Rng,
    m: i32,
    n: i32,
    cloud_row: i32,
    lava_line: i32,
    flags: SeedFlags,
    gv: &GenVars,
    dual: bool,
    dual_sets: Option<&DungeonTileSets>,
) {
    // `:25714-25717` — the per-cell dual-dungeon `continue` (before `num8`
    // and every draw): a dual world's considered dungeon tile/cracked tile or
    // considered dungeon wall/edge/glass wall inside a potential outer rect
    // keeps the whole cell.
    if skip_on_dual_dungeons(world, gv, m, n, dual, dual_sets) {
        return;
    }
    let remix = flags.contains(SeedFlags::REMIX);
    let dst = flags.contains(SeedFlags::DONT_STARVE);
    let tenth = flags.contains(SeedFlags::TENTH_ANNIVERSARY);
    let ftw = flags.contains(SeedFlags::FOR_THE_WORTHY);
    let no_traps = flags.contains(SeedFlags::NO_TRAPS);
    let width = world.width;
    // `:25444` — num8 = active ? type : -1 (the port's u16::MAX sentinel for
    // the C# -1; none of the compared ids is 0 or MAX, so the arms match).
    let num8 = if active_at(world, m, n) { kind_at(world, m, n) } else { u16::MAX };
    // `:25445-25448` — the FTW altar → crispy honey.
    if ftw && !tenth && num8 == TILE_HELLSTONE_BRICK {
        set_kind(world, m, n, TILE_CRISPY_HONEY);
    }
    // `:25449-25454` — the above-cloud honey block → water.
    if n < cloud_row && num8 == TILE_HONEY_BLOCK {
        deactivate(world, m, n);
        if let Some(t) = world.tile_mut(m, n) {
            t.liquid = 255;
            t.clear_liquid_kind(); // liquidType(0)
        }
    }
    // `:25455-25458` — the DST/noTraps spikes → wooden spikes.
    if (dst || no_traps) && !tenth && num8 == TILE_SPIKES {
        set_kind(world, m, n, TILE_WOODEN_SPIKES);
    }
    // `:25733-25736` — the bamboo TileFrame rides the post-pipeline framer.
    // `:25463-25493` — the corrupt radius.
    let num9 = if remix { 10 } else { 20 };
    if num8 == TILE_EBONSTONE || (remix && num8 == TILE_CORRUPT_GRASS && (n as f64) < world.world_surface) {
        evil_radius(world, rng, m, n, num9, false);
    } else if num8 == TILE_CRIMSTONE || (remix && num8 == TILE_CRIMSON_GRASS && (n as f64) < world.world_surface) {
        evil_radius(world, rng, m, n, num9, true);
    }
    // `:25520-25523` — the vines on a hive/jungle/mahogany-leaf seat → hive.
    if (num8 == TILE_VINE_FLOWERS || num8 == TILE_VINES)
        && active_at(world, m, n - 1)
        && matches!(kind_at(world, m, n - 1), 62 | 60 | 384)
    {
        set_kind(world, m, n, TILE_JUNGLE_VINES);
    }
    // `:25524-25534` — the grass spread by the lava line (the Next(-2,3)
    // draw runs for EVERY cell — the C# evaluates the `if` condition first).
    if n > lava_line + rng.range(-2, 3) + 2 {
        if !remix {
            spread_grass_bubble_rng(world, m, n, TILE_MUD, 70, false, &mut rng.0);
        }
    } else {
        spread_grass_bubble_rng(world, m, n, TILE_MUD, TILE_JUNGLE_GRASS, false, &mut rng.0);
    }
    // `:25535-25537` — the three band lines (the Next(5)/Next(-2,3) draws
    // run for EVERY cell — the C# computes them before the gate).
    let num14 = lava_line + rng.range(0, 5);
    let num15 = world.world_surface as i32 + rng.range(-2, 3) + 35;
    let num16 = (num14 + num15) / 2;
    // `:25538-25585` — the beach-band ice/snow conversion (the two
    // Next(-2,3) beach draws short-circuit on the left band).
    if n > num15
        && n <= num14
        && (m < BEACH_DISTANCE + 200 - 20 - rng.range(-2, 3)
            || m > width - BEACH_DISTANCE - 200 + 20 + rng.range(-2, 3))
    {
        if wall_at(world, m, n) == WALL_HIVE {
            if let Some(t) = world.tile_mut(m, n) {
                t.wall = 0;
            }
        }
        if world.tile(m, n).is_some_and(|t| t.liquid > 0) {
            clear_honey(world, m, n);
            clear_lava(world, m, n);
        }
        if num8 == TILE_MUD {
            let any_jungle = [(m - 1, n - 1), (m, n - 1), (m + 1, n - 1), (m - 1, n), (m, n), (m + 1, n), (m - 1, n + 1), (m, n + 1), (m + 1, n + 1)]
                .iter()
                .any(|&(x, y)| kind_at(world, x, y) == TILE_JUNGLE_GRASS);
            if !any_jungle {
                set_kind(world, m, n, if n < num16 { TILE_ICE } else { TILE_SNOW });
            }
        }
        if num8 == TILE_HIVE || num8 == TILE_CRISPY_HONEY {
            set_kind(world, m, n, if n > num16 { TILE_ICE } else { TILE_SNOW });
        }
    }
    // `:25586-25607` — the deep ore demotion.
    if !remix && !dst {
        finish_ore_demotion(world, rng, m, n, num8, lava_line);
    }
    // `:25608-25629` — the larva roll (the continue gate).
    let honey = world.tile(m, n).is_some_and(|t| t.liquid_kind() == crate::tile::LiquidKind::Honey);
    let liquid = world.tile(m, n).map_or(0, |t| t.liquid);
    if n <= cloud_row
        || m <= 350
        || m >= width - 350
        || (liquid != 0 && !honey)
        || (tenth && !remix)
    {
        return;
    }
    let roll = if dst || remix {
        rng.range(0, 600)
    } else if no_traps {
        rng.range(0, 150)
    } else {
        rng.range(0, 225)
    };
    if roll == 0 {
        place_larva(world, m, n);
    }
}

/// The deep ore demotion (`WorldGen.cs:25586-25607`): iron/copper/tin/lead
/// → dirt below `(lavaLine + rockLayer*2)/3`, silt/clay → stone below
/// `(lavaLine + rockLayer)/2`. The `Next(-2,3)` draw runs only inside the
/// matching case arm (the C# switch).
fn finish_ore_demotion(world: &mut World, rng: &mut Rng, m: i32, n: i32, num8: u16, lava_line: i32) {
    match num8 {
        TILE_IRON | TILE_COPPER | TILE_TIN | TILE_LEAD => {
            if (n as f64) > (lava_line as f64 + world.rock_layer * 2.0) / 3.0 + rng.range(-2, 3) as f64 + 2.0 {
                set_kind(world, m, n, TILE_DIRT);
            }
        }
        TILE_CLAY | TILE_SILT => {
            if (n as f64) > (lava_line as f64 + world.rock_layer) / 2.0 + rng.range(-2, 3) as f64 + 2.0 {
                set_kind(world, m, n, TILE_STONE);
            }
        }
        _ => {}
    }
}

/// `WorldGen.Place3x3` for the larva 231 (`WorldGen.cs:54074-54174`, the
/// `num = -2` arm): the 3×3 block sits with its bottom row at `y`, the two
/// rows above it clear, and a solid floor at `y+1`. Draw-free. The frames
/// ride the framer (the single-tile idiom).
fn place_larva(world: &mut World, x: i32, y: i32) {
    // `PlaceTile(m, n, 231)` (`WorldGen.cs:60070-60073`): the pre-dispatch
    // `Clear(Tile | TilePaint | Slope)` runs on the inactive target before the
    // 231 `Place3x3` dispatch (`:60564-60567`), and stays even when Place3x3
    // then refuses (`:54081-54107`).
    if world.tile(x, y).is_some_and(|t| !t.active()) {
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = 0;
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_paint(0);
            t.set_slope(0);
            t.flags &= !(FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
        }
        world.set_invisible_block(x, y, false);
    } else if td::SET_RESETS_HALF_BRICK_PLACEMENT_ATTEMPT.has(TILE_LARVA)
        && !world
            .tile(x, y)
            .is_some_and(|t| world.frame_important.get(t.kind as usize).copied().unwrap_or(false))
    {
        // `:60074-60079` (A06-0056): an ACTIVE non-frame-important occupant
        // gets its half-brick and frames reset even though the 231 `Place3x3`
        // below refuses the occupied 3×3.
        if let Some(t) = world.tile_mut(x, y) {
            t.flags &= !FLAG_HALF_BRICK;
            t.frame_x = 0;
            t.frame_y = 0;
        }
    }
    let mut ok = true;
    for i in x - 1..x + 2 {
        for j in y - 2..y + 1 {
            if active_at(world, i, j) {
                ok = false;
            }
        }
    }
    for k in x - 1..x + 2 {
        if !solid_tile2(world, k, y + 1, false) {
            ok = false;
            break;
        }
    }
    if !ok {
        return;
    }
    for dx in -1..=1i32 {
        for dy in -2..=0i32 {
            if let Some(t) = world.tile_mut(x + dx, y + dy) {
                t.kind = TILE_LARVA;
                t.flags |= FLAG_ACTIVE;
                t.frame_x = ((dx + 1) * 18) as i16;
                t.frame_y = ((dy + 2) * 18) as i16;
            }
        }
    }
}

/// `Spread.Wall2` (`WorldGen.cs:3343-3451`): the BFS wall flood. The C#'s
/// two-list wave order (list[0] removal) is a FIFO queue here — the write
/// order is identical (a cell's wall is set before its neighbours enqueue).
/// `maxWallOut2 = 5000` caps the non-solid conversions; wall 62 stops at air
/// and spreads 8-way + the ±2 x arms (`WallSpreadStopsAtAir`, `WallID.cs:99`).
/// `bubble_solid` models the `tileSolid[379]` window: the DST arm passes
/// false (the flood runs inside `FinishNotTheBees`, `WorldGen.cs:25668`).
pub(crate) fn spread_wall2(world: &mut World, x: i32, y: i32, wall_type: u16, bubble_solid: bool) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let stops_at_air = wall_type == WALL_GRASS || wall_type == WALL_SPIDER;
    let mut count = 0i32;
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut queue: VecDeque<(i32, i32)> = VecDeque::new();
    queue.push_back((x, y));
    while let Some((cx, cy)) = queue.pop_front() {
        if !in_world(world, cx, cy, 1) {
            continue;
        }
        seen.insert((cx, cy));
        let cur = wall_at(world, cx, cy);
        if cur == wall_type || WALL_NO_SPREAD.contains(&cur) {
            continue;
        }
        if !solid_tile(world, cx, cy, bubble_solid) {
            if stops_at_air && cur == 0 {
                continue;
            }
            count += 1;
            if count >= MAX_WALL_OUT2 {
                continue;
            }
            if let Some(t) = world.tile_mut(cx, cy) {
                t.wall = wall_type;
            }
            let mut push = |nx: i32, ny: i32| {
                if !seen.contains(&(nx, ny)) {
                    queue.push_back((nx, ny));
                }
            };
            push(cx - 1, cy);
            push(cx + 1, cy);
            push(cx, cy - 1);
            push(cx, cy + 1);
            if stops_at_air {
                push(cx - 1, cy - 1);
                push(cx + 1, cy - 1);
                push(cx - 1, cy + 1);
                push(cx + 1, cy + 1);
                push(cx - 2, cy);
                push(cx + 2, cy);
            }
        } else if active_at(world, cx, cy) {
            if let Some(t) = world.tile_mut(cx, cy) {
                t.wall = wall_type;
            }
        }
    }
}

/// The DST spider-web arm's surface seed scan (`WorldGen.cs:25632-25715`):
/// the jungle-grass/mud cells on a mud/grass wall with an open neighbour seed
/// a `Spread.Wall2(…, 62)` flood. The per-cell `Next(3)` veto (flipped on FTW)
/// and the row-band `Next(3)` draw ride `rng`.
fn dst_surface_seeds(world: &mut World, rng: &mut Rng, flags: SeedFlags) {
    let ftw = flags.contains(SeedFlags::FOR_THE_WORTHY);
    let width = world.width;
    let surface = world.world_surface;
    for x in 50..width - 50 {
        // `:25636` — the bound is a `for`-condition draw: `Next(3)` is rolled
        // once per row (and once more for the failing test), not once per
        // column. The `while` keeps that stream order.
        let mut y = 50;
        while (y as f64) < surface + rng.range(0, 3) as f64 {
            let mut veto = rng.range(0, 3) == 0;
            if ftw {
                veto = !veto;
            }
            if !veto {
                // `:25910-25920` — the C# `for` increment runs on `continue`
                // too, so the row advances exactly once per iteration.
                y += 1;
                continue;
            }
            let mut open = false;
            let mut seed: (i32, i32) = (-1, -1);
            // `:25650-25676` — the jungle-grass + mud-wall arm.
            if active_at(world, x, y) && kind_at(world, x, y) == TILE_JUNGLE_GRASS && wall_at(world, x, y) == WALL_MUD {
                for nx in x - 1..=x + 1 {
                    for ny in y - 1..=y + 1 {
                        if wall_at(world, nx, ny) == 0 && !solid_tile(world, nx, ny, false) {
                            open = true;
                        }
                    }
                }
                if open {
                    for nx in x - 1..=x + 1 {
                        for ny in y - 1..=y + 1 {
                            if wall_at(world, nx, ny) == WALL_MUD && !solid_tile(world, nx, ny, false) {
                                seed = (nx, ny);
                            }
                        }
                    }
                }
            }
            // `:25677-25703` — the dirt + grass-wall arm (DST only).
            if active_at(world, x, y) && kind_at(world, x, y) == TILE_GRASS && wall_at(world, x, y) == WALL_GRASS {
                for nx in x - 1..=x + 1 {
                    for ny in y - 1..=y + 1 {
                        if wall_at(world, nx, ny) == 0 && !solid_tile(world, nx, ny, false) {
                            open = true;
                        }
                    }
                }
                if open {
                    for nx in x - 1..=x + 1 {
                        for ny in y - 1..=y + 1 {
                            if wall_at(world, nx, ny) == WALL_GRASS && !solid_tile(world, nx, ny, false) {
                                seed = (nx, ny);
                            }
                        }
                    }
                }
            }
            if open && seed.0 > -1 && seed.1 > -1 {
                spread_wall2(world, seed.0, seed.1, WALL_SPIDER, false);
            }
            y += 1;
        }
    }
}

/// The DST spider-web arm's cobweb placement (`WorldGen.cs:25716-25752`):
/// the wall-62 cells above the rock layer clear their liquid (`lava(false)`),
/// then the `Next(10) == 0` veto skips about one eligible cell in ten; the
/// other nine roll the `Next(2,5)` box and place a cobweb when a solid sits
/// in it. The `TileFrame` rides the framer.
fn dst_cobwebs(world: &mut World, rng: &mut Rng) {
    let width = world.width;
    for x in 200..width - 200 {
        for y in 50..world.rock_layer as i32 {
            if wall_at(world, x, y) == WALL_SPIDER {
                if let Some(t) = world.tile_mut(x, y) {
                    t.liquid = 0;
                }
                clear_lava(world, x, y);
            }
            if wall_at(world, x, y) != WALL_SPIDER || active_at(world, x, y) || rng.range(0, 10) == 0 {
                continue;
            }
            let r = rng.range(2, 5);
            let mut solid_near = false;
            'scan: for nx in x - r..=x + r {
                for ny in y - r..=y + r {
                    if solid_tile(world, nx, ny, false) {
                        solid_near = true;
                        break 'scan;
                    }
                }
            }
            if solid_near {
                place_single(world, x, y, TILE_COBWEB);
            }
        }
    }
}

/// The surface strip (`WorldGen.cs:25754-25791`): above the last cloud row,
/// clear honey + convert the honey drip, then (non-remix) jungle grass → dirt
/// with the vanity-tree roll + grass placement, mud → dirt; remix grows a
/// forest tree instead. The tree draws ride the host's pass `rng` (the C#
/// `genRand`, `WorldGen.cs:4349`).
fn surface_strip(world: &mut World, rng: &mut Rng, cloud_row: i32, remix: bool) {
    let width = world.width;
    for y in 20..cloud_row {
        for x in 20..=width - 20 {
            clear_honey(world, x, y);
            if kind_at(world, x, y) == TILE_HONEY_DRIP {
                set_kind(world, x, y, TILE_WATER_DRIP);
            }
            if !remix {
                if kind_at(world, x, y) == TILE_JUNGLE_GRASS {
                    set_kind(world, x, y, TILE_GRASS);
                    if rng.range(0, 2) == 0 {
                        try_growing_tree_by_type(world, 616, x, y, rng);
                    } else {
                        try_growing_tree_by_type(world, 596, x, y, rng);
                    }
                    if !active_at(world, x, y - 1) {
                        // `:26052` — `PlaceTile(num41, num40 - 1, 3)`: the flower
                        // arm, not the plain single-tile write.
                        place_flower_tile(world, x, y - 1, TILE_PLANTS, &mut rng.0);
                    }
                }
                if kind_at(world, x, y) == TILE_MUD {
                    set_kind(world, x, y, TILE_DIRT);
                }
            } else {
                // `:25788` — TryGrowingTreeByType(5) dispatches to GrowTree
                // (`:30645-30652`, `case 5: result = GrowTree(...)`); the
                // port's `try_growing_tree_by_type` has the same arm
                // (`trees.rs:827` — `5 => grow_tree_phase`), so the direct
                // `grow_tree` call below hits the identical target.
                grow_tree(world, x, y, rng);
            }
        }
    }
}

/// `WorldGen.PlaceTile(i, j, 61)`'s type-61 arm (`WorldGen.cs:60179-60227`):
/// the jungle plant / thorns chain. The below-gate (active, slope 0, no
/// half-brick, ground 60 or 226) skips every draw when it fails; otherwise
/// the draws run in the C# else-if order — `Next(16)` (thorns 69 above the
/// surface on non-brick ground), `Next(60)` / `Next(230)` (the bloom frames
/// 144/162 under `flag2 = j > rockLayer || remix`, forced false on brick),
/// `Next(15)` (the `Next(3)`/`Next(2)`/`Next(13)` frame band) and the plain
/// `Next(6) * 18` arm. The `&` conjunctions evaluate their left roll
/// unconditionally, as in the C#. `SquareTileFrame` rides the deferred
/// framing seam (the module note).
fn place_tile_jungle_plant(world: &mut World, rng: &mut Rng, i: i32, j: i32) {
    // `PlaceTile`'s pre-dispatch `Clear(Tile | TilePaint | Slope)`
    // (`:60070-60073`, `Tile.cs:744-790`): runs before the type-61 arm's
    // below-gate (`:60181-60183`), so a refused placement still leaves the
    // inactive target cleared; the wall, liquid and wiring survive.
    if world.tile(i, j).is_some_and(|t| !t.active()) {
        if let Some(t) = world.tile_mut(i, j) {
            t.kind = 0;
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_paint(0);
            t.set_slope(0);
            t.flags &= !(FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
        }
        world.set_invisible_block(i, j, false);
    }
    // The below-gate (`:60181-60183`).
    let Some(below) = world.tile(i, j + 1).copied() else {
        return;
    };
    if !below.active()
        || below.slope() != 0
        || below.half_brick()
        || (below.kind != TILE_JUNGLE_GRASS && below.kind != TILE_LIHZAHRD_BRICK)
    {
        return;
    }
    // The type-226 brick arm (`:60184-60188`).
    let flag = below.kind == TILE_LIHZAHRD_BRICK;
    // `flag2 = (double)j > Main.rockLayer || Main.remixWorld || remixWorldGen`;
    // the remix seed stands for the generation-time flag (the
    // `biome_detail.rs` type-61 arm reads it the same way).
    let remix = world.seeds.contains(SeedFlags::REMIX);
    let mut flag2 = j as f64 > world.rock_layer || remix;
    if flag {
        flag2 = false;
    }
    // `:60186-60224`: the else-if chain (the left roll of every `&` runs).
    if rng.range(0, 16) == 0 && j as f64 > world.world_surface && !flag {
        if let Some(t) = world.tile_mut(i, j) {
            t.kind = TILE_JUNGLE_THORNS;
            t.flags |= FLAG_ACTIVE;
        }
    } else if rng.range(0, 60) == 0 && flag2 {
        if let Some(t) = world.tile_mut(i, j) {
            t.kind = TILE_JUNGLE_PLANTS;
            t.frame_x = 144;
            t.flags |= FLAG_ACTIVE;
        }
    } else if rng.range(0, 230) == 0 && flag2 {
        if let Some(t) = world.tile_mut(i, j) {
            t.kind = TILE_JUNGLE_PLANTS;
            t.frame_x = 162;
            t.flags |= FLAG_ACTIVE;
        }
    } else if rng.range(0, 15) == 0 && !flag {
        let fx = if rng.range(0, 3) != 0 {
            (rng.range(0, 2) * 18 + 108) as i16
        } else {
            (rng.range(0, 13) * 18 + 180) as i16
        };
        if let Some(t) = world.tile_mut(i, j) {
            t.kind = TILE_JUNGLE_PLANTS;
            t.frame_x = fx;
            t.flags |= FLAG_ACTIVE;
        }
    } else {
        let fx = (rng.range(0, 6) * 18) as i16;
        if let Some(t) = world.tile_mut(i, j) {
            t.kind = TILE_JUNGLE_PLANTS;
            t.frame_x = fx;
            t.flags |= FLAG_ACTIVE;
        }
    }
}

/// `WorldGen.OverGrownDungeon` (`WorldGen.cs:24236-24300`): per-column, a
/// random dungeon-wall anchor grows jungle grass over the NON-enclosed dungeon
/// bricks (an open cell above), with a tree/jungle-plant above and a 1-in-3
/// vine cascade below. The Left anchor draw always runs; the Right anchor
/// draw/overwrite runs only when the dungeon is on the Right
/// (`WorldGen.cs:24241-24245`). Runs after the `tileSolid[379]` restore
/// (`dual` is `SecretSeed.dualDungeons.Enabled`).
fn over_grown_dungeon(world: &mut World, rng: &mut Rng, dual: bool, dungeon_side_left: bool) {
    let (width, height) = (world.width, world.height);
    for _ in 0..width {
        // `:24241-24245` — the Left anchor draw, then the Right overwrite
        // only on a Right dungeon.
        let mut num = rng.range(50, width / 2);
        if !dungeon_side_left {
            num = rng.range(width / 2, width - 50);
        }
        let num2 = rng.range(50, height - 50);
        if !WALL_DUNGEON.contains(&wall_at(world, num, num2)) {
            continue;
        }
        let num3 = rng.range(5, 16);
        for j in num - num3..=num + num3 {
            for k in num2 - num3..=num2 + num3 {
                if !active_at(world, j, k) || !TILE_DUNGEON.contains(&kind_at(world, j, k)) {
                    continue;
                }
                let flag = !active_at(world, j - 1, k - 1) || !active_at(world, j, k - 1) || !active_at(world, j + 1, k - 1);
                // `:24261` — `if (A || B) continue;`: A is the enclosed-brick
                // test below; B is `(flag || !SolidTile3(j, k-1)) &&
                // SecretSeed.dualDungeons.Enabled`. In a classic
                // world B never fires, so only the NON-enclosed dungeon bricks
                // (an open cell above) convert.
                let enclosed = !flag
                    && active_at(world, j - 1, k)
                    && active_at(world, j + 1, k)
                    && active_at(world, j - 1, k + 1)
                    && active_at(world, j, k + 1)
                    && active_at(world, j + 1, k - 1);
                if enclosed || ((flag || !solid_tile3(world, j, k - 1)) && dual) {
                    continue;
                }
                set_kind(world, j, k, TILE_JUNGLE_GRASS);
                if let Some(t) = world.tile_mut(j, k) {
                    t.set_paint(0);
                }
                if !active_at(world, j, k - 1) && !grow_tree(world, j, k, rng) {
                    // `:24269` — `PlaceTile(j, k - 1, 61, mute: true)`: the
                    // type-61 arm draws (thorns 69 / bloom frames / plain
                    // frameX), not a draw-free single-tile write.
                    place_tile_jungle_plant(world, rng, j, k - 1);
                }
                if active_at(world, j, k + 1) || rng.range(0, 3) == 0 {
                    continue;
                }
                place_single(world, j, k + 1, TILE_JUNGLE_VINES);
                if active_at(world, j, k + 2) {
                    continue;
                }
                place_single(world, j, k + 2, TILE_JUNGLE_VINES);
                if !active_at(world, j, k + 3) {
                    place_single(world, j, k + 3, TILE_JUNGLE_VINES);
                    if !active_at(world, j, k + 4) && rng.range(0, 4) != 0 {
                        place_single(world, j, k + 4, TILE_JUNGLE_VINES);
                    }
                    if !active_at(world, j, k + 5) && rng.range(0, 3) != 0 {
                        place_single(world, j, k + 5, TILE_JUNGLE_VINES);
                    }
                    if !active_at(world, j, k + 6) && rng.range(0, 2) != 0 {
                        place_single(world, j, k + 6, TILE_JUNGLE_VINES);
                    }
                }
            }
        }
    }
}

/// The FTW+NTB `SpiderWallRemover` search loops (`WorldGen.cs:25681-25709`):
/// `maxTilesX/4` deep-band rolls + `maxTilesX/3` mid-band rolls, each a
/// ≤10000-draw wall-62 search then `SpiderWallRemover(x, y)` — called even
/// when the search fails (the C# falls through with the last roll). The
/// sub-vanilla guard skips an inverted band before any draw (the C# throws).
fn spider_wall_search(world: &mut World, rng: &mut Rng) {
    let (width, height) = (world.width, world.height);
    let underworld = height - 200; // Main.UnderworldLayer (Main.cs:2790)
    let surface = world.world_surface as i32;
    // `:25683-25695` — the deep band (UnderworldLayer+10 .. maxTilesY-20).
    let (deep_lo, deep_hi) = (underworld + 10, height - 20);
    if deep_hi > deep_lo {
        for _ in 0..width / 4 {
            let mut x = rng.range(20, width - 20);
            let mut y = rng.range(deep_lo, deep_hi);
            let mut budget = 10000;
            while wall_at(world, x, y) != WALL_SPIDER && budget > 0 {
                budget -= 1;
                x = rng.range(20, width - 20);
                y = rng.range(deep_lo, deep_hi);
            }
            spider_wall_remover(world, rng, x, y);
        }
    }
    // `:25696-25708` — the mid band (worldSurface .. UnderworldLayer-30).
    let (mid_lo, mid_hi) = (surface, underworld - 30);
    if mid_hi > mid_lo {
        for _ in 0..width / 3 {
            let mut x = rng.range(20, width - 20);
            let mut y = rng.range(mid_lo, mid_hi);
            let mut budget = 10000;
            while wall_at(world, x, y) != WALL_SPIDER && budget > 0 {
                budget -= 1;
                x = rng.range(20, width - 20);
                y = rng.range(mid_lo, mid_hi);
            }
            spider_wall_remover(world, rng, x, y);
        }
    }
}

/// `WorldGen.FinishNotTheBees` (`WorldGen.cs:25662-26071`): the not-the-bees
/// host — the cloud-row scan, the FTW+NTB spider-wall remover search loops
/// (wiring the W4-g41 `spider_wall_remover`), the main conversion sweep, the
/// DST spider-web arm, the surface strip and `OverGrownDungeon`. Draws
/// exclusively on `pass_rng("FinishNotTheBees")`, tree growth included (the
/// C# `genRand`, `WorldGen.cs:4349`).
pub(crate) fn finish_not_the_bees(world: &mut World, gv: &GenVars, rng: &mut Rng, opts: &GenOptions) {
    let flags = opts.flags;
    // `:25664-25667` — the seed/skyblock gate.
    if !flags.contains(SeedFlags::NOT_THE_BEES) || flags.contains(SeedFlags::SKYBLOCK) {
        return;
    }
    let (width, height) = (world.width, world.height);
    let lava_line = gv.lava_line;
    let remix = flags.contains(SeedFlags::REMIX);
    let dst = flags.contains(SeedFlags::DONT_STARVE);
    let ftw = flags.contains(SeedFlags::FOR_THE_WORTHY);
    let tenth = flags.contains(SeedFlags::TENTH_ANNIVERSARY);
    // `:25668` — tileSolid[379] = false (the in-window solid tests veto 379;
    // the boot table is immutable, so nothing is restored after).
    // `:25669-25680` — the cloud-row scan (keeps the LAST cloud row).
    let mut cloud_row = 0i32;
    let mut i = 20i32;
    while (i as f64) < world.world_surface {
        for j in 20..width - 20 {
            if world.tile(j, i).is_some_and(|t| t.active() && td::SET_CLOUDS.has(t.kind)) {
                cloud_row = i;
                break;
            }
        }
        i += 1;
    }
    // `:25681-25709` — the FTW+NTB spider-wall remover search loops.
    if ftw && !tenth {
        spider_wall_search(world, rng);
    }
    // `:25710-25905` — the main conversion sweep (the dual skip is its first
    // per-cell statement, `:25714`).
    let dual = opts.micro_flags.contains(MicroSeedFlags::DUAL_DUNGEONS);
    let dual_sets = if dual { dual_dungeon_tile_sets(gv) } else { None };
    for m in 25..width - 25 {
        for n in 25..height - 25 {
            finish_cell(world, rng, m, n, cloud_row, lava_line, flags, gv, dual, dual_sets.as_ref());
        }
    }
    // `:25906-26027` — the DST spider-web arm (`!noSpiders` reads the micro
    // flags; the 1.4.6.2 gate ignores the secret-seed count).
    if dst && !remix && !no_spider_caves_actually(opts.micro_flags) {
        dst_surface_seeds(world, rng, flags);
        dst_cobwebs(world, rng);
    }
    // `:26028-26065` — the surface strip.
    surface_strip(world, rng, cloud_row, remix);
    // `:26066` — tileSolid[379] = true (the boot table already carries it).
    // `:26067-26070` - OverGrownDungeon (!remix).
    if !remix {
        over_grown_dungeon(world, rng, dual, gv.dungeon_side_left);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::LiquidKind;

    /// A small all-air test world with the surface/rock lines pinned.
    fn air(width: i32, height: i32, surface: f64, rock: f64) -> World {
        let mut world = World::new("ntb".into(), width, height);
        world.world_surface = surface;
        world.rock_layer = rock;
        world
    }

    fn put(world: &mut World, x: i32, y: i32, kind: u16) {
        let i = world.index(x, y);
        world.tiles[i].kind = kind;
        world.tiles[i].flags |= FLAG_ACTIVE;
    }

    fn wall(world: &mut World, x: i32, y: i32, wall: u16) {
        let i = world.index(x, y);
        world.tiles[i].wall = wall;
    }

    fn opts(flags: u16) -> GenOptions {
        GenOptions {
            flags: SeedFlags::from(flags),
            ..Default::default()
        }
    }

    fn gv(lava_line: i32) -> GenVars {
        let mut gv = GenVars::default();
        gv.lava_line = lava_line;
        gv
    }

    /// The seed gate: a classic world never enters either function — the
    /// tiles are byte-identical and no stream draw lands.
    #[test]
    fn classic_world_is_untouched() {
        let mut w = air(200, 160, 60.0, 90.0);
        put(&mut w, 100, 70, TILE_JUNGLE_GRASS);
        wall(&mut w, 100, 70, WALL_MUD);
        let before = w.tiles.clone();
        let o = opts(0);
        let s = &mut Streams::new(7).pass_rng();
        not_the_bees(&mut w, &gv(100), s, &o);
        finish_not_the_bees(&mut w, &gv(100), s, &o);
        assert_eq!(w.tiles, before, "a classic world reads no NTB flag");
    }

    /// The skyblock gate: both functions return before any draw.
    #[test]
    fn skyblock_skips_the_host() {
        let mut w = air(200, 160, 60.0, 90.0);
        put(&mut w, 100, 70, TILE_JUNGLE_GRASS);
        let before = w.tiles.clone();
        let o = opts(SeedFlags::NOT_THE_BEES | SeedFlags::SKYBLOCK);
        let s = &mut Streams::new(7).pass_rng();
        not_the_bees(&mut w, &gv(100), s, &o);
        finish_not_the_bees(&mut w, &gv(100), s, &o);
        assert_eq!(w.tiles, before, "skyblock skips the conversion");
    }

    /// The vines → hive conversion (`:25187-25190`): a vine 52 / vine-flower
    /// 382 cell becomes jungle vine 62 regardless of solidity.
    #[test]
    fn vines_convert_to_hive() {
        let mut w = air(900, 400, 100.0, 180.0);
        put(&mut w, 450, 120, TILE_VINES);
        put(&mut w, 451, 120, TILE_VINE_FLOWERS);
        let o = opts(SeedFlags::NOT_THE_BEES);
        not_the_bees(&mut w, &gv(300), &mut Streams::new(3).pass_rng(), &o);
        assert_eq!(w.tiles[w.index(450, 120)].kind, TILE_JUNGLE_VINES);
        assert_eq!(w.tiles[w.index(451, 120)].kind, TILE_JUNGLE_VINES);
    }

    /// The slush → honey-block arm (`:25213-25218`): a solid slush 224 cell
    /// converts on a plain NTB world (!dst).
    #[test]
    fn slush_converts_to_honey_block() {
        let mut w = air(900, 400, 100.0, 180.0);
        put(&mut w, 450, 120, TILE_SLUSH);
        let o = opts(SeedFlags::NOT_THE_BEES);
        not_the_bees(&mut w, &gv(300), &mut Streams::new(3).pass_rng(), &o);
        assert_eq!(w.tiles[w.index(450, 120)].kind, TILE_HONEY_BLOCK);
    }

    /// The dirt → mud arm (`:25246-25249`): a solid dirt cell inland converts
    /// to mud 59.
    #[test]
    fn dirt_converts_to_mud() {
        let mut w = air(900, 400, 100.0, 180.0);
        put(&mut w, 450, 120, TILE_DIRT);
        let o = opts(SeedFlags::NOT_THE_BEES);
        not_the_bees(&mut w, &gv(300), &mut Streams::new(3).pass_rng(), &o);
        assert_eq!(w.tiles[w.index(450, 120)].kind, TILE_MUD);
    }

    /// The grass → jungle/mushroom band (`:25235-25245`): a grass cell above
    /// the lava line becomes jungle grass 60, below becomes mushroom 70.
    #[test]
    fn grass_converts_by_the_lava_line() {
        // The sweep covers j in 5..height-180; height 700 puts the
        // below-lava-line cell (350 > 300) inside the swept band.
        let mut w = air(900, 700, 100.0, 180.0);
        put(&mut w, 450, 120, TILE_GRASS); // above lava line 300
        put(&mut w, 450, 350, TILE_GRASS); // below lava line 300
        let o = opts(SeedFlags::NOT_THE_BEES);
        not_the_bees(&mut w, &gv(300), &mut Streams::new(3).pass_rng(), &o);
        assert_eq!(w.tiles[w.index(450, 120)].kind, TILE_JUNGLE_GRASS);
        assert_eq!(w.tiles[w.index(450, 350)].kind, 70);
    }

    /// The wall conversion (`:25329-25336`): a grass wall 63 becomes jungle
    /// wall 64; a plain stone wall 1 below the deep-hive line becomes hive 86.
    #[test]
    fn walls_convert_to_jungle_and_hive() {
        let mut w = air(900, 400, 100.0, 180.0);
        wall(&mut w, 450, 120, WALL_GRASS);
        wall(&mut w, 450, 130, 1); // stone wall, above num2 = (300+400-180)/2 = 260
        let o = opts(SeedFlags::NOT_THE_BEES);
        not_the_bees(&mut w, &gv(300), &mut Streams::new(3).pass_rng(), &o);
        assert_eq!(w.tiles[w.index(450, 120)].wall, WALL_JUNGLE);
        assert_eq!(w.tiles[w.index(450, 130)].wall, WALL_HIVE);
    }

    /// The liquid honey arm (`:25339-25357`): an inland water cell above the
    /// lava line turns to honey; the centre strip keeps water.
    #[test]
    fn liquid_turns_to_honey_inland() {
        let mut w = air(900, 400, 100.0, 180.0);
        // Left of the centre strip (0.4w..0.6w): the right-side inland
        // band is unreachable on a 900-wide world (the i > w/2 ocean arm
        // returns first); the honey arm's `else` covers this side.
        let i = w.index(340, 120);
        w.tiles[i].liquid = 100; // left-of-centre, above lava line
        let c = w.index(450, 120);
        w.tiles[c].liquid = 100; // centre strip (0.4*900 < 450 < 0.6*900)
        let o = opts(SeedFlags::NOT_THE_BEES);
        not_the_bees(&mut w, &gv(300), &mut Streams::new(3).pass_rng(), &o);
        assert_eq!(w.tiles[i].liquid_kind(), LiquidKind::Honey);
        assert_eq!(w.tiles[c].liquid_kind(), LiquidKind::Water);
    }

    /// The FTW altar → crispy-honey arm (`:25445-25448`) and the DST/noTraps
    /// spikes → wooden-spikes arm (`:25455-25458`) of the main sweep.
    #[test]
    fn finish_altar_and_spikes_arms() {
        let mut w = air(900, 400, 100.0, 180.0);
        put(&mut w, 450, 120, TILE_HELLSTONE_BRICK);
        put(&mut w, 450, 130, TILE_SPIKES);
        let o = opts(SeedFlags::NOT_THE_BEES | SeedFlags::FOR_THE_WORTHY | SeedFlags::NO_TRAPS);
        finish_not_the_bees(&mut w, &gv(300), &mut Streams::new(3).pass_rng(), &o);
        assert_eq!(w.tiles[w.index(450, 120)].kind, TILE_CRISPY_HONEY);
        assert_eq!(w.tiles[w.index(450, 130)].kind, TILE_WOODEN_SPIKES);
    }

    /// The deep ore demotion (`:25586-25607`): an iron cell deep below the
    /// `(lavaLine + rockLayer*2)/3` line becomes dirt.
    #[test]
    fn deep_ore_demotes_to_dirt() {
        let mut w = air(900, 400, 100.0, 180.0);
        // lava_line 300, rock 180: the iron line is (300+360)/3 = 220; a cell
        // at y=350 is well below it (the ±2 jitter cannot reach).
        put(&mut w, 450, 350, TILE_IRON);
        let o = opts(SeedFlags::NOT_THE_BEES);
        finish_not_the_bees(&mut w, &gv(300), &mut Streams::new(3).pass_rng(), &o);
        assert_eq!(w.tiles[w.index(450, 350)].kind, TILE_DIRT);
    }

    /// The FTW+NTB spider-wall remover wiring (`:25681-25709`): a spider-wall
    /// block in the mid band is eroded by the search loops + the remover. The
    /// host is deterministic for a seed (a == b).
    #[test]
    fn the_host_wires_the_spider_wall_remover() {
        let build = |seed: u64| {
            let mut w = air(900, 400, 100.0, 180.0);
            // A spider-wall block in the mid band (worldSurface 100 ..
            // UnderworldLayer-30 = 170): the search rolls land inside it.
            for px in 300..600 {
                for py in 110..160 {
                    let i = w.index(px, py);
                    w.tiles[i].wall = WALL_SPIDER;
                }
            }
            let o = opts(SeedFlags::NOT_THE_BEES | SeedFlags::FOR_THE_WORTHY);
            finish_not_the_bees(&mut w, &gv(300), &mut Streams::new(seed).pass_rng(), &o);
            w
        };
        let a = build(0xBEE);
        let b = build(0xBEE);
        assert_eq!(a.tiles, b.tiles, "the host is deterministic for a seed");
        let spider_left = a.tiles.iter().filter(|t| t.wall == WALL_SPIDER).count();
        assert!(spider_left < 300 * 50, "the remover cleared some spider wall ({spider_left})");
    }

    /// The FTW gate: without FOR_THE_WORTHY the search loops never run, so a
    /// spider-wall block survives the host (the main sweep does not touch
    /// wall 62).
    #[test]
    fn the_remover_search_needs_for_the_worthy() {
        let mut w = air(900, 400, 100.0, 180.0);
        for px in 300..600 {
            for py in 110..160 {
                let i = w.index(px, py);
                w.tiles[i].wall = WALL_SPIDER;
            }
        }
        let o = opts(SeedFlags::NOT_THE_BEES);
        finish_not_the_bees(&mut w, &gv(300), &mut Streams::new(0xBEE).pass_rng(), &o);
        let spider_left = w.tiles.iter().filter(|t| t.wall == WALL_SPIDER).count();
        assert_eq!(spider_left, 300 * 50, "no FTW flag, no remover search");
    }

    /// `Spread.Wall2` (`:3343-3451`): the wall-62 flood stops at air (the
    /// `WallSpreadStopsAtAir` set) and converts walled non-solid cells; a
    /// solid cell takes the wall without spreading past it.
    #[test]
    fn spread_wall2_floods_walled_cells_and_stops_at_air() {
        let mut w = air(120, 120, 40.0, 60.0);
        // A walled corridor (wall 1) surrounded by air (wall 0).
        for px in 40..80 {
            wall(&mut w, px, 60, 1);
        }
        spread_wall2(&mut w, 50, 60, WALL_SPIDER, false);
        assert_eq!(w.tiles[w.index(50, 60)].wall, WALL_SPIDER);
        assert_eq!(w.tiles[w.index(79, 60)].wall, WALL_SPIDER);
        // The air beyond the corridor stays wall 0 (the flood stops at air).
        assert_eq!(w.tiles[w.index(85, 60)].wall, 0);
        assert_eq!(w.tiles[w.index(50, 55)].wall, 0);
    }

    /// A5 C1131: the `stops_at_air` flood still pushes the 8-way diagonal and
    /// the ±2 x arms directly into the queue (the former temporary neighbour
    /// Vec had the same order).
    #[test]
    fn a5_c1131_spread_wall2_pushes_diagonal_and_arm_neighbours() {
        let mut w = air(120, 120, 40.0, 60.0);
        wall(&mut w, 50, 60, 1);
        wall(&mut w, 49, 59, 1); // diagonal
        wall(&mut w, 52, 60, 1); // ±2 x arm
        spread_wall2(&mut w, 50, 60, WALL_SPIDER, false);
        assert_eq!(w.tiles[w.index(50, 60)].wall, WALL_SPIDER);
        assert_eq!(w.tiles[w.index(49, 59)].wall, WALL_SPIDER, "diagonal spread");
        assert_eq!(w.tiles[w.index(52, 60)].wall, WALL_SPIDER, "±2 arm spread");
        assert_eq!(w.tiles[w.index(48, 58)].wall, 0, "air still stops the flood");
    }

    /// `Spread.Wall2`'s solid-cell arm (`:3445-3448`): a solid cell takes the
    /// wall but does not spread — the cell beyond it keeps its own wall.
    #[test]
    fn spread_wall2_solid_cell_takes_the_wall_without_spreading() {
        let mut w = air(120, 120, 40.0, 60.0);
        wall(&mut w, 50, 60, 1);
        // A two-thick solid pair: the wall-spread's ±2 neighbour jump
        // (`WorldGen.cs:3433-3442`) reaches the second solid cell (52)
        // from the origin (50), but neither solid cell enqueues its own
        // neighbours (`:3445-3448`), so the flood stops at the pair.
        put(&mut w, 51, 60, TILE_STONE);
        wall(&mut w, 51, 60, 1);
        put(&mut w, 52, 60, TILE_STONE);
        wall(&mut w, 52, 60, 1);
        wall(&mut w, 53, 60, 1);
        spread_wall2(&mut w, 50, 60, WALL_SPIDER, false);
        assert_eq!(w.tiles[w.index(50, 60)].wall, WALL_SPIDER);
        assert_eq!(w.tiles[w.index(51, 60)].wall, WALL_SPIDER, "the first solid cell takes the wall");
        assert_eq!(w.tiles[w.index(52, 60)].wall, WALL_SPIDER, "the ±2 jump reaches the second solid cell");
        assert_eq!(w.tiles[w.index(53, 60)].wall, 1, "the flood does not spread past the solid pair");
    }

    /// The larva `Place3x3` (`:54074-54174`): a 3×3 larva lands on a solid
    /// floor with the two rows above clear; an occupied roof refuses it.
    #[test]
    fn place_larva_needs_a_clear_roof_and_solid_floor() {
        let mut w = air(120, 120, 40.0, 60.0);
        for px in 49..52 {
            put(&mut w, px, 63, TILE_STONE); // the floor at y+1
        }
        place_larva(&mut w, 50, 62);
        assert_eq!(w.tiles[w.index(50, 62)].kind, TILE_LARVA);
        assert_eq!(w.tiles[w.index(49, 60)].kind, TILE_LARVA);
        // An occupied roof cell refuses the placement.
        let mut blocked = air(120, 120, 40.0, 60.0);
        for px in 49..52 {
            put(&mut blocked, px, 63, TILE_STONE);
        }
        put(&mut blocked, 50, 61, TILE_STONE); // roof blocker
        place_larva(&mut blocked, 50, 62);
        assert_ne!(blocked.tiles[blocked.index(50, 62)].kind, TILE_LARVA);
    }

    /// A06-0055 (`WorldGen.cs:25406`): `NotTheBees` reads
    /// `CurrentDungeonGenVars.dungeonSide`, and `CurrentDungeon` is reset to 0
    /// at the end of the Dungeon pass (`:14934`), so a dual-dungeon world
    /// still uses dungeon 0's side (`gv.dungeon_side_left`), not the flip.
    #[test]
    fn a06_0055_dual_dungeons_uses_dungeon_zero_side_in_not_the_bees() {
        let mut w = air(900, 400, 100.0, 180.0);
        put(&mut w, 100, 120, TILE_HONEY_BLOCK); // left ocean band
        put(&mut w, 800, 120, TILE_HONEY_BLOCK); // right ocean band
        let mut g = gv(300);
        g.dungeon_side_left = true; // dungeon 0's side = Left
        let o = GenOptions {
            flags: SeedFlags::from(SeedFlags::NOT_THE_BEES),
            micro_flags: MicroSeedFlags::from(MicroSeedFlags::DUAL_DUNGEONS),
            ..Default::default()
        };
        not_the_bees(&mut w, &g, &mut Streams::new(3).pass_rng(), &o);
        let left = w.index(100, 120);
        let right = w.index(800, 120);
        assert!(
            !w.tiles[left].active() && w.tiles[left].liquid == 255,
            "left band hits the dungeon-0 side arm (`i < width/2`)"
        );
        assert!(
            w.tiles[right].active() && w.tiles[right].liquid == 0,
            "right band is outside the dungeon-0 side arm"
        );
    }

    /// A06-0056 (`WorldGen.cs:60074-60079`): `PlaceTile(x, y, 231)` resets
    /// half-brick/frameX/frameY on an ACTIVE non-frame-important occupant even
    /// though `Place3x3` then refuses the occupied 3×3; a frame-important
    /// occupant keeps its shape and frames.
    #[test]
    fn a06_0056_place_larva_resets_half_brick_on_active_non_important_occupant() {
        let mut w = air(120, 120, 40.0, 60.0);
        for px in 49..52 {
            put(&mut w, px, 63, TILE_STONE);
        }
        put(&mut w, 50, 62, TILE_STONE);
        let i = w.index(50, 62);
        w.tiles[i].flags |= FLAG_HALF_BRICK;
        w.tiles[i].frame_x = 18;
        w.tiles[i].frame_y = 36;
        place_larva(&mut w, 50, 62);
        assert_eq!(w.tiles[i].kind, TILE_STONE, "occupied 3x3 refuses the larva");
        assert_eq!(w.tiles[i].flags & FLAG_HALF_BRICK, 0, "half-brick reset");
        assert_eq!(w.tiles[i].frame_x, 0);
        assert_eq!(w.tiles[i].frame_y, 0);

        let mut w = air(120, 120, 40.0, 60.0);
        for px in 49..52 {
            put(&mut w, px, 63, TILE_STONE);
        }
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[TILE_LARVA as usize] = true; // Main.tileFrameImportant[231]
        put(&mut w, 50, 62, TILE_LARVA);
        let i = w.index(50, 62);
        w.tiles[i].flags |= FLAG_HALF_BRICK;
        w.tiles[i].frame_x = 18;
        w.tiles[i].frame_y = 36;
        place_larva(&mut w, 50, 62);
        assert_ne!(w.tiles[i].flags & FLAG_HALF_BRICK, 0, "frame-important kept");
        assert_eq!(w.tiles[i].frame_x, 18);
        assert_eq!(w.tiles[i].frame_y, 36);
    }

    /// The `no_spider_caves_actually` veto (`WorldGen.cs:305-315`, read at
    /// `:25906`): a lone noSpiderCaves reads true regardless of the secret-seed
    /// count; manySpiderCaves cancels it, and an empty flag set reads false.
    #[test]
    fn the_no_spider_caves_veto_reads_the_cave_flags() {
        let micro = MicroSeedFlags::from(MicroSeedFlags::NO_SPIDER_CAVES);
        assert!(no_spider_caves_actually(micro));
        let long = MicroSeedFlags::from(
            MicroSeedFlags::NO_SPIDER_CAVES
                | MicroSeedFlags::PAINT_EVERYTHING_GRAY
                | MicroSeedFlags::PAINT_EVERYTHING_NEGATIVE
                | MicroSeedFlags::COAT_EVERYTHING_ECHO,
        );
        assert!(
            no_spider_caves_actually(long),
            "1.4.6.2 ignores the secret-seed count"
        );
        let both = MicroSeedFlags::from(
            MicroSeedFlags::NO_SPIDER_CAVES | MicroSeedFlags::MANY_SPIDER_CAVES,
        );
        assert!(
            !no_spider_caves_actually(both),
            "manySpiderCaves cancels noSpiderCaves"
        );
        assert!(!no_spider_caves_actually(MicroSeedFlags::from(0)));
    }

    /// The full-pipeline a == b determinism witness: an NTB+FTW world generates
    /// byte-identically across two runs (the host's draws are deterministic),
    /// and differs from a classic world (the conversion actually runs). A
    /// normal `#[test]` — it runs the full pipeline three times at 512x512 and
    /// is not excluded from anything.
    #[test]
    fn the_ntb_world_is_reproducible_and_distinct_from_classic() {
        let ntb = GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            flags: SeedFlags::from(SeedFlags::NOT_THE_BEES | SeedFlags::FOR_THE_WORTHY),
            ..Default::default()
        };
        let a = crate::worldgen::generate(&ntb);
        let b = crate::worldgen::generate(&ntb);
        assert_eq!(a.tiles, b.tiles, "the NTB+FTW world is deterministic");
        let classic = GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            ..Default::default()
        };
        let c = crate::worldgen::generate(&classic);
        assert_ne!(a.tiles, c.tiles, "the NTB conversion changes the world");
    }

    /// `WorldGen.cs:60179-60227` (`PlaceTile(i, j, 61)`): the below-gate
    /// draws nothing; the placed `(kind, frame_x)` is checked against a
    /// literal golden table derived from the C# chain (`WorldGen.cs:60189-60224`:
    /// thorns 69 on seed 14, bloom frames 144/162 on seeds 62/162, the
    /// `Next(15)` band frames 126/252 on seeds 7/49, plain `Next(6) * 18` on
    /// 0/3; the 226 temple brick forces both `!flag` and `flag2` false so
    /// every brick row is plain `Next(6) * 18`), and a seed sweep keeps the
    /// RNG ledger + arm coverage.
    #[test]
    fn place_tile_jungle_plant_replays_the_place_tile_61_chain() {
        let mut w = air(40, 80, 20.0, 20.0);
        let mut rng = Rng(9);
        place_tile_jungle_plant(&mut w, &mut rng, 10, 30);
        assert_eq!(rng.0, Rng(9).0, "no support -> no draws");

        // (ground, seed) -> literal (kind, frame_x) from the C# chain.
        const GOLDEN: &[(u16, u64, u16, i16)] = &[
            (TILE_JUNGLE_GRASS, 0, TILE_JUNGLE_PLANTS, 18),
            (TILE_JUNGLE_GRASS, 3, TILE_JUNGLE_PLANTS, 54),
            (TILE_JUNGLE_GRASS, 7, TILE_JUNGLE_PLANTS, 126),
            (TILE_JUNGLE_GRASS, 14, TILE_JUNGLE_THORNS, 0),
            (TILE_JUNGLE_GRASS, 49, TILE_JUNGLE_PLANTS, 252),
            (TILE_JUNGLE_GRASS, 62, TILE_JUNGLE_PLANTS, 144),
            (TILE_JUNGLE_GRASS, 162, TILE_JUNGLE_PLANTS, 162),
            (TILE_JUNGLE_GRASS, 461, TILE_JUNGLE_PLANTS, 162),
            (TILE_LIHZAHRD_BRICK, 0, TILE_JUNGLE_PLANTS, 18),
            (TILE_LIHZAHRD_BRICK, 7, TILE_JUNGLE_PLANTS, 36),
            (TILE_LIHZAHRD_BRICK, 14, TILE_JUNGLE_PLANTS, 54),
            (TILE_LIHZAHRD_BRICK, 49, TILE_JUNGLE_PLANTS, 18),
            (TILE_LIHZAHRD_BRICK, 62, TILE_JUNGLE_PLANTS, 18),
            (TILE_LIHZAHRD_BRICK, 162, TILE_JUNGLE_PLANTS, 36),
            (TILE_LIHZAHRD_BRICK, 461, TILE_JUNGLE_PLANTS, 36),
        ];
        for &(ground, seed, want_kind, want_frame) in GOLDEN {
            let mut w = air(40, 80, 20.0, 20.0);
            put(&mut w, 10, 31, ground);
            let mut rng = Rng(seed);
            place_tile_jungle_plant(&mut w, &mut rng, 10, 30);
            let t = w.tile(10, 30).unwrap();
            assert!(
                t.active() && t.kind == want_kind && t.frame_x == want_frame,
                "ground {ground} seed {seed}: got ({},{},{}) want ({want_kind},{want_frame})",
                t.active(),
                t.kind,
                t.frame_x
            );
        }

        for ground in [TILE_JUNGLE_GRASS, TILE_LIHZAHRD_BRICK] {
            let flag = ground == TILE_LIHZAHRD_BRICK;
            let mut seen_thorns = false;
            let mut seen_bloom = false;
            for seed in 0..800u64 {
                let mut w = air(40, 80, 20.0, 20.0);
                put(&mut w, 10, 31, ground);
                let mut rng = Rng(seed);
                place_tile_jungle_plant(&mut w, &mut rng, 10, 30);
                // Replay the C# draw count only, for the RNG ledger; the
                // placed tile is checked against GOLDEN above.
                let mut replay = Rng(seed);
                let r16 = replay.range(0, 16);
                if !(r16 == 0 && 30 > 20 && !flag) {
                    let r60 = replay.range(0, 60);
                    if !(r60 == 0 && !flag) {
                        let r230 = replay.range(0, 230);
                        if !(r230 == 0 && !flag) {
                            let r15 = replay.range(0, 15);
                            if r15 == 0 && !flag {
                                if replay.range(0, 3) != 0 {
                                    replay.range(0, 2);
                                } else {
                                    replay.range(0, 13);
                                }
                            } else {
                                replay.range(0, 6);
                            }
                        }
                    }
                }
                assert_eq!(rng.0, replay.0, "ground {ground} seed {seed}: ledger");
                let t = w.tile(10, 30).unwrap();
                assert!(t.active(), "ground {ground} seed {seed}: placed");
                if t.kind == TILE_JUNGLE_THORNS {
                    seen_thorns = true;
                }
                if t.frame_x == 144 || t.frame_x == 162 {
                    seen_bloom = true;
                }
            }
            if !flag {
                assert!(seen_thorns, "the thorns arm never fired");
                assert!(seen_bloom, "the bloom arms never fired");
            } else {
                assert!(!seen_thorns && !seen_bloom, "the brick flag blocks both arms");
            }
        }
    }

    /// Cluster c3320: `Tile.honey(true)` (`Tile.cs:367-377`) does
    /// `bTileHeader = (bTileHeader & 0x9F) | 0x40`, clearing the whole 0x60
    /// liquid-kind mask (lava and shimmer too) before setting honey. The port
    /// gives each kind its own bit (`tile.rs:15-17`) and `liquid_kind` tests
    /// SHIMMER first, so a honey-armed shimmer cell must lose its shimmer bit.
    #[test]
    fn set_honey_clears_shimmer_and_lava() {
        let mut w = air(60, 40, 20.0, 30.0);
        let shimmer = w.index(10, 12);
        w.tiles[shimmer].liquid = 200;
        w.tiles[shimmer].flags |= crate::tile::FLAG_LIQUID_SHIMMER;
        set_honey(&mut w, 10, 12);
        assert_eq!(w.tiles[shimmer].liquid_kind(), LiquidKind::Honey, "shimmer -> honey");
        assert_eq!(w.tiles[shimmer].liquid, 200, "honey(true) keeps the amount");

        let mixed = w.index(11, 12);
        w.tiles[mixed].liquid = 180;
        w.tiles[mixed].flags |=
            crate::tile::FLAG_LIQUID_SHIMMER | FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY;
        set_honey(&mut w, 11, 12);
        assert_eq!(
            w.tiles[mixed].liquid_kind(),
            LiquidKind::Honey,
            "shimmer+lava -> honey"
        );
        assert_eq!(w.tiles[mixed].liquid, 180, "honey(true) keeps the amount");
    }

    /// Cluster c3321: `Tile.liquidType(0)` (`Tile.cs:216-222`) does
    /// `bTileHeader &= 159` (clears the 0x60 liquid-kind mask), so the
    /// ocean-side honey-block drain (`WorldGen.cs:25411`) and the above-cloud
    /// honey-block drain (`:25727`) turn any liquid kind into water. The
    /// faithful port clear is `Tile::clear_liquid_kind` (LAVA|HONEY|SHIMMER),
    /// not the honey-bit-only clear.
    #[test]
    fn liquid_type_zero_drain_clears_every_kind_in_both_arms() {
        let mut w = air(120, 120, 40.0, 60.0);
        let i = w.index(50, 70);
        put(&mut w, 50, 70, TILE_HONEY_BLOCK);
        w.tiles[i].liquid = 90;
        w.tiles[i].flags |=
            crate::tile::FLAG_LIQUID_SHIMMER | FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY;
        ocean_side_arm(&mut w, 50, 70);
        assert!(!w.tiles[i].active(), "the ocean-side honey block deactivates");
        assert_eq!(w.tiles[i].liquid, 255);
        assert_eq!(
            w.tiles[i].liquid_kind(),
            LiquidKind::Water,
            "ocean-side drain: liquidType(0) clears all kinds"
        );

        let mut w = air(120, 120, 40.0, 60.0);
        let i = w.index(60, 40);
        put(&mut w, 60, 40, TILE_HONEY_BLOCK);
        w.tiles[i].liquid = 77;
        w.tiles[i].flags |=
            crate::tile::FLAG_LIQUID_SHIMMER | FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY;
        let mut rng = Rng(11);
        let g = gv(90);
        let flags = SeedFlags::from(SeedFlags::NOT_THE_BEES);
        finish_cell(&mut w, &mut rng, 60, 40, 80, 90, flags, &g, false, None);
        assert!(!w.tiles[i].active(), "the above-cloud honey block deactivates");
        assert_eq!(w.tiles[i].liquid, 255);
        assert_eq!(
            w.tiles[i].liquid_kind(),
            LiquidKind::Water,
            "above-cloud drain: liquidType(0) clears all kinds"
        );
    }

    /// Cluster c3319: `SkipOnDualDungeons` (`WorldGen.cs:25363-25379`) asks
    /// `IsConsideredDungeonTile/CrackedDungeonTile` and
    /// `IsConsideredDungeonWall/WallEdge/WallGlass` with `allDungeons: true`,
    /// i.e. the per-dungeon membership sets built at
    /// `DungeonCrawler.cs:133-183` from both style quads + their SubStyles.
    /// The skip must cover the window/edge/glass walls and the
    /// grass/cracked/extra/SubStyle dungeon tiles, not just the brick rows.
    #[test]
    fn skip_on_dual_dungeons_reads_the_all_dungeons_sets() {
        let mut rng = Rng(7);
        let setup = super::super::dungeon_genvars::setup_dual_dungeons(
            &mut rng,
            SeedFlags::default(),
            MicroSeedFlags::from(MicroSeedFlags::DUAL_DUNGEONS),
            false,
            900,
            400,
            100.0,
            120.0,
            700,
            200,
        );
        let mut g = gv(300);
        g.dual_dungeons = Some(setup);
        let sets = dual_dungeon_tile_sets(&g);
        assert!(sets.is_some(), "the dual setup yields the all-dungeons sets");
        let sets = sets.as_ref();
        // Dungeon 0 (right) outer x 495..855; dungeon 1 (left) outer x
        // 45..404; both y 110..190 (surface 100 / underworld 200).
        let d0 = (600, 140);
        let d1 = (200, 140);
        let gap = (480, 140);
        let skip = |w: &World, x: i32, y: i32| skip_on_dual_dungeons(w, &g, x, y, true, sets);

        // Dungeon 0 tiles: quad0 bricks + Cavern/Jungle SubStyles. `60` is
        // the Jungle `BrickGrassTileType`; `667`/`156`/`191` the Cavern
        // SubStyles Shimmer/Spider/LivingWood; `225`/`383` the Jungle
        // SubStyles Beehive/LivingMahogany.
        for tile in [38u16, 60, 667, 156, 191, 225, 383] {
            let mut w = air(900, 400, 100.0, 120.0);
            put(&mut w, d0.0, d0.1, tile);
            assert!(skip(&w, d0.0, d0.1), "d0 tile {tile}");
        }
        // Dungeon 1 tiles: Snow/Desert/Hallow/Temple + extra tiles and the
        // Hallow SubStyle Crystal (`385`). `147`/`397` are the Snow/Desert
        // `ExtraTileTypes`, `53` the Desert cracked brick, `385` Crystal.
        for tile in [161u16, 147, 397, 53, 385, 117, 226] {
            let mut w = air(900, 400, 100.0, 120.0);
            put(&mut w, d1.0, d1.1, tile);
            assert!(skip(&w, d1.0, d1.1), "d1 tile {tile}");
        }
        // Dungeon 0 walls: brick, Cavern window edge `5`, base glass `21`,
        // Corruption extra wall `188`, Shimmer/Spider/LivingWood/LivingMahogany
        // walls `322`/`244`, window edges `196`, edge `36`.
        for wall_id in [349u16, 5, 21, 188, 322, 244, 196, 36] {
            let mut w = air(900, 400, 100.0, 120.0);
            wall(&mut w, d0.0, d0.1, wall_id);
            assert!(skip(&w, d0.0, d0.1), "d0 wall {wall_id}");
        }
        // Dungeon 1 walls: Snow extra wall `40`, Snow edge `31`, Snow closed
        // glass `149`, Desert extra wall `216`, Desert edge `34`, Crystal
        // brick wall `186` (Hallow SubStyle), Temple closed glass `42`.
        for wall_id in [71u16, 40, 31, 149, 216, 34, 186, 42] {
            let mut w = air(900, 400, 100.0, 120.0);
            wall(&mut w, d1.0, d1.1, wall_id);
            assert!(skip(&w, d1.0, d1.1), "d1 wall {wall_id}");
        }

        // Inactive dungeon tiles and plain cells are not skipped; nor is a
        // dungeon brick outside both outer rects; the dual flag and the
        // prebuilt sets are both required.
        let mut w = air(900, 400, 100.0, 120.0);
        set_kind(&mut w, d0.0, d0.1, 667);
        assert!(!skip(&w, d0.0, d0.1), "inactive tile is not skipped");
        let mut w = air(900, 400, 100.0, 120.0);
        put(&mut w, d0.0, d0.1, TILE_DIRT);
        wall(&mut w, d0.0, d0.1, 1);
        assert!(!skip(&w, d0.0, d0.1), "plain dirt/stone wall is not skipped");
        let mut w = air(900, 400, 100.0, 120.0);
        put(&mut w, gap.0, gap.1, 38);
        assert!(!skip(&w, gap.0, gap.1), "outside the potential outer rects");
        let mut w = air(900, 400, 100.0, 120.0);
        put(&mut w, d0.0, d0.1, 667);
        assert!(!skip_on_dual_dungeons(&w, &g, d0.0, d0.1, false, sets), "classic world");
        assert!(!skip_on_dual_dungeons(&w, &g, d0.0, d0.1, true, None), "missing sets");
    }

    /// Clusters c31038/c31040: `Tile.honey(false)` / `lava(false)` act on the
    /// packed 0x60 kind mask: `honey(false)` Shimmer → Lava, Honey → Water;
    /// `lava(false)` Shimmer → Honey, Lava → Water; the honey+lava pair → Water.
    #[test]
    fn liquid_bit_clears_model_the_packed_kind_mask() {
        let mut w = air(40, 40, 20.0, 30.0);
        for (x, kind) in [
            (5, LiquidKind::Shimmer),
            (6, LiquidKind::Honey),
            (7, LiquidKind::Lava),
        ] {
            let i = w.index(x, 10);
            w.tiles[i].liquid = 50;
            w.tiles[i].set_liquid_kind(kind);
            clear_honey(&mut w, x, 10);
            assert_eq!(w.tiles[i].liquid, 50, "the amount is kept");
        }
        assert_eq!(w.tiles[w.index(5, 10)].liquid_kind(), LiquidKind::Lava);
        assert_eq!(w.tiles[w.index(6, 10)].liquid_kind(), LiquidKind::Water);
        assert_eq!(w.tiles[w.index(7, 10)].liquid_kind(), LiquidKind::Lava);

        let mut w = air(40, 40, 20.0, 30.0);
        let i = w.index(5, 10);
        w.tiles[i].liquid = 50;
        w.tiles[i].set_liquid_kind(LiquidKind::Shimmer);
        clear_honey(&mut w, 5, 10);
        clear_lava(&mut w, 5, 10);
        assert_eq!(w.tiles[i].liquid_kind(), LiquidKind::Water, "pair = water");

        let mut w = air(40, 40, 20.0, 30.0);
        let j = w.index(6, 10);
        w.tiles[j].liquid = 50;
        w.tiles[j].set_liquid_kind(LiquidKind::Shimmer);
        clear_lava(&mut w, 6, 10);
        assert_eq!(w.tiles[j].liquid_kind(), LiquidKind::Honey, "shimmer -> honey");
    }

    /// Clusters c31051/c31052/c31053/c31054: `PlaceTile`'s pre-dispatch
    /// `Clear(Tile | TilePaint | Slope)` (`WorldGen.cs:60070-60073`) also
    /// clears the Glow/Echo coatings (`Tile.ClearBlockPaintAndCoating`,
    /// `Tile.cs:904-909`) on an inactive target.
    #[test]
    fn place_tile_jungle_plant_free_cell_clears_glow_and_echo_coatings() {
        let mut w = air(40, 80, 20.0, 20.0);
        put(&mut w, 10, 31, TILE_JUNGLE_GRASS);
        {
            let t = w.tile_mut(10, 30).unwrap();
            t.kind = TILE_DIRT;
            t.frame_x = 18;
            t.frame_y = 18;
            t.set_paint(7);
            t.set_slope(2);
            t.flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        }
        w.set_invisible_block(10, 30, true);
        place_tile_jungle_plant(&mut w, &mut Rng(9), 10, 30);
        let t = w.tile(10, 30).unwrap();
        assert_eq!(t.paint(), 0, "paint cleared");
        assert_eq!(t.slope(), 0, "slope cleared");
        assert!(!t.half_brick(), "half-brick cleared");
        assert!(!t.fullbright_block(), "Glow coating cleared");
        assert!(!w.invisible_block(10, 30), "Echo coating cleared");
    }

    /// Clusters c31056/c31057: `OverGrownDungeon` draws the Left anchor
    /// `Next(50, width/2)` every column, and the Right anchor
    /// `Next(width/2, width-50)` only when the dungeon is on the Right
    /// (`WorldGen.cs:24241-24245`).
    #[test]
    fn over_grown_dungeon_guards_the_right_anchor_draw_by_side() {
        let (w0, h0) = (200i32, 200i32);
        // Empty walls: only the anchor and row draws run.
        for left in [true, false] {
            let mut w = air(w0, h0, 20.0, 30.0);
            let mut rng = Rng(5);
            over_grown_dungeon(&mut w, &mut rng, false, left);
            let mut replay = Rng(5);
            for _ in 0..w0 {
                let _ = replay.range(50, w0 / 2);
                if !left {
                    let _ = replay.range(w0 / 2, w0 - 50);
                }
                let _ = replay.range(50, h0 - 50);
            }
            assert_eq!(rng.0, replay.0, "left={left}: anchor draw ledger");
        }

        // A Left dungeon anchors in the Left half: every column hits the wall
        // and draws `num3 = Next(5, 16)`.
        let mut w = air(w0, h0, 20.0, 30.0);
        for x in 0..w0 / 2 {
            for y in 0..h0 {
                wall(&mut w, x, y, WALL_DUNGEON[0]);
            }
        }
        let mut rng = Rng(5);
        over_grown_dungeon(&mut w, &mut rng, false, true);
        let mut replay = Rng(5);
        for _ in 0..w0 {
            let _ = replay.range(50, w0 / 2);
            let _ = replay.range(50, h0 - 50);
            let _ = replay.range(5, 16);
        }
        assert_eq!(rng.0, replay.0, "a Left dungeon scans the Left anchor");
    }

    /// Clusters c31029-c31032: `WorldGen.SolidTile2` (`:71253-71270`): a
    /// platform (19) with topSlope (slope 1/2) and !halfBrick is solid floor;
    /// a half-brick platform is still rejected by the trailing `!halfBrick`.
    #[test]
    fn place_larva_accepts_a_top_sloped_platform_floor() {
        let mut w = air(120, 120, 40.0, 60.0);
        for px in 49..52 {
            put(&mut w, px, 63, 19);
            w.tile_mut(px, 63).unwrap().set_slope(1);
        }
        place_larva(&mut w, 50, 62);
        assert_eq!(w.tiles[w.index(50, 62)].kind, TILE_LARVA);

        let mut w = air(120, 120, 40.0, 60.0);
        for px in 49..52 {
            put(&mut w, px, 63, 19);
            let t = w.tile_mut(px, 63).unwrap();
            t.set_slope(1);
            t.flags |= FLAG_HALF_BRICK;
        }
        place_larva(&mut w, 50, 62);
        assert_ne!(w.tiles[w.index(50, 62)].kind, TILE_LARVA);
    }

    /// Cluster c31034: `PlaceTile`'s `Clear(Tile | TilePaint | Slope)`
    /// (`WorldGen.cs:60070-60073`) runs before the type-61 below-gate
    /// (`:60181-60183`), so a refused placement still clears the target.
    #[test]
    fn place_tile_jungle_plant_clears_target_even_when_support_refused() {
        let mut w = air(40, 80, 20.0, 20.0);
        {
            let t = w.tile_mut(10, 30).unwrap();
            t.kind = TILE_DIRT;
            t.frame_x = 18;
            t.frame_y = 18;
            t.set_paint(7);
            t.set_slope(2);
            t.flags |= FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        }
        w.set_invisible_block(10, 30, true);
        place_tile_jungle_plant(&mut w, &mut Rng(9), 10, 30);
        let t = w.tile(10, 30).unwrap();
        assert_eq!(t.kind, 0, "kind cleared on refusal");
        assert_eq!(t.paint(), 0, "paint cleared");
        assert_eq!(t.slope(), 0, "slope cleared");
        assert!(!t.half_brick(), "half-brick cleared");
        assert!(!t.fullbright_block(), "Glow coating cleared");
        assert!(!w.invisible_block(10, 30), "Echo coating cleared");
    }
}
