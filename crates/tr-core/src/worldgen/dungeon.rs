//! The dungeon crawler — `DungeonCrawler.MakeDungeon` (`DungeonCrawler
//! .cs:351-529`) + `LegacyDungeonLayoutProvider` (`LayoutProviders/
//! LegacyDungeonLayoutProvider.cs:17-101`) + `LegacyDungeonHall.LegacyHall`
//! (`Halls/LegacyDungeonHall.cs:66-881`) + `LegacyDungeonRoom.LegacyRoom`
//! (`Rooms/LegacyDungeonRoom.cs:104-308`).
//!
//! The port's faithful slice: the setup rolls (`SetupDungeonGenVarVariables`
//! :54-213 — the color triple blue/green/pink with the brick tiles
//! 41/43/44, the walls 7/8/9, the cracked 481/482/483 and the glass walls
//! 90-98/1386-1384), the step count (`MakeDungeon` :378-381:
//! `maxTilesX / 60 + Next(0, num / 3)`), the layout loop (the roomDelay 5,
//! the `Next(3)` room/hall alternation, the double-hall depth), the hall
//! walk (the edge-turn logic at the ±X/`num6` bounds, the brick fill
//! rect :610-638, the interior carve at `num * ratio` :656-728 with the
//! ±21 tile) and the room (the `15*strength + Next(15)` diameter, the
//! slant vector, the outer brick + inner carve). The vanilla's
//! `GenerationProgress`, `ProtectionType`, the shape modifiers
//! (`ModShapes.All`/`TileRunner`-style) stay out of this slice — the pass
//! writes the brick/wall/carved grid directly, the way the port's other
//! worldgen passes do. The biome style tables (`dungeonGenerationStyles`:
//! snow/desert/hallow/crimson) live in `dungeon_styles.rs` (W4-c32, unwired
//! data tables + lookups).
//!
//! The pass replaces the retired shape-level corridor approximation:
//! it keeps the entrance tower, the shaft and the reach-to-rock-layer
//! contract the earlier pass established and adds the crawler walk with
//! the vanilla bounds.

use crate::tile::{Tile, FLAG_ACTIVE, FLAG_HALF_BRICK};
use crate::world::World;
use super::dungeon_room_content::CrackedSolidity;

/// The dungeon colour triple (`SetupDungeonGenVarVariables` :71-110):
/// the brick tiles 41/43/44, the walls 7/8/9, the cracked 481/482/483.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DungeonColor {
    Blue,
    Green,
    Pink,
}

impl DungeonColor {
    /// `SetupDungeonGenVarVariables` `:56-60` — the `genRand.Next(3)` roll with
    /// the remix pin: the draw always happens, then a remix world forces
    /// `crimson ? 2 : 0` (Pink / Blue) over it.
    pub fn roll(
        r: &mut impl FnMut(u32) -> u32,
        remix: bool,
        crimson: bool,
    ) -> DungeonColor {
        let rolled = r(3);
        let n = if remix {
            if crimson {
                2
            } else {
                0
            }
        } else {
            rolled
        };
        match n {
            1 => DungeonColor::Green,
            2 => DungeonColor::Pink,
            _ => DungeonColor::Blue,
        }
    }

    /// `genVars.brickTileType` (`BrickTileType`, :87-105).
    pub fn brick_tile(self) -> u16 {
        match self {
            DungeonColor::Blue => 41,
            DungeonColor::Green => 43,
            DungeonColor::Pink => 44,
        }
    }

    /// `genVars.brickWallType` (:87-105).
    pub fn brick_wall(self) -> u16 {
        match self {
            DungeonColor::Blue => 7,
            DungeonColor::Green => 8,
            DungeonColor::Pink => 9,
        }
    }

    /// `genVars.brickCrackedTileType` (:481/482/483).
    pub fn cracked_tile(self) -> u16 {
        match self {
            DungeonColor::Blue => 481,
            DungeonColor::Green => 482,
            DungeonColor::Pink => 483,
        }
    }

    /// `genVars.windowGlassWallType` (`DungeonCrawler.cs:68/78/88`).
    pub fn window_glass_wall(self) -> u16 {
        match self {
            DungeonColor::Blue => 91,
            DungeonColor::Green => 92,
            DungeonColor::Pink => 90,
        }
    }

    /// `genVars.windowClosedGlassWallType` (:69/79/89).
    pub fn window_closed_glass_wall(self) -> u16 {
        match self {
            DungeonColor::Blue => 96,
            DungeonColor::Green => 94,
            DungeonColor::Pink => 98,
        }
    }

    /// `genVars.windowEdgeWallType` (:70/80/90).
    pub fn window_edge_wall(self) -> u16 {
        match self {
            DungeonColor::Blue => 8,
            DungeonColor::Green => 9,
            DungeonColor::Pink => 7,
        }
    }

    /// `genVars.windowPlatformItemTypes` (:71/81/91) — the one-item array
    /// `GetCurrentDungeonStyle` copies (`DungeonGenerationStyles.cs:691`).
    pub fn window_platform_items(self) -> &'static [i32] {
        match self {
            DungeonColor::Blue => &[1386],
            DungeonColor::Green => &[1385],
            DungeonColor::Pink => &[1384],
        }
    }
}

/// `WorldGen.cs:11475/:11479` — the classic dungeon-column draw (the
/// `research_A2-A3-A9` D-6 note): a left dungeon draws
/// `Next(leftBeachEnd + dungeonBeachPadding, (int)(0.2 * maxTilesX))`, a
/// right dungeon `Next((int)(0.8 * maxTilesX), rightBeachStart -
/// dungeonBeachPadding)` with `dungeonBeachPadding = 50` (`GenVars.cs:208`).
///
/// Test-only oracle: the live draw is `reset_genvars` assigning
/// `gv.dungeon_location` from `dither_snake::roll_dungeon_location`
/// (`pipeline.rs`), which feeds the spans step's dungeon column. The helper
/// keeps the formula ported and tested rather than left as a prose note.
#[allow(dead_code)]
pub(crate) fn dungeon_location_draw(
    side_left: bool,
    width: i32,
    left_beach_end: i32,
    right_beach_start: i32,
    r: &mut impl FnMut(i32, i32) -> i32,
) -> i32 {
    // `GenVars.dungeonBeachPadding` (`GenVars.cs:208`).
    const DUNGEON_BEACH_PADDING: i32 = 50;
    if side_left {
        r(
            left_beach_end + DUNGEON_BEACH_PADDING,
            (width as f64 * 0.2) as i32,
        )
    } else {
        r(
            (width as f64 * 0.8) as i32,
            right_beach_start - DUNGEON_BEACH_PADDING,
        )
    }
}

/// `MakeDungeon` :374-377's entrance-strength rolls (the entrance hall's
/// width/height pairs), and :378-381's step count.
pub struct DungeonSetup {
    pub entrance_strength_x: i32,
    pub entrance_strength_y: i32,
    pub entrance_strength_x2: i32,
    pub entrance_strength_y2: i32,
    /// `maxSteps` (:381): `maxTilesX / 60` + `Next(0, num/3)`.
    pub steps: i32,
}

impl DungeonSetup {
    /// `MakeDungeon` :374-381: the four strength rolls, THEN the step count
    /// (`:374-377` before `:378-381` — the C# order the old port inverted).
    /// `r(lo, hi)` mirrors `genRand.Next(lo, hi)` = `[lo, hi)`.
    pub fn roll(r: &mut impl FnMut(u32, u32) -> u32, width: i32) -> Self {
        let entrance_strength_x = r(25, 30) as i32;
        let entrance_strength_y = r(20, 25) as i32;
        let entrance_strength_x2 = r(35, 50) as i32;
        let entrance_strength_y2 = r(10, 15) as i32;
        // `int num = Main.maxTilesX / 60; num = (int)((num + genRand.Next(0,
        // num / 3)) * dungeonStepScalar)` — the scalar is 1.0 here.
        let base = width / 60;
        let steps = base + r(0, (base / 3) as u32) as i32;
        DungeonSetup {
            entrance_strength_x,
            entrance_strength_y,
            entrance_strength_x2,
            entrance_strength_y2,
            steps,
        }
    }
}

/// `DungeonEntranceType` (`Entrances/DungeonEntranceType.cs`): the three
/// entrance styles `SetupDungeonGenVarVariables` rolls (`DungeonCrawler.cs:184-210`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DungeonEntranceType {
    Legacy,
    Dome,
    Tower,
}

/// `PreGenDungeonEntranceSettings` (`Entrances/PreGenDungeonEntranceSettings.cs`)
/// as `MakeDungeon_GetEntranceSettings(type, style, null)` builds it
/// (`DungeonCrawler.cs:827-864`): the type, the precalc flag, the buried/rough
/// offsets and the `RandomSeed = genRand.Next()` draw (`:863`).
#[derive(Clone, Copy, Debug)]
pub struct PreGenEntranceSettings {
    pub entrance_type: DungeonEntranceType,
    /// `PrecalculateEntrancePosition` — true for Dome/Tower (`:813`/`:819`).
    pub precalculate_position: bool,
    pub buried_entrance_y_offset: i32,
    pub buried_entrance_sand_dugout_y_offset: i32,
    pub rough_height: i32,
    pub random_seed: i32,
}

/// `DungeonCrawler.cs:184-210` — the entrance-type loop. Every iteration draws
/// the two `Next(3)` rolls (Dome on the first == 0, Tower on the second == 0);
/// a surface-in-space world rejects a Tower and retries (max 50 iterations).
/// `:210` then calls `MakeDungeon_GetEntranceSettings(..., null)`, whose
/// `:863` draws the pregen `RandomSeed`.
fn roll_entrance_type(r: &mut HallSeed, surface_is_in_space: bool) -> (DungeonEntranceType, i32) {
    let mut ty = DungeonEntranceType::Legacy;
    let mut flag = false;
    let mut tries = 50;
    while !flag {
        tries -= 1;
        if tries <= 0 {
            ty = DungeonEntranceType::Legacy;
            break;
        }
        ty = DungeonEntranceType::Legacy;
        if r.next(3) == 0 {
            ty = DungeonEntranceType::Dome;
        }
        if r.next(3) == 0 {
            ty = DungeonEntranceType::Tower;
        }
        flag = true;
        if surface_is_in_space && ty == DungeonEntranceType::Tower {
            flag = false;
        }
    }
    // `:210` → `:863` — the pregen `RandomSeed`.
    let seed = r.next_i32();
    (ty, seed)
}

/// `MakeDungeon_GetEntranceSettings(type, style, null)` `:827-864` — the
/// offsets per entrance type (`+30` is the dual-dungeon arm, `:801-804`).
fn pregen_entrance_settings(
    entrance_type: DungeonEntranceType,
    dual: bool,
    random_seed: i32,
) -> PreGenEntranceSettings {
    let mut num = 0;
    if dual {
        num += 30;
    }
    let (precalculate_position, buried_entrance_y_offset, rough_height) = match entrance_type {
        DungeonEntranceType::Legacy => (false, num, 40),
        DungeonEntranceType::Dome => (true, 20 + num, 55),
        DungeonEntranceType::Tower => (true, 20 + num, 120),
    };
    PreGenEntranceSettings {
        entrance_type,
        precalculate_position,
        buried_entrance_y_offset,
        buried_entrance_sand_dugout_y_offset: -num,
        rough_height,
        random_seed,
    }
}

/// The `SetupDungeonGenVarVariables` product (`DungeonCrawler.cs:54-213`): the
/// colour triple roll (+ the drunk wall re-roll) and the entrance-type loop
/// with its pregen `RandomSeed`. dungeon_2413: the C# runs this setup at the
/// head of the Dunes pass on `WorldGen.genRand` (`WorldGen.cs:11553`/`:11557`, before
/// the `Count` roll), NOT on the Dungeon pass stream — the four draws used to
/// live in [`generate_dungeon`], so the Dunes pass now rolls this once and
/// publishes it for the crawler to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DungeonGenVarSetup {
    /// `genVars.dungeonColor` (`DungeonCrawler.cs:56-91`).
    pub color: DungeonColor,
    /// `genVars.brickWallType` (`:56-108`) — the drunk re-roll wins.
    pub brick_wall: u16,
    /// `genVars.preGenDungeonEntranceSettings.EntranceType` (`:184-210`).
    pub entrance_type: DungeonEntranceType,
    /// `...RandomSeed` (`:863`).
    pub pregen_seed: i32,
}

impl DungeonGenVarSetup {
    /// The `SetupDungeonGenVarVariables` draws in C# order: the colour
    /// `Next(3)`, the drunk `Next(3)` re-roll (`:94-108`), the entrance-type
    /// loop's two `Next(3)` per iteration (`:184-210`) and the pregen
    /// `Next()` (`:863`). `r` is the Dunes pass stream (`WorldGen.genRand`);
    /// [`generate_dungeon_with_setup`] consumes the returned values instead of
    /// drawing them on its own stream.
    pub fn roll(
        r: &mut super::noise::PassRng,
        flags: crate::seeds::SeedFlags,
        crimson: bool,
        surface_is_in_space: bool,
    ) -> Self {
        // The colour + drunk wall draws (`:56-108`) ride the pass stream
        // directly. The entrance loop (`:184-210`) uses the `HallSeed` helper,
        // so hand the shared UnifiedRandom over and put it back at the end —
        // the caller's stream must continue exactly where the setup left it
        // (the Dunes pass reads the `Count` roll next).
        let (color, brick_wall) =
            super::dungeon_genvars::roll_dungeon_color(r, flags, crimson);
        let mut hall = HallSeed {
            state: std::mem::replace(&mut r.0, crate::UnifiedRandom::new(0)),
        };
        let (entrance_type, pregen_seed) = roll_entrance_type(&mut hall, surface_is_in_space);
        r.0 = hall.take_inner();
        DungeonGenVarSetup {
            color,
            brick_wall,
            entrance_type,
            pregen_seed,
        }
    }
}

/// The dungeon stream. The C# uses `WorldGen.genRand` for the setup/layout
/// and a fresh `new UnifiedRandom(RandomSeed)` per hall/room
/// (`LegacyDungeonHall.cs:66`, `LegacyDungeonRoom.cs:104`); the port's
/// `crate::UnifiedRandom` is the exact Knuth subtractive stream (A1-1), so
/// [`HallSeed`] is a thin wrapper that keeps the compact draw helpers used
/// across the dungeon modules while preserving the C# draw-for-draw
/// sequence (`Next(max)`, `Next(lo, hi)`, `NextDouble`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HallSeed {
    state: crate::UnifiedRandom,
}

impl HallSeed {
    /// `new UnifiedRandom((int)seed)`. `u64` keeps the existing test/fixture
    /// call sites; the low 32 bits are the C# `int` seed, exactly like
    /// `PassRng::from_seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            state: crate::UnifiedRandom::new(seed as u32 as i32),
        }
    }

    /// `new UnifiedRandom(seed)` from an `int` seed (`genRand.Next()`).
    pub fn from_i32(seed: i32) -> Self {
        Self {
            state: crate::UnifiedRandom::new(seed),
        }
    }

    /// Wrap the pass's own stream directly — `DungeonCrawler.cs:361`
    /// `UnifiedRandom genRand = WorldGen.genRand`. The dungeon is a vanilla
    /// `GenPass`, so `WorldGen.genRand` is the pass's fresh
    /// `UnifiedRandom(worldSeed)` (`WorldGenerator.cs:499`, `WorldGen.cs:4349`)
    /// continued through
    /// every setup / layout / entrance / feature draw. Do **not** bootstrap it
    /// from a single `Next()` word (`pipeline.rs`'s old
    /// `HallSeed::new(pass_rng().next_u32())`): that burned one u32 and then
    /// ran an unrelated stream (D1).
    pub fn from_pass(pass: super::noise::PassRng) -> Self {
        Self { state: pass.0 }
    }

    /// `UnifiedRandom.Next(max)`.
    pub fn next(&mut self, max: u32) -> u32 {
        self.state.next_max(max as i32) as u32
    }

    /// `UnifiedRandom.Next(lo, hi)` = `Next(hi - lo) + lo`.
    pub fn range(&mut self, lo: u32, hi: u32) -> u32 {
        self.state.next_range(lo as i32, hi as i32) as u32
    }

    /// `UnifiedRandom.Next(lo, hi)` for a signed band.
    pub fn range_i(&mut self, lo: i32, hi: i32) -> i32 {
        self.state.next_range(lo, hi)
    }

    /// `UnifiedRandom.Next()` — the raw `InternalSample` (the seed draw).
    pub fn next_i32(&mut self) -> i32 {
        self.state.next()
    }

    /// `UnifiedRandom.NextDouble()` (`UnifiedRandom.cs:143-146`).
    pub fn next_double(&mut self) -> f64 {
        self.state.next_double()
    }

    /// Swap the wrapped stream out (for helpers that take a `noise::Rng`).
    pub(crate) fn take_inner(&mut self) -> crate::UnifiedRandom {
        std::mem::replace(&mut self.state, crate::UnifiedRandom::new(0))
    }

    /// Swap the wrapped stream back.
    pub(crate) fn restore_inner(&mut self, inner: crate::UnifiedRandom) {
        self.state = inner;
    }

    /// `&mut` view of the wrapped stream (helpers that take
    /// `&mut UnifiedRandom`, e.g. `framing::reframe_walls_area_with_rng`).
    pub(crate) fn inner_mut(&mut self) -> &mut crate::UnifiedRandom {
        &mut self.state
    }
}

/// `LegacyDungeonHallSettings`/`LegacyDungeonRoomSettings`' scalars
/// (`DungeonData.cs:70-84`): every scalar is 1.0 and both interior/exterior
/// ratios are 0.5 for a default dungeon.
const HALL_STRENGTH_SCALAR: f64 = 1.0;
const HALL_STEP_SCALAR: f64 = 1.0;
const HALL_INTERIOR_TO_EXTERIOR_RATIO: f64 = 0.5;
const HALL_SLANT_VARIANT_SCALAR: f64 = 1.0;
const ROOM_STRENGTH_SCALAR: f64 = 1.0;
const ROOM_STEP_SCALAR: f64 = 1.0;
const ROOM_INTERIOR_TO_EXTERIOR_RATIO: f64 = 0.5;
const ROOM_SLANT_VARIANT_SCALAR: f64 = 1.0;
/// `LegacyDungeonRoom.cs:235-238` — the C# multiplies by `(double)0.8f`
/// (`0.800000011920929`), not the f64 literal `0.8`.
const ROOM_BRICK_BOX: f64 = 0.8f32 as f64;
/// `LegacyDungeonHall.cs:459/463` (and `:538/542`, `:557/561`, `:650/654`,
/// `:669/673`) — `(double)0.2f` = `0.20000000298023224`.
const HALL_SLANT: f64 = 0.2f32 as f64;
/// `Main.UnderworldLayer` (`Main.cs`) = `maxTilesY - 200`.
fn underworld_layer(max_y: i32) -> i32 {
    max_y - 200
}

/// One generated `LegacyDungeonRoom` (`Rooms/LegacyDungeonRoom.cs:104-308`):
/// the walk's start/end centres, the union of its inner/outer hitboxes, and
/// the strength. The feature passes (`TryGenerateChestInRoom`, the
/// `CalculatePlatformsAndDoors` edge scan) read these instead of a live
/// object list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DungeonRoomRecord {
    pub start: (i32, i32),
    pub end: (i32, i32),
    pub strength: i32,
    /// `InnerBounds` hitbox `(left, top, right, bottom)`.
    pub inner: (i32, i32, i32, i32),
    /// `OuterBounds` hitbox `(left, top, right, bottom)`.
    pub outer: (i32, i32, i32, i32),
    /// `settings.StyleData.Style` (`DungeonGenerationStyleData.Style`) — the
    /// per-room style id the dual-dungeon furniture pass reads for its
    /// `flag2 = style == 0` gate. The Legacy provider sets every room to
    /// the style-0 wrapper (`LegacyDungeonLayoutProvider.cs:34-43`); the
    /// dual provider's per-quad assignment is the crawler lane's.
    pub style: u8,
}

/// One generated `LegacyDungeonHall` (`Halls/LegacyDungeonHall.cs:66-881`).
#[derive(Clone, Debug, PartialEq)]
pub struct DungeonHallRecord {
    pub start: (f64, f64),
    pub end: (f64, f64),
    pub start_dir: (f64, f64),
    pub end_dir: (f64, f64),
    pub strength: i32,
    pub steps: i32,
    /// `Bounds` hitbox `(left, top, right, bottom)`.
    pub bounds: (i32, i32, i32, i32),
    /// `settings.StyleData.Style` — the per-hall style id (see
    /// [`DungeonRoomRecord::style`]).
    pub style: u8,
}

/// `DungeonDoorData` (`DungeonDoorData.cs:5-24`) as built by
/// `DungeonUtils.CalculatePlatformsAndDoorsOn*` for a classic dungeon: the
/// style resolver always lands on the style-0 wrapper (`DoorItemTypes` is an
/// empty array, so no style draw), and the door's `OverrideStyle` stays null.
#[derive(Clone, Copy, Debug)]
struct DungeonDoorRecord {
    x: i32,
    y: i32,
    direction: i32,
    skip_other_doors: bool,
    skip_space: bool,
    always_clear: bool,
    width_fluff: i32,
}

/// `DungeonPlatformData` (`DungeonPlatformData.cs:5-47`) for a classic
/// dungeon: `OverrideStyle = GetPlatformStyle(genRand) = -1` (the style-0
/// wrapper's `PlatformItemTypes` is empty, no draw), so the pass falls back
/// to the colour platform's `tileStyle`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DungeonPlatformRecord {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) in_hallway: bool,
    /// `DungeonPlatformData.OverrideHeightFluff` — 3 for the room-edge
    /// scan (`DungeonRoom.cs:161` passes `doorFluff: 3, platformFluff: 3`),
    /// `None`/5 for a hallway end (`DungeonGlobalPlatforms.cs:48-61` keeps
    /// the default `num3 = 5`), 0 for the Dome/Tower entrance records
    /// (`DomeDungeonEntrance.cs:226-240`, `:404-440`, `TowerDungeonEntrance.cs:235-250`).
    pub(crate) height_fluff: i32,
    /// `DungeonPlatformData.PlacePotsChance` — 0.25 for the entrance-hall
    /// shelf records (`LegacyEntranceDungeonHall.cs:330`), 0.33 for the
    /// Dome/Tower entrance records, 0 elsewhere. Drives `IsAShelf` and the
    /// `NextDouble() < chance -> GenerateDungeonPot` scatter
    /// (`DungeonGlobalPlatforms.cs:188-201`).
    pub(crate) place_pots_chance: f64,
    /// `DungeonPlatformData.ForcePlacement` (`DungeonPlatformData.cs:18`) —
    /// true for every Dome/Tower entrance record (`DomeDungeonEntrance.cs:227`,
    /// `:405`, `TowerDungeonEntrance.cs:236`, `:625`): skips the occupied /
    /// non-dungeon-tile wall check, the max-length check and the
    /// other-platforms / space checks (`DungeonGlobalPlatforms.cs:69-148`).
    pub(crate) force_placement: bool,
    /// `DungeonPlatformData.PlaceWaterCandlesChance` (`:30`). No port record
    /// sets it (Dome/Tower leave the default 0), kept for the branch order of
    /// `DungeonGlobalPlatforms.cs:194-216`.
    pub(crate) place_water_candles_chance: f64,
    /// `DungeonPlatformData.PlaceBooksChance` (`:24`) — 0.75 for the
    /// Dome/Tower entrance shelves.
    pub(crate) place_books_chance: f64,
    /// `DungeonPlatformData.PlacePotionBottlesChance` (`:32`) — 0.10 for the
    /// Dome/Tower entrance shelves.
    pub(crate) place_potion_bottles_chance: f64,
    /// `DungeonPlatformData.NoWaterbolt` (`:26`) — the Dome/Tower shelf
    /// records that pass it call `GenerateDungeonBook(x, y, waterbolt: false)`.
    pub(crate) no_waterbolt: bool,
}

impl DungeonPlatformRecord {
    /// A plain record with every Dome/Tower-only field at its C# default
    /// (`ForcePlacement = false`, all shelf chances 0, `NoWaterbolt = false`).
    pub(crate) fn simple(
        x: i32,
        y: i32,
        in_hallway: bool,
        height_fluff: i32,
        place_pots_chance: f64,
    ) -> Self {
        Self {
            x,
            y,
            in_hallway,
            height_fluff,
            place_pots_chance,
            force_placement: false,
            place_water_candles_chance: 0.0,
            place_books_chance: 0.0,
            place_potion_bottles_chance: 0.0,
            no_waterbolt: false,
        }
    }

    /// `DungeonPlatformData.IsAShelf` (`DungeonPlatformData.cs:36-46`).
    pub(crate) fn is_a_shelf(&self) -> bool {
        self.place_books_chance > 0.0
            || self.place_pots_chance > 0.0
            || self.place_water_candles_chance > 0.0
            || self.place_potion_bottles_chance > 0.0
    }
}

pub(crate) fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && y >= fluff && x < world.width - fluff && y < world.height - fluff
}

fn clamp_i(v: i32, lo: i32, hi: i32) -> i32 {
    v.max(lo).min(hi)
}

fn tile_mut_at(world: &mut World, x: i32, y: i32) -> &mut Tile {
    let i = world.index(x, y);
    &mut world.tiles[i]
}

/// `LegacyDungeonHall.cs:504` (`lastDungeonHall != zero2`, with
/// `zero2 = -candidate`, built at `:449-452`/`:473-475`): the
/// direction-selection loop accepts a candidate
/// unless it is the exact OPPOSITE of the previous hall's direction.
/// (Comparing with the previous direction itself would reject "keep
/// straight" — the pre-review bug.)
fn reversal_guard_accepts(candidate: (f64, f64), last_hall: (f64, f64)) -> bool {
    candidate != (-last_hall.0, -last_hall.1)
}

fn clamp_f(v: f64, lo: i32, hi: i32) -> i32 {
    (v as i32).max(lo).min(hi)
}

fn union_rect(
    acc: &mut Option<(i32, i32, i32, i32)>,
    (x0, y0, x1, y1): (i32, i32, i32, i32),
) {
    *acc = Some(match *acc {
        None => (x0, y0, x1, y1),
        Some((ax0, ay0, ax1, ay1)) => (
            ax0.min(x0),
            ay0.min(y0),
            ax1.max(x1),
            ay1.max(y1),
        ),
    });
}

/// `DungeonUtils.ChangeTileType` (`DungeonUtils.cs:1613-1626`).
pub(crate) fn change_tile_type(t: &mut Tile, kind: u16, reset: bool) {
    if reset {
        *t = Tile::default();
    }
    t.kind = kind;
    t.flags |= FLAG_ACTIVE;
    // `tile.Clear(TileDataType.Slope)` is `ClearSlope()`: `slope(0)` **and**
    // `halfBrick(false)` (`Tile.cs:130-134`, `DungeonUtils.cs:1584`). A
    // reset=false overwrite of a half-brick must drop the flag (D7).
    t.set_slope(0);
    t.flags &= !FLAG_HALF_BRICK;
}

/// `Tile.ClearSlope` (`Tile.cs:130-134`): `slope(0)` **and**
/// `halfBrick(false)`. `Clear(TileDataType.Slope)` at the door/platform
/// writes is this, not a bare `set_slope(0)` — a half-brick cell must lose
/// its flag (`DungeonGlobalDoors.cs:170,232,276,352,359`;
/// `DungeonGlobalPlatforms.cs:165,178`).
#[inline]
fn clear_slope(t: &mut Tile) {
    t.set_slope(0);
    t.flags &= !FLAG_HALF_BRICK;
}

/// `DungeonUtils.ChangeWallType` (`DungeonUtils.cs:1628-1639`).
pub(crate) fn change_wall_type(t: &mut Tile, wall: u16, reset: bool) {
    if reset {
        *t = Tile::default();
    }
    t.wall = wall;
}

/// The per-dungeon style context the hall/room place gates read
/// (`DungeonCrawler.cs:111-183`): the `dungeonGenerationStyles` list, the
/// augmented `isDungeonTile`/`isDungeonWall` membership sets and the dual
/// flag. Built once per `generate_dungeon_with_data_variables` call for the
/// dungeon being generated (`CurrentDungeon % 2` picks the quad).
struct DungeonPlaceCtx {
    styles: Vec<super::dungeon_room_content::RoomStyle>,
    sets: [super::dungeon_room_content::DungeonTileSets; 1],
    dual: bool,
}

impl DungeonPlaceCtx {
    fn build(world: &World, brick: u16, cracked: u16, wall: u16, current_dungeon: i32) -> Self {
        use super::dungeon_room_content as rc;
        let dual = world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
        let color = match brick {
            43 => DungeonColor::Green,
            44 => DungeonColor::Pink,
            _ => DungeonColor::Blue,
        };
        let style0 = rc::current_dungeon_style(
            brick,
            cracked,
            wall,
            color.window_glass_wall(),
            color.window_closed_glass_wall(),
            color.window_edge_wall(),
        );
        let styles: Vec<rc::RoomStyle> = if dual {
            // `:111-127` — `GenVars.CurrentDungeon % 2` picks the quad.
            if current_dungeon % 2 == 0 {
                let evil = if world.crimson { rc::CRIMSON } else { rc::CORRUPTION };
                vec![rc::CAVERN, evil, rc::JUNGLE, style0]
            } else {
                vec![rc::SNOW, rc::DESERT, rc::HALLOW, rc::TEMPLE]
            }
        } else {
            vec![style0]
        };
        let sets = [rc::DungeonTileSets::build(&styles, dual)];
        Self { styles, sets, dual }
    }
}

/// A06-0051: `DungeonCrawler.cs:111-127` — `genVars.dungeonGenerationStyles`
/// for the current dungeon: the single style-0 wrapper on classic, the quad
/// `[Cavern, evil, Jungle, style0]` for an even `CurrentDungeon` and
/// `[Snow, Desert, Hallow, Temple]` for an odd one (the second dual dungeon).
fn dungeon_generation_styles(
    dual: bool,
    crimson: bool,
    current_dungeon: i32,
    style0: super::dungeon_room_content::RoomStyle,
) -> Vec<super::dungeon_room_content::RoomStyle> {
    use super::dungeon_room_content as rc;
    if !dual {
        return vec![style0];
    }
    if current_dungeon % 2 == 0 {
        let evil = if crimson { rc::CRIMSON } else { rc::CORRUPTION };
        vec![rc::CAVERN, evil, rc::JUNGLE, style0]
    } else {
        vec![rc::SNOW, rc::DESERT, rc::HALLOW, rc::TEMPLE]
    }
}

/// `DungeonUtils.GetTierForDungeonTile` (`DungeonUtils.cs:2015-2062`): the
/// classic arm is `(type > 0 && Main.tileDungeon[type]) ? 1 : -1`; the dual
/// arm walks `dungeonGenerationStyles` and returns the per-style-index tiers.
fn tier_for_dungeon_tile(
    styles: &[super::dungeon_room_content::RoomStyle],
    dual: bool,
    tile_type: u16,
    gen_style_id: i32,
    include_cracked: bool,
    include_extras: bool,
) -> f64 {
    use super::dungeon_room_content::{
        tile_is_in_style, BEEHIVE, CRYSTAL, LIVING_MAHOGANY, LIVING_WOOD, SHIMMER, SPIDER,
    };
    if dual {
        for (i, s) in styles.iter().enumerate() {
            let i = i as f64;
            if s.style == 1 && tile_is_in_style(&SPIDER, tile_type, include_cracked, include_extras) {
                return i + 0.25;
            }
            if s.style == 1
                && (gen_style_id == -1 || gen_style_id == 13)
                && tile_is_in_style(&LIVING_WOOD, tile_type, include_cracked, include_extras)
            {
                return i + 0.5;
            }
            if s.style == 1 && tile_is_in_style(&SHIMMER, tile_type, include_cracked, include_extras) {
                return i + 0.75;
            }
            if s.style == 8
                && (gen_style_id == -1 || gen_style_id == 14)
                && tile_is_in_style(&LIVING_MAHOGANY, tile_type, include_cracked, include_extras)
            {
                return i + 0.33;
            }
            if s.style == 8 && tile_is_in_style(&BEEHIVE, tile_type, include_cracked, include_extras) {
                return i + 0.66;
            }
            if s.style == 6 && tile_is_in_style(&CRYSTAL, tile_type, include_cracked, include_extras) {
                return i + 0.5;
            }
            if s.style == 0 && super::dungeon_features::is_dungeon_tile(tile_type) {
                return i;
            }
            // `dungeonGenerationStyleData.TileIsInStyle(tileType)`: default
            // `includeCracked: true, includeExtras: false`.
            if tile_is_in_style(s, tile_type, true, false) {
                return i;
            }
        }
        if super::dungeon_features::is_dungeon_tile(tile_type) {
            return -0.5;
        }
        return -1.0;
    }
    if tile_type > 0 && super::dungeon_features::is_dungeon_tile(tile_type) {
        1.0
    } else {
        -1.0
    }
}

/// `DungeonUtils.GetTierForDungeonWall` (`DungeonUtils.cs:2064-2111`): the
/// classic arm is `(wall > 0 && Main.wallDungeon[wall]) ? 1 : -1`; the dual
/// arm walks `dungeonGenerationStyles` with the per-style-index tiers.
fn tier_for_dungeon_wall(
    styles: &[super::dungeon_room_content::RoomStyle],
    dual: bool,
    wall_type: u16,
    gen_style_id: i32,
    include_windows: bool,
    include_extras: bool,
) -> f64 {
    use super::dungeon_room_content::{
        wall_is_in_style, BEEHIVE, CRYSTAL, LIVING_MAHOGANY, LIVING_WOOD, SHIMMER, SPIDER,
    };
    if dual {
        for (i, s) in styles.iter().enumerate() {
            let i = i as f64;
            if s.style == 1 && wall_is_in_style(&SPIDER, wall_type, include_windows, include_extras) {
                return i + 0.25;
            }
            if s.style == 1
                && (gen_style_id == -1 || gen_style_id == 13)
                && wall_is_in_style(&LIVING_WOOD, wall_type, include_windows, include_extras)
            {
                return i + 0.5;
            }
            if s.style == 1 && wall_is_in_style(&SHIMMER, wall_type, include_windows, include_extras) {
                return i + 0.75;
            }
            if s.style == 8
                && (gen_style_id == -1 || gen_style_id == 14)
                && wall_is_in_style(&LIVING_MAHOGANY, wall_type, include_windows, include_extras)
            {
                return i + 0.33;
            }
            if s.style == 8 && wall_is_in_style(&BEEHIVE, wall_type, include_windows, include_extras) {
                return i + 0.66;
            }
            if s.style == 6 && wall_is_in_style(&CRYSTAL, wall_type, include_windows, include_extras) {
                return i + 0.5;
            }
            if s.style == 0 && super::dungeon_features::is_dungeon_wall(wall_type) {
                return i;
            }
            // `dungeonGenerationStyleData.WallIsInStyle(wallType)`: default
            // `includeWindows: false, includeExtras: false`.
            if wall_is_in_style(s, wall_type, false, false) {
                return i;
            }
        }
        if super::dungeon_features::is_dungeon_wall(wall_type) {
            return -0.5;
        }
        return -1.0;
    }
    if wall_type > 0 && super::dungeon_features::is_dungeon_wall(wall_type) {
        1.0
    } else {
        -1.0
    }
}

/// `DungeonHall.CanPlaceTileAt` (`Halls/DungeonHall.cs:217-236`): the cell's
/// wall gate (`IsConsideredDungeonWall` over the current dungeon's augmented
/// set) plus `IsHigherOrEqualTieredDungeonTile(cur, brick, -1, style)`.
fn hall_can_place_tile(ctx: &DungeonPlaceCtx, world: &World, x: i32, y: i32, brick: u16, cracked: u16) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if super::dungeon_room_content::is_considered_dungeon_wall(&ctx.sets, 0, t.wall, false) {
        if t.active() {
            // `IsHigherOrEqualTieredDungeonTile(data, tile.type, brick, -1, 0)`.
            let cur = tier_for_dungeon_tile(&ctx.styles, ctx.dual, t.kind, -1, false, false);
            let new = tier_for_dungeon_tile(&ctx.styles, ctx.dual, brick, 0, false, false);
            if !(cur >= new) {
                return t.kind != cracked;
            }
            return false;
        }
        return false;
    }
    true
}

/// `DungeonRoom.CanPlaceTileAt` (`Rooms/DungeonRoom.cs:365-372`): the cell's
/// wall gate — `IsHigherOrEqualTieredDungeonWall(cur, wall, style, style,
/// includeWindows: false, includeExtras: true)`.
fn room_can_place_tile(ctx: &DungeonPlaceCtx, t: &Tile, wall: u16) -> bool {
    if t.wall == 350 {
        return false;
    }
    let cur = tier_for_dungeon_wall(&ctx.styles, ctx.dual, t.wall, 0, false, true);
    let new = tier_for_dungeon_wall(&ctx.styles, ctx.dual, wall, 0, false, true);
    !(cur >= new)
}

/// `DungeonRoom.CanRemoveTileAt` (`Rooms/DungeonRoom.cs:374-381`).
fn room_can_remove_tile(t: &Tile) -> bool {
    t.wall != 350
}

/// `DungeonHall.CanRemoveTileAt` (`Halls/DungeonHall.cs:238-249`): an inactive
/// cell always passes; an active one is refused only when it already carries
/// the dual dungeon's cracked brick. The room's wall-350 test
/// (`Rooms/DungeonRoom.cs:365-372/:374-381`) is a different virtual and stays
/// in [`room_can_remove_tile`].
fn hall_can_remove_tile(t: &Tile, cracked: u16, dual: bool) -> bool {
    if !t.active() {
        return true;
    }
    !(dual && t.kind == cracked)
}

/// `LegacyDungeonRoom.LegacyRoom` (`Rooms/LegacyDungeonRoom.cs:104-308`): the
/// walk that paints the room. `num4 = (int)(10 * roomStepScalar) + Next(10)`
/// steps (`:204`), an `0.8 * diameter + 5` brick box and an inner
/// `diameter * ratio` carve per step, `Next(-10, 11)` on both slant axes
/// each step (`:299-300`), closing on the final centre. `starting` is the
/// `StartingRoom` arm (strength and step scalar both forced to 1.0).
#[allow(clippy::too_many_arguments)]
fn generate_room(
    world: &mut World,
    ctx: &DungeonPlaceCtx,
    cx: i32,
    cy: i32,
    strength: f64,
    starting: bool,
    brick: u16,
    cracked: u16,
    wall: u16,
    r: &mut HallSeed,
) -> DungeonRoomRecord {
    let strength_scalar = if starting { 1.0 } else { strength };
    let diameter = (15.0 * strength_scalar) as i32 + r.next(15) as i32;
    // `:177-190` — the ±1.0 slant vector.
    let mut slant_x = (r.range_i(-10, 11) as f32 * 0.1f32) as f64 * ROOM_SLANT_VARIANT_SCALAR;
    let mut slant_y = (r.range_i(-10, 11) as f32 * 0.1f32) as f64 * ROOM_SLANT_VARIANT_SCALAR;
    if slant_x == 0.0 && slant_y == 0.0 {
        if r.next(2) == 0 {
            slant_x = if r.next(2) != 0 { 1.0 } else { -1.0 };
        } else {
            slant_y = if r.next(2) != 0 { 1.0 } else { -1.0 };
        }
    }
    let start_center = (cx as f64, cy as f64 - diameter as f64 / 2.0);
    let mut center = start_center;
    let step_scalar = if starting { 1.0 } else { ROOM_STEP_SCALAR };
    let mut steps = (10.0 * step_scalar) as i32 + r.next(10) as i32;
    let ratio = ROOM_INTERIOR_TO_EXTERIOR_RATIO;
    let mut outer: Option<(i32, i32, i32, i32)> = None;
    let mut inner: Option<(i32, i32, i32, i32)> = None;
    while steps > 0 {
        steps -= 1;
        // `:235-238` — the brick box corners.
        let x0 = clamp_f(center.0 - diameter as f64 * ROOM_BRICK_BOX - 5.0, 0, world.width - 1);
        let x1 = clamp_f(center.0 + diameter as f64 * ROOM_BRICK_BOX + 5.0, 0, world.width - 1);
        let y0 = clamp_f(center.1 - diameter as f64 * ROOM_BRICK_BOX - 5.0, 0, world.height - 1);
        let y1 = clamp_f(center.1 + diameter as f64 * ROOM_BRICK_BOX + 5.0, 0, world.height - 1);
        union_rect(&mut outer, (x0, y0, x1 - 1, y1 - 1));
        // `:245-248` — the interior rect.
        let ix0 = clamp_f(center.0 - diameter as f64 * ratio, 0, world.width - 1);
        let ix1 = clamp_f(center.0 + diameter as f64 * ratio, 0, world.width - 1);
        let iy0 = clamp_f(center.1 - diameter as f64 * ratio, 0, world.height - 1);
        let iy1 = clamp_f(center.1 + diameter as f64 * ratio, 0, world.height - 1);
        union_rect(&mut inner, (ix0, iy0, ix1 - 1, iy1 - 1));
        // `:250-270` — the brick shell (`k < num8`, `l < num10`).
        for k in x0..x1 {
            for l in y0..y1 {
                if !in_world(world, k, l, 0) {
                    continue;
                }
                let reset = k >= x0 + 1 && k < x1 - 1 && l >= y0 + 1 && l < y1 - 1;
                let can = {
                    let t = &world.tiles[world.index(k, l)];
                    room_can_place_tile(ctx, t, wall)
                };
                // `LegacyDungeonRoom.cs:263` — the liquid is cleared on EVERY
                // shell cell before the place gate.
                tile_mut_at(world, k, l).liquid = 0;
                if can {
                    change_tile_type(tile_mut_at(world, k, l), brick, reset);
                }
            }
        }
        // `:271-283` — the wall fill inside the shell.
        for m in (x0 + 1)..(x1 - 1) {
            for n in (y0 + 1)..(y1 - 1) {
                if !in_world(world, m, n, 0) {
                    continue;
                }
                let t = &world.tiles[world.index(m, n)];
                if room_can_remove_tile(t) {
                    change_wall_type(tile_mut_at(world, m, n), wall, false);
                }
            }
        }
        // `:288-297` — the inner carve (clear + wall) over the interior rect.
        for num15 in ix0..ix1 {
            for num16 in iy0..iy1 {
                if !in_world(world, num15, num16, 0) {
                    continue;
                }
                change_wall_type(tile_mut_at(world, num15, num16), wall, true);
            }
        }
        center.0 += slant_x;
        center.1 += slant_y;
        // `:299-300` — the per-step slant jitter (clamped to ±1).
        slant_x = (slant_x
            + (r.range_i(-10, 11) as f32 * 0.05f32) as f64 * ROOM_SLANT_VARIANT_SCALAR)
            .max(-1.0)
            .min(1.0);
        slant_y = (slant_y
            + (r.range_i(-10, 11) as f32 * 0.05f32) as f64 * ROOM_SLANT_VARIANT_SCALAR)
            .max(-1.0)
            .min(1.0);
    }
    let start = (start_center.0 as i32, start_center.1 as i32);
    let end = (center.0 as i32, center.1 as i32);
    let fallback = (start.0, start.1, start.0, start.1);
    DungeonRoomRecord {
        start,
        end,
        strength: diameter,
        inner: inner.unwrap_or(fallback),
        outer: outer.unwrap_or(fallback),
        // `LegacyDungeonLayoutProvider.cs:34-43` — every Legacy room is
        // built with `StyleData = data.genVars.dungeonStyle` (style 0).
        style: 0,
    }
}

/// `LegacyDungeonHall.LegacyHall` (`Halls/LegacyDungeonHall.cs:66-881`) for
/// the generating, un-overridden arm the layout uses. Draws the width/steps,
/// the cracked chance BEFORE the `Next(5)` shape variant (`:209-212`), the
/// direction-selection loop (the four directional dungeon-wall scans), the
/// world-bound override, then the step walk with the four independent edge
/// jitters and the `num*ratio` interior carve. Returns the record and the
/// final position (the C# writes it back to `generatingDungeonPositionX/Y`).
#[allow(clippy::too_many_arguments)]
fn generate_hall(
    world: &mut World,
    ctx: &DungeonPlaceCtx,
    from_x: i32,
    from_y: i32,
    brick: u16,
    cracked: u16,
    wall: u16,
    max_y: i32,
    r: &mut HallSeed,
    last_hall: &mut (f64, f64),
) -> (DungeonHallRecord, (f64, f64)) {
    // `:202-207` — width and steps.
    let mut width = (4.0 * HALL_STRENGTH_SCALAR) as i32 + r.next(2) as i32;
    let mut num3 = (35.0 * HALL_STEP_SCALAR) as i32 + r.next(45) as i32;
    // `:209-212` — the cracked-brick roll BEFORE the wide-short variant.
    let cracked_flag = super::dungeon_room_content::roll_cracked_brick(
        r,
        super::dungeon_room_content::CRACKED_BRICK_CHANCE,
    );
    // `:218-233` — the wide-short variant (ForceHorizontal off).
    if r.next(5) == 0 {
        width *= 2;
        num3 /= 2;
    }
    // `:225-232` — `SecretSeed.errorWorld`: two independent `Next(2)` draws,
    // doubling the width then the step count. They sit AFTER the `Next(5)`
    // variant, so skipping them shifted every later hall draw.
    let error_world = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::ERROR_WORLD);
    if error_world {
        if r.next(2) == 0 {
            width *= 2;
        }
        if r.next(2) == 0 {
            num3 *= 2;
        }
    }
    // `:243-244`.
    let steps_saved = num3;
    let width_saved = width;
    let dual = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    let mut vx = from_x as f64;
    let mut vy = from_y as f64;
    let mut dirx = 0.0;
    let mut diry = 0.0;
    let mut dx = 0.0;
    let mut dy = 0.0;
    let mut num2 = 1i32;
    let mut zigzag = false;
    let num6 = underworld_layer(max_y) - 100;
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    // The direction-selection loop (`:277-440`). The override arm never
    // runs (the layout passes x/y and the layout provider does not
    // precalculate the entrance for a classic world).
    let mut flag4 = false;
    let mut flag5 = true;
    let mut guard = 0;
    while !flag4 && guard < 4096 {
        guard += 1;
        let mut flag6 = false;
        if flag5 {
            let mut flag7 = true;
            let mut flag8 = true;
            let mut flag9 = true;
            let mut flag10 = true;
            let mut flag11 = false;
            let num7 = num3;
            let mut flag12 = false;
            let mut k = from_y;
            while k > from_y - num7 {
                if !in_world(world, from_x, k, 50) {
                    flag7 = false;
                    break;
                }
                if super::dungeon_room_content::is_considered_dungeon_wall(&ctx.sets, 0, world.tiles[world.index(from_x, k)].wall, false) {
                    if flag12 {
                        flag7 = false;
                        break;
                    }
                } else {
                    flag12 = true;
                }
                k -= 1;
            }
            flag12 = false;
            let mut k = from_y;
            while k < from_y + num7 {
                if !in_world(world, from_x, k, 50) {
                    flag8 = false;
                    break;
                }
                if k >= num6 {
                    flag11 = true;
                    flag8 = false;
                    break;
                }
                if super::dungeon_room_content::is_considered_dungeon_wall(&ctx.sets, 0, world.tiles[world.index(from_x, k)].wall, false) {
                    if flag12 {
                        flag8 = false;
                        break;
                    }
                } else {
                    flag12 = true;
                }
                k += 1;
            }
            flag12 = false;
            let mut k = from_x;
            while k > from_x - num7 {
                if !in_world(world, k, from_y, 50) {
                    flag9 = false;
                    break;
                }
                if super::dungeon_room_content::is_considered_dungeon_wall(&ctx.sets, 0, world.tiles[world.index(k, from_y)].wall, false) {
                    if flag12 {
                        flag9 = false;
                        break;
                    }
                } else {
                    flag12 = true;
                }
                k -= 1;
            }
            flag12 = false;
            let mut k = from_x;
            while k < from_x + num7 {
                if !in_world(world, k, from_y, 50) {
                    flag10 = false;
                    break;
                }
                if super::dungeon_room_content::is_considered_dungeon_wall(&ctx.sets, 0, world.tiles[world.index(k, from_y)].wall, false) {
                    if flag12 {
                        flag10 = false;
                        break;
                    }
                } else {
                    flag12 = true;
                }
                k += 1;
            }
            if !flag9 && !flag10 && !flag7 && !flag8 {
                num2 = if r.next(2) != 0 { 1 } else { -1 };
                if r.next(2) == 0 {
                    flag6 = true;
                }
                // `(num2 == 1 && !flag6) & flag11`.
                if ((num2 == 1) && !flag6) && flag11 {
                    num2 = if r.next(2) == 0 { 1 } else { -1 };
                    flag6 = true;
                }
            } else {
                let mut num10 = 0i32;
                let mut num11 = 100;
                loop {
                    num11 -= 1;
                    if num11 <= 0 {
                        num10 = 0;
                        break;
                    }
                    num10 = r.next(4) as i32;
                    if (num10 == 1) && flag11 {
                        num10 = if r.next(2) == 0 { 2 } else { 3 };
                    }
                    let ok = ((num10 == 0) && flag7)
                        || ((num10 == 1) && flag8)
                        || ((num10 == 2) && flag9)
                        || ((num10 == 3) && flag10);
                    if ok {
                        break;
                    }
                }
                match num10 {
                    0 => num2 = -1,
                    1 => num2 = 1,
                    _ => {
                        flag6 = true;
                        num2 = if num10 != 2 { 1 } else { -1 };
                    }
                }
            }
        } else {
            // `:429-439`.
            num2 = if r.next(2) != 0 { 1 } else { -1 };
            if r.next(2) == 0 {
                flag6 = true;
            }
            if num2 == 1 && from_y + num3 >= num6 {
                num2 = if r.next(2) != 0 { 1 } else { -1 };
                flag6 = true;
            }
        }
        flag5 = false;
        if flag6 {
            diry = 0.0;
            dirx = num2 as f64;
            dx = num2 as f64;
            dy = 0.0;
            if r.next(3) == 0 {
                dy = if r.next(2) == 0 {
                    -HALL_SLANT * HALL_SLANT_VARIANT_SCALAR
                } else {
                    HALL_SLANT * HALL_SLANT_VARIANT_SCALAR
                };
            }
        } else {
            width += 1;
            diry = num2 as f64;
            dirx = 0.0;
            dx = 0.0;
            dy = num2 as f64;
            if super::dungeon_room_content::ZIGZAG_CHANCE > 0.0
                && r.next_double() <= super::dungeon_room_content::ZIGZAG_CHANCE
            {
                zigzag = true;
                dx = if r.next(2) == 0 {
                    r.range(10, 20) as f64 * 0.1 * HALL_SLANT_VARIANT_SCALAR
                } else {
                    -(r.range(10, 20) as f64) * 0.1 * HALL_SLANT_VARIANT_SCALAR
                };
            } else if r.next(2) == 0 {
                dx = if r.next(2) == 0 {
                    r.range(20, 40) as f64 * 0.01 * HALL_SLANT_VARIANT_SCALAR
                } else {
                    -(r.range(20, 40) as f64) * 0.01 * HALL_SLANT_VARIANT_SCALAR
                };
            } else {
                num3 /= 2;
            }
        }
        // `:504` — reject an immediate reversal:
        // C# compares `lastDungeonHall != zero2` where `zero2 = -vector2D2`
        // (the candidate's OPPOSITE). The old port compared against
        // `last_hall` itself, so it rejected "keep straight" instead.
        if reversal_guard_accepts((dirx, diry), *last_hall) {
            flag4 = true;
        }
    }
    // `:510-524` — the region flags.
    let flag13 = if remix {
        vy < world.world_surface + 100.0
    } else {
        vy < world.rock_layer + 100.0
    };
    let half = (world.width / 2) as f64;
    // `:511-517` — `SecretSeed.errorWorld` narrows the region bands to 0.4f/0.6f
    // (the product is computed in f32 like C# and then widened to f64).
    let (band_lo, band_hi) = if error_world {
        (0.4f32, 0.6f32)
    } else {
        (0.25f32, 0.75f32)
    };
    let band_lo = (world.width as f32 * band_lo) as f64;
    let band_hi = (world.width as f32 * band_hi) as f64;
    let flag14 = vx < half && vx > band_lo;
    let flag15 = vx > half && vx < band_hi;
    // `:525-678` — the world-bound / region override.
    if vx > (world.width - 200) as f64 {
        num2 = -1;
        dirx = num2 as f64;
        diry = 0.0;
        dx = num2 as f64;
        dy = 0.0;
        if r.next(3) == 0 {
            dy = if r.next(2) == 0 {
                -HALL_SLANT * HALL_SLANT_VARIANT_SCALAR
            } else {
                HALL_SLANT * HALL_SLANT_VARIANT_SCALAR
            };
        }
    } else if vx < 200.0 {
        num2 = 1;
        dirx = num2 as f64;
        diry = 0.0;
        dx = num2 as f64;
        dy = 0.0;
        if r.next(3) == 0 {
            dy = if r.next(2) == 0 {
                -HALL_SLANT * HALL_SLANT_VARIANT_SCALAR
            } else {
                HALL_SLANT * HALL_SLANT_VARIANT_SCALAR
            };
        }
    } else if vy >= num6 as f64 {
        num2 = -1;
        width += 1;
        dirx = 0.0;
        diry = num2 as f64;
        dx = 0.0;
        dy = num2 as f64;
        if r.next(2) == 0 {
            dx = if r.next(2) == 0 {
                (r.range(20, 50) as f32 * 0.01f32) as f64 * HALL_SLANT_VARIANT_SCALAR
            } else {
                (-(r.range(20, 50) as f32) * 0.01f32) as f64 * HALL_SLANT_VARIANT_SCALAR
            };
        }
    } else if vy < 200.0 {
        num2 = 1;
        width += 1;
        dirx = 0.0;
        diry = num2 as f64;
        dx = 0.0;
        dy = num2 as f64;
        if r.next(2) == 0 {
            dx = if r.next(2) == 0 {
                (r.range(20, 50) as f32 * 0.01f32) as f64 * HALL_SLANT_VARIANT_SCALAR
            } else {
                (-(r.range(20, 50) as f32) * 0.01f32) as f64 * HALL_SLANT_VARIANT_SCALAR
            };
        }
    } else if flag13 {
        num2 = 1;
        width += 1;
        dirx = 0.0;
        diry = num2 as f64;
        dx = 0.0;
        dy = num2 as f64;
        if super::dungeon_room_content::ZIGZAG_CHANCE > 0.0
            && r.next_double() <= super::dungeon_room_content::ZIGZAG_CHANCE
        {
            zigzag = true;
            dx = if r.next(2) == 0 {
                r.range(10, 20) as f64 * 0.1 * HALL_SLANT_VARIANT_SCALAR
            } else {
                -(r.range(10, 20) as f64) * 0.1 * HALL_SLANT_VARIANT_SCALAR
            };
        } else if r.next(2) == 0 {
            // `:627-637` — the source's inner `Next(2)` is consumed and both
            // its arms add (the decompiled sign bug kept verbatim).
            let _ = r.next(2);
            dx = r.range(20, 50) as f64 * 0.01 * HALL_SLANT_VARIANT_SCALAR;
        }
    } else if flag14 {
        num2 = -1;
        dirx = num2 as f64;
        diry = 0.0;
        dx = num2 as f64;
        dy = 0.0;
        if r.next(3) == 0 {
            dy = if r.next(2) == 0 {
                -HALL_SLANT * HALL_SLANT_VARIANT_SCALAR
            } else {
                HALL_SLANT * HALL_SLANT_VARIANT_SCALAR
            };
        }
    } else if flag15 {
        num2 = 1;
        dirx = num2 as f64;
        diry = 0.0;
        dx = num2 as f64;
        dy = 0.0;
        if r.next(3) == 0 {
            dy = if r.next(2) == 0 {
                -HALL_SLANT * HALL_SLANT_VARIANT_SCALAR
            } else {
                HALL_SLANT * HALL_SLANT_VARIANT_SCALAR
            };
        }
    }
    let start_dir = (dirx, diry);
    *last_hall = (dirx, diry);
    // `:681-684` — the width shrink for a mostly-horizontal hall.
    if dx.abs() > dy.abs() && r.next(3) != 0 {
        width = (width_saved as f32 * (r.range(110, 150) as f32 * 0.01f32)) as i32;
    }
    // `:685-688` — the start bounds.
    let start_x = vx as i32;
    let start_y = vy as i32;
    let mut bounds: Option<(i32, i32, i32, i32)> = Some((start_x, start_y, start_x, start_y));
    let uw = underworld_layer(max_y);
    let mut num12 = 0i32;
    while num3 > 0 {
        num12 += 1;
        // `:696-730` — the stop conditions read `zero` (the unslanted
        // direction), not the slanted `vector2D2`. C# zeroes `num3` and
        // CONTINUES (it still draws/writes this final segment), so the port
        // sets the counter to 0 and falls through the body exactly once.
        if dirx > 0.0 && vx > (world.width - 100) as f64 {
            num3 = 0;
        } else if dirx < 0.0 && vx < 100.0 {
            num3 = 0;
        } else if diry > 0.0 && vy >= num6 as f64 {
            num3 = 0;
        } else if diry < 0.0 && vy < 100.0 {
            num3 = 0;
        } else if remix && diry < 0.0 && vy < (world.rock_layer + world.world_surface) / 2.0 {
            num3 = 0;
        } else if !remix && diry < 0.0 && vy < world.rock_layer + 50.0 {
            num3 = 0;
        }
        num3 -= 1;
        // `:731-734` — four independent edge jitters (x-, x+, y-, y+).
        let j = r.next(6) as f64;
        let x0 = clamp_f(vx - width as f64 - 4.0 - j, 0, world.width - 1);
        let j = r.next(6) as f64;
        let x1 = clamp_f(vx + width as f64 + 4.0 + j, 0, world.width - 1);
        let j = r.next(6) as f64;
        let y0 = clamp_f(vy - width as f64 - 4.0 - j, 0, world.height - 1);
        let j = r.next(6) as f64;
        let y1 = clamp_f(vy + width as f64 + 4.0 + j, 0, world.height - 1);
        union_rect(&mut bounds, (x0, y0, x1, y1));
        // `:740-763` — the brick shell (`m < num16`, `n < num18`).
        for m in x0..x1 {
            for n in y0..y1 {
                if !in_world(world, m, n, 0) {
                    continue;
                }
                let t = tile_mut_at(world, m, n);
                t.liquid = 0;
                let reset = m >= x0 + 1 && m < x1 - 1 && n >= y0 + 1 && n < y1 - 1;
                if n <= uw + 7 && hall_can_place_tile(ctx, world, m, n, brick, cracked) {
                    change_tile_type(tile_mut_at(world, m, n), brick, reset);
                }
            }
        }
        // `:764-786` — the wall fill in the inner rect.
        for m in (x0 + 1)..(x1 - 1) {
            for n in (y0 + 1)..(y1 - 1) {
                if !in_world(world, m, n, 0) || n >= uw + 7 {
                    continue;
                }
                if !super::dungeon_room_content::is_considered_dungeon_wall(
                    &ctx.sets,
                    0,
                    world.tiles[world.index(m, n)].wall,
                    false,
                ) {
                    change_wall_type(tile_mut_at(world, m, n), wall, false);
                }
            }
        }
        // `:788-802` — the interior bump: the C# single 3-term else-if chain.
        // When `dy == 0` and `dx == 0` (a degenerate (0,0) slant, should not
        // happen after the override arms) the C# still evaluates the
        // `dx == 0` arm and draws `Next(width-1)` before the `Next(width*3)`;
        // the old nested `if/else if` skipped that one draw (D8).
        let mut num21 = 0i32;
        if dy == 0.0 {
            if r.next((width + 1) as u32) == 0 {
                num21 = r.range(1, 3) as i32;
            } else if dx == 0.0 {
                if r.next((width - 1).max(0) as u32) == 0 {
                    num21 = r.range(1, 3) as i32;
                } else if r.next((width * 3) as u32) == 0 {
                    num21 = r.range(1, 3) as i32;
                }
            } else if r.next((width * 3) as u32) == 0 {
                num21 = r.range(1, 3) as i32;
            }
        } else if dx == 0.0 {
            if r.next((width - 1).max(0) as u32) == 0 {
                num21 = r.range(1, 3) as i32;
            } else if r.next((width * 3) as u32) == 0 {
                num21 = r.range(1, 3) as i32;
            }
        } else if r.next((width * 3) as u32) == 0 {
            num21 = r.range(1, 3) as i32;
        }
        // `:803-855` — the interior carve.
        let iw = width as f64 * HALL_INTERIOR_TO_EXTERIOR_RATIO;
        let ix0 = clamp_f(vx - iw - num21 as f64, 0, world.width - 1);
        let ix1 = clamp_f(vx + iw + num21 as f64, 0, world.width - 1);
        let iy0 = clamp_f(vy - iw - num21 as f64, 0, world.height - 1);
        let iy1 = clamp_f(vy + iw + num21 as f64, 0, world.height - 1);
        for m in ix0..ix1 {
            for n in iy0..iy1 {
                if !in_world(world, m, n, 0) {
                    continue;
                }
                // `:807-829`: the existing dungeon wall is preserved and a
                // `CanRemoveTileAt` miss skips the cell. `LegacyDungeonHall
                // .cs:826` calls the HALL's virtual (`DungeonHall.cs:238-249`),
                // not the room's wall-350 test.
                let pre_wall = world.tiles[world.index(m, n)].wall;
                let keep_dungeon_wall = super::dungeon_room_content::is_considered_dungeon_wall(
                    &ctx.sets, 0, pre_wall, false,
                );
                if !hall_can_remove_tile(&world.tiles[world.index(m, n)], cracked, dual) {
                    continue;
                }
                if cracked_flag {
                    let t = &world.tiles[world.index(m, n)];
                    if (t.active()
                        || !super::dungeon_room_content::is_considered_dungeon_wall(
                            &ctx.sets, 0, t.wall, false,
                        ))
                        && n < uw
                    {
                        let t = tile_mut_at(world, m, n);
                        // `LegacyDungeonHall.cs:840-843` — `ClearTile()` then
                        // `ChangeTileType(..., resetTile: false)`.
                        t.clear_tile();
                        change_tile_type(t, cracked, false);
                    }
                } else {
                    // `LegacyDungeonHall.cs:850` — `ClearTile()` only: the
                    // inactive brick, frames, paint and liquid survive.
                    tile_mut_at(world, m, n).clear_tile();
                }
                if n < uw && !keep_dungeon_wall {
                    change_wall_type(tile_mut_at(world, m, n), wall, false);
                }
            }
        }
        vx += dx;
        vy += dy;
        // `:860-864` — the zigzag flip timer (the `Next(10,20)` is drawn
        // every iteration while `zigzag` is set — the C# bitwise `&`).
        if zigzag && num12 > r.range(10, 20) as i32 {
            num12 = 0;
            dx = -dx;
        }
    }
    let end = (vx, vy);
    let bounds = bounds.unwrap_or((start_x, start_y, start_x, start_y));
    (
        DungeonHallRecord {
            start: (from_x as f64, from_y as f64),
            end,
            start_dir,
            end_dir: (dirx, diry),
            strength: width_saved,
            steps: steps_saved,
            bounds,
            // `LegacyDungeonLayoutProvider.cs:39-43` — the legacy room
            // settings (style 0).
            style: 0,
        },
        end,
    )
}

/// `LegacyDungeonLayoutProvider.LegacyDungeonLayout`
/// (`LayoutProviders/LegacyDungeonLayoutProvider.cs:25-98`): the seed draws,
/// the starting room, the `roomDelay`-5 loop (the bitwise `&` `Next(3)` every
/// iteration, the double-hall depth), the position advance through each hall,
/// and the closing room after the loop. Returns the room/hall records.
#[allow(clippy::too_many_arguments)]
fn crawl_layout(
    world: &mut World,
    ctx: &DungeonPlaceCtx,
    start_x: i32,
    start_y: i32,
    steps: i32,
    brick: u16,
    cracked: u16,
    wall: u16,
    max_y: i32,
    gen_rand: &mut HallSeed,
) -> (Vec<DungeonRoomRecord>, Vec<DungeonHallRecord>) {
    let mut rooms = Vec::new();
    let mut halls = Vec::new();
    let mut last_hall = (0.0f64, 0.0f64);
    // `:34-43` — the two settings objects' seeds (consumed even though the
    // loop overwrites the hall seed before every call).
    let _hall_seed = gen_rand.next_i32();
    let _room_seed = gen_rand.next_i32();
    // `:44-50` — the starting room.
    let starting_seed = gen_rand.next_i32();
    let mut r = HallSeed::from_i32(starting_seed);
    rooms.push(generate_room(
        world, ctx, start_x, start_y, 1.0, true, brick, cracked, wall, &mut r,
    ));
    let mut pos = (start_x, start_y);
    let mut room_delay = 5i32;
    let mut steps = steps;
    while steps > 0 {
        steps -= 1;
        if room_delay > 0 {
            room_delay -= 1;
        }
        // `(roomDelay == 0) & (genRand.Next(3) == 0)`: the bitwise `&` draws
        // EVERY iteration even while roomDelay > 0.
        let roll = gen_rand.next(3);
        if room_delay == 0 && roll == 0 {
            room_delay = 5;
            if gen_rand.next(2) == 0 {
                let saved = pos;
                let seed = gen_rand.next_i32();
                let mut hr = HallSeed::from_i32(seed);
                let (rec, end) = generate_hall(
                    world, ctx, pos.0, pos.1, brick, cracked, wall, max_y, &mut hr, &mut last_hall,
                );
                halls.push(rec);
                pos = (end.0 as i32, end.1 as i32);
                if gen_rand.next(2) == 0 {
                    let seed = gen_rand.next_i32();
                    let mut hr = HallSeed::from_i32(seed);
                    let (rec, end) = generate_hall(
                        world, ctx, pos.0, pos.1, brick, cracked, wall, max_y, &mut hr, &mut last_hall,
                    );
                    halls.push(rec);
                    pos = (end.0 as i32, end.1 as i32);
                }
                let seed = gen_rand.next_i32();
                let mut rr = HallSeed::from_i32(seed);
                rooms.push(generate_room(
                    world, ctx, pos.0, pos.1, ROOM_STRENGTH_SCALAR, false, brick, cracked, wall, &mut rr,
                ));
                pos = saved;
            } else {
                let seed = gen_rand.next_i32();
                let mut rr = HallSeed::from_i32(seed);
                rooms.push(generate_room(
                    world, ctx, pos.0, pos.1, ROOM_STRENGTH_SCALAR, false, brick, cracked, wall, &mut rr,
                ));
            }
        } else {
            let seed = gen_rand.next_i32();
            let mut hr = HallSeed::from_i32(seed);
            let (rec, end) = generate_hall(
                world, ctx, pos.0, pos.1, brick, cracked, wall, max_y, &mut hr, &mut last_hall,
            );
            halls.push(rec);
            pos = (end.0 as i32, end.1 as i32);
        }
    }
    // `:94-96` — the closing room at the final position.
    let seed = gen_rand.next_i32();
    let mut rr = HallSeed::from_i32(seed);
    rooms.push(generate_room(
        world, ctx, pos.0, pos.1, ROOM_STRENGTH_SCALAR, false, brick, cracked, wall, &mut rr,
    ));
    (rooms, halls)
}

/// `DungeonUtils.CalculatePlatformsAndDoorsOnEdgesOfRoom`
/// (`DungeonUtils.cs:81-209`) for a style-0 (classic) dungeon. `doorFluff` /
/// `platformFluff` are 3 at the `DungeonRoom.CalculatePlatformsAndDoors`
/// call (`Rooms/DungeonRoom.cs:161`). The style-0 platform/door rows are
/// empty, so no style draw fires.
fn calculate_room_platforms_and_doors(
    world: &World,
    room: &DungeonRoomRecord,
    doors: &mut Vec<DungeonDoorRecord>,
    platforms: &mut Vec<DungeonPlatformRecord>,
) {
    let (ix0, iy0, ix1, iy1) = room.inner;
    // `DungeonUtils.cs:102-105` — ONE-SIDED clamps: `Math.Max(5, ...)` on the
    // left/top, `Math.Min(max - 5, ...)` on the right/bottom (no symmetric
    // `clamp_i`, which moved an out-of-range edge the C# leaves alone).
    let left = ix0.max(5);
    let right = ix1.min(world.width - 5);
    let top = iy0.max(5);
    let bottom = iy1.min(world.height - 5);
    let mut flag2 = false;
    let mut flag3 = false;
    for i in left..=right {
        if !flag2 && !active(world, i, top - 1) {
            platforms.push(DungeonPlatformRecord::simple(i, top - 1, false, 3, 0.0));
            flag2 = true;
        }
        if !flag3 && !active(world, i, bottom + 1) {
            platforms.push(DungeonPlatformRecord::simple(i, bottom + 1, false, 3, 0.0));
            flag3 = true;
        }
        if flag2 && flag3 {
            break;
        }
    }
    let mut flag4 = false;
    let mut flag5 = false;
    for j in top..=bottom {
        if !flag4 && !active(world, left - 1, j) {
            doors.push(DungeonDoorRecord {
                x: left - 1,
                y: j,
                direction: -1,
                skip_other_doors: false,
                skip_space: false,
                always_clear: true,
                width_fluff: 3,
            });
            flag4 = true;
        }
        if !flag5 && !active(world, right + 1, j) {
            doors.push(DungeonDoorRecord {
                x: right + 1,
                y: j,
                direction: 1,
                skip_other_doors: false,
                skip_space: false,
                always_clear: true,
                width_fluff: 3,
            });
            flag5 = true;
        }
        if flag4 && flag5 {
            break;
        }
    }
}

/// `DungeonUtils.CalculatePlatformAndDoorsOnHallway`
/// (`DungeonUtils.cs:211-263`) for a style-0 dungeon: a horizontal end gets
/// a door, a vertical end a platform; the style-0 rows draw nothing.
fn calculate_hall_end(
    world: &World,
    point: (f64, f64),
    direction_y: f64,
    doors: &mut Vec<DungeonDoorRecord>,
    platforms: &mut Vec<DungeonPlatformRecord>,
) {
    if !in_world(world, point.0 as i32, point.1 as i32, 5) {
        return;
    }
    if direction_y.abs() <= 0.1 {
        doors.push(DungeonDoorRecord {
            x: point.0 as i32,
            y: point.1 as i32,
            direction: 0,
            skip_other_doors: false,
            skip_space: false,
            always_clear: true,
            width_fluff: 10,
        });
    } else {
        platforms.push(DungeonPlatformRecord::simple(
            point.0 as i32,
            point.1 as i32,
            true,
            5,
            0.0,
        ));
    }
}

fn calculate_platforms_and_doors(
    world: &World,
    rooms: &[DungeonRoomRecord],
    halls: &[DungeonHallRecord],
    dual: bool,
) -> (Vec<DungeonDoorRecord>, Vec<DungeonPlatformRecord>) {
    let mut doors = Vec::new();
    let mut platforms = Vec::new();
    for room in rooms {
        calculate_room_platforms_and_doors(world, room, &mut doors, &mut platforms);
    }
    for hall in halls {
        calculate_hall_end(
            world,
            hall.start,
            hall.start_dir.1,
            &mut doors,
            &mut platforms,
        );
        calculate_hall_end(
            world,
            hall.end,
            hall.end_dir.1,
            &mut doors,
            &mut platforms,
        );
        // `DungeonHall.AddExtraPlatformsIfNeeded` (`DungeonHall.cs:69-95`):
        // a DualDungeon hall whose normalized start->end direction has
        // `|Y| >= 0.65f` samples the hallway every 20 px.
        if !dual {
            continue;
        }
        let distance = ((hall.end.0 - hall.start.0).powi(2)
            + (hall.end.1 - hall.start.1).powi(2))
        .sqrt();
        let sx = hall.start.0 as f32;
        let sy = hall.start.1 as f32;
        let ex = hall.end.0 as f32;
        let ey = hall.end.1 as f32;
        let dx = ex - sx;
        let dy = ey - sy;
        let dir_y = if dx == 0.0 && dy == 0.0 {
            0.0f32
        } else {
            let len = (dx * dx + dy * dy).sqrt();
            dy / len
        };
        if !(dir_y < 0.65) || !(dir_y > -0.65) {
            let mut num4 = 20.0f32;
            while (num4 as f64) < distance {
                let t = (num4 as f64 / distance) as f32;
                let px = sx + (ex - sx) * t;
                let py = sy + (ey - sy) * t;
                calculate_hall_end(
                    world,
                    (px as f64, py as f64),
                    dir_y as f64,
                    &mut doors,
                    &mut platforms,
                );
                num4 += 20.0;
            }
        }
    }
    (doors, platforms)
}

fn active(world: &World, x: i32, y: i32) -> bool {
    in_world(world, x, y, 0) && world.tiles[world.index(x, y)].active()
}

fn kind_at(world: &World, x: i32, y: i32) -> u16 {
    if !in_world(world, x, y, 0) {
        return 0;
    }
    world.tiles[world.index(x, y)].kind
}

/// `WorldGen.SolidTile` (`WorldGen.cs:70872-70895`). A06-0048:
/// `SetCrackedBrickSolidity(false)` (`DungeonCrawler.cs:369`) is the crawl
/// window, so in-crawl callers pass `CrackedSolidity(false)` (481-483
/// non-solid); `dungeon_start_row` reads the live `world.tile_solid_481`
/// state (boot-true on the first dungeon, already false on a dual world's
/// second dungeon after the first `MakeDungeon`).
fn solid_tile(world: &World, x: i32, y: i32, cracked: CrackedSolidity) -> bool {
    if !in_world(world, x, y, 0) {
        return false;
    }
    let t = &world.tiles[world.index(x, y)];
    t.active()
        && !t.inactive()
        && cracked.solid_kind_in(world, t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
}

/// `WorldGen.cs:14838-14877` (Dungeon pass `:14827`) — the dungeon layout
/// start row. `j` is the
/// mid-crust average plus `Next(-200,200)`; a 10-row solid scan sends the walk
/// downward when the start is already solid, otherwise it descends to the first
/// `j + 10` solid cell, then the up-60 back-off lifts it above the crust.
/// Drunk (`:14874-14877`) pins `(int)worldSurface + 70` (noSurface opts out).
fn dungeon_start_row(world: &World, dungeon_location: i32, r: &mut HallSeed) -> i32 {
    let mid = (world.world_surface + world.rock_layer) / 2.0;
    let mut j = mid as i32 + r.range_i(-200, 200);
    let limit = mid as i32 + 200;
    let cracked = CrackedSolidity(world.tile_solid_481);
    let mut found = false;
    for k in 0..10 {
        if solid_tile(world, dungeon_location, j + k, cracked) {
            found = true;
            break;
        }
    }
    if !found {
        while j < limit && !solid_tile(world, dungeon_location, j + 10, cracked) {
            j += 1;
        }
    }
    if found {
        let mut above = 0;
        while solid_tile(world, dungeon_location, j - above, cracked) {
            above += 1;
            if above == 60 {
                break;
            }
        }
        if above < 60 {
            j += 60 - above;
        }
    }
    if world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
        && !world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::NO_SURFACE)
    {
        j = world.world_surface as i32 + 70;
    }
    j
}

/// `WorldGen.DungeonDesertCleanup` (`WorldGen.cs:35544-35581`): carves the
/// column above the dungeon entrance on a `surfaceIsDesert` world.
/// `y = (int)Main.worldSurface - 10 + BuriedEntranceSandDugoutYOffset -
/// genRand.Next(25,46)`; while above `FindLowestCloud` it clears the active bit
/// and both walls, then widens the left/right half-widths (`Next(4,5)` under
/// 20, `Next(2,4)` under 40, `Next(1,3)` beyond). The `Next` draws ride the
/// Dungeon-pass `genRand` (c31278).
fn dungeon_desert_cleanup(
    world: &mut World,
    x: i32,
    dugout_y_offset: i32,
    r: &mut HallSeed,
) {
    let mut num = world.world_surface as i32 - 10 + dugout_y_offset - r.range_i(25, 46);
    let mut num2 = 1i32;
    let mut num3 = 1i32;
    let lowest_cloud = super::micro_surface::find_lowest_cloud(
        world,
        world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::NO_SURFACE),
    );
    while num > lowest_cloud {
        for i in (x - num2)..=(x + num3) {
            if in_world(world, i, num, 5) {
                if let Some(t) = world.tile_mut(i, num) {
                    t.flags &= !crate::tile::FLAG_ACTIVE;
                    t.wall = 0;
                }
                if let Some(t2) = world.tile_mut(i, num + 1) {
                    t2.wall = 0;
                }
            }
        }
        num -= 1;
        if num2 >= 20 {
            num2 = if num2 >= 40 {
                num2 + r.range_i(1, 3)
            } else {
                num2 + r.range_i(2, 4)
            };
        } else {
            num2 += r.range_i(4, 5);
        }
        if num3 >= 20 {
            num3 = if num3 >= 40 {
                num3 + r.range_i(1, 3)
            } else {
                num3 + r.range_i(2, 4)
            };
        } else {
            num3 += r.range_i(4, 5);
        }
    }
}

/// `WorldGen.AreAnyTilesInSetNearby` over `TileID.Sets.Clouds`
/// (`TileID.cs`: 189, 196, 460, 717, 718, 719).
fn clouds_nearby(world: &World, x: i32, y: i32, distance: i32) -> bool {
    for i in (x - distance)..=(x + distance) {
        for j in (y - distance)..=(y + distance) {
            let Some(t) = world.tile(i, j) else { continue };
            if t.active() && matches!(t.kind, 189 | 196 | 460 | 717 | 718 | 719) {
                return true;
            }
        }
    }
    false
}

/// `SetupDungeonDataVariables` `:288-337` — the 3000-iteration entrance
/// position search, run only when `PrecalculateEntrancePosition` (Dome/Tower).
/// Returns `(entrancePosition, relocated dungeonLocation)`, or `None` when the
/// budget runs out.
fn search_entrance_position(
    world: &World,
    dungeon_location: i32,
    rough_height: i32,
    buried_y_offset: i32,
    dual: bool,
    r: &mut HallSeed,
) -> Option<((i32, i32), i32)> {
    // `WorldGen.beachDistance` (`WorldGen.cs:86914`).
    const BEACH_DISTANCE: i32 = 380;
    let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    let no_surface = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::NO_SURFACE);
    // `Main.onlyShimmerOceanWorlds` (`Main.cs:2873-2883`): `drunkWorld &&
    // tenthAnniversaryWorld && !remixWorld && !zenithWorld && !notTheBees`.
    let only_shimmer_ocean = world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
        && world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
        && !world.seeds.contains(crate::seeds::SeedFlags::REMIX)
        && !world.seeds.contains(crate::seeds::SeedFlags::ZENITH)
        && !world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    // `SpecialSeedFeatures.DungeonEntranceIsUnderground` (`:65-75`).
    let underground = drunk || no_surface;
    // `SpecialSeedFeatures.DungeonEntranceIsBuried` (`:53-63`).
    let buried = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::SURFACE_IS_DESERT)
        && !underground;

    let mut budget = 3000;
    loop {
        budget -= 1;
        if budget <= 0 {
            break;
        }
        // `:304` — `num = dungeonLocation - 100 + Next(200)`.
        let num = dungeon_location - 100 + r.range_i(0, 200);
        if num <= BEACH_DISTANCE || num >= world.width - BEACH_DISTANCE {
            continue;
        }
        // `:310-315` — the start row before the surface scan.
        let mut y = if underground {
            // `DungeonCrawler.cs:318-325` — `DungeonEntranceHasATree` is
            // `drunkWorld && !NoDungeonGuardian` (`SpecialSeedFeatures.cs:29-39`),
            // with `NoDungeonGuardian = Main.onlyShimmerOceanWorlds` (`:77`).
            let has_a_tree = drunk && !only_shimmer_ocean;
            if has_a_tree {
                // `:320` — `(int)GenVars.rockLayer - 20` (the raw line, not
                // the `/6`-snapped `Main.rockLayer`).
                world.rock_raw as i32 - 20
            } else if dual {
                // `:324` — `(int)GenVars.worldSurfaceHigh - 20`.
                world.surface_high as i32 - 20
            } else {
                // `:324` — `(int)GenVars.rockLayer - 20`.
                world.rock_raw as i32 - 20
            }
        } else if buried {
            world.world_surface as i32 - 10 + buried_y_offset
        } else {
            10
        };
        // `:316-321` — descend to the first active/liquid/walled cell.
        while let Some(t) = world.tile(num, y) {
            if t.active() || t.liquid > 0 || t.wall > 0 {
                break;
            }
            y += 1;
        }
        // `:322` — no cloud in the 15-cell or the 50-cell band, and enough
        // headroom above the surface.
        if !clouds_nearby(world, num, y, 15)
            && !clouds_nearby(world, num, (y - 50).max(50), 50)
            && y - 40 - rough_height > 0
        {
            // `:330` — `dungeonLocation = num + 25 - Next(50)`.
            let location = num + 25 - r.range_i(0, 50);
            return Some(((num, y), location));
        }
    }
    None
}

/// `DungeonCrawler.cs:399-418` — the topmost generated room's
/// `InnerBounds.Center.X` / `InnerBounds.Top`: the entrance-hall start point.
/// The C# only scans (from index 1) when `Type == DungeonType.Default`; a
/// dual dungeon keeps `dungeonRooms[0]` untouched (`:399-403`).
fn topmost_room_position(rooms: &[DungeonRoomRecord], dual: bool) -> (i32, i32) {
    let mut best = (0, 0);
    let mut first = true;
    for (i, room) in rooms.iter().enumerate() {
        if dual && i > 0 {
            break;
        }
        let x = (room.inner.0 + room.inner.2) / 2;
        let y = room.inner.1;
        if first || y < best.1 {
            best = (x, y);
            first = false;
        }
    }
    best
}

fn nactive(world: &World, x: i32, y: i32) -> bool {
    in_world(world, x, y, 0) && {
        let t = &world.tiles[world.index(x, y)];
        t.active() && !t.inactive()
    }
}

/// `WorldGen.PlaceDoor` (`WorldGen.cs:32083-32113`): the 1x3 door with the
/// three `Next(3)` frame picks (only when the gate passes).
fn place_door_at(world: &mut World, i: i32, j: i32, style: i32, r: &mut HallSeed) -> bool {
    if !in_world(world, i, j - 2, 0) || !in_world(world, i, j + 2, 0) {
        return false;
    }
    // A06-0048: inside `MakeDungeon` cracked bricks 481-483 are non-solid
    // (`SetCrackedBrickSolidity(false)`, `DungeonCrawler.cs:369`).
    let cracked = CrackedSolidity(false);
    let top_ok = nactive(world, i, j - 2)
        && cracked.solid_kind_in(world, kind_at(world, i, j - 2))
        && solid_tile(world, i, j + 2, cracked);
    if !top_ok {
        return false;
    }
    let num = style / 36;
    let num2 = style % 36;
    let num3 = 54 * num;
    let num4 = 54 * num2;
    for row in -1..=1 {
        let i2 = world.index(i, j + row);
        world.tiles[i2].kind = 10;
        world.tiles[i2].flags |= FLAG_ACTIVE;
        world.tiles[i2].frame_y = (num4 + (row + 1) * 18) as i16;
        world.tiles[i2].frame_x = (num3 + r.next(3) as i32 * 18) as i16;
        if world.frame_important.len() > 10 {
            world.frame_important[10] = true;
        }
    }
    true
}

/// `WorldGen.PlaceTile(i, j, 10, ...)`'s case-10 dispatch
/// (`WorldGen.cs:60466-60479`): pick the doorway above or below the anchor
/// row (`PlaceDoor(i, j-1)` / `PlaceDoor(i, j+1)`) and run
/// `SquareTileFrame(i, j)` after it in both arms — the C# ignores
/// `PlaceDoor`'s bool and frames unconditionally (`:60469`/`:60478`).
pub(crate) fn place_door(world: &mut World, i: i32, j: i32, style: i32, r: &mut HallSeed) -> bool {
    // `WorldGen.PlaceTile` pre-switch head (`WorldGen.cs:60070-60073`): an
    // inactive anchor is cleared with `Clear(Tile | TilePaint | Slope)` before
    // the type-10 switch, even when the doorway gate below refuses.
    if in_world(world, i, j, 0) && !active(world, i, j) {
        let idx = world.index(i, j);
        {
            let t = &mut world.tiles[idx];
            t.kind = 0;
            t.flags &= !FLAG_ACTIVE;
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_paint(0);
            t.flags &= !crate::tile::FLAG_FULLBRIGHT;
            clear_slope(t);
        }
        world.set_invisible_block(i, j, false);
    }
    if !in_world(world, i, j - 3, 0) || !in_world(world, i, j + 3, 0) {
        return false;
    }
    // A06-0048: `Main.tileSolid[..]` inside the MakeDungeon window
    // (`SetCrackedBrickSolidity(false)`, `DungeonCrawler.cs:369`).
    let cracked = CrackedSolidity(false);
    let solid_kind = |y: i32| cracked.solid_kind_in(world, kind_at(world, i, y));
    if !active(world, i, j - 1)
        && !active(world, i, j - 2)
        && active(world, i, j - 3)
        && solid_kind(j - 3)
    {
        let placed = place_door_at(world, i, j - 1, style, r);
        // `WorldGen.cs:60469` — `SquareTileFrame(i, j)` right after
        // `PlaceDoor(i, j - 1, ...)`.
        crate::edit::square_tile_frame_gen_legacy(world, i, j);
        return placed;
    }
    if active(world, i, j + 1)
        || active(world, i, j + 2)
        || !active(world, i, j + 3)
        || !solid_kind(j + 3)
    {
        return false;
    }
    let placed = place_door_at(world, i, j + 1, style, r);
    // `WorldGen.cs:60478` — the same `SquareTileFrame(i, j)`.
    crate::edit::square_tile_frame_gen_legacy(world, i, j);
    placed
}

/// `DungeonGlobalDoors.Doors` (`DungeonGlobalDoors.cs:24-365`): a door in
/// each room/hall edge the scan found. The style roll (`:50-54`) plus the
/// two `Next(3)` area-clear draws (`:228`, `:271`) and the three PlaceDoor
/// frame picks ride the C# order.
/// A06-0049: the tile gates read `DungeonUtils.IsConsideredDungeonTile`
/// over the current dungeon's augmented `DungeonTileSets`.
fn place_doors(
    world: &mut World,
    doors: &[DungeonDoorRecord],
    door_item_style: i32,
    brick: u16,
    wall: u16,
    sets: &[super::dungeon_room_content::DungeonTileSets],
    r: &mut HallSeed,
) {
    for door in doors {
        if !in_world(world, door.x, door.y, 30) {
            continue;
        }
        let mut style = 13;
        if r.next(3) == 0 {
            style = door_item_style;
        }
        let num2 = 20;
        let num3 = num2 + 5;
        let num4 = door.width_fluff.max(1);
        let num5 = clamp_i(door.x - num4, num3, world.width - num3);
        let num6 = clamp_i((door.x + num4 - 1).max(num5), num3, world.width - num3);
        let mut num7 = 100;
        let mut num8 = 0;
        for j in num5..=num6 {
            let mut flag = true;
            let mut num11 = door.y;
            while num11 > 10 && !active(world, j, num11) {
                num11 -= 1;
            }
            if !super::dungeon_room_content::is_considered_dungeon_tile(
                sets,
                0,
                kind_at(world, j, num11),
                false,
            ) {
                flag = false;
            }
            let num9 = num11;
            let mut num11 = door.y;
            while !active(world, j, num11) && in_world(world, j, num11, 0) {
                num11 += 1;
            }
            if !super::dungeon_room_content::is_considered_dungeon_tile(
                sets,
                0,
                kind_at(world, j, num11),
                false,
            ) {
                flag = false;
            }
            let num10 = num11;
            if num10 - num9 < 3 {
                continue;
            }
            if !door.skip_other_doors {
                'other: for k in (j - 20)..(j + 20) {
                    for l in (num10 - 10)..(num10 + 10) {
                        if active(world, k, l) && kind_at(world, k, l) == 10 {
                            flag = false;
                            break 'other;
                        }
                    }
                }
            }
            if flag && !door.skip_space {
                for m in (num10 - 3)..num10 {
                    for n in (j - 3)..=(j + 3) {
                        if active(world, n, m) {
                            flag = false;
                        }
                    }
                }
            }
            if flag && num10 - num9 < num2 {
                let mut flag2 = false;
                if door.direction == 0 && num10 - num9 < num7 {
                    flag2 = true;
                }
                if door.direction == -1 && j > num8 {
                    flag2 = true;
                }
                if door.direction == 1 && (j < num8 || num8 == 0) {
                    flag2 = true;
                }
                if flag2 {
                    num8 = j;
                    num7 = num10 - num9;
                }
            }
        }
        if num7 >= num2 {
            continue;
        }
        let mut num16 = num8;
        let mut num17 = door.y;
        let mut num18 = door.y;
        while !active(world, num16, num17) && in_world(world, num16, num17, 0) {
            num17 += 1;
        }
        while !active(world, num16, num18) && in_world(world, num16, num18, 0) {
            num18 -= 1;
        }
        num17 -= 1;
        num18 += 1;
        for num19 in num18..(num17 - 2) {
            if !in_world(world, num16, num19, 0) {
                continue;
            }
            {
                let t = tile_mut_at(world, num16, num19);
                clear_slope(t);
                t.kind = brick;
                t.flags |= FLAG_ACTIVE;
            }
            // `DungeonGlobalDoors.cs:177-217`: every flank clear is gated on
            // `WorldGen.CanKillTile` (which also runs the `active()` test).
            for dx in [-2i32, -1, 1, 2] {
                if crate::edit::can_kill_tile(world, num16 + dx, num19, |_, _| false) {
                    let i = world.index(num16 + dx, num19);
                    world.tiles[i] = Tile::default();
                    world.tiles[i].wall = wall;
                }
            }
        }
        place_door(world, num16, num17, style, r);
        // Left area clear (`:219-261`).
        num16 -= 1;
        let mut num20 = num17 - 3;
        while !active(world, num16, num20) && in_world(world, num16, num20, 0) {
            num20 -= 1;
        }
        let flag3 = num17 - num20 < num17 - num18 + 5
            && super::dungeon_room_content::is_considered_dungeon_tile(
                sets,
                0,
                kind_at(world, num16, num20),
                false,
            );
        if door.always_clear || flag3 {
            let start = num17 - 4 - r.next(3) as i32;
            for num21 in (num20 + 1..=start).rev() {
                if flag3 && in_world(world, num16, num21, 0) {
                    let t = tile_mut_at(world, num16, num21);
                    clear_slope(t);
                    t.kind = brick;
                    t.flags |= FLAG_ACTIVE;
                }
                for dx in [-2i32, -1] {
                    if door.always_clear || kind_at(world, num16 + dx, num21) == brick {
                        if in_world(world, num16 + dx, num21, 0) {
                            let i = world.index(num16 + dx, num21);
                            world.tiles[i] = Tile::default();
                            world.tiles[i].wall = wall;
                        }
                    }
                }
            }
        }
        // Right area clear (`:262-304`).
        num16 += 2;
        let mut num20 = num17 - 3;
        while !active(world, num16, num20) && in_world(world, num16, num20, 0) {
            num20 -= 1;
        }
        let flag3 = num17 - num20 < num17 - num18 + 5
            && super::dungeon_room_content::is_considered_dungeon_tile(
                sets,
                0,
                kind_at(world, num16, num20),
                false,
            );
        if door.always_clear || flag3 {
            let start = num17 - 4 - r.next(3) as i32;
            for num22 in (num20 + 1..=start).rev() {
                if flag3 && in_world(world, num16, num22, 0) {
                    let t = tile_mut_at(world, num16, num22);
                    t.flags |= FLAG_ACTIVE;
                    clear_slope(t);
                    t.kind = brick;
                }
                for dx in [1i32, 2] {
                    if door.always_clear || kind_at(world, num16 + dx, num22) == brick {
                        if in_world(world, num16 + dx, num22, 0) {
                            let i = world.index(num16 + dx, num22);
                            world.tiles[i] = Tile::default();
                            world.tiles[i].wall = wall;
                        }
                    }
                }
            }
        }
        // `:305-363` — the flank clears and the final brick lips.
        num17 += 1;
        num16 -= 1;
        for num23 in (num17 - 8)..num17 {
            for dx in [2i32, 3, -2, -3] {
                if (door.always_clear || kind_at(world, num16 + dx, num23) == brick)
                    && in_world(world, num16 + dx, num23, 0)
                {
                    let i = world.index(num16 + dx, num23);
                    world.tiles[i] = Tile::default();
                    world.tiles[i].wall = wall;
                }
            }
        }
        for dx in [-1i32, 1] {
            if in_world(world, num16 + dx, num17, 0) {
                let t = tile_mut_at(world, num16 + dx, num17);
                t.flags |= FLAG_ACTIVE;
                t.kind = brick;
                clear_slope(t);
            }
        }
    }
}

/// `DungeonGlobalPlatforms.Platforms` (`DungeonGlobalPlatforms.cs:24-218`):
/// the style-0 rows (no `GetPlatformStyle` draw — classic `PlatformItemTypes`
/// is empty, `OverrideStyle` is null), with the `ForcePlacement` /
/// `PlaceBooksChance` / `PlacePotionBottlesChance` / `NoWaterbolt` fields the
/// Dome/Tower entrance records carry (A06-0009 / `DungeonPlatformData.cs:5-47`).
/// A06-0049: the flank tile gates read `DungeonUtils.IsConsideredDungeonTile`
/// over the current dungeon's augmented `DungeonTileSets`.
fn place_platforms(
    world: &mut World,
    platforms: &[DungeonPlatformRecord],
    platform_style: i32,
    sets: &[super::dungeon_room_content::DungeonTileSets],
    r: &mut HallSeed,
) {
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    for p in platforms {
        if !in_world(world, p.x, p.y, 30) {
            continue;
        }
        let mut num = platform_style;
        let x = p.x;
        let y = p.y;
        if (94..=105).contains(&world.tiles[world.index(x, y)].wall) {
            num = 54;
        }
        let force = p.force_placement;
        let num3 = p.height_fluff;
        let mut num4 = 10;
        if (y as f64) < world.world_surface + 50.0 {
            num4 = 20;
        }
        // `:62-63` — `InAHallway ? data.HallSizeScalar : data.RoomSizeScalar`;
        // both scalars are 1.0 on the classic dungeon (`DungeonData.cs:88-90`).
        let num4 = (num4 as f64 * 1.0) as i32;
        let mut num2 = -1;
        for j in (y - num3)..=(y + num3) {
            let mut num5 = x;
            let mut num6 = x;
            let mut flag = false;
            if !force && active(world, num5, j) {
                flag = true;
            } else {
                while !active(world, num5, j) {
                    num5 -= 1;
                    if !force
                        && ((active(world, num5, j)
                            && !super::dungeon_room_content::is_considered_dungeon_tile(
                                sets,
                                0,
                                kind_at(world, num5, j),
                                false,
                            ))
                            || num5 == 0)
                    {
                        flag = true;
                        break;
                    }
                    if num5 <= 10 {
                        break;
                    }
                }
                while !active(world, num6, j) {
                    num6 += 1;
                    if !force
                        && ((active(world, num6, j)
                            && !super::dungeon_room_content::is_considered_dungeon_tile(
                                sets,
                                0,
                                kind_at(world, num6, j),
                                false,
                            ))
                            || num6 == world.width - 1)
                    {
                        flag = true;
                        break;
                    }
                    if num6 >= world.width - 10 {
                        break;
                    }
                }
            }
            if flag || (!force && num6 - num5 > num4) {
                continue;
            }
            let mut flag2 = true;
            if !force {
                // `:123-136` — `SkipOtherPlatformsCheck` is false on every
                // port record, so the platform-19 scan always runs.
                'other: for k in (x - num4 / 2 - 2).max(0)..=(x + num4 / 2 + 2).min(world.width - 1) {
                    for l in (j - num3)..=(j + num3) {
                        if active(world, k, l) && kind_at(world, k, l) == 19 {
                            flag2 = false;
                            break 'other;
                        }
                    }
                }
                // `:137-147` — `SkipSpaceCheck` is false on every port record.
                for num11 in ((j - 5)..=(j + 3)).rev() {
                    if active(world, x, num11) {
                        flag2 = false;
                        break;
                    }
                }
            }
            if flag2 {
                num2 = j;
                break;
            }
        }
        // `:155-158` — the force arm accepts a hit outside the ±(num3 + 5) band.
        if (!force || num2 <= 0) && (num2 <= y - num3 - 5 || num2 >= y + num3 + 5) {
            continue;
        }
        let mut num12 = x;
        let mut num13 = num2;
        let mut num14 = x + 1;
        while !active(world, num12, num13) {
            {
                let t = tile_mut_at(world, num12, num13);
                t.flags |= FLAG_ACTIVE;
                t.kind = 19;
                clear_slope(t);
                t.frame_y = (18 * num) as i16;
            }
            // `DungeonGlobalPlatforms.cs:168` — `WorldGen.TileFrame(num13,
            // num14)` right after the write (so the platform frames against
            // its neighbours instead of keeping `frameX = 0`).
            crate::edit::tile_frame_gen_legacy(world, num12, num13);
            num12 -= 1;
            if num12 <= 10 {
                break;
            }
        }
        while !active(world, num14, num13) {
            {
                let t = tile_mut_at(world, num14, num13);
                t.flags |= FLAG_ACTIVE;
                t.kind = 19;
                clear_slope(t);
                t.frame_y = (18 * num) as i16;
            }
            // `DungeonGlobalPlatforms.cs:181` — the same `TileFrame`.
            crate::edit::tile_frame_gen_legacy(world, num14, num13);
            num14 += 1;
            if num14 >= world.width - 10 {
                break;
            }
        }
        // `:188-217` — `IsAShelf` is true whenever any placement chance is > 0
        // (`DungeonPlatformData.cs:36-46`). The scatter branches run in the C#
        // order water candle → pot → potion bottle → book; a branch whose
        // chance is 0 (`> 0.0` false) draws nothing. Dome/Tower shelves carry
        // `PlacePotsChance = 0.33`, `PlacePotionBottlesChance = 0.10f as f64`,
        // `PlaceBooksChance = 0.75`; the entrance-hall shelves only 0.25 pots.
        if !p.is_a_shelf() {
            continue;
        }
        for m in num12..num14 {
            if p.place_water_candles_chance > 0.0
                && r.next_double() < p.place_water_candles_chance
            {
                let inner = r.take_inner();
                let mut pr = super::noise::PassRng(inner);
                super::dungeon_room_content::generate_dungeon_water_candle(
                    world,
                    &mut pr,
                    m,
                    num13 - 1,
                );
                r.restore_inner(pr.0);
            } else if p.place_pots_chance > 0.0 && r.next_double() < p.place_pots_chance {
                let inner = r.take_inner();
                let mut pr = super::noise::PassRng(inner);
                super::dungeon_room_content::generate_dungeon_pot(
                    world,
                    &mut pr,
                    m,
                    num13 - 1,
                    remix,
                );
                r.restore_inner(pr.0);
            } else if p.place_potion_bottles_chance > 0.0
                && r.next_double() < p.place_potion_bottles_chance
            {
                let inner = r.take_inner();
                let mut pr = super::noise::PassRng(inner);
                super::dungeon_room_content::generate_dungeon_potion_bottle(
                    world,
                    &mut pr,
                    m,
                    num13 - 1,
                );
                r.restore_inner(pr.0);
            } else if p.place_books_chance > 0.0 && r.next_double() < p.place_books_chance {
                let inner = r.take_inner();
                let mut pr = super::noise::PassRng(inner);
                if p.no_waterbolt {
                    super::dungeon_room_content::generate_dungeon_book_waterbolt(
                        world,
                        &mut pr,
                        m,
                        num13 - 1,
                        false,
                    );
                } else {
                    super::dungeon_room_content::generate_dungeon_book(
                        world,
                        &mut pr,
                        m,
                        num13 - 1,
                    );
                }
                r.restore_inner(pr.0);
            }
        }
    }
}

/// `WorldGen.GetDungeonLootAndChestStyle` (`WorldGen.cs:36216-36264`): the
/// 8-row cycle + the surface override. No draws.
struct DungeonLootCycle {
    style: u8,
}

impl DungeonLootCycle {
    fn new() -> Self {
        Self { style: 0 }
    }

    fn take(&mut self, y: i32, world_surface: f64, remix: bool) -> (u16, i32) {
        if self.style >= 8 {
            self.style = 0;
        }
        let (mut item, mut chest_style) = match self.style {
            1 => (156, 2),
            // `WorldGen.cs:36232-36241`: remix worlds get 2623, not 157.
            2 => (if remix { 2623 } else { 157 }, 2),
            3 => (163, 2),
            4 => (113, 2),
            5 => (3317, 2),
            6 => (327, 0),
            7 => (164, 2),
            _ => (155, 2),
        };
        if (y as f64) < world_surface + 50.0 {
            item = 327;
            chest_style = 0;
        }
        (item, chest_style)
    }

    fn advance(&mut self) {
        self.style += 1;
    }
}

/// Call a `noise::Rng` helper on the dungeon stream without forking it.
fn with_pass_rng<T>(r: &mut HallSeed, f: impl FnOnce(&mut super::noise::PassRng) -> T) -> T {
    let inner = r.take_inner();
    let mut pr = super::noise::PassRng(inner);
    let out = f(&mut pr);
    r.restore_inner(pr.0);
    out
}

fn chest_flags(world: &World) -> super::buried_chest::ChestSeedFlags {
    use crate::seeds::{MicroSeedFlags, SeedFlags};
    super::buried_chest::ChestSeedFlags {
        remix: world.seeds.contains(SeedFlags::REMIX),
        get_good: world.seeds.contains(SeedFlags::FOR_THE_WORTHY),
        drunk: world.seeds.contains(SeedFlags::DRUNK),
        anniversary: world.seeds.contains(SeedFlags::TENTH_ANNIVERSARY),
        not_the_bees: world.seeds.contains(SeedFlags::NOT_THE_BEES),
        dont_starve: world.seeds.contains(SeedFlags::DONT_STARVE),
        no_traps: world.seeds.contains(SeedFlags::NO_TRAPS),
        error_world: world.micro_seeds.contains(MicroSeedFlags::ERROR_WORLD),
        crimson: world.crimson,
        crimson_left: world.crimson_left,
        dual_dungeons: world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS),
    }
}

fn can_generate_feature_area(
    world: &World,
    fp: &super::dungeon_features::DungeonFootprint,
    x: i32,
    y: i32,
    fluff: i32,
    feature: super::dungeon_features::FeatureKind,
    entrance: Option<(i32, i32, i32, i32)>,
    entrance_type: DungeonEntranceType,
    feature_bounds: &[(i32, i32, i32, i32)],
) -> bool {
    // `DungeonData.CanGenerateFeatureInArea` (`DungeonData.cs:92-122`): the
    // fluff box goes through `DungeonBounds.SetBounds`, whose setters clamp
    // each edge to `[10, max - 10]` (`DungeonBounds.cs:53-99`) and whose
    // `CalculateHitbox` bumps a degenerate width/height by 1
    // (`:326-338`). The hitbox loop is inclusive on both edges
    // (`Left <= i <= Right`, `Top <= j <= Bottom`) — note `Rectangle.Right`
    // is `X + Width`.
    let mut bounds = super::dungeon_bounds::DungeonBounds::new(world.width, world.height);
    bounds.set_bounds(x - fluff, y - fluff, x + fluff, y + fluff);
    let hb = bounds.hitbox();
    for i in hb.left()..=hb.right() {
        for j in hb.top()..=hb.bottom() {
            if !fp.can_generate_at_feature(world, i, j, feature, entrance, entrance_type) {
                return false;
            }
            // A06-0008 / `DungeonData.cs:145-156` + `DungeonPitTrap.cs:33-40`:
            // a generated `DungeonPitTrap` refuses `DungeonGlobalBasicChests`
            // inside its `Bounds`; `DungeonBounds.Contains` maps to XNA
            // `Rectangle.Contains` (half-open, `DungeonBounds.cs:175-182`).
            if feature_bounds
                .iter()
                .any(|&(l, t, r, b)| i >= l && i < r && j >= t && j < b)
            {
                return false;
            }
        }
    }
    true
}

/// `DungeonUtils.GenerateDungeonRegularChest`
/// (`DungeonUtils.cs:334-385`) for a style-0 room.
#[allow(clippy::too_many_arguments)]
fn generate_regular_chest(
    world: &mut World,
    fp: &super::dungeon_features::DungeonFootprint,
    room: &DungeonRoomRecord,
    loot: &mut DungeonLootCycle,
    r: &mut HallSeed,
    hell: &mut usize,
    entrance: Option<(i32, i32, i32, i32)>,
    entrance_type: DungeonEntranceType,
    feature_bounds: &[(i32, i32, i32, i32)],
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> bool {
    let num = (room.strength as f32 * 0.4) as i32;
    let min_x = room.end.0 - num;
    let max_x = room.end.0 + num;
    let min_y = room.end.1 - num;
    let max_y = room.end.1 + num;
    let x = (min_x as f64 + (max_x - min_x) as f64 * r.next_double()) as i32;
    let y = (min_y as f64 + (max_y - min_y) as f64 * r.next_double()) as i32;
    // `DungeonUtils.cs:334` — `feature` is the `DungeonGlobalBasicChests`.
    if !can_generate_feature_area(
        world,
        fp,
        x,
        y,
        1,
        super::dungeon_features::FeatureKind::BasicChests,
        entrance,
        entrance_type,
        feature_bounds,
    ) {
        return false;
    }
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let (item, style) = loot.take(y, world.world_surface, remix);
    let flags = chest_flags(world);
    let placed = with_pass_rng(r, |pr| {
        super::buried_chest::add_buried_chest_with_generating_dungeon(
            world,
            x,
            y,
            item,
            false,
            style,
            false,
            21,
            world.world_surface,
            world.rock_layer,
            flags,
            500,
            0,
            hell,
            &super::HELL_CHEST_ITEMS_CLASSIC,
            pr,
            true,
        )
    });
    if placed.is_some() {
        loot.advance();
    }
    // `DungeonGlobalBasicChests`: the placed chest carries the rolled main
    // item (`WorldGen.cs:36645-36649`, `chest.item[itemIndex]
    // .SetDefaults(num10)`), so the stocking seam runs right after the
    // placement — every other ported site does the same.
    if let Some(p) = placed {
        let inner = r.take_inner();
        let mut pr = super::noise::PassRng(inner);
        super::chest_stock::stock_placed_chest_resolved(
            world,
            stock.as_deref_mut(),
            &mut pr,
            p.x,
            p.y,
            // A10-0078 / WorldGen.cs:36439,36505,36531: chest_style is the
            // caller's ARGUMENT (`style`), not the core-resolved num9.
            style,
            p.style,
            p.kind,
            p.main_item,
            false,
            Some(p.plain_wood),
            p.flag12,
            // A10-0040: carry the core-resolved flag2 (ice arm incl. 997/52).
            p.flag2,
        );
        r.restore_inner(pr.0);
        return true;
    }
    false
}

/// `DungeonGlobalBasicChests.BasicChests`
/// (`DungeonGlobalBasicChests.cs:21-34`): up to 1000 chest attempts per room.
fn place_basic_chests(
    world: &mut World,
    fp: &super::dungeon_features::DungeonFootprint,
    rooms: &[DungeonRoomRecord],
    r: &mut HallSeed,
    entrance: Option<(i32, i32, i32, i32)>,
    entrance_type: DungeonEntranceType,
    feature_bounds: &[(i32, i32, i32, i32)],
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) {
    let mut loot = DungeonLootCycle::new();
    let mut hell = 0usize;
    for room in rooms {
        for _ in 0..1000 {
            if generate_regular_chest(
                world,
                fp,
                room,
                &mut loot,
                r,
                &mut hell,
                entrance,
                entrance_type,
                feature_bounds,
                stock.as_deref_mut(),
            ) {
                break;
            }
        }
    }
}

/// `DungeonGlobalBiomeChests.GenerateFeature` (`DungeonGlobalBiomeChests.cs:15-28`):
/// a `DualDungeon` runs `BiomeChests_DualDungeons` (`:30-102`); every other
/// dungeon runs `BiomeChests` (`:104-180`), the five (six under drunk) biome
/// chests in the dungeon bounds.
fn place_biome_chests(
    world: &mut World,
    fp: &super::dungeon_features::DungeonFootprint,
    rooms: &[DungeonRoomRecord],
    entrance: Option<(i32, i32, i32, i32)>,
    entrance_type: DungeonEntranceType,
    feature_bounds: &[(i32, i32, i32, i32)],
    r: &mut HallSeed,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) {
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS)
    {
        place_biome_chests_dual(
            world,
            fp,
            rooms,
            entrance,
            entrance_type,
            feature_bounds,
            r,
            stock,
        );
        return;
    }
    // Classic `BiomeChests` (`DungeonGlobalBiomeChests.cs:104-180`) tests only
    // `data.dungeonEntrance.Bounds.Contains` — the generated `DungeonWindow`
    // boxes are not consulted on this arm.
    let num = if world.seeds.contains(crate::seeds::SeedFlags::DRUNK) {
        6
    } else {
        5
    };
    let flags = chest_flags(world);
    let mut hell = 0usize;
    for i in 0..num {
        let mut done = false;
        let mut tries = 1000;
        while !done {
            tries -= 1;
            if tries <= 0 {
                break;
            }
            let x = r.range_i(fp.left, fp.right);
            let y = r.range_i(world.world_surface as i32, fp.bottom);
            if entrance.is_some_and(|e| x >= e.0 && x < e.2 && y >= e.1 && y < e.3)
                || !super::dungeon_features::is_dungeon_wall(
                    world.tiles[world.index(x, y)].wall,
                )
                || active(world, x, y)
            {
                continue;
            }
            let (mut tile, mut style, mut item) = (21u16, 0i32, 0u16);
            match i % num {
                0 => {
                    style = 23;
                    item = 1156;
                }
                1 => {
                    if !world.crimson {
                        style = 24;
                        item = 1571;
                    } else {
                        style = 25;
                        item = 1569;
                    }
                }
                2 => {
                    style = 26;
                    item = 1260;
                }
                3 => {
                    style = 27;
                    item = 1572;
                }
                4 => {
                    tile = 467;
                    style = 13;
                    item = 4607;
                }
                _ => {
                    if world.crimson {
                        style = 24;
                        item = 1571;
                    } else {
                        style = 25;
                        item = 1569;
                    }
                }
            }
            let placed = with_pass_rng(r, |pr| {
                super::buried_chest::add_buried_chest_with_generating_dungeon(
                    world,
                    x,
                    y,
                    item,
                    false,
                    style,
                    false,
                    tile,
                    world.world_surface,
                    world.rock_layer,
                    flags,
                    500,
                    0,
                    &mut hell,
                    &super::HELL_CHEST_ITEMS_CLASSIC,
                    pr,
                    true,
                )
            });
            done = placed.is_some();
            // `DungeonGlobalBiomeChests.cs:131-175/177`: the locked biome chest's
            // unique weapon is the caller's `mainItemInChest`, so it rides the
            // stocking seam exactly like the regular chests — at the anchor
            // `AddBuriedChest` actually placed (`WorldGen.cs:36305-36381`: the
            // scan walks down to the first `SolidTile` `num7` and anchors the
            // chest at `(i - 1, num7 - 2)`), not at the sampled air cell.
            if let Some(p) = placed {
                let inner = r.take_inner();
                let mut pr = super::noise::PassRng(inner);
                super::chest_stock::stock_placed_chest_resolved(
                    world,
                    stock.as_deref_mut(),
                    &mut pr,
                    p.x,
                    p.y,
                    // A10-0078 / WorldGen.cs:36439,36505,36531: chest_style is the
                    // caller's ARGUMENT (`style`), not the core-resolved num9.
                    style,
                    p.style,
                    p.kind,
                    p.main_item,
                    false,
                    Some(p.plain_wood),
                    p.flag12,
                    // A10-0040: carry the core-resolved flag2 (ice arm incl. 997/52).
                    p.flag2,
                );
                r.restore_inner(pr.0);
            }
        }
    }
}

/// `DungeonGenerationStyles` biome-chest fields for a dual room's style id
/// (`DungeonGenerationStyles.cs:227-678`; `DungeonGenerationStyleData.cs:43-49`):
/// the `(chestTileType, LockedBiomeChestStyle, BiomeChestLootItemType)`
/// `DungeonUtils.GenerateDungeonBiomeChest` reads (`DungeonUtils.cs:301-316`).
/// `locked` defaults to `true`, so `LockedBiomeChestStyle` wins; styles whose
/// row carries `-1` (0, 1, 7, 9, 10, 11-15) return `None` (the `num3 == 0`
/// early-out, `:317-320`).
fn biome_chest_style_row(style: u8) -> Option<(u16, i32, u16)> {
    Some(match style {
        8 => (21, 23, 1156),  // Jungle: locked 23, loot 1156
        4 => (21, 24, 1571),  // Corruption: locked 24, loot 1571
        5 => (21, 25, 1569),  // Crimson: locked 25, loot 1569
        6 => (21, 26, 1260),  // Hallow: locked 26, loot 1260
        2 => (21, 27, 1572),  // Snow: locked 27, loot 1572
        3 => (467, 13, 4607), // Desert: locked 13, tile 467, loot 4607
        _ => return None,
    })
}

/// `DungeonGlobalBiomeChests.BiomeChests_DualDungeons`
/// (`DungeonGlobalBiomeChests.cs:30-102`): the style list
/// `[8, crimson ? 5 : 4, 6, 2, 3]` (+ `crimson ? 4 : 5` under drunk) walks
/// each style's rooms — 50 `DualDungeons_TryGenerateBiomeChestInRoom` tries on
/// the `BiomeDungeonRoom` slot (`array2`), then up to `30 * rooms` random
/// picks from the style's room list (`genRand.Next(list2.Count)`, the picked
/// room removed after the attempt, break on success).
///
/// The port has no `BiomeDungeonRoom` and its crawler is still the legacy
/// provider, so every record is a non-biome room (`array2` stays empty) and
/// its `style` is 0 — the style list finds no matching rooms and the dual arm
/// places nothing (the C# `list2 == null` arms), while the classic 5/6 loop no
/// longer runs on dual worlds.
#[allow(clippy::too_many_arguments)]
fn place_biome_chests_dual(
    world: &mut World,
    fp: &super::dungeon_features::DungeonFootprint,
    rooms: &[DungeonRoomRecord],
    entrance: Option<(i32, i32, i32, i32)>,
    entrance_type: DungeonEntranceType,
    feature_bounds: &[(i32, i32, i32, i32)],
    r: &mut HallSeed,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) {
    let mut list: Vec<u8> = vec![8, if world.crimson { 5 } else { 4 }, 6, 2, 3];
    if world.seeds.contains(crate::seeds::SeedFlags::DRUNK) {
        list.push(if world.crimson { 4 } else { 5 });
    }
    let flags = chest_flags(world);
    let mut hell = 0usize;
    // `:43-58` — `array2[style]` (BiomeDungeonRoom, always empty here) and
    // `array[style]` (every other room), indexed by `StyleData.Style` 0..16.
    let mut by_style: Vec<Vec<usize>> = vec![Vec::new(); 16];
    for (i, room) in rooms.iter().enumerate() {
        if let Some(slot) = by_style.get_mut(room.style as usize) {
            slot.push(i);
        }
    }
    for &style in &list {
        let Some(list2) = by_style.get_mut(style as usize) else {
            continue;
        };
        if list2.is_empty() {
            continue;
        }
        // `:86-100` — `num3 = 30 * list2.Count`; pick `list2[Next(Count)]`,
        // try the room's biome chest, remove the picked room, stop on success.
        let mut num3 = 30 * list2.len() as i32;
        while num3 > 0 && !list2.is_empty() {
            num3 -= 1;
            let idx = r.next(list2.len() as u32) as usize;
            let room_idx = list2[idx];
            let placed = try_generate_biome_chest_in_room(
                world,
                fp,
                &rooms[room_idx],
                style,
                entrance,
                entrance_type,
                feature_bounds,
                r,
                &mut hell,
                flags,
                &mut stock,
            );
            list2.remove(idx);
            if placed {
                break;
            }
        }
    }
}

/// `LegacyDungeonRoom.DualDungeons_TryGenerateBiomeChestInRoom`
/// (`Rooms/LegacyDungeonRoom.cs:91-102`) → `DungeonUtils.GenerateDungeonBiomeChest`
/// (`DungeonUtils.cs:291-323`): the two `NextDouble` draws over the
/// `(strength * 0.4)` box around the room end, the
/// `CanGenerateFeatureInArea(feature, x, y, 1)` veto, the style's biome chest
/// row and `AddBuriedChest`.
#[allow(clippy::too_many_arguments)]
fn try_generate_biome_chest_in_room(
    world: &mut World,
    fp: &super::dungeon_features::DungeonFootprint,
    room: &DungeonRoomRecord,
    style: u8,
    entrance: Option<(i32, i32, i32, i32)>,
    entrance_type: DungeonEntranceType,
    feature_bounds: &[(i32, i32, i32, i32)],
    r: &mut HallSeed,
    hell: &mut usize,
    flags: super::buried_chest::ChestSeedFlags,
    stock: &mut Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> bool {
    let num = (room.strength as f32 * 0.4) as i32;
    let min_x = room.end.0 - num;
    let max_x = room.end.0 + num;
    let min_y = room.end.1 - num;
    let max_y = room.end.1 + num;
    let x = (min_x as f64 + (max_x - min_x) as f64 * r.next_double()) as i32;
    let y = (min_y as f64 + (max_y - min_y) as f64 * r.next_double()) as i32;
    if !can_generate_feature_area(
        world,
        fp,
        x,
        y,
        1,
        super::dungeon_features::FeatureKind::BiomeChests,
        entrance,
        entrance_type,
        feature_bounds,
    ) {
        return false;
    }
    let Some((tile, chest_style, item)) = biome_chest_style_row(style) else {
        return false;
    };
    let placed = with_pass_rng(r, |pr| {
        super::buried_chest::add_buried_chest_with_generating_dungeon(
            world,
            x,
            y,
            item,
            false,
            chest_style,
            false,
            tile,
            world.world_surface,
            world.rock_layer,
            flags,
            500,
            0,
            hell,
            &super::HELL_CHEST_ITEMS_CLASSIC,
            pr,
            true,
        )
    });
    if let Some(p) = placed {
        let inner = r.take_inner();
        let mut pr = super::noise::PassRng(inner);
        super::chest_stock::stock_placed_chest_resolved(
            world,
            stock.as_deref_mut(),
            &mut pr,
            p.x,
            p.y,
            // A10-0078 / WorldGen.cs:36439,36505,36531: chest_style is the
            // caller's ARGUMENT (`chest_style`), not the core-resolved num9.
            chest_style,
            p.style,
            p.kind,
            p.main_item,
            false,
            Some(p.plain_wood),
            p.flag12,
            // A10-0040: carry the core-resolved flag2 (ice arm incl. 997/52).
            p.flag2,
        );
        r.restore_inner(pr.0);
        return true;
    }
    false
}

fn scroll_order_door_style(colour: DungeonColor) -> i32 {
    match colour {
        DungeonColor::Green => 17,
        DungeonColor::Pink => 18,
        DungeonColor::Blue => 16,
    }
}

fn colour_platform_style(colour: DungeonColor) -> i32 {
    // `SetupDungeonDataVariables` `:238-255`: default (Blue) 1384 → style 6,
    // Green 1386 → 8, Pink 1385 → 7.
    match colour {
        DungeonColor::Green => 8,
        DungeonColor::Pink => 7,
        DungeonColor::Blue => 6,
    }
}

/// `chandelierItemType` (`DungeonCrawler.cs:236-254`: Blue 2652, Green 2653,
/// Pink 2654) through `Item.cs:25774-25783` (`placeStyle = 27 + type - 2652`).
fn chandelier_style_for_colour(colour: DungeonColor) -> i32 {
    match colour {
        DungeonColor::Green => 28,
        DungeonColor::Pink => 29,
        DungeonColor::Blue => 27,
    }
}

/// The accumulated `data.dungeonBounds` from the generated records — the union
/// of every room's `OuterBounds` and every hall's `Bounds`, i.e. the outer
/// brick boxes (`LegacyDungeonHall.cs:737-738`, `LegacyDungeonRoom.cs:243-249`).
/// The C# `DungeonBounds` starts empty and every hall/room step calls
/// `UpdateBounds(...)`; the room arm subtracts one from its max corners
/// (`num8 - 1`, `num10 - 1`), which the walk records already carry. The
/// entrance-hall shell rects are unioned by the caller (see
/// [`generate_dungeon`], `LegacyEntranceDungeonHall.cs:146`). Returns `None`
/// only when the walk produced no records (degenerate). Every edge is clamped
/// to `[10, max - 10]` through the port's `DungeonBounds` setters.
///
/// D3: this is the rectangle the feature passes sample and MUST NOT be
/// re-derived from the painted cells — the old `DungeonFootprint::scan`
/// (wall-cell bounding box) shifted every feature coordinate.
fn accumulated_dungeon_bounds(
    rooms: &[DungeonRoomRecord],
    halls: &[DungeonHallRecord],
    wall: u16,
    cracked: u16,
    world: &World,
) -> Option<super::dungeon_features::DungeonFootprint> {
    let mut left = i32::MAX;
    let mut top = i32::MAX;
    let mut right = i32::MIN;
    let mut bottom = i32::MIN;
    for room in rooms {
        left = left.min(room.outer.0);
        top = top.min(room.outer.1);
        right = right.max(room.outer.2);
        bottom = bottom.max(room.outer.3);
    }
    for hall in halls {
        left = left.min(hall.bounds.0);
        top = top.min(hall.bounds.1);
        right = right.max(hall.bounds.2);
        bottom = bottom.max(hall.bounds.3);
    }
    if left > right || top > bottom {
        return None;
    }
    // `DungeonBounds`' setters clamp every edge to `[10, max - 10]`
    // (`DungeonBounds.cs:53-99`); the raw hull union is written through
    // `SetBounds` so the feature passes (`Next(Left, Right)`,
    // `Next(worldSurface, Bottom)`) sample the clamped rectangle. The seed
    // point and entrance-hall rects are unioned by the caller.
    let mut bounds = super::dungeon_bounds::DungeonBounds::new(world.width, world.height);
    bounds.set_bounds(left, top, right, bottom);
    Some(super::dungeon_features::DungeonFootprint {
        left: bounds.left(),
        top: bounds.top(),
        right: bounds.right(),
        bottom: bounds.bottom(),
        wall,
        cracked,
    })
}

/// `DungeonBounds.UpdateBounds(int, int, int, int)` (`DungeonBounds.cs:290-308`):
/// grow each edge only when the rect passes it; the setters clamp to
/// `[10, max - 10]` (`:53-99`).
pub(crate) fn update_bounds_rect(
    bounds: &mut super::dungeon_bounds::DungeonBounds,
    rect: (i32, i32, i32, i32),
) {
    if rect.0 < bounds.left() {
        bounds.set_left(rect.0);
    }
    if rect.2 > bounds.right() {
        bounds.set_right(rect.2);
    }
    if rect.1 < bounds.top() {
        bounds.set_top(rect.1);
    }
    if rect.3 > bounds.bottom() {
        bounds.set_bottom(rect.3);
    }
}

/// Seed point + room/hall hull for `data.dungeonBounds`:
/// `DungeonCrawler.cs:373` runs `SetBounds(x, y, x, y)` at the `MakeDungeon`
/// origin before the crawl, so `CalculateHitbox` bumps a degenerate
/// Right/Bottom by +1; the room/hall hull then unions through `UpdateBounds`.
fn seeded_dungeon_bounds(
    world: &World,
    fp: super::dungeon_features::DungeonFootprint,
    dungeon_location: i32,
    start_row: i32,
) -> super::dungeon_bounds::DungeonBounds {
    let mut bounds = super::dungeon_bounds::DungeonBounds::new(world.width, world.height);
    bounds.set_bounds(dungeon_location, start_row, dungeon_location, start_row);
    update_bounds_rect(&mut bounds, (fp.left, fp.top, fp.right, fp.bottom));
    bounds
}

/// `data.dungeonBounds.Inflate(25)` (`DungeonCrawler.cs:513-514`), clamped to the
/// world: the box the Lights/Traps/Furniture/Paintings/Banners/LateDual passes
/// sample.
fn inflate_bounds(
    fp: super::dungeon_features::DungeonFootprint,
    width: i32,
    height: i32,
) -> super::dungeon_features::DungeonFootprint {
    // `DungeonBounds.Inflate` (`DungeonBounds.cs:108-111`) calls `SetBounds`, so
    // the setters re-clamp the inflated edges to `[10, max - 10]`.
    let mut bounds = super::dungeon_bounds::DungeonBounds::new(width, height);
    bounds.set_bounds(fp.left, fp.top, fp.right, fp.bottom);
    bounds.inflate(25);
    super::dungeon_features::DungeonFootprint {
        left: bounds.left(),
        right: bounds.right(),
        top: bounds.top(),
        bottom: bounds.bottom(),
        wall: fp.wall,
        cracked: fp.cracked,
    }
}

/// dungeon_2413 compatibility entry: the pipeline still calls this 4-argument
/// signature and expects the whole `SetupDungeonGenVarVariables` prefix to be
/// drawn on its own `HallSeed` (D1). Roll the setup on that stream — through
/// the pass RNG the roll consumes — then hand the values to
/// [`generate_dungeon_with_setup`]. This preserves the original draw order on
/// the Dungeon stream, so the unchanged `step_dungeon` keeps compiling and
/// generating identical worlds until it flips to publishing the Dunes-pass
/// setup and calls the `_with_setup` entry directly.
pub fn generate_dungeon(
    world: &mut World,
    x0: i32,
    surface_y: i32,
    r: &mut HallSeed,
) -> (i32, i32, i32) {
    let surface_is_in_space = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::SURFACE_IS_IN_SPACE);
    let mut pass = super::noise::PassRng(r.take_inner());
    let setup = DungeonGenVarSetup::roll(
        &mut pass,
        world.seeds,
        world.crimson,
        surface_is_in_space,
    );
    r.restore_inner(pass.0);
    // The 4-argument compatibility entry has no stocking hook — the live
    // pipeline caller (`pipeline.rs:3328`) must hand `Streams.chest_stock`
    // through, see `generate_dungeon_with_setup`.
    generate_dungeon_with_setup(world, x0, surface_y, 0, r, &setup, None)
}

/// The full `MakeDungeon` + the pregen setup pass over the port's world: the
/// `SetupDungeonGenVarVariables`/`SetupDungeonDataVariables` rolls
/// (`DungeonCrawler.cs:54-338`), the `WorldGen.cs:14768-14812` start-row search,
/// `MakeDungeon` (`DungeonCrawler.cs:351-529`) and the feature tail (`:496-526`).
///
/// Draw order on the port's `Dungeon` pass stream (D1: the crawler rides
/// `WorldGen.genRand` — the pass's fresh `UnifiedRandom(worldSeed)` continued
/// through every draw, `DungeonCrawler.cs:342`): the light styles (`:256-287`) →
/// the precalc position search (`:288-337`, Dome/Tower only) → the mid-crust
/// start row
/// (`WorldGen.cs:14769`) → the strength/step rolls (`:374-381`) → the layout
/// (the provider's `Next(20)` when precalculating,
/// `LegacyDungeonLayoutProvider.cs:27`) → the entrance-hall loop (`:405-453`,
/// a fresh `Next()` seed per segment at `:532`) → the discarded `Next()` of
/// `MakeDungeon_GetEntranceSettings(pre, data)` (`:843`) → the feature tail.
///
/// Returns the `.wld` entrance anchor `(x, y)` the pipeline stamps as
/// `Main.dungeonX/dungeonY`, plus the final `generatingDungeonPositionX`
/// (the dungeon's entrance-hall end column, `DungeonCrawler.cs:419`). The Legacy entrance (`DungeonEntranceType::
/// Legacy`, the un-precalculated type) now runs its real geometry
/// ([`legacy_entrance`], `LegacyDungeonEntrance.cs:31-708`) and its `Bounds`
/// feed the biome-chest veto; the precalculated Dome/Tower entrance bodies
/// run in `worldgen::dungeon_entrances` (`DomeDungeonEntrance.cs:40-483`,
/// `TowerDungeonEntrance.cs:40-505`, A06-0009) and return their real
/// `Bounds.CalculateHitbox()` plus the window veto boxes.
///
/// D-6 (research `A2-A3-A9`): the dungeon column is the deterministic
/// rightmost value from the spans step (`worldgen/biomes.rs:98`), while
/// vanilla draws `Next(0.8w, rightBeachStart-50)` (`WorldGen.cs:11443-11447`).
/// [`dungeon_location_draw`] ports the formula unwired; moving the draw is
/// the A5/A6 `dungeonSide` lane and re-pins both world hashes, so this
/// generator deliberately keeps the pinned column.
///
/// The `SetupDungeonGenVarVariables` values (`DungeonCrawler.cs:54-213`) arrive
/// pre-rolled as `setup`: the Dunes pass runs those draws on its own stream
/// (`WorldGen.cs:11519`, dungeon_2413), so this pass must not re-draw them.
///
/// `current_dungeon` is `GenVars.CurrentDungeon` (0-based; dungeon 1 on a
/// `dualDungeons` world): the style list (`DungeonCrawler.cs:111-127`) chooses
/// its quad by `current_dungeon % 2`.
/// Per-dungeon `SetupDungeonDataVariables` (`DungeonCrawler.cs:213-349`)
/// products pre-rolled for every dungeon at the head of the Dungeon pass
/// (`WorldGen.cs:14832-14836`, c31275/c31276): the light styles, the (maybe
/// reset) entrance type/settings, the precalc entrance position and the
/// (possibly relocated) dungeon column.
#[derive(Clone, Debug)]
pub struct DungeonDataVariables {
    pub styles: super::dungeon_features::DungeonLightStyles,
    pub entrance_type: DungeonEntranceType,
    pub pregen: PreGenEntranceSettings,
    pub entrance_pos: Option<(i32, i32)>,
    pub dungeon_location: i32,
}

/// `DungeonCrawler.SetupDungeonDataVariables` (`DungeonCrawler.cs:213-349`)
/// for one dungeon: the shelf/lantern/skewed rolls, then the precalc entrance
/// position search (Dome/Tower only). Draws on the Dungeon-pass stream `r`
/// (`genRand`).
pub fn roll_dungeon_data_variables(
    world: &World,
    x0: i32,
    setup: &DungeonGenVarSetup,
    r: &mut HallSeed,
) -> DungeonDataVariables {
    let dual = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    let color = setup.color;
    let wall = setup.brick_wall;
    let mut entrance_type = setup.entrance_type;
    let mut pregen = pregen_entrance_settings(entrance_type, dual, setup.pregen_seed);
    let styles = super::dungeon_features::DungeonLightStyles::roll(
        wall,
        chandelier_style_for_colour(color),
        r,
    );
    let mut dungeon_location = x0;
    let mut entrance_pos: Option<(i32, i32)> = None;
    if pregen.precalculate_position {
        match search_entrance_position(
            world,
            dungeon_location,
            pregen.rough_height,
            pregen.buried_entrance_y_offset,
            dual,
            r,
        ) {
            Some((pos, loc)) => {
                entrance_pos = Some(pos);
                dungeon_location = loc;
            }
            None => {
                entrance_type = DungeonEntranceType::Legacy;
                pregen = pregen_entrance_settings(entrance_type, dual, r.next_i32());
            }
        }
    }
    DungeonDataVariables {
        styles,
        entrance_type,
        pregen,
        entrance_pos,
        dungeon_location,
    }
}

pub fn generate_dungeon_with_setup(
    world: &mut World,
    x0: i32,
    surface_y: i32,
    current_dungeon: i32,
    r: &mut HallSeed,
    setup: &DungeonGenVarSetup,
    stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> (i32, i32, i32) {
    // Compatibility entry: roll `SetupDungeonDataVariables` for this dungeon
    // alone. `step_dungeon` pre-rolls every dungeon up front
    // (`WorldGen.cs:14832-14836`) and calls `_with_data_variables`.
    let vars = roll_dungeon_data_variables(world, x0, setup, r);
    generate_dungeon_with_data_variables(
        world,
        x0,
        surface_y,
        current_dungeon,
        r,
        setup,
        &vars,
        stock,
        None,
    )
}

/// `DungeonUtils.UpdateDungeonProgress` (`DungeonUtils.cs:1650-1665`,
/// `DungeonCrawler.cs:365-527`): a mid-step `progress.Message` +
/// `progress.Set(percentile)` while `MakeDungeon` advances.
fn emit_dungeon_progress<'p, 'h>(
    progress: &mut Option<&'p mut (dyn super::pipeline::GenProgressHook + 'h)>,
    key: &'static str,
    fraction: f64,
) {
    if let Some(h) = progress.as_mut() {
        h.mid_step_progress(super::progress::PassMessage::Key(key), Some(fraction));
    }
}

/// [`generate_dungeon_with_setup`] with the per-dungeon
/// `SetupDungeonDataVariables` products already rolled (`vars`).
#[allow(clippy::too_many_arguments)]
pub fn generate_dungeon_with_data_variables<'p, 'h>(
    world: &mut World,
    _x0: i32,
    surface_y: i32,
    current_dungeon: i32,
    r: &mut HallSeed,
    setup: &DungeonGenVarSetup,
    vars: &DungeonDataVariables,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
    mut progress: Option<&'p mut (dyn super::pipeline::GenProgressHook + 'h)>,
) -> (i32, i32, i32) {
    let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    let no_surface = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::NO_SURFACE);
    let dual = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    let surface_is_in_space = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::SURFACE_IS_IN_SPACE);
    let surface_is_desert = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::SURFACE_IS_DESERT);

    // `SetupDungeonGenVarVariables` (`DungeonCrawler.cs:54-213`) runs on the
    // Dunes pass stream (`WorldGen.cs:11519`), and `SetupDungeonDataVariables`
    // (`:213-349`) arrives pre-rolled in `vars` (c31275/c31276).
    let color = setup.color;
    let brick = color.brick_tile();
    let cracked = color.cracked_tile();
    let wall = setup.brick_wall;
    let styles = vars.styles;
    let entrance_type = vars.entrance_type;
    let pregen = vars.pregen;
    let entrance_pos = vars.entrance_pos;
    let dungeon_location = vars.dungeon_location;
    // The pregen settings feed `GenerateEntrance`
    // (`DungeonCrawler.cs:474`); `pregen.random_seed` is the entrance's own
    // `UnifiedRandom` seed (`:823`).
    let _ = pregen.entrance_type;

    // `WorldGen.cs:14769` — the layout start row (mid-crust + `Next(-200,200)`
    // + the solid search; drunk pins `worldSurface + 70`).
    let start_row = dungeon_start_row(world, dungeon_location, r);

    // `WorldGen.cs:14878-14881` — `DungeonDesertCleanup(dungeonLocation)` runs
    // right before `MakeDungeon` on a surfaceIsDesert world (c31278).
    if surface_is_desert {
        dungeon_desert_cleanup(
            world,
            dungeon_location,
            pregen.buried_entrance_sand_dugout_y_offset,
            r,
        );
    }

    // A06-0048 / `DungeonCrawler.cs:369`: `WorldGen.SetCrackedBrickSolidity(
    // solid: false)` at the head of `MakeDungeon` — cracked bricks 481-483
    // are non-solid for the whole dungeon pass and subsequent passes until
    // `SmoothWorld` flips the live slot back (`step_slopes` / `:16521`).
    world.tile_solid_481 = false;

    // `MakeDungeon` `:374-381` — the four strength rolls, then the step count.
    let setup = DungeonSetup::roll(&mut |lo, hi| r.range(lo, hi), world.width);

    // `LegacyDungeonLayoutProvider.cs:27-28` — a precalculated entrance
    // overrides the layout origin to just below the surface entrance (the
    // `Next(20)` draw); the Legacy arm starts at the searched row.
    let (layout_x, layout_y) = match entrance_pos {
        Some((ex, ey)) => (ex - 10 + r.next(20) as i32, ey + 30),
        None => (dungeon_location, start_row),
    };
    // `DungeonCrawler.cs:111-183` — the current dungeon's
    // `dungeonGenerationStyles` + augmented `isDungeonTile`/`isDungeonWall`
    // sets the hall/room place gates read (`CurrentDungeon % 2` picks the quad).
    let place_ctx = DungeonPlaceCtx::build(world, brick, cracked, wall, current_dungeon);
    let (mut rooms, mut halls) = crawl_layout(
        world,
        &place_ctx,
        layout_x,
        layout_y,
        setup.steps,
        brick,
        cracked,
        wall,
        world.height,
        r,
    );

    // `DungeonCrawler.cs:389` — `globalFeatureScalar` is snapped right after
    // the layout (`dungeonRooms.Count`), BEFORE the entrance walk's injected
    // rooms join the list at `:456-461`.
    let layout_room_count = rooms.len();
    // `DungeonCrawler.cs:383-389` — `globalFeatureScalar` is 1.0 on a classic
    // dungeon and `Math.Max(1.0, dungeonRooms.Count / 20.0)` under
    // `DualDungeon`; every global feature pass (Spikes/Lights/Traps/Ground
    // furniture/Paintings/Banners) scales its budget by it.
    let global_feature_scalar = if dual {
        (layout_room_count as f64 / 20.0).max(1.0)
    } else {
        1.0
    };

    // `DungeonCrawler.cs:379-401` — the topmost generated room's centre/top is
    // the entrance-hall start point and the feature tail's
    // `generatingDungeonPositionY`.
    let (gen_x, gen_y) = topmost_room_position(&rooms, dual);

    // `:405-417` — the entrance target and the initial `amountPassed = dist`.
    // A precalc entrance carries the searched surface position; a Legacy or
    // drunk/noSurface world targets the surface row (the drunk arms pin the
    // layout start and skip the walk at `:411-413`).
    let entrance_anchor = if let Some(p) = entrance_pos {
        p
    } else if drunk || no_surface {
        (dungeon_location, start_row)
    } else {
        (dungeon_location, surface_y)
    };
    // `:436-437` — `double num2 = (flag ? dungeonEntrancePosition
    // .Distance(currentPos) : 0.0); int amountPassed = (int)num2;`: only the
    // precalculated arm carries a distance (kept as f64 for the `:556` Lerp),
    // the Legacy walk runs with 0.
    let dist = if entrance_pos.is_some() {
        let dist_x = (entrance_anchor.0 - gen_x) as f64;
        let dist_y = (entrance_anchor.1 - gen_y) as f64;
        (dist_x * dist_x + dist_y * dist_y).sqrt()
    } else {
        0.0
    };
    let mut amount_passed = dist as i32;
    // `:423-434` — `createdDungeonEntranceOnSurface` starts false, then the
    // precalculated-entrance + surfaceIsDesert + DualDungeon promotion
    // (`:427-430`) and the drunk/noSurface arm (`:431-434`).
    let mut created_on_surface = entrance_starts_on_surface(
        entrance_pos.is_some(),
        surface_is_desert,
        dual,
        drunk,
        no_surface,
    );
    emit_dungeon_progress(
        &mut progress,
        "WorldGeneration.DungeonEntranceHallway",
        0.65,
    );
    let mut current = (gen_x as f64, gen_y as f64);
    // `genVars.generatingDungeonPositionX/Y`: the int pair the C# writes in
    // `LegacyEntranceDungeonHall.cs:367-368` (the walked end, truncated), read
    // by the `:450` row test, the `:455-461` injection and the `:474` entrance.
    // Separate from `currentPos` (`current`), which the precalc wrapper keeps
    // as the fractional Lerp target (`DungeonCrawler.cs:573`).
    let mut gen_pos = (gen_x, gen_y);
    // `LegacyEntranceDungeonHall.cs:146` — every entrance-hall step unions its
    // shell rect into the shared `data.dungeonBounds` (see B12).
    let mut entrance_bounds: Option<(i32, i32, i32, i32)> = None;
    // `LegacyEntranceDungeonHall.cs:319-335` — the precalculated entrance
    // hall's `dungeonPlatformData` shelf records, appended during the walk
    // (chronologically BEFORE the rooms/halls scan and the entrance's own
    // record in C#).
    let mut entrance_platforms: Vec<DungeonPlatformRecord> = Vec::new();
    // `:424` — the entrance walk re-arms `roomDelay = 5` before the loop.
    let mut room_delay = 5i32;
    // `dungeonData.lastDungeonHall` survives the layout walk and every hall
    // (the injected ones included) re-arms it (`LegacyDungeonHall.cs:504`);
    // the layout's last hall wrote its own start direction.
    let mut last_hall = halls.last().map_or((0.0, 0.0), |h| h.start_dir);
    let mut tries = 100;
    while !created_on_surface {
        tries -= 1;
        if tries <= 0 {
            break;
        }
        // `:446-449` — the delay counts down on EVERY iteration.
        if room_delay > 0 {
            room_delay -= 1;
        }
        // `:450-464` — the roomDelay harvest. The `Next(5)` is drawn only
        // while the delay reads 0 (the C# `&&` short-circuits), and the rows
        // test reads the INT `genVars.generatingDungeonPositionY` (written as
        // `(int)val.Y` by `GenerateHall`, `LegacyEntranceDungeonHall.cs:368`)
        // — not the fractional `currentPos` the precalc wrapper keeps for the
        // next Lerp (`DungeonCrawler.cs:573`).
        if room_delay == 0
            && r.next(5) == 0
            && (gen_pos.1 as f64) > world.world_surface + 100.0
        {
            room_delay = 10;
            let mut inject_pos = (gen_pos.0 as f64, gen_pos.1 as f64);
            inject_entrance_hall_and_room(
                world,
                &place_ctx,
                &mut inject_pos,
                brick,
                cracked,
                wall,
                &mut last_hall,
                r,
                &mut rooms,
                &mut halls,
            );
        }
        let (end, walked, surface) = if entrance_pos.is_some() {
            // `:465-468` — `MakeDungeon_GenerateNextEntranceHall_Precalculated`.
            walk_entrance_hall(
                world,
                &place_ctx,
                current,
                (entrance_anchor.0 as f64, entrance_anchor.1 as f64),
                dist,
                &mut amount_passed,
                setup.entrance_strength_x,
                brick,
                cracked,
                wall,
                world.height,
                &mut entrance_bounds,
                &mut entrance_platforms,
                r,
            )
        } else {
            // `:469-472` — `MakeDungeon_GenerateNextEntranceHall_Legacy`:
            // the `:537` seed draw, then the un-precalculated hall.
            let seed = r.next_i32();
            let mut hr = HallSeed::from_i32(seed);
            let (e, s) = legacy_entrance_hall(
                world,
                &place_ctx,
                current,
                gen_x,
                setup.entrance_strength_x,
                setup.entrance_strength_x2,
                setup.entrance_strength_y2,
                styles.use_skewed,
                world
                    .micro_seeds
                    .contains(crate::seeds::MicroSeedFlags::SURFACE_IS_DESERT),
                drunk || no_surface,
                brick,
                cracked,
                wall,
                &mut entrance_bounds,
                &mut hr,
                r,
            );
            // The legacy arm's `(int)val` end (`:367-368`) is both the
            // `generatingDungeonPosition` pair and the stored position.
            (e, (e.0 as i32, e.1 as i32), s)
        };
        // The precalc arm keeps the wrapper's f64 `currentPos = val`
        // (`DungeonCrawler.cs:573`) for the next Lerp while `gen_pos` carries
        // the walked `(int)val` (`LegacyEntranceDungeonHall.cs:367-368`).
        current = end;
        gen_pos = walked;
        if surface {
            created_on_surface = true;
        }
    }

    // `MakeDungeon` `:454` → `MakeDungeon_GetEntranceSettings(pre, data)`:
    // `:843` draws another `Next()`, discarded because `:785` overwrites the
    // settings' seed with the pregen one.
    let _discarded_entrance_seed = r.next_i32();

    // `:474` — `MakeDungeon_GetEntrance(MakeDungeon_GetEntranceSettings(pre,
    // data)).GenerateEntrance(data, generatingDungeonPositionX,
    // generatingDungeonPositionY)`. The entrance runs at the crawl's CURRENT
    // position (the last entrance-hall step moved `generatingDungeonPosition`)
    // on its own `UnifiedRandom(preSettings.RandomSeed)` stream
    // (`LegacyDungeonEntrance.cs:82`, `DomeDungeonEntrance.cs:42`,
    // `TowerDungeonEntrance.cs:42`). The entrance's `GenerateEntrance(data, i, j)`
    // runs at the walked `generatingDungeonPosition` (`gen_pos`).
    let (anchor_x, anchor_y) = gen_pos;
    let mut entrance_shared_top: Option<i32> = None;
    let mut entrance_shared_rect: Option<(i32, i32, i32, i32)> = None;
    let mut entrance_platform: Option<(i32, i32)> = None;
    // A06-0009: the Dome/Tower entrance's own `DungeonPlatformData` records,
    // window `Bounds` (the `DungeonWindow` veto box, `DungeonWindow.cs:11-18`)
    // and Dome's `Actions.UpdateBounds(data.dungeonBounds)` rect.
    let mut entrance_platforms_from_entrance: Vec<DungeonPlatformRecord> = Vec::new();
    let mut window_bounds: Vec<(i32, i32, i32, i32)> = Vec::new();
    let mut entrance_dome_shared_rect: Option<(i32, i32, i32, i32)> = None;
    // The `SpecialSeedFeatures` gates (`SpecialSeedFeatures.cs:41-75`) and the
    // style the Legacy entrance reads, hoisted so the call does not read
    // `world` while it is mutably borrowed.
    let good_world = world
        .seeds
        .contains(crate::seeds::SeedFlags::FOR_THE_WORTHY);
    let entrance_world_surface = world.world_surface;
    // `DungeonCrawler.cs:109` — the current dungeon's
    // `outerPotentialDungeonBounds` is built from `genVars.dungeonSide`, the
    // side the dungeon's column sits on.
    let left_dungeon = dungeon_location < world.width / 2;
    // `Main.dungeonY` at the `:497` EarlyDual pass: set by the entrance's
    // `SetOldManSpawnAndSpawnOldManIfDefaultDungeon` (`:474` →
    // `LegacyDungeonEntrance.cs:581`, `DungeonUtils.cs:1670-1673`,
    // `GenVars.CurrentDungeon == 0`). Starts at `WorldGen.cs:6996`'s reset 0.
    let mut dungeon_y = 0i32;
    let entrance = if entrance_type == DungeonEntranceType::Legacy {
        let res = legacy_entrance(
            world,
            &place_ctx,
            gen_pos.0,
            gen_pos.1,
            setup.entrance_strength_x as f64,
            setup.entrance_strength_y as f64,
            setup.entrance_strength_x2 as f64,
            setup.entrance_strength_y2 as f64,
            brick,
            cracked,
            wall,
            drunk,
            good_world,
            drunk || no_surface,
            surface_is_desert && !(drunk || no_surface),
            no_surface,
            entrance_world_surface,
            dual,
            left_dungeon,
            &mut HallSeed::from_i32(pregen.random_seed),
            r,
        );
        entrance_shared_top = Some(res.shared_top);
        entrance_shared_rect = Some(res.shared_rect);
        entrance_platform = res.platform;
        dungeon_y = res.old_man_y;
        // `:581` → `DungeonUtils.SetOldManSpawnAndSpawnOldManIfDefaultDungeon`
        // (`DungeonUtils.cs:1667-1687`), gated on `GenVars.CurrentDungeon == 0`.
        if current_dungeon == 0 {
            set_old_man_spawn(world, res.old_man_x, res.old_man_y);
        }
        Some(res.hitbox)
    } else {
        // A06-0009: the precalculated Dome/Tower entrance bodies
        // (`DomeDungeonEntrance.cs:40-483`, `TowerDungeonEntrance.cs:40-505`)
        // live in `worldgen::dungeon_entrances`. The entrance's own stream is
        // `UnifiedRandom(pregen.RandomSeed)` (`MakeDungeon_GetEntranceSettings(pre, data)`
        // overwrites the discarded `:881` draw with the pregen seed, `:823`).
        let building_style = super::dungeon_entrances::EntranceStyle {
            brick_tile: brick,
            brick_wall: wall,
            tile_paint: None,
            window_glass_wall: color.window_glass_wall(),
            window_closed_glass_wall: color.window_closed_glass_wall(),
            window_edge_wall: color.window_edge_wall(),
            window_platform_items: color.window_platform_items(),
        };
        // `Main.onlyShimmerOceanWorlds` (`Main.cs:2873-2883`):
        // `NoDungeonGuardian` (`SpecialSeedFeatures.cs:77`).
        let only_shimmer_ocean = drunk
            && world
                .seeds
                .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
            && !world.seeds.contains(crate::seeds::SeedFlags::REMIX)
            && !world.seeds.contains(crate::seeds::SeedFlags::ZENITH)
            && !world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);
        let underground = drunk || no_surface;
        let buried = surface_is_desert && !underground;
        let round_landmasses = world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::ROUND_LANDMASSES);
        let (_, outer_self) = super::dungeon_genvars::create_potential_dungeon_bounds(
            world.width,
            world.height,
            world.world_surface,
            world.surface_high,
            world.height - 200,
            left_dungeon,
            underground,
        );
        // `DungeonUtils.GetDualDungeonBrickSupportCutoffY` (`DungeonUtils.cs:1641-1648`).
        let brick_support_cutoff_y = outer_self.top() - if underground { 5 } else { 10 };
        let ctx = super::dungeon_entrances::EntranceCtx {
            style: building_style,
            dual,
            drunk,
            underground,
            buried,
            surface_is_desert,
            has_tree: drunk && !only_shimmer_ocean,
            has_stairs: !underground && !round_landmasses,
            left_dungeon,
            brick_support_cutoff_y,
            outer_top: outer_self.top(),
        };
        let mut er = HallSeed::from_i32(pregen.random_seed);
        let outcome = if entrance_type == DungeonEntranceType::Dome {
            super::dungeon_entrances::dome_entrance(world, gen_pos.0, gen_pos.1, &ctx, &mut er, r)
        } else {
            super::dungeon_entrances::tower_entrance(world, gen_pos.0, gen_pos.1, &ctx, &mut er, r)
        };
        entrance_platforms_from_entrance = outcome.platforms;
        window_bounds = outcome.window_bounds;
        entrance_dome_shared_rect = outcome.shared_bounds_rect;
        // `:472` / `:492` — `OldManSpawn = SetOldManSpawnAndSpawnOldManIfDefaultDungeon(i, num7, generating)`
        // with `num7 = j - 30`; `Main.dungeonY` is the `:497` EarlyDual read.
        dungeon_y = outcome.old_man.1;
        if current_dungeon == 0 {
            set_old_man_spawn(world, outcome.old_man.0, outcome.old_man.1);
        }
        Some(outcome.hitbox)
    };
    // `DungeonCrawler.cs:459-475` — the platform/door scan (style-0 rows draw
    // nothing, but the pass still runs before the feature tail). `dungeonPlatformData`
    // order in C# is chronological: the precalculated entrance-hall shelf records
    // (added during the walk, `LegacyEntranceDungeonHall.cs:319-335`), then the
    // entrance's own record (`GenerateEntrance` at `:474`,
    // `LegacyDungeonEntrance.cs:313-347`), then the rooms (:480-487) and the
    // halls (:488-495) appended by `CalculatePlatformsAndDoors`.
    emit_dungeon_progress(
        &mut progress,
        "WorldGeneration.DungeonFindingDoorsAndPlatforms",
        0.675,
    );
    let (doors, room_hall_platforms) =
        calculate_platforms_and_doors(world, &rooms, &halls, dual);
    let mut platforms = entrance_platforms;
    // A06-0009: the precalc entrance body's own records follow the walk's
    // shelf records (`DomeDungeonEntrance.cs:223-242`, `:401-442`,
    // `TowerDungeonEntrance.cs:232-251`, `:426-435`).
    platforms.extend(entrance_platforms_from_entrance);
    if let Some((x, y)) = entrance_platform {
        platforms.push(DungeonPlatformRecord::simple(x, y, false, 5, 0.0));
    }
    platforms.extend(room_hall_platforms);
    // `MakeDungeon`'s feature tail (`:497-526`).
    // `data.dungeonBounds` is the union of the generated rooms' `OuterBounds`,
    // the halls' `Bounds` and the entrance-hall steps' shell rects — the
    // *outer brick boxes*, updated per walk step (`LegacyDungeonHall.cs:598-605`,
    // `LegacyDungeonRoom.cs:160-168`, `LegacyEntranceDungeonHall.cs:146`) — and
    // `DungeonCrawler.cs:513-514` inflates it by 25 before the Lights/Traps/
    // Furniture/Paintings/Banners pass. It is NOT a scan of the painted
    // walls: `DungeonFootprint::scan` used to re-derive a tighter rectangle
    // from `wall == wall` cells, which shifted *every* feature coordinate
    // even on an identical stream (D3). Carry the accumulated outer-box union
    // out directly; the feature passes sample `Next(Left, Right)` on it.
    let fp = accumulated_dungeon_bounds(&rooms, &halls, wall, cracked, world).map(|mut fp| {
        // `DungeonCrawler.cs:354` — `dungeonBounds.SetBounds(x, y, x, y)` at the
        // `MakeDungeon` origin. The layout provider may move the crawl origin
        // (a precalculated Dome/Tower entrance), so the seed point can sit
        // outside the room/hall hull union; the clamp is `DungeonBounds`'.
        let mut bounds = seeded_dungeon_bounds(world, fp, dungeon_location, start_row);
        // `LegacyEntranceDungeonHall.cs:146` — the entrance-hall step rects
        // union into the same `data.dungeonBounds` (through the clamped
        // `UpdateBounds`, `DungeonBounds.cs:53-99,290-308`).
        if let Some(rect) = entrance_bounds {
            update_bounds_rect(&mut bounds, rect);
        }
        // `LegacyDungeonEntrance.cs:110` — `data.dungeonBounds.Top =
        // (int)zero.Y` is a clamping SETTER (not a union), then `:213`
        // unions the entry band into the same shared box.
        if let Some(top) = entrance_shared_top {
            bounds.set_top(top);
        }
        if let Some(rect) = entrance_shared_rect {
            update_bounds_rect(&mut bounds, rect);
        }
        // A06-0009 / `DomeDungeonEntrance.cs:284` — `new Actions.UpdateBounds(
        // data.dungeonBounds)` grows the shared box to every cell the Slime
        // chain visited (the box is the union of the visited cells).
        if let Some(rect) = entrance_dome_shared_rect {
            update_bounds_rect(&mut bounds, rect);
        }
        fp.left = bounds.left();
        fp.top = bounds.top();
        fp.right = bounds.right();
        fp.bottom = bounds.bottom();
        // `DungeonCrawler.cs:455-458` — `surfaceIsInSpace` pins the top of
        // the shared bounds at 25 (before the `:513-514` Inflate(25)).
        if surface_is_in_space {
            fp.top = 25;
        }
        fp
    });
    // `MakeDungeon` `:370` — `makeNextPitTrapFlooded = true` before the
    // layout; the EarlyDual pit-trap tail clears it on its first flooded pit
    // (`DungeonGlobalEarlyDualDungeonFeatures.cs:650-653`).
    let mut make_next_pit_trap_flooded = true;
    // The feature tail (`:497-526`). The doors/platforms passes are driven by
    // the room/hall records (`DungeonCrawler.cs:459-475`), and C# runs them
    // from those records even when the accumulated bounds are empty, so they
    // are NOT behind the `fp` guard (B15).
    let drunk = world.seeds.contains(crate::seeds::SeedFlags::DRUNK);
    let no_surface = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::NO_SURFACE);
    // `:497` — EarlyDual. `DungeonCrawler.cs:497` runs
    // `new DungeonGlobalEarlyDualDungeonFeatures(settings).GenerateFeature(...)`
    // on EVERY world, before Spikes (`:499`) — the old "dual-only no-op on a
    // classic world" note was wrong. On a classic world the style-gated arms
    // are empty (`dungeonGenerationStyles` is the single style-0 wrapper, so
    // no dictionary key 1/2/3/4/5/9 exists) and the `DungeonType.Default`
    // pit-trap tail (`DungeonGlobalEarlyDualDungeonFeatures.cs:618-660`) is
    // the live body; on a dual world that tail returns at `:618-621`
    // (`if (data.Type != DungeonType.Default) return;`).
    let pit_style = super::dungeon_room_content::current_dungeon_style(
        brick,
        cracked,
        wall,
        color.window_glass_wall(),
        color.window_closed_glass_wall(),
        color.window_edge_wall(),
    );
    emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonEarly", 0.7);
    let trap_bounds: Vec<(i32, i32, i32, i32)> = if let Some(fp) = fp {
        early_dual_features(
            world,
            &fp,
            &pit_style,
            dual,
            dungeon_y,
            &mut make_next_pit_trap_flooded,
            r,
        )
    } else {
        Vec::new()
    };
    // A06-0009: the generated `DungeonWindow` boxes join the generated-feature
    // veto (`DungeonData.cs:145-156`, `DungeonWindow.cs:11-18`): a window
    // refuses every feature pass except `DungeonGlobalWallVariants`.
    // `veto_bounds` = pit traps (refuse all but Paintings/WallVariants) +
    // windows (refuse all but WallVariants); the Paintings pass takes
    // `window_bounds` alone because a pit trap allows paintings
    // (`DungeonPitTrap.cs:33-40`).
    let mut veto_bounds: Vec<(i32, i32, i32, i32)> = trap_bounds.clone();
    veto_bounds.extend_from_slice(&window_bounds);
    // `DungeonCrawler.cs:111-128` / `:133-183` — the spikes pass's
    // `genVars.dungeonGenerationStyles` (the style-0 wrapper on classic, the
    // quad chosen by `GenVars.CurrentDungeon % 2` under dualDungeons) and its
    // `isCrackedBrick` set (`TileID.Sets.CrackedBricks` 481-483 plus every
    // style's `BrickCrackedTileType` on a dual world).
    // A06-0051: the quad follows `dungeon_generation_styles` (parity split).
    let spike_style_list: Vec<super::dungeon_room_content::RoomStyle> =
        dungeon_generation_styles(dual, world.crimson, current_dungeon, pit_style);
    let spike_sets =
        super::dungeon_room_content::DungeonTileSets::build(&spike_style_list, dual);
    emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonSpikes", 0.75);
    // `:499` — Spikes. a02-DF1-2: the `DungeonData.CanGenerateFeatureAt`
    // entrance term (`DungeonData.cs:134-137`, Dome/Tower refuse
    // `DungeonGlobalSpikes` inside their box) and the generated-room term
    // (`DungeonData.cs:157-164`, `rooms`) are both live. A06-0053: the room
    // term is the per-cell `OuterBounds` test, but every record the crawler
    // materialises is legacy style 0 (`dungeon_room_content::current_dungeon_style`)
    // until the dual layout is ported (W4-c32), so no room refuses a cell today.
    if let Some(fp) = fp {
        super::dungeon_features::place_spikes_scoped(
            world,
            &fp,
            world.world_surface,
            global_feature_scalar,
            good_world,
            drunk,
            no_surface,
            gen_y,
            super::dungeon_features::SpikeGate {
                entrance,
                entrance_type,
                rooms: &rooms,
                feature_bounds: &veto_bounds,
                cracked_bricks: &spike_sets.is_cracked_brick,
                dungeon_walls: &spike_sets.is_dungeon_wall,
            },
            r,
        );
    }
    emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonDoors", 0.8);
    place_doors(
        world,
        &doors,
        scroll_order_door_style(color),
        brick,
        wall,
        &place_ctx.sets,
        r,
    );
    emit_dungeon_progress(
        &mut progress,
        "WorldGeneration.DungeonWallVariants",
        0.825,
    );
    if let Some(fp) = fp {
        // `:503` — Wall variants.
        super::dungeon_features::wall_variants(
            world,
            &fp,
            entrance,
            styles.wall_variants,
            world.world_surface,
            r,
        );
    }
    emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonPlatforms", 0.85);
    place_platforms(world, &platforms, colour_platform_style(color), &place_ctx.sets, r);
    // `:509` — Bookshelves (the `dungeon_room_content` port).
    let style0 = super::dungeon_room_content::current_dungeon_style(
        brick,
        cracked,
        wall,
        color.window_glass_wall(),
        color.window_closed_glass_wall(),
        color.window_edge_wall(),
    );
    // `DungeonCrawler.cs:111-128` — the dungeon's
    // `dungeonGenerationStyles`: the single style-0 wrapper on a classic
    // world; the quad [Cavern, evil, Jungle, current] for even
    // `CurrentDungeon` and [Snow, Desert, Hallow, Temple] for odd under
    // `dualDungeons`. The quad is what makes the wall-keyed furniture
    // substitution (`GetStyleForWall`) live on a dual world.
    let style_quad: Vec<super::dungeon_room_content::RoomStyle> = if dual {
        // `DungeonCrawler.cs:111-127` — `GenVars.CurrentDungeon % 2`: even
        // dungeons walk Cavern, evil, Jungle, the rolled style; odd
        // dungeons (the second dual dungeon) walk Snow, Desert, Hallow,
        // Temple.
        if current_dungeon % 2 == 0 {
            let evil = if world.crimson {
                super::dungeon_room_content::CRIMSON
            } else {
                super::dungeon_room_content::CORRUPTION
            };
            vec![
                super::dungeon_room_content::CAVERN,
                evil,
                super::dungeon_room_content::JUNGLE,
                style0,
            ]
        } else {
            vec![
                super::dungeon_room_content::SNOW,
                super::dungeon_room_content::DESERT,
                super::dungeon_room_content::HALLOW,
                super::dungeon_room_content::TEMPLE,
            ]
        }
    } else {
        vec![style0]
    };
    let style_list: &[super::dungeon_room_content::RoomStyle] = &style_quad;
    if let Some(fp) = fp {
        emit_dungeon_progress(
            &mut progress,
            "WorldGeneration.DungeonBiomeChests",
            0.875,
        );
        // `:507` — Biome chests (`DungeonGlobalBiomeChests.cs:15-28`: a
        // `DualDungeon` runs `BiomeChests_DualDungeons`, the rest
        // `BiomeChests`).
        place_biome_chests(
            world,
            &fp,
            &rooms,
            entrance,
            entrance_type,
            &window_bounds,
            r,
            stock.as_deref_mut(),
        );
        // `:509` — Bookshelves (the `dungeon_room_content` port).
        emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonBookshelves", 0.9);
        {
            let mut bounds = super::dungeon_bounds::DungeonBounds::new(world.width, world.height);
            bounds.set_bounds(fp.left, fp.top, fp.right, fp.bottom);
            let sets = [super::dungeon_room_content::DungeonTileSets::build(
                style_list, dual,
            )];
            let data = super::dungeon_room_content::BookshelfData {
                bounds: &bounds,
                wall_variants: styles.wall_variants,
                shelf_styles: styles.shelf,
                styles: style_list,
                sets: &sets,
                current: 0,
                dual,
                footprint: &fp,
                entrance,
                entrance_type,
                feature_bounds: &veto_bounds,
            };
            super::dungeon_room_content::bookshelves(world, r, &data);
        }
        emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonChests", 0.92);
        // `:510-511` — Basic chests. The generated pit-trap `Bounds`
        // (`trap_bounds`) join `CanGenerateFeatureAt` (`DungeonData.cs:145-156`,
        // `DungeonPitTrap.cs:33-40`; A06-0008).
        place_basic_chests(
            world,
            &fp,
            &rooms,
            r,
            entrance,
            entrance_type,
            &veto_bounds,
            stock.as_deref_mut(),
        );
        emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonArea", 0.935);
        // `:513-514` — `data.dungeonBounds.Inflate(25)` before Lights/Traps/
        // Ground/Paintings/Banners; those passes sample the inflated box.
        let fp_light = inflate_bounds(fp, world.width, world.height);
        emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonLights", 0.94);
        // `:516` — Lights. `DungeonGlobalLights` reads
        // `data.CanGenerateFeatureAt(this, x, y)` (the generated pit/drop-trap
        // bounds veto it) and `genVars.dungeonGenerationStyles` through
        // `GetStyleForWall` (the Chandelier/Lantern item lists), so the scoped
        // entry carries `style_list` + `trap_bounds` (c30413-c30420).
        super::dungeon_features::place_lights_scoped(
            world,
            &fp_light,
            entrance,
            &styles,
            global_feature_scalar,
            &super::dungeon_features::LightGate {
                styles: style_list,
                feature_bounds: &veto_bounds,
            },
            r,
        );
        emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonTraps", 0.95);
        // `:518` — Traps. The dual arm reads `IsConsideredDungeonWall` over
        // the per-dungeon style sets plus `CanGenerateFeatureAt` and the
        // Temple wall guard, and ends with the mayan-trap pass over the
        // style-10 halls/rooms/outer progression bounds, so it gets the
        // `style_list`, `trap_bounds` and the crawler's `halls`/`rooms`.
        super::dungeon_features::place_traps_scoped(
            world,
            &fp_light,
            style_list,
            &veto_bounds,
            &halls,
            &rooms,
            world.world_surface,
            global_feature_scalar,
            r,
        );
        emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonFurniture", 0.96);
        // `:520` — Ground furniture: the classic `GroundFurniture` pass
        // (the `dungeon_room_content` selection + placement tail) and the
        // `GroundFurniture_DualDungeons` arm on a dual world.
        {
            let inner = r.take_inner();
            let mut rng = super::noise::PassRng(inner);
            if dual {
                super::dungeon_room_content::ground_furniture_dual(
                    world,
                    &fp_light,
                    &rooms,
                    &halls,
                    style_list,
                    global_feature_scalar,
                    &veto_bounds,
                    &mut rng,
                );
            } else {
                super::dungeon_room_content::ground_furniture_scoped(
                    world,
                    &fp_light,
                    style_list,
                    styles.wall_variants[0],
                    &veto_bounds,
                    &mut rng,
                );
            }
            let inner = rng.0;
            r.restore_inner(inner);
        }
        emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonPictures", 0.97);
        // `:522` — Paintings. `data.globalFeatureScalar` is 1.0 on a
        // legacy dungeon and `max(1, rooms/20)` under DualDungeon
        // (`DungeonCrawler.cs:383/:389`). The generated-room veto of
        // `DungeonData.CanGenerateFeatureAt` (`DungeonData.cs:157-164`) reads
        // the generated rooms; a generated `DungeonPitTrap` allows Paintings
        // (`DungeonPitTrap.cs:33-40`) so `trap_bounds` must not be passed,
        // while a generated `DungeonWindow` refuses Paintings
        // (`DungeonWindow.cs:11-18`) → `window_bounds` alone (A06-0009).
        {
            let inner = r.take_inner();
            let mut rng = super::noise::PassRng(inner);
            super::dungeon_room_content::paintings_scoped(
                world,
                &fp_light,
                style_list,
                styles.wall_variants[0],
                entrance,
                entrance_type,
                global_feature_scalar,
                &super::dungeon_room_content::PaintingsGate {
                    rooms: &rooms,
                    blocking_feature_bounds: &window_bounds,
                },
                &mut rng,
            );
            let inner = rng.0;
            r.restore_inner(inner);
        }
        // `:524` — Banners. `DungeonGlobalBanners` reads
        // `data.CanGenerateFeatureAt` (the pit-trap bounds veto and the
        // generated-room term) and `GetStyleForWall` over
        // `genVars.dungeonGenerationStyles`, so the scoped entry carries
        // `style_list` (the dual quad), `trap_bounds` and the outer hitboxes
        // of the generated rooms whose `style` is `BiomeRugged`
        // (`BiomeRuggedDungeonRoom.cs:45-52`, `DungeonData.cs:157-164`).
        emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonBanners", 0.98);
        const BANNER_STYLES: [i32; 6] = [10, 11, 12, 13, 14, 15];
        let rugged_room_bounds: Vec<(i32, i32, i32, i32)> = rooms
            .iter()
            .filter(|room| super::dungeon_features::style_is_biome_rugged(room.style))
            .map(|room| room.outer)
            .collect();
        super::dungeon_features::place_banners_scoped(
            world,
            &fp_light,
            styles.wall_variants,
            BANNER_STYLES,
            global_feature_scalar,
            &super::dungeon_features::BannerGate {
                styles: style_list,
                feature_bounds: &veto_bounds,
                rugged_room_bounds: &rugged_room_bounds,
            },
            r,
        );
    }
    // `:526` — LateDual: the style-0 arm is NOT a no-op on a classic world
    // (`DungeonGlobalLateDualDungeonFeatures.cs:49-69`): it repairs doors
    // whose bottom row sits on a 94..=105 repainted wall. C# scans the
    // `:513-514`-inflated `dungeonBounds` and runs it regardless of the crawl's
    // records; when the walk produced no rooms/halls the bounds still hold
    // the entrance-hall steps (`LegacyEntranceDungeonHall.cs:146`), so fall
    // back to that rect (a no-op when no door landed there).
    let late_dual_bounds = fp.map_or_else(
        || {
            // With no rooms/halls the shared box is the crawl origin plus the
            // entrance's own writes (`LegacyDungeonEntrance.cs:110`/`:213`).
            let (x0, y0, x1, y1) = match (entrance_bounds, entrance_shared_rect) {
                (Some(a), Some(b)) => (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => (anchor_x - 3, anchor_y - 8, anchor_x + 4, anchor_y + 30),
            };
            inflate_bounds(
                super::dungeon_features::DungeonFootprint {
                    left: x0,
                    top: y0,
                    right: x1,
                    bottom: y1,
                    wall,
                    cracked,
                },
                world.width,
                world.height,
            )
        },
        |fp| inflate_bounds(fp, world.width, world.height),
    );
    emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonLate", 0.99);
    // `DungeonGlobalLateDualDungeonFeatures.cs:22-94` — iterate
    // `dungeonGenerationStyles` against `data.outerProgressionBounds[i]`.
    // On a classic world `outerProgressionBounds[0]` aliases `dungeonBounds`
    // (`LegacyDungeonLayoutProvider.cs:97`), which the `:513-514` Inflate(25)
    // mutated, so the inflated footprint stands in. On a dual world each
    // `outerProgressionBounds[i]` is the room/hall union clamped (Top/Bottom)
    // to `outerPotentialDungeonBounds` (`DualDungeonLayoutProvider.cs:577-603`)
    // and is NOT inflated.
    let dual_progression = if dual {
        let (l, t, r2, b) =
            super::dungeon_features::outer_progression_bounds(world, &halls, &rooms);
        Some(super::dungeon_features::DungeonFootprint {
            left: l,
            top: t,
            right: r2,
            bottom: b,
            wall,
            cracked,
        })
    } else {
        None
    };
    for late_style in style_list {
        let bounds = dual_progression.unwrap_or(late_dual_bounds);
        // `:30-48` — style 7/8 converts active tile 59 exposed to air into
        // `BrickGrassTileType`.
        if (late_style.style == 7 || late_style.style == 8)
            && let Some(grass) = late_style.brick_grass_tile
        {
            late_dual_convert_grass(world, &bounds, grass);
        }
        // `:49-69` — the style-0 door repair.
        if late_style.style == 0 {
            late_dual_style0_repair(world, &bounds, r);
        }
    }
    // `:71-89` — `BiomeDungeonRoom` entrance liquid cleanup + style-8
    // `GrowGrass`. The port's records carry only the style (not the room
    // kind); non-legacy styled rooms stand in for the `BiomeDungeonRoom`
    // list, which is empty while the crawler records legacy style-0 rooms.
    for room in rooms.iter().filter(|room| room.style != 0) {
        late_dual_clean_entrances_of_liquids(world, room);
        if room.style == 8 {
            late_dual_grow_grass(world, room, style_list);
        }
    }
    // `:90-93` — `GenerateLateDungeonFeaturesInRoom` is the empty base
    // virtual for every ported room kind (only LivingTree overrides it, and
    // that room type is not ported).
    emit_dungeon_progress(&mut progress, "WorldGeneration.DungeonComplete", 1.0);
    let _ = setup.entrance_strength_y;
    let _ = setup.entrance_strength_x2;
    let _ = setup.entrance_strength_y2;
    // The third product is the C# `generatingDungeonPositionX` left by the
    // entrance-hall walk (`LegacyEntranceDungeonHall.cs:367-368`,
    // `DungeonCrawler.cs:419`): the Pyramids pass gates its 15 % dungeon
    // exclusion against it (`WorldGen.cs:15461`).
    (entrance_anchor.0, entrance_anchor.1, gen_pos.0)
}

/// `MakeDungeon` `:453-463` — the roomDelay harvest's injected legacy hall
/// and room: `MakeDungeon_GetHall_Legacy(...).GenerateHall(...)` followed by
/// `MakeDungeon_GetRoom(...).GenerateRoom(...)`. Both register in
/// `dungeonHalls`/`dungeonRooms` (`MakeDungeon_GetHall`/`MakeDungeon_GetRoom`
/// default `addToData = true`, `DungeonCrawler.cs:937-940`/`:960-963`) and
/// their bounds union into `dungeonBounds` (`LegacyDungeonRoom.cs:243`,
/// `LegacyDungeonHall.cs:737-738`), so the records feed
/// [`accumulated_dungeon_bounds`], [`calculate_platforms_and_doors`] and
/// [`place_basic_chests`]. `current` carries the hall's end while the room
/// runs and is restored to the saved position afterwards (`:462-463`).
#[allow(clippy::too_many_arguments)]
fn inject_entrance_hall_and_room(
    world: &mut World,
    ctx: &DungeonPlaceCtx,
    current: &mut (f64, f64),
    brick: u16,
    cracked: u16,
    wall: u16,
    last_hall: &mut (f64, f64),
    r: &mut HallSeed,
    rooms: &mut Vec<DungeonRoomRecord>,
    halls: &mut Vec<DungeonHallRecord>,
) {
    let saved = *current;
    // `:455` — `MakeDungeon_GetHallSettings` draws the hall's `RandomSeed`
    // (`:814`); `GenerateHall` moves the C# `generatingDungeonPositionX/Y` to
    // the hall's end.
    let seed = r.next_i32();
    let mut hr = HallSeed::from_i32(seed);
    let (hall, end) = generate_hall(
        world,
        ctx,
        current.0 as i32,
        current.1 as i32,
        brick,
        cracked,
        wall,
        world.height,
        &mut hr,
        last_hall,
    );
    halls.push(hall);
    *current = end;
    // `:456-461` — the room at the hall's end, on the second
    // `genRand.Next()` seed.
    let seed = r.next_i32();
    let mut rr = HallSeed::from_i32(seed);
    let room = generate_room(
        world,
        ctx,
        current.0 as i32,
        current.1 as i32,
        ROOM_STRENGTH_SCALAR,
        false,
        brick,
        cracked,
        wall,
        &mut rr,
    );
    rooms.push(room);
    // `:462-463` — the position is restored after the injection.
    *current = saved;
}

/// `DungeonGlobalLateDualDungeonFeatures.LateDualDungeonFeatures`'s style-0
/// arm (`DungeonGlobalLateDualDungeonFeatures.cs:49-69`): a door bottom row
/// (`active && type == 10`, the cell below not a door) whose wall is in
/// `94..=105` is killed and re-placed through `WorldGen.PlaceTile(l, m, 10,
/// style: 53)`.
///
/// The pass runs on classic worlds too — `dungeonGenerationStyles` is the
/// single style 0 there, so the `style == 0` body is live (the old "dual-only,
/// a no-op on a classic world" comment was wrong). `fp` stands in for
/// `outerProgressionBounds[0]` (`LegacyDungeonLayoutProvider.cs:94` aliases
/// `data.dungeonBounds`), i.e. the `:493`-inflated box.
///
/// RNG: the C# door arm only reaches `PlaceDoor` (and its three
/// `genRand.Next(3)` frame picks, `WorldGen.cs:31786-31794`) when the
/// doorway gate passes. For a door bottom row the next cell down is the
/// solid floor, so the second branch fails and the stream does not advance;
/// the pass only removes the bottom door tile. `place_door` keeps that gate
/// verbatim (a synthetic air-below layout would draw, matching the C#).
fn late_dual_style0_repair(
    world: &mut World,
    fp: &super::dungeon_features::DungeonFootprint,
    r: &mut HallSeed,
) {
    for l in fp.left..=fp.right {
        for m in fp.top..=fp.bottom {
            let Some(t2) = world.tile(l, m).copied() else {
                continue;
            };
            if !(t2.active() && t2.kind == 10) {
                continue;
            }
            let below_is_door = world
                .tile(l, m + 1)
                .is_some_and(|t| t.active() && t.kind == 10);
            if below_is_door {
                continue;
            }
            if (94..=105).contains(&t2.wall) {
                super::dungeon_room_content::kill_tile_gen(world, l, m);
                place_door(world, l, m, 53, r);
            }
        }
    }
}

/// `DungeonGlobalLateDualDungeonFeatures.cs:30-48` — the style 7/8 arm: an
/// active tile 59 exposed to air becomes `BrickGrassTileType` over the
/// style's outer progression bounds (inclusive `Left..=Right`, `Top..=Bottom`).
fn late_dual_convert_grass(
    world: &mut World,
    fp: &super::dungeon_features::DungeonFootprint,
    grass: u16,
) {
    for j in fp.left..=fp.right {
        for k in fp.top..=fp.bottom {
            let Some(t) = world.tile(j, k).copied() else {
                continue;
            };
            if t.active() && t.kind == 59 && crate::spread::tile_is_exposed_to_air(world, j, k) {
                let i = world.index(j, k);
                world.tiles[i].kind = grass;
            }
        }
    }
}

/// `LateDualDungeonFeatures_CleanOutEntrancesOfLiquids`
/// (`DungeonGlobalLateDualDungeonFeatures.cs:96-151`).
fn late_dual_clean_entrances_of_liquids(world: &mut World, room: &DungeonRoomRecord) {
    let (left, top, right, bottom) = room.inner;
    let contains = |x: i32, y: i32| x >= left && x < right && y >= top && y < bottom;
    let (num, num2, num3, num4) = (left - 1, right + 1, top - 1, bottom + 1);
    let mut num5 = -1;
    for i in 0..2 {
        let num6 = if i == 0 { num } else { num2 };
        for j in num3..=num4 {
            if contains(num6, j) {
                continue;
            }
            let active = world.tile(num6, j).is_some_and(|t| t.active());
            if active {
                if num5 != -1 {
                    late_dual_clear_liquid_area(world, num6, (num5 + j - 1) / 2);
                }
                num5 = -1;
            } else if num5 == -1 {
                num5 = j;
            }
        }
    }
    let mut num7 = -1;
    for k in 0..2 {
        let num8 = if k == 0 { num3 } else { num4 };
        for l in num..=num2 {
            if contains(l, num8) {
                continue;
            }
            let active = world.tile(l, num8).is_some_and(|t| t.active());
            if active {
                if num7 != -1 {
                    late_dual_clear_liquid_area(world, (num7 + l - 1) / 2, num8);
                }
                num7 = -1;
            } else if num7 == -1 {
                num7 = l;
            }
        }
    }
}

/// `LateDualDungeonFeatures_CleanOutEntrancesOfLiquids_ActuallyClearArea`
/// (`DungeonGlobalLateDualDungeonFeatures.cs:153-168`): a 61x61 box around
/// `(x, y)` loses its liquid amount and its liquid kind.
fn late_dual_clear_liquid_area(world: &mut World, x: i32, y: i32) {
    const NUM: i32 = 30;
    for i in -NUM..=NUM {
        for j in -NUM..=NUM {
            let Some(t) = world.tile_mut(x + i, y + j) else {
                continue;
            };
            if t.liquid > 0 {
                t.liquid = 0;
                t.clear_liquid_kind();
            }
        }
    }
}

/// `LateDualDungeonFeatures_GrowGrass` (`DungeonGlobalLateDualDungeonFeatures.cs:170-196`):
/// a style-8 room whose style data has `BrickGrassTileType` turns its
/// `BrickTileType` cells exposed to air into the grass tile over its
/// `OuterBounds`.
fn late_dual_grow_grass(
    world: &mut World,
    room: &DungeonRoomRecord,
    styles: &[super::dungeon_room_content::RoomStyle],
) {
    let Some(style) = styles.iter().find(|s| s.style == room.style) else {
        return;
    };
    let Some(grass) = style.brick_grass_tile else {
        return;
    };
    let dirt = style.brick_tile;
    let (left, top, right, bottom) = room.outer;
    for i in left..=right {
        for j in top..=bottom {
            let Some(t) = world.tile(i, j).copied() else {
                continue;
            };
            if t.active() && t.kind == dirt && crate::spread::tile_is_exposed_to_air(world, i, j) {
                let idx = world.index(i, j);
                world.tiles[idx].kind = grass;
            }
        }
    }
}

/// The precalculated entrance-hall carve. The biome styles
/// (`dungeonGenerationStyles`) still ride the follow-up — the style tables
/// landed in `dungeon_styles.rs` (W4-c32), unwired. The live `step_dungeon`
/// pipeline path calls [`generate_dungeon`] above, which drives this walk.
///
/// `LegacyEntranceDungeonHall.LegacyHall`'s precalculated arm
/// (`Halls/LegacyEntranceDungeonHall.cs:19-260`, the `base.calculated` /
/// `UsePrecalculatedEntrance` path): the walk from `from` toward `to` in
/// `steps` steps — the brick shell rect (the ±4/±6 jitter), the interior
/// wall rect, then the interior carve (the ratio rect with the ±1/2 bump).
///
/// The port's deviations (recorded in ANALYSIS "Dungeon entrance halls"):
/// the room-protection bookkeeping (`DungeonUtils.GetHighestProtectionTypeFromPoint`
/// — the port has no room/protection records, so the existing-dungeon-wall test
/// and [`hall_can_place_tile`] stand in for the `flag2/3/4` protection arms), the
/// `Override*` settings arms (their only caller is the precalculated wrapper
/// below, which sets `OverrideSteps`), and the DualDungeon
/// `CrackedBrickChance = 0` (no dual-dungeon world). The shared
/// `dungeonBounds` tracker IS carried: every step unions its shell rect into
/// `bounds` (`:146`); the every-10-step `dungeonPlatformData` shelf records
/// (`:232-233`/`:319-335`) are appended to `platforms`. Returns the walked
/// end `((int)val.X, (int)val.Y)` (`LegacyEntranceDungeonHall.cs:367-368`).
#[allow(clippy::too_many_arguments)]
fn generate_entrance_hall(
    world: &mut World,
    ctx: &DungeonPlaceCtx,
    from: (f64, f64),
    to: (f64, f64),
    steps: i32,
    brick: u16,
    cracked: u16,
    wall: u16,
    max_y: i32,
    bounds: &mut Option<(i32, i32, i32, i32)>,
    platforms: &mut Vec<DungeonPlatformRecord>,
    r: &mut HallSeed,
) -> (i32, i32) {
    // `LegacyEntranceDungeonHall.cs:33`/`:38`: the per-hall `UnifiedRandom`
    // ALWAYS draws `Next(5, 9)` (the strength) and `Next(10, 30)` (the steps)
    // before the `calculated` override at `:89-96`. The override only replaces
    // the *values* (`base.Strength`/`base.Steps`) with the `CalculateHall`
    // results, which came from the same two draws on the same seed.
    let strength = r.range(5, 9) as i32;
    let _drawn_steps = r.range(10, 30);
    // `:39-61`: the direction preamble is unconditional too — the `:92`
    // `vector2D2 = (EndPosition - StartPosition).SafeNormalize(UnitX)` override
    // replaces the vector, not the draws. Consume them in C# order so the
    // per-step jitter stream starts at the right offset.
    if r.next(3) != 0 {
        let _ = r.range(0, 200);
    } else if r.next(3) == 0 {
        let _ = r.range(50, 76);
    } else if r.next(6) == 0 {
    }
    // `(EndPosition - StartPosition).SafeNormalize(Vector2D.UnitX)` — a zero
    // vector keeps the C#'s fallback of the unit X.
    let (vx, vy) = (to.0 - from.0, to.1 - from.1);
    let len = (vx * vx + vy * vy).sqrt();
    let (mut dx, mut dy) = if len > 0.0 { (vx / len, vy / len) } else { (1.0, 0.0) };
    // The precalculated arm's direction IS the normalized start->end vector
    // (`:92`); the `:50-61` draws above are still consumed unconditionally
    // even though the override discards the resulting vector.
    let _ = &mut dy;
    let underworld = max_y - 220;
    let (mut px, mut py) = from;
    let mut steps = steps;
    // `LegacyEntranceDungeonHall.cs:232-233` — the every-10-steps shelf
    // counter (`num7 = 10`, `num8 = 0`).
    let mut shelf_delay = 0i32;
    while steps > 0 {
        steps -= 1;
        // `!WorldGen.InWorld((int)val.X, (int)val.Y, 35)` (:237; `num6 + 5`):
        // int truncation and the strict `< max - 35` upper bound
        // (`WorldGen.cs:9640-9646`), identical to [`in_world`].
        if !in_world(world, px as i32, py as i32, 35) {
            break;
        }
        let n = strength as f64;
        // The brick shell rect with the jitter (:142-151).
        let bx0 = (px - n - 4.0 - r.next(6) as f64).max(30.0) as i32;
        let bx1 = (px + n + 4.0 + r.next(6) as f64).min((world.width - 31) as f64) as i32;
        let by0 = (py - n - 4.0).max(30.0) as i32;
        let by1 = (py + n + 4.0 + r.next(6) as f64).min((world.height - 31) as f64) as i32;
        // `:144-148` — the shared `dungeonBounds.UpdateBounds(num9, num11,
        // num10, num12)` on every step (`base.Processed` false on the first run).
        union_rect(bounds, (bx0, by0, bx1, by1));
        // The brick writes (`:166-186`): half-open loops; the C#
        // `CanPlaceTileAt` gate decides whether the cell is repainted.
        // `ChangeTileType(resetTile: true)` is a full `ClearEverything`
        // (slope/half-brick/paint and wall), which the inner wall rect refills.
        for k in bx0..bx1 {
            for l in by0..by1 {
                let can_place = hall_can_place_tile(ctx, world, k, l, brick, cracked);
                // `ChangeTileType(resetTile: true)` -> `ClearEverything()`
                // zeroes `bTileHeader` (wall colour) too (`Tile.cs:110-121`);
                // the port's wall paint lives in `World.extras`, so clear it
                // for every written cell (including the shell border ring).
                if can_place && world.wall_paint(k, l) != 0 {
                    world.set_wall_paint(k, l, 0);
                }
                let Some(t) = world.tile_mut(k, l) else { continue };
                t.liquid = 0;
                if can_place {
                    t.set_paint(0);
                    change_tile_type(t, brick, true);
                }
            }
        }
        // The wall writes over the shell's inner rect (`:289-308`): half-open,
        // and a cell whose wall is already a dungeon wall keeps it (the C#
        // `flag3` arm; the port has no per-room protection records, so the
        // existing-wall test stands in for the `Walls`-protection check).
        // `:301-305` — `WorldGen.paintWall(m, n, 0, broadCast: false,
        // paintEffects: false)` clears the wall paint before `ChangeWallType`.
        // The C# brick pass above called `ChangeTileType(resetTile: true)` ->
        // `ClearEverything()`, which zeroes `bTileHeader` (wall color
        // included, `Tile.cs:110-121`) for the `tile.wall == 0` cells
        // `paintWall` skips (`WorldGen.cs:44671-44674`); the port's wall paint
        // lives in `World.extras`, untouched by `Tile::default()`, so clear it
        // for every written cell (no-op when already 0).
        for m in (bx0 + 1)..(bx1 - 1) {
            for n2 in (by0 + 1)..(by1 - 1) {
                let Some(existing) = world.tile(m, n2).map(|t| t.wall) else {
                    continue;
                };
                // A06-0049: `DungeonUtils.IsConsideredDungeonWall` over the
                // current dungeon's augmented sets (`LegacyEntranceDungeonHall.cs:297`/`:344`).
                if super::dungeon_room_content::is_considered_dungeon_wall(
                    &ctx.sets,
                    0,
                    existing,
                    false,
                ) {
                    continue;
                }
                if world.wall_paint(m, n2) != 0 {
                    world.set_wall_paint(m, n2, 0);
                }
                if let Some(t) = world.tile_mut(m, n2) {
                    t.wall = wall;
                }
            }
        }
        // The interior carve rect with the ±1/2 bump (`:218-254`) at the ratio
        // (0.5): half-open loops, `ClearTile` (active/inactive/slope/half-brick
        // only — kind/wall/frames/liquid survive) then the wall write unless
        // the cell already had a dungeon wall (the `flag4` `Walls`-protection
        // arm, approximated as in the wall rect above).
        let bump = if r.next(strength as u32) == 0 { r.range(1, 3) as f64 } else { 0.0 };
        // `LegacyEntranceDungeonHall.cs:319-335` — every generating step of a
        // precalculated entrance (`flag` true) decrements the counter and, at
        // `<= 0`, appends a `DungeonPlatformData` shelf record at the step-start
        // `(int)val` with `PlacePotsChance = 0.25, InAHallway = true`.
        shelf_delay -= 1;
        if shelf_delay <= 0 {
            shelf_delay = 10;
            platforms.push(DungeonPlatformRecord::simple(
                px as i32,
                py as i32,
                true,
                5,
                0.25,
            ));
        }
        let rw = n * HALL_INTERIOR_TO_EXTERIOR_RATIO;
        let ix0 = (px - rw - bump).max(30.0) as i32;
        let ix1 = (px + rw + bump).min((world.width - 31) as f64) as i32;
        let iy0 = (py - rw - bump).max(30.0) as i32;
        let iy1 = (py + rw + bump).min((world.height - 31) as f64) as i32;
        for x in ix0..ix1 {
            for y in iy0..iy1 {
                let Some(t) = world.tile_mut(x, y) else { continue };
                let keep_wall = super::dungeon_room_content::is_considered_dungeon_wall(
                    &ctx.sets,
                    0,
                    t.wall,
                    false,
                );
                t.flags &= !(crate::tile::FLAG_ACTIVE
                    | crate::tile::FLAG_INACTIVE
                    | crate::tile::FLAG_HALF_BRICK);
                t.set_slope(0);
                if !keep_wall {
                    t.wall = wall;
                }
            }
        }
        let _ = underworld;
        let _ = cracked;
        let _ = dy;
        px += dx;
        py += dy;
    }
    // `LegacyEntranceDungeonHall.cs:367-368` — `generatingDungeonPositionX =
    // (int)val.X; generatingDungeonPositionY = (int)val.Y;`: the walked end
    // (one step past the last carved cell, like C#'s `val += val2`), truncated.
    (px as i32, py as i32)
}

/// `DungeonCrawler.cs:423-434` — the initial `createdDungeonEntranceOnSurface`:
/// the precalculated entrance + `surfaceIsDesert` + `DualDungeon` promotion
/// (`:427-430`) OR the drunk/noSurface arm (`:431-434`).
fn entrance_starts_on_surface(
    entrance_precalculated: bool,
    surface_is_desert: bool,
    dual: bool,
    drunk: bool,
    no_surface: bool,
) -> bool {
    (entrance_precalculated && surface_is_desert && dual) || drunk || no_surface
}

/// `DungeonCrawler.MakeDungeon_GenerateNextEntranceHall_Precalculated`
/// (`DungeonCrawler.cs:541-578`): the entrance hall toward the surface
/// entrance. `:551` draws the segment budget `Next(10, 30)` from the pass
/// stream and `:552` compares it with the remaining `dist - amountPassed`
/// (`dist` stays the C#'s `double`), clamping to `Math.Max(1, (int)dist -
/// amountPassed)` (`:554`); `:561` then draws the segment's
/// `RandomSeed = genRand.Next()`, so the hall geometry runs on a fresh
/// `UnifiedRandom` and never consumes the pass stream. The hall's end point is
/// the `Vector2D.Lerp(currentPos, entrancePos, (double)amountPassed / dist)`
/// (`:556`, `:573`), and the walk ends (`createdDungeonEntranceOnSurface`)
/// when the budget runs out. The precalculated path skips the C#'s
/// surface-detection arm (the `!UsePrecalculatedEntrance` guard, :164-176).
/// Returns `(lerp_end, walked_end, surface)`: the wrapper's f64
/// `currentPos = val` (`:573`) for the next segment's Lerp, the walked
/// `((int)val.X, (int)val.Y)` that `LegacyEntranceDungeonHall.cs:367-368`
/// writes to `generatingDungeonPositionX/Y`, and whether the entrance reached
/// the surface.
fn walk_entrance_hall(
    world: &mut World,
    ctx: &DungeonPlaceCtx,
    current: (f64, f64),
    entrance: (f64, f64),
    dist: f64,
    amount_passed: &mut i32,
    _strength: i32,
    brick: u16,
    cracked: u16,
    wall: u16,
    max_y: i32,
    bounds: &mut Option<(i32, i32, i32, i32)>,
    platforms: &mut Vec<DungeonPlatformRecord>,
    gen_rand: &mut HallSeed,
) -> ((f64, f64), (i32, i32), bool) {
    let mut num = gen_rand.range(10, 30) as i32;
    if num as f64 > dist - (*amount_passed) as f64 {
        num = ((dist as i32) - *amount_passed).max(1);
    }
    let t = if dist > 0.0 { (*amount_passed) as f64 / dist } else { 1.0 };
    let end = (
        current.0 + (entrance.0 - current.0) * t,
        current.1 + (entrance.1 - current.1) * t,
    );
    // `LegacyEntranceDungeonHall.cs:211-221` — `CalculateHall` always stores
    // `OverrideStartPosition = currentPos` and `OverrideEndPosition = val`
    // (`LegacyDungeonHall.cs:45-46`), so the `:211` block runs after the
    // `OverrideSteps` assignment (`:202-205`) and overwrites the step count:
    // `steps = (int)Math.Ceiling(v.Length() / val3.Length())` with
    // `val3 = v.SafeNormalize(UnitX)` of length 1 (0 for a zero-length
    // segment, where `while (num4 > 0)` never runs and nothing is carved).
    // The wrapper's clamped `num` only drives `amountPassed -= num` (`:572`).
    let vx = end.0 - current.0;
    let vy = end.1 - current.1;
    let len = (vx * vx + vy * vy).sqrt();
    let steps = if len > 0.0 { len.ceil() as i32 } else { 0 };
    // `:532` — the segment's fresh hall seed.
    let seed = gen_rand.next_i32();
    let mut hall = HallSeed::from_i32(seed);
    let hall_end = generate_entrance_hall(
        world,
        ctx,
        current,
        end,
        steps,
        brick,
        cracked,
        wall,
        max_y,
        bounds,
        platforms,
        &mut hall,
    );
    *amount_passed -= num;
    let surface = *amount_passed <= 0;
    (end, hall_end, surface)
}

/// `DungeonCrawler.MakeDungeon_GenerateNextEntranceHall_Legacy`
/// (`DungeonCrawler.cs:531-539`) → `LegacyEntranceDungeonHall.LegacyHall`
/// (`Halls/LegacyEntranceDungeonHall.cs:23-380`): the UN-precalculated
/// entrance hall. The `:537` `RandomSeed` draw rides the pass stream (the
/// caller draws it), the geometry runs on the fresh
/// `UnifiedRandom(RandomSeed)` (`:124`) and only the surface carve
/// (`WorldGen.TileRunner`, `:262`) touches the pass stream again — the C#
/// `TileRunner` reads `WorldGen.genRand`.
///
/// The port stands in for the C#'s room-protection bookkeeping
/// (`DungeonUtils.GetHighestProtectionTypeFromPoint`, no port records — the
/// same documented deviation as [`generate_entrance_hall`]) and for
/// `settings.CarveOnly` (always false on this path). The returned end is the
/// truncated `(int)val.X/Y` the C# writes back to `generatingDungeonPositionX/Y`
/// (`LegacyEntranceDungeonHall.cs:367-368`), not the fractional walk position.
#[allow(clippy::too_many_arguments)]
fn legacy_entrance_hall(
    world: &mut World,
    ctx: &DungeonPlaceCtx,
    from: (f64, f64),
    gen_top_x: i32,
    strength_x: i32,
    strength_x2: i32,
    strength_y2: i32,
    skewed: bool,
    surface_is_desert: bool,
    drunk_or_no_surface: bool,
    brick: u16,
    cracked: u16,
    wall: u16,
    bounds: &mut Option<(i32, i32, i32, i32)>,
    hall: &mut HallSeed,
    gen_rand: &mut HallSeed,
) -> ((f64, f64), bool) {
    let half = (world.width / 2) as f64;
    // `:131-132` — the strength and the step count, in that order.
    let strength = hall.range(5, 9) as i32;
    let mut steps = hall.range(10, 30) as i32;
    // `:133-137` — the start and the side towards `generatingDungeonTopX`.
    let (mut px, mut py) = from;
    let mut dir = if (px as i32) <= gen_top_x { 1 } else { -1 };
    if px as i32 > world.width - 400 {
        dir = -1;
    } else if (px as i32) < 400 {
        dir = 1;
    }
    // `:146-159` — the slanted start vector (the f32 factors verbatim).
    let mut vx = dir as f64;
    let mut vy = -1.0f64;
    if hall.next(3) != 0 {
        vx *= (1.0f32 + hall.range(0, 200) as f32 * 0.01f32) as f64;
    } else if hall.next(3) == 0 {
        vx *= (hall.range(50, 76) as f32 * 0.01f32) as f64;
    } else if hall.next(6) == 0 {
        vy *= 2.0;
    }
    // `:160-181` — the centre clamp (`useSkewedDungeonEntranceHalls`).
    if skewed {
        if px < half && vx < 0.0 && vx < -0.5 {
            vx = 0.5;
        }
        if px > half && vx > 0.0 && vx > 0.5 {
            vx = -0.5;
        }
    } else {
        if px < half && vx < -0.5 {
            vx = -0.5;
        }
        if px > half && vx > 0.5 {
            vx = 0.5;
        }
    }
    // `:182-186` — an underground entrance walks the other way.
    if drunk_or_no_surface {
        vx *= -1.0;
    }
    let num6 = 30;
    let num15 = (strength_y2 as f64 * 0.5) as i32;
    let mut created = false;
    while steps > 0 {
        steps -= 1;
        // `:237-240` — `!InWorld(val, num6 + 5)` ends the walk.
        if !in_world(world, px as i32, py as i32, num6 + 5) {
            break;
        }
        let n = strength as f64;
        // `:241-244` — the shell rect; only x-/x+/y+ carry a `Next(6)`.
        let x_lo = ((px - n - 4.0 - hall.next(6) as f64) as i32)
            .max(num6)
            .min(world.width - num6 - 1);
        let x_hi = ((px + n + 4.0 + hall.next(6) as f64) as i32)
            .max(num6)
            .min(world.width - num6 - 1);
        let y_lo = ((py - n - 4.0) as i32)
            .max(num6)
            .min(world.height - num6 - 1);
        let y_hi = ((py + n + 4.0 + hall.next(6) as f64) as i32)
            .max(num6)
            .min(world.height - num6 - 1);
        // `:247-249` — the shared `dungeonBounds` union (`:146` there).
        union_rect(bounds, (x_lo, y_lo, x_hi, y_hi));
        // `:255-264` — the surface detection and its `TileRunner` carve.
        if py < world.world_surface - 5.0 {
            let side = if px > half { -1.0 } else { 1.0 };
            let probe_x = (px + strength_x as f64 * 0.6 * side + strength_x2 as f64 * side) as i32;
            let probe_y = (py - n - 6.0 + num15 as f64) as i32;
            let open = world.tile(probe_x, probe_y).is_some_and(|t| t.wall == 0)
                && world.tile(probe_x, probe_y - 1).is_some_and(|t| t.wall == 0)
                && world.tile(probe_x, probe_y - 2).is_some_and(|t| t.wall == 0);
            if open || surface_is_desert {
                created = true;
                let blob = hall.range(25, 35) as f64;
                let blob_steps = hall.range(10, 20) as i32;
                let world_surface = world.world_surface;
                let mut opts = super::tile_runner::TileRunnerOpts::for_world(world);
                opts.speed_y = -1.0;
                let inner = gen_rand.take_inner();
                let mut pr = super::noise::PassRng(inner);
                super::tile_runner::tile_runner(
                    world,
                    &mut pr,
                    probe_x,
                    probe_y,
                    blob,
                    blob_steps,
                    -1,
                    world_surface,
                    &opts,
                );
                gen_rand.restore_inner(pr.0);
            }
        }
        // `:265-288` — the brick shell (half-open loops, the paint-0 wipe).
        for k in x_lo..x_hi {
            for l in y_lo..y_hi {
                let can_place = hall_can_place_tile(ctx, world, k, l, brick, cracked);
                // `ChangeTileType(resetTile: true)` -> `ClearEverything()`
                // zeroes `bTileHeader` (wall colour) too (`Tile.cs:110-121`);
                // the port's wall paint lives in `World.extras`, so clear it
                // for every written cell (including the shell border ring).
                if can_place && world.wall_paint(k, l) != 0 {
                    world.set_wall_paint(k, l, 0);
                }
                let Some(t) = world.tile_mut(k, l) else { continue };
                t.liquid = 0;
                if can_place {
                    t.set_paint(0);
                    change_tile_type(t, brick, true);
                }
            }
        }
        // `:289-308` — the wall fill inside the shell. `:303` —
        // `WorldGen.paintWall(m, n, 0, broadCast: false, paintEffects: false)`
        // clears the wall paint before `ChangeWallType` (see the same note in
        // `generate_entrance_hall`: `ClearEverything` zeroes the C#
        // `bTileHeader` wall color for `tile.wall == 0`, `Tile.cs:110-121`,
        // while the port's wall paint rides `World.extras`, so clear it for
        // every written cell).
        for m in (x_lo + 1)..(x_hi - 1) {
            for n2 in (y_lo + 1)..(y_hi - 1) {
                let Some(existing) = world.tile(m, n2).map(|t| t.wall) else {
                    continue;
                };
                // A06-0049: `DungeonUtils.IsConsideredDungeonWall` over the
                // current dungeon's augmented sets (`LegacyEntranceDungeonHall.cs:297`/`:344`).
                if super::dungeon_room_content::is_considered_dungeon_wall(
                    &ctx.sets,
                    0,
                    existing,
                    false,
                ) {
                    continue;
                }
                if world.wall_paint(m, n2) != 0 {
                    world.set_wall_paint(m, n2, 0);
                }
                if let Some(t) = world.tile_mut(m, n2) {
                    t.wall = wall;
                }
            }
        }
        // `:310-318` — the interior bump (`Next(strength)`, then
        // `Next(1,3)`) and the ratio rect.
        let mut num16 = 0i32;
        if hall.next(strength as u32) == 0 {
            num16 = hall.range(1, 3) as i32;
        }
        let rw = n * HALL_INTERIOR_TO_EXTERIOR_RATIO;
        let ix0 = ((px - rw - num16 as f64) as i32)
            .max(num6)
            .min(world.width - num6 - 1);
        let ix1 = ((px + rw + num16 as f64) as i32)
            .max(num6)
            .min(world.width - num6 - 1);
        let iy0 = ((py - rw - num16 as f64) as i32)
            .max(num6)
            .min(world.height - num6 - 1);
        let iy1 = ((py + rw + num16 as f64) as i32)
            .max(num6)
            .min(world.height - num6 - 1);
        // `:336-355` — the interior carve: `ClearTile()` then the wall write
        // unless the cell already carried a dungeon wall.
        for x in ix0..ix1 {
            for y in iy0..iy1 {
                let Some(t) = world.tile_mut(x, y) else { continue };
                let keep_wall = super::dungeon_room_content::is_considered_dungeon_wall(
                    &ctx.sets,
                    0,
                    t.wall,
                    false,
                );
                t.flags &= !(crate::tile::FLAG_ACTIVE
                    | crate::tile::FLAG_INACTIVE
                    | crate::tile::FLAG_HALF_BRICK);
                t.set_slope(0);
                if !keep_wall {
                    t.wall = wall;
                }
            }
        }
        // `:357-360` — a created surface entrance ends the walk.
        if created {
            steps = 0;
        }
        px += vx;
        py += vy;
        // `:362-365` — the slant decays above the surface.
        if py < world.world_surface {
            vy *= 0.98f32 as f64;
        }
    }
    // `LegacyEntranceDungeonHall.cs:367-368` — `generatingDungeonPositionX =
    // (int)val.X; generatingDungeonPositionY = (int)val.Y;`: the next segment
    // (and the `roomDelay` row test) read the truncated ints, never the
    // fractional walk position.
    (((px as i32) as f64, (py as i32) as f64), created)
}

/// The `LegacyDungeonEntrance.LegacyEntrance` generating run's products the
/// crawler still needs: the entrance's own `Bounds` hitbox (the biome-chest
/// veto's `data.dungeonEntrance.Bounds.Contains`,
/// `DungeonGlobalBiomeChests.cs:126`), the two `data.dungeonBounds` writes
/// (`LegacyDungeonEntrance.cs:110`/`:213`) and the `dungeonPlatformData`
/// entry (`:313-347`).
#[derive(Clone, Copy, Debug)]
struct LegacyEntranceResult {
    /// `Bounds.CalculateHitbox()` (`:707`) as an exclusive `(left, top, right,
    /// bottom)` rect — XNA's `Rectangle.Contains` is half-open.
    hitbox: (i32, i32, i32, i32),
    /// `data.dungeonBounds.Top = (int)zero.Y` (`:110`).
    shared_top: i32,
    /// `data.dungeonBounds.UpdateBounds(num3, num18, num4, num5)` (`:213`).
    shared_rect: (i32, i32, i32, i32),
    /// The first air + dungeon-wall cell the `:315-347` scan finds.
    platform: Option<(i32, i32)>,
    /// The `:562` `num6` passed to
    /// `SetOldManSpawnAndSpawnOldManIfDefaultDungeon` at `:581` — the row the
    /// C# writes to `Main.dungeonY` (`DungeonUtils.cs:1670-1673`), read by the
    /// EarlyDual pit-trap tail as `Main.dungeonY + 25`
    /// (`DungeonGlobalEarlyDualDungeonFeatures.cs:628`).
    old_man_y: i32,
    /// The `(int)zero.X` passed to
    /// `SetOldManSpawnAndSpawnOldManIfDefaultDungeon` at `:581` — the column
    /// the C# writes to `Main.dungeonX` and the Old Man's `homeTileX`
    /// (`DungeonUtils.cs:1672,1678`).
    old_man_x: i32,
}

/// `DungeonBounds.UpdateBounds(int, int, int, int)` (`DungeonBounds.cs:306-324`):
/// each edge only moves outward, through the clamping setters.
fn bounds_union(
    b: &mut super::dungeon_bounds::DungeonBounds,
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
) {
    let (left, top, right, bottom) = (b.left(), b.top(), b.right(), b.bottom());
    if min_x < left {
        b.set_left(min_x);
    }
    if max_x > right {
        b.set_right(max_x);
    }
    if min_y < top {
        b.set_top(min_y);
    }
    if max_y > bottom {
        b.set_bottom(max_y);
    }
}

/// `DungeonUtils.SetOldManSpawnAndSpawnOldManIfDefaultDungeon`
/// (`DungeonUtils.cs:1667-1687`) on the worldgen `generating` arm
/// (`GenVars.CurrentDungeon == 0` is the caller's gate): writes
/// `Main.dungeonX/Y` (`:1672-1673`) and spawns NPC 37 (`:1676`) with
/// `homeless = false`, `homeTileX/Y = dungeonX/Y` (`:1677-1679`) and the
/// shimmer-ocean given name (`:1680-1683`). The port's worldgen entity seam is
/// the gen-NPC ledger (`World.gen_npcs`); the App materialises kind 37 as the
/// one housed starter record.
fn set_old_man_spawn(world: &mut World, x: i32, y: i32) {
    // `Main.onlyShimmerOceanWorldsGeneration` (`Main.cs:2873-2883`): same
    // gate as `search_entrance_position`.
    let only_shimmer_ocean = world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
        && world
            .seeds
            .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
        && !world.seeds.contains(crate::seeds::SeedFlags::REMIX)
        && !world.seeds.contains(crate::seeds::SeedFlags::ZENITH)
        && !world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    world.dungeon_x = x;
    world.dungeon_y = y;
    world
        .gen_npcs
        .push(crate::worldgen::starter_npcs::StarterNpc {
            kind: 37,
            x: (x * 16 + 8) as f32,
            y: (y * 16) as f32,
            home_x: x,
            home_y: y,
            homeless: false,
            direction: 1,
            given_name_key: if only_shimmer_ocean {
                "Old Man James"
            } else {
                ""
            },
            variation: -1,
            name_roll: 0,
            name_variation: -1,
        });
}

/// `LegacyDungeonEntrance.LegacyEntrance`'s generating arm
/// (`Entrances/LegacyDungeonEntrance.cs:31-708`): the un-precalculated
/// entrance `DungeonCrawler.cs:474` runs when the pregen settings are
/// `Legacy` (`:870`).
///
/// Its RNG is its OWN stream — `new UnifiedRandom(settings.RandomSeed)`
/// (`:82`), seeded from the pregen `RandomSeed` (`:823`) — so the pass stream
/// only advances on the final doorway (`:705`): `WorldGen.PlaceTile(...10...,
/// 13)` dispatches to `PlaceDoor`, which picks three `genRand.Next(3)` frame
/// columns when its gate passes (`WorldGen.cs:32099-32105`).
///
/// Ported: the 120x120 liquid/slope wipe (`:89-104`), the `Bounds` seed
/// (`:120`), the outer box + brick shell (`:121-156`), the two wing columns
/// (`:157-208`), the compressed band that unions into `data.dungeonBounds`
/// (`:209-241`), both surface brick-support sweeps (`:242-290`/`:398-446`),
/// the hollow centre (`:291-312`/`:447-456`), the wing columns again
/// (`:447-508`), the stepped shaft band (`:509-539`), the non-underground
/// shell wipe (`:540-580`), the wall column pass (`:592-634`), the drunk
/// strip (`:635-667`) and the 15x3 doorway carve (`:668-707`).
///
/// The outer potential-dungeon bounds (`DungeonCrawler.cs:109`,
/// [`super::dungeon_genvars::create_potential_dungeon_bounds`]) drive both
/// surface brick-support sweeps: the DualDungeon cutoffs
/// (`GetDualDungeonBrickSupportCutoffY` / `outerPotentialDungeonBounds.Top - 5`,
/// `:244-248`/`:400-404`) and the `InAnyPotentialDungeonBounds(x, y - 5)` skip
/// (`:254-257`/`:410-413`).
///
/// Deviations: `GenerateDungeonTree`/`GenerateDungeonStairs` (`:582-591`) are
/// tracked by c30351/c30352 and the paint writes stay omitted
/// (`TilePaintColor`/`WallPaintColor` are `null` on the style-0 wrapper,
/// `DungeonGenerationStyles.cs:682-719`). The `:581`
/// `SetOldManSpawnAndSpawnOldManIfDefaultDungeon` rows `(old_man_x,
/// old_man_y)` are returned to the caller, which runs the entity spawn
/// ([`set_old_man_spawn`]).
fn legacy_entrance(
    world: &mut World,
    ctx: &DungeonPlaceCtx,
    i: i32,
    j: i32,
    strength_x: f64,
    strength_y: f64,
    strength_x2: f64,
    strength_y2: f64,
    brick: u16,
    cracked: u16,
    wall: u16,
    drunk: bool,
    good_world: bool,
    underground: bool,
    buried: bool,
    no_surface: bool,
    world_surface: f64,
    dual: bool,
    left_dungeon: bool,
    er: &mut HallSeed,
    r: &mut HallSeed,
) -> LegacyEntranceResult {
    let w = world.width;
    let h = world.height;
    let surface_high = world.surface_high;
    // `DungeonCrawler.cs:109` — `CreatePotentialDungeonBounds(out inner,
    // out outer, genVars.dungeonSide == Left, 0.1, 0.05)`: the current
    // dungeon's `outerPotentialDungeonBounds` (read by
    // `GetDualDungeonBrickSupportCutoffY`, `DungeonUtils.cs:1641-1648`, and the
    // second sweep's DualDungeon cutoff, `:400-404`) and, for
    // `InAnyPotentialDungeonBounds` (`:2141-2154`), every dungeon's outer rect
    // (both sides under `dualDungeons`, `WorldGen.cs:11483-11486`).
    let (_, outer_self) = super::dungeon_genvars::create_potential_dungeon_bounds(
        w,
        h,
        world_surface,
        surface_high,
        h - 200,
        left_dungeon,
        underground,
    );
    let outer_any: [super::dungeon_bounds::DungeonBounds; 2] = if dual {
        let (_, other_side) = super::dungeon_genvars::create_potential_dungeon_bounds(
            w,
            h,
            world_surface,
            surface_high,
            h - 200,
            !left_dungeon,
            underground,
        );
        [outer_self, other_side]
    } else {
        [outer_self, outer_self]
    };
    // `DungeonUtils.InAnyPotentialDungeonBounds(x, y - 5)`
    // (`DungeonUtils.cs:2135-2154`).
    let in_any_potential_dungeon_bounds = |x: i32, y: i32| -> bool {
        outer_any.iter().any(|b| b.contains_with_fluff(x, y, 0))
    };
    // `:89-104` — the 120x120 liquid/slope wipe around the anchor.
    let num = 60;
    for k in (i - num)..(i + num) {
        for l in (j - num)..(j + num) {
            let Some(t) = world.tile_mut(k, l) else { continue };
            t.liquid = 0;
            t.set_liquid_kind(crate::tile::LiquidKind::Water);
            clear_slope(t);
        }
    }
    // `:105-119` — the anchor vector and the dungeon's inward side.
    let mut zero_x = i as f64;
    let mut zero_y = j as f64 - strength_y / 2.0;
    let shared_top = zero_y as i32;
    let mut num2 = 1i32;
    if i > w / 2 {
        num2 = -1;
    }
    if drunk || good_world {
        num2 *= -1;
    }
    let mut bounds = super::dungeon_bounds::DungeonBounds::new(w, h);
    bounds.set_bounds(zero_x as i32, zero_y as i32, zero_x as i32, zero_y as i32);
    // `:121-125` — the outer box (Next(2,5) x3, then Next(8,16)).
    let mut num3 = clamp_i(
        (zero_x - strength_x * 0.6000000238418579 - er.range(2, 5) as f64) as i32,
        0,
        w - 1,
    );
    let mut num4 = clamp_i(
        (zero_x + strength_x * 0.6000000238418579 + er.range(2, 5) as f64) as i32,
        0,
        w - 1,
    );
    let mut num5 = clamp_i(
        (zero_y - strength_y * 0.6000000238418579 - er.range(2, 5) as f64) as i32,
        0,
        h - 1,
    );
    let mut num6 = clamp_i(
        (zero_y + strength_y * 0.6000000238418579 + er.range(8, 16) as f64) as i32,
        0,
        h - 1,
    );
    bounds_union(&mut bounds, num3, num5, num4, num6);
    // `:126-156` — the brick shell (the inner ring keeps the brick wall).
    for m in num3..num4 {
        for n in num5..num6 {
            let Some(t) = world.tile_mut(m, n) else { continue };
            t.liquid = 0;
            if t.wall == wall {
                continue;
            }
            t.wall = 0;
            if m > num3 + 1 && m < num4 - 2 && n > num5 + 1 && n < num6 - 2 {
                t.wall = wall;
            }
            change_tile_type(t, brick, false);
        }
    }
    // `:157-182` — the left wing column.
    let mut num7 = clamp_i(num3, 0, w - 1);
    let mut num8 = clamp_i(num3 + 5 + er.range(0, 4) as i32, 0, w - 1);
    let mut num9 = clamp_i(num5 - 3 - er.range(0, 3) as i32, 0, h - 1);
    let mut num10 = clamp_i(num5, 0, h - 1);
    bounds_union(&mut bounds, num7, num9, num8, num10);
    for x in num7..num8 {
        for y in num9..num10 {
            let Some(t) = world.tile_mut(x, y) else { continue };
            t.liquid = 0;
            if t.wall != wall {
                change_tile_type(t, brick, false);
            }
        }
    }
    // `:183-208` — the right wing column.
    num7 = clamp_i(num4 - 5 - er.range(0, 4) as i32, 0, w - 1);
    num8 = clamp_i(num4, 0, w - 1);
    num9 = clamp_i(num5 - 3 - er.range(0, 3) as i32, 0, h - 1);
    num10 = clamp_i(num5, 0, h - 1);
    bounds_union(&mut bounds, num7, num9, num8, num10);
    for x in num7..num8 {
        for y in num9..num10 {
            let Some(t) = world.tile_mut(x, y) else { continue };
            t.liquid = 0;
            if t.wall != wall {
                change_tile_type(t, brick, false);
            }
        }
    }
    // `:209-241` — the compressed band unioned into `data.dungeonBounds`
    // (Next(4) then Next(2), in that source order).
    let mut num15 = 2 + er.range(0, 4) as i32;
    let mut num16 = 1 + er.range(0, 2) as i32;
    let mut num17 = 0i32;
    let num18 = clamp_i(num5 - num16, 0, h - 1);
    let shared_rect = (num3, num18, num4, num5);
    {
        let mut x = num3;
        while x < num4 {
            for y in num18..num5 {
                bounds_union(&mut bounds, x, y, x, y);
                let Some(t) = world.tile_mut(x, y) else { continue };
                t.liquid = 0;
                if t.wall != wall {
                    change_tile_type(t, brick, false);
                }
            }
            num17 += 1;
            x += 1;
            if num17 >= num15 {
                x += num15;
                num17 = 0;
            }
        }
    }
    // `:242-290` — the surface brick support: `num21 = Main.worldSurface`
    // (`:244`), or `GetDualDungeonBrickSupportCutoffY`
    // (`DungeonUtils.cs:1641-1648`: `outerPotentialDungeonBounds.Top - 5`
    // underground, `Top - 10` otherwise) under `DualDungeon` (`:245-248`).
    let cutoff = if dual {
        if underground {
            (outer_self.top() - 5) as f64
        } else {
            (outer_self.top() - 10) as f64
        }
    } else {
        world_surface as f64
    };
    for x in num3..num4 {
        let mut y = num5;
        while (y as f64) < cutoff {
            let Some(t) = world.tile_mut(x, y) else { y += 1; continue };
            t.liquid = 0;
            // `:254-257` — `if (DungeonUtils.InAnyPotentialDungeonBounds(x, y - 5)) continue;`
            if in_any_potential_dungeon_bounds(x, y - 5) {
                y += 1;
                continue;
            }
            let flag = t.active() && !(t.kind == brick || t.kind == cracked);
            let flag2 = t.wall != wall;
            // A06-0049: `IsConsideredDungeonWall` over the current dungeon's
            // augmented sets (`LegacyDungeonEntrance.cs:261`/`:417`).
            let flag3 = super::dungeon_room_content::is_considered_dungeon_wall(
                &ctx.sets,
                0,
                t.wall,
                false,
            );
            if (t.active() && flag) || !flag3 {
                change_tile_type(t, brick, false);
                if x > num3 && x < num4 - 1 {
                    t.wall = wall;
                }
            } else if flag2 && x > num3 && x < num4 - 1 {
                t.wall = wall;
            }
            y += 1;
        }
    }
    // `:291-312` — the hollow centre.
    num3 = clamp_i((zero_x - strength_x * 0.5) as i32, 0, w - 1);
    num4 = clamp_i((zero_x + strength_x * 0.5) as i32, 0, w - 1);
    num5 = clamp_i((zero_y - strength_y * 0.5) as i32, 0, h - 1);
    num6 = clamp_i((zero_y + strength_y * 0.5) as i32, 0, h - 1);
    bounds_union(&mut bounds, num3, num5, num4, num6);
    for x in num3..num4 {
        for y in num5..num6 {
            let Some(t) = world.tile_mut(x, y) else { continue };
            t.liquid = 0;
            t.flags &= !FLAG_ACTIVE;
            t.wall = wall;
        }
    }
    // `:313-347` — the cross-column scan for the doorway platform (the
    // `Main.wallDungeon` test is `is_dungeon_wall`).
    let mut platform = None;
    let num27 = num6;
    for n28 in 0..20 {
        let mut num26 = zero_x as i32 - n28;
        if num26 <= 0 {
            break;
        }
        if let Some(t) = world.tile(num26, num27) {
            if !t.active() && super::dungeon_features::is_dungeon_wall(t.wall) {
                platform = Some((num26, num27));
                break;
            }
        }
        num26 = zero_x as i32 + n28;
        if num26 >= w {
            break;
        }
        if let Some(t) = world.tile(num26, num27) {
            if !t.active() && super::dungeon_features::is_dungeon_wall(t.wall) {
                platform = Some((num26, num27));
                break;
            }
        }
    }
    // `:348-358` — the second segment's origin and box.
    zero_x += strength_x * 0.6000000238418579 * num2 as f64;
    zero_y += strength_y * 0.5;
    let sx = strength_x2;
    let sy = strength_y2;
    zero_x += sx * 0.550000011920929 * num2 as f64;
    zero_y -= sy * 0.5;
    num3 = clamp_i(
        (zero_x - sx * 0.6000000238418579 - er.range(1, 3) as f64) as i32,
        0,
        w - 1,
    );
    num4 = clamp_i(
        (zero_x + sx * 0.6000000238418579 + er.range(1, 3) as f64) as i32,
        0,
        w - 1,
    );
    num5 = clamp_i(
        (zero_y - sy * 0.6000000238418579 - er.range(1, 3) as f64) as i32,
        0,
        h - 1,
    );
    num6 = clamp_i(
        (zero_y + sy * 0.6000000238418579 + er.range(6, 16) as f64) as i32,
        0,
        h - 1,
    );
    bounds_union(&mut bounds, num3, num5, num4, num6);
    // `:359-396` — the second shell, gated to the inward half.
    for x in num3..num4 {
        for y in num5..num6 {
            let Some(t) = world.tile_mut(x, y) else { continue };
            if t.active() && t.kind == brick {
                continue;
            }
            t.liquid = 0;
            let flag4 = if num2 < 0 {
                (x as f64) >= zero_x - sx * 0.5
            } else {
                (x as f64) <= zero_x + sx * 0.5 - 1.0
            };
            if flag4 {
                t.wall = 0;
                change_tile_type(t, brick, false);
            }
        }
    }
    // `:397` + `:398-446` — the second surface support sweep: `num31 =
    // Main.worldSurface` (`:400`), or `outerPotentialDungeonBounds.Top - 5`
    // under `DualDungeon` (`:401-404`).
    bounds_union(&mut bounds, num3, num5, num4, world_surface as i32);
    let cutoff2 = if dual {
        (outer_self.top() - 5) as f64
    } else {
        world_surface
    };
    for x in num3..num4 {
        let mut y = num6;
        while (y as f64) < cutoff2 {
            let Some(t) = world.tile_mut(x, y) else { y += 1; continue };
            t.liquid = 0;
            // `:410-413` — `if (DungeonUtils.InAnyPotentialDungeonBounds(x, y - 5)) continue;`
            if in_any_potential_dungeon_bounds(x, y - 5) {
                y += 1;
                continue;
            }
            let flag = t.active() && !(t.kind == brick || t.kind == cracked);
            let flag2 = t.wall != wall;
            // A06-0049: `IsConsideredDungeonWall` over the current dungeon's
            // augmented sets (`LegacyDungeonEntrance.cs:261`/`:417`).
            let flag3 = super::dungeon_room_content::is_considered_dungeon_wall(
                &ctx.sets,
                0,
                t.wall,
                false,
            );
            if (t.active() && flag) || !flag3 {
                change_tile_type(t, brick, false);
                if x > num3 && x < num4 - 1 {
                    t.wall = wall;
                }
            } else if flag2 && x > num3 && x < num4 - 1 {
                t.wall = wall;
            }
            y += 1;
        }
    }
    // `:447-508` — the wings again (`num7++` on the inward side).
    num3 = clamp_i((zero_x - sx * 0.5) as i32, 0, w - 1);
    num4 = clamp_i((zero_x + sx * 0.5) as i32, 0, w - 1);
    num7 = num3;
    if num2 < 0 {
        num7 += 1;
    }
    num8 = clamp_i(num7 + 5 + er.range(0, 4) as i32, 0, w - 1);
    num9 = clamp_i(num5 - 3 - er.range(0, 3) as i32, 0, h - 1);
    num10 = clamp_i(num5, 0, h - 1);
    bounds_union(&mut bounds, num7, num9, num8, num10);
    for x in num7..num8 {
        for y in num9..num10 {
            let Some(t) = world.tile_mut(x, y) else { continue };
            t.liquid = 0;
            if t.wall != wall {
                change_tile_type(t, brick, false);
            }
        }
    }
    num7 = clamp_i(num4 - 5 - er.range(0, 4) as i32, 0, w - 1);
    num8 = clamp_i(num4, 0, w - 1);
    num9 = clamp_i(num5 - 3 - er.range(0, 3) as i32, 0, h - 1);
    num10 = clamp_i(num5, 0, h - 1);
    bounds_union(&mut bounds, num7, num9, num8, num10);
    for x in num7..num8 {
        for y in num9..num10 {
            let Some(t) = world.tile_mut(x, y) else { continue };
            t.liquid = 0;
            if t.wall != wall {
                change_tile_type(t, brick, false);
            }
        }
    }
    if num2 < 0 {
        num4 += 1;
    }
    // `:509-539` — the stepped shaft band (Next(2) then Next(4)).
    num16 = 1 + er.range(0, 2) as i32;
    num15 = 2 + er.range(0, 4) as i32;
    num17 = 0;
    let num18b = clamp_i(num5 - num16, 0, h - 1);
    {
        let mut x = num3 + 1;
        while x < num4 - 1 {
            for y in num18b..num5 {
                let Some(t) = world.tile_mut(x, y) else { continue };
                t.liquid = 0;
                if t.wall != wall {
                    change_tile_type(t, brick, false);
                }
            }
            num17 += 1;
            x += 1;
            if num17 >= num15 {
                x += num15;
                num17 = 0;
            }
        }
    }
    // `:540-580` — the non-underground outer wipe. The two Y bounds clamp by
    // `maxTilesX` in the C# (`:544-545`); kept verbatim.
    if !underground && !buried {
        num3 = clamp_i((zero_x - sx * 0.6) as i32, 0, w - 1);
        num4 = clamp_i((zero_x + sx * 0.6) as i32, 0, w - 1);
        num5 = clamp_i((zero_y - sy * 0.6) as i32, 0, w - 1);
        num6 = clamp_i((zero_y + sy * 0.6) as i32, 0, w - 1);
        bounds_union(&mut bounds, num3, num5, num4, num6);
        for x in num3..num4 {
            for y in num5..num6 {
                let Some(t) = world.tile_mut(x, y) else { continue };
                t.liquid = 0;
                t.wall = 0;
            }
        }
    }
    // `:559-580` — the final hollow centre.
    num3 = clamp_i((zero_x - sx * 0.5) as i32, 0, w - 1);
    num4 = clamp_i((zero_x + sx * 0.5) as i32, 0, w - 1);
    num5 = clamp_i((zero_y - sy * 0.5) as i32, 0, h - 1);
    num6 = clamp_i((zero_y + sy * 0.5) as i32, 0, h - 1);
    if (underground || buried) && num2 == -1 {
        num3 = clamp_i(num3 + 1, 0, w - 1);
        num4 = clamp_i(num4 + 1, 0, w - 1);
    }
    bounds_union(&mut bounds, num3, num5, num4, num6);
    for x in num3..num4 {
        for y in num5..num6 {
            let Some(t) = world.tile_mut(x, y) else { continue };
            t.liquid = 0;
            t.flags &= !FLAG_ACTIVE;
            t.wall = 0;
        }
    }
    // `:581` — `SetOldManSpawnAndSpawnOldManIfDefaultDungeon((int)zero.X,
    // num6, generating)` carries the pair the caller writes to
    // `Main.dungeonX/Y` and spawns the Old Man at (`DungeonUtils.cs:1667-1687`);
    // `old_man_y` is also the row the EarlyDual tail reads.
    let old_man_x = zero_x as i32;
    let old_man_y = num6;
    // `:582-585` — `if (generating && DungeonEntranceHasATree)
    // GenerateDungeonTree(data, generatingDungeonPositionX, (int)worldSurface,
    // generatingDungeonPositionY)` with the default `generateRoots = true`.
    let only_shimmer_ocean = world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
        && world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
        && !world.seeds.contains(crate::seeds::SeedFlags::REMIX)
        && !world.seeds.contains(crate::seeds::SeedFlags::ZENITH)
        && !world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    if drunk && !only_shimmer_ocean {
        let tree_surface = world.world_surface as i32;
        super::dungeon_entrances::generate_dungeon_tree(
            world,
            brick,
            i,
            tree_surface,
            j,
            true,
            r,
        );
    }
    // `:586-591` — `GenerateDungeonStairs` remains a documented deviation
    // (the port's entrance stairs are tracked separately).
    // `:592-634` — the wall columns (PlaceWall writes only into wall-0 cells).
    num16 = 1 + er.range(0, 2) as i32;
    num15 = 2 + er.range(0, 4) as i32;
    num17 = 0;
    let mut n3 = (zero_x - sx * 0.5) as i32;
    let mut n4 = (zero_x + sx * 0.5) as i32;
    if underground || buried {
        if num2 == -1 {
            n3 += 1;
            n4 += 1;
        }
    } else {
        n3 += 2;
        n4 -= 2;
    }
    n3 = clamp_i(n3, 0, w - 1);
    n4 = clamp_i(n4, 0, w - 1);
    {
        let mut x = n3;
        while x < n4 {
            for y in num5..(num6 + 1) {
                if x <= 1 || y <= 1 || x >= w - 2 || y >= h - 2 {
                    continue;
                }
                let ci = world.index(x, y);
                if world.tiles[ci].wall == 0 {
                    world.tiles[ci].wall = wall;
                    // `LegacyDungeonEntrance.cs:618` `WorldGen.PlaceWall` →
                    // `SquareWallFrame(i, j)` (`WorldGen.cs:75970`): no
                    // generatingWorld guard in `Framing.WallFrame`; the centre
                    // reset roll rides the pass stream (`r`, `genRand`), not
                    // the entrance's own `er` stream (A06-0016).
                    let _ = crate::framing::reframe_walls_area_with_rng(
                        world,
                        x,
                        y,
                        1,
                        true,
                        &mut r.state,
                    );
                }
            }
            if !underground && !buried {
                num17 += 1;
                if num17 >= num15 {
                    x += num15 * 2;
                    num17 = 0;
                }
            }
            x += 1;
        }
    }
    // `:635-667` — the drunk strip (three columns, brick-filled).
    if drunk && !no_surface {
        num3 = (zero_x - sx * 0.5) as i32;
        num4 = (zero_x + sx * 0.5) as i32;
        if num2 == 1 {
            num3 = num4 - 3;
        } else {
            num4 = num3 + 3;
        }
        num3 = clamp_i(num3, 0, w - 1);
        num4 = clamp_i(num4, 0, w - 1);
        bounds_union(&mut bounds, num3, num5, num4, num6);
        for x in num3..num4 {
            for y in num5..(num6 + 1) {
                let Some(t) = world.tile_mut(x, y) else { continue };
                change_tile_type(t, brick, false);
            }
        }
    }
    // `:668-683` — the 15x3 doorway box.
    zero_x -= sx * 0.6000000238418579 * num2 as f64;
    zero_y += sy * 0.5;
    let sx = 15.0f64;
    let sy = 3.0f64;
    zero_y -= sy * 0.5;
    num3 = clamp_i((zero_x - sx * 0.5) as i32, 0, w - 1);
    num4 = clamp_i((zero_x + sx * 0.5) as i32, 0, w - 1);
    num5 = clamp_i((zero_y - sy * 0.5) as i32, 0, h - 1);
    num6 = clamp_i((zero_y + sy * 0.5) as i32, 0, h - 1);
    bounds_union(&mut bounds, num3, num5, num4, num6);
    if num2 < 0 {
        zero_x -= 1.0;
    }
    let val_x = zero_x as i32;
    let val_y = (zero_y + 1.0) as i32;
    // `:684-702` — the doorway carve (inward half walls, everything emptied).
    for x in num3..num4 {
        for y in num5..num6 {
            let Some(t) = world.tile_mut(x, y) else { continue };
            t.flags &= !FLAG_ACTIVE;
            if (num2 > 0 && (x as f64) < zero_x)
                || (num2 < 0 && (x as f64) > zero_x)
                || underground
                || buried
            {
                t.wall = wall;
            }
        }
    }
    // `:705` — `WorldGen.PlaceTile(val.X, val.Y, 10, mute, forced:false, -1,
    // 13)`: the `:59868-59886` dispatch places the 1x3 doorway and spends
    // three `genRand.Next(3)` frames on the pass stream.
    let _ = place_door(world, val_x, val_y, 13, r);
    // `:707` — `Bounds.CalculateHitbox()`.
    let hb = bounds.calculate_hitbox();
    LegacyEntranceResult {
        hitbox: (hb.x, hb.y, hb.x + hb.width, hb.y + hb.height),
        shared_top,
        shared_rect,
        platform,
        old_man_y,
        old_man_x,
    }
}


/// `DungeonGlobalEarlyDualDungeonFeatures.EarlyDungeonFeatures`
/// (`DungeonGlobalEarlyDualDungeonFeatures.cs:26-661`), the classic-world
/// slice. The feature runs on EVERY world (`DungeonCrawler.cs:497`); the
/// style-gated arms (`dictionary` keys 1/2/3/4/5/9, the dual room loop, the
/// biome altar) need a `dungeonGenerationStyles` quad that only a dual world
/// has, and the per-room `GenerateEarlyDungeonFeaturesInRoom` loop
/// (`:588-591`) is a no-op for the Legacy provider's rooms (the base
/// `DungeonRoom` override returns unless `DungeonType.DualDungeon`,
/// `Rooms/DungeonRoom.cs:61-67`). What is left on a classic world is the
/// `DungeonType.Default` pit-trap tail (`:618-660`), which the `:618-621`
/// `if (data.Type != DungeonType.Default) return;` skips on a dual world
/// (`dual`). `dungeon_y` is `Main.dungeonY` at the `:497` call (the entrance's
/// `SetOldManSpawnAndSpawnOldManIfDefaultDungeon` row:
/// `LegacyDungeonEntrance.cs:581` or the Dome/Tower `j - 30` of
/// `DomeDungeonEntrance.cs:84`/`TowerDungeonEntrance.cs:83`).
///
/// Its draws: `Next(Left, Right)`, `Next(lo, Bottom)`,
/// `makeNextPitTrapFlooded || Next(8) == 0` (the `||` short-circuits — no
/// draw while the flag is set), `Next(6, 10)` and the pit settings'
/// `Next(8, 19)`/`Next(19, 46)`/`Next(6, 10)`, then the pit's own RNG-free
/// carve. The loop advances `+1501` on a placed pit (the `num43 += 1500`
/// plus the `for` increment) and `+2` on a failure.
#[allow(clippy::too_many_arguments)]
fn early_dual_features(
    world: &mut World,
    fp: &super::dungeon_features::DungeonFootprint,
    style: &super::dungeon_room_content::RoomStyle,
    dual: bool,
    dungeon_y: i32,
    make_next_pit_trap_flooded: &mut bool,
    r: &mut HallSeed,
) -> Vec<(i32, i32, i32, i32)> {
    // `DungeonPitTrap.Bounds` of every placed pit (`DungeonPitTrap.cs:167`):
    // a generated pit refuses `DungeonGlobalBookshelves` inside its bounds
    // (`DungeonPitTrap.cs:33-39`), so the bookshelf pass vetoes these cells.
    let mut traps: Vec<(i32, i32, i32, i32)> = Vec::new();
    // `:618-621` — the pit-trap tail is `DungeonType.Default` only:
    // `if (data.Type != DungeonType.Default) return;`.
    if dual {
        return traps;
    }
    // `:622` — `num6 = (int)(maxTilesX * 2.0 * dungeonStepScalar)`.
    let num6 = (world.width as f64 * 2.0) as i32;
    let mut num43 = 0i32;
    while num43 < num6 {
        // `:626` — `Next(dungeonBounds.Left, dungeonBounds.Right)`.
        let x3 = r.range_i(fp.left, fp.right);
        // `:627-635` — the top, lifted to `Main.dungeonY + 25` and then to
        // `Main.worldSurface`.
        let mut num44 = fp.top;
        if num44 < dungeon_y + 25 {
            num44 = dungeon_y + 25;
        }
        if (num44 as f64) < world.world_surface {
            num44 = world.world_surface as i32;
        }
        // `:636` — `Next(num44, dungeonBounds.Bottom)`.
        let y2 = r.range_i(num44, fp.bottom);
        // `:637` — `makeNextPitTrapFlooded || Next(8) == 0`.
        let flag3 = *make_next_pit_trap_flooded || r.next(8) == 0;
        // `:638` — `Next(6, 10)`.
        let num45 = r.range(6, 10) as i32;
        // `:639-648` — the settings' own draws, in source order.
        let width = r.range(8, 19) as i32;
        let height = r.range(19, 46) as i32;
        let edge_width = r.range(6, 10) as i32;
        let mut trap_bounds = None;
        if pit_trap(
            world,
            style,
            x3,
            y2,
            width,
            height,
            edge_width,
            num45,
            num45,
            flag3,
            &mut trap_bounds,
        ) {
            if let Some(bounds) = trap_bounds {
                traps.push(bounds);
            }
            if flag3 {
                // `:650-653` — the flag drops after the first flooded pit.
                *make_next_pit_trap_flooded = false;
            }
            num43 += 1500;
        } else {
            num43 += 1;
        }
        // The `for (; num43 < num6; num43++)` increment.
        num43 += 1;
    }
    traps
}

/// `DungeonPitTrap.PitTrap` (`Features/DungeonPitTrap.cs:42-403`) for a
/// classic (non-dual) world. `flag` is `data.Type == DualDungeon`; every dual
/// arm (`:63-70`, `:81-84`, `:110-127`, `:153-166`, `:169-193`, `:228-231`,
/// `:262-272`, `:311-322`) is skipped exactly as the C# `if (flag)` gates it,
/// and the wire/actuator/plate pass (`:330-400`) never runs because the
/// classic pit-trap tile is the cracked brick
/// (`PitTrapTileType = brickCrackedTileType`, `DungeonGenerationStyles.cs:107`)
/// so `TileID.Sets.CrackedBricks[pit]` is true. `TileID.Sets.Falling` has no
/// cracked-brick entry, so `flag2` (falling) is false too.
#[allow(clippy::too_many_arguments)]
fn pit_trap(
    world: &mut World,
    style: &super::dungeon_room_content::RoomStyle,
    i: i32,
    j: i32,
    width: i32,
    height: i32,
    edge_width: i32,
    edge_height: i32,
    top_density: i32,
    flooded: bool,
    out_bounds: &mut Option<(i32, i32, i32, i32)>,
) -> bool {
    let brick = style.brick_tile;
    let pit = style.pit_trap_tile;
    let brick_wall = style.brick_wall;
    let _ = top_density;
    let mut num = j;
    let mut num2 = num;
    let num3 = height;
    // `:59-62`.
    if width < 1 || num3 < 1 {
        return false;
    }
    let num6 = width + edge_width;
    let num7 = num3 + edge_height;
    // `:73-76` — `!InWorld(i, num, Max(num6, num7))`.
    if !in_world(world, i, num, num6.max(num7)) {
        return false;
    }
    // `:77-80` — the cell must sit inside a dungeon wall.
    if !world
        .tile(i, num)
        .is_some_and(|t| super::dungeon_features::is_dungeon_wall(t.wall))
    {
        return false;
    }
    // `:85-88`.
    if active(world, i, num) {
        return false;
    }
    // `:89-105` — descend to the first solid row (tile 48 refuses).
    for k in num..world.height {
        if k > underworld_layer(world.height) {
            return false;
        }
        // A06-0048: `WorldGen.SolidTile` inside the MakeDungeon window
        // (`SetCrackedBrickSolidity(false)`), so cracked bricks do not anchor.
        if active(world, i, k) && solid_tile(world, i, k, CrackedSolidity(false)) {
            if kind_at(world, i, k) == 48 {
                return false;
            }
            num = k;
            num2 = k;
            break;
        }
    }
    // `:106-109` — both flanks of the floor row must be dungeon wall.
    let left_wall = world
        .tile(i - width, num)
        .is_some_and(|t| super::dungeon_features::is_dungeon_wall(t.wall));
    let right_wall = world
        .tile(i + width, num)
        .is_some_and(|t| super::dungeon_features::is_dungeon_wall(t.wall));
    if !left_wall || !right_wall {
        return false;
    }
    // `:128-147` — the 30-row roof search (the first row clear of dungeon
    // tiles across the shaft's width).
    for n in num..(num + 30) {
        let mut clear = true;
        for x in (i - width)..=(i + width) {
            if active(world, x, n) && super::dungeon_features::is_dungeon_tile(kind_at(world, x, n)) {
                clear = false;
                break;
            }
        }
        if clear {
            num = n;
            break;
        }
    }
    // `:148-151`.
    if num + num7 >= underworld_layer(world.height) {
        return false;
    }
    // `:167-168` — `Bounds.SetBounds(i - num6, num2, i + num6, num + num7)`
    // then `CalculateHitbox`; every edge is clamped to `[10, max - 10]`
    // (`DungeonBounds.cs:53-99`). A generated pit vetoes the bookshelf pass
    // inside this hitbox (`DungeonPitTrap.cs:33-39`).
    let cl = |v: i32, m: i32| v.clamp(10, (m - 10).max(10));
    let trap_bounds = (
        cl(i - num6, world.width),
        cl(num2, world.height),
        cl(i + num6, world.width),
        cl(num + num7, world.height),
    );
    // `:194-207` — the classic occupancy gate over the shaft.
    for x in (i - width)..=(i + width) {
        for y in num..=(num + num3) {
            let kind = kind_at(world, x, y);
            if active(world, x, y)
                && (super::dungeon_features::is_dungeon_tile(kind)
                    || crate::tiledata::SET_CRACKED_BRICKS.has(kind)
                    || kind == pit)
            {
                return false;
            }
        }
    }
    // `:208-222` — the existing dungeon tiles below the floor become the
    // pit-trap tile (still `generating`, non-dual).
    for x in (i - width)..=(i + width) {
        for y in num2..=(num + num3) {
            if active(world, x, y) && super::dungeon_features::is_dungeon_tile(kind_at(world, x, y)) {
                let t = tile_mut_at(world, x, y);
                change_tile_type(t, pit, true);
                change_wall_type(t, brick_wall, false);
            }
        }
    }
    // `:223-256` — the outer shell write around the shaft.
    for num18 in (i - num6)..=(i + num6) {
        for num20 in num2..=(num + num7) {
            let Some(t) = world.tile_mut(num18, num20) else { continue };
            // `:235-236` — `tile7.liquidType(0); tile7.liquid = 0;`.
            t.clear_liquid_kind();
            t.liquid = 0;
            if super::dungeon_features::is_dungeon_wall(t.wall) {
                continue;
            }
            if num18 > i - num6 && num18 < i + num6 && num20 < num + num7 {
                let keep_wall = t.wall;
                change_tile_type(t, brick, true);
                if !super::dungeon_features::is_dungeon_wall(keep_wall) {
                    change_wall_type(t, brick_wall, false);
                }
            } else {
                change_tile_type(t, brick, false);
            }
        }
    }
    // `:257-329` — the inner carve: liquid, the 48 shell and the clear.
    for num21 in (i - width)..=(i + width) {
        for num23 in num2..=(num + num3) {
            if !world.tile(num21, num23).is_some_and(|t| t.kind != pit) {
                continue;
            }
            let num24 = num21 == i - width && active(world, num21 - 1, num23);
            let flag7 = num21 == i + width && active(world, num21 + 1, num23);
            let flag8 = num23 == num + num3 && active(world, num21, num23 + 1);
            let flag9 = num21 == i - width + 1 && num23 % 2 == 0 && active(world, num21 - 1, num23);
            let flag10 = num21 == i + width - 1 && num23 % 2 == 0 && active(world, num21 + 1, num23);
            let flag11 =
                num23 == num + num3 - 1 && num21 % 2 == 0 && active(world, num21, num23 + 1);
            let t = tile_mut_at(world, num21, num23);
            // `:287-296` — both flooded arms call `liquidType(0)` first.
            t.clear_liquid_kind();
            t.liquid = if flooded { u8::MAX } else { 0 };
            if num24 || flag7 || flag8 || flag9 || flag10 || flag11 {
                change_tile_type(t, 48, false);
            } else {
                t.flags &= !crate::tile::FLAG_ACTIVE;
            }
        }
    }
    *out_bounds = Some(trap_bounds);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worldgen::noise::PassRng;

    /// A flat stone world with the dirt-over-stone wall baseline (the same
    /// fixture shape the port's dungeon tests use).
    fn flat_world(width: i32, height: i32, surface: i32) -> World {
        let mut w = World::new("d".into(), width, height);
        for x in 0..width {
            for y in 0..height {
                let i = w.index(x, y);
                let mut t = Tile::default();
                if y >= surface {
                    t.kind = 1;
                    t.flags |= FLAG_ACTIVE;
                    if y > surface + 2 {
                        t.wall = 1;
                    }
                }
                w.tiles[i] = t;
            }
        }
        w
    }

    /// dungeon_2413: the four `SetupDungeonGenVarVariables` draws
    /// (`DungeonCrawler.cs:54-213`) now ride the Dunes pass stream, so the
    /// tests roll them on the same seed first — the dungeon stream then sees
    /// exactly the position it saw when the setup lived in
    /// [`generate_dungeon`].
    fn generate_with_setup(
        world: &mut World,
        x0: i32,
        surface_y: i32,
        r: &mut HallSeed,
    ) -> (i32, i32, i32) {
        let mut pass = PassRng(r.take_inner());
        let setup = DungeonGenVarSetup::roll(
            &mut pass,
            world.seeds,
            world.crimson,
            world
                .micro_seeds
                .contains(crate::seeds::MicroSeedFlags::SURFACE_IS_IN_SPACE),
        );
        r.restore_inner(pass.0);
        generate_dungeon_with_setup(world, x0, surface_y, 0, r, &setup, None)
    }

    /// `MakeDungeon`'s `:0.94` step: the crawl and the spikes leave the rooms
    /// dark, then `DungeonGlobalLights` (`DungeonCrawler.cs:516`) hangs its
    /// lanterns and chandeliers and wires a switch to each.
    #[test]
    fn test_dungeon_features_the_lights_land_after_the_crawl() {
        let mut w = flat_world(4200, 600, 60);
        let mut rng = HallSeed::new(0x5EED);
        generate_with_setup(&mut w, 2100, 60, &mut rng);
        let mut lanterns = 0usize;
        let mut chandeliers = 0usize;
        for t in &w.tiles {
            if !t.active() {
                continue;
            }
            if t.kind == super::super::dungeon_features::LANTERN {
                lanterns += 1;
            }
            if t.kind == super::super::dungeon_features::CHANDELIER {
                chandeliers += 1;
            }
        }
        assert!(
            lanterns > 0,
            "the light pass hangs lanterns (lanterns {lanterns}, chandeliers {chandeliers})"
        );
        // A lantern is a 1x2-top object: its cells always come in pairs.
        assert_eq!(lanterns % 2, 0, "lantern cells are pairs");
    }

    /// `DungeonCrawler.cs:503`: `DungeonGlobalWallVariants` runs after the
    /// crawl, so the generated dungeon's interior walls carry the colour's
    /// painted variants and not just the base brick wall.
    #[test]
    fn test_dungeon_features_the_painted_walls_land_after_the_crawl() {
        let mut w = flat_world(4200, 600, 60);
        let mut rng = HallSeed::new(0x5EED);
        generate_with_setup(&mut w, 2100, 60, &mut rng);
        let mut base = 0usize;
        let mut painted = 0usize;
        for t in &w.tiles {
            match t.wall {
                7 | 8 | 9 => base += 1,
                94..=99 => painted += 1,
                _ => {}
            }
        }
        assert!(
            base + painted > 500,
            "the dungeon is walled ({})",
            base + painted
        );
        assert!(
            painted > 0,
            "the painted variants land ({painted} of {})",
            base + painted
        );
    }

    /// `DungeonCrawler.cs:518`: `DungeonGlobalTraps` runs after the lights, so
    /// the generated dungeon carries dart traps (137) with their plates (135).
    #[test]
    fn test_dungeon_features_the_traps_land_after_the_crawl() {
        let mut w = flat_world(4200, 600, 60);
        // The fixture's terrain starts at row 60 and the same 60 is handed to
        // the entrance walk, but `World::new` leaves `world_surface` at
        // `height * 0.25` (`world.rs:1208`), i.e. 150 here. The trap pass
        // samples `genRand.Next((int)Main.worldSurface, data.dungeonBounds
        // .Bottom)` (`DungeonGlobalTraps.cs:37-38`) and returns 0 when that
        // lower bound is at/under the dungeon bottom
        // (`dungeon_features.rs:1689-1692`). `Main.worldSurface` is the
        // terrain surface, so the fixture must report its own surface line;
        // the seed point + `Inflate(25)` (`DungeonCrawler.cs:513-514`) then keep
        // `fp.bottom >= start_row + 25 >= 75 > 60` and the band non-empty.
        w.world_surface = 60.0;
        let mut rng = HallSeed::new(0x5EED);
        generate_with_setup(&mut w, 2100, 60, &mut rng);
        let traps = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 137)
            .count();
        let plates = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 135)
            .count();
        // The pass spends its budget on attempts; this generated fixture does
        // offer 5..50-tile pockets below the surface line, so the pass must
        // place at least one dart (the no-pocket arm is witnessed in
        // `dungeon_features::tests::a_room_too_narrow_pockets_no_dart`).
        // A dart always leaves its plate behind it.
        // A later trap's plate can land on an earlier dart's wall cell (the
        // C# has no cross-trap protection), so every dart comes from a plate
        // but a plate may outlive its dart.
        assert!(
            traps > 0 && plates >= traps,
            "the trap pass ran and each dart trap has a plate ({traps} darts vs {plates} plates)"
        );
    }

    /// `DungeonCrawler.cs:524`: `DungeonGlobalBanners` runs last, so the
    /// generated dungeon carries banners (91) in runs of three.
    #[test]
    fn test_dungeon_features_the_banners_land_after_the_crawl() {
        let mut w = flat_world(4200, 600, 60);
        let mut rng = HallSeed::new(0x5EED);
        generate_with_setup(&mut w, 2100, 60, &mut rng);
        let cells = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 91)
            .count();
        assert_eq!(cells % 3, 0, "banner cells come in threes ({cells})");
        assert!(cells > 0, "the pass hangs banners in the test dungeon");
    }

    #[test]
    fn test_dungeon_1_the_color_roll_carries_its_bricks() {
        // `SetupDungeonGenVarVariables`'s triple: the brick/wall/cracked
        // rows stay in lockstep across the three colours.
        let mut rng = HallSeed::new(7);
        for _ in 0..50 {
            let c = DungeonColor::roll(&mut |n| rng.next(n), false, false);
            let (t, w, ck) = (c.brick_tile(), c.brick_wall(), c.cracked_tile());
            match c {
                DungeonColor::Blue => assert_eq!((t, w, ck), (41, 7, 481)),
                DungeonColor::Green => assert_eq!((t, w, ck), (43, 8, 482)),
                DungeonColor::Pink => assert_eq!((t, w, ck), (44, 9, 483)),
            }
        }
    }

    #[test]
    fn test_dungeon_1_the_step_count_follows_the_formula() {
        // `MakeDungeon` :378-381: `width / 60 + Next(0, num / 3)` — the
        // 4200-wide world rolls 70 + `Next(0, 23)`.
        let mut rng = HallSeed::new(11);
        for _ in 0..50 {
            let s = DungeonSetup::roll(&mut |lo, hi| rng.range(lo, hi), 4200);
            assert!(
                (70..=92).contains(&s.steps),
                "the step count {} in [70, 92]",
                s.steps
            );
            assert!((25..30).contains(&s.entrance_strength_x));
            assert!((20..25).contains(&s.entrance_strength_y));
            assert!((35..50).contains(&s.entrance_strength_x2));
            assert!((10..15).contains(&s.entrance_strength_y2));
        }
    }

    /// `MakeDungeon`'s feature tail: the crawl leaves the rooms bare, then
    /// `DungeonGlobalSpikes` (`DungeonCrawler.cs:499`) fills the floors and
    /// ceilings with spike runs. A world wide enough for the `42 * maxTilesX /
    /// 4200` budget (`DungeonGlobalSpikes.cs:37`) has to end with spikes.
    #[test]
    fn test_dungeon_features_the_spikes_land_after_the_crawl() {
        let mut w = flat_world(4200, 600, 60);
        let mut rng = HallSeed::new(0x5EED);
        generate_with_setup(&mut w, 2100, 60, &mut rng);
        let mut spikes = 0usize;
        let mut on_dungeon_wall = 0usize;
        for y in 0..w.height {
            for x in 0..w.width {
                let t = w.tile(x, y).unwrap();
                if t.kind == super::super::dungeon_features::SPIKE && t.active() {
                    spikes += 1;
                    // `DungeonUtils.IsConsideredDungeonWall`: the base walls
                    // and the painted variants `DungeonGlobalWallVariants`
                    // repaints them with (`Main.wallDungeon`).
                    if super::super::dungeon_features::is_dungeon_wall(t.wall) {
                        on_dungeon_wall += 1;
                    }
                }
            }
        }
        assert!(spikes > 0, "the spike pass runs inside generate_dungeon");
        assert_eq!(
            spikes, on_dungeon_wall,
            "and every spike sits under a dungeon wall"
        );
    }

    #[test]
    fn test_dungeon_1_the_pass_carves_the_dungeon_grid() {
        // The crawler from the anchor: brick tiles, dungeon walls and
        // carved air all land inside the world bounds.
        let mut w = flat_world(600, 400, 60);
        let mut rng = HallSeed::new(0xD00D);
        generate_with_setup(&mut w, 300, 60, &mut rng);
        let mut brick_cells = 0usize;
        let mut wall_cells = 0usize;
        let mut carved = 0usize;
        for y in 0..w.height {
            for x in 0..w.width {
                let t = w.tile(x, y).unwrap();
                if t.kind == 41 || t.kind == 43 || t.kind == 44 {
                    brick_cells += 1;
                }
                if t.wall == 7 || t.wall == 8 || t.wall == 9 {
                    wall_cells += 1;
                }
                if y > 60 && !t.active() {
                    carved += 1;
                }
            }
        }
        assert!(brick_cells > 500, "the brick shell landed: {brick_cells}");
        assert!(wall_cells > 500, "the dungeon walls landed: {wall_cells}");
        assert!(carved > 200, "the interior carve landed: {carved}");
    }

    /// `WorldGen.cs:14839-14856` — the searched row is the mid-crust average
    /// plus `Next(-200,200)`, then the solid scan; `:14874-14877` replaces it
    /// with `(int)worldSurface + 70` on a drunk world (noSurface opts out).
    #[test]
    fn test_dungeon_1_the_drunk_start_row_pins_the_surface_plus_70() {
        // An all-air world makes the `!flag` descent run to `mid + 200`.
        let mut classic = flat_world(600, 1200, 1200);
        classic.world_surface = 60.0;
        classic.rock_layer = 100.0;
        let mut rc = HallSeed::new(0xD00D);
        assert_eq!(
            dungeon_start_row(&classic, 300, &mut rc),
            280,
            "the solid search stops at mid-crust + 200"
        );

        let mut drunk = flat_world(600, 1200, 1200);
        drunk.world_surface = 60.0;
        drunk.rock_layer = 100.0;
        drunk.seeds |= crate::seeds::SeedFlags::DRUNK;
        let mut rd = HallSeed::new(0xD00D);
        assert_eq!(dungeon_start_row(&drunk, 300, &mut rd), 130);

        let mut drunk_no_surface = flat_world(600, 1200, 1200);
        drunk_no_surface.world_surface = 60.0;
        drunk_no_surface.rock_layer = 100.0;
        drunk_no_surface.seeds |= crate::seeds::SeedFlags::DRUNK;
        drunk_no_surface
            .micro_seeds
            .insert(crate::seeds::MicroSeedFlags::NO_SURFACE);
        let mut rn = HallSeed::new(0xD00D);
        assert_eq!(
            dungeon_start_row(&drunk_no_surface, 300, &mut rn),
            280,
            "noSurface keeps the searched row"
        );
    }

    /// D-5: `WorldGen.cs:14839` draws exactly one `Next(-200,200)`; the solid
    /// search consumes nothing.
    #[test]
    fn test_dungeon_d5_the_start_row_draws_one_next_200() {
        let mut w = flat_world(600, 1200, 60);
        w.world_surface = 200.0;
        w.rock_layer = 400.0;
        let mut r = HallSeed::new(0xA11);
        let mut oracle = HallSeed::new(0xA11);
        let j = dungeon_start_row(&w, 300, &mut r);
        let base = ((w.world_surface + w.rock_layer) / 2.0) as i32 + oracle.range_i(-200, 200);
        assert!(j >= base, "the scan only moves the row downward");
        assert_eq!(r.next_i32(), oracle.next_i32(), "one Next(-200,200)");
    }

    #[test]
    fn test_dungeon_1_the_classic_world_is_untouched_by_the_drunk_arm() {
        // `DungeonCrawler.cs:431-434` (`if (WorldGen.drunkWorldGen ||
        // SecretSeed.noSurface.Enabled) createdDungeonEntranceOnSurface =
        // true;`) and `WorldGen.cs:14874-14877` (the drunk
        // `j = worldSurface + 70` pin) are the classic-vs-drunk gates: a
        // classic run must reproduce itself cell-for-cell, and the drunk twin
        // (same seed) must take the pinned start row and a different grid.
        let mut a = flat_world(600, 400, 60);
        let mut c = flat_world(600, 400, 60);
        a.world_surface = 60.0;
        c.world_surface = 60.0;
        let mut r1 = HallSeed::new(0xD00D);
        let mut r2 = HallSeed::new(0xD00D);
        generate_with_setup(&mut a, 300, 92, &mut r1);
        generate_with_setup(&mut c, 300, 92, &mut r2);
        for i in 0..a.tiles.len() {
            assert_eq!(a.tiles[i].kind, c.tiles[i].kind, "cell {i} kind");
            assert_eq!(a.tiles[i].wall, c.tiles[i].wall, "cell {i} wall");
            assert_eq!(a.tiles[i].flags, c.tiles[i].flags, "cell {i} flags");
        }
        let mut b = flat_world(600, 400, 60);
        b.world_surface = 60.0;
        b.seeds |= crate::seeds::SeedFlags::DRUNK;
        let mut r3 = HallSeed::new(0xD00D);
        generate_with_setup(&mut b, 300, 92, &mut r3);
        assert!(
            (0..a.tiles.len()).any(|i| a.tiles[i].kind != b.tiles[i].kind
                || a.tiles[i].wall != b.tiles[i].wall),
            "the drunk gate changes the grid (the flag does not leak into the classic run)"
        );
    }

    /// W4-f24 R3b: the drunk wall re-roll (`DungeonCrawler.cs:94-108`)
    /// consumes exactly ONE extra Next(3) after the colour roll, and the
    /// drunk grid replays itself. Written NOT run (code-only).
    ///
    /// dungeon_2413: the setup prefix now rides `DungeonGenVarSetup::roll`
    /// (the Dunes pass stream), so the witness pins that roll's exact
    /// consumption — colour Next(3) + two entrance Next(3) + pregen Next() =
    /// 4 draws classic, 5 when drunk.
    #[test]
    fn w4_f24_r3b_the_drunk_wall_reroll_burns_one_draw() {
        let mut classic = PassRng::from_seed(0xD00D);
        let mut classic_oracle = PassRng::from_seed(0xD00D);
        DungeonGenVarSetup::roll(
            &mut classic,
            crate::seeds::SeedFlags::default(),
            false,
            false,
        );
        classic_oracle.next_max(3); // colour
        classic_oracle.next_max(3); // entrance: Dome
        classic_oracle.next_max(3); // entrance: Tower
        classic_oracle.next(); // pregen RandomSeed
        for _ in 0..5 {
            assert_eq!(
                classic.next_max(1_000_000),
                classic_oracle.next_max(1_000_000),
                "the classic setup prefix is 4 draws"
            );
        }
        let mut drunk = PassRng::from_seed(0xD00D);
        let mut drunk_oracle = PassRng::from_seed(0xD00D);
        DungeonGenVarSetup::roll(
            &mut drunk,
            crate::seeds::SeedFlags::none() | crate::seeds::SeedFlags::DRUNK,
            false,
            false,
        );
        drunk_oracle.next_max(3); // colour
        drunk_oracle.next_max(3); // re-roll (the wall override, :96)
        drunk_oracle.next_max(3); // entrance: Dome
        drunk_oracle.next_max(3); // entrance: Tower
        drunk_oracle.next(); // pregen RandomSeed
        for _ in 0..5 {
            assert_eq!(
                drunk.next_max(1_000_000),
                drunk_oracle.next_max(1_000_000),
                "the drunk setup prefix is 5 draws"
            );
        }
        // And the full drunk pass is deterministic (a == b).
        let mut a = flat_world(600, 400, 60);
        let mut b = flat_world(600, 400, 60);
        a.seeds |= crate::seeds::SeedFlags::DRUNK;
        b.seeds |= crate::seeds::SeedFlags::DRUNK;
        a.world_surface = 60.0;
        b.world_surface = 60.0;
        let mut ra = HallSeed::new(0xD00D);
        let mut rb = HallSeed::new(0xD00D);
        generate_with_setup(&mut a, 300, 92, &mut ra);
        generate_with_setup(&mut b, 300, 92, &mut rb);
        for i in 0..a.tiles.len() {
            assert_eq!(a.tiles[i].kind, b.tiles[i].kind, "cell {i} kind");
            assert_eq!(a.tiles[i].wall, b.tiles[i].wall, "cell {i} wall");
        }
    }

    #[test]
    fn test_dungeon_1_the_determinism_holds() {
        // Two runs on the same seed agree cell-for-cell.
        let mut a = flat_world(600, 400, 60);
        let mut b = flat_world(600, 400, 60);
        let mut r1 = HallSeed::new(0xD00D);
        let mut r2 = HallSeed::new(0xD00D);
        generate_with_setup(&mut a, 300, 60, &mut r1);
        generate_with_setup(&mut b, 300, 60, &mut r2);
        for i in 0..a.tiles.len() {
            assert_eq!(a.tiles[i].kind, b.tiles[i].kind, "cell {i} kind");
            assert_eq!(a.tiles[i].wall, b.tiles[i].wall, "cell {i} wall");
            assert_eq!(a.tiles[i].flags, b.tiles[i].flags, "cell {i} flags");
        }
    }








    /// DW-2.7: the precalculated entrance hall — the walker writes the brick
    /// shell and the interior wall along the path, and the wrapper's budget
    /// clamps (`Math.Max(1, dist - amountPassed)`) and surface flag ride the
    /// C#'s `MakeDungeon_GenerateNextEntranceHall_Precalculated`.
    #[test]
    fn test_dungeon_2_the_precalculated_entrance_hall_walks_and_clamps() {
        let mut w = flat_world(200, 400, 100);
        w.world_surface = 100.0;
        let h = w.height;
        let mut r = HallSeed::new(0xE171);
        let mut amount = 40;
        let ctx = DungeonPlaceCtx::build(&w, 41, 481, 7, 0);
        let (_, _, surface) = walk_entrance_hall(
            &mut w,
            &ctx,
            (100.0, 300.0),
            (100.0, 100.0),
            40.0,
            &mut amount,
            25,
            41,
            481,
            7,
            h,
            &mut None,
            &mut Vec::new(),
            &mut r,
        );
        // The budget spent exactly the walk's distance: the first hall's
        // clamped `num = max(1, (int)dist - amountPassed) = 1` leaves 39 and
        // the surface flag stays down; the hall itself walks the C#
        // `ceil(|Lerp end - currentPos|)` = ceil(200) = 200 steps.
        assert_eq!(amount, 39, "one clamped budget step of the 40-row walk");
        assert!(!surface, "the walk continues while budget remains");
        // The shell rode the path: brick along the column around the start,
        // walls inside it, and the carved interior.
        let brick_or_wall = |x: i32, y: i32| {
            let t = w.tile(x, y).unwrap();
            t.active() && matches!(t.kind, 41 | 43 | 44) || t.wall == 7
        };
        assert!(brick_or_wall(100, 296), "the shell under the start row");
        assert!(brick_or_wall(90, 296) || brick_or_wall(110, 296), "the shell's side");
        // 200 steps, not one: the shell must reach the Lerp end near y=100.
        assert!(
            brick_or_wall(100, 110),
            "the hall walks the full ceil(200) = 200 steps to the far end"
        );
    }

    /// DW-2.7 / c30334-c30339: a zero-length precalculated segment has
    /// `v = OverrideEnd - OverrideStart = 0` and `val3 = SafeNormalize(UnitX)`
    /// (length 1), so `LegacyEntranceDungeonHall.cs:217` gives
    /// `Ceiling(0 / 1) = 0` steps: `while (num4 > 0)` never runs and nothing
    /// is painted, while the budget 1 still exhausts and raises the surface
    /// flag.
    #[test]
    fn test_dungeon_2_the_entrance_hall_falls_back_and_flags_the_surface() {
        let mut w = flat_world(200, 400, 100);
        let h = w.height;
        let mut r = HallSeed::new(0xBEEF);
        // A degenerate entrance (the same point): 0 walked steps; the budget
        // 1 exhausts in one call.
        let mut amount = 1;
        let ctx = DungeonPlaceCtx::build(&w, 41, 481, 7, 0);
        let (_, walked, surface) = walk_entrance_hall(
            &mut w,
            &ctx,
            (100.0, 200.0),
            (100.0, 200.0),
            1.0,
            &mut amount,
            10,
            41,
            481,
            7,
            h,
            &mut None,
            &mut Vec::new(),
            &mut r,
        );
        assert_eq!(amount, 0);
        assert!(surface, "the spent budget creates the entrance on the surface");
        assert_eq!(walked, (100, 200), "a zero-length segment walks 0 steps");
        let saw_brick = (90..110).any(|x| {
            let t = w.tile(x, 200).unwrap();
            t.active() && matches!(t.kind, 41 | 43 | 44)
        });
        assert!(
            !saw_brick,
            "ceil(0 / 1) = 0 steps: the degenerate segment paints nothing"
        );
    }

    /// A2-17/A2-19: the generated dungeon is not empty — the room-edge scan
    /// plus the Doors/Platforms/BasicChests passes leave door (10), platform
    /// (19) and chest (21) cells behind.
    #[test]
    fn test_dungeon_3_the_rooms_carry_doors_platforms_and_chests() {
        let mut w = flat_world(4200, 1200, 60);
        w.world_surface = 60.0;
        w.rock_layer = 300.0;
        let mut rng = HallSeed::new(0x5EED);
        generate_with_setup(&mut w, 2100, 60, &mut rng);
        let count = |kind: u16| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind)
                .count()
        };
        let doors = count(10);
        let platforms = count(19);
        let chests = count(21);
        assert!(doors > 0, "a dungeon room carries a door ({doors})");
        assert!(platforms > 0, "a dungeon room carries a platform ({platforms})");
        assert!(chests > 0, "a dungeon room carries a chest ({chests})");
    }

    /// P1 witness: the C# reversal guard compares the unslanted axis candidate
    /// `zero` with `zero2 = -zero` (`LegacyDungeonHall.cs:504`, with `zero`/
    /// `zero2` built from the integer axis `num2` at `:449-452`/`:472-475`;
    /// the slant lives only in `val2`, and `lastDungeonHall` is stored from
    /// `zero` at `:680`).
    /// Straight continuation must be accepted; only the exact opposite is
    /// rejected. The pre-review `candidate != last_hall` guard fails this.
    #[test]
    fn test_dungeon_a2_the_reversal_guard_rejects_only_opposites() {
        let last = (1.0, 0.0);
        assert!(
            reversal_guard_accepts((1.0, 0.0), last),
            "continuing straight is allowed"
        );
        assert!(
            !reversal_guard_accepts((-1.0, 0.0), last),
            "the exact reversal is rejected"
        );
        // The C# compares only the unslanted axis `zero` against `zero2`, so
        // the vertical axis follows the same rule (the slanted candidate is
        // never part of the comparison).
        assert!(!reversal_guard_accepts((0.0, 1.0), (0.0, -1.0)));
        assert!(reversal_guard_accepts((0.0, 1.0), (0.0, 1.0)));
        assert!(!reversal_guard_accepts((0.0, -1.0), (0.0, 1.0)));
    }

    /// D-6: the classic dungeon-column draw formula, ported unwired
    /// (`WorldGen.cs:11475/:11479`; `dungeonBeachPadding = 50`,
    /// `GenVars.cs:208`). The port still pins the rightmost column in the
    /// spans step, so this only pins the formula.
    #[test]
    fn test_dungeon_a2_d6_location_draw_bands() {
        let mut right_calls = Vec::new();
        let right = dungeon_location_draw(false, 8400, 800, 7600, &mut |lo, hi| {
            right_calls.push((lo, hi));
            lo
        });
        assert_eq!(right_calls, vec![(6720, 7550)]);
        assert_eq!(right, 6720);
        let mut left_calls = Vec::new();
        let left = dungeon_location_draw(true, 8400, 800, 7600, &mut |lo, hi| {
            left_calls.push((lo, hi));
            lo
        });
        assert_eq!(left_calls, vec![(850, 1680)]);
        assert_eq!(left, 850);
    }

    /// D-3 witness: the LateDual style-0 arm removes a door bottom row on a
    /// 94..=105 repainted wall, leaves other walls / non-bottom rows / other
    /// tiles alone, spends no RNG when the dungeon floor blocks the
    /// `PlaceTile(10)`, and spends exactly the three `Next(3)` frame picks when
    /// the re-place goes through. (`DungeonGlobalLateDualDungeonFeatures
    /// .cs:49-69`, `WorldGen.cs:60466-60470`, `:32096-32104`.)
    #[test]
    fn test_dungeon_a2_late_dual_style0_repair() {
        let mut w = flat_world(200, 200, 100);
        let set = |w: &mut World, x: i32, y: i32, kind: u16, wall: u16| {
            if let Some(t) = w.tile_mut(x, y) {
                t.kind = kind;
                t.wall = wall;
                t.flags |= FLAG_ACTIVE;
                t.frame_x = 0;
                t.frame_y = 0;
            }
        };
        // Wall-94 door bottom; wall-93 control; a mid-door cell (door below);
        // a non-door tile on a 94 wall; and a door bottom whose below cell is
        // air, so the re-place reaches `PlaceDoor` and spends its draws.
        set(&mut w, 50, 120, 10, 94);
        set(&mut w, 60, 120, 10, 93);
        set(&mut w, 70, 120, 10, 94);
        set(&mut w, 70, 121, 10, 94);
        set(&mut w, 80, 120, 5, 94);
        set(&mut w, 90, 120, 10, 94);
        // `:59-60` — `!active(i, j+1) && !active(i, j+2) && active(i, j+3) &&
        // solid(i, j+3)`: an air pairing under the door lets `place_door_at`
        // run, and its three `Next(3)` frame picks (`WorldGen.cs:32096/32100/
        // 32104`) advance the stream.
        let i = w.index(90, 121);
        w.tiles[i] = Tile::default();
        let i = w.index(90, 122);
        w.tiles[i] = Tile::default();
        let fp = crate::worldgen::dungeon_features::DungeonFootprint {
            left: 0,
            right: 199,
            top: 0,
            bottom: 199,
            wall: 7,
            cracked: 481,
        };
        let mut a = HallSeed::new(7);
        let mut b = HallSeed::new(7);
        // The pass mutates the grid it scans, so the determinism witness has
        // to hand the second seed an identical grid: the C# reads `Main.tile`
        // and draws only through `WorldGen.genRand`
        // (`DungeonGlobalLateDualDungeonFeatures.cs:49-69`; the `PlaceDoor`
        // frame draws are `WorldGen.cs:32096/32100/32104`). Before this the
        // body created `b` and asserted it matched `a` without ever running
        // the pass on `b`.
        let mut w_second = w.clone();
        late_dual_style0_repair(&mut w, &fp, &mut a);
        late_dual_style0_repair(&mut w_second, &fp, &mut b);
        assert!(
            !w.tile(50, 120).unwrap().active(),
            "the wall-94 door bottom is killed"
        );
        assert!(
            w.tile(60, 120).unwrap().active(),
            "the wall-93 door is untouched"
        );
        assert!(
            w.tile(70, 120).unwrap().active(),
            "a door with a door below is untouched"
        );
        assert!(
            w.tile(80, 120).unwrap().active(),
            "a non-door tile is untouched"
        );
        // The air-below door runs `PlaceDoor`: the stream spends exactly the
        // three `Next(3)` frame picks, so both seeds stay in lockstep and the
        // ledger is pinned (the old fixture's solid floor proved nothing).
        let a_next = a.next(1_000_000);
        let b_next = b.next(1_000_000);
        assert_eq!(a_next, b_next, "the repair is deterministic");
        let mut oracle = HallSeed::new(7);
        for _ in 0..3 {
            let _ = oracle.next(3);
        }
        assert_eq!(
            a_next,
            oracle.next(1_000_000),
            "the re-place spends exactly three Next(3)"
        );
    }

    /// D-4b: `DungeonCrawler.cs:56-60` — the `Next(3)` always happens, then a
    /// remix world pins `crimson ? 2 : 0` over it. The LIVE path is
    /// `DungeonGenVarSetup::roll` → `dungeon_genvars::roll_dungeon_color`, so
    /// the witness drives that (the unwired `DungeonColor::roll` keeps its own
    /// check below).
    #[test]
    fn test_dungeon_d4b_the_remix_pin_overrides_the_colour_roll() {
        use super::super::dungeon_genvars::roll_dungeon_color;
        // Corruption remix → Blue (0) regardless of the roll.
        let mut r = PassRng::from_seed(0x42);
        let mut oracle = PassRng::from_seed(0x42);
        let (color, wall) = roll_dungeon_color(
            &mut r,
            crate::seeds::SeedFlags::none() | crate::seeds::SeedFlags::REMIX,
            false,
        );
        assert_eq!(color, DungeonColor::Blue);
        assert_eq!(wall, 7, "the remix arm leaves the colour wall");
        let _ = oracle.range(0, 3);
        assert_eq!(r.next(), oracle.next(), "the draw is still consumed");

        // Crimson remix → Pink (2).
        let mut r = PassRng::from_seed(0x42);
        let (color, wall) = roll_dungeon_color(
            &mut r,
            crate::seeds::SeedFlags::none() | crate::seeds::SeedFlags::REMIX,
            true,
        );
        assert_eq!(color, DungeonColor::Pink);
        assert_eq!(wall, 9);

        // Classic keeps the roll.
        let mut r = PassRng::from_seed(0x42);
        let mut oracle = PassRng::from_seed(0x42);
        let expected = match oracle.range(0, 3) {
            1 => DungeonColor::Green,
            2 => DungeonColor::Pink,
            _ => DungeonColor::Blue,
        };
        let (color, _) = roll_dungeon_color(&mut r, crate::seeds::SeedFlags::default(), false);
        assert_eq!(color, expected);

        // The pure helper keeps the same remix pin on its own stream.
        let mut r = HallSeed::new(0x42);
        assert_eq!(
            DungeonColor::roll(&mut |n| r.next(n), true, false),
            DungeonColor::Blue
        );
    }

    /// D-4: `DungeonCrawler.cs:184-210` тАФ every entrance-type iteration draws
    /// exactly two `Next(3)` (Dome on the first `== 0`, Tower on the second
    /// `== 0`, Tower wins when both), then `:863` draws the pregen seed.
    #[test]
    fn test_dungeon_d4_the_entrance_type_roll_draws_two_threes() {
        let mut r = HallSeed::new(0x1234);
        let mut oracle = HallSeed::new(0x1234);
        let (ty, seed) = roll_entrance_type(&mut r, false);
        let first = oracle.next(3);
        let second = oracle.next(3);
        let expected = if second == 0 {
            DungeonEntranceType::Tower
        } else if first == 0 {
            DungeonEntranceType::Dome
        } else {
            DungeonEntranceType::Legacy
        };
        assert_eq!(ty, expected);
        assert_eq!(seed, oracle.next_i32(), "the pregen RandomSeed is draw 3");
        assert_eq!(r.next_i32(), oracle.next_i32());
    }

    /// D-4: `:205-208` тАФ a surface-in-space world retries a Tower roll; the
    /// loop caps at 49 retries (`num3` 50 тЖТ the pre-decrement guard).
    #[test]
    fn test_dungeon_d4_a_space_world_never_rolls_a_tower() {
        let mut r = HallSeed::new(0x77);
        let mut oracle = HallSeed::new(0x77);
        let (ty, seed) = roll_entrance_type(&mut r, true);
        let mut expected = DungeonEntranceType::Legacy;
        for _ in 0..49 {
            let a = oracle.next(3);
            let b = oracle.next(3);
            let mut t = DungeonEntranceType::Legacy;
            if a == 0 {
                t = DungeonEntranceType::Dome;
            }
            if b == 0 {
                t = DungeonEntranceType::Tower;
            }
            if t != DungeonEntranceType::Tower {
                expected = t;
                break;
            }
        }
        assert_eq!(ty, expected);
        assert_eq!(seed, oracle.next_i32());
        assert_eq!(r.next_i32(), oracle.next_i32());
    }

    /// D-4: `MakeDungeon_GetEntranceSettings(type, style, null)` `:827-864` тАФ
    /// the type-dependent precalc flag and offsets.
    #[test]
    fn test_dungeon_d4_the_pregen_settings_follow_the_type() {
        let legacy = pregen_entrance_settings(DungeonEntranceType::Legacy, false, 7);
        assert!(!legacy.precalculate_position);
        assert_eq!((legacy.buried_entrance_y_offset, legacy.rough_height), (0, 40));

        let tower = pregen_entrance_settings(DungeonEntranceType::Tower, false, 7);
        assert!(tower.precalculate_position);
        assert_eq!(tower.buried_entrance_y_offset, 20);
        assert_eq!(tower.rough_height, 120);

        let dome = pregen_entrance_settings(DungeonEntranceType::Dome, true, 7);
        assert!(dome.precalculate_position);
        assert_eq!(dome.buried_entrance_y_offset, 50, "the dual +30 arm");
        assert_eq!(dome.rough_height, 55);
    }

    /// D-4: `SetupDungeonDataVariables` (`DungeonCrawler.cs:213-349`, search `:296-348`) — a valid first candidate
    /// draws `Next(200)` once and the success `Next(50)`; the returned pair is
    /// the surface entrance and the relocated location.
    #[test]
    fn test_dungeon_d4_the_precalc_search_finds_the_first_spot() {
        let mut w = flat_world(2000, 600, 300);
        w.world_surface = 300.0;
        w.rock_layer = 450.0;
        let mut r = HallSeed::new(0xC0FFEE);
        let mut oracle = HallSeed::new(0xC0FFEE);
        let found = search_entrance_position(&w, 1000, 40, 0, false, &mut r).expect("a valid spot");
        let num = 1000 - 100 + oracle.range_i(0, 200);
        let location = num + 25 - oracle.range_i(0, 50);
        assert_eq!(found, ((num, 300), location));
        assert_eq!(r.next_i32(), oracle.next_i32());
    }

    /// D-4: the buried (`surfaceIsDesert`) and underground (`drunk`) start
    /// rows of `SetupDungeonDataVariables` (`DungeonCrawler.cs:311-326`): the
    /// buried arm is `worldSurface - 10 + BuriedEntranceYOffset`, the
    /// underground arm `((int)rockLayer - 20)` on a classic world
    /// (`SpecialSeedFeatures.cs:53-75`).
    #[test]
    fn test_dungeon_d4_the_precalc_search_start_rows() {
        // Buried: the descent stops on the walled band at 290 (a classic run
        // would stop on the same band at 250).
        let mut w = flat_world(2000, 600, 300);
        w.world_surface = 300.0;
        w.rock_layer = 450.0;
        for x in 0..2000 {
            for y in 250..300 {
                let i = w.index(x, y);
                w.tiles[i].wall = 1;
            }
        }
        w.micro_seeds
            .insert(crate::seeds::MicroSeedFlags::SURFACE_IS_DESERT);
        let mut r = HallSeed::new(0xC0FFEE);
        let mut oracle = HallSeed::new(0xC0FFEE);
        let found = search_entrance_position(&w, 1000, 40, 0, false, &mut r).expect("a valid spot");
        let num = 1000 - 100 + oracle.range_i(0, 200);
        assert_eq!(
            found.0,
            (num, 290),
            "buried: worldSurface - 10 + BuriedEntranceYOffset"
        );

        // Underground (drunk): `(int)GenVars.rockLayer - 20` = the RAW
        // `rock_raw`, not the `/6`-snapped `Main.rockLayer` (`rock_layer`).
        let mut w = flat_world(2000, 600, 300);
        w.world_surface = 300.0;
        w.rock_raw = 450.0;
        w.seeds |= crate::seeds::SeedFlags::DRUNK;
        let mut r = HallSeed::new(0xC0FFEE);
        let found = search_entrance_position(&w, 1000, 40, 0, false, &mut r).expect("a valid spot");
        assert_eq!(found.0.0, num);
        assert_eq!(found.0.1, 430, "underground: (int)GenVars.rockLayer - 20");

        // Drunk + anniversary + dual (`Main.onlyShimmerOceanWorlds`):
        // `DungeonEntranceHasATree` is false, so the dual arm picks
        // `(int)GenVars.worldSurfaceHigh - 20`.
        let mut w = flat_world(2000, 600, 300);
        w.world_surface = 300.0;
        w.surface_high = 500.0;
        w.rock_raw = 450.0;
        w.seeds |= crate::seeds::SeedFlags::DRUNK;
        w.seeds |= crate::seeds::SeedFlags::TENTH_ANNIVERSARY;
        let mut r = HallSeed::new(0xC0FFEE);
        let found = search_entrance_position(&w, 1000, 40, 0, true, &mut r).expect("a valid spot");
        assert_eq!(found.0.0, num);
        assert_eq!(
            found.0.1, 480,
            "dual + onlyShimmerOceanWorlds: worldSurfaceHigh - 20"
        );
    }

    /// D-4: an exhausted 3000-iteration budget draws `Next(200)` 2999 times
    /// (the pre-decrement guard) and no success draw.
    #[test]
    fn test_dungeon_d4_the_precalc_search_exhausts_on_a_narrow_world() {
        let mut w = flat_world(600, 600, 300);
        w.world_surface = 300.0;
        let mut r = HallSeed::new(0xDEAD);
        let mut oracle = HallSeed::new(0xDEAD);
        assert!(search_entrance_position(&w, 300, 40, 0, false, &mut r).is_none());
        for _ in 0..2999 {
            let _ = oracle.range_i(0, 200);
        }
        assert_eq!(r.next_i32(), oracle.next_i32());
    }

    /// D-5: `DungeonCrawler.cs:551/:561` — the segment length and the fresh
    /// hall seed are the only PASS-STREAM draws of one precalculated segment;
    /// the geometry runs on `UnifiedRandom(RandomSeed)` and never advances the
    /// pass stream. The entrance-walk LOOP adds the `:446-464` roomDelay draws
    /// (one `Next(5)` on every iteration whose delay just reached 0, then one
    /// `Next()` per injected hall and one per injected room); they live inline
    /// in [`generate_dungeon_with_setup`] and this segment-level witness does
    /// not reach them.
    #[test]
    fn test_dungeon_d5_the_entrance_hall_segment_draws_two_pass_values() {
        let mut w = flat_world(400, 500, 100);
        let mut pass = HallSeed::new(0x5151);
        let mut oracle = HallSeed::new(0x5151);
        let mut amount = 1;
        let ctx = DungeonPlaceCtx::build(&w, 41, 481, 7, 0);
        let (_, _, surface) = walk_entrance_hall(
            &mut w,
            &ctx,
            (200.0, 300.0),
            (200.0, 100.0),
            1.0,
            &mut amount,
            25,
            41,
            481,
            7,
            500,
            &mut None,
            &mut Vec::new(),
            &mut pass,
        );
        assert_eq!(amount, 0);
        assert!(surface);
        // `:551` (`:552-555` clamp) the segment length + `:561` the hall seed.
        let _length = oracle.range(10, 30);
        let _seed = oracle.next_i32();
        assert_eq!(
            pass.next_i32(),
            oracle.next_i32(),
            "the geometry must not consume the pass stream"
        );
    }

    /// D7: `ChangeTileType` (`DungeonUtils.cs:1613-1626`) is
    /// `Clear(TileDataType.Slope)` — `slope(0)` **and** `halfBrick(false)`
    /// (`Tile.cs:130-134`). A `reset = false` overwrite of a half-brick must
    /// drop the flag, or the brick keeps the stale solidity/framing.
    #[test]
    fn test_dungeon_d7_change_tile_type_clears_half_brick() {
        let mut t = Tile::default();
        t.flags |= FLAG_ACTIVE | FLAG_HALF_BRICK;
        t.set_slope(3);
        change_tile_type(&mut t, 41, false);
        assert_eq!(t.kind, 41);
        assert!(t.active());
        assert_eq!(t.slope(), 0, "ClearSlope zeroes the slope");
        assert!(
            !t.half_brick(),
            "ClearSlope clears halfBrick (Tile.cs:130-134)"
        );
        // The reset arm rebuilds the tile, so it was already clean.
        let mut fresh = Tile::default();
        change_tile_type(&mut fresh, 43, true);
        assert!(!fresh.half_brick());
        assert_eq!(fresh.slope(), 0);
    }

    /// D1: `from_pass` wraps the pass's own stream — `DungeonCrawler.cs:361`
    /// `genRand = WorldGen.genRand` — instead of bootstrapping a new PRNG from
    /// one `next_u32()`. The `HallSeed` sequence must equal the pass stream's
    /// from its first draw (no burned word).
    #[test]
    fn test_dungeon_d1_from_pass_continues_the_pass_stream() {
        use crate::worldgen::noise::PassRng;
        let mut pass = PassRng::from_seed(0x0D0D);
        let expected: Vec<u32> = (0..8).map(|_| pass.next_max(1000) as u32).collect();
        let mut again = PassRng::from_seed(0x0D0D);
        let mut cont = HallSeed::from_pass(again.clone());
        let got: Vec<u32> = (0..8).map(|_| cont.next(1000)).collect();
        assert_eq!(got, expected, "from_pass starts at the pass stream's first draw");
        // And the wrapped stream keeps advancing identically afterwards:
        // `pass` is eight draws ahead (the `expected` ledger), `again` is
        // still at its start, so the next draw is the ninth of each stream.
        assert_eq!(cont.next_i32(), pass.next());
    }

    /// D3: `dungeonBounds` is the union of the room `OuterBounds` and hall
    /// `Bounds` (`LegacyDungeonHall.cs:737-738`,
    /// `LegacyDungeonRoom.cs:243-249`), not a scan of the painted wall cells:
    /// the union is built from the stored hitboxes, never from a tile scan.
    /// The outer union must still be recovered.
    #[test]
    fn test_dungeon_d3_accumulated_bounds_are_the_outer_union() {
        let w = flat_world(200, 300, 50);
        let rooms = [DungeonRoomRecord {
            start: (0, 0),
            end: (0, 0),
            strength: 10,
            inner: (20, 30, 40, 50),
            outer: (10, 20, 90, 80),
            style: 0,
        }];
        let halls = [DungeonHallRecord {
            start: (0.0, 0.0),
            end: (0.0, 0.0),
            start_dir: (0.0, 0.0),
            end_dir: (0.0, 0.0),
            strength: 5,
            steps: 10,
            bounds: (50, 60, 150, 120),
            style: 0,
        }];
        let fp = accumulated_dungeon_bounds(&rooms, &halls, 7, 481, &w)
            .expect("the union is never empty with a room + hall");
        assert_eq!((fp.left, fp.top, fp.right, fp.bottom), (10, 20, 150, 120));
        assert_eq!((fp.wall, fp.cracked), (7, 481));
        // An empty walk still yields None (no records to union).
        assert!(accumulated_dungeon_bounds(&[], &[], 7, 481, &w).is_none());
    }

    /// 19/a19-032: `DungeonCrawler.cs:455-461` calls
    /// `MakeDungeon_GetHall_Legacy(...).GenerateHall(...)` and
    /// `MakeDungeon_GetRoom(...).GenerateRoom(...)` with the default
    /// `addToData = true` (`MakeDungeon_GetRoom` `:937-940`,
    /// `MakeDungeon_GetHall` `:960-963`), so the injected hall and room join
    /// `dungeonHalls`/`dungeonRooms` and their bounds feed `dungeonBounds`
    /// (`LegacyDungeonRoom.cs:243`, `LegacyDungeonHall.cs:737-738`); `:462-463`
    /// restores `generatingDungeonPositionX/Y` afterwards.
    #[test]
    fn test_dungeon_a19_injected_hall_and_room_are_registered() {
        let mut w = flat_world(600, 400, 60);
        w.world_surface = 60.0;
        let mut current = (300.0, 220.0);
        let mut last_hall = (0.0, 0.0);
        let mut r = HallSeed::new(0x1A2B);
        let mut oracle = HallSeed::new(0x1A2B);
        let mut rooms: Vec<DungeonRoomRecord> = Vec::new();
        let mut halls: Vec<DungeonHallRecord> = Vec::new();
        let ctx = DungeonPlaceCtx::build(&w, 41, 481, 7, 0);
        inject_entrance_hall_and_room(
            &mut w,
            &ctx,
            &mut current,
            41,
            481,
            7,
            &mut last_hall,
            &mut r,
            &mut rooms,
            &mut halls,
        );
        assert_eq!(halls.len(), 1, "the injected hall joins dungeonHalls");
        assert_eq!(rooms.len(), 1, "the injected room joins dungeonRooms");
        assert_eq!(
            current,
            (300.0, 220.0),
            "generatingDungeonPosition is restored after the injection"
        );
        // `:455` + `:459` — the two `genRand.Next()` seeds, hall then room.
        let _ = oracle.next_i32();
        let _ = oracle.next_i32();
        assert_eq!(r.next_i32(), oracle.next_i32(), "two Next() seed draws");
        let hb = halls[0].bounds;
        assert!(hb.0 <= hb.2 && hb.1 <= hb.3, "hall bounds are a valid rect");
        let ro = rooms[0].outer;
        assert!(ro.0 <= ro.2 && ro.1 <= ro.3, "room outer bounds are a valid rect");
    }

    /// 19/a19-034: `LegacyEntranceDungeonHall.cs:367-368` ends every legacy
    /// entrance hall with
    /// `generatingDungeonPositionX = (int)val.X; generatingDungeonPositionY =
    /// (int)val.Y;`, so the next segment and the `roomDelay` row test read the
    /// truncated ints, never the fractional walk position.
    #[test]
    fn test_dungeon_a19_the_legacy_entrance_hall_truncates_its_end_position() {
        let mut w = flat_world(600, 500, 60);
        w.world_surface = 60.0;
        let mut saw_fractional_end = false;
        for seed in 0..32u64 {
            // Replicate the hall's velocity preamble and the end position to
            // prove the walk moved on a fractional `vx` (otherwise the
            // truncation check is vacuous). `dir` is -1 here: `300 > 600 - 400`.
            let mut probe = HallSeed::new(seed ^ 0x51ED_270Bu64);
            let _ = probe.range(5, 9);
            let steps = probe.range(10, 30) as i32;
            let mut vx = -1.0f64;
            if probe.next(3) != 0 {
                vx *= (1.0f32 + probe.range(0, 200) as f32 * 0.01f32) as f64;
            } else if probe.next(3) == 0 {
                vx *= (probe.range(50, 76) as f32 * 0.01f32) as f64;
            } else {
                let _ = probe.next(6);
            }
            let mut raw_x = 300.0f64;
            for _ in 0..steps {
                raw_x += vx;
            }
            if raw_x.fract() != 0.0 {
                saw_fractional_end = true;
            }
            let mut bounds = None;
            let mut hall = HallSeed::new(seed ^ 0x51ED_270Bu64);
            let mut pass = HallSeed::new(0xA11CE);
            let ctx = DungeonPlaceCtx::build(&w, 41, 481, 7, 0);
            let ((end_x, end_y), _created) = legacy_entrance_hall(
                &mut w,
                &ctx,
                (300.0, 320.0),
                300,
                27,
                42,
                12,
                false,
                false,
                false,
                41,
                481,
                7,
                &mut bounds,
                &mut hall,
                &mut pass,
            );
            assert_eq!(
                end_x,
                (end_x as i32) as f64,
                "end X truncates to int, seed {seed}"
            );
            assert_eq!(
                end_y,
                (end_y as i32) as f64,
                "end Y truncates to int, seed {seed}"
            );
            assert!(bounds.is_some(), "the hall carved its shell rect");
        }
        assert!(
            saw_fractional_end,
            "at least one walk ends on a fractional x, so the truncation is witnessed"
        );
    }

    /// 19/a19-037 + 19/a19-038: the EarlyDual pit-trap tail is
    /// `DungeonType.Default` only (`DungeonGlobalEarlyDualDungeonFeatures.cs:618-621`)
    /// and lifts `dungeonBounds.Top` to `Main.dungeonY + 25`, not a constant 25
    /// (`:627-631`). There are no dungeon walls, so `DungeonPitTrap` fails
    /// without drawing and the exact `genRand` stream pins both changes.
    #[test]
    fn test_dungeon_a19_early_dual_pit_tail_is_default_only_and_uses_dungeon_y() {
        let fp = crate::worldgen::dungeon_features::DungeonFootprint {
            left: 10,
            right: 90,
            top: 5,
            bottom: 150,
            wall: 7,
            cracked: 481,
        };
        let style = super::super::dungeon_room_content::current_dungeon_style(
            41, 481, 7, 91, 96, 8,
        );

        // Dual world: `:618-621` returns before the tail — no traps, no draws.
        let mut w = flat_world(100, 300, 50);
        w.world_surface = 0.0;
        let mut dual_r = HallSeed::new(0xD0A1);
        let mut dual_oracle = HallSeed::new(0xD0A1);
        let mut flooded = false;
        let traps = early_dual_features(
            &mut w,
            &fp,
            &style,
            true,
            100,
            &mut flooded,
            &mut dual_r,
        );
        assert!(traps.is_empty(), "the dual-dungeon tail returns no traps");
        assert_eq!(
            dual_r.next_i32(),
            dual_oracle.next_i32(),
            "the dual return happens before any genRand draw"
        );

        // Classic world, dungeon_y = 100: every y sample starts at
        // `100 + 25 = 125`, not 25 (`:628-631`).
        let dungeon_y = 100;
        let mut w2 = flat_world(100, 300, 50);
        w2.world_surface = 0.0;
        let mut r = HallSeed::new(0xD0A2);
        let mut oracle = HallSeed::new(0xD0A2);
        let mut flooded = false;
        let traps = early_dual_features(
            &mut w2,
            &fp,
            &style,
            false,
            dungeon_y,
            &mut flooded,
            &mut r,
        );
        assert!(traps.is_empty(), "no pit fits a plain stone world");
        let num6 = w2.width * 2;
        let mut num43 = 0i32;
        while num43 < num6 {
            let _x = oracle.range_i(fp.left, fp.right);
            let _y = oracle.range_i(dungeon_y + 25, fp.bottom);
            let _ = oracle.next(8);
            let _ = oracle.range(6, 10);
            let _ = oracle.range(8, 19);
            let _ = oracle.range(19, 46);
            let _ = oracle.range(6, 10);
            num43 += 1; // failed pit (`:658`)
            num43 += 1; // `for` increment (`:624`)
        }
        assert_eq!(
            r.next_i32(),
            oracle.next_i32(),
            "every y sample starts at Main.dungeonY + 25"
        );
    }

    /// c3247 / a19-029: `place_biome_chests` stocks at the anchor
    /// `AddBuriedChest` actually placed, not the sampled air cell.
    /// `DungeonGlobalBiomeChests.cs:177` calls `WorldGen.AddBuriedChest`, whose
    /// scan walks down to the first `SolidTile` `num7` (`WorldGen.cs:36305`,
    /// `:36376-36381`) and anchors the chest at `(i - 1, num7 - 2)`; the stock
    /// hook must see `(p.x, p.y, p.style, p.kind, p.main_item)` like the
    /// regular-chest path (`dungeon.rs:2219-2229`).
    #[test]
    fn test_dungeon_a19_biome_chest_stocks_the_placed_anchor() {
        let mut w = World::new("d".into(), 800, 500);
        for y in 0..500 {
            for x in 0..800 {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= FLAG_ACTIVE;
                w.tiles[i].wall = 1;
            }
        }
        // The dungeon-walled air pocket rows 60..63 over the floor row 64:
        // a sample at x=50, y in 60..64 scans down to num7=64 and places the
        // style-23 chest at (49, 62).
        for y in 60..64 {
            for x in 47..54 {
                let i = w.index(x, y);
                w.tiles[i].kind = 0;
                w.tiles[i].flags &= !FLAG_ACTIVE;
                w.tiles[i].wall = 7; // dungeon wall (`DUNGEON_WALLS`)
            }
        }
        w.world_surface = 60.0;
        w.rock_layer = 200.0;
        let fp = crate::worldgen::dungeon_features::DungeonFootprint {
            left: 50,
            right: 51,
            top: 0,
            bottom: 64,
            wall: 7,
            cracked: 481,
        };
        let mut r = HallSeed::new(0x5EED);
        let mut events: Vec<(i32, i32, i32, u16, u16)> = Vec::new();
        {
            let mut hook = |ev: &super::super::chest_stock::ChestSiteEvent,
                            _rng: &mut dyn super::super::chest_stock::WorldGenRand|
             -> Vec<crate::save::ChestItem> {
                events.push((
                    ev.x,
                    ev.y,
                    ev.chest_style,
                    ev.chest_tile_type,
                    ev.main_item,
                ));
                Vec::new()
            };
            place_biome_chests(
                &mut w,
                &fp,
                &[],
                None,
                DungeonEntranceType::Legacy,
                &[],
                &mut r,
                Some(&mut hook),
            );
        }
        assert_eq!(
            events,
            vec![(49, 64, 23, 21, 1156)],
            "the hook sees the placed anchor (49, top 62 → floor 64), not (50, y)"
        );
        assert!(w.tile(49, 62).is_some_and(|t| t.active() && t.kind == 21));
        assert_eq!(w.chests.len(), 1, "one chest record");
        assert_eq!((w.chests[0].x, w.chests[0].y), (49, 62));
    }

    /// c3248 / a19-033: `DungeonCrawler.cs:423-434` — the initial
    /// `createdDungeonEntranceOnSurface` is set by the precalculated entrance +
    /// `surfaceIsDesert` + `DualDungeon` promotion (`:427-430`) before the
    /// drunk/noSurface arm (`:431-434`).
    #[test]
    fn c3248_entrance_starts_on_surface_promotion() {
        // Precalculated entrance + surfaceIsDesert + DualDungeon promotes.
        assert!(entrance_starts_on_surface(true, true, true, false, false));
        // Each leg of the `:427` conjunction is required.
        assert!(!entrance_starts_on_surface(false, true, true, false, false));
        assert!(!entrance_starts_on_surface(true, false, true, false, false));
        assert!(!entrance_starts_on_surface(true, true, false, false, false));
        // The `:431` drunk / noSurface arm is independent of the promotion.
        assert!(entrance_starts_on_surface(false, false, false, true, false));
        assert!(entrance_starts_on_surface(false, false, false, false, true));
        // A classic world starts underground.
        assert!(!entrance_starts_on_surface(false, false, false, false, false));
    }

    /// c3252 / a19-035: `DungeonCrawler.cs:552-556` — the precalculated `dist`
    /// stays a `double`; with `amountPassed = (int)dist`, the Lerp stops short
    /// of the entrance by the fractional remainder instead of snapping to it.
    #[test]
    fn c3252_walk_entrance_hall_keeps_the_fractional_dist() {
        let mut w = flat_world(200, 400, 100);
        let mut r = HallSeed::new(0xE171);
        let dist = 200.5_f64;
        let mut amount = dist as i32;
        assert_eq!(amount, 200);
        let ctx = DungeonPlaceCtx::build(&w, 41, 481, 7, 0);
        let (end, walked, surface) = walk_entrance_hall(
            &mut w,
            &ctx,
            (100.0, 300.0),
            (100.0, 100.0),
            dist,
            &mut amount,
            25,
            41,
            481,
            7,
            400,
            &mut None,
            &mut Vec::new(),
            &mut r,
        );
        // `num = Next(10, 30) > dist - amountPassed = 0.5` -> clamp
        // `Max(1, (int)dist - amountPassed) = 1`; t = 200 / 200.5.
        let t = 200.0 / dist;
        let expect_y = 300.0 + (100.0 - 300.0) * t;
        assert_eq!(amount, 199);
        assert!(!surface);
        assert!((end.0 - 100.0).abs() < 1e-9);
        assert!(
            (end.1 - expect_y).abs() < 1e-9,
            "the Lerp uses the fractional dist ({})",
            end.1
        );
        assert!(end.1 > 100.0, "the entry does not snap to entrancePos");
        // `LegacyEntranceDungeonHall.cs:217` — the walked length is
        // `ceil(|Lerp end - currentPos|)` = ceil(199.5012) = 200, not `num` (1).
        assert_eq!(
            walked,
            (100, 100),
            "the hall walks ceil(segment length) steps"
        );
    }

    /// c30330/c30331: `LegacyEntranceDungeonHall.cs:237` gates the walk with
    /// `WorldGen.InWorld((int)val.X, (int)val.Y, 35)` — int truncation and
    /// `>= max - 35` rejected (`WorldGen.cs:9640-9646`).
    #[test]
    fn c30330_entrance_hall_in_world_boundary_is_strict() {
        // width 200 -> valid x 35..165; height 400 -> valid y 35..365.
        for (from, expect_painted) in [
            ((165.0, 100.0), false),
            ((164.0, 100.0), true),
            ((100.0, 365.0), false),
            ((100.0, 364.0), true),
            ((34.9, 100.0), false), // (int)34.9 == 34 < 35
        ] {
            let mut w = flat_world(200, 400, 100);
            let mut r = HallSeed::new(0xE171);
            let ctx = DungeonPlaceCtx::build(&w, 41, 481, 7, 0);
            generate_entrance_hall(
                &mut w,
                &ctx,
                from,
                from,
                1,
                41,
                481,
                7,
                400,
                &mut None,
                &mut Vec::new(),
                &mut r,
            );
            let painted = w.tiles.iter().any(|t| t.active() && t.kind == 41);
            assert_eq!(painted, expect_painted, "InWorld gate at {from:?}");
        }
    }

    /// c30338: deliberate deviation — `DungeonCrawler.cs:556` divides by
    /// `dist` unconditionally (`0.0 / 0.0 = NaN` when `dist == 0`); the port
    /// keeps the safe `t = 1.0` guard so the degenerate Lerp stays finite.
    #[test]
    fn c30338_walk_entrance_hall_dist_zero_keeps_a_finite_end() {
        let mut w = flat_world(200, 400, 100);
        let mut r = HallSeed::new(0xE171);
        let mut amount = 0;
        let ctx = DungeonPlaceCtx::build(&w, 41, 481, 7, 0);
        let (end, walked, surface) = walk_entrance_hall(
            &mut w,
            &ctx,
            (100.0, 200.0),
            (100.0, 200.0),
            0.0,
            &mut amount,
            25,
            41,
            481,
            7,
            400,
            &mut None,
            &mut Vec::new(),
            &mut r,
        );
        assert_eq!(end, (100.0, 200.0), "dist == 0 keeps t = 1.0 (finite)");
        assert_eq!(walked, (100, 200), "zero-length segment walks 0 steps");
        assert_eq!(amount, -1);
        assert!(surface);
    }

    /// c3245 / a19-031: `WorldGen.PlaceTile(i, j, 10, ...)`
    /// (`WorldGen.cs:60466-60479`) calls `SquareTileFrame(i, j)` right after
    /// `PlaceDoor` in both arms (`:60469`/`:60478`; the C# ignores
    /// `PlaceDoor`'s bool). The witness plants a stale inactive cell inside
    /// the 3x3 square — `TileFrame`'s inactive head clears
    /// half-brick/fullbright/paint/slope (`WorldGen.cs:82847-82852`, `Tile.cs:904-909`).
    #[test]
    fn c3245_place_door_runs_square_tile_frame_in_both_branches() {
        let set = |w: &mut World, x: i32, y: i32, kind: u16| {
            let idx = w.index(x, y);
            let t = &mut w.tiles[idx];
            t.kind = kind;
            t.flags |= FLAG_ACTIVE;
        };
        let (i, j) = (30, 30);

        // First arm: `!active(j-1) && !active(j-2) && active(j-3) &&
        // solid(j-3)` -> `PlaceDoor(i, j-1)` writes rows j-2..j; the solid
        // ceiling (j-3) and floor (j+1) keep `CheckDoorClosed` happy.
        let mut w = flat_world(60, 60, 60);
        set(&mut w, i, j - 3, 41);
        set(&mut w, i, j + 1, 1);
        {
            let idx = w.index(i - 1, j);
            let t = &mut w.tiles[idx];
            t.set_slope(2);
            t.set_paint(5);
            t.flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        }
        let mut r = HallSeed::new(0xD00D);
        assert!(place_door(&mut w, i, j, 13, &mut r), "first arm places the door");
        for row in -2..=0 {
            let t = w.tile(i, j + row).unwrap();
            assert!(t.active() && t.kind == 10, "door row {}", j + row);
        }
        assert_eq!(w.tile(i, j - 2).unwrap().frame_y, 702, "top row frameY");
        assert_eq!(w.tile(i, j - 1).unwrap().frame_y, 720, "middle row frameY");
        assert_eq!(w.tile(i, j).unwrap().frame_y, 738, "bottom row frameY");
        let stale = w.tile(i - 1, j).unwrap();
        assert_eq!(stale.slope(), 0, "SquareTileFrame cleared the stale slope");
        assert_eq!(stale.paint(), 0, "SquareTileFrame cleared the stale paint");
        assert!(!stale.half_brick(), "SquareTileFrame cleared the half brick");
        assert!(
            !stale.fullbright_block(),
            "SquareTileFrame cleared the fullbright bit"
        );

        // Second arm: the active cell at j-1 disables the first arm;
        // `!active(j+1) && !active(j+2) && active(j+3) && solid(j+3)` passes
        // -> `PlaceDoor(i, j+1)` writes rows j..j+2, then
        // `SquareTileFrame(i, j)` clears a stale inactive cell at (i+1, j).
        let mut w2 = flat_world(60, 60, 60);
        set(&mut w2, i, j - 1, 41);
        set(&mut w2, i, j + 3, 1);
        {
            let idx = w2.index(i + 1, j);
            let t = &mut w2.tiles[idx];
            t.set_slope(3);
            t.set_paint(7);
            t.flags |= FLAG_HALF_BRICK;
        }
        let mut r2 = HallSeed::new(0xBEEF);
        assert!(place_door(&mut w2, i, j, 13, &mut r2), "second arm places the door");
        for row in 0..=2 {
            let t = w2.tile(i, j + row).unwrap();
            assert!(t.active() && t.kind == 10, "door row {}", j + row);
        }
        assert_eq!(w2.tile(i, j).unwrap().frame_y, 702, "second arm top frameY");
        let stale2 = w2.tile(i + 1, j).unwrap();
        assert_eq!(stale2.slope(), 0, "SquareTileFrame ran on the second arm");
        assert_eq!(stale2.paint(), 0, "paint cleared on the second arm");
        assert!(!stale2.half_brick(), "half brick cleared on the second arm");
    }

    /// c3246 / a19-030: `DungeonData.CanGenerateFeatureInArea`
    /// (`DungeonData.cs:92-122`) builds a `DungeonBounds`, whose setters clamp
    /// each edge to `[10, max - 10]` (`DungeonBounds.cs:53-99`), bumps a
    /// degenerate hitbox (`:326-338`), then iterates `Left..=Right` and
    /// `Top..=Bottom` (`DungeonData.cs:111-119`).
    #[test]
    fn c3246_can_generate_feature_area_clamps_like_dungeon_bounds() {
        let w = flat_world(100, 100, 100);
        let fp = super::super::dungeon_features::DungeonFootprint {
            left: 0,
            top: 0,
            right: 100,
            bottom: 100,
            wall: 7,
            cracked: 481,
        };
        let kind = super::super::dungeon_features::FeatureKind::BasicChests;
        let ok = |w: &World, x: i32, y: i32| {
            can_generate_feature_area(
                w,
                &fp,
                x,
                y,
                5,
                kind,
                None,
                DungeonEntranceType::Legacy,
                &[],
            )
        };
        // Raw x range 4..=14 reaches x = 4, outside `WorldGen.InWorld(x, y, 5)`
        // (`DungeonData.cs:126`) -> the unclamped loop refuses. `Left` clamps
        // to 10 (`DungeonBounds.cs:61`) -> the hitbox 10..=14 passes.
        assert!(ok(&w, 9, 50), "left edge clamps to 10");
        // Raw y range 4..=14 at the top edge: `Top` clamps to 10.
        assert!(ok(&w, 50, 9), "top edge clamps to 10");
        // Raw x range 85..=95 reaches x = 95 (`width - 5`, outside the margin):
        // `Right` clamps to 90 and `CalculateHitbox`'s `Right <= Left` bump
        // clamps back to 90 (width 0), so the inclusive loop tests 90..=90.
        assert!(ok(&w, 95, 50), "right edge clamps to max - 10");
        // A wall-350 cell inside the clamped box still refuses
        // (`DungeonData.cs:130-133`) ...
        let mut w2 = flat_world(100, 100, 100);
        w2.tile_mut(11, 50).unwrap().wall = 350;
        assert!(!ok(&w2, 9, 50), "clamped cell (11, 50) still vetoes");
        // ... while a wall-350 cell in the clamped-away part (x = 9) is never
        // tested: the unclamped box would have refused, the C# clamp passes.
        w2.tile_mut(11, 50).unwrap().wall = 0;
        w2.tile_mut(9, 50).unwrap().wall = 350;
        assert!(ok(&w2, 9, 50), "x = 9 lies outside the clamped 10..=14 box");
    }

    /// A06-0008 / `DungeonData.cs:145-156` + `DungeonPitTrap.cs:33-40`:
    /// `CanGenerateFeatureAt` refuses a cell inside a generated `DungeonPitTrap`'s
    /// `Bounds` for `DungeonGlobalBasicChests`, and `GenerateDungeonRegularChest`
    /// (`DungeonUtils.cs:334-342`) runs that gate over the 1-fluff box around the
    /// sampled chest cell BEFORE the loot draw; `Bounds.Contains` is the XNA
    /// half-open `Rectangle.Contains` (`DungeonBounds.cs:175-182`). A veto
    /// returns false after exactly the two `NextDouble` draws.
    #[test]
    fn a06_0008_basic_chest_area_refuses_generated_pit_bounds() {
        let w = flat_world(100, 100, 100);
        let fp = super::super::dungeon_features::DungeonFootprint {
            left: 10,
            top: 10,
            right: 90,
            bottom: 90,
            wall: 7,
            cracked: 481,
        };
        let kind = super::super::dungeon_features::FeatureKind::BasicChests;
        let ok = |bounds: &[(i32, i32, i32, i32)], x: i32, y: i32| {
            can_generate_feature_area(
                &w,
                &fp,
                x,
                y,
                1,
                kind,
                None,
                DungeonEntranceType::Legacy,
                bounds,
            )
        };
        // The fluff box for (50, 50) is 49..=51 on both axes.
        assert!(ok(&[], 50, 50), "no generated features -> no veto");
        assert!(
            !ok(&[(50, 50, 51, 51)], 50, 50),
            "the chest cell inside the pit hitbox vetoes"
        );
        assert!(
            !ok(&[(10, 10, 51, 51)], 50, 50),
            "overlap on the half-open right/bottom edge vetoes"
        );
        assert!(
            !ok(&[(51, 10, 80, 80)], 50, 50),
            "the fluff-box cell (51, 50) inside the pit hitbox vetoes"
        );
        assert!(
            !ok(&[(10, 49, 80, 49 + 1)], 50, 50),
            "y = 49 of the fluff box inside the pit hitbox vetoes"
        );
        // Half-open bounds: Right/Bottom are exclusive, so a pit ending at 49
        // (or 52) does not reach the 49..=51 fluff box.
        assert!(
            ok(&[(10, 10, 49, 80)], 50, 50),
            "Right = 49 excludes column 49"
        );
        assert!(
            ok(&[(10, 10, 80, 49)], 50, 50),
            "Bottom = 49 excludes row 49"
        );
        assert!(
            ok(&[(52, 10, 80, 80)], 50, 50),
            "Left = 52 lies past column 51"
        );
        assert!(
            ok(&[(10, 52, 80, 80)], 50, 50),
            "Top = 52 lies past row 51"
        );
        // A pit elsewhere in the dungeon does not veto this chest cell.
        assert!(ok(&[(60, 60, 70, 70)], 50, 50), "disjoint pit bounds pass");

        let fp = super::super::dungeon_features::DungeonFootprint {
            left: 10,
            top: 10,
            right: 90,
            bottom: 90,
            wall: 7,
            cracked: 481,
        };
        let room = DungeonRoomRecord {
            start: (50, 50),
            end: (50, 50),
            strength: 4,
            inner: (40, 40, 60, 60),
            outer: (30, 30, 70, 70),
            style: 0,
        };
        // `strength = 4` -> `num = 1`, the sample box is 49..=51 x 49..=51,
        // wholly inside the blocking pit hitbox.
        let blocking = [(40, 40, 61, 61)];
        let mut wb = flat_world(100, 120, 100);
        let mut rb = HallSeed::new(0xA06);
        let mut loot_b = DungeonLootCycle::new();
        let mut hell_b = 0usize;
        let placed_b = generate_regular_chest(
            &mut wb,
            &fp,
            &room,
            &mut loot_b,
            &mut rb,
            &mut hell_b,
            None,
            DungeonEntranceType::Legacy,
            &blocking,
            None,
        );
        assert!(!placed_b, "pit-trap bounds veto the chest attempt");
        assert_eq!(
            wb.tiles.iter().filter(|t| t.active() && t.kind == 21).count(),
            0,
            "no chest lands when the pit bounds veto"
        );
        // `DungeonUtils.cs:337-342`: the two `NextDouble` draws run BEFORE the
        // gate and the veto returns before the loot/style draws — the post-veto
        // stream equals a fresh stream advanced by exactly those two draws.
        let mut mirror = HallSeed::new(0xA06);
        let _ = mirror.next_double();
        let _ = mirror.next_double();
        for i in 0..4 {
            assert_eq!(
                rb.next_double(),
                mirror.next_double(),
                "no draw past the two NextDouble picks on the veto path ({i})"
            );
        }
        assert_eq!(loot_b.style, 0, "the loot cycle did not advance on veto");

        // Control: with no generated-feature bounds the same call passes the
        // gate, places the 2x2 chest 21 and advances the loot cycle.
        let mut wa = flat_world(100, 120, 100);
        let mut ra = HallSeed::new(0xA06);
        let mut loot_a = DungeonLootCycle::new();
        let mut hell_a = 0usize;
        let placed_a = generate_regular_chest(
            &mut wa,
            &fp,
            &room,
            &mut loot_a,
            &mut ra,
            &mut hell_a,
            None,
            DungeonEntranceType::Legacy,
            &[],
            None,
        );
        assert!(placed_a, "no pit bounds -> the chest places");
        assert_eq!(
            wa.tiles.iter().filter(|t| t.active() && t.kind == 21).count(),
            4,
            "the 2x2 chest writes four 21 cells"
        );
        assert_eq!(loot_a.style, 1, "the loot cycle advances once");
    }

    /// c3251 / a19-036: `LegacyEntranceDungeonHall.LegacyHall`'s wall fill
    /// (`Halls/LegacyEntranceDungeonHall.cs:301-305`) runs
    /// `WorldGen.paintWall(m, n, 0, ...)` before `ChangeWallType`; together
    /// with the brick pass's `ChangeTileType(resetTile: true)` ->
    /// `ClearEverything()` (`Tile.cs:110-121`) the written dungeon-wall cells
    /// always end with wallColor 0. The port's wall paint rides
    /// `World.extras`, which `Tile::default()` leaves untouched, so both
    /// entrance-hall wall loops clear it.
    #[test]
    fn c3251_entrance_hall_wall_fill_clears_wall_paint() {
        // Precalculated entrance hall (`generate_entrance_hall`).
        let mut w = flat_world(200, 400, 400);
        for x in 60..140 {
            for y in 100..340 {
                let i = w.index(x, y);
                w.tiles[i].wall = 1;
                w.set_wall_paint(x, y, 7);
            }
        }
        let mut r = HallSeed::new(0xE171);
        let ctx = DungeonPlaceCtx::build(&w, 41, 481, 7, 0);
        generate_entrance_hall(
            &mut w,
            &ctx,
            (100.0, 300.0),
            (100.0, 100.0),
            3,
            41,
            481,
            7,
            400,
            &mut None,
            &mut Vec::new(),
            &mut r,
        );
        let mut dungeon_walls = 0usize;
        for x in 0..w.width {
            for y in 0..w.height {
                if w.tile(x, y).unwrap().wall == 7 {
                    dungeon_walls += 1;
                    assert_eq!(
                        w.wall_paint(x, y),
                        0,
                        "dungeon wall ({x}, {y}) keeps no wall paint"
                    );
                }
            }
        }
        assert!(dungeon_walls > 0, "the entrance hall wrote dungeon walls");
        assert_eq!(w.tile(60, 100).unwrap().wall, 1, "outside the hall");
        assert_eq!(w.wall_paint(60, 100), 7, "outside the hall paint survives");

        // Legacy entrance hall (`legacy_entrance_hall`).
        let mut w2 = flat_world(600, 500, 500);
        for x in 150..450 {
            for y in 200..400 {
                let i = w2.index(x, y);
                w2.tiles[i].wall = 1;
                w2.set_wall_paint(x, y, 7);
            }
        }
        let mut bounds = None;
        let mut hall = HallSeed::new(0x51ED);
        let mut pass = HallSeed::new(0xA11CE);
        let ctx = DungeonPlaceCtx::build(&w2, 41, 481, 7, 0);
        let _ = legacy_entrance_hall(
            &mut w2,
            &ctx,
            (300.0, 320.0),
            300,
            27,
            42,
            12,
            false,
            false,
            false,
            41,
            481,
            7,
            &mut bounds,
            &mut hall,
            &mut pass,
        );
        let mut legacy_walls = 0usize;
        for x in 0..w2.width {
            for y in 0..w2.height {
                if w2.tile(x, y).unwrap().wall == 7 {
                    legacy_walls += 1;
                    assert_eq!(
                        w2.wall_paint(x, y),
                        0,
                        "legacy dungeon wall ({x}, {y}) keeps no wall paint"
                    );
                }
            }
        }
        assert!(legacy_walls > 0, "the legacy hall wrote dungeon walls");
        assert_eq!(w2.tile(150, 200).unwrap().wall, 1, "outside the legacy hall");
        assert_eq!(w2.wall_paint(150, 200), 7, "outside paint survives");
    }

    /// c30349/c30350: `LegacyDungeonEntrance.cs:581` →
    /// `DungeonUtils.SetOldManSpawnAndSpawnOldManIfDefaultDungeon`
    /// (`DungeonUtils.cs:1667-1687`): the default dungeon's entrance writes
    /// `Main.dungeonX/Y` and spawns NPC 37 into the gen-NPC ledger at
    /// `(dungeonX * 16 + 8, dungeonY * 16)` with home tile = dungeon tile.
    #[test]
    fn c30349_legacy_entrance_spawns_the_old_man() {
        let mut w = flat_world(4200, 600, 60);
        let mut rng = HallSeed::new(0x0D1D_0001);
        generate_with_setup(&mut w, 2100, 60, &mut rng);
        let old = w
            .gen_npcs
            .iter()
            .find(|n| n.kind == 37)
            .expect("the default dungeon spawned the Old Man (NPC 37)");
        assert_eq!(
            (old.home_x, old.home_y),
            (w.dungeon_x, w.dungeon_y),
            "the Old Man homes at the dungeon anchor"
        );
        assert_eq!(old.x, (w.dungeon_x * 16 + 8) as f32);
        assert_eq!(old.y, (w.dungeon_y * 16) as f32);
        assert_eq!(old.given_name_key, "");
        assert_eq!(old.direction, 1);
    }

    /// A06-0048: inside `MakeDungeon` `WorldGen.SetCrackedBrickSolidity(false)`
    /// (`DungeonCrawler.cs:369`) makes cracked bricks 481-483 non-solid, so
    /// `WorldGen.PlaceDoor`'s `Main.tileSolid` / `SolidTile` gate refuses a
    /// cracked ceiling/floor support and consumes no `Next(3)` frame draws;
    /// `dungeon_start_row` (before `MakeDungeon`) keeps the boot-solid state.
    #[test]
    fn a06_0048_cracked_brick_is_not_door_solid_in_crawl_window() {
        let set = |w: &mut World, x: i32, y: i32, kind: u16| {
            let idx = w.index(x, y);
            let t = &mut w.tiles[idx];
            t.kind = kind;
            t.flags |= FLAG_ACTIVE;
        };
        let (i, j) = (30, 30);

        // `PlaceDoor` first arm (`WorldGen.cs:60466-60470`): the ceiling
        // support at j-3 is cracked brick 481 -> `Main.tileSolid[481]` false.
        let mut w = flat_world(60, 60, 60);
        set(&mut w, i, j - 3, 481);
        set(&mut w, i, j + 1, 1);
        let mut r = HallSeed::new(0xD00D);
        let mut mirror = HallSeed::new(0xD00D);
        assert!(
            !place_door(&mut w, i, j, 13, &mut r),
            "cracked ceiling refuses the door"
        );
        assert!(!active(&w, i, j - 1), "no door tile is written");
        assert_eq!(
            r.next_double(),
            mirror.next_double(),
            "the refused gate consumed no frame draw"
        );

        // Second arm: the floor support at j+3 is cracked brick 482.
        let mut w2 = flat_world(60, 60, 60);
        set(&mut w2, i, j - 1, 41);
        set(&mut w2, i, j + 3, 482);
        let mut r2 = HallSeed::new(0xBEEF);
        let mut mirror2 = HallSeed::new(0xBEEF);
        assert!(
            !place_door(&mut w2, i, j, 13, &mut r2),
            "cracked floor refuses the door"
        );
        assert_eq!(
            r2.next_double(),
            mirror2.next_double(),
            "the refused floor gate consumed no frame draw"
        );

        // `PlaceDoor` itself (`WorldGen.cs:32088`): an nactive cracked ceiling
        // fails `Main.tileSolid[483]` even with a solid brick floor below.
        let mut w4 = flat_world(60, 60, 60);
        set(&mut w4, i, j - 2, 483);
        set(&mut w4, i, j + 2, 41);
        let mut r4 = HallSeed::new(0x1234);
        assert!(
            !place_door_at(&mut w4, i, j, 13, &mut r4),
            "cracked ceiling refuses PlaceDoor"
        );
        assert!(!active(&w4, i, j), "PlaceDoor wrote no door tile");

        // `WorldGen.SolidTile`: cracked non-solid in the crawl window, plain
        // brick solid, boot state (dungeon_start_row) still cracked-solid.
        let cracked = CrackedSolidity(false);
        assert!(
            !solid_tile(&w, i, j - 3, cracked),
            "cracked 481 is non-solid in-crawl"
        );
        assert!(
            solid_tile(&w, i, j - 3, CrackedSolidity(true)),
            "boot state keeps 481 solid"
        );
        let mut w3 = flat_world(60, 60, 60);
        set(&mut w3, i, j - 3, 41);
        assert!(
            solid_tile(&w3, i, j - 3, cracked),
            "plain brick 41 stays solid"
        );
    }

    /// A06-0049: `DungeonGlobalPlatforms.cs:78/96` (and the door gates) read
    /// `DungeonUtils.IsConsideredDungeonTile` over the current dungeon's
    /// augmented `isDungeonTile` (`DungeonCrawler.cs:133-183`): on the odd
    /// dual dungeon a snow brick 161 is a dungeon tile that bounds the
    /// platform span, while the even quad does not know 161.
    #[test]
    fn a06_0049_dual_platforms_use_considered_dungeon_sets() {
        let set = |w: &mut World, x: i32, y: i32, kind: u16| {
            let idx = w.index(x, y);
            let t = &mut w.tiles[idx];
            t.kind = kind;
            t.flags |= FLAG_ACTIVE;
        };
        let mut w = flat_world(120, 120, 120);
        w.micro_seeds |= crate::seeds::MicroSeedFlags::DUAL_DUNGEONS;
        set(&mut w, 40, 50, 161);
        set(&mut w, 60, 50, 161);
        let ctx_odd = DungeonPlaceCtx::build(&w, 41, 481, 7, 1);
        let ctx_even = DungeonPlaceCtx::build(&w, 41, 481, 7, 0);
        let p = DungeonPlatformRecord::simple(50, 50, false, 0, 0.0);
        let mut r = HallSeed::new(1);
        place_platforms(&mut w, &[p], 0, &ctx_even.sets, &mut r);
        assert_eq!(
            kind_at(&w, 50, 50),
            0,
            "even quad: snow 161 is not a dungeon tile, the span is refused"
        );
        place_platforms(&mut w, &[p], 0, &ctx_odd.sets, &mut r);
        assert!(
            active(&w, 50, 50) && kind_at(&w, 50, 50) == 19,
            "odd quad: snow 161 is a dungeon tile, the platform lands"
        );
        assert!(
            active(&w, 41, 50) && kind_at(&w, 41, 50) == 19,
            "the platform runs to the snow flank"
        );
    }

    /// A06-0051: `DungeonCrawler.cs:111-127` — the spikes pass's
    /// `dungeonGenerationStyles` quad is chosen by `CurrentDungeon % 2`:
    /// even = [Cavern, evil, Jungle, style0] (bricks 38/25/59/41),
    /// odd = [Snow, Desert, Hallow, Temple] (161/396/117/226), classic =
    /// [style0]. Before the fix the odd dual dungeon reused the even quad.
    #[test]
    fn a06_0051_spike_style_quad_splits_by_current_dungeon_parity() {
        use super::super::dungeon_room_content as rc;
        let style0 = rc::current_dungeon_style(41, 481, 7, 91, 96, 8);
        let bricks = |v: Vec<rc::RoomStyle>| v.iter().map(|s| s.brick_tile).collect::<Vec<_>>();
        assert_eq!(
            bricks(dungeon_generation_styles(false, false, 0, style0)),
            vec![41],
            "classic: the single style-0 wrapper"
        );
        assert_eq!(
            bricks(dungeon_generation_styles(true, false, 0, style0)),
            vec![38, 25, 59, 41],
            "even dual dungeon: Cavern, Corruption, Jungle, style0"
        );
        assert_eq!(
            bricks(dungeon_generation_styles(true, true, 0, style0)),
            vec![38, 203, 59, 41],
            "even dual dungeon crimson: Crimson fills the evil slot"
        );
        assert_eq!(
            bricks(dungeon_generation_styles(true, false, 1, style0)),
            vec![161, 396, 117, 226],
            "odd dual dungeon: Snow, Desert, Hallow, Temple"
        );
        assert_eq!(
            bricks(dungeon_generation_styles(true, true, 3, style0)),
            vec![161, 396, 117, 226],
            "odd parity holds for any odd CurrentDungeon"
        );
    }

    /// A06-0009: `place_platforms` honours `ForcePlacement` (bypasses the
    /// max-length / other-platform / space checks, `DungeonGlobalPlatforms.cs:69-158`)
    /// and scatters the Dome/Tower shelf contents — a 100 % book-chance record
    /// places tile 50 on every platform cell (books without waterbolt), a
    /// 100 % potion-chance record places tile 13, and the same record with
    /// `force_placement = false` is refused for the over-long span.
    #[test]
    fn a06_0009_force_platform_record_scatters_books_and_potions() {
        use super::super::dungeon_room_content as rc;
        let style0 = rc::current_dungeon_style(41, 481, 7, 91, 96, 8);
        let sets = [rc::DungeonTileSets::build(&[style0], false)];
        let book_rec = DungeonPlatformRecord {
            x: 60,
            y: 41,
            in_hallway: false,
            height_fluff: 0,
            place_pots_chance: 0.0,
            force_placement: true,
            place_water_candles_chance: 0.0,
            place_books_chance: 1.0,
            place_potion_bottles_chance: 0.0,
            no_waterbolt: true,
        };
        let mut w = World::new("p".into(), 120, 80);
        let mut r = HallSeed::new(0x1234);
        place_platforms(&mut w, &[book_rec], 6, &sets, &mut r);
        // The forced platform spans x 11..=109 (num13 = 10, num15 = 110); the
        // scatter runs m in 10..110 and m = 10 has no platform below it.
        assert_eq!(w.tile(10, 41).map_or(0, |t| t.kind), 0);
        assert_eq!(w.tile(11, 41).map_or(0, |t| t.kind), 19);
        assert_eq!(w.tile(109, 41).map_or(0, |t| t.kind), 19);
        let books = w.tiles.iter().filter(|t| t.active() && t.kind == 50).count();
        assert_eq!(books, 99, "book on every platform cell 11..=109");
        let mut weak = book_rec;
        weak.force_placement = false;
        let mut w2 = World::new("p".into(), 120, 80);
        let mut r2 = HallSeed::new(0x1234);
        place_platforms(&mut w2, &[weak], 6, &sets, &mut r2);
        assert!(
            w2.tiles.iter().all(|t| t.kind != 19),
            "non-forced record rejected: span 100 > max length 20"
        );
        let potion_rec = DungeonPlatformRecord {
            x: 60,
            y: 41,
            in_hallway: false,
            height_fluff: 0,
            place_pots_chance: 0.0,
            force_placement: true,
            place_water_candles_chance: 0.0,
            place_books_chance: 0.0,
            place_potion_bottles_chance: 1.0,
            no_waterbolt: false,
        };
        let mut w3 = World::new("p".into(), 120, 80);
        let mut r3 = HallSeed::new(0x1234);
        place_platforms(&mut w3, &[potion_rec], 6, &sets, &mut r3);
        let potions = w3.tiles.iter().filter(|t| t.active() && t.kind == 13).count();
        assert_eq!(potions, 99, "potion bottle on every platform cell");
    }

    #[test]
    fn a5_c1114_dungeon_start_row_reads_live_cracked_solidity() {
        let mut w = flat_world(600, 1200, 1200);
        w.world_surface = 200.0;
        w.rock_layer = 400.0;
        let seed = 0xC1114;
        let mut oracle = HallSeed::new(seed);
        let base = ((w.world_surface + w.rock_layer) / 2.0) as i32 + oracle.range_i(-200, 200);
        let row = base + 3;
        let idx = w.index(300, row);
        w.tiles[idx].kind = 481;
        w.tiles[idx].flags |= FLAG_ACTIVE;
        // Boot state (first dungeon): 481 is solid, found -> the back-off
        // scans from `j` itself (air) and lifts the full 60.
        w.tile_solid_481 = true;
        let mut r1 = HallSeed::new(seed);
        assert_eq!(dungeon_start_row(&w, 300, &mut r1), base + 60);
        // Second dungeon on a dual world: MakeDungeon already turned 481 off;
        // the scan sees air and runs to the limit.
        w.tile_solid_481 = false;
        let mut r2 = HallSeed::new(seed);
        assert_eq!(dungeon_start_row(&w, 300, &mut r2), 500);
    }

    #[test]
    fn a5_c1115_place_door_clears_inactive_anchor_like_place_tile() {
        let set = |w: &mut World, x: i32, y: i32, kind: u16| {
            let idx = w.index(x, y);
            let t = &mut w.tiles[idx];
            t.kind = kind;
            t.flags |= FLAG_ACTIVE;
        };
        let stale = |w: &mut World, x: i32, y: i32| {
            let idx = w.index(x, y);
            let t = &mut w.tiles[idx];
            t.kind = 38;
            t.flags |= FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
            t.set_paint(13);
            t.set_slope(2);
            t.wall = 7;
            t.frame_x = 77;
            t.frame_y = 88;
            w.set_invisible_block(x, y, true);
        };
        let (i, j) = (10, 12);

        // Success: upper doorway (j-3 solid, j-1/j-2 air, j+1 solid).
        let mut w = flat_world(30, 30, 30);
        set(&mut w, i, j - 3, 1);
        set(&mut w, i, j + 1, 1);
        stale(&mut w, i, j);
        let mut r = HallSeed::new(3);
        assert!(place_door(&mut w, i, j, 13, &mut r), "upper door placed");
        let t = *w.tile(i, j).unwrap();
        assert_eq!(t.kind, 10, "anchor becomes the door");
        assert_eq!(t.paint(), 0, "TilePaint cleared");
        assert_eq!(t.slope(), 0, "slope cleared");
        assert!(!t.half_brick(), "half-brick cleared");
        assert!(!w.invisible_block(i, j), "coating cleared");
        assert_eq!(t.wall, 7, "wall preserved by Clear");

        // Refused gate: PlaceTile clears the inactive anchor before the
        // type-10 switch even when PlaceDoor refuses (no floor at j+1).
        let mut w2 = flat_world(30, 30, 30);
        set(&mut w2, i, j - 3, 1);
        stale(&mut w2, i, j);
        let mut r2 = HallSeed::new(3);
        assert!(
            !place_door(&mut w2, i, j, 13, &mut r2),
            "no floor: the doorway gate refuses"
        );
        let t2 = *w2.tile(i, j).unwrap();
        assert_eq!(t2.kind, 0, "Clear(Tile) zeroes the stale kind");
        assert_eq!((t2.frame_x, t2.frame_y), (0, 0), "Clear(Tile) zeroes frames");
        assert_eq!(t2.paint(), 0);
        assert_eq!(t2.slope(), 0);
        assert!(!t2.half_brick());
        assert!(!w2.invisible_block(i, j));
        assert_eq!(t2.wall, 7, "wall preserved by Clear");
    }

    #[test]
    fn a5_c1116_seeded_dungeon_bounds_bumps_degenerate_origin() {
        let w = flat_world(200, 200, 200);
        let hull = super::super::dungeon_features::DungeonFootprint {
            left: 20,
            top: 30,
            right: 40,
            bottom: 50,
            wall: 7,
            cracked: 481,
        };
        // Origin right/below the hull: SetBounds(x, y, x, y) bumps Right/Bottom.
        let b = seeded_dungeon_bounds(&w, hull, 80, 90);
        assert_eq!(
            (b.left(), b.top(), b.right(), b.bottom()),
            (20, 30, 81, 91)
        );
        // Origin inside the hull: the hull bounds are unchanged.
        let b2 = seeded_dungeon_bounds(&w, hull, 30, 40);
        assert_eq!(
            (b2.left(), b2.top(), b2.right(), b2.bottom()),
            (20, 30, 40, 50)
        );
        // Margin clamp: the bump goes through the [10, max-10] setter.
        let b3 = seeded_dungeon_bounds(&w, hull, 195, 195);
        assert_eq!((b3.right(), b3.bottom()), (190, 190));
    }
}
