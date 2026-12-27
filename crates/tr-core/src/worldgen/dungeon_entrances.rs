//! Dome/Tower dungeon entrances — A06-0009.
//!
//! Source map (`decompiled/Terraria/GameContent/Generation/Dungeon/`):
//! - `Entrances/DomeDungeonEntrance.cs:40-483` (`DomeEntrance`) and
//!   `:485-564` (`DomeEntrance_Door`, `DomeEntrance_TreeOnPillar`);
//! - `Entrances/TowerDungeonEntrance.cs:40-505` (`TowerEntrance`) and
//!   `:507-632` (`TowerEntrance_Door`, `TowerEntrance_LineOfFence`,
//!   `TowerEntrance_OuterPillar`, `TowerEntrance_TreeOnPillar` [uncalled in
//!   the C# body],
//!   `TowerEntrance_AddPlatform`);
//! - `Features/DungeonPillar.cs:11-226` + `PillarType.cs` +
//!   `DungeonPillarSettings.cs`;
//! - `Features/DungeonWindowBasic.cs:13-122`, `DungeonWindow.cs:3-18`,
//!   `Features/DungeonWindowMosaic.cs:12-495` + `WindowType.cs`;
//! - `DungeonUtils.cs:430-530` (`GenerateBottomWedge` + the private
//!   `GenerateTileStrip`) and `:1223-1339` (`GenerateDungeonStairs`);
//! - `WorldBuilding/Shapes.cs:9-50` (`Circle`), `:92-144` (`Slime`),
//!   `Actions.cs:146-153` (`Clear`), `:155-169` (`ClearTile`), `:203-236`
//!   (`SetTile`), `:238-270` (`SetWall`), `:309-323` (`UpdateBounds`),
//!   `Modifiers.cs:238-321` (`OnlyTiles`, `IsTouchingAir`), `:363-390`
//!   (`IsTouchingAir`), `:461-481` (`SkipWalls`), `:495-515`
//!   (`IsAboveHeight`), `:392-416` (`SkipTiles`).
//!
//! Deviations / port limits (all inherited from the existing port slices):
//! - The style-0 wrapper's `TilePaintColor`/`WallPaintColor` are `null`
//!   (`DungeonGenerationStyles.cs:680-720`), so every paint arm is dead on a
//!   classic dungeon; the port's 12-byte `Tile` has no wall-paint field, so
//!   the window glass paints (`OverrideGlassPaint = 26`) are not stored.
//! - `DungeonUtils.IsConsideredDungeonWall` reads the classic
//!   `Main.wallDungeon` set (7/8/9/94..99) — the dual-dungeon augmented
//!   `genVars.isDungeonWall` is not threaded into the entrance bodies.
//! - `DungeonUtils.GenerateDungeonTree` (the drunk-only
//!   `DungeonEntranceHasATree` arm) is NOT ported — the same inherited
//!   deviation as the Legacy entrance (`LegacyDungeonEntrance.cs:582`),
//!   tracked as c30351. Everything else in both bodies is ported.
//! - `CalculateEntrance(generating: false)` is never called by the C#
//!   (`grep` over `decompiled/Terraria` finds no caller), so the bodies run
//!   the generating path only.

use crate::tile::{LiquidKind, Tile, FLAG_ACTIVE, FLAG_FULLBRIGHT, FLAG_HALF_BRICK, FLAG_INACTIVE};
use crate::world::World;

use super::dungeon::{
    change_tile_type, change_wall_type, in_world, place_door, update_bounds_rect,
    DungeonPlatformRecord, HallSeed,
};
use super::dungeon_bounds::DungeonBounds;

/// `SpecialSeedFeatures.DungeonEntranceHasStairs` is
/// `!underground && !roundLandmasses`; `DungeonEntranceHasATree` is
/// `drunk && !onlyShimmerOceanWorlds`; both are folded by the caller into
/// [`EntranceCtx`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct EntranceStyle {
    /// `StyleData.BrickTileType`.
    pub brick_tile: u16,
    /// `StyleData.BrickWallType` (the drunk re-roll wins, `DungeonCrawler.cs:94-108`).
    pub brick_wall: u16,
    /// `StyleData.TilePaintColor` — `None` on the colour style-0 wrapper.
    pub tile_paint: Option<u8>,
    /// `StyleData.WindowGlassWallType`.
    pub window_glass_wall: u16,
    /// `StyleData.WindowClosedGlassWallType`.
    pub window_closed_glass_wall: u16,
    /// `StyleData.WindowEdgeWallType`.
    pub window_edge_wall: u16,
    /// `StyleData.WindowPlatformItemTypes` (one item for the style-0 wrapper).
    pub window_platform_items: &'static [i32],
}

/// Everything the two entrance bodies read from `DungeonData`/`GenVars`/
/// `SpecialSeedFeatures` besides the style. Built once by the caller
/// (`dungeon.rs` `generate_dungeon_with_data_variables`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct EntranceCtx {
    pub style: EntranceStyle,
    /// `data.Type == DungeonType.DualDungeon`.
    pub dual: bool,
    /// `Main.drunkWorld` (flips the dungeon side + `DungeonEntranceIsUnderground`).
    pub drunk: bool,
    /// `SpecialSeedFeatures.DungeonEntranceIsUnderground` = `drunk || noSurface`.
    pub underground: bool,
    /// `SpecialSeedFeatures.DungeonEntranceIsBuried` = `surfaceIsDesert && !underground`.
    pub buried: bool,
    /// `GenVars.surfaceIsDesert` — read by `TowerEntrance`'s tree-on-pillar
    /// columns (`num19`/`num20` and the two `TreeOnPillar` rows).
    pub surface_is_desert: bool,
    /// `SpecialSeedFeatures.DungeonEntranceHasATree` — read only for the
    /// unported `GenerateDungeonTree` arm (kept so the caller's gate stays
    /// visible in one place).
    pub has_tree: bool,
    /// `SpecialSeedFeatures.DungeonEntranceHasStairs`.
    pub has_stairs: bool,
    /// `genVars.dungeonSide == DungeonSide.Left` (before the drunk flip).
    pub left_dungeon: bool,
    /// `DungeonUtils.GetDualDungeonBrickSupportCutoffY(data)` — the dual
    /// `num5 = cutoff - num7` arm (`DomeDungeonEntrance.cs:87-90`,
    /// `TowerDungeonEntrance.cs:97-100`); ignored on a classic world.
    pub brick_support_cutoff_y: i32,
    /// `genVars.outerPotentialDungeonBounds.Top` — read by
    /// `GenerateDungeonStairs` (`DungeonUtils.cs:1257`, `:1322-1325`).
    pub outer_top: i32,
}

/// What the entrance leaves for the crawler's feature tail.
pub(crate) struct EntranceOutcome {
    /// `Bounds.CalculateHitbox()` as the half-open `(left, top, right, bottom)`
    /// tuple the feature gates compare against (`DungeonBounds.Contains`).
    pub hitbox: (i32, i32, i32, i32),
    /// `OldManSpawn = SetOldManSpawnAndSpawnOldManIfDefaultDungeon(i, num7, generating)`
    /// (`DomeDungeonEntrance.cs:472`, `TowerDungeonEntrance.cs:492`): `(i, num7)`.
    pub old_man: (i32, i32),
    /// The `DungeonPlatformData` records appended by the entrance body, in
    /// the C# order (tile-loop records first, then the pillar records).
    pub platforms: Vec<DungeonPlatformRecord>,
    /// Every `DungeonWindowBasic`/`DungeonWindowMosaic` `Bounds` hitbox, in
    /// generation order. In the C# each window constructor registers itself in
    /// `dungeonFeatures` and `DungeonWindow.CanGenerateFeatureAt` allows only
    /// `DungeonGlobalWallVariants` (`DungeonWindow.cs:11-18`), so these boxes
    /// veto every other feature pass (`DungeonData.cs:145-156`).
    pub window_bounds: Vec<(i32, i32, i32, i32)>,
    /// Dome's `new Actions.UpdateBounds(data.dungeonBounds)` chain
    /// (`DomeDungeonEntrance.cs:284`): the box the slime chain visited, to be
    /// unioned into the shared `data.dungeonBounds` (`DungeonBounds.UpdateBounds`,
    /// `DungeonBounds.cs:274-292`) before the feature tail.
    pub shared_bounds_rect: Option<(i32, i32, i32, i32)>,
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn tile_mut_at(world: &mut World, x: i32, y: i32) -> &mut Tile {
    let i = world.index(x, y);
    &mut world.tiles[i]
}

fn world_active(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.active())
}

/// `Tile.IsInStyle` pair (`DungeonGenerationStyleData.cs:108-148`) with the
/// C# call-site defaults: `TileIsInStyle(tile.type)` = includeCracked true,
/// includeExtras false; `WallIsInStyle(tile.wall)` = includeWindows false,
/// includeExtras false.
fn tile_is_in_style(style: &EntranceStyle, tile_type: u16) -> bool {
    tile_type == style.brick_tile
}

fn wall_is_in_style(style: &EntranceStyle, wall: u16) -> bool {
    wall == style.brick_wall
}

fn set_wall(world: &mut World, x: i32, y: i32, wall: u16) {
    if let Some(t) = world.tile_mut(x, y) {
        t.wall = wall;
    }
}

/// `Bounds.UpdateBounds(x, y)` (`DungeonBounds.cs:274-292`) — the single-cell
/// grow.
fn update_bounds_cell(bounds: &mut DungeonBounds, x: i32, y: i32) {
    if x < bounds.left() {
        bounds.set_left(x);
    }
    if x > bounds.right() {
        bounds.set_right(x);
    }
    if y < bounds.top() {
        bounds.set_top(y);
    }
    if y > bounds.bottom() {
        bounds.set_bottom(y);
    }
}

fn hitbox_tuple(bounds: &mut DungeonBounds) -> (i32, i32, i32, i32) {
    let hb = bounds.calculate_hitbox();
    (hb.x, hb.y, hb.x + hb.width, hb.y + hb.height)
}

fn grow_cell(acc: &mut Option<(i32, i32, i32, i32)>, x: i32, y: i32) {
    *acc = Some(match *acc {
        None => (x, y, x, y),
        Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x), b.max(y)),
    });
}

/// `DungeonUtils.ChangeTileType` (`DungeonUtils.cs:1613-1626`) with the
/// style's optional tile paint.
fn change_tile_type_paint(t: &mut Tile, kind: u16, reset: bool, paint: Option<u8>) {
    change_tile_type(t, kind, reset);
    if let Some(p) = paint {
        t.set_paint(p);
    }
}

/// `WorldGen.PlaceTile(x, y, 10, mute: true, forced: true, -1, 13)`
/// (`WorldGen.cs:59939-60480`): the inactive-cell pre-arm
/// (`Clear(Tile | TilePaint | Slope)`, `:60070-60073`) then the type-10
/// doorway dispatch through the port's [`place_door`] (`:60440-60480`).
fn place_door_tile(world: &mut World, x: i32, y: i32, r: &mut HallSeed) -> bool {
    if in_world(world, x, y, 0) && world.tile(x, y).is_some_and(|t| !t.active()) {
        let idx = world.index(x, y);
        let cell = &mut world.tiles[idx];
        cell.kind = 0;
        cell.frame_x = 0;
        cell.frame_y = 0;
        cell.set_paint(0);
        cell.flags &= !(FLAG_FULLBRIGHT | FLAG_HALF_BRICK);
        cell.set_slope(0);
    }
    place_door(world, x, y, 13, r)
}

/// `WorldGen.PlaceTile(x, y, 215, mute: true)` (`WorldGen.cs:59939-60600`):
/// the inactive-cell pre-arm plus the `case 215: Place3x2(i, j, 215, 0);
/// SquareTileFrame(i, j)` dispatch (`:60593-60600`).
fn place_tile_215(world: &mut World, x: i32, y: i32) {
    if in_world(world, x, y, 0) && world.tile(x, y).is_some_and(|t| !t.active()) {
        let idx = world.index(x, y);
        let cell = &mut world.tiles[idx];
        cell.kind = 0;
        cell.frame_x = 0;
        cell.frame_y = 0;
        cell.set_paint(0);
        cell.flags &= !(FLAG_FULLBRIGHT | FLAG_HALF_BRICK);
        cell.set_slope(0);
    }
    super::place_helpers::place_3x2(world, x, y, 215, 0);
    crate::edit::square_tile_frame_gen_legacy(world, x, y);
}

/// `WorldGen.PlaceWall(x, y, 245, mute: true)` (`WorldGen.cs:75957-75976`):
/// boundary guard, empty-wall-only write, then `SquareWallFrame(x, y)` whose
/// centre reset roll rides the pass stream (`reframe_walls_area_with_rng`,
/// A06-0016).
fn place_wall_245(world: &mut World, x: i32, y: i32, r: &mut HallSeed) {
    if x <= 1 || y <= 1 || x >= world.width - 2 || y >= world.height - 2 {
        return;
    }
    if world.tile(x, y).is_some_and(|t| t.wall == 0) {
        if let Some(t) = world.tile_mut(x, y) {
            t.wall = 245;
        }
        let _ = crate::framing::reframe_walls_area_with_rng(world, x, y, 1, true, r.inner_mut());
    }
}

// ---------------------------------------------------------------------------
// WorldUtils.Gen: Shapes.Circle + Actions.Clear, Shapes.Slime, Actions chain
// ---------------------------------------------------------------------------

/// `WorldUtils.Gen(origin, new Shapes.Circle(radius, radius), Actions.Chain(new Actions.Clear()))`
/// (`Shapes.cs:9-50`, `Actions.cs:146-153`, `WorldUtils.cs:35-38`).
fn circle_clear(world: &mut World, origin_x: i32, origin_y: i32, h_radius: i32, v_radius: i32) {
    let num = (h_radius + 1) * (h_radius + 1);
    for y in (origin_y - v_radius)..=(origin_y + v_radius) {
        let num2 = (h_radius as f64 / v_radius as f64) * (y - origin_y) as f64;
        let num3 = h_radius.min(((num as f64) - num2 * num2).max(0.0).sqrt() as i32);
        for x in (origin_x - num3)..=(origin_x + num3) {
            if let Some(t) = world.tile_mut(x, y) {
                *t = Tile::default();
            }
        }
    }
}

/// `Shapes.Slime.Perform` (`Shapes.cs:114-143`) — the cell walk in the exact
/// C# order (upper dome from `origin.Y - (int)(radius*yScale)` to `origin.Y`,
/// then the narrow lower half `origin.Y+1 ..= origin.Y + (int)(radius*yScale*0.5) - 1`).
fn slime_cells(
    origin_x: i32,
    origin_y: i32,
    radius: i32,
    x_scale: f64,
    y_scale: f64,
    mut f: impl FnMut(i32, i32),
) {
    let num = radius as f64;
    let num2 = (radius + 1) * (radius + 1);
    let top = origin_y - (num * y_scale) as i32;
    for y in top..=origin_y {
        let num3 = (y - origin_y) as f64 / y_scale;
        let num4 = (num * x_scale).min(x_scale * ((num2 as f64) - num3 * num3).max(0.0).sqrt()) as i32;
        for x in (origin_x - num4)..=(origin_x + num4) {
            f(x, y);
        }
    }
    let bottom = origin_y + (num * y_scale * 0.5) as i32 - 1;
    for y in (origin_y + 1)..=bottom {
        let num5 = (y - origin_y) as f64 * (2.0 / y_scale);
        let num6 = (num * x_scale).min(x_scale * ((num2 as f64) - num5 * num5).max(0.0).sqrt()) as i32;
        for x in (origin_x - num6)..=(origin_x + num6) {
            f(x, y);
        }
    }
}

/// The eight-neighbour ring of `Modifiers.IsTouchingAir(useDiagonals: true)`
/// (`Modifiers.cs:365-389`): `DIRECTIONS = {0,-1, 1,0, -1,0, 0,1, -1,-1, 1,-1, -1,1, 1,1}`.
const TOUCHING_AIR_DIRS: [(i32, i32); 8] = [
    (0, -1),
    (1, 0),
    (-1, 0),
    (0, 1),
    (-1, -1),
    (1, -1),
    (-1, 1),
    (1, 1),
];

// ---------------------------------------------------------------------------
// DungeonPillar (`Features/DungeonPillar.cs:11-226`)
// ---------------------------------------------------------------------------

#[allow(dead_code)] // the solid-top/bottom variants mirror PillarType.cs; no port caller sets them
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PillarType {
    Block,
    BlockActuated,
    BlockActuatedSolidTop,
    BlockActuatedSolidBottom,
    BlockActuatedSolidTopAndBottom,
    Wall,
}

#[derive(Clone, Copy, Debug)]
struct PillarSettings {
    pillar_type: PillarType,
    width: i32,
    height: i32,
    override_paint_tile: i32,
    override_paint_wall: i32,
    crowning_on_top: bool,
    crowning_on_bottom: bool,
    crowning_stops_at_pillar: bool,
    always_place_entire_pillar: bool,
}

impl PillarSettings {
    fn base() -> Self {
        // `DungeonPillarSettings` defaults (`DungeonPillarSettings.cs:3-26`).
        Self {
            pillar_type: PillarType::Block,
            width: 0,
            height: 0,
            override_paint_tile: -1,
            override_paint_wall: -1,
            crowning_on_top: false,
            crowning_on_bottom: false,
            crowning_stops_at_pillar: false,
            always_place_entire_pillar: true,
        }
    }
}

/// `DungeonPillar.Pillar` (`DungeonPillar.cs:28-75`). The pillar's own
/// `Bounds` is not read by any veto (`DungeonPillar.CanGenerateFeatureAt`
/// always returns true, `:23-26`), so only the tile writes are carried.
fn pillar(world: &mut World, i: i32, j: i32, style: &EntranceStyle, s: &PillarSettings) {
    let width = s.width;
    let height = s.height;
    let num = 3;
    let mut top_y = 0;
    for k in 0..width {
        let num2 = i + k - width / 2;
        let mut top_y2 = j;
        let mut bottom_y = j;
        generate_tile_strip_pillar(
            world, s, style, true, &mut top_y2, &mut bottom_y, num2, j, height, false, false,
        );
        if s.crowning_on_top {
            let pillar_height = if s.crowning_stops_at_pillar { num + 1 } else { 0 };
            if k == 0 {
                let mut dummy = top_y;
                generate_tile_strip_pillar(
                    world,
                    s,
                    style,
                    true,
                    &mut top_y,
                    &mut dummy,
                    num2 - 1,
                    top_y2 + num,
                    pillar_height,
                    false,
                    true,
                );
            } else if k == width - 1 {
                let mut dummy = top_y;
                generate_tile_strip_pillar(
                    world,
                    s,
                    style,
                    true,
                    &mut top_y,
                    &mut dummy,
                    num2 + 1,
                    top_y2 + num,
                    pillar_height,
                    false,
                    true,
                );
            }
        }
        if s.crowning_on_bottom {
            let pillar_height2 = if s.crowning_stops_at_pillar { num + 1 } else { 0 };
            if k == 0 {
                let mut dummy = top_y;
                generate_tile_strip_pillar(
                    world,
                    s,
                    style,
                    false,
                    &mut top_y,
                    &mut dummy,
                    num2 - 1,
                    bottom_y - num,
                    pillar_height2,
                    true,
                    false,
                );
            } else if k == width - 1 {
                let mut dummy = top_y;
                generate_tile_strip_pillar(
                    world,
                    s,
                    style,
                    false,
                    &mut top_y,
                    &mut dummy,
                    num2 + 1,
                    bottom_y - num,
                    pillar_height2,
                    true,
                    false,
                );
            }
        }
    }
    let _ = top_y;
}

/// `DungeonPillar.GenerateTileStrip` (`DungeonPillar.cs:77-226`): the
/// pillar-settings strip (height 0 = auto-scan to the first active tile,
/// `AlwaysPlaceEntirePillar` ignores active tiles, `PillarType` selects
/// wall/brick/actuated brick, the two crowning smooth flags call
/// `Tile.SmoothSlope(..., applyToNeighbors: false)`).
#[allow(clippy::too_many_arguments)]
fn generate_tile_strip_pillar(
    world: &mut World,
    s: &PillarSettings,
    style: &EntranceStyle,
    upwards: bool,
    top_y: &mut i32,
    bottom_y: &mut i32,
    place_x: i32,
    place_y: i32,
    pillar_height: i32,
    smooth_top: bool,
    smooth_bottom: bool,
) {
    let num = if s.pillar_type == PillarType::Wall {
        style.brick_wall
    } else {
        style.brick_tile
    };
    let flag = s.pillar_type == PillarType::Wall;
    // `WallPaintColor` is null on the colour style-0 wrapper, so `b` is the
    // style's tile paint for the block arms and `None` for the wall arm.
    let mut b = if flag { None } else { style.tile_paint };
    if flag && s.override_paint_wall >= 0 {
        b = Some(s.override_paint_wall as u8);
    }
    if !flag && s.override_paint_tile >= 0 {
        b = Some(s.override_paint_tile as u8);
    }
    let flag2 = matches!(
        s.pillar_type,
        PillarType::BlockActuatedSolidTop | PillarType::BlockActuatedSolidTopAndBottom
    );
    let flag3 = matches!(
        s.pillar_type,
        PillarType::BlockActuatedSolidBottom | PillarType::BlockActuatedSolidTopAndBottom
    );
    let flag4 = matches!(
        s.pillar_type,
        PillarType::BlockActuated
            | PillarType::BlockActuatedSolidTop
            | PillarType::BlockActuatedSolidBottom
            | PillarType::BlockActuatedSolidTopAndBottom
    );
    let mut num2 = pillar_height;
    let mut place_y = place_y;
    if num2 == 0 {
        let mut i = 0;
        if upwards {
            while i > -100
                && in_world(world, place_x, place_y + i, 10)
                && !world_active(world, place_x, place_y + i)
            {
                i -= 1;
            }
            num2 = -i;
        } else {
            while i < 100
                && in_world(world, place_x, place_y + i, 10)
                && !world_active(world, place_x, place_y + i)
            {
                i += 1;
            }
            num2 = i;
            place_y += num2 - 1;
        }
    }
    *top_y = place_y;
    *bottom_y = place_y;
    if num2 == 0 {
        return;
    }
    let num3 = -num2 + 1;
    let num4 = 0;
    if upwards {
        for j in num3..=num4 {
            let num5 = place_y + j;
            if num5 <= 10 {
                break;
            }
            if !s.always_place_entire_pillar && world_active(world, place_x, num5) {
                break;
            }
            if flag {
                if let Some(t) = world.tile_mut(place_x, num5) {
                    t.wall = num;
                }
            } else {
                {
                    let Some(t) = world.tile_mut(place_x, num5) else {
                        continue;
                    };
                    t.clear_tile();
                    t.flags |= FLAG_ACTIVE;
                    t.kind = num;
                    if let Some(p) = b {
                        if p >= 0 {
                            t.set_paint(p);
                        }
                    }
                }
                if ((j == num3) && smooth_top) || ((j == num4) && smooth_bottom) {
                    super::biomes::tile_smooth_slope_one(world, place_x, num5);
                }
                if (!flag2 || j >= num3 + 2) && (!flag3 || j <= num4 - 2) && flag4 {
                    if let Some(t) = world.tile_mut(place_x, num5) {
                        t.flags |= FLAG_INACTIVE;
                    }
                }
            }
            if num5 < *top_y {
                *top_y = num5;
            }
            if num5 > *bottom_y {
                *bottom_y = num5;
            }
        }
        return;
    }
    for num6 in (num3..=num4).rev() {
        let num7 = place_y + num6;
        if num7 >= world.height - 10 {
            break;
        }
        if !s.always_place_entire_pillar && world_active(world, place_x, num7) {
            break;
        }
        if flag {
            if let Some(t) = world.tile_mut(place_x, num7) {
                t.wall = num;
            }
        } else {
            {
                let Some(t) = world.tile_mut(place_x, num7) else {
                    continue;
                };
                t.clear_tile();
                t.flags |= FLAG_ACTIVE;
                t.kind = num;
                if let Some(p) = b {
                    if p >= 0 {
                        t.set_paint(p);
                    }
                }
            }
            if ((num6 == num3) && smooth_top) || ((num6 == num4) && smooth_bottom) {
                super::biomes::tile_smooth_slope_one(world, place_x, num7);
            }
            if (!flag2 || num6 >= num3 + 2) && (!flag3 || num6 <= num4 - 2) && flag4 {
                if let Some(t) = world.tile_mut(place_x, num7) {
                    t.flags |= FLAG_INACTIVE;
                }
            }
        }
        if num7 < *top_y {
            *top_y = num7;
        }
        if num7 > *bottom_y {
            *bottom_y = num7;
        }
    }
}

// ---------------------------------------------------------------------------
// DungeonUtils.GenerateBottomWedge + private GenerateTileStrip (:430-530)
// ---------------------------------------------------------------------------

/// `DungeonUtils.GenerateTileStrip` (`DungeonUtils.cs:451-530`): the
/// free-function strip used by `GenerateBottomWedge` (the `pillarHeight == -1`
/// auto-scan arm is kept for completeness; the wedge always passes a positive
/// height).
#[allow(clippy::too_many_arguments)]
fn generate_tile_strip_dungeon(
    world: &mut World,
    upwards: bool,
    top_y: &mut i32,
    bottom_y: &mut i32,
    place_x: i32,
    place_y: i32,
    pillar_height: i32,
    pillar_type: u16,
    wall: bool,
    actuated: bool,
    paint: Option<i32>,
    smooth_top: bool,
    smooth_bottom: bool,
    solid_top: bool,
) {
    *top_y = place_y;
    *bottom_y = place_y;
    let mut num = pillar_height;
    if num == -1 {
        let mut i = 0;
        if upwards {
            while i > -100
                && in_world(world, place_x, place_y + i, 10)
                && !world_active(world, place_x, place_y + i)
            {
                i -= 1;
            }
            num = -i;
        } else {
            while i < 100
                && in_world(world, place_x, place_y + i, 10)
                && !world_active(world, place_x, place_y + i)
            {
                i += 1;
            }
            num = i;
        }
    }
    if num == 0 {
        return;
    }
    let mut num2 = -num + 1;
    let mut num3 = 0;
    if !upwards {
        num2 = 0;
        num3 = num - 1;
    }
    for j in num2..=num3 {
        let num4 = place_y + j;
        if !in_world(world, place_x, num4, 10) {
            continue;
        }
        if wall {
            if let Some(t) = world.tile_mut(place_x, num4) {
                t.wall = pillar_type;
            }
        } else {
            {
                let Some(t) = world.tile_mut(place_x, num4) else {
                    continue;
                };
                t.clear_tile();
                t.flags |= FLAG_ACTIVE;
                t.kind = pillar_type;
                if let Some(p) = paint {
                    if p >= 0 {
                        t.set_paint(p as u8);
                    }
                }
            }
            if ((j == num2) && smooth_top) || ((j == num3) && smooth_bottom) {
                super::biomes::tile_smooth_slope_one(world, place_x, num4);
            }
            if (!solid_top || j >= num2 + 2) && actuated {
                if let Some(t) = world.tile_mut(place_x, num4) {
                    t.flags |= FLAG_INACTIVE;
                }
            }
        }
        if num4 < *top_y {
            *top_y = num4;
        }
        if num4 > *bottom_y {
            *bottom_y = num4;
        }
    }
}

/// `DungeonUtils.GenerateBottomWedge` (`DungeonUtils.cs:430-449`): the
/// `crowningBottom` bump (+2 width), the column strips, then the
/// `Tile.SmoothSlope(placeX, placeY + num, applyToNeighbors: false)` tail
/// (the C# smooths at `placeX`, not per-column — kept verbatim).
#[allow(clippy::too_many_arguments)]
fn generate_bottom_wedge(
    world: &mut World,
    place_x: i32,
    place_y: i32,
    pillar_width: i32,
    pillar_type: u16,
    left: bool,
    wall: bool,
    actuated: bool,
    crowning_bottom: bool,
    paint: Option<i32>,
) {
    let mut pillar_width = pillar_width;
    if crowning_bottom {
        pillar_width += 2;
    }
    let mut top_y = 0;
    for i in 0..=pillar_width {
        let place_x2 = place_x + i - pillar_width / 2;
        let pillar_height = if left {
            i + 1
        } else {
            pillar_width - (i - 1)
        };
        let mut dummy = top_y;
        generate_tile_strip_dungeon(
            world,
            false,
            &mut top_y,
            &mut dummy,
            place_x2,
            place_y,
            pillar_height,
            pillar_type,
            wall,
            actuated,
            paint,
            false,
            false,
            false,
        );
    }
    for j in 0..=pillar_width {
        let num = if left {
            j + 1
        } else {
            pillar_width - (j - 1)
        };
        super::biomes::tile_smooth_slope_one(world, place_x, place_y + num);
    }
}

/// `TowerEntrance_OuterPillar` (`TowerDungeonEntrance.cs:554-583`): the 7x3
/// cap pillar + the 5x7 shaft pillar, the 3x2 tile-215 cap at
/// `pillarY - 11` and the 245 fence walls (`.wall == 0` only, PlaceWall).
fn tower_outer_pillar(
    world: &mut World,
    r: &mut HallSeed,
    style: &EntranceStyle,
    pillar_x: i32,
    pillar_y: i32,
) {
    let mut s = PillarSettings::base();
    s.pillar_type = PillarType::Block;
    s.width = 7;
    s.height = 3;
    pillar(world, pillar_x, pillar_y - 1, style, &s);
    s.width = 5;
    s.height = 7;
    pillar(world, pillar_x, pillar_y - 4, style, &s);
    if pillar_y - 11 >= 10 {
        place_tile_215(world, pillar_x, pillar_y - 11);
    }
    for i in 0..5 {
        place_wall_245(world, pillar_x - 2 + i, pillar_y - 11, r);
    }
    if pillar_y - 12 >= 10 {
        place_wall_245(world, pillar_x - 2, pillar_y - 12, r);
        place_wall_245(world, pillar_x + 2, pillar_y - 12, r);
    }
    if pillar_y - 10 >= 10 {
        place_wall_245(world, pillar_x - 2, pillar_y - 10, r);
        place_wall_245(world, pillar_x + 2, pillar_y - 10, r);
    }
}

/// `TowerEntrance_LineOfFence` (`TowerDungeonEntrance.cs:539-552`): the
/// `y <= 10` guard, then a 245 wall on every cell of `leftX..=rightX` when
/// both ends sit 10 tiles inside the world (PlaceWall writes empty walls only).
fn tower_line_of_fence(world: &mut World, r: &mut HallSeed, left_x: i32, right_x: i32, y: i32) {
    if y <= 10 {
        return;
    }
    for x in left_x..=right_x {
        if left_x >= 10 && right_x <= world.width - 10 {
            place_wall_245(world, x, y, r);
        }
    }
}

// ---------------------------------------------------------------------------
// DungeonWindowBasic / DungeonWindowMosaic (`Features/DungeonWindow*.cs`)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum WindowType {
    RegularWindows,
    SkeletronMosaic,
    MoonLordMosaic,
}

/// `DungeonGenerationStyleData.GetWindowPlatformStyle` (`DungeonGenerationStyleData.cs:160-168`):
/// `WindowPlatformItemTypes` has one entry for the colour style-0 wrapper, so
/// the call draws `genRand.Next(1)` on the pass stream and resolves the item
/// through `ItemID.Sets.DerivedPlacementDetails[item].tileStyle` (`placeStyle`:
/// BlueBrickPlatform 1384 → 6, PinkBrickPlatform 1385 → 7,
/// GreenBrickPlatform 1386 → 8; `ItemID.cs:4312-4316`, `:1437-1441`).
fn window_platform_style(items: &[i32], r: &mut HallSeed) -> i32 {
    if items.is_empty() {
        return -1;
    }
    let item = items[r.next(items.len() as u32) as usize];
    match item {
        1384 => 6,
        1385 => 7,
        1386 => 8,
        _ => -1,
    }
}

#[derive(Clone, Copy, Debug)]
struct BasicWindowSettings {
    width: i32,
    height: i32,
    closed: bool,
    override_glass_type: i32,
    /// Unused by the port's 12-byte `Tile` (no wall paint field); kept so the
    /// C# sequence (`-1` default, `26` on the Skeletron arm) is visible.
    override_glass_paint: i32,
}

#[derive(Clone, Copy, Debug)]
struct MosaicWindowSettings {
    closed: bool,
    mosaic_type: WindowType,
    override_glass_type: i32,
    override_glass_paint: i32,
}

/// `DungeonWindowBasic.Window_ValidWindowSpot` (`DungeonWindowBasic.cs:111-122`).
fn window_valid_spot(x: i32, y: i32, width: i32, height: i32) -> bool {
    if x < 0 || y < 0 || x >= width || y >= height {
        return false;
    }
    if y == 0 && (x == 0 || x == width - 1) {
        return false;
    }
    true
}

/// `DungeonWindowBasic.Window` (`DungeonWindowBasic.cs:25-109`): returns the
/// `Bounds.CalculateHitbox()` half-open tuple. The window's `wallColor(...)`
/// writes are wall paints the port's `Tile` does not store (classic style-0
/// has `WallPaintColor = null`).
fn window_basic(
    world: &mut World,
    r: &mut HallSeed,
    style: &EntranceStyle,
    s: &BasicWindowSettings,
    place_x: i32,
    place_y: i32,
) -> (i32, i32, i32, i32) {
    let width = s.width;
    let height = s.height;
    let mut wall = if s.closed {
        style.window_closed_glass_wall
    } else {
        style.window_glass_wall
    };
    let window_edge_wall_type = style.window_edge_wall;
    let num = window_platform_style(style.window_platform_items, r);
    if s.override_glass_type > 0 {
        wall = s.override_glass_type as u16;
    }
    // The `wallColor(override_glass_paint > 0 ? override_glass_paint : 0)`
    // arm writes a wall paint the port's Tile does not carry (always 0 on the
    // classic style-0 wrapper); read the field so the C# sequence stays wired.
    let _ = s.override_glass_paint;
    // `OverridePlatformStyle` stays at its -1 default on every port caller.
    let mut bounds = DungeonBounds::new(world.width, world.height);
    bounds.set_bounds(place_x, place_y, place_x, place_y);
    for i in 0..width {
        let num2 = place_x + i - width / 2;
        for j in 0..height {
            if !window_valid_spot(i, j, width, height) {
                continue;
            }
            let num3 = place_y + j - height / 2;
            if i == width / 2 || j == height / 2 {
                set_wall(world, num2, num3, window_edge_wall_type);
            } else {
                set_wall(world, num2, num3, wall);
            }
            update_bounds_cell(&mut bounds, num2, num3);
            if !window_valid_spot(i - 1, j, width, height) {
                set_wall(world, num2 - 1, num3, window_edge_wall_type);
                update_bounds_cell(&mut bounds, num2 - 1, num3);
            }
            if !window_valid_spot(i + 1, j, width, height) {
                set_wall(world, num2 + 1, num3, window_edge_wall_type);
                update_bounds_cell(&mut bounds, num2 + 1, num3);
            }
            if !window_valid_spot(i, j - 1, width, height) {
                set_wall(world, num2, num3 - 1, window_edge_wall_type);
                update_bounds_cell(&mut bounds, num2, num3 - 1);
            }
            if !window_valid_spot(i, j + 1, width, height) {
                set_wall(world, num2, num3 + 1, window_edge_wall_type);
                update_bounds_cell(&mut bounds, num2, num3 + 1);
                if num > -1 {
                    if let Some(t) = world.tile_mut(num2, num3 + 1) {
                        t.flags |= FLAG_ACTIVE;
                        t.kind = 19;
                        t.clear_slope();
                        t.frame_y = (num * 18) as i16;
                        t.set_paint(0);
                    }
                    crate::edit::tile_frame_gen_legacy(world, num2, num3 + 1);
                }
            }
        }
    }
    hitbox_tuple(&mut bounds)
}

/// `DungeonWindowMosaic.Window` (`DungeonWindowMosaic.cs:24-47`): the 2x2
/// seed bounds (bumped to x+1/y+1 by `SetBounds`), the chosen mosaic body,
/// then `Bounds.CalculateHitbox()`.
fn window_mosaic(
    world: &mut World,
    style: &EntranceStyle,
    s: &MosaicWindowSettings,
    place_x: i32,
    place_y: i32,
) -> (i32, i32, i32, i32) {
    let mut glass_wall_type = if s.closed {
        style.window_closed_glass_wall
    } else {
        style.window_glass_wall
    };
    let window_edge_wall_type = style.window_edge_wall;
    if s.override_glass_type > 0 {
        glass_wall_type = s.override_glass_type as u16;
    }
    let mut bounds = DungeonBounds::new(world.width, world.height);
    bounds.set_bounds(place_x, place_y, place_x + 1, place_y + 1);
    let paint: u8 = if s.override_glass_paint > 0 {
        s.override_glass_paint as u8
    } else {
        0
    };
    match s.mosaic_type {
        WindowType::SkeletronMosaic => {
            window_skeletron(world, place_x, place_y, glass_wall_type, window_edge_wall_type, paint)
        }
        WindowType::MoonLordMosaic => window_moonlord(
            world,
            &mut bounds,
            place_x,
            place_y,
            glass_wall_type,
            window_edge_wall_type,
            paint,
        ),
        WindowType::RegularWindows => {}
    }
    hitbox_tuple(&mut bounds)
}

fn skeletron_valid_skull_spot(x: i32, y: i32, width: i32, height: i32) -> bool {
    if x < 0 || y < 0 || x >= width || y >= height {
        return false;
    }
    if y == 0 && (x <= 5 || x >= width - 6) {
        return false;
    }
    if y == 1 && (x <= 3 || x >= width - 4) {
        return false;
    }
    if y == 2 && (x <= 1 || x >= width - 2) {
        return false;
    }
    if y == 3 && (x == 0 || x >= width - 1) {
        return false;
    }
    if (x == 0 && y >= height - 2)
        || (x <= 1 && y == height - 1)
        || (x == width - 1 && y >= height - 2)
        || (x >= width - 2 && y == height - 1)
    {
        return false;
    }
    true
}

/// `DungeonWindowMosaic.Skeletron_ValidJawSpot` (`DungeonWindowMosaic.cs:275-298`):
/// reads the CURRENT wall of the tile first (later cells see earlier writes).
#[allow(clippy::too_many_arguments)]
fn skeletron_valid_jaw_spot(
    world: &World,
    tile_x: i32,
    tile_y: i32,
    glass_wall_type: u16,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> bool {
    if world.tile(tile_x, tile_y).map_or(0, |t| t.wall) == glass_wall_type {
        return true;
    }
    if x < 0 || y < 0 || x >= width || y >= height {
        return false;
    }
    if y == height - 1 && (x <= 2 || x >= width - 3) {
        return false;
    }
    if y == height - 2 && (x <= 1 || x >= width - 2) {
        return false;
    }
    if y == height - 3 && (x == 0 || x == width - 1) {
        return false;
    }
    true
}

/// `DungeonWindowMosaic.Window_Skeletron` (`DungeonWindowMosaic.cs:49-244`):
/// the 17x15 skull, the 11x7 jaw, then the outline / cheek / teeth / nasal
/// edge pass. Never touches `Bounds` (only `Window_MoonLord` does).
fn window_skeletron(
    world: &mut World,
    place_x: i32,
    place_y: i32,
    glass_wall_type: u16,
    edge_wall_type: u16,
    _paint: u8,
) {
    let point_x = place_x;
    let point_y = place_y;
    let num = 17;
    let num2 = num / 2;
    let num3 = 15;
    let num4 = num3 / 2;
    let num5 = 11;
    let num6 = num5 / 2;
    let num7 = 7;
    let num8 = num7 / 2;
    for i in 0..num {
        let num9 = point_x + i - num2;
        for j in 0..num3 {
            if skeletron_valid_skull_spot(i, j, num, num3) {
                let num10 = point_y + j - num4;
                set_wall(world, num9, num10, glass_wall_type);
                if !skeletron_valid_skull_spot(i - 1, j, num, num3) {
                    set_wall(world, num9 - 1, num10, edge_wall_type);
                }
                if !skeletron_valid_skull_spot(i + 1, j, num, num3) {
                    set_wall(world, num9 + 1, num10, edge_wall_type);
                }
                if !skeletron_valid_skull_spot(i, j - 1, num, num3) {
                    set_wall(world, num9, num10 - 1, edge_wall_type);
                }
                if j < num3 - 1 && !skeletron_valid_skull_spot(i, j + 1, num, num3) {
                    set_wall(world, num9, num10 + 1, edge_wall_type);
                }
            }
        }
    }
    for k in 0..num5 {
        let num11 = point_x + k - num6;
        for l in 0..num7 {
            let num12 = point_y + l + num4 + num8 - 2;
            if skeletron_valid_jaw_spot(world, num11, num12, glass_wall_type, k, l, num5, num7) {
                set_wall(world, num11, num12, glass_wall_type);
                if !skeletron_valid_jaw_spot(
                    world,
                    num11 - 1,
                    num12,
                    glass_wall_type,
                    k - 1,
                    l,
                    num5,
                    num7,
                ) {
                    set_wall(world, num11 - 1, num12, edge_wall_type);
                }
                if !skeletron_valid_jaw_spot(
                    world,
                    num11 + 1,
                    num12,
                    glass_wall_type,
                    k + 1,
                    l,
                    num5,
                    num7,
                ) {
                    set_wall(world, num11 + 1, num12, edge_wall_type);
                }
                if !skeletron_valid_jaw_spot(
                    world,
                    num11,
                    num12 - 1,
                    glass_wall_type,
                    k,
                    l - 1,
                    num5,
                    num7,
                ) {
                    set_wall(world, num11, num12 - 1, edge_wall_type);
                }
                if !skeletron_valid_jaw_spot(
                    world,
                    num11,
                    num12 + 1,
                    glass_wall_type,
                    k,
                    l + 1,
                    num5,
                    num7,
                ) {
                    set_wall(world, num11, num12 + 1, edge_wall_type);
                }
            }
        }
    }
    let point2_x = point_x - num2;
    let point2_y = point_y + num4 - 2;
    for m in 0..num {
        let num13 = point2_x + m;
        if (2..=5).contains(&m) {
            let num14 = m - 2;
            for n in 0..6 {
                if (num14 != 3 || n > 1)
                    && (num14 != 2 || n != 0)
                    && (num14 != 1 || n != 5)
                    && (num14 != 0 || n < 4)
                {
                    set_wall(world, num13, point_y + n - 1, edge_wall_type);
                }
            }
        }
        if (11..=14).contains(&m) {
            let num15 = m - 11;
            for num16 in 0..6 {
                if (num15 != 0 || num16 > 1)
                    && (num15 != 1 || num16 != 0)
                    && (num15 != 2 || num16 != 5)
                    && (num15 != 3 || num16 < 4)
                {
                    set_wall(world, num13, point_y + num16 - 1, edge_wall_type);
                }
            }
        }
        if (7..=9).contains(&m) {
            let num17 = m - 7;
            for num18 in 0..4 {
                if ((num17 != 0 && num17 != 2) || num18 != 0) && (num17 != 1 || num18 != 3) {
                    set_wall(world, num13, point_y + num18 + 3, edge_wall_type);
                }
            }
        }
        let mut num19 = point2_y + 1;
        match m {
            2 | 3 => num19 += 1,
            4 | 5 | 6 => num19 += 2,
            7 | 8 | 9 => num19 += 3,
            10 | 11 | 12 => num19 += 2,
            13 | 14 => num19 += 1,
            _ => {}
        }
        set_wall(world, num13, num19, edge_wall_type);
        if m == 0 || m == num - 1 {
            set_wall(world, num13, num19 - 1, edge_wall_type);
            set_wall(world, num13, num19 + 1, edge_wall_type);
        }
        if m == 4 || m == 6 || m == 8 || m == 10 || m == 12 {
            for num20 in 0..4 {
                set_wall(world, num13, num19 + num20, edge_wall_type);
            }
        }
        if (5..=11).contains(&m) {
            let mut num21 = point2_y + 7;
            if (7..=9).contains(&m) {
                num21 += 1;
            }
            set_wall(world, num13, num21, edge_wall_type);
        }
    }
}

/// `DungeonWindowMosaic.MoonLord_ValidSideEyeSpot` (`DungeonWindowMosaic.cs:451-474`).
fn moonlord_valid_side_eye_spot(x: i32, y: i32, left_eye: bool, width: i32, height: i32) -> bool {
    if x < 0 || y < 0 || x >= width || y >= height {
        return false;
    }
    if left_eye && ((x <= 1 && y == height - 1) || (x == width - 1 && y <= 1)) {
        return false;
    }
    if left_eye && ((x == 0 && y >= height - 2) || (x >= width - 2 && y == 0)) {
        return false;
    }
    if !left_eye && ((x <= 1 && y == 0) || (x >= width - 2 && y == height - 1)) {
        return false;
    }
    if !left_eye && ((x == 0 && y <= 1) || (x == width - 1 && y >= height - 2)) {
        return false;
    }
    true
}

/// `DungeonWindowMosaic.MoonLord_ValidMidEyeSpot` (`DungeonWindowMosaic.cs:476-495`).
fn moonlord_valid_mid_eye_spot(x: i32, y: i32, width: i32, height: i32) -> bool {
    if x < 0 || y < 0 || x >= width || y >= height {
        return false;
    }
    if (y == 1 && (x == 0 || x == width - 1))
        || (y == height - 2 && (x == 0 || x == width - 1))
    {
        return false;
    }
    if y == 0 && ((x >= 0 && x <= 1) || (x >= width - 2 && x <= width - 1)) {
        return false;
    }
    if y == height - 1 && ((x >= 0 && x <= 1) || (x >= width - 2 && x <= width - 1)) {
        return false;
    }
    true
}

/// `DungeonWindowMosaic.Window_MoonLord` (`DungeonWindowMosaic.cs:300-449`):
/// two side eyes (8x7 + the 7x6 inner layer) and the 7x8 mid eye; every cell
/// writes `Bounds.UpdateBounds(...)` (`:321-354`, `:366-399`, `:412-445`) so
/// the window's veto box covers the whole eye cluster.
fn window_moonlord(
    world: &mut World,
    bounds: &mut DungeonBounds,
    place_x: i32,
    place_y: i32,
    glass_wall_type: u16,
    edge_wall_type: u16,
    _paint: u8,
) {
    let num = 8;
    let num2 = num - 1;
    let num3 = 7;
    let num4 = num3 - 1;
    let num5 = 7;
    let num6 = num5 + 1;
    let num7 = 9;
    let point_x = place_x;
    let point_y = place_y;
    for i in 0..2 {
        let flag = i == 0;
        for j in 0..num {
            for k in 0..num2 {
                if moonlord_valid_side_eye_spot(j, k, flag, num, num2) {
                    let num8 = point_x + j + if flag { -num7 - 1 } else { num7 - num + 2 };
                    let num9 = point_y + k + num2 - 2;
                    update_bounds_cell(bounds, num8, num9);
                    set_wall(world, num8, num9, glass_wall_type);
                    if !moonlord_valid_side_eye_spot(j - 1, k, flag, num, num2) {
                        update_bounds_cell(bounds, num8 - 1, num9);
                        set_wall(world, num8 - 1, num9, edge_wall_type);
                    }
                    if !moonlord_valid_side_eye_spot(j + 1, k, flag, num, num2) {
                        update_bounds_cell(bounds, num8 + 1, num9);
                        set_wall(world, num8 + 1, num9, edge_wall_type);
                    }
                    if !moonlord_valid_side_eye_spot(j, k - 1, flag, num, num2) {
                        update_bounds_cell(bounds, num8, num9 - 1);
                        set_wall(world, num8, num9 - 1, edge_wall_type);
                    }
                    if !moonlord_valid_side_eye_spot(j, k + 1, flag, num, num2) {
                        update_bounds_cell(bounds, num8, num9 + 1);
                        set_wall(world, num8, num9 + 1, edge_wall_type);
                    }
                }
            }
        }
        for l in 0..num3 {
            for m in 0..num4 {
                if moonlord_valid_side_eye_spot(l, m, flag, num3, num4) {
                    let num10 = point_x + l + if flag { -num7 + 1 } else { num7 - num3 };
                    let num11 = point_y + m - num4 + 2;
                    update_bounds_cell(bounds, num10 - 1, num11);
                    set_wall(world, num10, num11, glass_wall_type);
                    if !moonlord_valid_side_eye_spot(l - 1, m, flag, num3, num4) {
                        update_bounds_cell(bounds, num10 - 1, num11);
                        set_wall(world, num10 - 1, num11, edge_wall_type);
                    }
                    if !moonlord_valid_side_eye_spot(l + 1, m, flag, num3, num4) {
                        update_bounds_cell(bounds, num10 + 1, num11);
                        set_wall(world, num10 + 1, num11, edge_wall_type);
                    }
                    if !moonlord_valid_side_eye_spot(l, m - 1, flag, num3, num4) {
                        update_bounds_cell(bounds, num10, num11 - 1);
                        set_wall(world, num10, num11 - 1, edge_wall_type);
                    }
                    if !moonlord_valid_side_eye_spot(l, m + 1, flag, num3, num4) {
                        update_bounds_cell(bounds, num10, num11 + 1);
                        set_wall(world, num10, num11 + 1, edge_wall_type);
                    }
                }
            }
        }
    }
    for n in 0..num5 {
        for num12 in 0..num6 {
            if moonlord_valid_mid_eye_spot(n, num12, num5, num6) {
                let num13 = point_x + n - num5 / 2;
                let num14 = point_y + num12 - num4 - num6;
                update_bounds_cell(bounds, num13, num14);
                set_wall(world, num13, num14, glass_wall_type);
                if !moonlord_valid_mid_eye_spot(n - 1, num12, num5, num6) {
                    update_bounds_cell(bounds, num13 - 1, num14);
                    set_wall(world, num13 - 1, num14, edge_wall_type);
                }
                if !moonlord_valid_mid_eye_spot(n + 1, num12, num5, num6) {
                    update_bounds_cell(bounds, num13 + 1, num14);
                    set_wall(world, num13 + 1, num14, edge_wall_type);
                }
                if !moonlord_valid_mid_eye_spot(n, num12 - 1, num5, num6) {
                    update_bounds_cell(bounds, num13, num14 - 1);
                    set_wall(world, num13, num14 - 1, edge_wall_type);
                }
                if !moonlord_valid_mid_eye_spot(n, num12 + 1, num5, num6) {
                    update_bounds_cell(bounds, num13, num14 + 1);
                    set_wall(world, num13, num14 + 1, edge_wall_type);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Doors, stairs, tree-on-pillar (Dome/Tower helpers)
// ---------------------------------------------------------------------------

/// `DomeEntrance_Door` (`DomeDungeonEntrance.cs:485-515`) ===
/// `TowerEntrance_Door` (`TowerDungeonEntrance.cs:507-537`): the per-side
/// doorway carve (wall clear on the outward half when not buried, `ClearTile`
/// on rows `-2..=0`) and the two `WorldGen.PlaceTile(x, y, 10, mute: true,
/// forced: true, -1, 13)` doorways.
#[allow(clippy::too_many_arguments)]
fn entrance_door(
    world: &mut World,
    r: &mut HallSeed,
    i: i32,
    entrance_floor: i32,
    outer_size: i32,
    inner_size: i32,
    left_dungeon_door: bool,
    buried: bool,
) {
    let mut num = if left_dungeon_door {
        inner_size - 1
    } else {
        -outer_size - 2
    };
    let mut num2 = if left_dungeon_door {
        outer_size + 2
    } else {
        -inner_size + 1
    };
    if buried {
        if !left_dungeon_door {
            num += 2;
        }
        if left_dungeon_door {
            num2 -= 2;
        }
    }
    let point_x = i
        + if left_dungeon_door {
            outer_size - 1
        } else {
            -outer_size + 1
        };
    let point2_x = i
        + if left_dungeon_door {
            inner_size + 1
        } else {
            -inner_size - 1
        };
    for j in num..=num2 {
        for k in -3..=1 {
            let x = j + i;
            let y = k + entrance_floor;
            let Some(tile) = world.tile_mut(x, y) else {
                continue;
            };
            if !buried
                && ((left_dungeon_door && x >= point_x) || (!left_dungeon_door && x <= point_x))
            {
                tile.wall = 0;
            }
            if (-2..=0).contains(&k) {
                tile.clear_tile();
            }
        }
    }
    place_door_tile(world, point_x, entrance_floor, r);
    place_door_tile(world, point2_x, entrance_floor, r);
}

/// `DungeonUtils.GenerateDungeonStairs_CanPlaceTile` (`DungeonUtils.cs:1320-1339`).
fn stairs_can_place_tile(world: &World, x: i32, y: i32, outer_top: i32) -> bool {
    if y >= outer_top - 5 {
        return false;
    }
    let Some(tile) = world.tile(x, y) else {
        return true;
    };
    if tile.active() {
        if !crate::edit::can_kill_tile(world, x, y, |_, _| false) {
            return false;
        }
        if crate::tileobject::frame_important(tile.kind) {
            return false;
        }
    }
    true
}

/// `DungeonUtils.GenerateDungeonStairs` (`DungeonUtils.cs:1223-1318`): the
/// two-pass staircase wedge — pass 1 finds the lowest valid row (no writes),
/// pass 2 fills and clears the liquids 3 cells above each cell.
///
/// Deviation: the `data.genVars.dungeonGenerationStyles` wall loop
/// (`:1273-1281`) collapses to the style-0 wrapper's brick wall on a classic
/// world; a dual-dungeon quad's other style walls are not consulted here.
#[allow(clippy::too_many_arguments)]
fn generate_dungeon_stairs(
    world: &mut World,
    i: i32,
    j: i32,
    direction: i32,
    style: &EntranceStyle,
    depth: i32,
    outer_top: i32,
) {
    if !in_world(world, i, j, 20) {
        return;
    }
    let brick_tile_type = style.brick_tile;
    let brick_wall_type = style.brick_wall;
    let mut num = depth;
    let mut num2 = depth;
    let num3 = if direction == 1 { 1 } else { -1 };
    let mut num4 = 0;
    let mut k = i;
    while if direction == 1 {
        k < i + num2
    } else {
        k > i - num2
    } {
        num4 += 1;
        for l in (j + num4)..(j + num) {
            if in_world(world, k, l, 10)
                && !stairs_can_place_tile(world, k, l + 5, outer_top)
                && num > l
            {
                num = l;
                break;
            }
        }
        k += num3;
    }
    num2 = num;
    let depth_final = num;
    num4 = 0;
    let mut m = i;
    while if direction == 1 {
        m < i + num2
    } else {
        m > i - num2
    } {
        num4 += 1;
        for n in (j + num4)..(j + depth_final) {
            if !in_world(world, m, n, 10) || n >= outer_top - 5 {
                continue;
            }
            if let Some(tile) = world.tile_mut(m, n) {
                tile.liquid = 0;
            }
            for d in 1..=3 {
                if let Some(tile) = world.tile_mut(m, n - d) {
                    tile.liquid = 0;
                }
            }
            if !stairs_can_place_tile(world, m, n, outer_top) {
                continue;
            }
            let tile_wall = world.tile(m, n).map_or(0, |t| t.wall);
            // `data.genVars.dungeonStyle.WallIsInStyle(tile.wall)` (classic:
            // the single style-0 wrapper, `includeWindows=false`).
            let flag = tile_wall == style.brick_wall;
            if flag {
                if let Some(tile) = world.tile_mut(m, n) {
                    if tile.active() {
                        tile.flags |= FLAG_ACTIVE;
                        tile.kind = brick_tile_type;
                        tile.clear_slope();
                        if let Some(p) = style.tile_paint {
                            tile.set_paint(p);
                        }
                    }
                    tile.wall = brick_wall_type;
                }
                continue;
            }
            if let Some(tile) = world.tile_mut(m, n) {
                tile.flags |= FLAG_ACTIVE;
                tile.kind = brick_tile_type;
                tile.clear_slope();
                if let Some(p) = style.tile_paint {
                    tile.set_paint(p);
                }
                if n != j + num4 {
                    tile.wall = brick_wall_type;
                }
            }
        }
        m += num3;
    }
}

/// `DomeDungeonEntrance.DomeEntrance_TreeOnPillar` (`DomeDungeonEntrance.cs:517-564`):
/// the 5x4 dirt/grass patch around the pillar top, the per-row
/// `er.Next(2)/Next(3)/Next(4)` draws on the entrance's own stream, then
/// `WorldGen.TryGrowingTreeByType(5|323, pillarX, pillarY, 0, ignoreWalls: true)`
/// on the PASS stream (`WorldGen.genRand`).
///
/// (`TowerEntrance_TreeOnPillar` (`TowerDungeonEntrance.cs:585-617`) is
/// defined in the C# but never called by `TowerEntrance`; not ported.)
#[allow(clippy::too_many_arguments)]
fn tree_on_pillar(
    world: &mut World,
    er: &mut HallSeed,
    r: &mut HallSeed,
    style: &EntranceStyle,
    surface_is_desert: bool,
    pillar_x: i32,
    pillar_y: i32,
) {
    if !in_world(world, pillar_x, pillar_y, 5)
        || world
            .tile(pillar_x, pillar_y - 1)
            .is_some_and(|t| t.active())
    {
        return;
    }
    let num: u16 = if surface_is_desert { 53 } else { 0 };
    let num2: i32 = if surface_is_desert { -1 } else { 2 };
    let num3 = 5;
    let num4 = num3 / 2;
    for i in 0..num3 {
        let num5 = pillar_x + i - num4;
        for j in 0..=3 {
            let num6 = pillar_y + j;
            let Some(wall) = world.tile(num5, num6).map(|t| t.wall) else {
                continue;
            };
            if wall != style.brick_wall {
                if let Some(tile) = world.tile_mut(num5, num6) {
                    tile.wall = 0;
                }
            }
            if (j != 1 || er.next(2) != 0)
                && (j != 2 || er.next(3) == 0)
                && (j != 3 || er.next(4) == 0)
            {
                let new_type = if num2 > -1 && crate::spread::tile_is_exposed_to_air(world, num5, num6)
                {
                    num2 as u16
                } else {
                    num
                };
                if let Some(tile) = world.tile_mut(num5, num6) {
                    tile.kind = new_type;
                }
            }
        }
    }
    let tree_type: u16 = if num == 53 { 323 } else { 5 };
    crate::growth::try_growing_tree_by_type_ext(world, tree_type, pillar_x, pillar_y, 0, true, r.inner_mut());
}

/// The Dome/Tower shelf-platform record (`DomeDungeonEntrance.cs:401-442`,
/// `TowerDungeonEntrance.cs:619-632`): `OverrideHeightFluff = 0`,
/// `ForcePlacement = true`, `PlacePotsChance = 0.33f as f64`,
/// `PlaceBooksChance = 0.75`, `PlacePotionBottlesChance = 0.1f as f64`,
/// optional `NoWaterbolt = true`.
fn shelf_platform_record(x: i32, y: i32, no_waterbolt: bool) -> DungeonPlatformRecord {
    DungeonPlatformRecord {
        x,
        y,
        in_hallway: false,
        height_fluff: 0,
        place_pots_chance: 0.33f32 as f64,
        force_placement: true,
        place_water_candles_chance: 0.0,
        place_books_chance: 0.75,
        place_potion_bottles_chance: 0.1f32 as f64,
        no_waterbolt,
    }
}

/// The 120x120 liquid/slope wipe both entrance bodies run first
/// (`DomeDungeonEntrance.cs:63-78`, `TowerDungeonEntrance.cs:62-77`).
fn wipe_entrance_area(world: &mut World, i: i32, j: i32) {
    let num = 60;
    for k in (i - num)..(i + num) {
        for l in (j - num)..(j + num) {
            if let Some(t) = world.tile_mut(k, l) {
                t.liquid = 0;
                t.set_liquid_kind(LiquidKind::Water);
                t.clear_slope();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// DomeDungeonEntrance.DomeEntrance (`DomeDungeonEntrance.cs:40-483`)
// ---------------------------------------------------------------------------

/// `DomeDungeonEntrance.cs:314-385` — the window switch:
/// `DungeonWindowBasic(Width 5, Height 24|28|10|11, Closed = underground)` and
/// one `DungeonWindowMosaic` on the mosaic arms.
#[allow(clippy::too_many_arguments)]
fn dome_windows(
    world: &mut World,
    r: &mut HallSeed,
    style: &EntranceStyle,
    i: i32,
    num7: i32,
    num3: i32,
    underground: bool,
    window_type: WindowType,
) -> Vec<(i32, i32, i32, i32)> {
    let mut out = Vec::new();
    let mut basic = BasicWindowSettings {
        width: 5,
        height: 24,
        closed: underground,
        override_glass_type: -1,
        override_glass_paint: -1,
    };
    let mut mosaic = MosaicWindowSettings {
        closed: underground,
        mosaic_type: window_type,
        override_glass_type: -1,
        override_glass_paint: -1,
    };
    match window_type {
        WindowType::RegularWindows => {
            out.push(window_basic(world, r, style, &basic, i - 8, num7 - 16));
            out.push(window_basic(world, r, style, &basic, i + 8, num7 - 16));
            basic.height = 28;
            out.push(window_basic(world, r, style, &basic, i, num7 - 17));
            basic.height = 10;
            out.push(window_basic(world, r, style, &basic, i - num3 + 6, num7 - 8));
            out.push(window_basic(world, r, style, &basic, i + num3 - 6, num7 - 8));
            basic.height = 11;
            out.push(window_basic(world, r, style, &basic, i - num3 + 15, num7 - 11));
            out.push(window_basic(world, r, style, &basic, i + num3 - 15, num7 - 11));
        }
        WindowType::SkeletronMosaic => {
            if !underground {
                mosaic.override_glass_type = 89;
            }
            mosaic.override_glass_paint = 26;
            out.push(window_mosaic(world, style, &mosaic, i, num7 - 19));
            basic.override_glass_paint = 26;
            basic.height = 10;
            out.push(window_basic(world, r, style, &basic, i - num3 + 6, num7 - 8));
            out.push(window_basic(world, r, style, &basic, i + num3 - 6, num7 - 8));
            basic.height = 11;
            out.push(window_basic(world, r, style, &basic, i - num3 + 15, num7 - 11));
            out.push(window_basic(world, r, style, &basic, i + num3 - 15, num7 - 11));
        }
        WindowType::MoonLordMosaic => {
            if !underground {
                mosaic.override_glass_type = 91;
            }
            out.push(window_mosaic(world, style, &mosaic, i, num7 - 17));
            basic.height = 10;
            if !underground {
                basic.override_glass_type = 241;
            }
            out.push(window_basic(world, r, style, &basic, i - num3 + 6, num7 - 8));
            basic.override_glass_type = 91;
            out.push(window_basic(world, r, style, &basic, i + num3 - 6, num7 - 8));
            basic.height = 11;
            if !underground {
                basic.override_glass_type = 90;
            }
            out.push(window_basic(world, r, style, &basic, i - num3 + 15, num7 - 11));
            if !underground {
                basic.override_glass_type = 88;
            }
            out.push(window_basic(world, r, style, &basic, i + num3 - 15, num7 - 11));
        }
    }
    out
}

/// `DomeDungeonEntrance.DomeEntrance` (`DomeDungeonEntrance.cs:40-483`),
/// generating path only (the C# `CalculateEntrance` non-generating entry has
/// no caller).
pub(crate) fn dome_entrance(
    world: &mut World,
    i: i32,
    j: i32,
    ctx: &EntranceCtx,
    er: &mut HallSeed,
    r: &mut HallSeed,
) -> EntranceOutcome {
    let style = &ctx.style;
    let brick = style.brick_tile;
    let wall = style.brick_wall;
    let buried = ctx.buried;
    let underground = ctx.underground;
    let mut left = ctx.left_dungeon;
    if ctx.drunk {
        left = !left;
    }
    // `:42-61` — the entrance's own `UnifiedRandom(RandomSeed)` draws:
    // `flag2 = Next(4) != 0`, then the window type `Next(3)`.
    let flag2 = er.next(4) != 0;
    let window_type = match er.next(3) {
        1 => WindowType::SkeletronMosaic,
        2 => WindowType::MoonLordMosaic,
        _ => WindowType::RegularWindows,
    };
    let mut bounds = DungeonBounds::new(world.width, world.height);
    bounds.set_bounds(i, j, i, j);
    wipe_entrance_area(world, i, j);
    let num2 = 5i32;
    let num3 = 35i32;
    let num4 = num3 + num2;
    let mut num5 = 100i32;
    let num6 = 30i32;
    let num7 = j - num6;
    let mut m = 10i32;
    let num8 = 50i32;
    if ctx.dual {
        num5 = ctx.brick_support_cutoff_y - num7;
    } else if underground {
        num5 = num8 - m + 5;
    }
    if !buried && !underground {
        let mut x = i - num4 + 1;
        if left {
            x = i + num4 - 1;
        }
        let num9 = 20;
        circle_clear(world, x, num7 - num9, num9, num9);
    }
    update_bounds_rect(&mut bounds, (i - num4, num7 - num4, i + num4 + 1, num7 + 10));
    let mut platforms: Vec<DungeonPlatformRecord> = Vec::new();
    let mut shared_bounds_rect: Option<(i32, i32, i32, i32)> = None;
    // `:106-280` — the tile rewrite loop + the `m` tunnel scan.
    {
        let num10 = -5i32;
        let num11 = num5;
        for n in -num4..=num4 {
            for num12 in num10..num11 {
                let num13 = i + n;
                let num14 = num7 + num12;
                if !in_world(world, num13, num14, 0) {
                    continue;
                }
                let tile = world.tiles[world.index(num13, num14)];
                let flag3 = tile.active() && !tile_is_in_style(style, tile.kind);
                let flag4 = !wall_is_in_style(style, tile.wall);
                let flag5 = super::dungeon_features::is_dungeon_wall(tile.wall);
                if num12 < 0 {
                    *tile_mut_at(world, num13, num14) = Tile::default();
                } else if num12 < 5 {
                    if (n >= -num3 + num2 && n <= -num3 + num2 * 2)
                        || (n >= num3 - num2 * 2 && n <= num3 - num2)
                    {
                        let t = tile_mut_at(world, num13, num14);
                        *t = Tile::default();
                        if !flag5 {
                            t.wall = wall;
                        }
                    } else if !flag5 {
                        let t = tile_mut_at(world, num13, num14);
                        t.liquid = 0;
                        t.flags |= FLAG_ACTIVE;
                        t.kind = brick;
                        if let Some(p) = style.tile_paint {
                            t.set_paint(p);
                        }
                        if n != -num4 && n != num4 {
                            t.wall = wall;
                        }
                    }
                } else if num12 < 10 {
                    if n >= -num3 + num2 && n <= num3 - num2 {
                        let t = tile_mut_at(world, num13, num14);
                        *t = Tile::default();
                        t.wall = wall;
                    } else if !flag5 {
                        let t = tile_mut_at(world, num13, num14);
                        t.liquid = 0;
                        t.flags |= FLAG_ACTIVE;
                        t.kind = brick;
                        if let Some(p) = style.tile_paint {
                            t.set_paint(p);
                        }
                        if n != -num4 && n != num4 {
                            t.wall = wall;
                        }
                    }
                } else if flag3 || !flag5 {
                    let t = tile_mut_at(world, num13, num14);
                    t.liquid = 0;
                    t.flags |= FLAG_ACTIVE;
                    t.kind = brick;
                    if let Some(p) = style.tile_paint {
                        t.set_paint(p);
                    }
                    if n != -num4 && n != num4 {
                        t.wall = wall;
                    }
                } else if flag4 {
                    let t = tile_mut_at(world, num13, num14);
                    t.liquid = 0;
                    if n != -num4 && n != num4 {
                        t.wall = wall;
                    }
                }
                // `:221-242` — the two threshold shelf records.
                if num12 == 1 && (n == -num3 + num2 || n == num3 - num2 * 2) {
                    platforms.push(DungeonPlatformRecord {
                        x: num13,
                        y: num14,
                        in_hallway: false,
                        height_fluff: 0,
                        place_pots_chance: 0.33f32 as f64,
                        force_placement: true,
                        place_water_candles_chance: 0.0,
                        place_books_chance: 0.0,
                        place_potion_bottles_chance: 0.0,
                        no_waterbolt: false,
                    });
                }
                if num12 == 10 && n == 0 {
                    platforms.push(DungeonPlatformRecord {
                        x: num13,
                        y: num14,
                        in_hallway: false,
                        height_fluff: 0,
                        place_pots_chance: 0.33f32 as f64,
                        force_placement: true,
                        place_water_candles_chance: 0.0,
                        place_books_chance: 0.0,
                        place_potion_bottles_chance: 0.0,
                        no_waterbolt: false,
                    });
                }
            }
        }
        // `:245-279` — the vertical shaft: the `num15` countdown starts at
        // the first column the centre ray sees air on, widens `num16` 6 → 0
        // every 5 rows, then clears a `±num16` row and re-walls it.
        let mut num15 = -1i32;
        let mut num16 = 6i32;
        while m < num8 {
            let tile2_active = world.tile(i, num7 + m).is_some_and(|t| t.active());
            if num15 == -1 && !tile2_active {
                num15 = 15;
            }
            if num15 > 0 {
                num15 -= 1;
                if num15 <= 0 {
                    break;
                }
                if num15 <= 5 {
                    num16 -= 1;
                }
            }
            for num17 in -num16..=num16 {
                if let Some(tile3) = world.tile_mut(i + num17, num7 + m) {
                    *tile3 = Tile::default();
                    // `ClearEverything` zeroes the wall, so the C#'
                    // `!IsConsideredDungeonWall(tile3.wall)` arm is always true.
                    tile3.wall = wall;
                }
            }
            m += 1;
        }
    }
    // `:281-286` — num18 / the two Slime chains.
    let num18 = num7 + 1;
    // Chain 1: Slime(num4, 1.0, 1.0) + IsAboveHeight(num18) +
    // SkipWalls(brickWallType) + UpdateBounds(data.dungeonBounds) + Clear() +
    // SetTile(brick, false, false, false) + SetTilePaint(tilePaintColor).
    slime_cells(i, num7, num4, 1.0, 1.0, |x, y| {
        if y >= num18 {
            return;
        }
        let Some(t0) = world.tile(x, y).copied() else {
            return;
        };
        if t0.wall == wall {
            return;
        }
        grow_cell(&mut shared_bounds_rect, x, y);
        let Some(t) = world.tile_mut(x, y) else {
            return;
        };
        *t = Tile::default();
        t.kind = brick;
        t.flags |= FLAG_ACTIVE;
        if let Some(p) = style.tile_paint {
            if p != 0 {
                t.set_paint(p);
            }
        }
    });
    // Chain 2: Slime(num4 - 2, 1.0, 1.0) + IsAboveHeight(num18 + 1) +
    // SetWall(brickWallType, false, false, false) + SetWallPaint(null).
    slime_cells(i, num7, num4 - 2, 1.0, 1.0, |x, y| {
        if y >= num18 + 1 {
            return;
        }
        set_wall(world, x, y, wall);
    });
    // `:287-301` — the dirt (sand on surfaceIsDesert) cap and grass skin.
    let num19: u16 = if ctx.surface_is_desert { 53 } else { 0 };
    let num20: i32 = if ctx.surface_is_desert { -1 } else { 2 };
    let x_scale = 0.9f32 as f64;
    let y_scale = 1.1f32 as f64;
    let slime_origin_y = num7 - num2 + 1;
    // Chain 3: Slime(num4, 0.9f, 1.1f) + IsAboveHeight(num18 - 2) +
    // SkipTiles(brick) + SkipWalls(brickWallType) + Clear() + SetTile(num19).
    slime_cells(i, slime_origin_y, num4, x_scale, y_scale, |x, y| {
        if y >= num18 - 2 {
            return;
        }
        let Some(t0) = world.tile(x, y).copied() else {
            return;
        };
        if t0.active() && t0.kind == brick {
            return;
        }
        if t0.wall == wall {
            return;
        }
        let Some(t) = world.tile_mut(x, y) else {
            return;
        };
        *t = Tile::default();
        t.kind = num19;
        t.flags |= FLAG_ACTIVE;
    });
    if !underground && num20 > -1 {
        // Chain 4: Slime(num4, 0.9f, 1.1f) + IsAboveHeight(num18 - 2) +
        // OnlyTiles(num19) + IsTouchingAir(useDiagonals: true) +
        // SetTile(num20, false, false, false).
        slime_cells(i, slime_origin_y, num4, x_scale, y_scale, |x, y| {
            if y >= num18 - 2 {
                return;
            }
            let Some(t0) = world.tile(x, y).copied() else {
                return;
            };
            if !(t0.active() && t0.kind == num19) {
                return;
            }
            let touches_air = TOUCHING_AIR_DIRS.iter().any(|&(dx, dy)| {
                !world
                    .tile(x + dx, y + dy)
                    .is_some_and(|t| t.active())
            });
            if !touches_air {
                return;
            }
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = num20 as u16;
                t.flags |= FLAG_ACTIVE;
            }
        });
    }
    // `:304` — Chain 5: Slime(num3, 1.0, 1.0) + IsAboveHeight(num18) +
    // ClearTile() (the interior carve; walls survive).
    slime_cells(i, num7, num3, 1.0, 1.0, |x, y| {
        if y >= num18 {
            return;
        }
        if let Some(t) = world.tile_mut(x, y) {
            t.clear_tile();
        }
    });
    // `:308-312` — the doorway(s).
    entrance_door(world, r, i, num7, num4, num3, left, buried);
    if buried || underground {
        entrance_door(world, r, i, num7, num4, num3, !left, buried);
    }
    // `:316-384` — the windows.
    let window_bounds = dome_windows(world, r, style, i, num7, num3, underground, window_type);
    // `:386-443` — the two BlockActuated pillars and the four shelf records.
    let mut s_act = PillarSettings::base();
    s_act.pillar_type = PillarType::BlockActuated;
    s_act.width = 3;
    s_act.height = 0;
    s_act.crowning_on_top = true;
    s_act.crowning_on_bottom = true;
    s_act.crowning_stops_at_pillar = false;
    s_act.always_place_entire_pillar = true;
    pillar(world, i - num3 + 21, num7, style, &s_act);
    pillar(world, i + num3 - 21, num7, style, &s_act);
    platforms.push(shelf_platform_record(i - num3 + 15, num7 - 25, true));
    platforms.push(shelf_platform_record(i + num3 - 15, num7 - 25, true));
    platforms.push(shelf_platform_record(i - num3 + 15, num7 - 20, false));
    platforms.push(shelf_platform_record(i + num3 - 15, num7 - 20, false));
    // `:444-471` — the six Block pillars and the optional pillar-top trees.
    let mut ps = PillarSettings::base();
    ps.pillar_type = PillarType::Block;
    ps.crowning_on_top = false;
    ps.crowning_on_bottom = false;
    ps.width = 5;
    ps.height = 16;
    pillar(world, i - num4 + 2, num7 - 10, style, &ps);
    pillar(world, i + num4 - 2, num7 - 10, style, &ps);
    ps.width = 4;
    ps.height = 14;
    pillar(world, i - num3 + 8, num7 - 28, style, &ps);
    pillar(world, i + num3 - 8, num7 - 28, style, &ps);
    ps.width = 3;
    ps.height = 13;
    pillar(world, i - num3 + 21, num7 - 37, style, &ps);
    pillar(world, i + num3 - 21, num7 - 37, style, &ps);
    if flag2 {
        // `DomeEntrance_TreeOnPillar` — the entrance stream draws `Next(2/3/4)`
        // per row, the tree growth itself rides the pass stream.
        tree_on_pillar(world, er, r, style, ctx.surface_is_desert, i - num4 + 2, num7 - 10 - 16 + 1);
        tree_on_pillar(world, er, r, style, ctx.surface_is_desert, i - num3 + 8, num7 - 28 - 16 + 2 + 1);
        tree_on_pillar(world, er, r, style, ctx.surface_is_desert, i - num3 + 21, num7 - 37 - 16 + 3 + 1);
        tree_on_pillar(world, er, r, style, ctx.surface_is_desert, i + num4 - 2, num7 - 10 - 16 + 1);
        tree_on_pillar(world, er, r, style, ctx.surface_is_desert, i + num3 - 8, num7 - 28 - 16 + 2 + 1);
        tree_on_pillar(world, er, r, style, ctx.surface_is_desert, i + num3 - 21, num7 - 37 - 16 + 3 + 1);
    }
    // `:472` — `OldManSpawn = SetOldManSpawnAndSpawnOldManIfDefaultDungeon(i, num7, generating)`.
    // `:473-476` — `DungeonEntranceHasATree` → `GenerateDungeonTree` is NOT
    // ported (the inherited c30351 deviation; drunk-only gate).
    let _ = ctx.has_tree;
    // `:477-481` — `DungeonEntranceHasStairs` → GenerateDungeonStairs.
    if ctx.has_stairs {
        let i2 = if left { i + num4 } else { i - num4 };
        let dir = if left { 1 } else { -1 };
        generate_dungeon_stairs(world, i2, num7, dir, style, num5, ctx.outer_top);
    }
    let hitbox = hitbox_tuple(&mut bounds);
    EntranceOutcome {
        hitbox,
        old_man: (i, num7),
        platforms,
        window_bounds,
        shared_bounds_rect,
    }
}

// ---------------------------------------------------------------------------
// TowerDungeonEntrance.TowerEntrance (`TowerDungeonEntrance.cs:40-505`)
// ---------------------------------------------------------------------------

/// `TowerDungeonEntrance.cs:436-486` — `num30 = num7 - num16 + 20`; the first
/// switch (Width 5) then the `Width 9 / 7` basic windows.
#[allow(clippy::too_many_arguments)]
fn tower_windows(
    world: &mut World,
    r: &mut HallSeed,
    style: &EntranceStyle,
    i: i32,
    num7: i32,
    underground: bool,
    window_type: WindowType,
) -> Vec<(i32, i32, i32, i32)> {
    let mut out = Vec::new();
    // `:438` — num30 = num7 - num16 + 20 (num16 = 90).
    let num30 = num7 - 90 + 20;
    let mut basic = BasicWindowSettings {
        width: 5,
        height: 24,
        closed: underground,
        override_glass_type: -1,
        override_glass_paint: -1,
    };
    let mut mosaic = MosaicWindowSettings {
        closed: underground,
        mosaic_type: window_type,
        override_glass_type: -1,
        override_glass_paint: -1,
    };
    match window_type {
        WindowType::RegularWindows => {
            out.push(window_basic(world, r, style, &basic, i - 9, num30 + 4));
            out.push(window_basic(world, r, style, &basic, i + 9, num30 + 4));
            basic.height = 28;
            out.push(window_basic(world, r, style, &basic, i, num30 + 3));
        }
        WindowType::SkeletronMosaic => {
            if !underground {
                mosaic.override_glass_type = 89;
            }
            mosaic.override_glass_paint = 26;
            out.push(window_mosaic(world, style, &mosaic, i, num30 - 1));
        }
        WindowType::MoonLordMosaic => {
            if !underground {
                mosaic.override_glass_type = 91;
            }
            out.push(window_mosaic(world, style, &mosaic, i, num30 + 5));
        }
    }
    basic.width = 9;
    basic.height = 24;
    out.push(window_basic(world, r, style, &basic, i - 8, num7 - 16));
    out.push(window_basic(world, r, style, &basic, i + 8, num7 - 16));
    basic.width = 7;
    basic.height = 11;
    out.push(window_basic(world, r, style, &basic, i - 10, num7 - 37));
    out.push(window_basic(world, r, style, &basic, i + 10, num7 - 37));
    basic.height = 13;
    out.push(window_basic(world, r, style, &basic, i, num7 - 39));
    out
}

/// `TowerDungeonEntrance.TowerEntrance` (`TowerDungeonEntrance.cs:40-505`),
/// generating path only.
pub(crate) fn tower_entrance(
    world: &mut World,
    i: i32,
    j: i32,
    ctx: &EntranceCtx,
    er: &mut HallSeed,
    r: &mut HallSeed,
) -> EntranceOutcome {
    let style = &ctx.style;
    let brick = style.brick_tile;
    let wall = style.brick_wall;
    let buried = ctx.buried;
    let underground = ctx.underground;
    let mut left = ctx.left_dungeon;
    if ctx.drunk {
        left = !left;
    }
    // `:47-53` — the window type on the entrance's own stream (no Next(4) draw
    // in the Tower body).
    let window_type = match er.next(3) {
        1 => WindowType::SkeletronMosaic,
        2 => WindowType::MoonLordMosaic,
        _ => WindowType::RegularWindows,
    };
    let mut bounds = DungeonBounds::new(world.width, world.height);
    bounds.set_bounds(i, j, i, j);
    wipe_entrance_area(world, i, j);
    let num2 = 5i32;
    let num3 = 35i32;
    let num4 = 40i32;
    let mut num5 = 100i32;
    let num6 = 30i32;
    let num7 = j - num6;
    let num8 = 30i32;
    let num9 = 25i32;
    let num10 = 30i32;
    let num11 = 20i32;
    let num12 = 50i32;
    let num13 = 15i32;
    let num14 = 20i32;
    let num15 = 40i32;
    let num16 = 90i32;
    let min_y = num7 - num16;
    let max_y = num7 + 10;
    let mut m = 10i32;
    let num17 = 50i32;
    let _ = (num6, num11, num15);
    if ctx.dual {
        num5 = ctx.brick_support_cutoff_y - num7;
    } else if underground {
        num5 = num17 - m + 5;
    }
    if !buried && !underground {
        let mut x = i - num3 + 1;
        if left {
            x = i + num3 - 1;
        }
        circle_clear(world, x, num7 - 15, 15, 15);
    }
    update_bounds_rect(&mut bounds, (i - num4, min_y, i + num4 + 1, max_y));
    let mut platforms: Vec<DungeonPlatformRecord> = Vec::new();
    // `:115-289` — the tile rewrite loop + the `m` tunnel scan.
    {
        let num18 = -5i32;
        let num19 = num5;
        for n in -num4..=num4 {
            for num20 in num18..num19 {
                let num21 = i + n;
                let num22 = num7 + num20;
                if !in_world(world, num21, num22, 0) {
                    continue;
                }
                let tile = world.tiles[world.index(num21, num22)];
                let flag2 = tile.active() && !tile_is_in_style(style, tile.kind);
                let flag3 = !wall_is_in_style(style, tile.wall);
                let flag4 = super::dungeon_features::is_dungeon_wall(tile.wall);
                if num20 < 0 {
                    *tile_mut_at(world, num21, num22) = Tile::default();
                } else if num20 < 5 {
                    if (n >= -num4 + num2 && n <= -num4 + num2 * 2 - 1)
                        || (n >= num4 - num2 * 2 + 1 && n <= num4 - num2)
                    {
                        let t = tile_mut_at(world, num21, num22);
                        *t = Tile::default();
                        if !flag4 {
                            t.wall = wall;
                        }
                    } else if !flag4 {
                        let t = tile_mut_at(world, num21, num22);
                        t.liquid = 0;
                        t.flags |= FLAG_ACTIVE;
                        t.kind = brick;
                        if let Some(p) = style.tile_paint {
                            t.set_paint(p);
                        }
                        if n != -num4 && n != num4 {
                            t.wall = wall;
                        }
                    }
                } else if num20 < 10 {
                    if n >= -num4 + num2 && n <= num4 - num2 {
                        let t = tile_mut_at(world, num21, num22);
                        *t = Tile::default();
                        t.wall = wall;
                    } else if !flag4 {
                        let t = tile_mut_at(world, num21, num22);
                        t.liquid = 0;
                        t.flags |= FLAG_ACTIVE;
                        t.kind = brick;
                        if let Some(p) = style.tile_paint {
                            t.set_paint(p);
                        }
                        if n != -num4 && n != num4 {
                            t.wall = wall;
                        }
                    }
                } else if flag2 || !flag4 {
                    let t = tile_mut_at(world, num21, num22);
                    t.liquid = 0;
                    t.flags |= FLAG_ACTIVE;
                    t.kind = brick;
                    if let Some(p) = style.tile_paint {
                        t.set_paint(p);
                    }
                    if n != -num4 && n != num4 {
                        t.wall = wall;
                    }
                } else if flag3 {
                    let t = tile_mut_at(world, num21, num22);
                    t.liquid = 0;
                    if n != -num4 && n != num4 {
                        t.wall = wall;
                    }
                }
                // `:230-251` — the two threshold shelf records
                // (`n == -num4 + num2` (-35) or `num4 - num2 * 2` (30) at
                // num20 == 1, and `n == 0` at num20 == 10).
                if num20 == 1 && (n == -num4 + num2 || n == num4 - num2 * 2) {
                    platforms.push(DungeonPlatformRecord {
                        x: num21,
                        y: num22,
                        in_hallway: false,
                        height_fluff: 0,
                        place_pots_chance: 0.33f32 as f64,
                        force_placement: true,
                        place_water_candles_chance: 0.0,
                        place_books_chance: 0.0,
                        place_potion_bottles_chance: 0.0,
                        no_waterbolt: false,
                    });
                }
                if num20 == 10 && n == 0 {
                    platforms.push(DungeonPlatformRecord {
                        x: num21,
                        y: num22,
                        in_hallway: false,
                        height_fluff: 0,
                        place_pots_chance: 0.33f32 as f64,
                        force_placement: true,
                        place_water_candles_chance: 0.0,
                        place_books_chance: 0.0,
                        place_potion_bottles_chance: 0.0,
                        no_waterbolt: false,
                    });
                }
            }
        }
        let mut num23 = -1i32;
        let mut num24 = 6i32;
        while m < num17 {
            let tile2_active = world.tile(i, num7 + m).is_some_and(|t| t.active());
            if num23 == -1 && !tile2_active {
                num23 = 15;
            }
            if num23 > 0 {
                num23 -= 1;
                if num23 <= 0 {
                    break;
                }
                if num23 <= 5 {
                    num24 -= 1;
                }
            }
            for num25 in -num24..=num24 {
                if let Some(tile3) = world.tile_mut(i + num25, num7 + m) {
                    *tile3 = Tile::default();
                    tile3.wall = wall;
                }
            }
            m += 1;
        }
    }
    // `:290-366` — the tower shell rewrite (ChangeWallType/ChangeTileType).
    for num26 in -num4..=num4 {
        let num27 = i + num26;
        for num28 in 0..=num16 {
            let num29 = num7 - num28;
            if !in_world(world, num27, num29, 5) {
                continue;
            }
            let t = tile_mut_at(world, num27, num29);
            if num28 <= num8 {
                if num26 >= -num3 && num26 <= num3 {
                    change_wall_type(t, wall, true);
                } else {
                    if num26 > -num4 && num26 < num4 {
                        change_wall_type(t, wall, true);
                    }
                    change_tile_type_paint(t, brick, false, style.tile_paint);
                }
                if num28 >= num8 - num2 && (num26 < -num9 || num26 > num9) {
                    change_tile_type_paint(t, brick, false, style.tile_paint);
                }
            } else if num28 >= num8 - num2
                && num28 <= num12
                && num26 >= -num10
                && num26 <= num10
            {
                if num26 >= -num9 && num26 <= num9 {
                    change_wall_type(t, wall, true);
                } else {
                    if num26 > -num10 && num26 < num10 {
                        change_wall_type(t, wall, true);
                    }
                    change_tile_type_paint(t, brick, false, style.tile_paint);
                }
                if num28 >= num12 - num2 && (num26 < -num13 || num26 > num13) {
                    change_tile_type_paint(t, brick, false, style.tile_paint);
                }
            } else {
                if num28 < num12 - num2
                    || num28 > num16
                    || num26 < -num14
                    || num26 > num14
                {
                    continue;
                }
                if num26 >= -num13 && num26 <= num13 {
                    change_wall_type(t, wall, true);
                } else {
                    if num26 > -num14 && num26 < num14 {
                        change_wall_type(t, wall, true);
                    }
                    change_tile_type_paint(t, brick, false, style.tile_paint);
                }
                if num28 >= num16 - num2 {
                    change_tile_type_paint(t, brick, false, style.tile_paint);
                }
            }
        }
    }
    // `:367-385` — the four BlockActuated base pillars.
    let mut s_act = PillarSettings::base();
    s_act.pillar_type = PillarType::BlockActuated;
    s_act.width = 3;
    s_act.height = 0;
    s_act.crowning_on_top = true;
    s_act.crowning_on_bottom = true;
    s_act.crowning_stops_at_pillar = false;
    s_act.always_place_entire_pillar = true;
    pillar(world, i - num9 - 3, num7, style, &s_act);
    pillar(world, i + num9 + 3, num7, style, &s_act);
    pillar(world, i - num13 - 3, num7, style, &s_act);
    pillar(world, i + num13 + 3, num7, style, &s_act);
    // `:386-400` — the three tiers of bottom wedges + outer pillars.
    generate_bottom_wedge(
        world, i - num4 - 4, num7 - num8, 5, brick, true, false, false, true, Some(-1),
    );
    tower_outer_pillar(world, r, style, i - num4 - 4, num7 - num8);
    generate_bottom_wedge(
        world, i - num10 - 4, num7 - num12, 5, brick, true, false, false, true, Some(-1),
    );
    tower_outer_pillar(world, r, style, i - num10 - 4, num7 - num12);
    generate_bottom_wedge(
        world, i - num14 - 4, num7 - num16, 5, brick, true, false, false, true, Some(-1),
    );
    tower_outer_pillar(world, r, style, i - num14 - 4, num7 - num16);
    generate_bottom_wedge(
        world, i + num4 + 3, num7 - num8, 5, brick, false, false, false, true, Some(-1),
    );
    tower_outer_pillar(world, r, style, i + num4 + 4, num7 - num8);
    generate_bottom_wedge(
        world, i + num10 + 3, num7 - num12, 5, brick, false, false, false, true, Some(-1),
    );
    tower_outer_pillar(world, r, style, i + num10 + 4, num7 - num12);
    generate_bottom_wedge(
        world, i + num14 + 3, num7 - num16, 5, brick, false, false, false, true, Some(-1),
    );
    tower_outer_pillar(world, r, style, i + num14 + 4, num7 - num16);
    // `:401-423` — the fence parapets, their 5x2 pillars and the two small
    // wedges at the top tier.
    let mut ps = PillarSettings::base();
    ps.pillar_type = PillarType::Block;
    ps.crowning_on_top = false;
    ps.crowning_on_bottom = false;
    ps.width = 5;
    ps.height = 2;
    pillar(world, i - num4 + 5, num7 - num8 - 1, style, &ps);
    tower_line_of_fence(world, r, i - num4 - 2, i - num10 + 1, num7 - num8 - 1);
    pillar(world, i - num10 + 5, num7 - num12 - 1, style, &ps);
    tower_line_of_fence(world, r, i - num10 - 2, i - num14 + 1, num7 - num12 - 1);
    pillar(world, i - num14 + 5, num7 - num16 - 1, style, &ps);
    pillar(world, i - num14 + 13, num7 - num16 - 1, style, &ps);
    pillar(world, i + num4 - 5, num7 - num8 - 1, style, &ps);
    tower_line_of_fence(world, r, i + num10 - 1, i + num4 + 2, num7 - num8 - 1);
    pillar(world, i + num10 - 5, num7 - num12 - 1, style, &ps);
    tower_line_of_fence(world, r, i + num14 - 1, i + num10 + 2, num7 - num12 - 1);
    pillar(world, i + num14 - 5, num7 - num16 - 1, style, &ps);
    pillar(world, i + num14 - 13, num7 - num16 - 1, style, &ps);
    tower_line_of_fence(world, r, i - num14 - 2, i + num14 + 2, num7 - num16 - 1);
    generate_bottom_wedge(
        world, i - num13, num7 - num16 + num2, 3, brick, false, false, false, true, Some(-1),
    );
    generate_bottom_wedge(
        world, i + num13 - 1, num7 - num16 + num2, 3, brick, true, false, false, true, Some(-1),
    );
    // `:424-435` — `TowerEntrance_AddPlatform` × 9.
    for (px, py) in [
        (i - num10 - 2, num7 - num8 + 15),
        (i - num10 - 2, num7 - num8 + 21),
        (i - num14 - 2, num7 - num12 + 15),
        (i - num14 - 2, num7 - num12 + 21),
        (i + num10 + 2, num7 - num8 + 15),
        (i + num10 + 2, num7 - num8 + 21),
        (i + num14 + 2, num7 - num12 + 15),
        (i + num14 + 2, num7 - num12 + 21),
        (i, num7 - num12 + num2 - 3),
    ] {
        platforms.push(shelf_platform_record(px, py, true));
    }
    // `:436-486` — the windows.
    let window_bounds = tower_windows(world, r, style, i, num7, underground, window_type);
    // `:487-491` — both doorways unconditionally.
    entrance_door(world, r, i, num7, num4, num3, left, buried);
    entrance_door(world, r, i, num7, num4, num3, !left, buried);
    // `:492` — `OldManSpawn = SetOldManSpawnAndSpawnOldManIfDefaultDungeon(i, num7, generating)`.
    // `:493-496` — `DungeonEntranceHasATree` → `GenerateDungeonTree` is NOT
    // ported (the inherited c30351 deviation; drunk-only gate).
    let _ = ctx.has_tree;
    // `:497-503` — both staircases.
    if ctx.has_stairs {
        generate_dungeon_stairs(world, i + num4, num7, 1, style, num5, ctx.outer_top);
        generate_dungeon_stairs(world, i - num4, num7, -1, style, num5, ctx.outer_top);
    }
    let hitbox = hitbox_tuple(&mut bounds);
    EntranceOutcome {
        hitbox,
        old_man: (i, num7),
        platforms,
        window_bounds,
        shared_bounds_rect: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blue_style() -> EntranceStyle {
        EntranceStyle {
            brick_tile: 41,
            brick_wall: 7,
            tile_paint: None,
            window_glass_wall: 91,
            window_closed_glass_wall: 96,
            window_edge_wall: 8,
            window_platform_items: &[1386],
        }
    }

    fn test_ctx(has_stairs: bool, outer_top: i32) -> EntranceCtx {
        EntranceCtx {
            style: blue_style(),
            dual: false,
            drunk: false,
            underground: false,
            buried: false,
            surface_is_desert: false,
            has_tree: false,
            has_stairs,
            left_dungeon: true,
            brick_support_cutoff_y: 0,
            outer_top,
        }
    }

    fn air_world(w: i32, h: i32, surface: f64) -> World {
        let mut world = World::new("d".into(), w, h);
        world.world_surface = surface;
        world
    }

    fn has_platform(
        out: &EntranceOutcome,
        x: i32,
        y: i32,
        pots: f64,
        books: f64,
        potions: f64,
        no_waterbolt: bool,
    ) -> bool {
        out.platforms.iter().any(|p| {
            p.x == x
                && p.y == y
                && p.force_placement
                && p.height_fluff == 0
                && !p.in_hallway
                && (p.place_pots_chance - pots).abs() < 1e-9
                && (p.place_books_chance - books).abs() < 1e-9
                && (p.place_potion_bottles_chance - potions).abs() < 1e-9
                && p.no_waterbolt == no_waterbolt
                && p.place_water_candles_chance == 0.0
        })
    }

    /// A06-0009: `DomeEntrance` at `(160, 160)` → `num7 = 130`; the entrance
    /// `Bounds.UpdateBounds(i - 40, num7 - 40, i + 40 + 1, num7 + 10)` plus
    /// `CalculateHitbox()` gives `(120, 90, 201, 140)`, `OldManSpawn = (i, num7)`,
    /// the 3 threshold + 4 shelf platform records, the window count per
    /// `WindowType`, the Slime-chain `UpdateBounds(data.dungeonBounds)` box,
    /// the interior carve and the two doorways.
    #[test]
    fn a06_0009_dome_entrance_hitbox_platforms_and_structure() {
        let mut w = air_world(340, 340, 120.0);
        let i = 160;
        let j = 160;
        let num7 = j - 30;
        let seed = 0x1234_5678u64 as i32;
        let mut probe = HallSeed::from_i32(seed);
        let _flag2 = probe.next(4);
        let wt = probe.next(3);
        let mut er = HallSeed::from_i32(seed);
        let mut r = HallSeed::new(0x5EED_0013);
        let out = dome_entrance(&mut w, i, j, &test_ctx(false, 130), &mut er, &mut r);

        // `Bounds.set_bounds(i, j, i, j)` runs `CalculateHitbox` (`:265-272`),
        // which bumps the degenerate bottom to `j + 1 = 161`; the later
        // `update_bounds(i-40, num7-40, i+41, num7+10)` cannot shrink it
        // (`UpdateBounds` only grows), so the hitbox is `(120, 90, 201, 161)`.
        assert_eq!(out.hitbox, (120, 90, 201, 161));
        assert_eq!(out.old_man, (160, 130));

        // Platforms: 3 threshold records (pots 0.33, force, height_fluff 0) +
        // 4 shelf records (books 0.75, potions 0.1, pots 0.33, force, hf 0).
        assert_eq!(out.platforms.len(), 7);
        let pots = 0.33f32 as f64;
        let potions = 0.1f32 as f64;
        assert!(has_platform(&out, i - 30, num7 + 1, pots, 0.0, 0.0, false));
        assert!(has_platform(&out, i, num7 + 10, pots, 0.0, 0.0, false));
        assert!(has_platform(&out, i + 25, num7 + 1, pots, 0.0, 0.0, false));
        // `i - num3 + 15 = i - 20` / `i + num3 - 15 = i + 20`;
        // `num7 - 25` / `num7 - 20`; `NoWaterbolt` only on the `num7 - 25` pair.
        assert!(has_platform(&out, i - 20, num7 - 25, pots, 0.75, potions, true));
        assert!(has_platform(&out, i + 20, num7 - 25, pots, 0.75, potions, true));
        assert!(has_platform(&out, i - 20, num7 - 20, pots, 0.75, potions, false));
        assert!(has_platform(&out, i + 20, num7 - 20, pots, 0.75, potions, false));

        // Window counts: Regular 7 basic windows; Skeletron / MoonLord 1
        // mosaic + 4 basic = 5. Every window box sits inside the entrance hitbox.
        let expected_windows = if wt == 0 { 7 } else { 5 };
        assert_eq!(out.window_bounds.len(), expected_windows);
        for &(l, t, rr, b) in &out.window_bounds {
            assert!(l < rr && t < b, "window box is non-empty: {:?}", (l, t, rr, b));
            let (hl, ht, hr, hb) = out.hitbox;
            assert!(
                l >= hl && rr <= hr && t >= ht && b <= hb,
                "window box inside entrance bounds: {:?}",
                (l, t, rr, b)
            );
        }

        // `Actions.UpdateBounds(data.dungeonBounds)` box: chain 1 visits every
        // slime cell with `y < num7 + 1` and `wall != brick_wall` — rows
        // 90..=124 are still air (wall 0), rows 125..=129 were cleared to wall
        // 0, and on row 130 only the two `n == ±40` rim cells keep wall 0, so
        // the visited box is left/right 120..=200 and top/bottom 90..=130.
        assert_eq!(out.shared_bounds_rect, Some((120, 90, 200, 130)));

        // Interior carve: the centre is inactive with the brick wall kept.
        let centre = w.tile(i, num7).copied().unwrap();
        assert!(!centre.active());
        assert_eq!(centre.wall, 7);

        // Block pillar #1 column survives at `(i - 38, num7 - 10)` (outside
        // the Slime-38 wall arm and the interior carve): active brick 41.
        let pillar = w.tile(i - 38, num7 - 10).copied().unwrap();
        assert!(pillar.active() && pillar.kind == 41, "pillar brick: {pillar:?}");

        // Dirt cap above the dome (`i, num7 - 43`) is active tile 0; the
        // grass skin converted at least some boundary cells to tile 2.
        let cap = w.tile(i, num7 - 43).copied().unwrap();
        assert!(cap.active() && cap.kind == 0, "dirt cap: {cap:?}");
        let grass = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 2)
            .count();
        assert!(grass > 0, "grass skin arm placed tile 2");

        // Both doorways: PlaceTile(10, style 13) at `i ± 39` / `i ± 36`.
        for x in [i + 39, i + 36] {
            let door = w.tile(x, num7).copied().unwrap();
            assert!(
                door.active() && door.kind == 10,
                "doorway at ({x}, {num7}): {door:?}"
            );
        }
    }

    /// A06-0009: `TowerEntrance` at `(160, 200)` → `num7 = 170`, `num16 = 90`:
    /// `Bounds` = `(120, 80, 201, 180)`; 12 platform records (3 threshold + 9
    /// `TowerEntrance_AddPlatform`); the carved centre; the outer-pillar tile
    /// 215 cap at `pillarY - 11 = 69` and its 245 walls; the top fence wall at
    /// `num7 - 91 = 79`; the right staircase wedge.
    #[test]
    fn a06_0009_tower_entrance_hitbox_platforms_and_structure() {
        let mut w = air_world(340, 340, 200.0);
        let i = 160;
        let j = 200;
        let num7 = j - 30;
        let seed = 0x2345_6789u64 as i32;
        let mut probe = HallSeed::from_i32(seed);
        let wt = probe.next(3);
        let mut er = HallSeed::from_i32(seed);
        let mut r = HallSeed::new(0x5EED_0014);
        let out = tower_entrance(&mut w, i, j, &test_ctx(true, 210), &mut er, &mut r);

        // `set_bounds(i, j, i, j)` bumps the degenerate bottom to `j + 1 = 201`
        // via `CalculateHitbox`; `UpdateBounds(..., num7 + 10 = 180)` only
        // grows, so the bottom stays 201.
        assert_eq!(out.hitbox, (120, 80, 201, 201));
        assert_eq!(out.old_man, (160, 170));

        assert_eq!(out.platforms.len(), 12);
        let pots = 0.33f32 as f64;
        let potions = 0.1f32 as f64;
        // Threshold records: num20 == 1 at n = -35 / +30, num20 == 10 at n = 0.
        assert!(has_platform(&out, i - 35, num7 + 1, pots, 0.0, 0.0, false));
        assert!(has_platform(&out, i + 30, num7 + 1, pots, 0.0, 0.0, false));
        assert!(has_platform(&out, i, num7 + 10, pots, 0.0, 0.0, false));
        // TowerEntrance_AddPlatform: 8 side shelves + 1 centre shelf.
        for (px, py) in [
            (i - 32, num7 - 15),
            (i - 32, num7 - 9),
            (i - 22, num7 - 35),
            (i - 22, num7 - 29),
            (i + 32, num7 - 15),
            (i + 32, num7 - 9),
            (i + 22, num7 - 35),
            (i + 22, num7 - 29),
            (i, num7 - 48),
        ] {
            assert!(
                has_platform(&out, px, py, pots, 0.75, potions, true),
                "tower shelf record at ({px}, {py})"
            );
        }

        // Regular: 3 top windows + 2 (9-wide) + 2 (7-wide) + 1 = 8;
        // mosaic arms: 1 mosaic + 5 basic = 6.
        let expected_windows = if wt == 0 { 8 } else { 6 };
        assert_eq!(out.window_bounds.len(), expected_windows);
        for &(l, t, rr, b) in &out.window_bounds {
            assert!(l < rr && t < b);
            assert!(l >= 120 && rr <= 201 && t >= 80 && b <= 180);
        }
        assert!(out.shared_bounds_rect.is_none());

        // Rewrite loop + shell rewrite: inside |n| <= 35 the rows 0..=30 are
        // wall-only (`ChangeWallType(resetTile: true)`, `:302-305`); the
        // BlockActuated base pillars sit at n = ±18 and ±28 (`:367-385`), so
        // probe n = 12 clear of them.
        let inner = w.tile(i, num7).copied().unwrap();
        assert!(!inner.active() && inner.wall == 7, "centre: {inner:?}");
        let flank = w.tile(i + 12, num7).copied().unwrap();
        assert!(!flank.active() && flank.wall == 7, "flank: {flank:?}");

        // Outer pillar cap: tile 215 (3x2) at `(i + 24, num7 - 90 - 11)` =
        // (184, 69) with the 245 fence wall two cells left on row 68.
        for &(x, y) in &[(183, 68), (184, 68), (185, 68), (183, 69), (184, 69), (185, 69)] {
            let t = w.tile(x, y).copied().unwrap();
            assert!(t.active() && t.kind == 215, "tile 215 at ({x}, {y}): {t:?}");
        }
        assert_eq!(w.tile(182, 68).map_or(0, |t| t.wall), 245);
        assert_eq!(w.tile(184, 69).map_or(0, |t| t.wall), 245);

        // Fence line at `num7 - 90 - 1 = 79`: PlaceWall 245 on empty walls.
        assert_eq!(w.tile(150, 79).map_or(0, |t| t.wall), 245);

        // Right staircase (`GenerateDungeonStairs(i + 40 = 200, num7, +1, 100)`):
        // column 201 starts at `num7 + num4 = 172`; row 172 keeps wall 0, the
        // next row takes the brick wall 7 (row + j + num4 quirk), tile 41.
        let stair = w.tile(201, 173).copied().unwrap();
        assert!(
            stair.active() && stair.kind == 41 && stair.wall == 7,
            "stair brick: {stair:?}"
        );

        // Doorways at `i - 39 = 121` / `i - 36 = 124` (left side; the left
        // pillar top at row num7 - 3 is active brick and supports the door).
        for x in [i - 39, i - 36] {
            let door = w.tile(x, num7).copied().unwrap();
            assert!(door.active() && door.kind == 10, "doorway at ({x}, {num7}): {door:?}");
        }
    }

    /// A06-0009: `DungeonWindowMosaic` — Skeletron keeps the 2x1 hitbox
    /// `(placeX, placeY, placeX+1, placeY+1)` (never touches `Bounds`),
    /// MoonLord grows its `Bounds` over both side eyes and the mid eye to
    /// `(29, 25, 51, 51)` around `(40, 40)`; both write the glass/edge walls.
    #[test]
    fn a06_0009_window_mosaic_bounds_and_walls() {
        let style = blue_style();
        let mut w = air_world(80, 80, 20.0);
        let mut skel = MosaicWindowSettings {
            closed: false,
            mosaic_type: WindowType::SkeletronMosaic,
            override_glass_type: 89,
            override_glass_paint: 26,
        };
        let hb = window_mosaic(&mut w, &style, &skel, 40, 40);
        assert_eq!(hb, (40, 40, 41, 41));
        // Skull interior is glass (override 89); the left rim cell (i = 0,
        // j = 7) writes the edge wall at (placeX - 8 - 1, placeY).
        assert_eq!(w.tile(40, 40).map_or(0, |t| t.wall), 89);
        assert_eq!(w.tile(31, 40).map_or(0, |t| t.wall), 8);
        // Closed + no override uses the closed glass wall 96.
        skel.closed = true;
        skel.override_glass_type = -1;
        let mut wc = air_world(80, 80, 20.0);
        let hbc = window_mosaic(&mut wc, &style, &skel, 40, 40);
        assert_eq!(hbc, (40, 40, 41, 41));
        assert_eq!(wc.tile(40, 40).map_or(0, |t| t.wall), 96);

        let mut w2 = air_world(80, 80, 20.0);
        let moon = MosaicWindowSettings {
            closed: false,
            mosaic_type: WindowType::MoonLordMosaic,
            override_glass_type: 91,
            override_glass_paint: -1,
        };
        let hb2 = window_mosaic(&mut w2, &style, &moon, 40, 40);
        // left 29 (side-eye edge at num8 - 1 with num8 = 30), top 25
        // (mid-eye edge at num14 - 1 with num14 = 26), right 51, bottom 52
        // (side-eye `num9 + 1` at `placeY + 7 + 5 + 1`).
        assert_eq!(hb2, (29, 25, 51, 52));
        // Mid-eye cell (n = 3, num12 = 0) at (40, 26) is glass 91; its upper
        // edge at (40, 25) is the edge wall 8.
        assert_eq!(w2.tile(40, 26).map_or(0, |t| t.wall), 91);
        assert_eq!(w2.tile(40, 25).map_or(0, |t| t.wall), 8);
    }

    /// A06-0009: `DungeonWindowBasic` — 5x24 window at (40, 40): the hitbox is
    /// the cell writes + one-cell rim `(37, 27, 43, 52)`; the centre row and
    /// column are edge walls, the rest glass; the bottom rim gets the tile-19
    /// platform (frameY = style * 18) and the pass stream advances by the
    /// `GetWindowPlatformStyle` `Next(1)` draw (blue colour → item 1386 →
    /// `placeStyle` 8 → frameY 144).
    #[test]
    fn a06_0009_window_basic_bounds_platform_and_style_draw() {
        let style = blue_style();
        let mut w = air_world(80, 80, 20.0);
        let basic = BasicWindowSettings {
            width: 5,
            height: 24,
            closed: false,
            override_glass_type: -1,
            override_glass_paint: -1,
        };
        let mut r = HallSeed::new(0x77);
        let hb = window_basic(&mut w, &mut r, &style, &basic, 40, 40);
        assert_eq!(hb, (37, 27, 43, 52));
        // Column i = width / 2 is the edge wall; row j = height / 2 too.
        assert_eq!(w.tile(40, 40).map_or(0, |t| t.wall), 8);
        assert_eq!(w.tile(39, 40).map_or(0, |t| t.wall), 8);
        // (39, 39) is i = 1, j = 11: neither centre → glass 91.
        assert_eq!(w.tile(39, 39).map_or(0, |t| t.wall), 91);
        // Bottom rim platform at (39, 52): tile 19, frameY 8 * 18 = 144.
        let plat = w.tile(39, 52).copied().unwrap();
        assert!(plat.active() && plat.kind == 19 && plat.frame_y == 144, "{plat:?}");
        // The `GetWindowPlatformStyle` draw is `Next(1)` on the pass stream.
        let mut probe = HallSeed::new(0x77);
        let _ = probe.next(1);
        assert_eq!(r.next_i32(), probe.next_i32());
    }
}
