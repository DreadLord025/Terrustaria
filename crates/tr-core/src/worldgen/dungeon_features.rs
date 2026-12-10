//! The dungeon's global feature passes that run after the crawl —
//! `DungeonCrawler.MakeDungeon`'s tail (`DungeonCrawler.cs:463-505`).
//!
//! The port's crawler (`worldgen::dungeon`) writes brick/wall/carved cells
//! directly, so there are no `DungeonRoom`/`DungeonHall` objects for the
//! feature passes to hang off. [`DungeonFootprint`] recovers the one piece of
//! state they need from the written cells — the bounding box of the dungeon
//! (`DungeonBounds.SetBounds`, grown per hall and room) — and each pass below
//! is a port of its `DungeonGlobal*` counterpart.
//!
//! The passes wired here are Spikes, wall variants, Lights, Traps, ground
//! furniture, Paintings and Banners (see `dungeon::generate_dungeon`'s feature
//! tail); the doors/platforms are driven by the crawler's room/hall records
//! (`dungeon::place_doors`/`place_platforms`), and the chests/bookshelves live
//! in `dungeon`/`dungeon_room_content`.
//!
//! [`DungeonFootprint::can_generate_at`] is the two-term part of
//! `DungeonData.CanGenerateFeatureAt` (`DungeonData.cs:124-166`): the
//! world-bounds (`InWorld(x, y, 5)`) and `wall != 350` terms.
//! [`DungeonFootprint::can_generate_at_feature`] adds the `dungeonEntrance`
//! term for callers that know their `IDungeonFeature` identity (the chest gate
//! does). The remaining terms have no data in the port's model: the
//! `protectedDungeonBounds` list is never populated (`DungeonData.cs:30` only
//! initialises it), the generated-feature term only applies to per-room
//! `DungeonFeature` objects the port's crawler never builds, and for a global
//! feature the room term reduces to `DungeonGenerationStyleData.
//! CanGenerateFeatureAt` (base `true`, `DungeonGenerationStyleData.cs:97-100`;
//! only the Shimmer/LivingWood/Beehive/Temple overrides refuse, and none of
//! them names a global chest feature).

use crate::tile::{Tile, FLAG_ACTIVE, FLAG_HALF_BRICK};
use crate::world::World;

use super::dungeon::HallSeed;

/// `TileID.Spike` — the wooden dungeon spike.
pub const SPIKE: u16 = 48;
/// `TileID.WoodenSpike` — the dual-dungeon (blue dungeon) spike.
pub const WOODEN_SPIKE: u16 = 232;
/// `WallID.LihzahrdBrickUnsafe`-adjacent wall the feature passes refuse
/// (`DungeonData.CanGenerateFeatureAt`, `DungeonData.cs:130`).
pub const UNBREAKABLE_WALL: u16 = 350;

/// The `IDungeonFeature` identities `DungeonData.CanGenerateFeatureAt`'s
/// entrance term distinguishes (`DungeonEntrance.cs:39-46`,
/// `DomeDungeonEntrance.cs:31-38`, `TowerDungeonEntrance.cs:31-38`). Only the
/// global passes the port runs are named; every other feature falls through
/// `Other` (no entrance refuses it).
///
/// The chest gate is the only caller today; the other identities are kept so
/// the term mirrors the C# override table and a future pass can opt in without
/// re-deriving it.
#[expect(
    dead_code,
    reason = "only the basic-chest gate threads its feature identity today"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FeatureKind {
    BasicChests,
    BiomeChests,
    Bookshelves,
    Paintings,
    Spikes,
    Other,
}

/// The dungeon's bounding box, as `DungeonBounds` tracks it — `Left`/`Right`/
/// `Top`/`Bottom`. `MakeDungeon` inflates it by 25 before the lights pass
/// (`:492`), which the spikes pass runs before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DungeonFootprint {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
    /// `DungeonData.wallVariants[0]` — the wall the feature passes test
    /// against (`DungeonGlobalSpikes.cs:30`).
    pub wall: u16,
    /// `genVars.brickCrackedTileType` — never a spike support
    /// (`Spikes_CanSupportSpike`, `:243`).
    pub cracked: u16,
}

impl DungeonFootprint {
    /// Recover a box from the cells the crawl painted: every dungeon-wall
    /// cell inside `region` (the crawler's own search window).
    ///
    /// **Not** `data.dungeonBounds` — D3: the C# bounds is the union of the
    /// hall/room *outer* boxes (`LegacyDungeonHall.cs:598-605`,
    /// `LegacyDungeonRoom.cs:160-168`), which `dungeon::generate_dungeon` now
    /// carries out directly (`accumulated_dungeon_bounds`). This wall-cell
    /// bounding box is retained only as a scan-region helper.
    pub fn scan(
        world: &World,
        region: (i32, i32, i32, i32),
        wall: u16,
        cracked: u16,
    ) -> Option<Self> {
        let (x0, y0, x1, y1) = region;
        let (mut left, mut right) = (i32::MAX, i32::MIN);
        let (mut top, mut bottom) = (i32::MAX, i32::MIN);
        for y in y0.max(0)..y1.min(world.height) {
            for x in x0.max(0)..x1.min(world.width) {
                if world.tiles[world.index(x, y)].wall == wall {
                    left = left.min(x);
                    right = right.max(x);
                    top = top.min(y);
                    bottom = bottom.max(y);
                }
            }
        }
        if left > right {
            return None;
        }
        Some(DungeonFootprint {
            left,
            right,
            top,
            bottom,
            wall,
            cracked,
        })
    }

    /// `DungeonData.CanGenerateFeatureAt`'s ported terms. `pub(crate)`:
    /// the room-content slice's Bookshelves pass reads the same gate
    /// (`dungeon_room_content::bookshelves`).
    pub(crate) fn can_generate_at(&self, world: &World, x: i32, y: i32) -> bool {
        if !in_world(world, x, y, 5) {
            return false;
        }
        world.tiles[world.index(x, y)].wall != UNBREAKABLE_WALL
    }

    /// [`Self::can_generate_at`] plus the `dungeonEntrance` term
    /// (`DungeonData.cs:134-137`): a cell inside the entrance rectangle is
    /// refused when that entrance's `CanGenerateFeatureAt` says so for
    /// `feature` (`FeatureKind`). The rectangle is the same `(left, top,
    /// right, bottom)` stand-in the wall-variant/lights passes carry; `right`/
    /// `bottom` are exclusive, matching `DungeonBounds.Contains`
    /// (`DungeonBounds.cs:169-176`).
    pub(crate) fn can_generate_at_feature(
        &self,
        world: &World,
        x: i32,
        y: i32,
        feature: FeatureKind,
        entrance: Option<(i32, i32, i32, i32)>,
        entrance_type: super::dungeon::DungeonEntranceType,
    ) -> bool {
        if !self.can_generate_at(world, x, y) {
            return false;
        }
        if let Some((left, top, right, bottom)) = entrance {
            if x >= left
                && x < right
                && y >= top
                && y < bottom
                && !entrance_allows(entrance_type, feature)
            {
                return false;
            }
        }
        true
    }

    /// `DungeonGlobalSpikes.Spikes_CanSupportSpike` (`:230-245`).
    fn can_support_spike(&self, world: &World, x: i32, y: i32) -> bool {
        if !in_world(world, x, y, 0) {
            return false;
        }
        let t = world.tiles[world.index(x, y)];
        if !t.active() {
            return false;
        }
        // `Main.tileFrameImportant[tile.type]` is a *static* TileID table in
        // the C#; the port's `World.frame_important` is a per-world mirror of
        // the placed objects (`framing.rs` clones it), and the dungeon's own
        // `fill_brick` marks every brick it writes in it. Ask the tile data
        // table instead, so a brick is (correctly) not frame-important.
        if frame_important_kind(t.kind) || crate::tileobject::tile_cut(t.kind) {
            return false;
        }
        // `DungeonUtils.IsConsideredCrackedDungeonTile` (`DungeonGlobalSpikes.cs:240`)
        // tests `genVars.isCrackedBrick[type]` = all of `TileID.Sets.CrackedBricks`
        // (481/482/483), not just the current colour's cracked tile (F1).
        !CRACKED_BRICKS.contains(&t.kind)
    }
}

/// `DungeonEntrance.CanGenerateFeatureAt` (`DungeonEntrance.cs:39-46`) and the
/// Dome/Tower overrides (`DomeDungeonEntrance.cs:31-38`,
/// `TowerDungeonEntrance.cs:31-38`): the buried (Legacy) entrance refuses only
/// the biome-chest pass inside its bounds; a precalculated Dome/Tower entrance
/// also refuses bookshelves, paintings and spikes.
fn entrance_allows(
    entrance_type: super::dungeon::DungeonEntranceType,
    feature: FeatureKind,
) -> bool {
    if feature == FeatureKind::BiomeChests {
        return false;
    }
    match entrance_type {
        super::dungeon::DungeonEntranceType::Dome | super::dungeon::DungeonEntranceType::Tower => {
            !matches!(
                feature,
                FeatureKind::Bookshelves | FeatureKind::Paintings | FeatureKind::Spikes
            )
        }
        super::dungeon::DungeonEntranceType::Legacy => true,
    }
}

/// `Main.tileFrameImportant[type]` from the port's static tile-object table.
fn frame_important_kind(kind: u16) -> bool {
    crate::tileobject::def_for_tile(kind).is_some_and(|d| d.frame_important)
}

fn in_world(world: &World, x: i32, y: i32, margin: i32) -> bool {
    x >= margin && y >= margin && x < world.width - margin && y < world.height - margin
}

fn active(world: &World, x: i32, y: i32) -> bool {
    in_world(world, x, y, 0) && world.tiles[world.index(x, y)].active()
}

fn wall_is(world: &World, x: i32, y: i32, wall: u16) -> bool {
    in_world(world, x, y, 0) && world.tiles[world.index(x, y)].wall == wall
}

/// `Main.tile[x, y].type = type` — retype an existing tile, active flag left
/// alone (`DungeonGlobalSpikes.cs:78`, `:105`).
fn set_kind(world: &mut World, x: i32, y: i32, kind: u16) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    world.tiles[i].kind = kind;
    mark_important(world, kind);
}

/// `Clear(TileDataType.Slope); type; active(true)` — a brand-new spike tile
/// (`DungeonGlobalSpikes.cs:81-84`).
fn make_spike(world: &mut World, x: i32, y: i32, kind: u16) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    world.tiles[i].kind = kind;
    world.tiles[i].flags |= FLAG_ACTIVE;
    // `Clear(TileDataType.Slope)` clears the half-brick flag too
    // (`Tile.cs:130-134`, `DungeonGlobalSpikes.cs:83-85`) — D7/F8.
    world.tiles[i].set_slope(0);
    world.tiles[i].flags &= !FLAG_HALF_BRICK;
    mark_important(world, kind);
}

fn mark_important(world: &mut World, kind: u16) {
    if world.frame_important.len() > kind as usize {
        world.frame_important[kind as usize] = true;
    }
}

/// `DungeonGlobalSpikes.Spikes` (`DungeonGlobalSpikes.cs:31-244`).
///
/// Two identical-shaped passes: the first turns the *floors* it finds into
/// spike runs (walking the scan tile vertically to a solid tile, then growing
/// a horizontal run of 5..=12, each column up to three tiles tall); the second
/// does the ceilings (walking horizontally to a solid tile, then growing a
/// vertical run).
///
/// `good_world` is `WorldGen.getGoodWorldGen` (the fixed-boi seed), which
/// triples the count (`:32-35`). `global_feature_scalar` is
/// `DungeonData.globalFeatureScalar`, 1.0 for a legacy dungeon (`:363`).
///
/// W4-f24 R3: `drunk`/`no_surface` are `WorldGen.drunkWorldGen` /
/// `SecretSeed.noSurface.Enabled`; `gen_pos_y` is the caller's start row
/// (`generate_dungeon`'s `top`, the C# `generatingDungeonPositionY` proxy —
/// the C# moves it to the topmost room at `DungeonCrawler.cs:399-400`; the
/// walk's room/hall records exist in `dungeon` but are not threaded into
/// this pass). The scan-row
/// arms are ASYMMETRIC in the C#: the floor half redrags under
/// `drunk || noSurface` (`:41-44`), the ceiling half under `noSurface`
/// ONLY (`:138-141`) — and both REDRAW (the first `Next` is consumed
/// either way, the double-draw quirk kept verbatim). A classic world
/// burns the same single draw per attempt as before.
///
/// Returns the number of runs placed (the C#'s `num5`), for tests.
pub fn place_spikes(
    world: &mut World,
    fp: &DungeonFootprint,
    world_surface: f64,
    global_feature_scalar: f64,
    good_world: bool,
    drunk: bool,
    no_surface: bool,
    gen_pos_y: i32,
    r: &mut HallSeed,
) -> usize {
    if fp.right <= fp.left || fp.bottom <= fp.top {
        return 0;
    }
    if (world_surface as i32) + 25 >= fp.bottom {
        return 0; // the C# would draw `Next(lo, hi)` with `lo >= hi`.
    }
    // The redrawn range's own empty-range guard (the same convention).
    if (drunk || no_surface) && gen_pos_y + 25 >= fp.bottom {
        return 0;
    }
    let num2 = world.width as f32 / 4200.0;
    // `(int)((double)(42f * num2) * Math.Max(1.0, scalar * 0.25))` — the
    // constant product is computed in f32 (`DungeonGlobalSpikes.cs:31`), then
    // widened; the max is not `mul_add` (that would floor to 0.25 and lose the
    // `Max`).
    let mut num6 = ((42.0f32 * num2) as f64 * (1.0f64).max(global_feature_scalar * 0.25)) as i32;
    if good_world {
        num6 *= 3;
    }
    let mut total = spikes_floor(world, fp, world_surface, num6, drunk || no_surface, gen_pos_y, r);
    total += spikes_ceiling(world, fp, world_surface, num6, no_surface, gen_pos_y, r);
    total
}

/// The C#'s first `while (num5 < num6)` — floor spikes (`:36-129`).
fn spikes_floor(
    world: &mut World,
    fp: &DungeonFootprint,
    world_surface: f64,
    num6: i32,
    redraw_from_gen_pos: bool,
    gen_pos_y: i32,
    r: &mut HallSeed,
) -> usize {
    let mut num3 = 0;
    let num4 = 1000;
    let mut num5 = 0usize;
    while num5 < num6.max(0) as usize {
        num3 += 1;
        let x0 = r.range(fp.left as u32, fp.right as u32) as i32;
        let mut y = r.range(world_surface as u32 + 25, fp.bottom as u32) as i32;
        // `:41-44`: `if (drunkWorldGen || noSurface.Enabled)` REDRAWS the
        // row from `generatingDungeonPositionY + 25` — the first draw above
        // is consumed either way (the double-draw quirk).
        if redraw_from_gen_pos {
            y = r.range(gen_pos_y as u32 + 25, fp.bottom as u32) as i32;
        }
        let start_x = x0;
        let mut kind = SPIKE;
        let mut flag = true;
        let flag2 = wall_is(world, x0, y, fp.wall);
        if wall_is(world, x0, y, 87) {
            kind = WOODEN_SPIKE;
            flag = false;
        }
        if flag2 && !active(world, x0, y) {
            let mut step = 1;
            if r.next(2) == 0 {
                step = -1;
            }
            // `for (; !Main.tile[x, i].active(); i += num9) {}`.
            while in_world(world, x0, y, 0) && !active(world, x0, y) {
                y += step;
            }
            if active(world, x0 - 1, y)
                && active(world, x0 + 1, y)
                && fp.can_support_spike(world, x0 - 1, y)
                && !active(world, x0 - 1, y - step)
                && !active(world, x0 + 1, y - step)
            {
                num5 += 1;
                // Left arm (`:68-91`).
                let mut budget = r.range(5, 13) as i32;
                let mut x = x0;
                while active(world, x - 1, y)
                    && fp.can_support_spike(world, x - 1, y)
                    && active(world, x, y + step)
                    && active(world, x, y)
                    && !active(world, x, y - step)
                    && budget > 0
                {
                    if !fp.can_generate_at(world, x, y) || !fp.can_generate_at(world, x, y - step) {
                        x -= 1;
                        budget = 0;
                        continue;
                    }
                    set_kind(world, x, y, kind);
                    if !active(world, x - 1, y - step) && !active(world, x + 1, y - step) {
                        make_spike(world, x, y - step, kind);
                        if flag {
                            make_spike(world, x, y - step * 2, kind);
                        }
                    }
                    x -= 1;
                    budget -= 1;
                }
                // Right arm (`:92-124`).
                budget = r.range(5, 13) as i32;
                x = start_x + 1;
                while active(world, x + 1, y)
                    && fp.can_support_spike(world, x + 1, y)
                    && active(world, x, y + step)
                    && active(world, x, y)
                    && !active(world, x, y - step)
                    && budget > 0
                {
                    if !fp.can_generate_at(world, x, y) || !fp.can_generate_at(world, x, y - step) {
                        x += 1;
                        budget = 0;
                        continue;
                    }
                    set_kind(world, x, y, kind);
                    if !active(world, x - 1, y - step) && !active(world, x + 1, y - step) {
                        make_spike(world, x, y - step, kind);
                        if flag {
                            make_spike(world, x, y - step * 2, kind);
                        }
                    }
                    x += 1;
                    budget -= 1;
                }
            }
        }
        if num3 > num4 {
            num3 = 0;
            num5 += 1;
        }
    }
    num5
}

/// The C#'s second `while (num5 < num6)` — ceiling spikes (`:133-244`): the
/// scan tile walks *horizontally* to a wall and the run grows vertically.
fn spikes_ceiling(
    world: &mut World,
    fp: &DungeonFootprint,
    world_surface: f64,
    num6: i32,
    no_surface: bool,
    gen_pos_y: i32,
    r: &mut HallSeed,
) -> usize {
    let mut num3 = 0;
    let num4 = 1000;
    let mut num5 = 0usize;
    while num5 < num6.max(0) as usize {
        num3 += 1;
        let mut x = r.range(fp.left as u32, fp.right as u32) as i32;
        let y0 = r.range(world_surface as u32 + 25, fp.bottom as u32) as i32;
        // `:138-141`: the ceiling redraw reads `noSurface` ONLY — the
        // floor's `drunkWorldGen ||` conjunct (`:41`) is absent here, the
        // C# asymmetry kept verbatim.
        let y0 = if no_surface {
            r.range(gen_pos_y as u32 + 25, fp.bottom as u32) as i32
        } else {
            y0
        };
        let start_y = y0;
        let mut kind = SPIKE;
        let mut flag = true;
        let flag2 = wall_is(world, x, y0, fp.wall);
        if wall_is(world, x, y0, 87) {
            kind = WOODEN_SPIKE;
            flag = false;
        }
        if flag2 && !active(world, x, y0) {
            let mut step = 1;
            if r.next(2) == 0 {
                step = -1;
            }
            // `for (; j > 5 && j < Main.maxTilesX - 5 && !tile[j, i].active(); j += num13) {}`.
            while x > 5 && x < world.width - 5 && !active(world, x, y0) {
                x += step;
            }
            if active(world, x, y0 - 1)
                && active(world, x, y0 + 1)
                && fp.can_support_spike(world, x, y0 - 1)
                && !active(world, x - step, y0 - 1)
                && !active(world, x - step, y0 + 1)
            {
                num5 += 1;
                // Up arm (`:157-186`).
                let mut budget = r.range(5, 13) as i32;
                let mut y = y0;
                while active(world, x, y - 1)
                    && fp.can_support_spike(world, x, y - 1)
                    && active(world, x + step, y)
                    && active(world, x, y)
                    && !active(world, x - step, y)
                    && budget > 0
                {
                    if !fp.can_generate_at(world, x, y) || !fp.can_generate_at(world, x - step, y) {
                        y -= 1;
                        budget = 0;
                        continue;
                    }
                    set_kind(world, x, y, kind);
                    if !active(world, x - step, y - 1) && !active(world, x - step, y + 1) {
                        make_spike(world, x - step, y, kind);
                        if flag {
                            make_spike(world, x - step * 2, y, kind);
                        }
                    }
                    y -= 1;
                    budget -= 1;
                }
                // Down arm (`:187-235`).
                budget = r.range(5, 13) as i32;
                y = start_y + 1;
                while active(world, x, y + 1)
                    && fp.can_support_spike(world, x, y + 1)
                    && active(world, x + step, y)
                    && active(world, x, y)
                    && !active(world, x - step, y)
                    && budget > 0
                {
                    if !fp.can_generate_at(world, x, y) || !fp.can_generate_at(world, x - step, y) {
                        y += 1;
                        budget = 0;
                        continue;
                    }
                    set_kind(world, x, y, kind);
                    if !active(world, x - step, y - 1) && !active(world, x - step, y + 1) {
                        make_spike(world, x - step, y, kind);
                        if flag {
                            make_spike(world, x - step * 2, y, kind);
                        }
                    }
                    y += 1;
                    budget -= 1;
                }
            }
        }
        if num3 > num4 {
            num3 = 0;
            num5 += 1;
        }
    }
    num5
}


/// `Main.tileDungeon` (`Main.cs:7992-7997`) — the six dungeon bricks, the
/// cracked variants **excluded** (`TileID.Sets.CrackedBricks` is a different
/// table, `TileID.cs:498`).
pub const DUNGEON_TILES: &[u16] = &[41, 43, 44, 677, 678, 679];
/// `Main.wallDungeon` (`Main.cs:10598-10604`): the three base dungeon walls
/// and their six painted variants.
pub const DUNGEON_WALLS: &[u16] = &[7, 8, 9, 94, 95, 96, 97, 98, 99];

/// `DungeonUtils.IsConsideredDungeonTile` (`DungeonUtils.cs:1809-1830`) for a
/// single-dungeon world.
pub fn is_dungeon_tile(kind: u16) -> bool {
    DUNGEON_TILES.contains(&kind)
}

/// `DungeonUtils.IsConsideredDungeonWall` (`:1894-1915`).
pub fn is_dungeon_wall(wall: u16) -> bool {
    DUNGEON_WALLS.contains(&wall)
}

/// The style rolls `SetupDungeonDataVariables` makes for the dungeon's lights
/// (`DungeonCrawler.cs:213-280`): the three wall variants of the colour, the
/// three distinct lantern styles (`Next(7)` with the C#'s dedupe loops) and
/// `chandelierItemType`'s placement style (`DerivedPlacementDetails` for the
/// items 2652/2653/2654 = tile 34, styles 27/28/29).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DungeonLightStyles {
    pub wall_variants: [u16; 3],
    pub lantern: [i32; 3],
    pub chandelier_style: i32,
    /// `shelfStyles` (`DungeonCrawler.cs:256-267`) — drawn FIRST in the C#
    /// `SetupDungeonDataVariables` order.
    pub shelf: [i32; 3],
    /// `useSkewedDungeonEntranceHalls = genRand.Next(4) == 0`
    /// (`DungeonCrawler.cs:287`), drawn after the two style arrays. Consumed by
    /// the Legacy (un-precalculated) entrance-hall slant clamp
    /// (`LegacyEntranceDungeonHall.cs:62-83`); the port's precalculated walk
    /// never reads it, so it stays the D-4 Legacy-arm flag.
    pub use_skewed: bool,
}

impl DungeonLightStyles {
    /// `wall` is `genVars.brickWallType`; `chandelier_style` is the colour's
    /// `chandelierItemType` mapped through `Item.cs:25774-25783`
    /// (2652/2653/2654 -> 27/28/29). The C# derives it from `dungeonColor`
    /// (`DungeonCrawler.cs:236-254`), NOT from the (drunk-rerolled) wall.
    pub fn roll(wall: u16, chandelier_style: i32, r: &mut HallSeed) -> Self {
        // `switch (brickWallType)`, `DungeonCrawler.cs:213-231`.
        let wall_variants = match wall {
            8 => [8, 98, 99],
            9 => [9, 96, 97],
            _ => [7, 94, 95],
        };
        // `:256-267` — shelf styles first.
        let shelf = super::dungeon_room_content::roll_shelf_styles(r);
        // `:268-279` — lantern styles.
        let mut lantern = [0i32; 3];
        lantern[0] = r.next(7) as i32;
        lantern[1] = r.next(7) as i32;
        while lantern[1] == lantern[0] {
            lantern[1] = r.next(7) as i32;
        }
        lantern[2] = r.next(7) as i32;
        while lantern[2] == lantern[0] || lantern[2] == lantern[1] {
            lantern[2] = r.next(7) as i32;
        }
        // `:287` — the skewed-entrance flag.
        let use_skewed = r.next(4) == 0;
        DungeonLightStyles {
            wall_variants,
            lantern,
            chandelier_style,
            shelf,
            use_skewed,
        }
    }
}

fn kind_at(world: &World, x: i32, y: i32) -> u16 {
    if !in_world(world, x, y, 0) {
        return 0;
    }
    world.tiles[world.index(x, y)].kind
}

/// `Main.tileSolid[kind]` inside the crawl window the feature passes run in:
/// `MakeDungeon` opens with `WorldGen.SetCrackedBrickSolidity(solid: false)`
/// (`DungeonCrawler.cs:350`) and does not restore it before the passes end, so
/// 481-483 read non-solid. The static [`crate::tiledata::TILE_SOLID`] boot
/// value is the post-smooth `true`, so the window is applied explicitly here
/// (the same model as `dungeon_room_content::CrackedSolidity`).
fn solid_kind(kind: u16) -> bool {
    super::dungeon_room_content::CrackedSolidity(false).solid_kind(kind)
}

/// `WorldGen.SolidTile` (`WorldGen.cs:69957-69969`): active, solid,
/// non-solid-top, not a half brick, no slope.
fn solid(world: &World, x: i32, y: i32) -> bool {
    if !in_world(world, x, y, 0) {
        return false;
    }
    let t = &world.tiles[world.index(x, y)];
    t.active()
        && !t.inactive()
        && solid_kind(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
}

/// `Collision.CanHit(Point,16,16,Point,16,16)` (`Collision.cs:386-479`): the
/// caller passes tile-centre offsets (`num * 16`, `:187`), so the boxes reduce
/// to the tile coordinates. Step one tile at a time toward the target and fail
/// only when **both** flanking tiles of the stepped cell are solid; the walk
/// then continues while the current cell is not solid, and returns false once
/// it reaches one.
fn can_hit(world: &World, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
    let max_x = (world.width - 1).max(1);
    let max_y = (world.height - 40).max(1);
    let mut x1 = x1.clamp(1, max_x);
    let mut y1 = y1.clamp(1, max_y);
    let x2 = x2.clamp(1, max_x);
    let y2 = y2.clamp(1, max_y);
    loop {
        if x1 == x2 && y1 == y2 {
            return true;
        }
        let dx = (x1 - x2).abs();
        let dy = (y1 - y2).abs();
        if dx > dy {
            x1 = if x1 >= x2 { x1 - 1 } else { x1 + 1 };
            if !in_world(world, x1, y1 - 1, 0) || !in_world(world, x1, y1 + 1, 0) {
                return false;
            }
            if solid(world, x1, y1 - 1) && solid(world, x1, y1 + 1) {
                return false;
            }
        } else {
            y1 = if y1 >= y2 { y1 - 1 } else { y1 + 1 };
            if !in_world(world, x1 - 1, y1, 0) || !in_world(world, x1 + 1, y1, 0) {
                return false;
            }
            if solid(world, x1 - 1, y1) && solid(world, x1 + 1, y1) {
                return false;
            }
        }
        if !in_world(world, x1, y1, 0) {
            return false;
        }
        let t = &world.tiles[world.index(x1, y1)];
        let passable = t.inactive()
            || !t.active()
            || !solid_kind(t.kind)
            || crate::tiledata::TILE_SOLID_TOP.has(t.kind);
        if !passable {
            return false;
        }
    }
}

/// `WorldGen.Place1x2Top` (`WorldGen.cs:46681-46704`): a lantern hanging under
/// a solid tile, two rows tall, `style * 36` into the sheet.
fn place_1x2_top(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if !in_world(world, x, y, 0) || !in_world(world, x, y + 1, 0) {
        return;
    }
    let t = &world.tiles[world.index(x, y - 1)];
    let above_ok = t.active()
        && !t.inactive()
        && solid_kind(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind);
    if above_ok && !active(world, x, y + 1) {
        let frame_y = (style * 36) as i16;
        for (row, fy) in [(y, frame_y), (y + 1, frame_y + 18)] {
            let i = world.index(x, row);
            world.tiles[i].kind = kind;
            world.tiles[i].flags |= FLAG_ACTIVE;
            world.tiles[i].frame_x = 0;
            world.tiles[i].frame_y = fy;
            mark_important(world, kind);
        }
    }
}

/// `WorldGen.PlaceChand` (`WorldGen.cs:52721-52800`): the 3x3 chandelier.
fn place_chand(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if !in_world(world, x - 1, y, 0) || !in_world(world, x + 1, y + 2, 0) {
        return;
    }
    let mut ok = true;
    for i in (x - 1)..=(x + 1) {
        for j in y..=(y + 2) {
            if active(world, i, j) {
                ok = false;
            }
        }
    }
    let t = &world.tiles[world.index(x, y - 1)];
    let above = t.active()
        && !t.inactive()
        && solid_kind(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind);
    if !above {
        ok = false;
    }
    if !ok {
        return;
    }
    let num2 = style / 36 * 18 * 6;
    let mut num3 = style * 18 * 3;
    if num2 >= 108 {
        num3 -= 54 * (num2 / 108) * 37;
    }
    for row in 0..3i32 {
        for col in 0..3i32 {
            let i = world.index(x - 1 + col, y + row);
            world.tiles[i].kind = kind;
            world.tiles[i].flags |= FLAG_ACTIVE;
            world.tiles[i].frame_x = (num2 + col * 18) as i16;
            world.tiles[i].frame_y = (num3 + row * 18) as i16;
            mark_important(world, kind);
        }
    }
}

/// `DungeonGlobalLights.Lights_GenerateSwitch` (`DungeonGlobalLights.cs:187-211`):
/// find a reachable spot below the light, place a switch (136), wire the
/// L-shaped path to the light's tile and sometimes flip the light's frames
/// (`Next(3) > 0`).
fn lights_generate_switch(world: &mut World, x: i32, y: i32, r: &mut HallSeed) {
    for _ in 0..1000 {
        let sx = x + r.range(0, 25) as i32 - 12;
        let sy = y + r.range(3, 21) as i32;
        if active(world, sx, sy)
            || active(world, sx, sy + 1)
            || !is_dungeon_tile(kind_at(world, sx - 1, sy))
            || !is_dungeon_tile(kind_at(world, sx + 1, sy))
            || !can_hit(world, sx, sy, x, y)
        {
            continue;
        }
        let supported = (solid(world, sx - 1, sy) && kind_at(world, sx - 1, sy) != 10)
            || (solid(world, sx + 1, sy) && kind_at(world, sx + 1, sy) != 10)
            || solid(world, sx, sy + 1);
        if supported
            && is_dungeon_wall(world.tiles[world.index(sx, sy)].wall)
            && (is_dungeon_tile(kind_at(world, sx - 1, sy))
                || is_dungeon_tile(kind_at(world, sx + 1, sy)))
        {
            let i = world.index(sx, sy);
            world.tiles[i].kind = SWITCH;
            world.tiles[i].flags |= FLAG_ACTIVE;
            world.tiles[i].frame_x = 0;
            world.tiles[i].frame_y = 0;
            mark_important(world, SWITCH);
        }
        if !active(world, sx, sy) {
            continue;
        }
        // The wire walk: x first, then y (`DungeonGlobalLights.cs:203-216`).
        let (mut wx, mut wy) = (sx, sy);
        while wx != x || wy != y {
            world
                .wires
                .set(wx, wy, crate::wiring::WireColor::Red, true);
            if wx > x {
                wx -= 1;
            }
            if wx < x {
                wx += 1;
            }
            world
                .wires
                .set(wx, wy, crate::wiring::WireColor::Red, true);
            if wy > y {
                wy -= 1;
            }
            if wy < y {
                wy += 1;
            }
            world
                .wires
                .set(wx, wy, crate::wiring::WireColor::Red, true);
        }
        if r.next(3) > 0 {
            for row in [y, y + 1] {
                if in_world(world, x, row, 0) {
                    let i = world.index(x, row);
                    world.tiles[i].frame_x = 18;
                }
            }
        }
        break;
    }
}

/// `DungeonGlobalLights.Lights` (`DungeonGlobalLights.cs:27-181`): the
/// dungeon's lanterns (tile 42, two rows under a solid tile), chandeliers
/// (tile 34, 3x3), and a wired wall switch for each one.
///
/// `entrance` is `data.dungeonEntrance.Bounds` — the port's entrance shaft.
/// Returns the number of lights placed (the C#'s `num4`).
#[allow(clippy::too_many_arguments)]
pub fn place_lights(
    world: &mut World,
    fp: &DungeonFootprint,
    entrance: Option<(i32, i32, i32, i32)>,
    styles: &DungeonLightStyles,
    global_feature_scalar: f64,
    r: &mut HallSeed,
) -> usize {
    if fp.right <= fp.left || fp.bottom <= fp.top {
        return 0;
    }
    // `(int)((double)(28f * num) * scalar)` — the product is f32 in the C#
    // (`DungeonGlobalLights.cs:31`), then widened to the f64 scalar.
    let num2 = world.width as f32 / 4200.0;
    let num5 = ((28.0f32 * num2) as f64 * global_feature_scalar) as i32;
    let num3 = 1000;
    let mut attempts = 0;
    let mut placed = 0usize;
    while placed < num5.max(0) as usize {
        attempts += 1;
        let x = r.range(fp.left as u32, fp.right as u32) as i32;
        let y = r.range(fp.top as u32, fp.bottom as u32) as i32;
        if is_dungeon_wall(world.tiles[world.index(x, y)].wall) {
            let mut y2 = y;
            while y2 > fp.top {
                let ok = active(world, x, y2 - 1)
                    && is_dungeon_tile(kind_at(world, x, y2 - 1))
                    && fp.can_generate_at(world, x, y2)
                    && (entrance.is_some_and(|e| x >= e.0 && x < e.2 && y2 >= e.1 && y2 < e.3)
                        || is_dungeon_wall(world.tiles[world.index(x, y2)].wall));
                if !ok {
                    y2 -= 1;
                    continue;
                }
                // The 30x30 "already lit" box (`:44-58`).
                let mut flag = false;
                for i in (x - 15)..(x + 15) {
                    for j in (y2 - 15)..(y2 + 15) {
                        if in_world(world, i, j, 0) && matches!(kind_at(world, i, j), LANTERN | CHANDELIER)
                        {
                            flag = true;
                            break;
                        }
                    }
                    if flag {
                        break;
                    }
                }
                // The blocked-sides test (`:59-62`).
                if active(world, x - 1, y2)
                    || active(world, x + 1, y2)
                    || active(world, x - 1, y2 + 1)
                    || active(world, x + 1, y2 + 1)
                    || active(world, x, y2 + 2)
                {
                    flag = true;
                }
                if flag {
                    break;
                }
                // The chandelier arm (`:64-86`): a 1-in-7 roll where a 15-row
                // clearance below opens the 3x3.
                if r.next(7) == 0 {
                    let mut blocked = false;
                    for k in 0..15 {
                        if solid(world, x, y2 + k) {
                            blocked = true;
                            break;
                        }
                    }
                    if !blocked {
                        // `DungeonGlobalLights.cs:84-87`: on a painted wall
                        // (94..=105) the fallback item is 5744, whose
                        // `DerivedPlacementDetails` is tile 34 / style 53
                        // (`Item.cs:45029-45030`), not the colour's 27/28/29.
                        let mut chandelier_style = styles.chandelier_style;
                        if (94..=105).contains(&world.tiles[world.index(x, y2)].wall) {
                            chandelier_style = 53;
                        }
                        place_chand(world, x, y2, CHANDELIER, chandelier_style);
                        if kind_at(world, x, y2) == CHANDELIER {
                            attempts = 0;
                            placed += 1;
                            lights_generate_switch(world, x, y2, r);
                            break;
                        }
                    }
                }
                // The lantern arm (`:87-139`).
                let wall = world.tiles[world.index(x, y2)].wall;
                let mut style = styles.lantern[0];
                if wall == styles.wall_variants[1] {
                    style = styles.lantern[1];
                }
                if wall == styles.wall_variants[2] {
                    style = styles.lantern[2];
                }
                if r.next(3) == 0 && (94..=105).contains(&wall) {
                    style = 53;
                }
                place_1x2_top(world, x, y2, LANTERN, style);
                if kind_at(world, x, y2) == LANTERN {
                    attempts = 0;
                    placed += 1;
                    lights_generate_switch(world, x, y2, r);
                }
                break;
            }
        }
        if attempts > num3 {
            attempts = 0;
            placed += 1;
        }
    }
    placed
}

/// `TileID.Lantern` — the hanging lantern.
pub const LANTERN: u16 = 42;
/// `TileID.Chandelier`.
pub const CHANDELIER: u16 = 34;
/// `TileID.Switch` — the wired wall switch the light pass leaves behind.
pub const SWITCH: u16 = 136;


/// `DungeonGlobalWallVariants.SpreadWallDungeon`
/// (`DungeonGlobalWallVariants.cs:66-128`): a flood fill that repaints the
/// dungeon's base brick wall with one of its painted variants.
///
/// The fill stops at cells whose wall is not the base brick wall (inside the
/// entrance it must be the entrance's own brick wall), at the cursed wall
/// (244), the cave wall (62) and at `DungeonData.CanGenerateFeatureAt`
/// refusals. A solid cell takes the new wall but does not spread.
pub fn spread_wall_dungeon(
    world: &mut World,
    fp: &DungeonFootprint,
    entrance: Option<(i32, i32, i32, i32)>,
    x: i32,
    y: i32,
    wall: u16,
    dungeon_wall_only: bool,
) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let mut frontier: Vec<(i32, i32)> = vec![(x, y)];
    let mut batch: Vec<(i32, i32)> = Vec::new();
    let mut seen: std::collections::HashSet<(i32, i32)> = std::collections::HashSet::new();
    while !frontier.is_empty() {
        batch.clear();
        batch.extend(frontier.drain(..));
        while let Some((cx, cy)) = batch.pop() {
            if !in_world(world, cx, cy, 1) {
                continue;
            }
            seen.insert((cx, cy));
            let i = world.index(cx, cy);
            let cur = world.tiles[i].wall;
            if cur == 0
                || cur == wall
                || cur == 244
                || cur == 62
                || !fp.can_generate_at(world, cx, cy)
            {
                continue;
            }
            if let Some(e) = entrance {
                if cx >= e.0 && cx < e.2 && cy >= e.1 && cy < e.3 {
                    // Inside the entrance only the entrance's own brick wall
                    // converts, so the shaft keeps its first brick.
                    if cur != fp.wall {
                        continue;
                    }
                } else if dungeon_wall_only && cur != fp.wall {
                    continue;
                }
            } else if dungeon_wall_only && cur != fp.wall {
                continue;
            }
            if solid(world, cx, cy) {
                if active(world, cx, cy) {
                    world.tiles[i].wall = wall;
                }
                continue;
            }
            world.tiles[i].wall = wall;
            for (nx, ny) in [(cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)] {
                if !seen.contains(&(nx, ny)) {
                    frontier.push((nx, ny));
                }
            }
        }
    }
}

/// `DungeonGlobalWallVariants.WallVariants`
/// (`DungeonGlobalWallVariants.cs:32-64`): five rounds over the dungeon's wall
/// variants, each a disc of `Next(40, 240)` radius squared-off by the C#'s
/// own loop, seeding a `SpreadWallDungeon` fill at every dungeon-wall cell
/// inside the disc's inner 40%.
///
/// Returns the number of fills seeded (the tests' signal).
#[allow(clippy::too_many_arguments)]
pub fn wall_variants(
    world: &mut World,
    fp: &DungeonFootprint,
    entrance: Option<(i32, i32, i32, i32)>,
    wall_variants: [u16; 3],
    world_surface: f64,
    r: &mut HallSeed,
) -> usize {
    if fp.right <= fp.left || fp.bottom <= fp.top {
        return 0;
    }
    let mut seeds = 0usize;
    for _round in 0..5 {
        for &variant in wall_variants.iter() {
            let num2 = r.range(40, 240) as i32;
            let cx = r.range(fp.left as u32, fp.right as u32) as i32;
            let cy = r.range(fp.top as u32, fp.bottom as u32) as i32;
            let radius_sq = (num2 as f32 * 0.4) * (num2 as f32 * 0.4);
            for k in (cx - num2)..(cx + num2) {
                for l in (cy - num2)..(cy + num2) {
                    if (l as f64) <= world_surface || !in_world(world, k, l, 2) {
                        continue;
                    }
                    let dx = (cx - k) as f32;
                    let dy = (cy - l) as f32;
                    if dx * dx + dy * dy >= radius_sq {
                        continue;
                    }
                    if is_dungeon_wall(world.tiles[world.index(k, l)].wall) {
                        spread_wall_dungeon(world, fp, entrance, k, l, variant, true);
                        seeds += 1;
                    }
                }
            }
        }
    }
    seeds
}


/// `TileID.Sets.Boulders`-adjacent constant the trap pass needs: tile 379
/// (`TileID.GeyserTrap`) is flipped to non-solid for the duration of
/// `DungeonGlobalTraps.Traps` (`DungeonGlobalTraps.cs:38`).
const GEYSER_TRAP: u16 = 379;
/// `TileID.PressurePlates`.
const PRESSURE_PLATE: u16 = 135;
/// `TileID.Traps` — the dart trap the dungeon's plates fire.
const DART_TRAP: u16 = 137;
/// `TileID.CrackedBlueDungeonBrick`/green/pink — `Main.tileCracked`
/// (`TileID.Sets.CrackedBricks`), the "wall a dart can come out of".
const CRACKED_BRICKS: &[u16] = &[481, 482, 483];

/// `WorldGen.SolidTile` with the `Main.tileSolid[379] = false` window the trap
/// pass opens (`DungeonGlobalTraps.cs:38`), so the walk ignores geyser traps.
fn solid_for_trap(world: &World, x: i32, y: i32) -> bool {
    if !in_world(world, x, y, 0) {
        return false;
    }
    let t = &world.tiles[world.index(x, y)];
    if t.kind == GEYSER_TRAP {
        return false;
    }
    solid(world, x, y)
}

/// `WorldGen.Place1x2Top`'s sibling for a 1x1 frame-important object:
/// `WorldGen.PlaceTile(x, y, kind, style)` writes `frame_x = style * 18`.
fn place_1x1(world: &mut World, x: i32, y: i32, kind: u16, style: u16) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    world.tiles[i].kind = kind;
    world.tiles[i].flags |= FLAG_ACTIVE;
    world.tiles[i].frame_x = (style * 18) as i16;
    world.tiles[i].frame_y = 0;
    mark_important(world, kind);
}

/// `WorldGen.placeTrap_CanContinue` (`WorldGen.cs:8909-8920`) for a
/// single-dungeon world: the unbreakable dungeon wall blocks the walk (the
/// dual-dungeon half needs `GenVars.DualDungeon_AllowTrapGenerationInDungeon`,
/// which only the dual dungeon ever sets).
fn trap_can_continue(world: &World, x: i32, y: i32) -> bool {
    if !in_world(world, x, y, 0) {
        return false;
    }
    world.tiles[world.index(x, y)].wall != UNBREAKABLE_WALL
}

/// `WorldGen.IsTileNearby` (`WorldGen.cs:8862-8884`).
fn is_tile_nearby(world: &World, x: i32, y: i32, kind: u16, distance: i32) -> bool {
    let step = if kind == 235 { 3 } else { 1 };
    let mut i = x - distance;
    while i <= x + distance {
        for j in (y - distance)..=(y + distance) {
            if in_world(world, i, j, 0) && kind_at(world, i, j) == kind && active(world, i, j) {
                return true;
            }
        }
        i += step;
    }
    false
}

/// `WorldGen.CanGeneratePressurePlateAt` (`WorldGen.cs:11029-11049`).
fn can_generate_pressure_plate_at(world: &World, i: i32, j: i32) -> bool {
    if !in_world(world, i, j, 3) {
        return false;
    }
    if !solid_allow_bottom_slope(world, i, j + 1) {
        return false;
    }
    let below = &world.tiles[world.index(i, j + 1)];
    // `WorldGen.cs:11040-11043`: a boulder under the plate refuses it.
    if crate::tiledata::SET_BOULDERS.has(below.kind) {
        return false;
    }
    if below.wall == UNBREAKABLE_WALL {
        return false;
    }
    true
}

/// `WorldGen.SolidTileAllowBottomSlope` (`WorldGen.cs:70167-70190`): out of
/// world counts as solid, otherwise `active && (solid || solidTop) &&
/// (!topSlope || platform) && !halfBrick && !inActive`.
fn solid_allow_bottom_slope(world: &World, x: i32, y: i32) -> bool {
    if !in_world(world, x, y, 0) {
        return true;
    }
    let t = &world.tiles[world.index(x, y)];
    // The trap pass's `Main.tileSolid[379] = false` window
    // (`DungeonGlobalTraps.cs:32`) is folded in here: this helper is only read
    // by `CanGeneratePressurePlateAt` inside that pass.
    t.active()
        && t.kind != GEYSER_TRAP
        && (solid_kind(t.kind) || crate::tiledata::TILE_SOLID_TOP.has(t.kind))
        && (!t.top_slope()
            || (crate::tiledata::SET_PLATFORMS.has(t.kind)
                && crate::torch::platform_proper_top_frame(t.frame_x)))
        && !t.half_brick()
        && !t.inactive()
}

/// `Tile.nactive()`: active and not actuated.
fn nactive(world: &World, x: i32, y: i32) -> bool {
    in_world(world, x, y, 0) && {
        let t = &world.tiles[world.index(x, y)];
        t.active() && !t.inactive()
    }
}

/// `WorldGen.placeTrap(x2, y2, 0)` — the dart trap
/// (`WorldGen.cs:8922-9200`, case 0 only; the dungeon pass never asks for the
/// boulder/explosive variants).
///
/// The trap is a pressure plate (135) on the floor at `(x2, num)`, a dart trap
/// (137) in the wall found 5..50 tiles to one side, and the wire run between
/// them.
pub fn place_dart_trap(world: &mut World, x2: i32, y2: i32, r: &mut HallSeed) -> bool {
    if !trap_can_continue(world, x2, y2) {
        return false;
    }
    // `WorldGen.cs:8933-8936`: refuse a roll point within 100 of
    // `GenVars.shimmerPosition`. The Dungeon pass runs before the Shimmer pass
    // (`WorldGen.cs:14757` vs `:15195`), so the position is still
    // `Vector2D.Zero` (the `:7039` reset). The port has no early shimmer
    // centre to thread into this pass, so the guard is the distance from the
    // origin — the same centre the C# reads here.
    let (dx, dy) = (x2 as f64, y2 as f64);
    if (dx * dx + dy * dy).sqrt() < 100.0 {
        return false;
    }
    let mut num = y2;
    let mut near_underworld = false;
    while !solid_for_trap(world, x2, num) {
        num += 1;
        if num > world.height - 10 || !trap_can_continue(world, x2, num) {
        return false;
        }
        if num >= world.height - 300 {
            near_underworld = true;
        }
    }
    num -= 1;
    // A boulder (70) within 20 tiles already owns this corner.
    if is_tile_nearby(world, x2, num, 70, 20) {
        return false;
    }
    if !in_world(world, x2, num, 0) {
        return false;
    }
    let floor_wall = world.tiles[world.index(x2, num)].wall;
    if floor_wall == 87 || floor_wall == UNBREAKABLE_WALL {
        return false;
    }
    let at = &world.tiles[world.index(x2, num)];
    let lava_here = at.liquid > 0 && at.flags & crate::tile::FLAG_LIQUID_LAVA != 0;
    // `type` is 0 here, so both the lava and the near-underworld guards reject.
    if lava_here || near_underworld {
        return false;
    }
    if !in_world(world, x2, num, 3) {
        return false;
    }
    // The 3x3 box over the plate must be free (`WorldGen.cs:9026`): rows
    // `num`, `num-1`, `num-2` — the plate's own cell included.
    for dx in -1..=1 {
        for dy in -2..=0 {
            if nactive(world, x2 + dx, num + dy) {
        return false;
            }
        }
    }
    // And the tile below must not already be a spike.
    if matches!(kind_at(world, x2, num + 1), 48 | 232) && active(world, x2, num + 1) {
        return false;
    }
    if !can_generate_pressure_plate_at(world, x2, num) {
        return false;
    }
    // The dart's row (`:9130`): the plate's row minus a 0..2 roll.
    let num11 = num - r.next(3) as i32;
    // Walk left to the first solid/cracked cell.
    let mut num10 = x2;
    loop {
        let stuck = solid_for_trap(world, num10, num11)
            || (active(world, num10, num11) && CRACKED_BRICKS.contains(&kind_at(world, num10, num11)));
        if stuck {
            break;
        }
        num10 -= 1;
        if num10 < 0 || !trap_can_continue(world, num10, num11) {
        return false;
        }
    }
    let left = num10;
    // Walk right the same way.
    num10 = x2;
    loop {
        let stuck = solid_for_trap(world, num10, num11)
            || (active(world, num10, num11) && CRACKED_BRICKS.contains(&kind_at(world, num10, num11)));
        if stuck {
            break;
        }
        num10 += 1;
        if num10 >= world.width || !trap_can_continue(world, num10, num11) {
        return false;
        }
    }
    let right = num10;
    let left_dist = x2 - left;
    let right_dist = right - x2;
    let mut left_ok = (6..50).contains(&left_dist);
    let mut right_ok = (6..50).contains(&right_dist);
    if left_ok && !solid_for_trap(world, left, num11 + 1) {
        left_ok = false;
    }
    if right_ok && !solid_for_trap(world, right, num11 + 1) {
        right_ok = false;
    }
    // Doors and platforms make a bad housing for the dart.
    let bad = |w: &World, x: i32| {
        matches!(kind_at(w, x, num11), 10 | 48) && active(w, x, num11)
            || matches!(kind_at(w, x, num11 + 1), 10 | 48) && active(w, x, num11 + 1)
    };
    if left_ok && bad(world, left) {
        left_ok = false;
    }
    if right_ok && bad(world, right) {
        right_ok = false;
    }
    let (wall_x, from_left) = if left_ok && right_ok {
        if r.next(2) == 0 {
            (right, false)
        } else {
            (left, true)
        }
    } else if right_ok {
        (right, false)
    } else if left_ok {
        (left, true)
    } else {
        return false;
    };
    if kind_at(world, wall_x, num11) == 190 {
        return false;
    }
    if world.tiles[world.index(wall_x, num11)].wall == UNBREAKABLE_WALL {
        return false;
    }
    // The plate: style 2 when it sits on a wall, else a 2..3 roll (`:9154`).
    let plate_style = if floor_wall > 0 {
        2
    } else {
        r.range(2, 4) as u16
    };
    place_1x1(world, x2, num, PRESSURE_PLATE, plate_style);
    // `WorldGen.KillTile(wall_x, num11)` — the dart carves its own niche.
    {
        let i = world.index(wall_x, num11);
        let wall = world.tiles[i].wall;
        world.tiles[i] = Tile::default();
        world.tiles[i].wall = wall;
    }
    place_1x1(world, wall_x, num11, DART_TRAP, 0);
    if from_left {
        let i = world.index(wall_x, num11);
        world.tiles[i].frame_x += 18;
    }
    // The wire walk (`:9186-9204`): x first, then y, red wire.
    let (mut wx, mut wy) = (x2, num);
    while wx != wall_x || wy != num11 {
        world
            .wires
            .set(wx, wy, crate::wiring::WireColor::Red, true);
        if wx > wall_x {
            wx -= 1;
        }
        if wx < wall_x {
            wx += 1;
        }
        world
            .wires
            .set(wx, wy, crate::wiring::WireColor::Red, true);
        if wy > num11 {
            wy -= 1;
        }
        if wy < num11 {
            wy += 1;
        }
        world
            .wires
            .set(wx, wy, crate::wiring::WireColor::Red, true);
    }
    true
}

/// `DungeonGlobalTraps.Traps` (`DungeonGlobalTraps.cs:29-56`): the dungeon's
/// dart traps, `8.4 * maxTilesX / 4200 * globalFeatureScalar` of them, each
/// rolled from a point on a dungeon wall between the surface and the dungeon's
/// floor. The dual-dungeon arm (`:57-...`, mayan traps) is out of scope until
/// the crawler materialises halls/rooms as objects.
///
/// Returns the number of traps placed (the C#'s `num4`).
pub fn place_traps(
    world: &mut World,
    fp: &DungeonFootprint,
    world_surface: f64,
    global_feature_scalar: f64,
    r: &mut HallSeed,
) -> usize {
    if fp.right <= fp.left || fp.bottom <= fp.top {
        return 0;
    }
    // `(int)((double)(8.4f * num) * scalar)`: f32 product first, then the
    // f64 `globalFeatureScalar` (`DungeonGlobalTraps.cs:31`).
    let num = world.width as f32 / 4200.0;
    let budget = ((8.4f32 * num) as f64 * global_feature_scalar) as i32;
    let mut attempts = 0;
    let mut placed = 0usize;
    let max_attempts = 1000;
    // `DungeonGlobalTraps.cs:38`: the lower bound is the surface only — no
    // clamp to the dungeon top.
    let lo = world_surface as i32;
    if lo >= fp.bottom {
        return 0;
    }
    while placed < budget.max(0) as usize {
        attempts += 1;
        let x = r.range(fp.left as u32, fp.right as u32) as i32;
        let y = r.range(lo as u32, fp.bottom as u32) as i32;
        if is_dungeon_wall(world.tiles[world.index(x, y)].wall) && place_dart_trap(world, x, y, r) {
            attempts = max_attempts;
        }
        if attempts > max_attempts {
            attempts = 0;
            placed += 1;
        }
    }
    placed
}


/// `TileID.Banners` (`TileID.cs`): the hanging banner, one column of three.
pub const BANNER: u16 = 91;

/// `WorldGen.PlaceBanner` (`WorldGen.cs:46258-46300`): a banner hangs from a
/// solid, non-solid-top ceiling and occupies three rows. Styles wrap 111 to a
/// sheet row (`num3 -= 111; num -= 1998; num2 += 54`).
pub fn place_banner(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if !in_world(world, x, y - 1, 0) || !in_world(world, x, y + 2, 0) {
        return;
    }
    let mut frame_x = style * 18;
    let mut frame_y = 0;
    let mut wrapped = style;
    while wrapped >= 111 {
        wrapped -= 111;
        frame_x -= 1998;
        frame_y += 54;
    }
    let above = &world.tiles[world.index(x, y - 1)];
    let hangs = above.active()
        && !above.inactive()
        && solid_kind(above.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(above.kind);
    if !hangs || active(world, x, y) || active(world, x, y + 1) || active(world, x, y + 2) {
        return;
    }
    for row in 0..3 {
        let i = world.index(x, y + row);
        world.tiles[i].kind = kind;
        world.tiles[i].flags |= FLAG_ACTIVE;
        world.tiles[i].frame_x = frame_x as i16;
        world.tiles[i].frame_y = (frame_y + row * 18) as i16;
        mark_important(world, kind);
    }
}

/// `DungeonGenerationStyleData.BannerItemTypes`' fallback half of
/// `DungeonGlobalBanners.Banners` (`DungeonGlobalBanners.cs:29-103`): the
/// dungeon's banners, `200 * maxTilesX / 4200 * max(1, scalar * 0.75)` of them,
/// each hung from a solid ceiling under a dungeon wall with four free rows.
///
/// The style comes from `bannerStyles` (`DungeonCrawler.cs:280-286`: 10..15)
/// picked by the wall variant: `variant * 2 + Next(2)`.
///
/// Returns the number of banners placed.
#[allow(clippy::too_many_arguments)]
pub fn place_banners(
    world: &mut World,
    fp: &DungeonFootprint,
    wall_variants: [u16; 3],
    banner_styles: [i32; 6],
    global_feature_scalar: f64,
    r: &mut HallSeed,
) -> usize {
    if fp.right <= fp.left || fp.bottom <= fp.top {
        return 0;
    }
    // `(int)((double)(200f * ((float)maxTilesX / 4200f)) * Max(1.0,
    // scalar * 0.75))` — the constant product is f32, then widened
    // (`DungeonGlobalBanners.cs:27`).
    let num = ((200.0f32 * (world.width as f32 / 4200.0)) as f64
        * (global_feature_scalar * 0.75).max(1.0)) as i32;
    let mut placed = 0usize;
    for _ in 0..num.max(0) {
        let mut x = r.range(fp.left as u32, fp.right as u32) as i32;
        let mut y = r.range(fp.top as u32, fp.bottom as u32) as i32;
        // The dungeon-wall retry (`:22-36`).
        let mut tries = 1000;
        while !is_dungeon_wall_at(world, x, y) || active(world, x, y) {
            tries -= 1;
            if tries <= 0 {
                break;
            }
            x = r.range(fp.left as u32, fp.right as u32) as i32;
            y = r.range(fp.top as u32, fp.bottom as u32) as i32;
        }
        // Walk up to the ceiling (`:37-47`).
        let mut tries = 1000;
        while !solid(world, x, y) && y > 10 {
            tries -= 1;
            if tries <= 0 {
                break;
            }
            y -= 1;
        }
        y += 1;
        // The placement guards (`:48-52`).
        if !in_world(world, x, y + 3, 0)
            || !fp.can_generate_at(world, x, y)
            || !is_dungeon_wall_at(world, x, y)
            || kind_at(world, x, y - 1) == 48
            || active(world, x, y)
            || active(world, x, y + 1)
            || active(world, x, y + 2)
            || active(world, x, y + 3)
        {
            continue;
        }
        // Doors, platforms and other banners crowd the spot (`:53-66`).
        let mut free = true;
        for j in (x - 1)..=(x + 1) {
            for k in y..=(y + 3) {
                if active(world, j, k) && matches!(kind_at(world, j, k), 10 | 11 | 91) {
                    free = false;
                }
            }
        }
        if !free {
            continue;
        }
        // The style roll (`:73-84`).
        let wall = wall_at(world, x, y);
        let mut idx = 0usize;
        if wall == wall_variants[1] {
            idx = 1;
        }
        if wall == wall_variants[2] {
            idx = 2;
        }
        let idx = idx * 2 + r.next(2) as usize;
        let style = banner_styles[idx.min(banner_styles.len() - 1)];
        place_banner(world, x, y, BANNER, style);
        if kind_at(world, x, y) == BANNER {
            placed += 1;
        }
    }
    placed
}

/// The wall behind a cell (`Main.tile[x, y].wall`).
fn wall_at(world: &World, x: i32, y: i32) -> u16 {
    if !in_world(world, x, y, 0) {
        return 0;
    }
    world.tiles[world.index(x, y)].wall
}

/// `DungeonUtils.IsConsideredDungeonWall(Main.tile[x, y].wall)`.
fn is_dungeon_wall_at(world: &World, x: i32, y: i32) -> bool {
    is_dungeon_wall(wall_at(world, x, y))
}

#[allow(dead_code)]
fn _uses_tile(_t: Tile) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::FLAG_ACTIVE;

    /// A `width`-wide, 120-tall box of dungeon wall whose ceiling (rows
    /// `..=26`) and floor (rows `floor_y..`) are solid brick — the shape
    /// `place_spikes` expects. The spike budget is `42 * width / 4200`, so a
    /// 4200-wide fixture gets 42 runs per pass.
    fn room(width: i32, floor_y: i32) -> (World, DungeonFootprint) {
        let mut w = World::new("spike-test".into(), width, 120);
        let wall = 7u16;
        let brick = 41u16;
        for x in 4..width - 4 {
            for y in 20..110 {
                let i = w.index(x, y);
                w.tiles[i].wall = wall;
                if y >= floor_y || y <= 26 {
                    w.tiles[i].kind = brick;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
        }
        let fp = DungeonFootprint {
            left: 8,
            right: width - 8,
            top: 24,
            bottom: floor_y,
            wall,
            cracked: 481,
        };
        (w, fp)
    }

    /// A long dungeon corridor: brick ceiling at rows 58-60, air 61-63, brick
    /// floor 64-70, dungeon wall 7 through the air band — the shape the light
    /// pass hangs lanterns in. `width` 4200 gives the 28-light budget.
    fn corridor(width: i32) -> (World, DungeonFootprint) {
        let mut w = World::new("light-test".into(), width, 120);
        for x in 4..width - 4 {
            for y in 0..120 {
                let i = w.index(x, y);
                w.tiles[i].wall = 7;
                if (58..=60).contains(&y) || y >= 64 {
                    w.tiles[i].kind = 41;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
        }
        let fp = DungeonFootprint {
            left: 8,
            right: width - 8,
            top: 40,
            bottom: 64,
            wall: 7,
            cracked: 481,
        };
        (w, fp)
    }

    fn spike_count(w: &World) -> usize {
        w.tiles.iter().filter(|t| t.kind == SPIKE && t.active()).count()
    }

    /// `DungeonGlobalSpikes.Spikes`: the floor half grows runs on the floor
    /// line (`:68-91`) — the support rows stay brick and the spikes stand one
    /// and two tiles above them.
    #[test]
    fn the_floor_spike_run_stands_on_the_floor() {
        let (mut w, fp) = room(4200, 80);
        let mut r = HallSeed::new(0x5EED);
        let placed = place_spikes(&mut w, &fp, 40.0, 1.0, false, false, false, 40, &mut r);
        assert!(placed > 0, "the pass places runs");
        let mut on_floor = 0;
        let mut on_ceiling = 0;
        for y in 0..w.height {
            for x in 0..w.width {
                let t = w.tiles[w.index(x, y)];
                if t.kind == SPIKE && t.active() {
                    if y > 40 {
                        assert!(
                            (78..=80).contains(&y),
                            "a floor spike at ({x},{y}) is off the floor line"
                        );
                        on_floor += 1;
                    } else {
                        // The ceiling half's runs (`:157-235`) sit one and two
                        // tiles *below* the ceiling row.
                        assert!(
                            (26..=28).contains(&y),
                            "a ceiling spike at ({x},{y}) is off the ceiling line"
                        );
                        on_ceiling += 1;
                    }
                }
            }
        }
        assert!(on_floor > 0, "the floor half writes its runs");
        assert!(on_ceiling > 0, "and the ceiling half writes its own");
    }

    /// `DungeonGlobalLights.Lights`: a lantern hangs two rows under a dungeon
    /// brick ceiling, framed `style * 36` / `+18` (`WorldGen.cs:46694-46701`).
    #[test]
    fn a_lantern_hangs_under_the_dungeon_ceiling() {
        let (mut w, fp) = corridor(4200);
        let mut r = HallSeed::new(0x11);
        let styles = DungeonLightStyles::roll(fp.wall, 27, &mut r);
        let placed = place_lights(&mut w, &fp, None, &styles, 1.0, &mut r);
        assert!(placed > 0, "the pass places lights");
        let mut lanterns = 0;
        for y in 0..w.height {
            for x in 0..w.width {
                let t = w.tiles[w.index(x, y)];
                if t.kind == LANTERN && t.active() {
                    lanterns += 1;
                    // Rows 0 and 1 of the 1x2-top object: frame_y = style*36
                    // and +18, frame_x 0.
                    assert_eq!(t.frame_x, 0);
                    let row = (t.frame_y as i32 - styles.lantern[0] * 36).abs();
                    assert!(
                        row == 0 || row == 18,
                        "frame_y {} is not the lantern's own row",
                        t.frame_y
                    );
                    assert!(
                        (61..=62).contains(&y),
                        "a lantern at ({x},{y}) hangs off the ceiling row"
                    );
                }
            }
        }
        assert!(lanterns >= 2, "and the 1x2-top pair is written");
    }

    /// `Lights_GenerateSwitch`: a switch lands in the reachable nook below the
    /// light and a red wire runs from it back to the light's tile
    /// (`DungeonGlobalLights.cs:187-216`).
    #[test]
    fn the_switch_wires_back_to_its_light() {
        // An open room (rows 61..=80 free) with two brick pillars at columns
        // 29 and 31 — the 1-wide nook a switch needs (dungeon tiles on both
        // sides plus a solid floor below).
        let mut w = World::new("switch-test".into(), 60, 120);
        for x in 0..60 {
            for y in 0..120 {
                let i = w.index(x, y);
                w.tiles[i].wall = 7;
                let solid_row = y <= 60 || y >= 81;
                let pillar = (x == 29 || x == 31) && (64..=80).contains(&y);
                if solid_row || pillar {
                    w.tiles[i].kind = 41;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
        }
        let mut r = HallSeed::new(0x33);
        lights_generate_switch(&mut w, 30, 62, &mut r);
        let switch = (0..w.height)
            .flat_map(|y| (0..w.width).map(move |x| (x, y)))
            .find(|&(x, y)| {
                let t = w.tiles[w.index(x, y)];
                t.kind == SWITCH && t.active()
            });
        let (sx, sy) = switch.expect("the switch lands in the nook");
        assert_eq!(sx, 30, "the only nook column");
        assert!((64..=80).contains(&sy));
        // The wire walk sets the switch's cell, the light's cell and the L
        // between them (`:203-216`).
        assert!(
            w.wires.get(sx, sy, crate::wiring::WireColor::Red),
            "the switch is wired"
        );
        let mut wired_up = false;
        for y in 62..=sy {
            if w.wires.get(30, y, crate::wiring::WireColor::Red) {
                wired_up = true;
            }
        }
        assert!(wired_up, "the path back toward the light is wired");
    }

    /// The style roll (`DungeonCrawler.cs:213-280`): the colour's wall
    /// variants, three *distinct* lantern styles, the colour's chandelier
    /// style.
    #[test]
    fn the_light_styles_roll_the_colour_family() {
        let mut r = HallSeed::new(5);
        let blue = DungeonLightStyles::roll(7, 27, &mut r);
        assert_eq!(blue.wall_variants, [7, 94, 95]);
        assert_eq!(blue.chandelier_style, 27);
        assert!(blue.lantern.iter().all(|&s| (0..7).contains(&s)));
        assert!(blue.lantern[0] != blue.lantern[1] && blue.lantern[1] != blue.lantern[2]);
        assert!(blue.lantern[0] != blue.lantern[2], "three distinct styles");
        let green = DungeonLightStyles::roll(8, 28, &mut r);
        assert_eq!(green.wall_variants, [8, 98, 99]);
        assert_eq!(green.chandelier_style, 28);
        let pink = DungeonLightStyles::roll(9, 29, &mut r);
        assert_eq!(pink.wall_variants, [9, 96, 97]);
        assert_eq!(pink.chandelier_style, 29);
    }

    /// `WorldGen.PlaceChand`'s 3x3 write with its frame math
    /// (`WorldGen.cs:52745-52760`): style 27 → frame_y 1458 rows, frame_x
    /// 0/18/36 across.
    #[test]
    fn a_chandelier_is_a_three_by_three_block() {
        let (mut w, _fp) = corridor(120);
        // A solid ceiling row and air below at column 20.
        let mut r = HallSeed::new(1);
        place_chand(&mut w, 20, 61, CHANDELIER, 27);
        let mut cells = 0;
        for row in 61..64 {
            for col in 19..22 {
                let t = w.tiles[w.index(col, row)];
                if t.kind == CHANDELIER && t.active() {
                    cells += 1;
                    assert_eq!(t.frame_y, (1458 + (row - 61) * 18) as i16);
                    assert_eq!(t.frame_x, ((col - 19) * 18) as i16);
                }
            }
        }
        assert_eq!(cells, 9, "all nine cells");
        let _ = &mut r;
    }


    /// `SpreadWallDungeon` (`DungeonGlobalWallVariants.cs:66-128`): a flood
    /// fill repaints the base brick wall and stops at any other wall. The
    /// floor (solid brick) takes the wall but does not spread.
    #[test]
    fn the_wall_variant_spreads_through_the_rooms_but_not_the_rock() {
        let (mut w, fp) = corridor(240);
        // `corridor` paints wall 7 everywhere with the bricks 58-60 / 64+.
        // Taint the leftmost two columns with cave wall 62 and the rightmost
        // two with the cursed wall 244: the fill must not cross either, and
        // the terrain beyond stays untouched.
        for y in 0..w.height {
            for x in [4, 5, 40, 41] {
                let i = w.index(x, y);
                w.tiles[i].wall = if x < 10 { 62 } else { 244 };
            }
        }
        spread_wall_dungeon(&mut w, &fp, None, 20, 61, 94, true);
        let air = w.tiles[w.index(20, 61)].wall;
        assert_eq!(air, 94, "the open cell is repainted");
        let far_air = w.tiles[w.index(21, 61)].wall;
        assert_eq!(far_air, 94, "the fill walks to its neighbour");
        let floor = w.tiles[w.index(20, 64)].wall;
        assert_eq!(floor, 94, "a solid brick takes the wall too");
        // But the fill does not leak into a different wall family.
        assert_eq!(w.tiles[w.index(5, 61)].wall, 62, "cave wall survives");
        assert_eq!(w.tiles[w.index(40, 61)].wall, 244, "cursed wall survives");
        // And the rock beyond the corridor keeps its own wall.
        assert_eq!(w.tiles[w.index(2, 100)].wall, 0, "out of the dungeon");
    }

    /// `WallVariants` (`DungeonGlobalWallVariants.cs:32-64`): five rounds per
    /// variant, each a disc seeded from inside the dungeon box. The blue
    /// family paints 94/95 and nothing else.
    #[test]
    fn the_wall_variants_paint_only_their_own_family() {
        let (mut w, fp) = corridor(4200);
        let mut r = HallSeed::new(0x7A11);
        let styles = DungeonLightStyles::roll(fp.wall, 27, &mut r);
        assert_eq!(styles.wall_variants, [7, 94, 95]);
        let seeds = wall_variants(&mut w, &fp, None, styles.wall_variants, 40.0, &mut r);
        assert!(seeds > 0, "the pass seeds fills inside the dungeon");
        let mut painted = 0usize;
        let mut stray = 0usize;
        for t in &w.tiles {
            if matches!(t.wall, 94 | 95) {
                painted += 1;
            } else if matches!(t.wall, 98 | 99 | 96 | 97) {
                stray += 1;
            }
        }
        assert!(painted > 100, "the dungeon gets its painted walls ({painted})");
        assert_eq!(stray, 0, "no other colour's variants");
    }

    /// The entrance keeps its own brick wall (`:93-101`): a fill seeded
    /// outside the entrance never repaints a cell inside it whose wall is not
    /// the base brick wall.
    #[test]
    fn the_entrance_keeps_the_wall_it_was_built_with() {
        let (mut w, fp) = corridor(120);
        // Two cells inside the entrance box: one on the base wall (7), one on
        // a foreign wall (a painted variant from an earlier round).
        let entrance = Some((10, 40, 40, 70));
        for y in 0..w.height {
            for x in 0..w.width {
                let i = w.index(x, y);
                w.tiles[i].wall = 7;
            }
        }
        let i = w.index(20, 61);
        w.tiles[i].wall = 95;
        spread_wall_dungeon(&mut w, &fp, entrance, 20, 62, 94, true);
        assert_eq!(
            w.tiles[w.index(20, 61)].wall,
            95,
            "the foreign wall inside the entrance is left alone"
        );
        assert_eq!(w.tiles[w.index(20, 62)].wall, 94, "the base wall converts");
    }


    /// A corridor with the vertical brick pillars a dart trap needs on its
    /// sides: air rows 61-80, brick floor from row 81, brick pillars every
    /// `pillar` columns through the air band. The world is 400 rows tall so the
    /// trap's `maxTilesY - 300` underworld guard stays out of the way (the real
    /// dungeon sits far above it).
    fn trap_corridor(width: i32, pillar: i32) -> (World, DungeonFootprint) {
        let mut w = World::new("trap-test".into(), width, 400);
        for x in 0..width {
            for y in 0..400 {
                let i = w.index(x, y);
                w.tiles[i].wall = 7;
                let ceiling = (58..=60).contains(&y);
                let floor = y >= 81;
                let pillar_cell = pillar > 0 && x % pillar == 0 && (61..=80).contains(&y);
                if ceiling || floor || pillar_cell {
                    w.tiles[i].kind = 41;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
        }
        let fp = DungeonFootprint {
            left: 8,
            right: width - 8,
            top: 40,
            bottom: 80,
            wall: 7,
            cracked: 481,
        };
        (w, fp)
    }

    /// `WorldGen.placeTrap(x, y, 0)`: the pressure plate (135) lands on the
    /// floor, the dart trap (137) in a wall 5..50 tiles to one side, and the
    /// wire connects them (`WorldGen.cs:9152-9204`).
    #[test]
    fn a_dart_trap_lands_with_its_plate_and_wire() {
        let (mut w, _fp) = trap_corridor(240, 40);
        let mut r = HallSeed::new(0x1234);
        assert!(place_dart_trap(&mut w, 60, 61, &mut r), "the trap places");
        // The plate sits on the floor the walk found.
        let plate = (0..w.height)
            .flat_map(|y| (0..w.width).map(move |x| (x, y)))
            .find(|&(x, y)| {
                let t = w.tiles[w.index(x, y)];
                t.kind == PRESSURE_PLATE && t.active()
            })
            .expect("a pressure plate");
        assert_eq!(plate.0, 60, "the plate is under the roll point");
        assert_eq!(plate.1, 80, "and rests on the floor row");
        // The dart trap is one of the two pillars beside the roll point.
        let dart = (0..w.height)
            .flat_map(|y| (0..w.width).map(move |x| (x, y)))
            .find(|&(x, y)| {
                let t = w.tiles[w.index(x, y)];
                t.kind == DART_TRAP && t.active()
            })
            .expect("a dart trap");
        assert!(
            dart.0 == 40 || dart.0 == 80,
            "the dart sits in a pillar ({dart:?})"
        );
        assert!(
            (77..=80).contains(&dart.1),
            "at the plate's own row band ({dart:?})"
        );
        let t = w.tiles[w.index(dart.0, dart.1)];
        assert!(
            t.frame_x == 0 || t.frame_x == 18,
            "the trap's facing frame ({})",
            t.frame_x
        );
        let wires = (0..w.height)
            .flat_map(|y| (0..w.width).map(move |x| (x, y)))
            .filter(|&(x, y)| w.wires.get(x, y, crate::wiring::WireColor::Red))
            .count();
        assert!(wires > 0, "the plate and the trap are wired ({wires})");
    }

    /// The trap refuses a room narrower than the dart's 5-tile minimum reach
    /// (`WorldGen.cs:9206-9214`).
    #[test]
    fn a_room_too_narrow_pockets_no_dart() {
        // Pillars 4 apart: neither side clears the `> 5` distance.
        let (mut w, _fp) = trap_corridor(120, 4);
        let mut r = HallSeed::new(9);
        assert!(!place_dart_trap(&mut w, 60, 61, &mut r));
        assert!(
            !w.tiles.iter().any(|t| t.kind == DART_TRAP && t.active()),
            "no dart trap in a 3-wide pocket"
        );
    }

    /// `DungeonGlobalTraps.Traps` spends `8.4 * maxTilesX / 4200` traps
    /// (`DungeonGlobalTraps.cs:37`).
    #[test]
    fn the_trap_pass_spends_its_budget() {
        let (mut w, fp) = trap_corridor(4200, 40);
        let mut r = HallSeed::new(0x77);
        let placed = place_traps(&mut w, &fp, 40.0, 1.0, &mut r);
        assert_eq!(placed, 8, "the 4200-wide budget");
        let darts = w.tiles.iter().filter(|t| t.kind == DART_TRAP && t.active()).count();
        assert!(darts > 0, "and at least one dart trap lands ({darts})");
        // Every dart trap sits behind a plate's wire run.
        let plates = w
            .tiles
            .iter()
            .filter(|t| t.kind == PRESSURE_PLATE && t.active())
            .count();
        // A later trap's plate can land on an earlier trap's dart cell (the
        // C# has no cross-trap protection either), so every dart comes from a
        // plate but a plate may outlive its dart.
        assert!(
            plates >= darts && darts > 0,
            "each dart has a plate ({plates} vs {darts})"
        );
    }


    /// A corridor tall enough for banners: air rows 61-70, brick ceiling
    /// 58-60, brick floor 71+, dungeon wall 7 throughout.
    fn banner_corridor(width: i32) -> (World, DungeonFootprint) {
        let mut w = World::new("banner-test".into(), width, 200);
        for x in 0..width {
            for y in 0..200 {
                let i = w.index(x, y);
                w.tiles[i].wall = 7;
                if (58..=60).contains(&y) || y >= 71 {
                    w.tiles[i].kind = 41;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
        }
        let fp = DungeonFootprint {
            left: 8,
            right: width - 8,
            top: 40,
            bottom: 71,
            wall: 7,
            cracked: 481,
        };
        (w, fp)
    }

    /// `WorldGen.PlaceBanner` (`WorldGen.cs:46258-46300`): three rows hanging
    /// from a solid, non-solid-top ceiling, `frame_y` 0/18/36 and `frame_x =
    /// style * 18`.
    #[test]
    fn a_banner_hangs_three_rows_below_its_ceiling() {
        let (mut w, _fp) = banner_corridor(60);
        place_banner(&mut w, 20, 61, BANNER, 13);
        for row in 0..3 {
            let t = w.tiles[w.index(20, 61 + row)];
            assert_eq!(t.kind, BANNER, "row {row}");
            assert!(t.active());
            assert_eq!(t.frame_x, 13 * 18, "the style column");
            assert_eq!(t.frame_y as i32, row * 18, "row {row} of the sheet");
        }
        // A banner needs a solid ceiling: mid-air and on the floor it refuses.
        place_banner(&mut w, 25, 65, BANNER, 13);
        assert_eq!(w.tiles[w.index(25, 65)].kind, 0, "no ceiling, no banner");
        place_banner(&mut w, 26, 69, BANNER, 13);
        assert_eq!(w.tiles[w.index(26, 69)].kind, 0, "the floor blocks it");
    }

    /// `DungeonGlobalBanners.Banners` (`DungeonGlobalBanners.cs:29-103`): the
    /// banners hang under the dungeon's ceilings in the colour's styles
    /// (`bannerStyles` 10..15 selected by the wall variant).
    #[test]
    fn the_banner_pass_hangs_the_dungeon_banners() {
        let (mut w, fp) = banner_corridor(4200);
        let mut r = HallSeed::new(0xBA);
        const STYLES: [i32; 6] = [10, 11, 12, 13, 14, 15];
        let placed = place_banners(&mut w, &fp, [7, 94, 95], STYLES, 1.0, &mut r);
        assert!(placed > 0, "banners land");
        assert!(placed <= 200, "the 4200-wide budget is 200 ({placed})");
        let mut cells = 0usize;
        for y in 0..w.height {
            for x in 0..w.width {
                let t = w.tiles[w.index(x, y)];
                if t.kind != BANNER || !t.active() {
                    continue;
                }
                cells += 1;
                let style = t.frame_x as i32 / 18;
                assert!(STYLES.contains(&style), "a dungeon banner style ({style})");
                assert!(
                    (0..3).contains(&(t.frame_y as i32 / 18)),
                    "one of its three rows"
                );
            }
        }
        assert_eq!(cells, placed * 3, "three cells per banner ({cells})");
    }

    /// The budget scales with the world width (`:18`).
    #[test]
    fn the_banner_budget_scales_with_the_world() {
        let mut r = HallSeed::new(7);
        let (mut small, fp_small) = banner_corridor(420);
        const STYLES: [i32; 6] = [10, 11, 12, 13, 14, 15];
        let small_placed = place_banners(&mut small, &fp_small, [7, 94, 95], STYLES, 1.0, &mut r);
        assert!(small_placed <= 20, "a tenth of the budget ({small_placed})");
    }

    /// The same seed replays the same tiles — the pass draws only from its own
    /// stream, so a world is reproducible.
    #[test]
    fn the_spike_pass_is_seeded() {
        let (mut a, fp) = room(120, 80);
        let (mut b, _) = room(120, 80);
        let mut ra = HallSeed::new(99);
        let mut rb = HallSeed::new(99);
        let na = place_spikes(&mut a, &fp, 40.0, 1.0, false, false, false, 40, &mut ra);
        let nb = place_spikes(&mut b, &fp, 40.0, 1.0, false, false, false, 40, &mut rb);
        assert_eq!(na, nb);
        let pa: Vec<(u16, u16)> = a.tiles.iter().map(|t| (t.kind, t.wall)).collect();
        let pb: Vec<(u16, u16)> = b.tiles.iter().map(|t| (t.kind, t.wall)).collect();
        assert_eq!(pa, pb, "identical worlds");
    }

    /// Cracked bricks can never be a spike support
    /// (`Spikes_CanSupportSpike`, `:243`) — the runs stop dead on them.
    #[test]
    fn cracked_bricks_support_no_spikes() {
        let (mut w, fp) = room(4200, 80);
        // Both support lines: the floor row the first half tests (`:62`) and
        // the ceiling row the second half tests (`:149`).
        for x in 0..w.width {
            for y in [80, 26] {
                let i = w.index(x, y);
                w.tiles[i].kind = fp.cracked;
            }
        }
        let mut r = HallSeed::new(7);
        // The C#'s `num5` counts timed-out attempts too (`:126`), so the
        // return value is not the signal here — the tiles are.
        place_spikes(&mut w, &fp, 40.0, 1.0, false, false, false, 40, &mut r);
        assert_eq!(spike_count(&w), 0);
    }

    /// `world_surface + 25` above the box's bottom: the C# would draw an empty
    /// `Next(lo, hi)` range, so the pass does nothing.
    #[test]
    fn a_box_above_the_surface_scan_places_nothing() {
        let (mut w, fp) = room(120, 80);
        let mut r = HallSeed::new(1);
        assert_eq!(place_spikes(&mut w, &fp, 90.0, 1.0, false, false, false, 90, &mut r), 0);
    }

    /// The run budget (`:37-44`): `42 * maxTilesX / 4200`, two halves, each
    /// attempt capped at 1000 scans.
    #[test]
    fn the_run_budget_scales_with_the_world() {
        let (mut w, fp) = room(8400, 80);
        let mut r = HallSeed::new(3);
        let placed = place_spikes(&mut w, &fp, 30.0, 1.0, false, false, false, 30, &mut r);
        assert!(
            (40..=200).contains(&placed),
            "two passes of 84 runs each, with timeouts: {placed}"
        );
    }

    /// W4-f24 R3: the drunk/noSurface scan-row arms change the world
    /// (`DungeonGlobalSpikes.cs:41-44` floor, `:138-141` ceiling — the
    /// ceiling reads `noSurface` ONLY, the C# asymmetry), and each flag set
    /// replays itself (the a == b halves). Written NOT run (code-only).
    #[test]
    fn w4_f24_r3_the_drunk_and_no_surface_scan_rows_diverge() {
        let run = |drunk: bool, no_surface: bool| -> Vec<(u16, u16)> {
            let (mut w, fp) = room(4200, 80);
            // The ceiling arm walks HORIZONTALLY to a wall column and needs
            // active tiles above/below it plus one more active cell BEYOND
            // the wall in the walk direction (`:165`, `:169`) — a flat room
            // alone never lets the ceiling half place anything. Make the
            // pillars 3 wide so either walk direction finds that second cell.
            for bx in (200..4000).step_by(150) {
                for dx in 0..3 {
                    for y in 27..80 {
                        let i = w.index(bx + dx, y);
                        w.tiles[i].kind = 41;
                        w.tiles[i].flags |= FLAG_ACTIVE;
                    }
                }
            }
            let mut r = HallSeed::new(0xA3D);
            place_spikes(&mut w, &fp, 40.0, 1.0, false, drunk, no_surface, 50, &mut r);
            w.tiles.iter().map(|t| (t.kind, t.wall)).collect()
        };
        let classic = run(false, false);
        let drunk = run(true, false);
        let no_surface = run(false, true);
        assert_eq!(classic, run(false, false), "classic a == b");
        assert_eq!(drunk, run(true, false), "drunk a == b");
        assert_eq!(no_surface, run(false, true), "noSurface a == b");
        assert_ne!(classic, drunk, "the drunk floor redraw moves the runs");
        assert_ne!(classic, no_surface, "the noSurface redraw moves both halves");
        // The asymmetry: drunk redraws the FLOOR only, noSurface redraws
        // both halves — the two flag sets cannot agree.
        assert_ne!(drunk, no_surface, "the ceiling arm reads noSurface only");
    }

    /// W4-f24 R3: the redraw is a SECOND draw — the first `Next` is consumed
    /// either way (the double-draw quirk). Mirrored-oracle witness: on a
    /// wall-less fixture every attempt fails `flag2` before the step draw,
    /// so the stream consumption is exactly `1001 attempts * (2 + redraw)`
    /// per half (`num6 = 1` at width 120; the `num3 > 1000` timeout arm
    /// counts one run per 1001 attempts). Written NOT run (code-only).
    #[test]
    fn w4_f24_r3_the_scan_redraw_consumes_a_second_draw() {
        fn stripped() -> (World, DungeonFootprint) {
            let (mut w, fp) = room(120, 80);
            for t in w.tiles.iter_mut() {
                t.wall = 0; // flag2 false everywhere: no step draw
            }
            (w, fp)
        }
        for (drunk, no_surface, floor_draws, ceil_draws) in
            [(false, false, 2, 2), (true, false, 3, 2), (false, true, 3, 3)]
        {
            let (mut w, fp) = stripped();
            let mut r = HallSeed::new(0xD12A);
            place_spikes(&mut w, &fp, 40.0, 1.0, false, drunk, no_surface, 40, &mut r);
            // The oracle: the same splitmix stream, the exact draw count.
            let mut oracle = HallSeed::new(0xD12A);
            for _ in 0..1001 * (floor_draws + ceil_draws) {
                oracle.next(1);
            }
            for _ in 0..8 {
                assert_eq!(
                    r.next(1_000_000),
                    oracle.next(1_000_000),
                    "drunk={drunk} no_surface={no_surface}: stream position"
                );
            }
        }
    }

    /// W4-f24 R3: the redrawn range's empty-range guard burns NO draw (the
    /// port's `Next(lo, hi)` convention) — `gen_pos_y + 25 >= bottom`
    /// returns 0 with the stream untouched. Written NOT run (code-only).
    #[test]
    fn w4_f24_r3_the_redraw_empty_range_guard_is_draw_free() {
        let (mut w, fp) = room(4200, 80);
        let mut r = HallSeed::new(0xB0B);
        let mut untouched = r.clone();
        assert_eq!(
            place_spikes(&mut w, &fp, 40.0, 1.0, false, true, false, 60, &mut r),
            0
        );
        for _ in 0..8 {
            assert_eq!(r.next(1_000_000), untouched.next(1_000_000));
        }
    }

    /// D7/F8: `make_spike` is `Clear(TileDataType.Slope); type; active(true)`
    /// (`DungeonGlobalSpikes.cs:83-85`), and `ClearSlope` also clears the
    /// half-brick flag (`Tile.cs:130-134`). The spike must not inherit a stale
    /// half-brick (the `solid_tile` gates test it).
    #[test]
    fn test_dungeon_d7_make_spike_clears_half_brick() {
        let mut w = World::new("sp".into(), 10, 10);
        let i = w.index(5, 5);
        w.tiles[i].flags |= FLAG_ACTIVE | FLAG_HALF_BRICK;
        w.tiles[i].set_slope(2);
        make_spike(&mut w, 5, 5, SPIKE);
        let t = w.tiles[i];
        assert_eq!(t.kind, SPIKE);
        assert!(t.active());
        assert_eq!(t.slope(), 0, "ClearSlope zeroes the slope");
        assert!(!t.half_brick(), "ClearSlope clears halfBrick");
    }
}
