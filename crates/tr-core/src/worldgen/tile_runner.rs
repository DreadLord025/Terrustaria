//! The `WorldGen.TileRunner` blob walker (`WorldGen.cs:77820-78271`).
//!
//! The random-walk routine vanilla uses for every ore vein, chasm, mud patch
//! and hellstone column: a point walks with a clamped velocity while carving a
//! shrinking Manhattan disc, re-rolling the disc wobble per candidate tile.
//!
//! M5-SEED-1 ports the walker's own secret-seed arms, all of them behind
//! [`crate::seeds::SeedFlags`] so a classic world replays the pre-M5-SEED-1
//! ledger exactly (`world_hash`'s two pinned constants are the contract):
//!
//! * the `!GenVars.mudWall` strength/steps modifiers (`:77900-77916`) — the
//!   drunk pair `±80%` on both, the remix `±50%` on strength, and the For The
//!   Worthy `±120%` on strength plus `Next(3)` extra steps for every
//!   `type != 57`;
//! * the `num3` liquid-type lottery (`:77933-77948`) and its two resets
//!   (`:77956-77959`, `:77988-77991`);
//! * the drunk 1-in-30 position teleport (`:77951-77955`) and the drunk ash
//!   candidate skip (`:77994`);
//! * the drunk `(!drunk || Next(3) != 0)` ladder gate (`:78131`);
//! * the drunk extra X-velocity nudge (`:78216-78219`).
//!
//! Ported earlier for the M5-BIOME passes (the wall arm `:78003-78016`, the
//! `type < 0` liquid path `:78017-78041` including the remix `oceanDepths`
//! lava split `:78027-78033`, the 367/368 shell walls `:78042-78049`, the
//! `type == 59` branches `:78091/:78123-78127/:78251-78270`, the `flag4`
//! protection chain `:78050-78104`).
//!
//! One arm is a seam rather than live code:
//!
//! * the `case 53` underground-desert containment (`:78061-78065`) reads
//!   [`TileRunnerOpts::underground_desert`]
//!   (`GenVars.UndergroundDesertLocation`), threaded from
//!   `GenVars.underground_desert` (`desert.rs:1018`, `DesertBiome.cs:50`) into
//!   every mud-59 caller: `pass_jungle` (`biomes.rs`), `pass_dirt_to_mud` and
//!   `pass_mushroom`'s patch runner. Drain `a01-s59-2`.
//! * the `CanBeClearedDuringGeneration` dual-dungeon veto (`:81677-81684`,
//!   c3420): the guard reads the world's `DUAL_DUNGEONS` micro seed, rebuilds
//!   the two potential-dungeon outer bounds (`dungeon_genvars::
//!   create_potential_dungeon_bounds`, the same inputs the Dunes pass feeds
//!   `SetupDungeonGenVarVariables`) and the two `allDungeons` tile sets
//!   (`dungeon_room_content::DungeonTileSets`), and refuses a considered
//!   dungeon tile inside either rect before the static
//!   `SET_CAN_BE_CLEARED_DURING_GENERATION` set is read. The shared
//!   `DualDungeonVeto`/`can_be_cleared_during_generation` (F161/c3335) is
//!   reused by `passes2`'s Mountain Caves walkers.

use super::dungeon_bounds::DungeonBounds;
use super::dungeon_genvars::create_potential_dungeon_bounds;
use super::dungeon_room_content::{
    is_considered_cracked_dungeon_tile, is_considered_dungeon_tile, is_considered_dungeon_wall,
    is_considered_dungeon_wall_edge, is_considered_dungeon_wall_glass, DungeonTileSets, CAVERN,
    CORRUPTION, CRIMSON, DESERT, HALLOW, JUNGLE, SNOW, TEMPLE,
};
use super::noise::Rng;
use super::{TILE_ASH, TILE_SAND, WALL_DIRT, WALL_SANDSTONE, WALL_STONE};
use crate::seeds::{MicroSeedFlags, SeedFlags};
use crate::tile::{LiquidKind, Tile, FLAG_ACTIVE, FLAG_HALF_BRICK, FLAG_LIQUID_LAVA};
use crate::tiledata::{SET_CAN_BE_CLEARED_DURING_GENERATION, SET_ORE, TILE_SOLID, TILE_STONE};
use crate::tileobject::tile_cut;
use crate::world::World;

/// The defaulted `TileRunner` parameters (`WorldGen.cs:77820`): ore calls use
/// every default; the hellstone columns pass `add_tile`/`speed`/`no_y_change`;
/// the M5-BIOME mud runners pass `mud_wall` and the `GenVars` depth anchors.
/// The depth-anchor defaults (0.0) are inert only for callers that never read
/// them (ore runners, every kind other than 59 / negative). Every negative-kind
/// and kind-59 caller threads the real `GenVars` anchors (the JunglePass
/// finishing touches, the mushroom patch and the cave diggers).
#[derive(Clone, Copy, Debug)]
pub(crate) struct TileRunnerOpts {
    pub add_tile: bool,
    pub speed_x: f64,
    pub speed_y: f64,
    pub no_y_change: bool,
    pub over_ride: bool,
    pub ignore_tile_type: i32,
    /// `GenVars.mudWall` (`WorldGen.cs:77900`, `:78003`): arms the mud/jungle
    /// wall lining inside the runner disc.
    pub mud_wall: bool,
    /// `Main.rockLayer` — read by the kind-59 downward force (`:78261`).
    pub rock_layer: f64,
    /// `GenVars.waterLine` — read by the kind-59 liquid clear (`:78123`) and
    /// the type -2 water fill (`:78023`).
    pub water_line: f64,
    /// `GenVars.lavaLine` — read by the wall-arm depth split (`:78005`) and
    /// the type -2 lava fill (`:78023`, `:78031`).
    pub lava_line: f64,
    /// `GenVars.UndergroundDesertLocation` (`WorldGen.cs:78062`): the kind-59
    /// containment of the sand case — an active sand cell inside this rect is
    /// `protected`, so a mud runner never carves the underground desert out.
    /// `None` = C#'s `Rectangle.Empty` (no containment). Threaded from
    /// `GenVars.underground_desert` by every mud-59 caller (`biomes.rs`).
    pub underground_desert: Option<super::desert::Rect>,
    /// M5-SEED-1: the classic secret-seed flags the runner's own arms read
    /// (`WorldGen.cs:77902-77915` — the drunk/remix/for-the-worthy strength
    /// and steps modifiers; `:77933-77948` — the `num3` liquid-type lottery;
    /// `:77951-77994` — the drunk teleport, resets and ash skip; `:78131`
    /// — the drunk ladder gate; `:78216-78219` — the drunk X nudge).
    /// `Default` = a classic world, so every existing call site is
    /// byte-identical until it sets the flags.
    pub flags: crate::seeds::SeedFlags,
}

impl TileRunnerOpts {
    /// The caller-side constructor that carries the world's seed flags:
    /// vanilla's drunk/for-the-worthy/remix modifiers fire on **every**
    /// `TileRunner` call (`WorldGen.cs:77902-77915`), not only the ore
    /// passes, so each caller seeds its opts from the generated world
    /// (`World.seeds`, the publication of `GenOptions::flags`).
    pub(crate) fn for_world(world: &World) -> Self {
        Self {
            flags: world.seeds,
            ..Self::default()
        }
    }
}

impl Default for TileRunnerOpts {
    fn default() -> Self {
        Self {
            add_tile: false,
            speed_x: 0.0,
            speed_y: 0.0,
            no_y_change: false,
            over_ride: true,
            ignore_tile_type: -1,
            mud_wall: false,
            rock_layer: 0.0,
            water_line: 0.0,
            lava_line: 0.0,
            underground_desert: None,
            flags: crate::seeds::SeedFlags::default(),
        }
    }
}

/// `TileID.Sets.NonSolidSaveSlopes` (`TileID.cs:179`) — the eight non-solid
/// kinds that keep their slopes through a runner write.
const NON_SOLID_SAVE_SLOPES: [i32; 8] = [131, 351, 336, 340, 342, 341, 343, 344];

/// `TileID.Sets.SaveSlopes` (`TileID.cs:429-432`): filled in `PostSetupContent`
/// — every solid tile plus the eight non-solid kinds above. The runner's
/// slope-clear flag reads it (`WorldGen.cs:77930`: `type >= 0 &&
/// !TileID.Sets.SaveSlopes[type]`), so solid runner kinds keep their slopes.
/// Shared with the Tile Cleanup pass's whole-world slope clear (W4-d106 R3,
/// `cleanup.rs` — the generated `SET_SAVE_SLOPES` bitset is empty because the
/// C# fills the set at runtime).
/// Shared with the Quick Cleanup pass (W4-d104 pass 29, `:17953`).
pub(crate) fn save_slopes(kind: i32) -> bool {
    (kind >= 0 && TILE_SOLID.has(kind as u16)) || NON_SOLID_SAVE_SLOPES.contains(&kind)
}

/// `WallID.MudUnsafe` = 15 (`WorldGen.cs:78009`) — the mud-body lining placed
/// in the deep half of the wall band.
const WALL_MUD_UNSAFE: u16 = 15;
/// `WallID.JungleUnsafe` = 64 (`WorldGen.cs:78014`) — the shallow half. The
/// same id as `biomes.rs::WALL_JUNGLE`; kept local so this leaf mechanic does
/// not depend on the pass modules.
const WALL_JUNGLE_UNSAFE: u16 = 64;

/// `WorldGen.beachDistance` (`WorldGen.cs:4058`) = 380 — the
/// margin the `num3` beach reset (`:77988-77991`) excludes.
const BEACH_DISTANCE: i32 = 380;

/// The speed-up ladder thresholds (`WorldGen.cs:78131-78214`): the C# nests one
/// `if (num > t)` level per threshold, each level advancing the walker an extra
/// step and re-rolling both velocity components. The flat table walks the same
/// thresholds in the same order, so the draw sequence is identical.
const LADDER_THRESHOLDS: [f64; 12] = [
    50.0, 100.0, 150.0, 200.0, 250.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 900.0,
];

/// The ebonstone-family protection (`WorldGen.cs:78075-78084`): the runner
/// never replaces these existing tiles.
fn protected_stone_family(existing: u16) -> bool {
    matches!(existing, 45 | 147 | 189 | 190 | 196 | 460 | 717 | 718 | 719)
}

/// `WorldGen.PlaceWall` (`WorldGen.cs:75957-75976`): the boundary guard, then
/// a write only onto an empty wall, then `SquareWallFrame(i, j)` (`:75970`) —
/// `Framing.WallFrame` has no generatingWorld guard and its centre reset roll
/// rides the pass stream (A06-0016); the tile half stays deferred.
fn place_wall(world: &mut World, k: i32, l: i32, wall: u16, rng: &mut Rng) {
    if k <= 1 || l <= 1 || k >= world.width - 2 || l >= world.height - 2 {
        return;
    }
    let write = world.tile(k, l).is_some_and(|t| t.wall == 0);
    if write {
        if let Some(tile) = world.tile_mut(k, l) {
            tile.wall = wall;
        }
        let _ = crate::framing::reframe_walls_area_with_rng(world, k, l, 1, true, &mut rng.0);
    }
}

/// `Main.tile[x, y].wall` with out-of-bounds reading as 0. The clamped walker
/// rect (`:77966-77985`) keeps every neighbour read of the wall arm
/// (`:78003-78015`) inside the array; the `Option` is belt-and-braces.
fn wall_at(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map_or(0, |t| t.wall)
}

/// Whether `(x, y)` lies inside the genuine `Dirt Wall Backgrounds` dirt-wall
/// band of its column (`WorldGen.cs:11906-11915`): the pass paints wall 2
/// only on rows `y < worldSurface + 10` with `y <= worldSurface + num[x]`, so
/// outside that band a `WALL_DIRT` is the port's `fill_terrain` baseline
/// stand-in for vanilla's still-empty wall 0, never a wall the C# sees as 2.
fn in_dirt_wall_band(world: &World, world_surface: f64, x: i32, y: i32) -> bool {
    let Some(&depth) = world.dirt_wall_band.get(x.max(0) as usize) else {
        return false;
    };
    y >= 0
        && depth >= 0
        && (y as f64) < world_surface + 10.0
        && (y as f64) <= world_surface + depth as f64
}

/// The mud-wall arm's write (`WorldGen.cs:78009`/`:78014` → `PlaceWall`,
/// `:75967-75975`, empty-wall-only). Vanilla reaches the arm with wall 0
/// below its `Dirt Wall Backgrounds` band — `:11894-11932` is the only
/// pre-jungle wall writer there — while the port's `fill_terrain` pre-walls
/// every solid row (dirt 2 / stone 1 / sandstone 187, plus the hardened-sand
/// 216 baseline). Those baseline walls stand in for vanilla's wall-0 region,
/// so they stay writable; every other wall (the arm's own 15/64 included)
/// keeps its id, exactly as `PlaceWall` leaves it. Inside the genuine band a
/// `WALL_DIRT` is the pass's real dirt wall 2 (`in_dirt_wall_band`), which
/// `PlaceWall`'s `wall == 0` check leaves untouched. A write runs
/// `SquareWallFrame(k, l)` (`:75970`, A06-0016) on the pass stream.
fn place_mud_arm_wall(
    world: &mut World,
    k: i32,
    l: i32,
    wall: u16,
    world_surface: f64,
    rng: &mut Rng,
) {
    if k <= 1 || l <= 1 || k >= world.width - 2 || l >= world.height - 2 {
        return;
    }
    // The empty-wall rule mapped onto the port's baseline: wall 0 plus the
    // pre-laid stone/dirt/sandstone/hardened-sand ids, except a band dirt 2.
    let band_dirt = in_dirt_wall_band(world, world_surface, k, l);
    let writable = world.tile(k, l).is_some_and(|tile| {
        tile.wall == 0
            || matches!(tile.wall, WALL_STONE | WALL_SANDSTONE | 216)
            || (tile.wall == WALL_DIRT && !band_dirt)
    });
    if writable {
        if let Some(tile) = world.tile_mut(k, l) {
            tile.wall = wall;
        }
        let _ = crate::framing::reframe_walls_area_with_rng(world, k, l, 1, true, &mut rng.0);
    }
}

/// `WorldGen.CanBeClearedDuringGeneration`'s `dualDungeons` state
/// (`WorldGen.cs:81677-81684`): the outer potential-bounds rects of both
/// dungeons (`DungeonUtils.InAnyPotentialDungeonBounds`) and the
/// `allDungeons: true` tile/wall sets (`GenVars.dungeonGenVars`).
///
/// The rects are rebuilt from the world flags + layer anchors, the exact
/// inputs `setup_dual_dungeons` feeds `CreatePotentialDungeonBounds` (one
/// left, one right). The two `DungeonTileSets` are the fixed
/// `DungeonGenerationStyles` quads (`DungeonCrawler.cs:111-128`: dungeon 0
/// = [Cavern, evil, Jungle, current], dungeon 1 = [Snow, Desert, Hallow,
/// Temple]); the rolled `current` style contributes only base-set ids
/// (`TileID` 41/43/44, `WallID` 7/8/9 and the cracked bricks 481-483), so
/// omitting that row is membership-identical (`DungeonTileSets::build`
/// already carries the base `MAIN_TILE_DUNGEON`/`DUNGEON_WALLS` rows).
/// Shared with `passes2`'s mountain-cave walkers.
pub(crate) struct DualDungeonVeto {
    sets: [DungeonTileSets; 2],
    outer: [DungeonBounds; 2],
}

impl DualDungeonVeto {
    pub(crate) fn for_world(world: &World) -> Option<Self> {
        if !world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS) {
            return None;
        }
        let entrance_underground = world.seeds.contains(SeedFlags::DRUNK)
            || world.micro_seeds.contains(MicroSeedFlags::NO_SURFACE);
        let bounds = |left: bool| {
            let (_inner, outer) = create_potential_dungeon_bounds(
                world.width,
                world.height,
                world.world_surface,
                world.surface_high,
                world.height - 200,
                left,
                entrance_underground,
            );
            outer
        };
        let evil = if world.crimson { CRIMSON } else { CORRUPTION };
        let sets = [
            DungeonTileSets::build(&[CAVERN, evil, JUNGLE], true),
            DungeonTileSets::build(&[SNOW, DESERT, HALLOW, TEMPLE], true),
        ];
        Some(DualDungeonVeto {
            sets,
            outer: [bounds(true), bounds(false)],
        })
    }

    /// `DungeonUtils.InAnyPotentialDungeonBounds(x, y)` (`DungeonUtils.cs:2141-2154`).
    pub(crate) fn in_any_potential_dungeon_bounds(&self, x: i32, y: i32) -> bool {
        self.outer.iter().any(|b| b.contains(x, y))
    }

    /// `DungeonUtils.IsConsideredDungeonTile(type, allDungeons: true)`
    /// (`DungeonUtils.cs:1851-1872`).
    pub(crate) fn is_considered_dungeon_tile(&self, kind: u16) -> bool {
        is_considered_dungeon_tile(&self.sets, 0, kind, true)
    }

    /// `DungeonUtils.IsConsideredDungeonWall(wall, allDungeons: true)`
    /// (`DungeonUtils.cs:1936-1957`).
    pub(crate) fn is_considered_dungeon_wall(&self, wall: u16) -> bool {
        is_considered_dungeon_wall(&self.sets, 0, wall, true)
    }

    /// `DungeonUtils.IsConsideredCrackedDungeonTile(type, allDungeons: true)`
    /// (`DungeonUtils.cs:1874-1891`).
    pub(crate) fn is_considered_cracked_dungeon_tile(&self, kind: u16) -> bool {
        is_considered_cracked_dungeon_tile(&self.sets, 0, kind, true)
    }

    /// `DungeonUtils.IsConsideredDungeonWallEdge(wall, allDungeons: true)`
    /// (`DungeonUtils.cs:1959-1980`).
    pub(crate) fn is_considered_dungeon_wall_edge(&self, wall: u16) -> bool {
        is_considered_dungeon_wall_edge(&self.sets, 0, wall, true)
    }

    /// `DungeonUtils.IsConsideredDungeonWallGlass(wall, allDungeons: true)`
    /// (`DungeonUtils.cs:1982-1999`).
    pub(crate) fn is_considered_dungeon_wall_glass(&self, wall: u16) -> bool {
        is_considered_dungeon_wall_glass(&self.sets, 0, wall, true)
    }

    /// `WorldGen.SkipOnDualDungeons(x, y)` (`WorldGen.cs:25363-25379`):
    /// true when `(x, y)` lies inside any potential dungeon outer bounds and
    /// is an active considered dungeon/cracked tile or carries a considered
    /// dungeon wall/edge/glass wall (`allDungeons: true`). Draws nothing.
    pub(crate) fn skip_on_dual_dungeons(&self, world: &World, x: i32, y: i32) -> bool {
        if !self.in_any_potential_dungeon_bounds(x, y) {
            return false;
        }
        let Some(tile) = world.tile(x, y) else {
            return false;
        };
        if tile.active()
            && (self.is_considered_dungeon_tile(tile.kind)
                || self.is_considered_cracked_dungeon_tile(tile.kind))
        {
            return true;
        }
        self.is_considered_dungeon_wall(tile.wall)
            || self.is_considered_dungeon_wall_edge(tile.wall)
            || self.is_considered_dungeon_wall_glass(tile.wall)
    }
}

/// `WorldGen.CanBeClearedDuringGeneration(tileType, x, y)` (`WorldGen.cs:81677-81684`)
/// with `isGeneratingOrLoadingWorld` true and `skipDualDungeonCheck` false:
/// on a dual-dungeons world a considered dungeon tile inside either potential
/// dungeon's outer bounds is never clearable; otherwise the static
/// `TileID.Sets.CanBeClearedDuringGeneration` set decides.
pub(crate) fn can_be_cleared_during_generation(
    dual: Option<&DualDungeonVeto>,
    kind: u16,
    x: i32,
    y: i32,
) -> bool {
    if let Some(dual) = dual {
        if dual.in_any_potential_dungeon_bounds(x, y) && dual.is_considered_dungeon_tile(kind) {
            return false;
        }
    }
    SET_CAN_BE_CLEARED_DURING_GENERATION.has(kind)
}

/// One `TileRunner` call. `strength`/`steps` are the C# blob size and step
/// count, `world_surface` is `Main.worldSurface` (read by the sand protection,
/// the `no_y_change` dirt-wall lining, the mud-wall arm and the kind-59 stone
/// protection); the `GenVars` depth anchors ride in `opts`.
pub(crate) fn tile_runner(
    world: &mut World,
    rng: &mut Rng,
    i: i32,
    j: i32,
    strength: f64,
    steps: i32,
    kind: i32,
    world_surface: f64,
    opts: &TileRunnerOpts,
) {
    let flags = opts.flags;
    // c3420: the dual-dungeon half of `CanBeClearedDuringGeneration`
    // (`:81677-81684`); `None` on a classic world, so the guard is inert.
    let dual = DualDungeonVeto::for_world(world);
    // The `!GenVars.mudWall` strength/steps modifiers (`WorldGen.cs:77902-77915`):
    // an `if`/`else if` chain, so exactly one branch fires (or none) and its
    // draws precede every other use of `strength`/`steps`. The C# mutates the
    // *parameters* — the bindings below do the same, and the per-iteration
    // `num = strength * (num2 / steps)` (`:77964`) reads the modified values.
    let mut strength = strength;
    let mut steps = steps;
    if !opts.mud_wall {
        if flags.contains(SeedFlags::DRUNK) {
            strength *= 1.0 + rng.range(-80, 81) as f64 * 0.01;
            steps = (steps as f64 * (1.0 + rng.range(-80, 81) as f64 * 0.01)) as i32;
        } else if flags.contains(SeedFlags::REMIX) {
            strength *= 1.0 + rng.range(-50, 51) as f64 * 0.01;
        } else if flags.contains(SeedFlags::FOR_THE_WORTHY) && kind != TILE_ASH as i32 {
            strength *= 1.0 + rng.range(-80, 81) as f64 * 0.015;
            steps += rng.range(0, 3);
        }
    }
    let mut num = strength;
    let mut num2 = steps as f64;
    let (mut x, mut y) = (i as f64, j as f64);
    // The initial velocity always draws, even when speedX/speedY override it
    // right after (`WorldGen.cs:77923-77929`).
    let mut vel_x = rng.range(-10, 11) as f64 * 0.1;
    let mut vel_y = rng.range(-10, 11) as f64 * 0.1;
    if opts.speed_x != 0.0 || opts.speed_y != 0.0 {
        vel_x = opts.speed_x;
        vel_y = opts.speed_y;
    }
    // The runner kind keeps its slope cleared unless `SaveSlopes` holds it:
    // `flag = type >= 0 && !TileID.Sets.SaveSlopes[type]` (`:77930`) with
    // `SaveSlopes` = every solid tile + the eight non-solid kinds
    // (`TileID.cs:429-432`, `:179`).
    let clears_slope = kind >= 0 && !save_slopes(kind);

    // The `num3` liquid-type lottery (`:77933-77948`). The not-the-bees +
    // don't-starve arm draws `Next(3)` *and, on a hit, skips* the `Next(4)`
    // below — the `else if` chains off the whole condition, not its last
    // term. A classic world takes the else-if directly, so its ledger is the
    // single `Next(4)`, and `num3` stays 0 (water) for the `type < 0` fill.
    let mut num3: i32 = 0;
    if flags.contains(SeedFlags::NOT_THE_BEES)
        && flags.contains(SeedFlags::DONT_STARVE)
        && !flags.contains(SeedFlags::REMIX)
        && rng.range(0, 3) == 0
    {
        num3 = 2;
    } else if rng.range(0, 4) == 0 {
        if flags.contains(SeedFlags::DRUNK)
            && flags.contains(SeedFlags::TENTH_ANNIVERSARY)
            && flags.contains(SeedFlags::REMIX)
            && !flags.contains(SeedFlags::NOT_THE_BEES)
        {
            num3 = 3;
        } else if flags.contains(SeedFlags::FOR_THE_WORTHY) {
            num3 = 1;
        }
    }

    while num > 0.0 && num2 > 0.0 {
        // The drunk position teleport (`WorldGen.cs:77951-77955`): the 1-in-30
        // gate draws on every iteration of a drunk world, and a hit draws a
        // fresh `±5`-tile offset for *both* axes.
        if flags.contains(SeedFlags::DRUNK) && rng.range(0, 30) == 0 {
            x += rng.range(-100, 101) as f64 * 0.05;
            y += rng.range(-100, 101) as f64 * 0.05;
        }
        // The tenth-anniversary `num3` reset (`:77956-77959`).
        if num3 == 1
            && flags.contains(SeedFlags::TENTH_ANNIVERSARY)
            && x > world.width as f64 * 0.45
            && y < world.width as f64 * 0.55
            && y < world_surface
        {
            num3 = 0;
        }
        // The mud early exit (`:77960-77963`).
        if kind == 59 && y < 0.0 && num2 > 0.0 {
            num2 = 0.0;
        }
        num = strength * (num2 / steps as f64);
        num2 -= 1.0;
        let (mut left, mut right) = ((x - num * 0.5) as i32, (x + num * 0.5) as i32);
        let (mut top, mut bottom) = ((y - num * 0.5) as i32, (y + num * 0.5) as i32);
        if left < 1 {
            left = 1;
        }
        if right > world.width - 1 {
            right = world.width - 1;
        }
        if top < 1 {
            top = 1;
        }
        if bottom > world.height - 1 {
            bottom = world.height - 1;
        }
        for k in left..right {
            // The beach `num3` reset (`:77988-77991`): the outer ±`beachDistance`
            // margin cancels the lottery, so the type -2 fill reverts to water
            // there. `num3` is 0 on a classic world either way.
            if k < BEACH_DISTANCE + 50 || k >= world.width - BEACH_DISTANCE - 50 {
                num3 = 0;
            }
            for l in top..bottom {
                // The drunk ash skip (`:77994-77997`): drunk worlds never touch
                // an ash candidate above the hell band.
                if flags.contains(SeedFlags::DRUNK)
                    && l < world.height - 300
                    && kind == TILE_ASH as i32
                {
                    continue;
                }
                let Some(tile) = world.tile(k, l) else {
                    continue;
                };
                // The frame-important guard (`:77999`) skips without a draw;
                // `Main.tileFrameImportant` is the full compiled table
                // (`tileobject::FRAME_IMPORTANT`); the per-world mirror is only
                // the partial `boot_statics` subset, so OR it in for test-local
                // entries. Out-of-range ids default to false just like the `get`.
                let frame_guard = tile.active()
                    && (crate::tileobject::frame_important(tile.kind)
                        || world
                            .frame_important
                            .get(tile.kind as usize)
                            .copied()
                            .unwrap_or(false))
                    && !tile_cut(tile.kind);
                let ignored = opts.ignore_tile_type >= 0
                    && tile.active()
                    && tile.kind as i32 == opts.ignore_tile_type;
                if frame_guard || ignored {
                    continue;
                }
                // The Manhattan wobble draws per candidate tile and tests
                // against the *original* strength, not the shrinking `num`
                // (`:77999`).
                let wobble = rng.range(-10, 11) as f64;
                let manhattan = (k as f64 - x).abs() + (l as f64 - y).abs();
                if manhattan >= strength * 0.5 * (1.0 + wobble * 0.015) {
                    continue;
                }
                let (existing, was_active) = (tile.kind, tile.active());
                // The `GenVars.mudWall` wall arm (`WorldGen.cs:78003-78016`):
                // the mud body's inner lining. Every gate short-circuits in
                // order — `Next(3)` draws only past the surface with a
                // non-dirt wall above, the 0.45-disc wobble only past that,
                // and `Next(0, 4)` only inside the 0.45 disc.
                //
                // The dirt veto is `Main.tile[k, l - 1].wall != 2` (`:78003`).
                // Vanilla only ever meets wall 2 down to the column's
                // `Dirt Wall Backgrounds` stop `Main.worldSurface + num[k]`
                // (`:11906-11915`, modelled in `world.dirt_wall_band`). The
                // port's `fill_terrain` pre-walls every solid row (dirt 2 /
                // stone 1 / sandstone 187, `terrain.rs:548-584`), so below
                // that per-column band its `WALL_DIRT` stands in for vanilla's
                // still-empty wall 0 and must not veto — inside the band the
                // veto fires exactly as in C#.
                if opts.mud_wall
                    && (l as f64) > world_surface
                    && !(wall_at(world, k, l - 1) == WALL_DIRT
                        && in_dirt_wall_band(world, world_surface, k, l - 1))
                    && l < world.height - 210 - rng.range(0, 3)
                    && manhattan < strength * 0.45 * (1.0 + rng.range(-10, 11) as f64 * 0.01)
                {
                    if (l as f64) > opts.lava_line - rng.range(0, 4) as f64 - 50.0 {
                        if wall_at(world, k, l - 1) != WALL_JUNGLE_UNSAFE
                            && wall_at(world, k, l + 1) != WALL_JUNGLE_UNSAFE
                            && wall_at(world, k - 1, l) != WALL_JUNGLE_UNSAFE
                            && wall_at(world, k + 1, l) != WALL_JUNGLE_UNSAFE
                        {
                            place_mud_arm_wall(world, k, l, WALL_MUD_UNSAFE, world_surface, rng);
                        }
                    } else if wall_at(world, k, l - 1) != WALL_MUD_UNSAFE
                        && wall_at(world, k, l + 1) != WALL_MUD_UNSAFE
                        && wall_at(world, k - 1, l) != WALL_MUD_UNSAFE
                        && wall_at(world, k + 1, l) != WALL_MUD_UNSAFE
                    {
                        place_mud_arm_wall(world, k, l, WALL_JUNGLE_UNSAFE, world_surface, rng);
                    }
                }
                // The `type < 0` liquid-carving path (`WorldGen.cs:78017-78041`):
                // -1 hollows empty pockets, -2 fills them; sand survives both.
                if kind < 0 {
                    if was_active && existing == TILE_SAND {
                        continue;
                    }
                    if kind == -2
                        && was_active
                        && ((l as f64) < opts.water_line || (l as f64) > opts.lava_line)
                    {
                        let (world_height, world_surface, world_rock_layer, world_width) =
                            (world.height, world.world_surface, world.rock_layer, world.width);
                        if let Some(tile) = world.tile_mut(k, l) {
                            tile.liquid = u8::MAX;
                            // `liquidType(num3)` (`:78026`) — the lottery's
                            // winner: water on a classic world (and after the
                            // beach reset), lava with For The Worthy, honey
                            // with not-the-bees + don't starve, shimmer with
                            // the everything cascade.
                            tile.set_liquid_kind(match num3 {
                                1 => LiquidKind::Lava,
                                2 => LiquidKind::Honey,
                                3 => LiquidKind::Shimmer,
                                _ => LiquidKind::Water,
                            });
                            // The lava split (`:78027-78033`): a remix world
                            // limits it to the two deep bands and excludes the
                            // ocean columns (`oceanDepths`); a classic world
                            // laves everything below `lavaLine`.
                            if opts.flags.contains(SeedFlags::REMIX) {
                                if (l as f64) > opts.lava_line
                                    && ((l as f64) < opts.rock_layer - 80.0
                                        || l > world_height - 350)
                                    && !crate::scene::ocean_depths(
                                        world_surface,
                                        world_rock_layer,
                                        k,
                                        world_width,
                                        l,
                                    )
                                {
                                    tile.set_liquid_kind(LiquidKind::Lava);
                                }
                            } else if (l as f64) > opts.lava_line {
                                tile.set_liquid_kind(LiquidKind::Lava);
                            }
                        }
                    }
                    if let Some(tile) = world.tile_mut(k, l) {
                        tile.flags &= !FLAG_ACTIVE;
                    }
                    continue;
                }
                // The 367/368 shell walls (`:78042-78049`): each draws its
                // own 0.3-disc wobble and places a wall on the empty cells.
                // No current caller passes these kinds, so the draws stay
                // latent until the first shell caller.
                if kind == 368 {
                    let wobble = rng.range(-10, 11) as f64;
                    if manhattan < strength * 0.3 * (1.0 + wobble * 0.01) {
                        place_wall(world, k, l, 180, rng);
                    }
                }
                if kind == 367 {
                    let wobble = rng.range(-10, 11) as f64;
                    if manhattan < strength * 0.3 * (1.0 + wobble * 0.01) {
                        place_wall(world, k, l, 178, rng);
                    }
                }
                // The `flag4` protection chain (`:78050-78104`).
                let mut protected = false;
                if opts.over_ride && was_active {
                    // `Main.tileStone[type] && tile.type != 1` (`:78054`) —
                    // `TILE_STONE` (the `Main.tileStone` array) holds only the
                    // gems and mosses, never an ore kind, so the first half is
                    // false for every current runner.
                    protected = TILE_STONE.has(kind as u16) && existing != 1;
                    // The ebonstone-family arm (`:78075-78084`).
                    if protected_stone_family(existing) {
                        protected = true;
                    }
                    if !can_be_cleared_during_generation(dual.as_ref(), existing, k, l) {
                        protected = true;
                    }
                    match existing {
                        // Sand: the underground-desert containment
                        // (`:78061-78065`, via `opts.underground_desert`) plus
                        // the clay runner and the surface sand protection.
                        53 => {
                            // `:78061-78065`: a kind-59 runner never replaces
                            // an active sand cell that sits inside the
                            // underground desert's location rect.
                            if kind == 59
                                && opts.underground_desert.is_some_and(|r| {
                                    r.x <= k && k < r.x + r.w && r.y <= l && l < r.y + r.h
                                })
                            {
                                protected = true;
                            }
                            if kind == 40 {
                                protected = true;
                            }
                            if (l as f64) < world_surface && kind != 59 {
                                protected = true;
                            }
                        }
                        // Sandstone/hardened sand yield to ore runners only
                        // (`:78086-78089`).
                        396 | 397 => protected = !SET_ORE.has(kind as u16),
                        // Stone: the kind-59 case draws `Next(-50, 50)` for
                        // every active stone candidate and protects the band
                        // just under the surface (`WorldGen.cs:78090-78094`).
                        1 => {
                            if kind == 59 {
                                let stone_wobble = rng.range(-50, 50) as f64;
                                if (l as f64) < world_surface + stone_wobble {
                                    protected = true;
                                }
                            }
                        }
                        // `:78096-78102`: `case 367: case 368: if (type == 59)
                        // flag4 = true; break;` — the arm only SETS `flag4`
                        // (367/368 are not in `CanBeClearedDuringGeneration`,
                        // so `flag4` is already true for every runner type).
                        367 | 368 => protected |= kind == 59,
                        _ => {}
                    }
                }
                let Some(tile) = world.tile_mut(k, l) else {
                    continue;
                };
                if !protected {
                    tile.kind = kind as u16;
                    if clears_slope {
                        // `Tile.ClearSlope` (`Tile.cs:130-134`): slope 0 + no
                        // half-brick (`WorldGen.cs:78108-78111`).
                        tile.set_slope(0);
                        tile.flags &= !FLAG_HALF_BRICK;
                    }
                }
                if opts.add_tile {
                    tile.flags |= FLAG_ACTIVE;
                    tile.liquid = 0;
                    tile.flags &= !FLAG_LIQUID_LAVA;
                }
                // The `no_y_change` dirt-wall lining (`:78119-78122`).
                if opts.no_y_change && (l as f64) < world_surface && kind != 59 {
                    tile.wall = 2;
                }
                // The kind-59 liquid clear (`WorldGen.cs:78123-78127`): mud
                // displaces every liquid at or below `GenVars.waterLine` —
                // even on a protected tile, since it runs after the flag4
                // chain.
                if kind == 59 && (l as f64) > opts.water_line && tile.liquid > 0 {
                    tile.flags &= !FLAG_LIQUID_LAVA;
                    tile.liquid = 0;
                }
            }
        }
        x += vel_x;
        y += vel_y;
        // The drunk ladder gate (`:78131`): in a drunk world the `Next(3)`
        // draw is evaluated *before* the `num > 50` test, so it fires once per
        // step whether or not the ladder runs, and a hit skips every tier.
        let drunk_ladder_skipped = flags.contains(SeedFlags::DRUNK) && rng.range(0, 3) == 0;
        for threshold in LADDER_THRESHOLDS {
            if drunk_ladder_skipped || num <= threshold {
                break;
            }
            x += vel_x;
            y += vel_y;
            num2 -= 1.0;
            vel_y += rng.range(-10, 11) as f64 * 0.05;
            vel_x += rng.range(-10, 11) as f64 * 0.05;
        }
        // The velocity drift (`:78215-78239`): X always, Y when the walker is
        // allowed to change depth; both clamp to ±1.
        vel_x += rng.range(-10, 11) as f64 * 0.05;
        // The drunk extra X nudge (`:78216-78219`), before the clamp.
        if flags.contains(SeedFlags::DRUNK) {
            vel_x += rng.range(-10, 11) as f64 * 0.25;
        }
        vel_x = vel_x.clamp(-1.0, 1.0);
        if !opts.no_y_change {
            vel_y += rng.range(-10, 11) as f64 * 0.05;
            vel_y = vel_y.clamp(-1.0, 1.0);
        } else if kind != 59 && num < 3.0 {
            vel_y = vel_y.clamp(-1.0, 1.0);
        }
        // The kind-59 depth clamps (`WorldGen.cs:78251-78270`): the mud walk
        // drifts at most half a tile per step, dives straight down while
        // above `Main.rockLayer + 100` and climbs straight up near the world
        // bottom. The forces override the clamp after it.
        if kind == 59 && !opts.no_y_change {
            if vel_y > 0.5 {
                vel_y = 0.5;
            }
            if vel_y < -0.5 {
                vel_y = -0.5;
            }
            if y < opts.rock_layer + 100.0 {
                vel_y = 1.0;
            }
            if y > (world.height - 300) as f64 {
                vel_y = -1.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stone_world_sized(width: i32, height: i32) -> World {
        let mut world = World::new("test".into(), width, height);
        for i in 0..world.tiles.len() {
            let mut tile = Tile::default();
            tile.kind = 1;
            tile.flags |= FLAG_ACTIVE;
            world.tiles[i] = tile;
        }
        world
    }

    fn stone_world() -> World {
        stone_world_sized(200, 200)
    }

    /// Overwrites one tile wholesale (kind, wall, liquid, active).
    fn put(world: &mut World, x: i32, y: i32, kind: u16, wall: u16) {
        let idx = world.index(x, y);
        let mut tile = Tile::default();
        tile.kind = kind;
        tile.wall = wall;
        tile.flags |= FLAG_ACTIVE;
        world.tiles[idx] = tile;
    }

    fn add_liquid(world: &mut World, x: i32, y: i32, amount: u8, lava: bool) {
        let idx = world.index(x, y);
        world.tiles[idx].liquid = amount;
        if lava {
            world.tiles[idx].flags |= FLAG_LIQUID_LAVA;
        }
    }

    /// DW-3.1: the draw ledger. On an all-stone world every candidate tile
    /// draws its wobble, so the replay below is the full C# sequence for an
    /// ore call: 2 velocity draws, 1 `Next(4)` lottery, then per iteration the
    /// wobbles of the `strength`-sized rect plus 2 drift draws. With `steps =
    /// 1` the walker has not moved yet, so the rect is the exact integer-start
    /// disc `(int)(i ± strength/2)` — no velocity dependence.
    #[test]
    fn draw_ledger_matches_the_csharp_replay() {
        let cases: &[(f64, usize)] = &[
            // strength 1.0 → rect (int)(50±0.5) = 1×1 tile → 1 wobble.
            (1.0, 1),
            // strength 3.5 → (int)(50±1.75) = 3×3 → 9 wobbles.
            (3.5, 9),
            // strength 4.0 → (int)(50±2) = 4×4 → 16 wobbles.
            (4.0, 16),
        ];
        for &(strength, wobbles) in cases {
            let mut world = stone_world();
            let flags = world.seeds;
            let mut runner = Rng(0xDEAD_BEEF);
            tile_runner(
                &mut world,
                &mut runner,
                50,
                50,
                strength,
                1,
                7,
                200.0,
                &TileRunnerOpts { flags, ..TileRunnerOpts::default() },
            );
            let mut replay = Rng(0xDEAD_BEEF);
            for _ in 0..2 {
                replay.range(-10, 11); // initial velocity
            }
            replay.range(0, 4); // the num3 lottery
            for _ in 0..wobbles {
                replay.range(-10, 11); // the per-tile wobble
            }
            replay.range(-10, 11); // vx drift
            replay.range(-10, 11); // vy drift
            assert_eq!(runner.0, replay.0, "strength {strength} ledger");
        }
    }

    /// DW-3.2: a strength-1 walker touches at most one tile per step and
    /// inactive tiles carry the kind without being activated.
    #[test]
    fn strength_one_touches_at_most_one_tile_per_step() {
        let mut world = World::new("test".into(), 200, 200);
        let flags = world.seeds;
        let mut rng = Rng(7);
        tile_runner(
            &mut world,
            &mut rng,
            100,
            100,
            1.0,
            3,
            7,
            200.0,
            &TileRunnerOpts { flags, ..TileRunnerOpts::default() },
        );
        let touched: Vec<usize> = world
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == 7)
            .map(|(i, _)| i)
            .collect();
        assert!(
            touched.len() <= 3,
            "one tile per step, got {}",
            touched.len()
        );
        for i in touched {
            assert_eq!(
                world.tiles[i].flags & FLAG_ACTIVE,
                0,
                "inactive stays inactive"
            );
        }
    }

    /// DW-3.3: the protection chain — frame-important and generation-protected
    /// tiles are untouched, sand above the surface stands, sandstone yields to
    /// ores, stone is replaced.
    #[test]
    fn protection_rules_match_the_csharp_switch() {
        let mut world = World::new("test".into(), 200, 200);
        let flags = world.seeds;
        for i in 0..world.tiles.len() {
            let mut tile = Tile::default();
            tile.kind = 1; // stone: clearable, replaced
            tile.flags |= FLAG_ACTIVE;
            world.tiles[i] = tile;
        }
        // (100, 100) silver brick 41 — generation-protected (TileID.cs:573).
        let mut tile = Tile::default();
        tile.kind = 41;
        tile.flags |= FLAG_ACTIVE;
        let idx = world.index(100, 100);
        world.tiles[idx] = tile;
        // (101, 100) a frame-important tile: the guard skips it before any draw.
        let mut tile = Tile::default();
        tile.kind = 10;
        tile.flags |= FLAG_ACTIVE;
        let idx = world.index(101, 100);
        world.tiles[idx] = tile;
        world.frame_important = vec![false; 754];
        world.frame_important[10] = true;
        // (102, 100) surface sand above world_surface.
        let mut tile = Tile::default();
        tile.kind = 53;
        tile.flags |= FLAG_ACTIVE;
        let idx = world.index(102, 100);
        world.tiles[idx] = tile;
        // (103, 100) sandstone 396 — ore runners replace it.
        let mut tile = Tile::default();
        tile.kind = 396;
        tile.flags |= FLAG_ACTIVE;
        let idx = world.index(103, 100);
        world.tiles[idx] = tile;

        let mut rng = Rng(9);
        // world_surface 150: rows above it (y < 150) count as "above the
        // surface" for the sand protection.
        tile_runner(
            &mut world,
            &mut rng,
            100,
            100,
            60.0,
            4,
            7,
            150.0,
            &TileRunnerOpts { flags, ..TileRunnerOpts::default() },
        );

        assert_eq!(
            world.tile(100, 100).unwrap().kind,
            41,
            "silver brick stands"
        );
        assert_eq!(
            world.tile(101, 100).unwrap().kind,
            10,
            "frame-important stands"
        );
        assert_eq!(
            world.tile(102, 100).unwrap().kind,
            53,
            "surface sand stands"
        );
        assert_eq!(
            world.tile(103, 100).unwrap().kind,
            7,
            "sandstone yields to ore"
        );
        assert_eq!(world.tile(95, 100).unwrap().kind, 7, "stone is replaced");
    }

    /// c3421 / a19-218: `WorldGen.TileRunner`'s `case 367: case 368` arm
    /// (`WorldGen.cs:78096-78102`) only SETS `flag4`:
    /// `if (type == 59) { flag4 = true; } break;` — it never clears the
    /// `!CanBeClearedDuringGeneration` protection set above (`:78055-78058`;
    /// 367/368 are absent from `TileID.Sets.CanBeClearedDuringGeneration`).
    /// A non-mud runner therefore cannot overwrite a 367/368 shell.
    #[test]
    fn shell_367_368_stays_protected_for_every_runner_kind() {
        for kind in [7i32, 59] {
            for existing in [367u16, 368] {
                let mut world = stone_world();
                let flags = world.seeds;
                put(&mut world, 50, 50, existing, 0);
                put(&mut world, 51, 50, existing, 0);
                let mut rng = Rng(0x5EED);
                tile_runner(
                    &mut world,
                    &mut rng,
                    50,
                    50,
                    4.0,
                    1,
                    kind,
                    200.0,
                    &TileRunnerOpts { flags, ..TileRunnerOpts::default() },
                );
                assert_eq!(
                    world.tile(50, 50).unwrap().kind,
                    existing,
                    "kind {kind} runner keeps the shell {existing} at the centre"
                );
                assert_eq!(
                    world.tile(51, 50).unwrap().kind,
                    existing,
                    "kind {kind} runner keeps the shell {existing} at manhattan 1"
                );
            }
        }
    }

    /// c3420 (`a19-219`): `WorldGen.TileRunner`'s protection chain calls
    /// `CanBeClearedDuringGeneration(tile2.type, k, l)` (`WorldGen.cs:78055`),
    /// which on a dual-dungeons world returns false for a considered dungeon
    /// tile inside either potential dungeon's outer bounds (`:81677-81684`,
    /// `DungeonUtils.InAnyPotentialDungeonBounds` `:2141-2154`,
    /// `IsConsideredDungeonTile(allDungeons: true)` `:1851-1872`). Cavern brick
    /// 38 is in the static `CanBeClearedDuringGeneration` set, so only the
    /// dual-dungeon bounds veto keeps the runner out of the dungeon.
    #[test]
    fn c3420_dual_dungeon_veto_protects_dungeon_tiles_in_bounds() {
        let run = |dual_dungeons: bool, x: i32, y: i32| -> u16 {
            let mut w = stone_world_sized(600, 600);
            if dual_dungeons {
                w.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::DUAL_DUNGEONS);
            }
            put(&mut w, x, y, 38, 0);
            let flags = w.seeds;
            let mut rng = Rng(0x5EED);
            tile_runner(
                &mut w,
                &mut rng,
                x,
                y,
                4.0,
                1,
                7,
                200.0,
                &TileRunnerOpts { flags, ..TileRunnerOpts::default() },
            );
            w.tile(x, y).unwrap().kind
        };
        assert!(
            SET_CAN_BE_CLEARED_DURING_GENERATION.has(38),
            "38 is statically clearable; only the dual guard protects it"
        );
        // 600×600, worldSurface/worldSurfaceHigh 150: left bounds
        // [30, 269) × [160, 390), right [330, 570) × [160, 390).
        assert_eq!(run(true, 200, 200), 38, "left-dungeon bounds veto the ore");
        assert_eq!(run(true, 400, 200), 38, "right-dungeon bounds veto the ore");
        assert_eq!(run(true, 450, 380), 38, "inside the right bounds, low row");
        assert_eq!(run(true, 300, 200), 7, "the centre gap stays clearable");
        assert_eq!(run(true, 200, 400), 7, "below the bounds stays clearable");
        assert_eq!(run(false, 200, 200), 7, "classic has no bounds veto");
    }

    /// The defaults keep every new branch inert: the wall arm gates on
    /// `mud_wall`, the depth branches on kinds no current caller uses (the
    /// only call site is `caves.rs:180`, positive ore kinds).
    #[test]
    fn the_default_opts_keep_every_new_branch_inert() {
        let o = TileRunnerOpts::default();
        assert!(!o.mud_wall);
        assert_eq!((o.rock_layer, o.water_line, o.lava_line), (0.0, 0.0, 0.0));
    }

    /// DW-2.1: the `mudWall` wall arm ledger. A strength-4 single-step runner
    /// at (50, 50) covers the rect k,l ∈ 48..52 (16 candidates). With every
    /// tile passing the surface/wall-above gates, the replay per candidate is
    /// the 0.5-disc wobble (`:77999`), then `Next(3)` (`:78003`), the
    /// 0.45-disc wobble (`:78003`), and `Next(0, 4)` exactly when the
    /// candidate sits inside the 0.45 disc (`:78005`) — Manhattan ≤ 1 always
    /// passes it (threshold spans [1.62, 1.98]), Manhattan ≥ 2 never does.
    #[test]
    fn mud_wall_arm_replays_the_csharp_draws() {
        let mut world = stone_world_sized(200, 400);
        let flags = world.seeds;
        let mut runner = Rng(0xDEAD_BEEF);
        tile_runner(
            &mut world,
            &mut runner,
            50,
            50,
            4.0,
            1,
            7,
            0.0,
            &TileRunnerOpts {
                mud_wall: true,
                lava_line: 0.0,
                flags, ..TileRunnerOpts::default()
            },
        );
        let mut replay = Rng(0xDEAD_BEEF);
        replay.range(-10, 11); // initial velocity x
        replay.range(-10, 11); // initial velocity y
        replay.range(0, 4); // the num3 lottery
        // A06-0016: every `PlaceWall` write runs `SquareWallFrame(k, l)`, whose
        // centre reset roll (`Next(0, 3)`) rides the same pass stream. The arm
        // writes wall 15 (lava_line 0), so the four-neighbour gate (`!= 64`,
        // `:78006-78015`) passes for every candidate inside the 0.45 disc and
        // each one draws its reset roll.
        for k in 48i32..52 {
            for l in 48i32..52 {
                let w1 = replay.range(-10, 11) as f64;
                let manhattan = ((k - 50).abs() + (l - 50).abs()) as f64;
                if manhattan >= 4.0 * 0.5 * (1.0 + w1 * 0.015) {
                    continue; // :77999
                }
                replay.range(0, 3); // :78003 — the band draw
                let w2 = replay.range(-10, 11) as f64; // :78003 — the 0.45 wobble
                if manhattan < 4.0 * 0.45 * (1.0 + w2 * 0.01) {
                    replay.range(0, 4); // :78005 — the lava-line split draw
                    replay.range(0, 3); // :75970 — SquareWallFrame centre reset roll
                }
            }
        }
        replay.range(-10, 11); // vx drift
        replay.range(-10, 11); // vy drift
        assert_eq!(runner.0, replay.0, "mud wall arm ledger");
    }

    /// The wall arm places 15 below the lava-line pocket and 64 above it
    /// (`:78003-78016`), only through `PlaceWall`'s empty-wall rule
    /// (`:75957-75976`, the `wall == 0` check at `:75967`), and never onto a
    /// tile whose neighbour already carries the other wall. The Manhattan-≤1
    /// tiles always qualify; Manhattan-3/4 tiles never pass the 0.5 disc.
    #[test]
    fn mud_wall_places_15_or_64_by_the_lava_line() {
        let always: &[(i32, i32)] = &[(50, 50), (49, 50), (51, 50), (50, 49), (50, 51)];
        // (a) lava_line 0: every candidate is deep → wall 15.
        let mut world = stone_world_sized(200, 400);
        let flags = world.seeds;
        tile_runner(
            &mut world,
            &mut Rng(0xDEAD_BEEF),
            50,
            50,
            4.0,
            1,
            7,
            0.0,
            &TileRunnerOpts {
                mud_wall: true,
                lava_line: 0.0,
                flags, ..TileRunnerOpts::default()
            },
        );
        for &(x, y) in always {
            assert_eq!(world.tile(x, y).unwrap().wall, 15, "({x},{y}) mud wall");
        }
        for &(x, y) in &[(48, 48), (48, 49), (49, 48), (48, 51), (51, 48)] {
            assert_eq!(world.tile(x, y).unwrap().wall, 0, "({x},{y}) outside disc");
        }
        assert!(
            !world.tiles.iter().any(|t| t.wall == 64),
            "no jungle wall below the lava pocket"
        );
        // (b) lava_line 200: every candidate is shallow → wall 64.
        let mut world = stone_world_sized(200, 400);
        let flags = world.seeds;
        tile_runner(
            &mut world,
            &mut Rng(0xDEAD_BEEF),
            50,
            50,
            4.0,
            1,
            7,
            0.0,
            &TileRunnerOpts {
                mud_wall: true,
                lava_line: 200.0,
                flags, ..TileRunnerOpts::default()
            },
        );
        for &(x, y) in always {
            assert_eq!(world.tile(x, y).unwrap().wall, 64, "({x},{y}) jungle wall");
        }
        assert!(
            !world.tiles.iter().any(|t| t.wall == 15),
            "no mud wall above the lava pocket"
        );
        // (c) a neighbour already carrying 64 blocks the 15 write on the tile
        // next to it (`:78007`), and PlaceWall never overwrites a wall
        // (`:75967`). `world_surface` 45 with a column band depth of 5 puts
        // rows 45..=50 inside the genuine `worldSurface + num` dirt-wall band,
        // where both the wall-above veto (`:78003`) and the `wall == 0` write
        // rule hold.
        let mut world = stone_world_sized(200, 400);
        world.dirt_wall_band = vec![5; 200];
        let flags = world.seeds;
        let idx = world.index(49, 50);
        world.tiles[idx].wall = 64;
        let idx = world.index(50, 50);
        world.tiles[idx].wall = 2;
        tile_runner(
            &mut world,
            &mut Rng(0xDEAD_BEEF),
            50,
            50,
            4.0,
            1,
            7,
            45.0,
            &TileRunnerOpts {
                mud_wall: true,
                lava_line: 0.0,
                flags, ..TileRunnerOpts::default()
            },
        );
        assert_eq!(world.tile(49, 50).unwrap().wall, 64, "64 stands");
        assert_eq!(world.tile(50, 50).unwrap().wall, 2, "dirt wall stands");
        assert_eq!(
            world.tile(50, 49).unwrap().wall,
            15,
            "unblocked neighbour still lined"
        );
        assert_eq!(
            world.tile(50, 51).unwrap().wall,
            0,
            "in-band dirt wall above kills the arm for the tile below it"
        );
    }

    /// The wall-above veto is scoped to the genuine vanilla dirt-wall band:
    /// `Dirt Wall Backgrounds` stops at each column's `Main.worldSurface + num`
    /// with `num <= 10` (`WorldGen.cs:11906-11915`), modelled in
    /// `world.dirt_wall_band`. Below that band a `WALL_DIRT` is the port's
    /// `fill_terrain` baseline stand-in for vanilla's still-empty wall 0
    /// (documented deviation, `docs/ANALYSIS.md` "sub-vanilla valves/gates"):
    /// it does not veto the 15/64 lining (`:78003`) and is rewritable like
    /// wall 0; inside the band a dirt wall 2 vetoes and keeps its id, as
    /// `PlaceWall` (`:75967`) leaves it.
    #[test]
    fn mud_wall_arm_does_not_veto_on_the_deep_baseline_dirt_wall() {
        // (a) A pre-walled dirt-baseline tile far below the band (band depth
        // 3 → the genuine band ends at row 3): the baseline stands in for
        // vanilla wall 0, so the lining writes 64 over it as C# would on 0.
        let mut world = stone_world_sized(200, 400);
        world.dirt_wall_band = vec![3; 200];
        let flags = world.seeds;
        let idx = world.index(50, 50);
        world.tiles[idx].wall = WALL_DIRT;
        tile_runner(
            &mut world,
            &mut Rng(0xDEAD_BEEF),
            50,
            50,
            4.0,
            1,
            7,
            0.0,
            &TileRunnerOpts {
                mud_wall: true,
                lava_line: 200.0, // the shallow split → wall 64
                flags, ..TileRunnerOpts::default()
            },
        );
        assert_eq!(
            world.tile(50, 50).unwrap().wall,
            64,
            "the deep baseline dirt wall stands in for wall 0 and takes the lining"
        );
        assert_eq!(
            world.tile(50, 51).unwrap().wall,
            64,
            "nor does it veto the tile below it"
        );
        // (b) The same dirt wall inside the genuine band (surface 45, depth 5
        // → band through row 50): C# vetoes the arm on the wall 2 above and
        // PlaceWall leaves the wall 2 target untouched.
        let mut world = stone_world_sized(200, 400);
        world.dirt_wall_band = vec![5; 200];
        let flags = world.seeds;
        let idx = world.index(50, 50);
        world.tiles[idx].wall = WALL_DIRT;
        tile_runner(
            &mut world,
            &mut Rng(0xDEAD_BEEF),
            50,
            50,
            4.0,
            1,
            7,
            45.0,
            &TileRunnerOpts {
                mud_wall: true,
                lava_line: 200.0,
                flags, ..TileRunnerOpts::default()
            },
        );
        assert_eq!(
            world.tile(50, 50).unwrap().wall,
            2,
            "PlaceWall leaves the genuine band dirt wall 2"
        );
        assert_eq!(
            world.tile(50, 51).unwrap().wall,
            0,
            "the genuine band dirt wall above vetoes the tile below it"
        );
        assert_eq!(
            world.tile(50, 49).unwrap().wall,
            64,
            "the clear cell above still receives the lining"
        );
    }

    /// The arm's gates short-circuit before their draws: a genuine (in-band)
    /// dirt wall above (`:78003`) or a candidate at/above the surface leaves
    /// the ledger at the plain walk — no `Next(3)`, no 0.45 wobble, no
    /// `Next(0, 4)`.
    #[test]
    fn mud_wall_arm_short_circuits_without_draws() {
        // (a) every wall-above read sees a *genuine* dirt wall 2: the rect
        // sits inside `worldSurface + num` (band depth 7 → rows through 52),
        // the band `Dirt Wall Backgrounds` (`:11906-11915`) paints wall 2 in.
        let mut world = stone_world_sized(200, 400);
        world.dirt_wall_band = vec![7; 200];
        let flags = world.seeds;
        for tile in world.tiles.iter_mut() {
            tile.wall = 2;
        }
        let mut runner = Rng(0xDEAD_BEEF);
        tile_runner(
            &mut world,
            &mut runner,
            50,
            50,
            4.0,
            1,
            7,
            45.0,
            &TileRunnerOpts {
                mud_wall: true,
                flags, ..TileRunnerOpts::default()
            },
        );
        let mut replay = Rng(0xDEAD_BEEF);
        replay.range(-10, 11);
        replay.range(-10, 11);
        replay.range(0, 4);
        for _ in 0..16 {
            replay.range(-10, 11); // the 0.5 wobble per candidate
        }
        replay.range(-10, 11);
        replay.range(-10, 11);
        assert_eq!(runner.0, replay.0, "dirt wall above short-circuits");
        // (b) the whole rect sits at/above the surface.
        let mut world = stone_world_sized(200, 400);
        let flags = world.seeds;
        let mut runner = Rng(0xDEAD_BEEF);
        tile_runner(
            &mut world,
            &mut runner,
            50,
            50,
            4.0,
            1,
            7,
            60.0,
            &TileRunnerOpts {
                mud_wall: true,
                flags, ..TileRunnerOpts::default()
            },
        );
        let mut replay = Rng(0xDEAD_BEEF);
        replay.range(-10, 11);
        replay.range(-10, 11);
        replay.range(0, 4);
        for _ in 0..16 {
            replay.range(-10, 11);
        }
        replay.range(-10, 11);
        replay.range(-10, 11);
        assert_eq!(runner.0, replay.0, "surface gate short-circuits");
    }

    /// DW-2.1: a negative kind walks and draws the full C# sequence — the old
    /// port early-returned before any draw, the C# never does
    /// (`:78017-78041` sits inside the tile loop). No per-tile draws beyond
    /// the 0.5 wobble exist on this path.
    #[test]
    fn negative_kind_draws_the_full_csharp_walk() {
        let mut world = stone_world();
        let flags = world.seeds;
        let mut runner = Rng(0xDEAD_BEEF);
        tile_runner(
            &mut world,
            &mut runner,
            50,
            50,
            4.0,
            1,
            -1,
            0.0,
            &TileRunnerOpts { flags, ..TileRunnerOpts::default() },
        );
        let mut replay = Rng(0xDEAD_BEEF);
        replay.range(-10, 11);
        replay.range(-10, 11);
        replay.range(0, 4);
        for _ in 0..16 {
            replay.range(-10, 11);
        }
        replay.range(-10, 11);
        replay.range(-10, 11);
        assert_eq!(runner.0, replay.0, "negative-kind ledger");
        assert!(
            !world.tile(50, 50).unwrap().active(),
            "the pocket was carved"
        );
    }

    /// The `type < 0` path (`:78017-78041`): -1 hollows pockets, -2 fills
    /// them with water above `waterLine` / lava below `lavaLine`, sand
    /// survives both, and every non-sand tile is deactivated.
    #[test]
    fn negative_kind_carves_pockets_and_skips_sand() {
        // -1: stone deactivated, sand untouched.
        let mut world = stone_world();
        let flags = world.seeds;
        put(&mut world, 50, 42, 53, 0);
        tile_runner(
            &mut world,
            &mut Rng(11),
            50,
            42,
            4.0,
            1,
            -1,
            0.0,
            &TileRunnerOpts { flags, ..TileRunnerOpts::default() },
        );
        let sand = world.tile(50, 42).unwrap();
        assert!(sand.active() && sand.kind == 53, "sand survives the carve");
        assert!(!world.tile(49, 42).unwrap().active(), "stone hollowed");
        // -2 water: active tiles above the water line fill with water.
        let mut world = stone_world();
        let flags = world.seeds;
        tile_runner(
            &mut world,
            &mut Rng(11),
            50,
            42,
            4.0,
            1,
            -2,
            0.0,
            &TileRunnerOpts {
                water_line: 43.0,
                lava_line: 100.0,
                flags, ..TileRunnerOpts::default()
            },
        );
        let filled = world.tile(50, 42).unwrap();
        assert_eq!(filled.liquid, 255, "pocket filled");
        assert_eq!(
            filled.flags & FLAG_LIQUID_LAVA,
            0,
            "water above the water line"
        );
        assert!(!filled.active(), "filled tile deactivated");
        assert_eq!(
            world.tile(50, 43).unwrap().liquid,
            0,
            "between the lines: carved dry"
        );
        // -2 lava: tiles below the lava line fill with lava.
        let mut world = stone_world();
        let flags = world.seeds;
        tile_runner(
            &mut world,
            &mut Rng(11),
            50,
            42,
            4.0,
            1,
            -2,
            0.0,
            &TileRunnerOpts {
                water_line: 0.0,
                lava_line: 41.5,
                flags, ..TileRunnerOpts::default()
            },
        );
        let lava = world.tile(50, 42).unwrap();
        assert_eq!(lava.liquid, 255, "deep pocket filled");
        assert_eq!(
            lava.flags & FLAG_LIQUID_LAVA,
            FLAG_LIQUID_LAVA,
            "lava below the lava line"
        );
        assert_eq!(
            world.tile(50, 41).unwrap().liquid,
            0,
            "between the lines: carved dry"
        );
        // -2 skips sand entirely.
        let mut world = stone_world();
        let flags = world.seeds;
        put(&mut world, 50, 42, 53, 0);
        tile_runner(
            &mut world,
            &mut Rng(11),
            50,
            42,
            4.0,
            1,
            -2,
            0.0,
            &TileRunnerOpts {
                water_line: 43.0,
                flags, ..TileRunnerOpts::default()
            },
        );
        let sand = world.tile(50, 42).unwrap();
        assert!(
            sand.active() && sand.kind == 53 && sand.liquid == 0,
            "sand survives the fill"
        );
    }

    /// DW-2.1: the kind-59 ledger — the stone protection `case 1` draws
    /// `Next(-50, 50)` for every active stone candidate that passes the 0.5
    /// disc (`:78090-78094`, the draw precedes the comparison), and the depth
    /// clamps draw nothing. With `world_surface` 0, `Next(-50, 50)` tops out
    /// at 49, so only rows `l >= 49` can never be protected (the centre row
    /// 50 among them); a top-row `l = 48` tile would be protected if its draw
    /// returned 49, though with this seed every `l = 48` candidate misses the
    /// 0.5-disc wobble. The disc centre therefore turns to mud.
    #[test]
    fn kind_59_ledger_includes_the_stone_draws() {
        let mut world = stone_world();
        let flags = world.seeds;
        let mut runner = Rng(0xDEAD_BEEF);
        tile_runner(
            &mut world,
            &mut runner,
            50,
            50,
            4.0,
            1,
            59,
            0.0,
            &TileRunnerOpts { flags, ..TileRunnerOpts::default() },
        );
        let mut replay = Rng(0xDEAD_BEEF);
        replay.range(-10, 11);
        replay.range(-10, 11);
        replay.range(0, 4);
        for k in 48i32..52 {
            for l in 48i32..52 {
                let w1 = replay.range(-10, 11) as f64;
                let manhattan = ((k - 50).abs() + (l - 50).abs()) as f64;
                if manhattan >= 4.0 * 0.5 * (1.0 + w1 * 0.015) {
                    continue; // :77999
                }
                replay.range(-50, 50); // :78091 — the stone wobble
            }
        }
        replay.range(-10, 11);
        replay.range(-10, 11);
        assert_eq!(runner.0, replay.0, "kind-59 ledger");
        assert_eq!(world.tile(50, 50).unwrap().kind, 59, "centre mudded");
    }

    /// The kind-59 liquid clear (`:78123-78127`): every liquid at/below the
    /// water line inside the disc is emptied and de-lava'd — even on a
    /// protected tile, because the clear runs after the flag4 chain. Tiles
    /// outside the disc keep their liquid.
    #[test]
    fn kind_59_clears_liquid_below_the_water_line() {
        let mut world = stone_world();
        let flags = world.seeds;
        add_liquid(&mut world, 50, 50, 255, true);
        add_liquid(&mut world, 49, 50, 128, false);
        // blue dungeon brick (tile 41, excluded from
        // CanBeClearedDuringGeneration): generation-protected
        put(&mut world, 50, 51, 41, 0);
        add_liquid(&mut world, 50, 51, 255, true);
        add_liquid(&mut world, 52, 52, 255, true); // outside the disc
        tile_runner(
            &mut world,
            &mut Rng(0xDEAD_BEEF),
            50,
            50,
            4.0,
            1,
            59,
            0.0,
            &TileRunnerOpts {
                water_line: 45.0,
                flags, ..TileRunnerOpts::default()
            },
        );
        let centre = world.tile(50, 50).unwrap();
        assert_eq!(centre.kind, 59, "stone mudded");
        assert_eq!(centre.liquid, 0, "liquid displaced");
        assert_eq!(centre.flags & FLAG_LIQUID_LAVA, 0, "lava flag cleared");
        assert_eq!(world.tile(49, 50).unwrap().liquid, 0, "water displaced");
        let brick = world.tile(50, 51).unwrap();
        assert_eq!(brick.kind, 41, "brick protected");
        assert_eq!(brick.liquid, 0, "but its liquid still displaced");
        let outside = world.tile(52, 52).unwrap();
        assert_eq!(outside.liquid, 255, "outside the disc: untouched");
        assert_eq!(
            outside.flags & FLAG_LIQUID_LAVA,
            FLAG_LIQUID_LAVA,
            "outside the disc: lava intact"
        );
    }

    /// DW-3.5: the slope-clear flag reads `SaveSlopes` (`WorldGen.cs:77930`,
    /// `TileID.cs:141`/`:179`/`:429-432`) — solid runner kinds keep the slope
    /// of the tile they replace, the eight non-solid `NonSolidSaveSlopes` kinds keep
    /// theirs, and other non-solid kinds clear. The base tile is replaceable
    /// dirt either way (the flag keys on the runner kind).
    #[test]
    fn test_DW_3_5_slope_clearing_matches_save_slopes() {
        // The premises: mud 59 is solid, kind 131 is not (the generated set).
        assert!(TILE_SOLID.has(59));
        assert!(!TILE_SOLID.has(131));
        for (runner_kind, base, saved) in [(59i32, 0u16, true), (131, 1, true), (3, 0, false)] {
            // The kind-131 base must be stone: 131 is in `Main.tileStone`,
            // so the runner protects every non-stone tile (`:78054`).
            let mut world = World::new("t".into(), 200, 200);
            let flags = world.seeds;
            let idx = world.index(100, 100);
            let mut tile = Tile::default();
            tile.kind = base; // clearable, replaced by every runner here
            tile.flags |= FLAG_ACTIVE;
            tile.set_slope(1);
            world.tiles[idx] = tile;
            world.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            tile_runner(
                &mut world,
                &mut Rng(3),
                100,
                100,
                2.0,
                1,
                runner_kind,
                0.0,
                &TileRunnerOpts { flags, ..TileRunnerOpts::default() },
            );
            let wrote = world.tile(100, 100).unwrap();
            assert_eq!(wrote.kind, runner_kind as u16, "the base was replaced");
            assert_eq!(
                wrote.slope(),
                if saved { 1 } else { 0 },
                "runner kind {runner_kind} slope flag"
            );
        }
        // And `save_slopes` itself mirrors the C# set for the boundary kinds.
        for kind in [131i32, 351, 336, 340, 342, 341, 343, 344] {
            assert!(save_slopes(kind), "NonSolidSaveSlopes {kind}");
        }
        for kind in [1i32, 0, 59, 60, 161] {
            assert!(save_slopes(kind), "solid {kind}");
        }
        for kind in [3i32, 4, 21] {
            assert!(!save_slopes(kind), "plain non-solid {kind}");
        }
    }

    /// The kind-59 depth clamps (`:78251-78269`): above `rockLayer + 100` the
    /// walker dives at exactly one tile per step; in the free band it drifts
    /// at most half a tile per step. Neither clamp draws.
    #[test]
    fn kind_59_velocity_clamps_read_the_depth_anchors() {
        // (a) the downward force: rock_layer 0 → every y < 100 dives. Over 30
        // steps the forced walker reaches row ~67 (40 + v0y + 28), while a
        // walker stuck at the ±0.5 clamp could only reach ~55 — the deepest
        // placed row discriminates the force.
        let mut world = stone_world_sized(512, 512);
        let flags = world.seeds;
        tile_runner(
            &mut world,
            &mut Rng(7),
            50,
            40,
            3.0,
            30,
            59,
            0.0,
            &TileRunnerOpts {
                rock_layer: 0.0,
                flags, ..TileRunnerOpts::default()
            },
        );
        let mud: Vec<(i32, i32)> = (0..world.width)
            .flat_map(|x| (0..world.height).map(move |y| (x, y)))
            .filter(|&(x, y)| world.tile(x, y).map_or(false, |t| t.kind == 59))
            .collect();
        assert!(mud.len() >= 8, "the walk placed mud: {:?}", mud.len());
        let min_y = mud.iter().map(|&(_, y)| y).min().unwrap();
        let max_y = mud.iter().map(|&(_, y)| y).max().unwrap();
        assert!(min_y >= 38, "no climb past the first draw: {min_y}");
        assert!(max_y >= 56, "one tile of descent per step: {max_y}");
        // (b) the free band: between rockLayer + 100 and the world bottom the
        // velocity is clamped to ±0.5, so 80 steps move the walker at most
        // ~40 tiles — the guaranteed range of a correct clamp.
        let mut world = stone_world_sized(512, 600);
        let flags = world.seeds;
        tile_runner(
            &mut world,
            &mut Rng(7),
            256,
            250,
            3.0,
            80,
            59,
            0.0,
            &TileRunnerOpts {
                rock_layer: 100.0,
                flags, ..TileRunnerOpts::default()
            },
        );
        let mud: Vec<(i32, i32)> = (0..world.width)
            .flat_map(|x| (0..world.height).map(move |y| (x, y)))
            .filter(|&(x, y)| world.tile(x, y).map_or(false, |t| t.kind == 59))
            .collect();
        assert!(!mud.is_empty(), "the walk placed mud");
        let min_y = mud.iter().map(|&(_, y)| y).min().unwrap();
        let max_y = mud.iter().map(|&(_, y)| y).max().unwrap();
        assert!(min_y >= 208, "half-tile drift down: {min_y}");
        assert!(max_y <= 292, "half-tile drift up: {max_y}");
    }

    // --- M5-SEED-1: the secret-seed arms -------------------------------------

    /// One runner call on an all-stone world: the tiles it painted (every
    /// touched tile carries the runner kind) plus the stream state it left
    /// behind — the two observables the secret-seed arms move.
    fn walk_once(
        kind: i32,
        flags: SeedFlags,
        seed: u64,
    ) -> (Vec<(i32, i32)>, crate::UnifiedRandom) {
        let mut world = stone_world();
        let mut rng = Rng(seed);
        tile_runner(
            &mut world,
            &mut rng,
            50,
            50,
            8.0,
            1,
            kind,
            200.0,
            &TileRunnerOpts {
                flags, ..TileRunnerOpts::default()
            },
        );
        let painted: Vec<(i32, i32)> = (0..world.width)
            .flat_map(|x| (0..world.height).map(move |y| (x, y)))
            .filter(|&(x, y)| world.tile(x, y).map_or(false, |t| t.kind == kind as u16))
            .collect();
        (painted, rng.0.clone())
    }

    /// M5-SEED-1 (a): the For The Worthy world is a *different* world — the
    /// `±120%` strength jitter and the `Next(3)` extra steps
    /// (`WorldGen.cs:77911-77915`) move both the painted disc and the draw
    /// ledger, on the same stream, for the same call.
    #[test]
    fn for_the_worthy_paints_a_different_world_than_the_classic() {
        for &seed in &[0x5EEDu64, 7, 42, 0x0CEA] {
            let (classic, classic_state) = walk_once(7, SeedFlags::none(), seed);
            let (worthy, worthy_state) =
                walk_once(7, SeedFlags::from(SeedFlags::FOR_THE_WORTHY), seed);
            assert!(!classic.is_empty(), "seed {seed} classic disc");
            assert_ne!(
                (classic, classic_state),
                (worthy.clone(), worthy_state),
                "seed {seed}: the FTW walk differs"
            );
        }
    }

    /// M5-SEED-1 (a): the `type != 57` gate — ash runners never take the
    /// for-the-worthy modifiers, so an ash walk is byte-identical across the
    /// two worlds (`WorldGen.cs:77911`).
    #[test]
    fn for_the_worthy_leaves_ash_runners_alone() {
        let (classic, classic_state) = walk_once(TILE_ASH as i32, SeedFlags::none(), 0x5EED);
        let (worthy, worthy_state) =
            walk_once(TILE_ASH as i32, SeedFlags::from(SeedFlags::FOR_THE_WORTHY), 0x5EED);
        assert_eq!(classic, worthy, "the ash disc is unchanged");
        assert_eq!(classic_state, worthy_state, "and so is the ledger");
    }

    /// M5-SEED-1 (a): the entry draws in the C# order — the `±120%` strength
    /// jitter, then `Next(3)` extra steps, *before* the two velocity draws and
    /// the `num3` lottery (`WorldGen.cs:77911-77948`). The sweep picks a stream
    /// whose steps bump is 0, so the walk is a single iteration and the replay
    /// below is the complete ledger.
    #[test]
    fn for_the_worthy_entry_draws_lead_the_csharp_ledger() {
        let seed = (1u64..=512)
            .find(|&s| {
                let mut probe = Rng(s);
                let jitter = probe.range(-80, 81);
                jitter >= 0 && probe.range(0, 3) == 0 // a positive disc, no steps bump
            })
            .expect("a stream with no for-the-worthy steps bump");
        let (painted, state) = walk_once(7, SeedFlags::from(SeedFlags::FOR_THE_WORTHY), seed);
        let mut replay = Rng(seed);
        let jitter = replay.range(-80, 81) as f64;
        let strength = 8.0 * (1.0 + jitter * 0.015);
        replay.range(0, 3); // the steps bump — 0 by the sweep
        replay.range(-10, 11); // vx
        replay.range(-10, 11); // vy
        replay.range(0, 4); // the num3 lottery (the else-if — not bees is off)
        // One iteration (`steps` stayed 1): `num = strength * (1 / 1)`.
        let half = strength * 0.5;
        let left = (50.0 - half) as i32;
        let right = (50.0 + half) as i32;
        for _ in left..right {
            for _ in (50.0 - half) as i32..(50.0 + half) as i32 {
                replay.range(-10, 11); // the 0.5-disc wobble
            }
        }
        // No ladder (`num < 50`), two drift draws.
        replay.range(-10, 11); // vx
        replay.range(-10, 11); // vy
        assert_eq!(state, replay.0, "FTW ledger for seed {seed}");
        let wobbles = ((right - left) * (right - left)) as usize;
        assert!(!painted.is_empty(), "the walk painted the disc");
        assert!(painted.len() <= wobbles, "the disc fits the ledger's rect");
    }

    /// M5-SEED-1 (b): the drunk world is a different world — the two entry
    /// jitters, the per-step teleport gate, the ladder gate and the extra X
    /// nudge (`WorldGen.cs:77902-77916`, `:77951-77955`, `:78131`,
    /// `:78216-78219`) all draw off the same stream.
    #[test]
    fn drunk_world_draws_differently_than_the_classic() {
        for &seed in &[0x5EEDu64, 7, 42, 0x0CEA] {
            let (classic, classic_state) = walk_once(7, SeedFlags::none(), seed);
            let (drunk, drunk_state) = walk_once(7, SeedFlags::from(SeedFlags::DRUNK), seed);
            assert!(!classic.is_empty(), "seed {seed} classic disc");
            assert_ne!(
                (classic, classic_state),
                (drunk, drunk_state),
                "seed {seed}: the drunk walk differs"
            );
        }
    }

    /// M5-SEED-1 (b): the drunk ledger, draw by draw — the `±80%` entry pair
    /// first, then the velocity pair, then the `num3` lottery (a drunk world
    /// takes the `else if`, since the not-the-bees gate is off), then per step
    /// the 1-in-30 teleport gate, the ladder gate, and the three X/Y drift
    /// draws (`:77951`, `:78131`, `:78215`, `:78218`, `:78230`).
    /// The seed sweep keeps `steps` at 1 after the truncating jitter and
    /// requires the teleport gate to miss, so the walk is a single iteration
    /// with no teleport draw or position shift.
    #[test]
    fn drunk_world_draws_the_csharp_ledger() {
        let seed = (1u64..=512)
            .find(|&s| {
                let mut probe = Rng(s);
                let strength_jitter = probe.range(-80, 81);
                if strength_jitter < 0 || probe.range(-80, 81) < 0 {
                    return false;
                }
                probe.range(-10, 11); // vx
                probe.range(-10, 11); // vy
                probe.range(0, 4); // the num3 lottery
                probe.range(0, 30) != 0 // the teleport gate misses this step
            })
            .expect("a stream whose drunk jitters keep the disc painted and miss the teleport gate");
        let (painted, state) = walk_once(7, SeedFlags::from(SeedFlags::DRUNK), seed);
        let mut replay = Rng(seed);
        let jitter = replay.range(-80, 81) as f64;
        let strength = 8.0 * (1.0 + jitter * 0.01);
        replay.range(-80, 81); // the steps jitter (>= 0: `steps` stays 1)
        replay.range(-10, 11); // vx
        replay.range(-10, 11); // vy
        replay.range(0, 4); // the num3 lottery
        // One iteration: the teleport gate draws on *every* drunk step; the
        // sweep guarantees it misses (`WorldGen.cs:77951`).
        assert_ne!(replay.range(0, 30), 0, "the teleport gate misses");
        let half = strength * 0.5;
        let left = (50.0 - half) as i32;
        let right = (50.0 + half) as i32;
        for _ in left..right {
            for _ in (50.0 - half) as i32..(50.0 + half) as i32 {
                replay.range(-10, 11); // the 0.5-disc wobble
            }
        }
        replay.range(0, 3); // the drunk ladder gate (drawn once per step)
        replay.range(-10, 11); // the X drift
        replay.range(-10, 11); // the drunk X nudge (`:78218`)
        replay.range(-10, 11); // the Y drift
        assert_eq!(state, replay.0, "drunk ledger for seed {seed}");
        let wobbles = ((right - left) * (right - left)) as usize;
        assert!(!painted.is_empty(), "the walk painted the disc");
        assert!(painted.len() <= wobbles, "the disc fits the ledger's rect");
    }

    /// M5-SEED-1 (b): the drunk teleport-hit branch (`WorldGen.cs:77951-77955`)
    /// — when the per-step `Next(30)` gate returns 0, C# spends two extra
    /// `Next(-100, 101)` draws and shifts the walker by `draw * 0.05` on each
    /// axis *before* the disc rect is computed. The replay below applies that
    /// shift to the centre, so the ledger only matches if the port draws and
    /// moves in the same order.
    #[test]
    fn drunk_world_teleport_hit_shifts_the_centre() {
        let seed = (1u64..=512)
            .find(|&s| {
                let mut probe = Rng(s);
                let strength_jitter = probe.range(-80, 81);
                if strength_jitter < 0 || probe.range(-80, 81) < 0 {
                    return false;
                }
                probe.range(-10, 11); // vx
                probe.range(-10, 11); // vy
                probe.range(0, 4); // the num3 lottery
                probe.range(0, 30) == 0 // the 1-in-30 teleport gate hits
            })
            .expect("a stream whose drunk teleport gate hits");
        let (_, state) = walk_once(7, SeedFlags::from(SeedFlags::DRUNK), seed);
        let mut replay = Rng(seed);
        let jitter = replay.range(-80, 81) as f64;
        let strength = 8.0 * (1.0 + jitter * 0.01);
        replay.range(-80, 81); // the steps jitter (>= 0: `steps` stays 1)
        replay.range(-10, 11); // vx
        replay.range(-10, 11); // vy
        replay.range(0, 4); // the num3 lottery
        assert_eq!(replay.range(0, 30), 0, "the teleport gate hits");
        let centre_x = 50.0 + replay.range(-100, 101) as f64 * 0.05;
        let centre_y = 50.0 + replay.range(-100, 101) as f64 * 0.05;
        let half = strength * 0.5;
        let left = (centre_x - half) as i32;
        let right = (centre_x + half) as i32;
        let top = (centre_y - half) as i32;
        let bottom = (centre_y + half) as i32;
        for _ in left..right {
            for _ in top..bottom {
                replay.range(-10, 11); // the 0.5-disc wobble
            }
        }
        replay.range(0, 3); // the drunk ladder gate (drawn once per step)
        replay.range(-10, 11); // the X drift
        replay.range(-10, 11); // the drunk X nudge (`:78218`)
        replay.range(-10, 11); // the Y drift
        assert_eq!(state, replay.0, "drunk teleport-hit ledger for seed {seed}");
    }

    /// M5-SEED-1 (b): the drunk ash skip (`WorldGen.cs:77994-77997`) — no ash
    /// candidate above `maxTilesY - 300` is ever touched in a drunk world,
    /// while a classic world paints the whole disc.
    #[test]
    fn drunk_world_skips_ash_above_the_hell_band() {
        let mut classic = stone_world_sized(200, 600);
        tile_runner(
            &mut classic,
            &mut Rng(0x5EED),
            50,
            200,
            8.0,
            1,
            TILE_ASH as i32,
            200.0,
            &TileRunnerOpts::default(),
        );
        let painted: Vec<(i32, i32)> = (0..classic.width)
            .flat_map(|x| (0..classic.height).map(move |y| (x, y)))
            .filter(|&(x, y)| classic.tile(x, y).map_or(false, |t| t.kind == TILE_ASH))
            .collect();
        assert!(!painted.is_empty(), "the classic ash walk paints");
        assert!(
            painted.iter().all(|&(_, y)| y < 300),
            "the disc sits above the hell band"
        );
        let mut drunk = stone_world_sized(200, 600);
        tile_runner(
            &mut drunk,
            &mut Rng(0x5EED),
            50,
            200,
            8.0,
            1,
            TILE_ASH as i32,
            200.0,
            &TileRunnerOpts {
                flags: SeedFlags::from(SeedFlags::DRUNK),
                ..TileRunnerOpts::default()
            },
        );
        let drunk_painted: Vec<(i32, i32)> = (0..drunk.width)
            .flat_map(|x| (0..drunk.height).map(move |y| (x, y)))
            .filter(|&(x, y)| drunk.tile(x, y).map_or(false, |t| t.kind == TILE_ASH))
            .collect();
        assert!(
            drunk_painted.is_empty(),
            "drunk skips every candidate above maxTilesY - 300: {:?}",
            drunk_painted.len()
        );
    }

    /// M5-SEED-1 (c): the not-the-bees + don't-starve lottery
    /// (`WorldGen.cs:77934-77938`) draws `Next(3)` first and, on a hit, skips
    /// the `Next(4)` below — the ledger is one draw shorter, not just
    /// differently assigned. The lottery is the *third* draw of a call: the
    /// two velocity draws precede it (`:77923-77924`).
    #[test]
    fn not_the_bees_and_dont_starve_lottery_skips_the_next_four() {
        let flags = SeedFlags::from(SeedFlags::NOT_THE_BEES | SeedFlags::DONT_STARVE);
        // A stream whose lottery draw is a hit: no `Next(4)` follows.
        let hit = (1u64..=64)
            .find(|&s| {
                let mut probe = Rng(s);
                probe.range(-10, 11); // vx
                probe.range(-10, 11); // vy
                probe.range(0, 3) == 0
            })
            .expect("a not-the-bees + don't-starve lottery hit");
        let mut world = stone_world();
        let mut runner = Rng(hit);
        tile_runner(
            &mut world,
            &mut runner,
            50,
            50,
            4.0,
            1,
            7,
            200.0,
            &TileRunnerOpts {
                flags, ..TileRunnerOpts::default()
            },
        );
        let mut replay = Rng(hit);
        replay.range(-10, 11); // vx
        replay.range(-10, 11); // vy
        replay.range(0, 3); // the lottery — a hit, so no `Next(4)` follows
        for _ in 0..16 {
            replay.range(-10, 11); // the 0.5-disc wobble
        }
        replay.range(-10, 11); // vx
        replay.range(-10, 11); // vy
        assert_eq!(runner.0, replay.0, "lottery-hit ledger for seed {hit}");
        // A stream whose lottery draw misses still falls through to the
        // `Next(4)` (the `else if` chains off the whole condition).
        let miss = (1u64..=64)
            .find(|&s| {
                let mut probe = Rng(s);
                probe.range(-10, 11);
                probe.range(-10, 11);
                probe.range(0, 3) != 0
            })
            .expect("a lottery miss");
        let (_, state) = walk_once(7, flags, miss);
        let mut replay = Rng(miss);
        replay.range(-10, 11); // vx
        replay.range(-10, 11); // vy
        replay.range(0, 3); // the lottery — a miss
        replay.range(0, 4); // the else-if draws anyway (`num3` stays 0)
        let half = 8.0 * 0.5;
        let left = (50.0 - half) as i32;
        let right = (50.0 + half) as i32;
        for _ in left..right {
            for _ in (50.0 - half) as i32..(50.0 + half) as i32 {
                replay.range(-10, 11);
            }
        }
        replay.range(-10, 11); // vx
        replay.range(-10, 11); // vy
        assert_eq!(state, replay.0, "lottery-miss ledger for seed {miss}");
    }

    /// M5-SEED-1 (c): the lottery's payoff — `num3 = 2` fills honey in the
    /// `type < 0` pool (`:78026` → `Tile.liquidType(2)`, `Tile.cs:226-228`),
    /// where a classic world fills water. The world is wider than the beach
    /// margin so the `:77988-77991` reset does not fire (it cancels `num3`
    /// inside ±430 columns of either edge — a 200-wide world is all beach).
    #[test]
    fn not_the_bees_and_dont_starve_fill_honey() {
        let hit = (1u64..=64)
            .find(|&s| {
                let mut probe = Rng(s);
                probe.range(-10, 11); // vx
                probe.range(-10, 11); // vy
                probe.range(0, 3) == 0
            })
            .expect("a not-the-bees + don't-starve lottery hit");
        let mut world = stone_world_sized(1200, 400);
        let flags = world.seeds;
        tile_runner(
            &mut world,
            &mut Rng(hit),
            600,
            200,
            4.0,
            1,
            -2,
            0.0,
            &TileRunnerOpts {
                flags: SeedFlags::from(SeedFlags::NOT_THE_BEES | SeedFlags::DONT_STARVE),
                water_line: 300.0,
                lava_line: 399.0,
                ..TileRunnerOpts::default()
            },
        );
        let filled = world.tile(600, 200).unwrap();
        assert_eq!(filled.liquid, 255, "the pool filled");
        assert_eq!(filled.liquid_kind(), LiquidKind::Honey, "num3 = 2 is honey");
    }

    // --- S1-A-7: the C#-differential parity proof (currently IGNORED) --------
    //
    // History: the port's worldgen drew xorshift64 where vanilla draws the
    // Knuth subtractive UnifiedRandom (research/35 deviation #5), so a full
    // world was NOT byte-comparable with a C#-generated one by design. What IS
    // provable is the ALGORITHM: feed the verbatim C# WorldGen.TileRunner the
    // PORT's stream and the two tile arrays must agree field-by-field. The C#
    // side is tools/WorldGenParityHarness (DIFF mode): it extracts TileRunner
    // verbatim from the decompile, replays the port's stream, and dumps the
    // post-runner tile array to assets/test/parity_tiles.bin. This test replays
    // the SAME scenario on the port and compares every tile + the final stream
    // state.
    //
    // A1-1 then moved the port onto the same Knuth UnifiedRandom, and the
    // harness DIFF mode was switched to the Knuth `new UnifiedRandom(42)`
    // stream (it now matches REAL), but the local `parity_tiles.bin` dump on
    // disk is still the retired xorshift64-era artifact: the test carries
    // `#[ignore]` until the dump is regenerated and the final-state `peek`
    // ledger re-pinned:
    //   python tools/WorldGenParityHarness/extract.py
    //   dotnet run --project tools/WorldGenParityHarness -- assets/test diff 42
    // (the run prints `peek=<i32>`; pin that as the final-state assert below).

    /// The S1-A-7 scenario seed: the C# DIFF harness constructs
    /// `new UnifiedRandom(42)` and the port seeds `Rng(42)` (both Knuth, A1-1).
    /// (The retired xorshift64 port-state `0xbdd732262feb6e95` is no longer
    /// used — the Knuth stream is seeded with the C# int seed 42.)
    const S1_A_7_PARITY_SEED: u64 = 42;

    /// The C# DIFF harness's post-runner tile dump (x-major, 11 bytes/tile:
    /// kind u16, wall u16, liquid u8, active u8, slope u8, halfbrick u8,
    /// lava u8, honey u8, shimmer u8).
    const S1_A_7_PARITY_TILES: &[u8] =
        include_bytes!("../../../../assets/test/parity_tiles.bin");

    /// Build the exact scenario world the C# DIFF harness builds: a 200×400
    /// all-active-stone grid plus the protection-zoo / liquid tiles, with the
    /// frame-important table booted the same way (kind 10 important).
    fn s1_a_7_scenario_world() -> World {
        let mut world = World::new("S1A7Parity".into(), 200, 400);
        super::super::pipeline::boot_statics(&mut world);
        // The C# harness parses Main.tileFrameImportant from Main.cs; kind 10
        // (door) is frame-important there. boot_statics does not set it, so set
        // it explicitly to match the C# guard (the only encountered kind whose
        // importance differs between the two boots).
        world.frame_important[10] = true;
        for i in 0..world.tiles.len() {
            let mut tile = Tile::default();
            tile.kind = 1; // stone
            tile.flags |= FLAG_ACTIVE;
            world.tiles[i] = tile;
        }
        let put = |world: &mut World, x: i32, y: i32, kind: u16| {
            let idx = world.index(x, y);
            world.tiles[idx].kind = kind;
            world.tiles[idx].flags |= FLAG_ACTIVE;
        };
        put(&mut world, 40, 100, 41);  // blue dungeon brick: generation-protected
        put(&mut world, 41, 100, 10);  // frame-important door: guard skips
        put(&mut world, 42, 100, 53);  // sand above the surface: protected
        put(&mut world, 43, 100, 396); // sandstone: yields to ore
        put(&mut world, 60, 250, 53);  // sand below the surface
        let liquid = |world: &mut World, x: i32, y: i32, amount: u8, lava: bool| {
            let idx = world.index(x, y);
            world.tiles[idx].liquid = amount;
            if lava {
                world.tiles[idx].flags |= FLAG_LIQUID_LAVA;
            }
        };
        liquid(&mut world, 100, 250, 255, true);
        liquid(&mut world, 101, 250, 128, false);
        liquid(&mut world, 150, 320, 255, false);
        world
    }

    #[test]
    #[ignore = "A1-1: parity_tiles.bin on disk is still the pre-A1-1 xorshift64 dump; re-run tools/WorldGenParityHarness (DIFF, Knuth seed 42) and re-pin the peek ledger (S1-A-7 follow-up)"]
    fn s1_a_7_the_tile_runner_matches_the_csharp_differential() {
        // A1-1 replaced the port's xorshift64 pass stream with the C# Knuth
        // UnifiedRandom and the harness DIFF mode now constructs the same
        // `new UnifiedRandom(42)` -> `Rng(42)` stream, so the scenario draws
        // the vanilla sequence. The `parity_tiles.bin` on disk is still the
        // dump generated from the retired xorshift64 stream, so the tile
        // comparison below is stale until the harness is re-run (`#[ignore]`).
        // The worldgen-RNG algorithm parity is proven independently by
        // `pipeline::tests::test_pass_rng_matches_the_csharp_knuth_unified_random`
        // (a Python reference of `UnifiedRandom.cs`).
        let mut world = s1_a_7_scenario_world();
        let mut rng = Rng(S1_A_7_PARITY_SEED);
        let flags = world.seeds;
        let surface = 150.0;

        // The six TileRunner calls, in the C# harness's order, with the GenVars
        // depth anchors folded into opts (the port's seam for the C# globals).
        tile_runner(&mut world, &mut rng, 100, 100, 60.0, 4, 7, surface,
            &TileRunnerOpts { flags, ..TileRunnerOpts::default() });
        tile_runner(&mut world, &mut rng, 50, 50, 4.0, 1, 7, surface,
            &TileRunnerOpts { flags, ..TileRunnerOpts::default() });
        tile_runner(&mut world, &mut rng, 100, 250, 4.0, 1, 59, surface,
            &TileRunnerOpts { flags, water_line: 245.0, ..TileRunnerOpts::default() });
        tile_runner(&mut world, &mut rng, 150, 320, 4.0, 1, -2, surface,
            &TileRunnerOpts { flags, water_line: 315.0, lava_line: 330.0, ..TileRunnerOpts::default() });
        tile_runner(&mut world, &mut rng, 160, 320, 4.0, 1, -1, surface,
            &TileRunnerOpts { flags, ..TileRunnerOpts::default() });
        tile_runner(&mut world, &mut rng, 50, 170, 4.0, 1, 7, surface,
            &TileRunnerOpts { flags, mud_wall: true, lava_line: 200.0, ..TileRunnerOpts::default() });

        // The final stream state must equal the C# DIFF harness's final ledger
        // (`peek=<i32>`, the next raw `UnifiedRandom.Peek()` difference). That
        // value must be re-pinned from the harness run on the Knuth stream —
        // the pending step behind `#[ignore]` above — and restored as
        // `assert_eq!(rng.peek(), S1_A_7_POST_SEED42_PEEK)`. Until then the
        // peek is computed but not asserted.
        let _ = rng.peek();

        // Field-by-field tile comparison against the C# dump (x-major).
        let dump = S1_A_7_PARITY_TILES;
        let w = i32::from_le_bytes([dump[0], dump[1], dump[2], dump[3]]);
        let h = i32::from_le_bytes([dump[4], dump[5], dump[6], dump[7]]);
        assert_eq!((w, h), (200, 400), "the dump dimensions");
        let mut off = 8usize;
        let mut mismatches = 0usize;
        for x in 0..w {
            for y in 0..h {
                let kind = u16::from_le_bytes([dump[off], dump[off + 1]]);
                let wall = u16::from_le_bytes([dump[off + 2], dump[off + 3]]);
                let liquid = dump[off + 4];
                let active = dump[off + 5] != 0;
                let slope = dump[off + 6];
                let halfbrick = dump[off + 7] != 0;
                let lava = dump[off + 8] != 0;
                let honey = dump[off + 9] != 0;
                let shimmer = dump[off + 10] != 0;
                off += 11;
                let t = world.tile(x, y).unwrap();
                let port_liquid_kind = t.liquid_kind();
                let ok = t.kind == kind
                    && t.wall == wall
                    && t.liquid == liquid
                    && t.active() == active
                    && t.slope() == slope
                    && t.half_brick() == halfbrick
                    && (port_liquid_kind == LiquidKind::Lava) == lava
                    && (port_liquid_kind == LiquidKind::Honey) == honey
                    && (port_liquid_kind == LiquidKind::Shimmer) == shimmer;
                if !ok {
                    mismatches += 1;
                    if mismatches <= 8 {
                        panic!(
                            "tile ({x},{y}) diverges: port kind={} wall={} liq={} act={} slope={} hb={} kind={:?} | C# kind={kind} wall={wall} liq={liquid} act={active} slope={slope} hb={halfbrick} lava={lava} honey={honey} shimmer={shimmer}",
                            t.kind, t.wall, t.liquid, t.active(), t.slope(), t.half_brick(), port_liquid_kind
                        );
                    }
                }
            }
        }
        assert_eq!(mismatches, 0, "{mismatches} tiles diverge from the C# differential");
        assert_eq!(off, dump.len(), "the dump was fully consumed");
    }
}
