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
//! does). The remaining terms are threaded per pass where the port has the
//! data: [`BannerGate`] carries the generated pit/drop-trap/window bounds
//! (`DungeonData.cs:145-156`) and the `BiomeRuggedDungeonRoom` outer bounds
//! (`DungeonData.cs:157-164`); `protectedDungeonBounds` is still never
//! populated (`DungeonData.cs:30` only initialises it), and for a global
//! feature the style term reduces to `DungeonGenerationStyleData.
//! CanGenerateFeatureAt` (base `true`, `DungeonGenerationStyleData.cs:97-100`;
//! only the Shimmer/LivingWood/Beehive/Temple overrides refuse, and none of
//! them names a global chest feature).

use crate::tile::{Tile, FLAG_ACTIVE, FLAG_FULLBRIGHT, FLAG_HALF_BRICK};
use crate::world::World;

use super::dungeon::HallSeed;
use super::dungeon_room_content::{
    is_considered_dungeon_tile, is_considered_dungeon_wall, style_at, style_for_wall, DungeonTileSets,
    RoomStyle,
};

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
/// The chest, bookshelf, painting and spike gates pass their identity here;
/// the remaining arms are kept so the term mirrors the C# override table and a
/// future pass can opt in without re-deriving it.
#[expect(
    dead_code,
    reason = "the chest/bookshelf/painting/spike gates construct their identities; the remaining arms only mirror the C# override table"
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

/// [`DungeonFootprint::can_generate_at_feature`]'s inputs beyond the footprint:
/// `DungeonData.dungeonEntrance`'s bounds + type (`DungeonData.cs:134-137`), the
/// generated-`DungeonFeature` bounds (`DungeonData.cs:145-156`), the room-style
/// veto a `DungeonRoom` contributes (`DungeonData.cs:157-164`) and the
/// per-dungeon cracked-brick set (`DungeonCrawler.cs:134-183`).
///
/// The live `generate_dungeon_with_data_variables` call site passes
/// [`place_spikes_scoped`] the `entrance`/`entrance_type`, the generated room
/// records (`DungeonData.cs:157-164`, `rooms`) and the EarlyDual
/// `trap_bounds`; every current record is legacy style 0 until the dual
/// layout is ported (W4-c32), so the room term matches nothing today.
/// [`place_spikes`] remains the neutral wrapper ([`SpikeGate::default`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpikeGate<'a> {
    /// `data.dungeonEntrance.Bounds` — `right`/`bottom` exclusive.
    pub entrance: Option<(i32, i32, i32, i32)>,
    /// `data.dungeonEntrance`'s concrete type; Dome/Tower refuse
    /// `DungeonGlobalSpikes` inside their box (`DomeDungeonEntrance.cs:31-38`,
    /// `TowerDungeonEntrance.cs:31-38`).
    pub entrance_type: super::dungeon::DungeonEntranceType,
    /// `data.dungeonRooms` (`DungeonData.cs:157-164`): a generated room vetoes
    /// the cells inside its `OuterBounds` when `room_refuses_spikes` matches
    /// its style — LivingWood / Beehive `StyleData` overrides
    /// (`DungeonGenerationStyles.cs:27-31`, `:41-51`) and the
    /// `BiomeRuggedDungeonRoom` class (`BiomeDungeonRoom.cs:27-34`).
    pub rooms: &'a [super::dungeon::DungeonRoomRecord],
    /// Generated `DungeonFeature.Bounds` that refuse `DungeonGlobalSpikes`
    /// (`DungeonData.cs:145-156`): `DungeonPitTrap` returns true only for
    /// Paintings/WallVariants (`DungeonPitTrap.cs:33-40`), `DungeonDropTrap`
    /// always false (`DungeonDropTrap.cs:28-31`) and `DungeonWindow` only
    /// WallVariants (`DungeonWindow.cs:11-18`).
    pub feature_bounds: &'a [(i32, i32, i32, i32)],
    /// `genVars.isCrackedBrick` (`DungeonCrawler.cs:134-183`):
    /// `TileID.Sets.CrackedBricks` (481/482/483) on a classic world, OR'd with
    /// every style's `BrickCrackedTileType` under `dualDungeons`
    /// (`DungeonTileSets::build`). A cracked tile is never a spike support
    /// (`DungeonGlobalSpikes.cs:241-244`).
    pub cracked_bricks: &'a [u16],
    /// `genVars.isDungeonWall` (`DungeonCrawler.cs:133-183`): `Main.wallDungeon`
    /// on a classic world, OR'd with every style's `BrickWallType` and
    /// `ExtraWallTypes` under `dualDungeons` (`DungeonTileSets::build`). The
    /// dual spike scan tests `DungeonUtils.IsConsideredDungeonWall`
    /// (`DungeonGlobalSpikes.cs:52`, `:149`).
    pub dungeon_walls: &'a [u16],
}

impl<'a> Default for SpikeGate<'a> {
    fn default() -> Self {
        Self {
            entrance: None,
            entrance_type: super::dungeon::DungeonEntranceType::Legacy,
            rooms: &[],
            feature_bounds: &[],
            cracked_bricks: CRACKED_BRICKS,
            dungeon_walls: DUNGEON_WALLS,
        }
    }
}

/// The dungeon's bounding box, as `DungeonBounds` tracks it — `Left`/`Right`/
/// `Top`/`Bottom`. `MakeDungeon` inflates it by 25 before the lights pass
/// (`DungeonCrawler.cs:513-514`), which the spikes pass (`:499`) runs before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DungeonFootprint {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
    /// `DungeonData.wallVariants[0]` — the wall the feature passes test
    /// against (`DungeonGlobalSpikes.cs:26`).
    pub wall: u16,
    /// `genVars.brickCrackedTileType` — never a spike support
    /// (`Spikes_CanSupportSpike`, `DungeonGlobalSpikes.cs:241-244`).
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
    /// bounding box is retained only as a scan-region helper. It follows the
    /// exclusive `DungeonBounds` convention the callers use
    /// (`r.range(fp.left, fp.right)`): `right`/`bottom` are the max cell + 1.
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
                    // `DungeonBounds` stores the exclusive right/bottom
                    // (`DungeonBounds.cs:53-99`); place_spikes consumes the
                    // box as `r.range(fp.left, fp.right)`.
                    right = right.max(x + 1);
                    top = top.min(y);
                    bottom = bottom.max(y + 1);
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

    /// `DungeonGlobalSpikes.Spikes_CanSupportSpike` (`DungeonGlobalSpikes.cs:230-246`).
    fn can_support_spike(&self, world: &World, x: i32, y: i32, gate: SpikeGate) -> bool {
        if !in_world(world, x, y, 0) {
            return false;
        }
        let t = world.tiles[world.index(x, y)];
        if !t.active() {
            return false;
        }
        // `Main.tileFrameImportant[tile.type]` is a *static* TileID table in
        // the C# (`DungeonGlobalSpikes.cs:237`); the port's boot truth for it
        // is `tileobject::frame_important`, NOT the per-world
        // `World.frame_important` mirror (`framing.rs` clones it, and the
        // dungeon's own `fill_brick` marks every brick it writes in it).
        if crate::tileobject::frame_important(t.kind) || crate::tileobject::tile_cut(t.kind) {
            return false;
        }
        // `DungeonUtils.IsConsideredCrackedDungeonTile` (`DungeonGlobalSpikes.cs:241-244`)
        // tests `genVars.isCrackedBrick[type]`: `TileID.Sets.CrackedBricks`
        // (481/482/483) on a classic world, plus every style's
        // `BrickCrackedTileType` under `dualDungeons` (`DungeonCrawler.cs:133-183`,
        // carried in `gate.cracked_bricks` from `DungeonTileSets::build`).
        !gate.cracked_bricks.contains(&t.kind)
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

/// Mirrors `Main.tileFrameImportant` into the world's per-world
/// `frame_important` table, but only for kinds the static table marks: the
/// C# spike write (`DungeonGlobalSpikes.cs:81-92`) never touches
/// `Main.tileFrameImportant`, so 48/232 must not appear in the mirror
/// (`registry.rs` `FRAME_IMPORTANT[48]`/`[232]` are false).
fn mark_important(world: &mut World, kind: u16) {
    if crate::tileobject::frame_important(kind) && world.frame_important.len() > kind as usize {
        world.frame_important[kind as usize] = true;
    }
}

/// `DungeonGlobalSpikes.Spikes` (`DungeonGlobalSpikes.cs:23-246`).
///
/// Two identical-shaped passes: the first turns the *floors* it finds into
/// spike runs (walking the scan tile vertically to a solid tile, then growing
/// a horizontal run of 5..=12, each column up to three tiles tall); the second
/// does the ceilings (walking horizontally to a solid tile, then growing a
/// vertical run).
///
/// `good_world` is `WorldGen.getGoodWorldGen` (the fixed-boi seed), which
/// triples the count (`:33-36`). `global_feature_scalar` is
/// `DungeonData.globalFeatureScalar`, 1.0 for a legacy dungeon (`:363`).
///
/// W4-f24 R3: `drunk`/`no_surface` are `WorldGen.drunkWorldGen` /
/// `SecretSeed.noSurface.Enabled`; `gen_pos_y` is `generatingDungeonPositionY`,
/// which the live caller derives from the generated rooms with
/// `topmost_room_position(&rooms, dual)` (`dungeon.rs:2707`, mirroring
/// `DungeonCrawler.cs:399-420`). The scan-row
/// arms are ASYMMETRIC in the C#: the floor half redrags under
/// `drunk || noSurface` (`:41-44`), the ceiling half under `noSurface`
/// ONLY (`:138-141`) — and both REDRAW (the first `Next` is consumed
/// either way, the double-draw quirk kept verbatim). A classic world
/// burns the same single draw per attempt as before.
///
/// `data.Type == DungeonType.DualDungeon` widens the scan cell's wall test to
/// `DungeonUtils.IsConsideredDungeonWall` and turns the wall-87 (Temple) cell
/// into a wooden spike with the two-tile tail suppressed (`:49-58`, ceiling
/// twin `:146-155`). The port reads the same `dualDungeons` micro-seed flag
/// `generate_dungeon` derives `dual` from (`dungeon.rs`, the
/// `MicroSeedFlags::DUAL_DUNGEONS` read in `generate_dungeon_with_setup`).
///
/// Returns the number of runs placed (the C#'s `num5`), for tests.
///
/// This wrapper runs with the neutral gate ([`SpikeGate::default`]); the live
/// `generate_dungeon_with_setup` call (`dungeon.rs:3738-3756`) uses
/// [`place_spikes_scoped`] with the entrance box/type, the EarlyDual
/// `trap_bounds` and the per-dungeon cracked-brick set.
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
    place_spikes_scoped(
        world,
        fp,
        world_surface,
        global_feature_scalar,
        good_world,
        drunk,
        no_surface,
        gen_pos_y,
        SpikeGate::default(),
        r,
    )
}

/// [`place_spikes`] with the `DungeonData` context the C# gate reads:
/// the entrance box/type, the generated-feature bounds, the generated room
/// records and the per-dungeon cracked-brick set ([`SpikeGate`]).
#[allow(clippy::too_many_arguments)]
pub fn place_spikes_scoped(
    world: &mut World,
    fp: &DungeonFootprint,
    world_surface: f64,
    global_feature_scalar: f64,
    good_world: bool,
    drunk: bool,
    no_surface: bool,
    gen_pos_y: i32,
    gate: SpikeGate,
    r: &mut HallSeed,
) -> usize {
    if fp.right <= fp.left || fp.bottom <= fp.top {
        return 0;
    }
    // `DungeonGlobalSpikes.cs:40-41`: the C# consumes the x draw FIRST and then
    // `Next(surface + 25, Bottom)` throws `ArgumentOutOfRangeException`
    // (`UnifiedRandom.cs:123-126`, which does not call `Sample()`). The port
    // keeps the consumed x draw and bails instead of throwing (deviation
    // recorded in docs/ANALYSIS.md). `lo == hi` does NOT bail: the C# still
    // burns one `Sample()` draw and returns `lo` (`:127-133`, the port's
    // `unified_random::next_range`), so the equal case falls through and
    // `r.range(surface + 25, bottom)` consumes the draw like the reference.
    if (world_surface as i32) + 25 > fp.bottom {
        let _ = r.range(fp.left as u32, fp.right as u32);
        return 0;
    }
    // `:40-44`: the redrawn range's own `lo > hi` throw comes after BOTH the x
    // draw and the world-surface y draw; the port consumes those two draws
    // and then bails (deviation recorded in docs/ANALYSIS.md). The equal range
    // is drawn.
    if (drunk || no_surface) && gen_pos_y + 25 > fp.bottom {
        let _ = r.range(fp.left as u32, fp.right as u32);
        let _ = r.range(world_surface as u32 + 25, fp.bottom as u32);
        return 0;
    }
    let dual = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    let num2 = world.width as f32 / 4200.0;
    // `(int)((double)(42f * num2) * Math.Max(1.0, scalar * 0.25))` — the
    // constant product is computed in f32 (`DungeonGlobalSpikes.cs:31`), then
    // widened; the max is not `mul_add` (that would floor to 0.25 and lose the
    // `Max`).
    let mut num6 = ((42.0f32 * num2) as f64 * (1.0f64).max(global_feature_scalar * 0.25)) as i32;
    if good_world {
        num6 *= 3;
    }
    let mut total = spikes_floor(
        world,
        fp,
        world_surface,
        num6,
        drunk || no_surface,
        gen_pos_y,
        dual,
        gate,
        r,
    );
    total += spikes_ceiling(world, fp, world_surface, num6, no_surface, gen_pos_y, dual, gate, r);
    total
}

/// `DungeonData.CanGenerateFeatureAt`'s generated-room term
/// (`DungeonData.cs:157-164`) for `DungeonGlobalSpikes`: a cell inside a
/// generated room's `OuterBounds` is vetoed when `DungeonRoom.CanGenerateFeatureAt`
/// refuses the feature there. The spike-refusing styles are the LivingWood
/// (13) and Beehive (9) `StyleData` overrides (`DungeonGenerationStyles.cs:27-31`,
/// `:41-51`) and the `BiomeRuggedDungeonRoom` class, which refuses every
/// `DungeonGlobalSpikes` cell through its `BiomeDungeonRoom` base
/// (`BiomeDungeonRoom.cs:27-34`) — the port encodes the room class as its
/// `BiomeRoomType` style set ([`style_is_biome_rugged`]: 2..=9, 11..=14,
/// which contains 9 and 13). Both sets reduce to `style_is_biome_rugged`.
fn room_refuses_spikes(room: &super::dungeon::DungeonRoomRecord, x: i32, y: i32) -> bool {
    let (left, top, right, bottom) = room.outer;
    if x < left || x >= right || y < top || y >= bottom {
        return false;
    }
    style_is_biome_rugged(room.style)
}

/// The C#'s `data.CanGenerateFeatureAt(this, x, y)` inside a spike arm: the
/// generated-`DungeonFeature` bounds (`DungeonData.cs:145-156`) plus the
/// `DungeonEntrance` term (`DungeonData.cs:134-137`) and the generated-room
/// term (`DungeonData.cs:157-164`, [`room_refuses_spikes`]). `DungeonPitTrap`/
/// `DungeonDropTrap`/`DungeonWindow` all refuse `DungeonGlobalSpikes` inside
/// their `Bounds` (`DungeonPitTrap.cs:33-40`, `DungeonDropTrap.cs:28-31`,
/// `DungeonWindow.cs:11-18`).
fn spike_arm_allows(
    world: &World,
    fp: &DungeonFootprint,
    x: i32,
    y: i32,
    gate: SpikeGate,
) -> bool {
    !in_hitbox(gate.feature_bounds, x, y)
        && !gate.rooms.iter().any(|room| room_refuses_spikes(room, x, y))
        && fp.can_generate_at_feature(
            world,
            x,
            y,
            FeatureKind::Spikes,
            gate.entrance,
            gate.entrance_type,
        )
}

/// `DungeonUtils.IsConsideredDungeonWall` (`DungeonUtils.cs:1936-1957`) for
/// the spikes pass: the static `Main.wallDungeon` OR the per-dungeon
/// `genVars.isDungeonWall` set (`gate.dungeon_walls`; `DungeonCrawler.cs:133-183`,
/// `DungeonGlobalSpikes.cs:50-58` floor and `:146-155` ceiling).
fn spike_wall_is_considered(gate: SpikeGate, wall: u16) -> bool {
    DUNGEON_WALLS.contains(&wall) || gate.dungeon_walls.contains(&wall)
}

/// The C#'s first `while (num5 < num6)` — floor spikes (`:36-129`).
#[allow(clippy::too_many_arguments)]
fn spikes_floor(
    world: &mut World,
    fp: &DungeonFootprint,
    world_surface: f64,
    num6: i32,
    redraw_from_gen_pos: bool,
    gen_pos_y: i32,
    dual: bool,
    gate: SpikeGate,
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
        let mut flag2 = wall_is(world, x0, y, fp.wall);
        // `:49-58`: only a dual dungeon widens the wall test and turns the
        // Temple wall (87) into a wooden spike with the two-tile tail off.
        if dual {
            flag2 = in_world(world, x0, y, 0)
                && spike_wall_is_considered(gate, world.tiles[world.index(x0, y)].wall);
            if wall_is(world, x0, y, 87) {
                kind = WOODEN_SPIKE;
                flag = false;
            }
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
                && fp.can_support_spike(world, x0 - 1, y, gate)
                && !active(world, x0 - 1, y - step)
                && !active(world, x0 + 1, y - step)
            {
                num5 += 1;
                // Left arm (`:68-91`).
                let mut budget = r.range(5, 13) as i32;
                let mut x = x0;
                while active(world, x - 1, y)
                    && fp.can_support_spike(world, x - 1, y, gate)
                    && active(world, x, y + step)
                    && active(world, x, y)
                    && !active(world, x, y - step)
                    && budget > 0
                {
                    if !spike_arm_allows(world, fp, x, y, gate)
                        || !spike_arm_allows(world, fp, x, y - step, gate)
                    {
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
                    && fp.can_support_spike(world, x + 1, y, gate)
                    && active(world, x, y + step)
                    && active(world, x, y)
                    && !active(world, x, y - step)
                    && budget > 0
                {
                    if !spike_arm_allows(world, fp, x, y, gate)
                        || !spike_arm_allows(world, fp, x, y - step, gate)
                    {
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
#[allow(clippy::too_many_arguments)]
fn spikes_ceiling(
    world: &mut World,
    fp: &DungeonFootprint,
    world_surface: f64,
    num6: i32,
    no_surface: bool,
    gen_pos_y: i32,
    dual: bool,
    gate: SpikeGate,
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
        let mut flag2 = wall_is(world, x, y0, fp.wall);
        // `:146-155`: the ceiling half's twin of the dual-dungeon gate.
        if dual {
            flag2 = in_world(world, x, y0, 0)
                && spike_wall_is_considered(gate, world.tiles[world.index(x, y0)].wall);
            if wall_is(world, x, y0, 87) {
                kind = WOODEN_SPIKE;
                flag = false;
            }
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
                && fp.can_support_spike(world, x, y0 - 1, gate)
                && !active(world, x - step, y0 - 1)
                && !active(world, x - step, y0 + 1)
            {
                num5 += 1;
                // Up arm (`:157-186`).
                let mut budget = r.range(5, 13) as i32;
                let mut y = y0;
                while active(world, x, y - 1)
                    && fp.can_support_spike(world, x, y - 1, gate)
                    && active(world, x + step, y)
                    && active(world, x, y)
                    && !active(world, x - step, y)
                    && budget > 0
                {
                    if !spike_arm_allows(world, fp, x, y, gate)
                        || !spike_arm_allows(world, fp, x - step, y, gate)
                    {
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
                    && fp.can_support_spike(world, x, y + 1, gate)
                    && active(world, x + step, y)
                    && active(world, x, y)
                    && !active(world, x - step, y)
                    && budget > 0
                {
                    if !spike_arm_allows(world, fp, x, y, gate)
                        || !spike_arm_allows(world, fp, x - step, y, gate)
                    {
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
fn solid_kind(world: &World, kind: u16) -> bool {
    super::dungeon_room_content::CrackedSolidity(false).solid_kind_in(world, kind)
}

/// `WorldGen.SolidTile` (`WorldGen.cs:70872-70893`): active, solid,
/// non-solid-top, not a half brick, no slope.
fn solid(world: &World, x: i32, y: i32) -> bool {
    if !in_world(world, x, y, 0) {
        return false;
    }
    let t = &world.tiles[world.index(x, y)];
    t.active()
        && !t.inactive()
        && solid_kind(world, t.kind)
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
            || !solid_kind(world, t.kind)
            || crate::tiledata::TILE_SOLID_TOP.has(t.kind);
        if !passable {
            return false;
        }
    }
}

/// `WorldGen.Place1x2Top` (`WorldGen.cs:47138-47161`): a lantern hanging under
/// a solid tile, two rows tall, `style * 36` into the sheet.
pub(crate) fn place_1x2_top(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if !in_world(world, x, y, 0) || !in_world(world, x, y + 1, 0) {
        return;
    }
    let t = &world.tiles[world.index(x, y - 1)];
    let above_ok = t.active()
        && !t.inactive()
        && solid_kind(world, t.kind)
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

/// `WorldGen.PlaceChand` (`WorldGen.cs:53260-53331`): the 3x3 chandelier.
pub(crate) fn place_chand(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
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
        && solid_kind(world, t.kind)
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

/// `Main.tile[x, y]` when the cell is inside the world.
fn tile_opt(world: &World, x: i32, y: i32) -> Option<&Tile> {
    if in_world(world, x, y, 0) {
        Some(&world.tiles[world.index(x, y)])
    } else {
        None
    }
}

/// `TileFrameImportant`'s switch arm (`WorldGen.cs:86500-86568`): the switch's
/// `frameX` follows its anchor — `0` with a solid floor below, `18` on a left
/// wall/beam, `36` on a right wall/beam, `54` on a bare dungeon wall
/// (`wall > 0`), and `None` is the C#'s `KillTile(i, j)` arm (`:86567`) when
/// the wall is 0. `frameY` stays 0 (`PlaceTile`'s case 136 falls to the inner
/// default `WorldGen.cs:60831-60833`, leaving the fresh tile's `frameY`).
fn switch_frame_x(world: &World, x: i32, y: i32) -> Option<i16> {
    // `:86521-86551`: `num` is only taken from an nactive, unsloped,
    // non-half-brick below tile, and it must be a solid, non-solid-top floor.
    if let Some(below) = tile_opt(world, x, y + 1) {
        if below.active()
            && !below.inactive()
            && !below.half_brick()
            && !below.top_slope()
            && solid_kind(world, below.kind)
            && !crate::torch::no_attach_pub(below.kind)
            && (below.slope() == 0 || below.bottom_slope())
        {
            return Some(0);
        }
    }
    // `:86553-86556`: the left wall (solid, beam, or the tree-trunk triple).
    let left = tile_opt(world, x - 1, y);
    if let Some(left) = left {
        let solid_left = left.active()
            && !left.inactive()
            && (left.left_slope() || left.slope() == 0)
            && !left.half_brick()
            && solid_kind(world, left.kind)
            && !crate::torch::no_attach_pub(left.kind);
        let beam_left = left.active()
            && !left.inactive()
            && crate::tiledata::SET_IS_BEAM.has(left.kind);
        let tree_left = left.active()
            && !left.inactive()
            && crate::torch::is_tree_type(left.kind as i32)
            && crate::torch::is_tree_type(nactive_kind_at(world, x - 1, y - 1))
            && crate::torch::is_tree_type(nactive_kind_at(world, x - 1, y + 1));
        if solid_left || beam_left || tree_left {
            return Some(18);
        }
    }
    // `:86557-86560`: the right wall (solid, beam, or the tree-trunk triple).
    let right = tile_opt(world, x + 1, y);
    if let Some(right) = right {
        let solid_right = right.active()
            && !right.inactive()
            && (right.right_slope() || right.slope() == 0)
            && !right.half_brick()
            && solid_kind(world, right.kind)
            && !crate::torch::no_attach_pub(right.kind);
        let beam_right = right.active()
            && !right.inactive()
            && crate::tiledata::SET_IS_BEAM.has(right.kind);
        let tree_right = right.active()
            && !right.inactive()
            && crate::torch::is_tree_type(right.kind as i32)
            && crate::torch::is_tree_type(nactive_kind_at(world, x + 1, y - 1))
            && crate::torch::is_tree_type(nactive_kind_at(world, x + 1, y + 1));
        if solid_right || beam_right || tree_right {
            return Some(36);
        }
    }
    // `:86561-86568`: `wall > 0` frames 54; the `wall == 0` arm kills the tile
    // (`KillTile(i, j)`), expressed as `None` for the caller.
    if tile_opt(world, x, y).is_some_and(|t| t.wall > 0) {
        Some(54)
    } else {
        None
    }
}

/// `DungeonGlobalLights.Lights_GenerateSwitch` (`DungeonGlobalLights.cs:161-211`):
/// find a reachable spot below the light, place a switch (136), wire the
/// L-shaped path to the light's tile and sometimes flip the light's frames
/// (`Next(3) > 0`).
fn lights_generate_switch(
    world: &mut World,
    x: i32,
    y: i32,
    sets: &[DungeonTileSets],
    r: &mut HallSeed,
) {
    let is_wall = |w: u16| is_considered_dungeon_wall(sets, 0, w, false);
    let is_tile = |k: u16| is_considered_dungeon_tile(sets, 0, k, false);
    for _ in 0..1000 {
        let sx = x + r.range(0, 25) as i32 - 12;
        let sy = y + r.range(3, 21) as i32;
        if active(world, sx, sy)
            || active(world, sx, sy + 1)
            || !is_tile(kind_at(world, sx - 1, sy))
            || !is_tile(kind_at(world, sx + 1, sy))
            || !can_hit(world, sx, sy, x, y)
        {
            continue;
        }
        let supported = (solid(world, sx - 1, sy) && kind_at(world, sx - 1, sy) != 10)
            || (solid(world, sx + 1, sy) && kind_at(world, sx + 1, sy) != 10)
            || solid(world, sx, sy + 1);
        if supported
            && is_wall(world.tiles[world.index(sx, sy)].wall)
            && (is_tile(kind_at(world, sx - 1, sy)) || is_tile(kind_at(world, sx + 1, sy)))
        {
            // `WorldGen.PlaceTile(num, num2, 136, mute: true)`
            // (`WorldGen.cs:60070-60073`) opens with the inactive-cell
            // `tile.Clear(Tile|TilePaint|Slope)` before case 136 activates and
            // frames the switch (`:60353-60372`).
            place_tile_clear_inactive(world, sx, sy);
            let i = world.index(sx, sy);
            match switch_frame_x(world, sx, sy) {
                Some(frame_x) => {
                    world.tiles[i].kind = SWITCH;
                    world.tiles[i].flags |= FLAG_ACTIVE;
                    world.tiles[i].frame_x = frame_x;
                    world.tiles[i].frame_y = 0;
                    mark_important(world, SWITCH);
                }
                None => {
                    // `:86567 KillTile(i, j)` — the wall == 0 arm kills the switch.
                    world.tiles[i].kind = 0;
                }
            }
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

/// `DungeonGlobalLights.Lights` (`DungeonGlobalLights.cs:24-159`): the
/// dungeon's lanterns (tile 42, two rows under a solid tile), chandeliers
/// (tile 34, 3x3), and a wired wall switch for each one.
///
/// `entrance` is `data.dungeonEntrance.Bounds` — the port's entrance shaft.
/// Returns the number of lights placed (the C#'s `num4`).
///
/// The classic-world wrapper: `dungeonGenerationStyles` is the single style-0
/// wrapper (`GetCurrentDungeonStyle`, `DungeonGenerationStyles.cs:680-720`:
/// `Style = 0`, empty item arrays) and there are no generated feature bounds.
/// The live call uses [`place_lights_scoped`] with the real `style_list` and
/// `trap_bounds` (`dungeon.rs:3891-3902`).
#[allow(clippy::too_many_arguments)]
pub fn place_lights(
    world: &mut World,
    fp: &DungeonFootprint,
    entrance: Option<(i32, i32, i32, i32)>,
    styles: &DungeonLightStyles,
    global_feature_scalar: f64,
    r: &mut HallSeed,
) -> usize {
    place_lights_scoped(
        world,
        fp,
        entrance,
        styles,
        global_feature_scalar,
        &LightGate {
            styles: &[CLASSIC_LIGHT_STYLE],
            feature_bounds: &[],
        },
        r,
    )
}

/// `genVars.dungeonGenerationStyles` on a classic world
/// (`GetCurrentDungeonStyle`, `DungeonGenerationStyles.cs:680-720`): `Style = 0`,
/// non-null empty `ChandelierItemTypes`/`LanternItemTypes`, `BrickWallType` is
/// the dungeon's `wallDungeon` brick. The ids the wrapper's `BrickTileType` /
/// `BrickWallType` / windows carry are the real ones in the C#, but
/// `GetStyleForWall`'s style-0 arm (`Main.wallDungeon[wall]`,
/// `DungeonGenerationStyles.cs:749-752`) resolves every dungeon wall to it
/// first, so the placeholder `u16::MAX` ids here are never matched by
/// `wall_is_in_style` and keep `DungeonTileSets::build` from adding a bogus 0
/// to the set.
const CLASSIC_LIGHT_STYLE: RoomStyle = RoomStyle {
    style: 0,
    brick_tile: u16::MAX,
    brick_grass_tile: None,
    brick_cracked_tile: u16::MAX,
    brick_wall: u16::MAX,
    extra_tiles: &[],
    extra_walls: &[],
    pit_trap_tile: u16::MAX,
    window_glass_wall: u16::MAX,
    window_closed_glass_wall: u16::MAX,
    window_edge_wall: u16::MAX,
    platform_items: &[],
    bookshelf_min_max: None,
    sub_styles: &[],
};

/// `DungeonData.CanGenerateFeatureAt`'s generated-feature term
/// (`DungeonData.cs:145-156`) plus `data.genVars.dungeonGenerationStyles`
/// (`DungeonGlobalLights.cs:77-139`) for the lights pass.
pub(crate) struct LightGate<'a> {
    /// `genVars.dungeonGenerationStyles` (`DungeonCrawler.cs:111-128`): the
    /// single style-0 wrapper on a classic world, the quad `[Cavern, evil,
    /// Jungle, current]` under `dualDungeons`.
    pub styles: &'a [RoomStyle],
    /// Generated `DungeonFeature.Bounds` that refuse `DungeonGlobalLights`
    /// (`DungeonData.cs:145-156`): `DungeonPitTrap` (`DungeonPitTrap.cs:33-40`),
    /// `DungeonDropTrap` (`DungeonDropTrap.cs:28-31`) and `DungeonWindow`
    /// (`DungeonWindow.cs:11-18`) all return false for the lights pass.
    /// `DungeonPillar`/`DungeonTileClump` return true. Rooms never veto lights
    /// (every `DungeonGenerationStyleData.CanGenerateFeatureAt` override
    /// returns true for `DungeonGlobalLights`), and the entrance term is true
    /// for all three entrance types (`DungeonEntrance.cs:39-46`,
    /// `DomeDungeonEntrance.cs:31-38`, `TowerDungeonEntrance.cs:31-38`).
    pub feature_bounds: &'a [(i32, i32, i32, i32)],
}

/// `DungeonGenerationStyleData.ChandelierItemTypes` per style id
/// (`DungeonGenerationStyles.cs`). `None` mirrors the C# `null` row (the
/// chandelier arm is skipped with no draw, `DungeonGlobalLights.cs:78`);
/// `Some(&[])` is the style-0 wrapper's `new int[0]` (`:700`), which takes the
/// `chandelierItemType` fallback (`:81-88`).
fn chandelier_items_for_style(style: u8) -> Option<&'static [i32]> {
    match style {
        0 => Some(&[]),
        1 => Some(&[106, 107, 108, 710, 711, 712, 5885]),
        2 => Some(&[2059, 5804]),
        3 => Some(&[4305]),
        4 => Some(&[2056, 3964, 5762]),
        5 => Some(&[2142, 2057, 5783]),
        6 => Some(&[2061, 3894]),
        7 => Some(&[2543]),
        8 => Some(&[2060]),
        9 => Some(&[2058]),
        10 => Some(&[2062]),
        11 => Some(&[5555]),
        12 => Some(&[106, 107, 108, 710, 711, 712]),
        13 | 14 => Some(&[2141]),
        15 => Some(&[3894]),
        _ => None,
    }
}

/// `DungeonGenerationStyleData.LanternItemTypes` per style id
/// (`DungeonGenerationStyles.cs`). `None` mirrors the C# `null` row: the
/// lantern arm is skipped WITHOUT the loop break
/// (`DungeonGlobalLights.cs:115`, `:148`) and the scan continues upward.
fn lantern_items_for_style(style: u8) -> Option<&'static [i32]> {
    match style {
        0 => Some(&[]),
        1 => Some(&[2037, 5890]),
        2 => Some(&[2040, 5810]),
        3 => Some(&[4309]),
        4 => Some(&[2033, 3970, 5768]),
        5 => Some(&[2146, 2034, 5789]),
        6 => Some(&[2039, 3891]),
        7 => Some(&[2546]),
        8 => Some(&[2038, 4578]),
        9 => Some(&[2035]),
        10 => Some(&[2041]),
        11 => Some(&[5560]),
        12 => Some(&[2037]),
        13 | 14 => Some(&[2145]),
        15 => Some(&[3891]),
        _ => None,
    }
}

/// `ItemID.Sets.DerivedPlacementDetails[item]` (`ItemID.cs:1422-1443`) — the
/// item's `(createTile, placeStyle)` from `Item.cs` (`DefaultToPlaceableTile`
/// or `createTile`/`placeStyle` in `SetDefaults`) for every chandelier (tile
/// 34) and lantern (tile 42) item the style rows name:
/// 106/107/108/710/711/712 = 34/0-5, 2033-2041 lanterns = 42/11-19,
/// 2055-2065 chandeliers = 34/8-14 (2056..2062 = 8..14), 2141-2144
/// chandeliers = 34/18-21, 2145-2148 lanterns = 42/22-25, 2543 = 34/24,
/// 2546 = 42/28, 2652-2657 chandeliers = 34/27-32, 3891 = 42/37,
/// 3894 = 34/37, 3964 = 34/39, 3970 = 42/39, 4305 = 34/44, 4309 = 42/44,
/// 4578 = 42/45, 5555 = 34/49, 5560 = 42/49, 5744 = 34/53, 5762 = 34/54,
/// 5768 = 42/54, 5783 = 34/55, 5789 = 42/55, 5804 = 34/56, 5810 = 42/56,
/// 5885 = 34/60, 5890 = 42/60.
fn light_item_placement(item: i32) -> Option<(u16, i32)> {
    Some(match item {
        106 => (CHANDELIER, 0),
        107 => (CHANDELIER, 1),
        108 => (CHANDELIER, 2),
        710 => (CHANDELIER, 3),
        711 => (CHANDELIER, 4),
        712 => (CHANDELIER, 5),
        2033 => (LANTERN, 11),
        2034 => (LANTERN, 12),
        2035 => (LANTERN, 13),
        2037 => (LANTERN, 15),
        2038 => (LANTERN, 16),
        2039 => (LANTERN, 17),
        2040 => (LANTERN, 18),
        2041 => (LANTERN, 19),
        2056 => (CHANDELIER, 8),
        2057 => (CHANDELIER, 9),
        2058 => (CHANDELIER, 10),
        2059 => (CHANDELIER, 11),
        2060 => (CHANDELIER, 12),
        2061 => (CHANDELIER, 13),
        2062 => (CHANDELIER, 14),
        2141 => (CHANDELIER, 18),
        2142 => (CHANDELIER, 19),
        2145 => (LANTERN, 22),
        2146 => (LANTERN, 23),
        2543 => (CHANDELIER, 24),
        2546 => (LANTERN, 28),
        2652 => (CHANDELIER, 27),
        2653 => (CHANDELIER, 28),
        2654 => (CHANDELIER, 29),
        3891 => (LANTERN, 37),
        3894 => (CHANDELIER, 37),
        3964 => (CHANDELIER, 39),
        3970 => (LANTERN, 39),
        4305 => (CHANDELIER, 44),
        4309 => (LANTERN, 44),
        4578 => (LANTERN, 45),
        5555 => (CHANDELIER, 49),
        5560 => (LANTERN, 49),
        5744 => (CHANDELIER, 53),
        5762 => (CHANDELIER, 54),
        5768 => (LANTERN, 54),
        5783 => (CHANDELIER, 55),
        5789 => (LANTERN, 55),
        5804 => (CHANDELIER, 56),
        5810 => (LANTERN, 56),
        5885 => (CHANDELIER, 60),
        5890 => (LANTERN, 60),
        _ => return None,
    })
}

/// `DungeonGlobalLights.Lights` (`DungeonGlobalLights.cs:24-159`) with the
/// full `data.CanGenerateFeatureAt(this, num6, num8)` gate (the generated
/// pit/drop-trap/window bounds) and the `dungeonGenerationStyles` /
/// `GetStyleForWall` / `ChandelierItemTypes` / `LanternItemTypes` arms.
#[allow(clippy::too_many_arguments)]
pub(crate) fn place_lights_scoped(
    world: &mut World,
    fp: &DungeonFootprint,
    entrance: Option<(i32, i32, i32, i32)>,
    styles: &DungeonLightStyles,
    global_feature_scalar: f64,
    gate: &LightGate<'_>,
    r: &mut HallSeed,
) -> usize {
    if fp.right <= fp.left || fp.bottom <= fp.top {
        return 0;
    }
    // `DungeonCrawler.cs:133-183` — the per-dungeon wall/tile sets
    // (`GenVars.CurrentDungeonGenVars.isDungeonWall`/`isDungeonTile`): the base
    // `Main.wallDungeon`/`Main.tileDungeon` plus, under DualDungeon, every
    // style/sub-style brick and extra wall/tile. The classic wrapper's
    // placeholder row adds nothing.
    let wall_sets = [DungeonTileSets::build(gate.styles, true)];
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
        if is_considered_dungeon_wall(&wall_sets, 0, wall_at(world, x, y), false) {
            let mut y2 = y;
            while y2 > fp.top {
                let ok = active(world, x, y2 - 1)
                    && is_considered_dungeon_tile(
                        &wall_sets,
                        0,
                        kind_at(world, x, y2 - 1),
                        false,
                    )
                    && fp.can_generate_at(world, x, y2)
                    && !in_hitbox(gate.feature_bounds, x, y2)
                    && (entrance.is_some_and(|e| x >= e.0 && x < e.2 && y2 >= e.1 && y2 < e.3)
                        || is_considered_dungeon_wall(
                            &wall_sets,
                            0,
                            wall_at(world, x, y2),
                            false,
                        ));
                if !ok {
                    y2 -= 1;
                    continue;
                }
                // The 30x30 "already lit" box (`:44-58`).
                let mut flag = false;
                for i in (x - 15)..(x + 15) {
                    for j in (y2 - 15)..(y2 + 15) {
                        // `DungeonGlobalLights.cs:48` requires `i > 0 && j > 0`
                        // (the C# also bounds the far side; `in_world` covers
                        // that) — column/row 0 are never seeded.
                        if i > 0
                            && j > 0
                            && in_world(world, i, j, 0)
                            && matches!(kind_at(world, i, j), LANTERN | CHANDELIER)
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
                // The chandelier arm (`:64-107`): a 1-in-7 roll where a 15-row
                // clearance below opens the 3x3.
                let mut flag2 = false;
                if r.next(7) == 0 {
                    let mut blocked = false;
                    for k in 0..15 {
                        if solid(world, x, y2 + k) {
                            blocked = true;
                            break;
                        }
                    }
                    if !blocked {
                        let wall = world.tiles[world.index(x, y2)].wall;
                        if let Some(s) = style_for_wall(gate.styles, wall)
                            .map(|idx| style_at(gate.styles, idx))
                        {
                            // `:78` — a null `ChandelierItemTypes` row skips
                            // the arm with no draw.
                            if let Some(items) = chandelier_items_for_style(s.style) {
                                // `:81-92`: empty list or Style == 0 falls
                                // back to `chandelierItemType` (5744 -> tile
                                // 34 / style 53 on the painted wall band
                                // 94..=105, `Item.cs:45029-45030`); otherwise
                                // the item pick draws `Next(length)`.
                                let placement = if items.is_empty() || s.style == 0 {
                                    let style = if (94..=105).contains(&wall) {
                                        53
                                    } else {
                                        styles.chandelier_style
                                    };
                                    Some((CHANDELIER, style))
                                } else {
                                    let item = items[r.next(items.len() as u32) as usize];
                                    light_item_placement(item)
                                };
                                if let Some((kind, tile_style)) = placement {
                                    place_chand(world, x, y2, kind, tile_style);
                                    if kind_at(world, x, y2) == CHANDELIER {
                                        flag2 = true;
                                        attempts = 0;
                                        placed += 1;
                                        lights_generate_switch(world, x, y2, &wall_sets, r);
                                    }
                                }
                            }
                        }
                    }
                }
                if flag2 {
                    break;
                }
                // The lantern arm (`:112-149`).
                let wall = world.tiles[world.index(x, y2)].wall;
                let resolved2 =
                    style_for_wall(gate.styles, wall).map(|idx| style_at(gate.styles, idx));
                // `:115` — `if (styleForWall2 == null || styleForWall2.LanternItemTypes != null)`:
                // a null item list skips the arm and does NOT break the scan.
                let lantern_items: Option<&'static [i32]> = match resolved2 {
                    None => Some(&[]),
                    Some(s) => lantern_items_for_style(s.style),
                };
                let Some(resolved_items) = lantern_items else {
                    y2 -= 1;
                    continue;
                };
                let (kind, style) = match resolved2 {
                    // `:117` — `Style == 0 || Length == 0` takes the
                    // `lanternStyles` fallback (the `Next(3)` painted-wall
                    // roll).
                    Some(s)
                        if s.style != 0 && !resolved_items.is_empty() =>
                    {
                        let item = resolved_items[r.next(resolved_items.len() as u32) as usize];
                        match light_item_placement(item) {
                            Some((tile, tile_style)) => (tile, tile_style),
                            None => {
                                y2 -= 1;
                                continue;
                            }
                        }
                    }
                    _ => {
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
                        (LANTERN, style)
                    }
                };
                place_1x2_top(world, x, y2, kind, style);
                if kind_at(world, x, y2) == kind {
                    attempts = 0;
                    placed += 1;
                    lights_generate_switch(world, x, y2, &wall_sets, r);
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
/// (`DungeonGlobalWallVariants.cs:55-127`): a flood fill that repaints the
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
    spread_wall_dungeon_with_bounds(
        world,
        fp,
        entrance,
        x,
        y,
        wall,
        dungeon_wall_only,
        &[],
    );
}

/// [`spread_wall_dungeon`] with the generated-feature bounds whose
/// `CanGenerateFeatureAt` refuses `DungeonGlobalWallVariants`
/// (`DungeonData.cs:145-156`): only `DungeonDropTrap` refuses every feature
/// (`DungeonDropTrap.cs:28-31`); `DungeonPitTrap` and `DungeonWindow` allow
/// wall variants.
#[allow(clippy::too_many_arguments)]
pub fn spread_wall_dungeon_with_bounds(
    world: &mut World,
    fp: &DungeonFootprint,
    entrance: Option<(i32, i32, i32, i32)>,
    x: i32,
    y: i32,
    wall: u16,
    dungeon_wall_only: bool,
    feature_bounds: &[(i32, i32, i32, i32)],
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
                || in_hitbox(feature_bounds, cx, cy)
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
/// (`DungeonGlobalWallVariants.cs:24-53`): five rounds over the dungeon's wall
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
    wall_variants_with_bounds(world, fp, entrance, wall_variants, world_surface, r, &[])
}

/// [`wall_variants`] with the generated-feature veto bounds threaded to
/// [`spread_wall_dungeon_with_bounds`] (`DungeonGlobalWallVariants.cs:82`).
#[allow(clippy::too_many_arguments)]
pub fn wall_variants_with_bounds(
    world: &mut World,
    fp: &DungeonFootprint,
    entrance: Option<(i32, i32, i32, i32)>,
    wall_variants: [u16; 3],
    world_surface: f64,
    r: &mut HallSeed,
    feature_bounds: &[(i32, i32, i32, i32)],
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
                        spread_wall_dungeon_with_bounds(
                            world,
                            fp,
                            entrance,
                            k,
                            l,
                            variant,
                            true,
                            feature_bounds,
                        );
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

/// `WorldGen.SetBoulderSolidity`'s id list (`WorldGen.cs:11035-11046`):
/// `Main.tileSolid[138, 484, 664, 711..716]` is toggled off/on around the
/// trap floor scan and the `type == 0` walk on a No-Traps seed. Tile 665 is
/// a `TileID.Sets.Boulders` member (`TileID.cs:195`) but the C# list omits
/// it (and `Main.cs:7748-7759` never marks it solid), so it is NOT here.
const NO_TRAPS_BOULDER_SOLIDITY: &[u16] = &[138, 484, 664, 711, 712, 713, 714, 715, 716];

/// `WorldGen.SolidTile` with the trap pass's solidity overrides: the
/// `Main.tileSolid[379] = false` window (`DungeonGlobalTraps.cs:32`) and,
/// on a No-Traps seed, `SetBoulderSolidity(solid: false)` around the floor
/// scan (`WorldGen.cs:8889-8892`, restored `:8909-8912`) and set again for
/// the `type == 0` arm (`:9006-9009`; the restore at `:9167` is case 1 only
/// and `:9460-9463` only runs when the switch falls through, so every
/// `SolidTile` use in case 0 sees the boulder ids non-solid).
fn solid_for_trap(world: &World, x: i32, y: i32) -> bool {
    if !in_world(world, x, y, 0) {
        return false;
    }
    let t = &world.tiles[world.index(x, y)];
    if t.kind == GEYSER_TRAP {
        return false;
    }
    if world.seeds.contains(crate::seeds::SeedFlags::NO_TRAPS)
        && NO_TRAPS_BOULDER_SOLIDITY.contains(&t.kind)
    {
        return false;
    }
    solid(world, x, y)
}

/// `WorldGen.SolidTile2` (`WorldGen.cs:71253-71270`): active, solid, and
/// either unsloped or a top-sloped platform (`TileID.Sets.Platforms`), not a
/// half brick and not actuated. `Main.tile` is a plain array: an out-of-range
/// index throws into the bare `catch` (`:71266-71268`) and falls to
/// `return false`; only an in-array null slot returns true, and the port's
/// dense grid has no in-world null. Line 71261 is
/// `((Platforms[type] && (halfBrick() || topSlope())) || slope() == 0) && !halfBrick()`.
fn solid_tile_2(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = tile_opt(world, x, y) else {
        return false;
    };
    t.active()
        && solid_kind(world, t.kind)
        && ((crate::tiledata::SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope()))
            || t.slope() == 0)
        && !t.half_brick()
        && !t.inactive()
}

/// `WorldGen.Place1x1`'s frame arm (`WorldGen.cs:45656-45671`): the three
/// vertical-style tiles put the style in `frame_x`; everything else — the 135
/// plates and 137 dart traps this pass writes — puts it in `frame_y` and
/// leaves `frame_x` alone, so a plate is read back from `frameY / 18`
/// (`WorldGen.cs:66205-66206`).
fn place_1x1(world: &mut World, x: i32, y: i32, kind: u16, style: u16) {
    if !in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    world.tiles[i].kind = kind;
    world.tiles[i].flags |= FLAG_ACTIVE;
    match kind {
        36 | 144 | 239 => {
            world.tiles[i].frame_x = (style * 18) as i16;
            world.tiles[i].frame_y = 0;
        }
        _ => {
            world.tiles[i].frame_y = (style * 18) as i16;
        }
    }
    mark_important(world, kind);
}

/// `Tile.Clear(TileDataType.Tile | TileDataType.TilePaint | TileDataType.Slope)`
/// (`Tile.cs:744-777`) as `WorldGen.PlaceTile` runs it on an inactive cell
/// (`WorldGen.cs:60070-60073`): zeroes the type and frames, clears the block
/// paint/coatings (`ClearBlockPaintAndCoating`, `Tile.cs:904-909`: paint,
/// `fullbrightBlock`, `invisibleBlock`) and the slope/half-brick. The wall,
/// wall paint, liquid, wires and actuator bits survive (they are outside the
/// mask).
fn place_tile_clear_inactive(world: &mut World, x: i32, y: i32) {
    if !in_world(world, x, y, 0) {
        return;
    }
    {
        let idx = world.index(x, y);
        let t = &mut world.tiles[idx];
        t.kind = 0;
        t.flags &= !(FLAG_ACTIVE | FLAG_HALF_BRICK | FLAG_FULLBRIGHT);
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_slope(0);
        t.set_paint(0);
    }
    world.set_invisible_block(x, y, false);
}

std::thread_local! {
    /// `GenVars.DualDungeon_AllowTrapGenerationInDungeon` (`WorldGen.cs:8863`):
    /// only `DungeonGlobalTraps.Traps` sets it true
    /// (`DungeonGlobalTraps.cs:33`) and restores it false at `:154`. The C#
    /// field is a process static; worldgen runs on one thread, so a
    /// thread-local models the same window without threading a flag through
    /// every `placeTrap_CanContinue` call.
    static DUAL_ALLOW_TRAP_IN_DUNGEON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// RAII window for `DualDungeon_AllowTrapGenerationInDungeon`.
struct DualTrapAllowGuard(bool);

impl DualTrapAllowGuard {
    fn enter() -> Self {
        let prev = DUAL_ALLOW_TRAP_IN_DUNGEON.with(|c| c.replace(true));
        Self(prev)
    }
}

impl Drop for DualTrapAllowGuard {
    fn drop(&mut self) {
        DUAL_ALLOW_TRAP_IN_DUNGEON.with(|c| c.set(self.0));
    }
}

/// `WorldGen.placeTrap_CanContinue` (`WorldGen.cs:8857-8868`): the
/// unbreakable dungeon wall blocks the walk, and on a `dualDungeons` world a
/// cell inside any potential dungeon bounds is refused unless the traps pass
/// holds `GenVars.DualDungeon_AllowTrapGenerationInDungeon` (the RAII window
/// above).
fn trap_can_continue(world: &World, x: i32, y: i32) -> bool {
    if !in_world(world, x, y, 0) {
        return false;
    }
    if world.tiles[world.index(x, y)].wall == UNBREAKABLE_WALL {
        return false;
    }
    if world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS)
        && !DUAL_ALLOW_TRAP_IN_DUNGEON.with(|c| c.get())
        && in_any_potential_dungeon_bounds(world, x, y)
    {
        return false;
    }
    true
}

/// `DungeonUtils.InAnyPotentialDungeonBounds(x, y)` (`DungeonUtils.cs:2141-2154`):
/// the point lies in any `outerPotentialDungeonBounds`. On `dualDungeons` the
/// two `GenVars.dungeonGenVars` entries are created with `leftDungeon = true`
/// and `false` (`DungeonCrawler.cs:109`), so both side rects are tested.
fn in_any_potential_dungeon_bounds(world: &World, x: i32, y: i32) -> bool {
    let underground = world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
        || world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::NO_SURFACE);
    [true, false].iter().any(|&left| {
        let (_, outer) = super::dungeon_genvars::create_potential_dungeon_bounds(
            world.width,
            world.height,
            world.world_surface,
            world.surface_high,
            world.height - 200,
            left,
            underground,
        );
        outer.contains(x, y)
    })
}

/// `WorldGen.IsTileNearby` (`WorldGen.cs:8810-8832`).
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

/// `WorldGen.CanGeneratePressurePlateAt` (`WorldGen.cs:11055-11075`).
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
        && (solid_kind(world, t.kind) || crate::tiledata::TILE_SOLID_TOP.has(t.kind))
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

/// `Main.tile[x, y]?.type` guarded by `nactive()`: `WorldGen.cs:86533-86548`
/// fills `tree`/`tree2`/`tree3`/`tree4` only from a non-null, nactive cell and
/// leaves the `-1` default otherwise, so `IsTreeType` is false for an inactive
/// or actuated tree-kind cell.
fn nactive_kind_at(world: &World, x: i32, y: i32) -> i32 {
    if nactive(world, x, y) {
        kind_at(world, x, y) as i32
    } else {
        -1
    }
}

/// `WorldGen.placeTrap(x2, y2, 0)` — the dungeon trap pass's trap
/// (`WorldGen.cs:8870-9465`): the dart trap (case 0) and, on a No-Traps +
/// Tenth-Anniversary world, the boulder trap the `:8959-8962` roll promotes it
/// to (case 1, shared with `structures::place_trap`). The dungeon caller's
/// `type` is 0, so the `type == -1` variant rolls never run; the `Next(4)`
/// promotion draw is NOT gated on `type == -1` and always fires on that seed.
///
/// The trap is a pressure plate (135) on the floor at `(x2, num)`, a dart trap
/// (137) in the wall found 5..50 tiles to one side, and the wire run between
/// them.
pub fn place_dart_trap(world: &mut World, x2: i32, y2: i32, r: &mut HallSeed) -> bool {
    // `WorldGen.cs:8874-8877`: `SecretSeed.Variations.actuallyNoTrapsForRealIMeanIt`
    // short-circuits `placeTrap` to a counted success (nothing is placed).
    // The getter (`WorldGen.cs:269-279`) is the raw bit AND fewer than four
    // active secret seeds (`pipeline::actually_no_traps_for_real`).
    if super::pipeline::actually_no_traps_for_real(world.micro_seeds) {
        return true;
    }
    if !trap_can_continue(world, x2, y2) {
        return false;
    }
    // `WorldGen.cs:8883-8886`: refuse a roll point within 100 of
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
    // A boulder (70) within 20 tiles already owns this corner — unless the
    // No-Traps seed disabled the boulder pass (`WorldGen.cs:8914`:
    // `!noTrapsWorldGen && IsTileNearby(x2, num, 70, 20)`).
    let no_traps = world.seeds.contains(crate::seeds::SeedFlags::NO_TRAPS);
    if !no_traps && is_tile_nearby(world, x2, num, 70, 20) {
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
    // `WorldGen.cs:8930-8963`: the non-remix `type` arm. The `type == -1`
    // variant rolls never run for the dungeon caller's `type = 0`, but the
    // `noTrapsWorldGen && tenthAnniversaryWorldGen` promotion is NOT gated on
    // `type == -1`: it always draws `Next(4)` and promotes to the boulder trap
    // (`type = 1`, the switch's case 1 at `:9156`). It sits AFTER the lava
    // flag and BEFORE the `InWorld` / lava / near-underworld rejects (`:8964`).
    let mut trap_type = 0i32;
    if no_traps
        && world
            .seeds
            .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
        && !world.seeds.contains(crate::seeds::SeedFlags::REMIX)
        && r.next(4) == 0
    {
        trap_type = 1;
    }
    // `:8968-8975`: the lava and near-underworld guards reject every type but
    // the geyser (3), which this pass never selects.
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
    // `:8989-9001`: a boulder trap (type 1) whose 7x7 box around the plate
    // sees active snow/ice (147/161) downgrades to the dart trap (type 0).
    if trap_type == 1 {
        for i in (x2 - 3)..=(x2 + 3) {
            for j in (num - 3)..=(num + 3) {
                if active(world, i, j) && matches!(kind_at(world, i, j), 147 | 161) {
                    trap_type = 0;
                }
            }
        }
    }
    // `:9010-9356`: the switch dispatch. Case 1 is the shared boulder arm
    // (`structures::place_trap_boulder`); the dungeon pass never selects the
    // explosive (2) or geyser (3).
    if trap_type == 1 {
        let inner = r.take_inner();
        let mut rng = super::noise::PassRng(inner);
        let placed = super::structures::place_trap_boulder_dungeon(world, x2, num, &mut rng);
        r.restore_inner(rng.0);
        return placed;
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
    // `WorldGen.PlaceTile`'s seat gate (`WorldGen.cs:45652`): the plate only
    // lands on a `SolidTile2` seat in an inactive cell. The dart below goes
    // through `PlaceTile`'s case-137 default arm, which has no such gate.
    // `PlaceTile` opens with `tile.Clear(TileDataType.Tile |
    // TileDataType.TilePaint | TileDataType.Slope)` on the inactive cell
    // (`:60070-60073`), so stale frame/slope/paint is wiped even if the seat
    // gate refuses.
    if in_world(world, x2, num, 2) && !active(world, x2, num) {
        place_tile_clear_inactive(world, x2, num);
        if solid_tile_2(world, x2, num + 1) {
            place_1x1(world, x2, num, PRESSURE_PLATE, plate_style);
        }
    }
    // `PlaceTile`'s case-135 arm runs `SquareTileFrame(i, j)` right after
    // `Place1x1` (`WorldGen.cs:60727-60736`), regardless of whether the seat
    // gate inside `Place1x1` placed anything; for 135 it dispatches `Check1x1`
    // (`:87162`).
    crate::edit::square_tile_frame_default_legacy(world, x2, num);
    // `WorldGen.KillTile(wall_x, num11)` (`WorldGen.cs:9110`) — the dart
    // carves its own niche. `KillTile` only clears `type`/`active` and keeps
    // the wall and the liquid state (`WorldGen.cs:64145-64160`), unlike a
    // `Tile::default()` wipe, which would drop the liquid/flags.
    // A06-0010 / WorldGen.cs:9110 -> `KillTile` draws on the live `genRand`
    // (`Main.rand == the pass stream`): the 481-483 cracked-brick chain
    // (`:64418-64467`) rolls up to 8 neighbour draws. Thread the dart-trap
    // pass RNG instead of a seed-fresh stand-in stream.
    {
        let inner = r.take_inner();
        let mut rng = super::noise::PassRng(inner);
        crate::edit::kill_tile(world, wall_x, num11, true, &mut rng.0);
        r.restore_inner(rng.0);
    }
    // `PlaceTile` opens with the inactive-cell `tile.Clear(...)` (`Tile.cs:744-777`,
    // `:60070-60073`), which resets the `KillTile` frames (`-1`, `:64516-64517`)
    // to 0 and clears any surviving slope/paint before case 137 writes
    // `frameY = 18 * style` (`:60347-60351`).
    place_tile_clear_inactive(world, wall_x, num11);
    // `WorldGen.cs:9111-9124`: the Not-The-Bees + No-Traps + non-remix dart
    // style (`Next(1, 3)`, forced to 1 when the dart's cell or a neighbour
    // holds liquid) and the Don't-Starve paint 27 when the style is nonzero.
    let mut num17 = 0i32;
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    if world.seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES) && no_traps && !remix {
        num17 = r.range(1, 3) as i32;
        let liquid_at = |w: &World, x: i32| {
            in_world(w, x, num11, 0) && w.tiles[w.index(x, num11)].liquid > 0
        };
        if liquid_at(world, wall_x)
            || liquid_at(world, wall_x - 1)
            || liquid_at(world, wall_x + 1)
        {
            num17 = 1;
        }
    }
    place_1x1(world, wall_x, num11, DART_TRAP, num17 as u16);
    if num17 > 0 && world.seeds.contains(crate::seeds::SeedFlags::DONT_STARVE) {
        let i = world.index(wall_x, num11);
        world.tiles[i].set_paint(27);
    }
    // `PlaceTile`'s trailing `SquareTileFrame(i, j)` (`WorldGen.cs:60852-
    // 60854`), before the caller's facing nudge below.
    crate::edit::square_tile_frame_default_legacy(world, wall_x, num11);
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

/// `DungeonGlobalTraps.Traps` (`DungeonGlobalTraps.cs:24-155`): the dungeon's
/// dart traps, `8.4 * maxTilesX / 4200 * globalFeatureScalar` of them, each
/// rolled from a point on a dungeon wall between the surface and the dungeon's
/// floor. On a `DungeonType.DualDungeon` world the gate also requires
/// `data.CanGenerateFeatureAt` and excludes Temple walls, and the pass ends
/// with the mayan-trap loop (`:56-152`: `30/50/70 + Next(11/16/21)` traps in
/// the style-10 halls, rooms and outer progression bounds).
///
/// Returns the number of traps placed (the C#'s `num4`).
///
/// Classic-world wrapper: the empty style list builds the base `Main.*`
/// dungeon tables and no generated feature bounds. The live call uses
/// [`place_traps_scoped`] with the real `style_list`, `trap_bounds` and the
/// crawler's hall/room records (`dungeon.rs`).
pub fn place_traps(
    world: &mut World,
    fp: &DungeonFootprint,
    world_surface: f64,
    global_feature_scalar: f64,
    r: &mut HallSeed,
) -> usize {
    place_traps_scoped(
        world,
        fp,
        &[],
        &[],
        &[],
        &[],
        world_surface,
        global_feature_scalar,
        r,
    )
}

/// [`place_traps`] with the per-dungeon `genVars.isDungeonWall` set
/// (`DungeonCrawler.cs:133-183`), `data.CanGenerateFeatureAt`'s generated
/// feature bounds (`DungeonData.cs:145-156`) and the crawler's hall/room
/// records for the dual mayan-trap pass (`DungeonGlobalTraps.cs:78-150`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn place_traps_scoped(
    world: &mut World,
    fp: &DungeonFootprint,
    generation_styles: &[RoomStyle],
    feature_bounds: &[(i32, i32, i32, i32)],
    halls: &[super::dungeon::DungeonHallRecord],
    rooms: &[super::dungeon::DungeonRoomRecord],
    world_surface: f64,
    global_feature_scalar: f64,
    r: &mut HallSeed,
) -> usize {
    if fp.right <= fp.left || fp.bottom <= fp.top {
        return 0;
    }
    let sets = [DungeonTileSets::build(generation_styles, true)];
    let dual = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    // `(int)((double)(8.4f * num) * scalar)`: f32 product first, then the
    // f64 `globalFeatureScalar` (`DungeonGlobalTraps.cs:31`).
    let num = world.width as f32 / 4200.0;
    let budget = ((8.4f32 * num) as f64 * global_feature_scalar) as i32;
    let mut attempts = 0;
    let mut placed = 0usize;
    let max_attempts = 1000;
    // `DungeonGlobalTraps.cs:38`: the lower bound is the surface only — no
    // clamp to the dungeon top. `UnifiedRandom.Next(lo, hi)` throws only for
    // `lo > hi`; `lo == fp.bottom` still burns both draws (`:37-38`) and
    // attempts the trap.
    let lo = world_surface as i32;
    if lo > fp.bottom {
        return 0;
    }
    // `:32-33/:153-154`: the pass runs with `Main.tileSolid[379] = false`
    // (folded into the `GEYSER_TRAP` predicates) and
    // `GenVars.DualDungeon_AllowTrapGenerationInDungeon = true` (the RAII
    // window `trap_can_continue` reads; `WorldGen.cs:8863`).
    let _allow = DualTrapAllowGuard::enter();
    while placed < budget.max(0) as usize {
        attempts += 1;
        let x = r.range(fp.left as u32, fp.right as u32) as i32;
        let y = r.range(lo as u32, fp.bottom as u32) as i32;
        let wall = world.tiles[world.index(x, y)].wall;
        let hit = if dual {
            // `DungeonGlobalTraps.cs:39-45`: the dual arm adds
            // `data.CanGenerateFeatureAt(this, x, y)` and
            // `!DungeonGenerationStyles.Temple.WallIsInStyle(wall)`
            // (default `includeWindows: false, includeExtras: false` = the
            // Temple brick wall 87).
            is_considered_dungeon_wall(&sets, 0, wall, false)
                && fp.can_generate_at(world, x, y)
                && !in_hitbox(feature_bounds, x, y)
                && wall != 87
                && place_dart_trap(world, x, y, r)
        } else {
            // `:46`: the classic arm tests only IsConsideredDungeonWall.
            is_considered_dungeon_wall(&sets, 0, wall, false)
                && place_dart_trap(world, x, y, r)
        };
        if hit {
            attempts = max_attempts;
        }
        if attempts > max_attempts {
            attempts = 0;
            placed += 1;
        }
    }
    if dual {
        placed_mayan_traps(world, generation_styles, halls, rooms, r);
    }
    placed
}

/// `DungeonGlobalTraps.cs:56-152` — the `DungeonType.DualDungeon` mayan-trap
/// pass: `30/50/70 + Next(11/16/21)` traps by `GetWorldSize()`, zeroed by
/// `actuallyNoTrapsForRealIMeanIt`, sampled from the generated style-10
/// (`Temple`) halls (`Bounds`), rooms (`InnerBounds`) and the style-10
/// `outerProgressionBounds` entry (`DualDungeonLayoutProvider.cs:577-603`).
fn placed_mayan_traps(
    world: &mut World,
    generation_styles: &[RoomStyle],
    halls: &[super::dungeon::DungeonHallRecord],
    rooms: &[super::dungeon::DungeonRoomRecord],
    r: &mut HallSeed,
) {
    // `:58-70`: `GetWorldSize()` picks the band; the `Next` draw always fires.
    let world_size = if world.width <= 4200 {
        0
    } else if world.width <= 6400 {
        1
    } else {
        2
    };
    let mut num8 = match world_size {
        0 => 30 + r.next(11) as i32,
        1 => 50 + r.next(16) as i32,
        _ => 70 + r.next(21) as i32,
    };
    // `:71-74`: `actuallyNoTrapsForRealIMeanIt` zeroes the count AFTER the draw.
    if super::pipeline::actually_no_traps_for_real(world.micro_seeds) {
        num8 = 0;
    }
    if num8 <= 0 {
        return;
    }
    let mut num9 = num8;
    let floor_abort = world.height - 300;
    // `:78-97` — generated style-10 halls (`Bounds`).
    for hall in halls {
        if hall.style != 10 {
            continue;
        }
        let (left, top, right, bottom) = hall.bounds;
        let x = left + r.next((right - left).max(0) as u32) as i32;
        let y = top + r.next((bottom - top).max(0) as u32) as i32;
        if !active(world, x, y)
            && super::dungeon_room_content::wall_is_in_style(
                &super::dungeon_room_content::TEMPLE,
                wall_at(world, x, y),
                false,
                false,
            )
            && mayan_trap_inpass(world, x, y, floor_abort, r)
        {
            num9 -= 1;
            if num9 <= 0 {
                return;
            }
        }
    }
    // `:98-120` — generated style-10 rooms (`InnerBounds`).
    for room in rooms {
        if room.style != 10 {
            continue;
        }
        let (left, top, right, bottom) = room.inner;
        let x = left + r.next((right - left).max(0) as u32) as i32;
        let y = top + r.next((bottom - top).max(0) as u32) as i32;
        if !active(world, x, y)
            && super::dungeon_room_content::wall_is_in_style(
                &super::dungeon_room_content::TEMPLE,
                wall_at(world, x, y),
                false,
                false,
            )
            && mayan_trap_inpass(world, x, y, floor_abort, r)
        {
            num9 -= 1;
            if num9 <= 0 {
                return;
            }
        }
    }
    // `:121-150` — the first style-10 (Temple) entry's outer progression
    // bounds. `break` runs after the first style-10 row in C#.
    for style in generation_styles {
        if style.style != 10 {
            continue;
        }
        let (left, top, right, bottom) = outer_progression_bounds(world, halls, rooms);
        let mut tries = 1000;
        while num9 > 0 {
            tries -= 1;
            if tries <= 0 {
                break;
            }
            let x = left + r.next((right - left).max(0) as u32) as i32;
            let y = top + r.next((bottom - top).max(0) as u32) as i32;
            if !active(world, x, y)
                && super::dungeon_room_content::wall_is_in_style(
                    style,
                    wall_at(world, x, y),
                    false,
                    false,
                )
                && mayan_trap_inpass(world, x, y, floor_abort, r)
            {
                num9 -= 1;
            }
        }
        break;
    }
}

/// `data.outerProgressionBounds[k]` (`DualDungeonLayoutProvider.cs:577-603`):
/// the union of every generated room's outer hitbox and hall bounds, top and
/// bottom clamped to the outer potential dungeon bounds; returns the
/// half-open `(left, top, right, bottom)` hitbox (`DungeonBounds.CalculateHitbox`).
pub(crate) fn outer_progression_bounds(
    world: &World,
    halls: &[super::dungeon::DungeonHallRecord],
    rooms: &[super::dungeon::DungeonRoomRecord],
) -> (i32, i32, i32, i32) {
    let mut b = super::dungeon_bounds::DungeonBounds::new(world.width, world.height);
    let update = |b: &mut super::dungeon_bounds::DungeonBounds,
                  l: i32,
                  t: i32,
                  r: i32,
                  btm: i32| {
        if b.width() == 0 || b.height() == 0 {
            b.set_bounds(l, t, r, btm);
        } else {
            if l < b.left() {
                b.set_left(l);
            }
            if r > b.right() {
                b.set_right(r);
            }
            if t < b.top() {
                b.set_top(t);
            }
            if btm > b.bottom() {
                b.set_bottom(btm);
            }
        }
    };
    for room in rooms {
        let (l, t, r, btm) = room.outer;
        update(&mut b, l, t, r, btm);
    }
    for hall in halls {
        let (l, t, r, btm) = hall.bounds;
        update(&mut b, l, t, r, btm);
    }
    // Only Top/Bottom are clamped, and both are side-independent.
    let underground = world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
        || world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::NO_SURFACE);
    let (_, outer) = super::dungeon_genvars::create_potential_dungeon_bounds(
        world.width,
        world.height,
        world.world_surface,
        world.surface_high,
        world.height - 200,
        true,
        underground,
    );
    if b.top() < outer.top() {
        b.set_top(outer.top());
    }
    if b.bottom() > outer.bottom() {
        b.set_bottom(outer.bottom());
    }
    let h = b.calculate_hitbox();
    (h.x, h.y, h.x + h.width, h.y + h.height)
}

/// `WorldGen.mayanTrap(x, y)` inside the traps pass. The temple port's
/// [`super::temple::mayan_trap`] (`WorldGen.cs:8296-8680`) draws on the
/// `genRand` stream, so the pass's `HallSeed` is handed over as the
/// `PassRng` and restored after; the `PlaceTile`/`KillTile` framing draws
/// consume the SAME stream (A06-0070, `WorldGen.cs:4349`). The
/// `spike_solid` window is `true` (tile 232 is solid before the temple pass
/// flips it); tile 379 is absent inside the dungeon.
fn mayan_trap_inpass(
    world: &mut World,
    x: i32,
    y: i32,
    floor_abort: i32,
    r: &mut HallSeed,
) -> bool {
    let world_surface = world.world_surface;
    let mut pass = super::noise::PassRng(r.take_inner());
    let placed = super::temple::mayan_trap(
        world,
        x,
        y,
        floor_abort,
        world_surface,
        true,
        &mut pass,
    );
    r.restore_inner(pass.0);
    placed
}


/// `TileID.Banners` (`TileID.cs`): the hanging banner, one column of three.
pub const BANNER: u16 = 91;

/// `WorldGen.PlaceBanner` (`WorldGen.cs:46714-46756`): a banner hangs from a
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
        && solid_kind(world, above.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(above.kind);
    if !hangs || active(world, x, y) || active(world, x, y + 1) || active(world, x, y + 2) {
        return;
    }
    // `DungeonGlobalBanners.cs:103` places through `WorldGen.PlaceTile(...,
    // 91, ...)`, which first runs `tile.Clear(TileDataType.Tile |
    // TileDataType.TilePaint | TileDataType.Slope)` on the inactive target
    // cell (`WorldGen.cs:60070-60073`) before the case-91 arm calls
    // `PlaceBanner` (`:60713-60716`). Clear the anchor cell's stale
    // type/paint/coating/fullbright/invisible/slope/half-brick state; rows
    // `y+1..=y+2` are written untouched, as in the C#.
    place_tile_clear_inactive(world, x, y);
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
/// The live caller (`dungeon::generate_dungeon_with_data_variables`'s feature
/// tail) already calls [`place_banners_scoped`] with `styles: style_list`,
/// `feature_bounds: &trap_bounds` and `rugged_room_bounds` built from the
/// generated `DungeonRoomRecord`s whose `style` is `BiomeRugged`
/// ([`style_is_biome_rugged`]); this 6-argument wrapper is the classic/test
/// entry (empty [`BannerGate`]). The empty gate is the `styleForWall == null`
/// fallback arm, which equals the C# result for the classic world's single
/// style-0 wrapper (its `BannerItemTypes` is `new int[0]`,
/// `DungeonGenerationStyles.cs:716`, so it takes the same fallback).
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
    place_banners_scoped(
        world,
        fp,
        wall_variants,
        banner_styles,
        global_feature_scalar,
        &BannerGate {
            styles: &[],
            feature_bounds: &[],
            rugged_room_bounds: &[],
        },
        r,
    )
}

/// `DungeonData.CanGenerateFeatureAt`'s generated-feature and generated-room
/// terms (`DungeonData.cs:145-164`) plus `data.genVars.dungeonGenerationStyles`
/// (`DungeonGlobalBanners.cs:77-102`) for the banners pass.
pub(crate) struct BannerGate<'a> {
    /// `genVars.dungeonGenerationStyles` (`DungeonCrawler.cs:110-132`): the
    /// single style-0 wrapper on a classic world; under `dualDungeons` the
    /// quad `[Cavern, evil, Jungle, current]` when `CurrentDungeon % 2 == 0`
    /// and `[Snow, Desert, Hallow, Temple]` when it is odd. Empty means no
    /// style row resolves (`styleForWall == null`), which takes the
    /// `bannerStyles` fallback (`DungeonGlobalBanners.cs:82-96`).
    pub styles: &'a [RoomStyle],
    /// Generated `DungeonFeature.Bounds` that refuse `DungeonGlobalBanners`
    /// (`DungeonData.cs:145-156`): `DungeonPitTrap` returns true only for
    /// Paintings/WallVariants (`DungeonPitTrap.cs:33-40`), `DungeonDropTrap`
    /// always false (`DungeonDropTrap.cs:28-31`) and `DungeonWindow` only
    /// WallVariants (`DungeonWindow.cs:11-18`). `DungeonPillar`/
    /// `DungeonTileClump` return true and are not listed.
    pub feature_bounds: &'a [(i32, i32, i32, i32)],
    /// `OuterBounds` of the generated `BiomeRuggedDungeonRoom`s: their
    /// `CanGenerateFeatureAt` refuses `DungeonGlobalBanners`
    /// (`BiomeRuggedDungeonRoom.cs:45-52`, `DungeonData.cs:157-164`). The
    /// live caller builds this from the generated `DungeonRoomRecord`s whose
    /// `style` is `BiomeRugged` ([`style_is_biome_rugged`]); the classic
    /// wrapper leaves it empty.
    pub rugged_room_bounds: &'a [(i32, i32, i32, i32)],
}

/// `DungeonGenerationStyleData.BiomeRoomType == BiomeRugged` for a room's
/// `settings.StyleData.Style` id (`DungeonGenerationStyles.cs`): Snow 2,
/// Desert 3, Corruption 4, Crimson 5, Hallow 6, GlowingMushroom 7, Jungle 8,
/// Beehive 9, Shimmer 11, Spider 12, LivingWood 13, LivingMahogany 14.
/// `DualDungeonLayoutProvider.cs:519` builds a `BiomeRuggedDungeonRoom` from
/// this field and `BiomeRuggedDungeonRoom.cs:45-52` vetoes
/// `DungeonGlobalBanners`/`DungeonGlobalPaintings` over its `OuterBounds`
/// (`DungeonData.cs:157-164`). Styles 0/1/10/15 are `BiomeStructured`.
pub(crate) fn style_is_biome_rugged(style: u8) -> bool {
    matches!(style, 2..=9 | 11..=14)
}

/// `DungeonBounds.Contains` (`DungeonBounds.cs:175-182`) over hitboxes: XNA
/// `Rectangle.Contains` is half-open (`left <= x < right`, `top <= y < bottom`).
fn in_hitbox(bounds: &[(i32, i32, i32, i32)], x: i32, y: i32) -> bool {
    bounds
        .iter()
        .any(|&(left, top, right, bottom)| x >= left && x < right && y >= top && y < bottom)
}

/// `DungeonGenerationStyleData.BannerItemTypes` per style id
/// (`DungeonGenerationStyles.cs`). `None` mirrors the C# `null` row (the cell
/// is skipped with no draw, `DungeonGlobalBanners.cs:78-81`); `Some(&[])` is
/// the style-0 wrapper's `new int[0]` (`:716`), which takes the `bannerStyles`
/// fallback (`:82-96`).
fn banner_items_for_style(style: u8) -> Option<&'static [i32]> {
    match style {
        // `GetCurrentDungeonStyle` (`DungeonGenerationStyles.cs:716`).
        0 => Some(&[]),
        // Cavern (`:221`) and Shimmer (`:101`): 337, 339, 338, 340, 5497, 5498.
        1 | 11 => Some(&[337, 339, 338, 340, 5497, 5498]),
        // Desert (`:306`): 790, 791, 789.
        3 => Some(&[790, 791, 789]),
        // Spider `:141`, LivingWood `:181`, Snow `:264`, Corruption `:347`,
        // Crimson `:388`, Crystal `:428`, Hallow `:469`, GlowingMushroom
        // `:511`, Beehive `:552`, LivingMahogany `:593`, Jungle `:635`,
        // Temple `:675`: BannerItemTypes = null.
        2 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 12 | 13 | 14 | 15 => None,
        _ => None,
    }
}

/// `ItemID.Sets.DerivedPlacementDetails[item]` (`ItemID.cs:1422-1443`) for
/// every banner item the styles name: each places tile 91 (`BANNER`) with the
/// item's `placeStyle` (`Item.cs:4656-4699` 337-340, `:9079-9111` 789-791,
/// `:36667-36674` 5497/5498). `None` is unreachable for those rows.
fn banner_item_placement(item: i32) -> Option<(u16, i32)> {
    match item {
        337 => Some((BANNER, 0)),
        338 => Some((BANNER, 1)),
        339 => Some((BANNER, 2)),
        340 => Some((BANNER, 3)),
        789 => Some((BANNER, 4)),
        790 => Some((BANNER, 5)),
        791 => Some((BANNER, 6)),
        5497 => Some((BANNER, 311)),
        5498 => Some((BANNER, 312)),
        _ => None,
    }
}

/// `DungeonGlobalBanners.Banners` (`DungeonGlobalBanners.cs:24-105`) with the
/// `DungeonData.CanGenerateFeatureAt` generated-feature/room terms and the
/// `GetStyleForWall`/`BannerItemTypes` branch (`:75-103`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn place_banners_scoped(
    world: &mut World,
    fp: &DungeonFootprint,
    wall_variants: [u16; 3],
    banner_styles: [i32; 6],
    global_feature_scalar: f64,
    gate: &BannerGate<'_>,
    r: &mut HallSeed,
) -> usize {
    if fp.right <= fp.left || fp.bottom <= fp.top {
        return 0;
    }
    // `DungeonCrawler.cs:133-183` — the per-dungeon wall set
    // (`GenVars.CurrentDungeonGenVars.isDungeonWall`): `Main.wallDungeon` plus,
    // under DualDungeon, every style/sub-style brick and extra wall. An empty
    // `gate.styles` (the classic wrapper) builds the static list alone, same
    // as `is_dungeon_wall_at` did.
    let wall_sets = [DungeonTileSets::build(gate.styles, true)];
    // `(int)((double)(200f * ((float)maxTilesX / 4200f)) * Max(1.0,
    // scalar * 0.75))` — the constant product is f32, then widened
    // (`DungeonGlobalBanners.cs:27`).
    let num = ((200.0f32 * (world.width as f32 / 4200.0)) as f64
        * (global_feature_scalar * 0.75).max(1.0)) as i32;
    let mut placed = 0usize;
    for _ in 0..num.max(0) {
        let mut x = r.range(fp.left as u32, fp.right as u32) as i32;
        let mut y = r.range(fp.top as u32, fp.bottom as u32) as i32;
        // The dungeon-wall retry (`:32-44`, `DungeonUtils.IsConsideredDungeonWall`).
        let mut tries = 1000;
        while !is_considered_dungeon_wall(&wall_sets, 0, wall_at(world, x, y), false)
            || active(world, x, y)
        {
            tries -= 1;
            if tries <= 0 {
                break;
            }
            x = r.range(fp.left as u32, fp.right as u32) as i32;
            y = r.range(fp.top as u32, fp.bottom as u32) as i32;
        }
        // Walk up to the ceiling (`:45-55`).
        let mut tries = 1000;
        while !solid(world, x, y) && y > 10 {
            tries -= 1;
            if tries <= 0 {
                break;
            }
            y -= 1;
        }
        y += 1;
        // The placement guards (`:56-59`): `data.CanGenerateFeatureAt(this,
        // num4, num5)` is the footprint gate plus the generated-feature and
        // generated-room terms (`DungeonData.cs:145-164`).
        if !in_world(world, x, y + 3, 0)
            || !fp.can_generate_at(world, x, y)
            || in_hitbox(gate.feature_bounds, x, y)
            || in_hitbox(gate.rugged_room_bounds, x, y)
            || !is_considered_dungeon_wall(&wall_sets, 0, wall_at(world, x, y), false)
            || kind_at(world, x, y - 1) == 48
            || active(world, x, y)
            || active(world, x, y + 1)
            || active(world, x, y + 2)
            || active(world, x, y + 3)
        {
            continue;
        }
        // Doors, platforms and other banners crowd the spot (`:60-74`).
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
        // The style branch (`:75-102`): `GetStyleForWall` then
        // - resolved row with `BannerItemTypes == null` -> skip, NO draw
        //   (`:78-81`);
        // - no row / `Style == 0` / empty row -> `bannerStyles[wallVariant *
        //   2 + Next(2)]` (`:82-96`);
        // - non-empty row -> `Next(length)` item pick, its
        //   `DerivedPlacementDetails` gives `(tileType, tileStyle)`
        //   (`:97-102`).
        let wall = wall_at(world, x, y);
        let resolved = style_for_wall(gate.styles, wall).map(|idx| style_at(gate.styles, idx));
        if let Some(s) = resolved {
            if banner_items_for_style(s.style).is_none() {
                continue;
            }
        }
        let items = resolved
            .filter(|s| s.style != 0)
            .and_then(|s| banner_items_for_style(s.style))
            .unwrap_or(&[]);
        let (kind, style) = if items.is_empty() {
            let mut idx = 0usize;
            if wall == wall_variants[1] {
                idx = 1;
            }
            if wall == wall_variants[2] {
                idx = 2;
            }
            let idx = idx * 2 + r.next(2) as usize;
            (BANNER, banner_styles[idx.min(banner_styles.len() - 1)])
        } else {
            let item = items[r.next(items.len() as u32) as usize];
            let Some(placement) = banner_item_placement(item) else {
                continue;
            };
            placement
        };
        place_banner(world, x, y, kind, style);
        // `WorldGen.PlaceTile(..., 91, ...)` runs `SquareTileFrame(i, j)` after
        // `PlaceBanner` (`WorldGen.cs:60713-60716`); for 91 that dispatches
        // `CheckBanner` (`:87292-87294`), a support test `place_banner` already
        // passed.
        crate::edit::square_tile_frame_default_legacy(world, x, y);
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
    /// and two tiles above them — while its reverse `step = -1` walk climbs to
    /// the ceiling brick and grows the run down (`:61-68`). `spikes_ceiling`
    /// cannot place in this flat room (no wall column for its horizontal walk)
    /// and has its own witness in
    /// `the_ceiling_spike_run_grows_from_the_horizontal_walk`.
    #[test]
    fn the_floor_spike_run_stands_on_the_floor() {
        let (mut w, fp) = room(4200, 80);
        let mut r = HallSeed::new(0x5EED);
        let placed = place_spikes(&mut w, &fp, 40.0, 1.0, false, false, false, 40, &mut r);
        // `42 * 4200 / 4200` runs for each half; both halves reach the budget
        // (the ceiling half cannot place in this flat room, so its timeout arm
        // keeps counting up to 42), i.e. `DungeonGlobalSpikes.cs:37`/`:134`.
        assert_eq!(placed, 84, "two halves of 42 runs");
        let mut on_floor = 0;
        let mut on_reverse_floor = 0;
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
                        // These are the floor half's reverse `step = -1` runs
                        // (`:61-68` -> `:68-91`), NOT the ceiling half: the
                        // walk climbs to the ceiling brick (=26) and grows the
                        // run down, so 26..28 is the ceiling row and the two
                        // tiles below it.
                        assert!(
                            (26..=28).contains(&y),
                            "a reverse floor spike at ({x},{y}) is off the ceiling row"
                        );
                        on_reverse_floor += 1;
                    }
                }
            }
        }
        assert!(on_floor > 0, "the floor half writes its runs");
        assert!(
            on_reverse_floor > 0,
            "the floor half's reverse step = -1 walk writes the ceiling-row runs"
        );
    }

    /// `DungeonData.CanGenerateFeatureAt`'s entrance term
    /// (`DungeonData.cs:134-137`): a Dome/Tower entrance refuses
    /// `DungeonGlobalSpikes` inside its box (`DomeDungeonEntrance.cs:31-38`,
    /// `TowerDungeonEntrance.cs:31-38`), so the arms stop before writing even
    /// though the run itself is still counted (the C# `num5++` precedes the
    /// per-cell gate, `DungeonGlobalSpikes.cs:66-71`).
    #[test]
    fn a_dome_entrance_refuses_the_spike_arms() {
        let (mut w, fp) = room(4200, 80);
        let mut r = HallSeed::new(0x5EED);
        let gate = SpikeGate {
            entrance: Some((0, 0, 4200, 120)),
            entrance_type: crate::worldgen::dungeon::DungeonEntranceType::Dome,
            rooms: &[],
            feature_bounds: &[],
            cracked_bricks: CRACKED_BRICKS,
            dungeon_walls: DUNGEON_WALLS,
        };
        let placed =
            place_spikes_scoped(&mut w, &fp, 40.0, 1.0, false, false, false, 40, gate, &mut r);
        assert_eq!(placed, 84, "the runs are still counted");
        assert_eq!(spike_count(&w), 0, "but no arm cell is written inside the Dome box");
    }

    /// The Legacy entrance refuses only the biome-chest pass
    /// (`DungeonEntrance.cs:39-46`), so the spike pass behaves exactly as the
    /// neutral gate.
    #[test]
    fn a_legacy_entrance_still_allows_the_spike_arms() {
        let (mut w, fp) = room(4200, 80);
        let mut r = HallSeed::new(0x5EED);
        let gate = SpikeGate {
            entrance: Some((0, 0, 4200, 120)),
            entrance_type: crate::worldgen::dungeon::DungeonEntranceType::Legacy,
            rooms: &[],
            feature_bounds: &[],
            cracked_bricks: CRACKED_BRICKS,
            dungeon_walls: DUNGEON_WALLS,
        };
        let placed =
            place_spikes_scoped(&mut w, &fp, 40.0, 1.0, false, false, false, 40, gate, &mut r);
        assert_eq!(placed, 84, "the Legacy entrance refuses only biome chests");
        assert!(spike_count(&w) > 0, "the arms write their runs");
    }

    /// The generated-room term (`DungeonData.cs:157-164`): LivingWood /
    /// Beehive / `BiomeRuggedDungeonRoom` styles return `false` for
    /// `DungeonGlobalSpikes` (`DungeonGenerationStyles.cs:27-31`, `:41-51`,
    /// `BiomeDungeonRoom.cs:27-34`).
    #[test]
    fn a_spike_hostile_room_style_refuses_the_spike_arms() {
        let (mut w, fp) = room(4200, 80);
        let mut r = HallSeed::new(0x5EED);
        let hostile = crate::worldgen::dungeon::DungeonRoomRecord {
            start: (0, 0),
            end: (0, 0),
            strength: 0,
            inner: (0, 0, 4200, 120),
            outer: (0, 0, 4200, 120),
            style: 13,
        };
        let gate = SpikeGate {
            rooms: std::slice::from_ref(&hostile),
            ..SpikeGate::default()
        };
        let placed =
            place_spikes_scoped(&mut w, &fp, 40.0, 1.0, false, false, false, 40, gate, &mut r);
        assert_eq!(placed, 84, "the runs are still counted");
        assert_eq!(spike_count(&w), 0, "but a LivingWood/Beehive room vetoes every arm cell");
    }

    /// A06-0053 / `DungeonData.cs:157-164`: the generated-room term is a
    /// per-cell `OuterBounds.Contains` check (`Rectangle.Contains` is half-open,
    /// `left <= x < right`, `top <= y < bottom`) against the spike-refusing
    /// room styles: cells inside a LivingWood (13) / LivingMahogany (14) room's
    /// `OuterBounds` are vetoed, while a legacy style-0 room covering the whole
    /// area vetoes nothing and the arms keep writing outside.
    #[test]
    fn a06_0053_spike_room_veto_checks_outer_bounds_per_cell() {
        let (mut w, fp) = room(4200, 80);
        let rooms = [
            crate::worldgen::dungeon::DungeonRoomRecord {
                start: (0, 0),
                end: (0, 0),
                strength: 0,
                inner: (0, 0, 4200, 120),
                outer: (0, 0, 4200, 120),
                style: 0,
            },
            crate::worldgen::dungeon::DungeonRoomRecord {
                start: (1000, 40),
                end: (1000, 40),
                strength: 0,
                inner: (1000, 20, 2000, 80),
                outer: (1000, 0, 2000, 120),
                style: 13,
            },
            crate::worldgen::dungeon::DungeonRoomRecord {
                start: (2600, 40),
                end: (2600, 40),
                strength: 0,
                inner: (2600, 20, 3000, 80),
                outer: (2600, 0, 3000, 120),
                style: 14,
            },
        ];
        let mut r = HallSeed::new(0x5EED);
        let gate = SpikeGate {
            rooms: &rooms,
            ..SpikeGate::default()
        };
        let placed =
            place_spikes_scoped(&mut w, &fp, 40.0, 1.0, false, false, false, 40, gate, &mut r);
        assert_eq!(placed, 84, "the runs are still counted inside the vetoed rooms");
        let mut outside = 0;
        for y in 0..w.height {
            for x in 0..w.width {
                let t = w.tiles[w.index(x, y)];
                if t.kind == SPIKE && t.active() {
                    assert!(
                        !(1000..2000).contains(&x) && !(2600..3000).contains(&x),
                        "a spike at ({x},{y}) landed inside a vetoed room's OuterBounds"
                    );
                    outside += 1;
                }
            }
        }
        assert!(outside > 0, "the spike arms still write outside the vetoed rooms");
    }

    /// `DungeonData.cs:145-156`: a generated `DungeonFeature.Bounds` refuses
    /// `DungeonGlobalSpikes` (the classic EarlyDual pit traps are generated
    /// before Spikes, `DungeonCrawler.cs:497-499`), so every arm cell inside
    /// the bounds is vetoed even though the run is still counted.
    #[test]
    fn generated_feature_bounds_refuse_the_spike_arms() {
        let (mut w, fp) = room(4200, 80);
        let mut r = HallSeed::new(0x5EED);
        let gate = SpikeGate {
            feature_bounds: &[(0, 0, 4200, 120)],
            ..SpikeGate::default()
        };
        let placed =
            place_spikes_scoped(&mut w, &fp, 40.0, 1.0, false, false, false, 40, gate, &mut r);
        assert_eq!(placed, 84, "the runs are still counted");
        assert_eq!(spike_count(&w), 0, "a generated pit-trap bounds vetoes every arm cell");
    }

    /// `DungeonGlobalSpikes.cs:50-58`: under DualDungeon the wall test is
    /// `DungeonUtils.IsConsideredDungeonWall` (the style-walled set from
    /// `DungeonTileSets::build`) and Temple wall 87 yields wooden spikes 232
    /// with the third-row tail suppressed (`flag = false`).
    #[test]
    fn dual_style_wall_87_gives_wooden_spikes() {
        let (mut w, fp) = room(4200, 80);
        for t in w.tiles.iter_mut() {
            if t.wall == 7 {
                t.wall = 87;
            }
        }
        let mut r = HallSeed::new(0x5EED);
        let gate = SpikeGate {
            dungeon_walls: &[87],
            ..SpikeGate::default()
        };
        let placed = spikes_floor(&mut w, &fp, 40.0, 42, false, 40, true, gate, &mut r);
        assert!(placed > 0, "the dual floor pass counts its runs");
        assert!(
            w.tiles
                .iter()
                .any(|t| t.kind == WOODEN_SPIKE && t.active()),
            "wall 87 is a considered dungeon wall under dualDungeons and places tile 232"
        );
        assert_eq!(
            spike_count(&w),
            0,
            "the wall-87 arm never places the classic spike 48"
        );
    }

    /// `DungeonGlobalSpikes.Spikes`: the ceiling half (`:133-244`) walks the
    /// scan tile HORIZONTALLY to a wall column and grows the run vertically
    /// along it. A flat room has no columns, so the fixture gets the same
    /// three-wide pillars `w4_f24_r3` uses; the spikes on those columns can
    /// only come from this pass.
    #[test]
    fn the_ceiling_spike_run_grows_from_the_horizontal_walk() {
        let (mut w, fp) = room(4200, 80);
        for bx in (200..4000).step_by(150) {
            for dx in 0..3 {
                for y in 27..80 {
                    let i = w.index(bx + dx, y);
                    w.tiles[i].kind = 41;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
        }
        let mut r = HallSeed::new(0xCE11);
        assert_eq!(
            spikes_ceiling(
                &mut w,
                &fp,
                40.0,
                42,
                false,
                40,
                false,
                SpikeGate::default(),
                &mut r
            ),
            42,
            "the ceiling half completes its 42-run budget"
        );
        let mut on_wall = 0;
        for bx in (200..4000).step_by(150) {
            for dx in 0..3 {
                for y in 0..w.height {
                    let t = w.tiles[w.index(bx + dx, y)];
                    if t.kind == SPIKE && t.active() {
                        on_wall += 1;
                    }
                }
            }
        }
        assert!(on_wall > 0, "the ceiling half writes its own runs on the wall columns");
    }

    /// `DungeonGlobalLights.Lights`: a lantern hangs two rows under a dungeon
    /// brick ceiling, framed `style * 36` / `+18` (`WorldGen.cs:47151-47159`).
    #[test]
    fn a_lantern_hangs_under_the_dungeon_ceiling() {
        let (mut w, fp) = corridor(4200);
        let mut r = HallSeed::new(0x11);
        let styles = DungeonLightStyles::roll(fp.wall, 27, &mut r);
        let placed = place_lights(&mut w, &fp, None, &styles, 1.0, &mut r);
        // `(int)(28f * 4200 / 4200 * 1.0)`, and the attempt timeout
        // (`DungeonGlobalLights.cs:153-157`) makes the count exact.
        assert_eq!(placed, 28, "the 4200-wide light budget");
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
    /// (`DungeonGlobalLights.cs:161-211`).
    #[test]
    fn the_switch_wires_back_to_its_light() {
        // An open room (rows 61..=80 free) whose brick ledge at row 78 is a
        // comb — solid odd columns 19..=41, one air slot between each pair. A
        // nook is the air cell with dungeon brick on both sides and (the
        // support check's OR) a brick neighbour; the room above stays open.
        //
        // The faithful `Collision.CanHit` (`Collision.cs:386-479`) walks up
        // from the switch and rejects a stepped cell whose *both* flanks are
        // solid, so the old fixture's pillars through the whole 64..80 band
        // blocked every walk (`can_hit` -> false). The comb leaves every row
        // above the ledge open, exactly as a real dungeon recess does.
        let mut w = World::new("switch-test".into(), 60, 120);
        for x in 0..60 {
            for y in 0..120 {
                let i = w.index(x, y);
                w.tiles[i].wall = 7;
                let solid_row = y <= 60 || y >= 81;
                let peg = y == 78 && (19..=41).contains(&x) && x % 2 == 1;
                if solid_row || peg {
                    w.tiles[i].kind = 41;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
        }
        let mut r = HallSeed::new(0x33);
        let switch_sets = [DungeonTileSets::build(&[CLASSIC_LIGHT_STYLE], true)];
        lights_generate_switch(&mut w, 30, 62, &switch_sets, &mut r);
        let switch = (0..w.height)
            .flat_map(|y| (0..w.width).map(move |x| (x, y)))
            .find(|&(x, y)| {
                let t = w.tiles[w.index(x, y)];
                t.kind == SWITCH && t.active()
            });
        let (sx, sy) = switch.expect("the switch lands in the nook");
        // Only the row-78 slots qualify: the roll band is y+3..y+21 = 65..82,
        // and 79+ see air on a flank (no dungeon tile) or the floor cell.
        assert_eq!(sy, 78, "the ledge row");
        assert!(
            (20..=40).contains(&sx) && sx % 2 == 0,
            "an air slot between two bricks ({sx})"
        );
        // Both flanks are dungeon brick (the nook test).
        assert!(w.tiles[w.index(sx - 1, sy)].kind == 41 && w.tiles[w.index(sx + 1, sy)].kind == 41);
        // The switch's frame follows its anchor, not a hard-coded 0
        // (`WorldGen.cs:86521-86524` finds no solid below, `:86553-86555`
        // takes the solid left neighbour -> frameX 18; `PlaceTile`'s case 136
        // never writes frameY).
        let placed_switch = w.tiles[w.index(sx, sy)];
        assert_eq!(
            placed_switch.frame_x, 18,
            "the left-wall anchor picks frameX 18"
        );
        assert_eq!(placed_switch.frame_y, 0, "case 136 leaves frameY 0");
        // The wire walk sets the switch's cell and walks x-then-y to the
        // light's tile (`DungeonGlobalLights.cs:181-202`; the light sits at
        // (30, 62)).
        assert!(
            w.wires.get(sx, sy, crate::wiring::WireColor::Red),
            "the switch is wired"
        );
        assert!(
            w.wires.get(30, 62, crate::wiring::WireColor::Red),
            "the run reaches the light's tile"
        );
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
        // The draw ledger (`DungeonCrawler.cs:260-291`): shelf styles FIRST
        // (`roll_shelf_styles`, 3+ `Next(9, 13)` with dedupe), then the three
        // `Next(7)` lantern styles with their dedupe loops, then the single
        // `Next(4)` skewed-entrance roll. Mirror that order on a fresh stream
        // so reordering the shelf draw or dropping `Next(4)` fails here.
        let mut oracle = HallSeed::new(5);
        let shelf = crate::worldgen::dungeon_room_content::roll_shelf_styles(&mut oracle);
        let mut lantern = [0i32; 3];
        lantern[0] = oracle.next(7) as i32;
        lantern[1] = oracle.next(7) as i32;
        while lantern[1] == lantern[0] {
            lantern[1] = oracle.next(7) as i32;
        }
        lantern[2] = oracle.next(7) as i32;
        while lantern[2] == lantern[0] || lantern[2] == lantern[1] {
            lantern[2] = oracle.next(7) as i32;
        }
        let use_skewed = oracle.next(4) == 0;
        let mut paced = HallSeed::new(5);
        let blue2 = DungeonLightStyles::roll(7, 27, &mut paced);
        assert_eq!(blue2.shelf, shelf, "the shelf draw comes first");
        assert_eq!(blue2.lantern, lantern, "the lantern draws follow the shelf");
        assert_eq!(blue2.use_skewed, use_skewed, "Next(4) closes the ledger");
    }

    /// `WorldGen.PlaceChand`'s 3x3 write with its frame math
    /// (`WorldGen.cs:53260-53331`): style 27 → frame_y 1458 rows, frame_x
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


    /// `SpreadWallDungeon` (`DungeonGlobalWallVariants.cs:55-127`): a flood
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

    /// `WallVariants` (`DungeonGlobalWallVariants.cs:24-53`): five rounds per
    /// variant, each a disc seeded from inside the dungeon box. The blue
    /// family paints 94/95 and nothing else.
    #[test]
    fn the_wall_variants_paint_only_their_own_family() {
        let (mut w, fp) = corridor(4200);
        let mut r = HallSeed::new(0x7A11);
        let styles = DungeonLightStyles::roll(fp.wall, 27, &mut r);
        assert_eq!(styles.wall_variants, [7, 94, 95]);
        // The documented ledger is five rounds x three variants x three draws
        // = 45 (`DungeonGlobalWallVariants.cs:29-35`): an oracle clone
        // advanced exactly 45 draws must leave the same stream position the
        // pass does. One round (9 draws) would diverge here.
        let mut oracle = r.clone();
        for _ in 0..45 {
            oracle.next(1);
        }
        let seeds = wall_variants(&mut w, &fp, None, styles.wall_variants, 40.0, &mut r);
        for _ in 0..8 {
            assert_eq!(
                r.next(1_000_000),
                oracle.next(1_000_000),
                "the five-round, 45-draw ledger"
            );
        }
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

    /// C1121 / `DungeonGlobalWallVariants.cs:82`: `CanGenerateFeatureAt`
    /// refuses a `DungeonDropTrap` `Bounds` cell (half-open) for the wall-variant
    /// fill and stops the flood from crossing it.
    #[test]
    fn a5_c1121_wall_variant_refuses_feature_veto_bounds() {
        let veto = [(20, 0, 22, 240)];
        let (mut w, fp) = corridor(240);
        spread_wall_dungeon_with_bounds(&mut w, &fp, None, 21, 61, 94, true, &veto);
        assert_eq!(
            w.tiles[w.index(21, 61)].wall, 7,
            "a seed inside the drop-trap bounds paints nothing"
        );
        let (mut w2, fp2) = corridor(240);
        spread_wall_dungeon_with_bounds(&mut w2, &fp2, None, 10, 61, 94, true, &veto);
        assert_eq!(w2.tiles[w2.index(19, 61)].wall, 94, "outside the bounds converts");
        assert_eq!(w2.tiles[w2.index(20, 61)].wall, 7, "the veto cell keeps its wall");
        assert_eq!(w2.tiles[w2.index(21, 61)].wall, 7, "the veto cell keeps its wall");
        assert_eq!(w2.tiles[w2.index(22, 61)].wall, 7, "the flood does not cross the veto");
        // `wall_variants_with_bounds` threads the same bounds: with the whole
        // world vetoed the 45-draw pass still seeds cells but paints nothing.
        let (mut w3, fp3) = corridor(4200);
        let mut r = HallSeed::new(0x7A11);
        let styles = DungeonLightStyles::roll(fp3.wall, 27, &mut r);
        let seeds = wall_variants_with_bounds(
            &mut w3,
            &fp3,
            None,
            styles.wall_variants,
            40.0,
            &mut r,
            &[(0, 0, 4200, 120)],
        );
        assert!(seeds > 0, "the pass still visits dungeon-wall cells");
        assert!(
            w3.tiles.iter().all(|t| t.wall == 0 || t.wall == 7),
            "no wall variant painted inside the veto"
        );
    }

    /// The entrance keeps its own brick wall (`DungeonGlobalWallVariants.cs:86-96`):
    /// a fill seeded OUTSIDE the entrance must cross into it, and inside the
    /// box only the entrance's own brick wall converts — a cell on a foreign
    /// wall keeps it.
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
        // Seed left of the entrance (x = 5 < 10): the fill has to cross the
        // box border, exercising BOTH arms of the C#'s entrance branch.
        spread_wall_dungeon(&mut w, &fp, entrance, 5, 61, 94, true);
        assert_eq!(
            w.tiles[w.index(12, 61)].wall,
            94,
            "the fill crosses into the entrance on the base wall"
        );
        assert_eq!(
            w.tiles[w.index(20, 61)].wall,
            95,
            "the foreign wall inside the entrance is left alone"
        );
        assert_eq!(w.tiles[w.index(20, 62)].wall, 94, "the base wall converts");
    }


    /// `World::new` leaves the frame-important mirror empty (`world.rs:1189`
    /// pushes `Vec::new()`), but the C#'s `Main.tileFrameImportant` is a boot
    /// static populated before `WorldGen.Reset` (`Main.cs:7663-7687`), and the
    /// port's generated worlds size/populate it in
    /// `worldgen::pipeline::boot_statics`. A fixture that runs the faithful
    /// `PlaceTile` tail must mirror that boot (this fixture calls
    /// `boot_statics`): `TileFrame` KEEPS a
    /// frame-important object's stored frames and only autotiles ordinary
    /// blocks (`WorldGen.cs:82863-82877`), so an empty mirror turns the
    /// just-placed banner/plate/dart (91/135/137, `PlaceTile` cases at
    /// `WorldGen.cs:60713-60716`/`:60727-60736`, trailing `:60852-60854`) into
    /// a block frame inside `SquareTileFrame`.
    fn framed_world(name: &str, width: i32, height: i32) -> World {
        let mut w = World::new(name.to_string(), width, height);
        super::super::pipeline::boot_statics(&mut w);
        w
    }

    /// A corridor with the vertical brick pillars a dart trap needs on its
    /// sides: air rows 61-80, brick floor from row 81, brick pillars every
    /// `pillar` columns through the air band. The world is 400 rows tall so the
    /// trap's `maxTilesY - 300` underworld guard stays out of the way (the real
    /// dungeon sits far above it).
    fn trap_corridor(width: i32, pillar: i32) -> (World, DungeonFootprint) {
        let mut w = framed_world("trap-test", width, 400);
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
        // `WorldGen.cs:8883-8886`: the roll point must sit >= 100 tiles from
        // `GenVars.shimmerPosition`. The Dungeon pass runs before the Shimmer
        // pass, so that centre is still `Vector2D.Zero` (`WorldGen.cs:7039`);
        // the old fixture's (60, 61) is only 85.6 away and the faithful guard
        // now rejects it. (100, 61) is 117.1 away and an open (non-pillar)
        // column.
        assert!(place_dart_trap(&mut w, 100, 61, &mut r), "the trap places");
        // The plate sits on the floor the walk found.
        let plate = (0..w.height)
            .flat_map(|y| (0..w.width).map(move |x| (x, y)))
            .find(|&(x, y)| {
                let t = w.tiles[w.index(x, y)];
                t.kind == PRESSURE_PLATE && t.active()
            })
            .expect("a pressure plate");
        assert_eq!(plate.0, 100, "the plate is under the roll point");
        assert_eq!(plate.1, 80, "and rests on the floor row");
        // The dart trap is one of the two pillars beside the roll point — the
        // 40-wide corridor's pillars at x = 80 and x = 120, both 20 away.
        let dart = (0..w.height)
            .flat_map(|y| (0..w.width).map(move |x| (x, y)))
            .find(|&(x, y)| {
                let t = w.tiles[w.index(x, y)];
                t.kind == DART_TRAP && t.active()
            })
            .expect("a dart trap");
        assert!(
            dart.0 == 80 || dart.0 == 120,
            "the dart sits in a pillar ({dart:?})"
        );
        assert!(
            (78..=80).contains(&dart.1),
            "at the plate's own row band ({dart:?})"
        );
        let t = w.tiles[w.index(dart.0, dart.1)];
        assert!(
            t.frame_x == 0 || t.frame_x == 18,
            "the trap's facing frame ({})",
            t.frame_x
        );
        // The plate and the dart are the two ends of ONE red-wire run
        // (`WorldGen.cs:9129-9152`): walk the wire cells 4-connected from the
        // plate's cell to the dart's cell. Counting wires anywhere in the
        // world would not prove this specific pair is wired.
        let mut frontier = vec![(plate.0, plate.1)];
        let mut seen = std::collections::HashSet::new();
        let mut wired_together = false;
        while let Some((x, y)) = frontier.pop() {
            if (x, y) == (dart.0, dart.1) {
                wired_together = true;
                break;
            }
            if !seen.insert((x, y)) {
                continue;
            }
            for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if in_world(&w, nx, ny, 0)
                    && !seen.contains(&(nx, ny))
                    && w.wires.get(nx, ny, crate::wiring::WireColor::Red)
                {
                    frontier.push((nx, ny));
                }
            }
        }
        assert!(
            wired_together,
            "the plate and the dart share one wire run ({plate:?} -> {dart:?})"
        );
    }

    /// The trap refuses a room narrower than the dart's 5-tile minimum reach
    /// (`WorldGen.cs:9206-9214`).
    #[test]
    fn a_room_too_narrow_pockets_no_dart() {
        // Pillars 4 apart: neither side clears the `> 5` distance. The roll
        // point must still pass the `shimmerPosition`-Zero guard
        // (`WorldGen.cs:8883`), so (82, 61) — 101.9 away — not (60, 61).
        let (mut w, _fp) = trap_corridor(120, 4);
        let mut r = HallSeed::new(9);
        assert!(!place_dart_trap(&mut w, 82, 61, &mut r));
        assert!(
            !w.tiles.iter().any(|t| t.kind == DART_TRAP && t.active()),
            "no dart trap in a 3-wide pocket"
        );
    }

    /// `DungeonGlobalTraps.Traps` spends `8.4 * maxTilesX / 4200` traps
    /// (`DungeonGlobalTraps.cs:31`).
    #[test]
    fn the_trap_pass_spends_its_budget() {
        let (mut w, fp) = trap_corridor(4200, 40);
        let mut r = HallSeed::new(0x77);
        let placed = place_traps(&mut w, &fp, 40.0, 1.0, &mut r);
        assert_eq!(placed, 8, "the 4200-wide budget");
        let darts = w.tiles.iter().filter(|t| t.kind == DART_TRAP && t.active()).count();
        assert!(darts > 0, "and at least one dart trap lands ({darts})");
        // Aggregate sanity only: the specific plate<->dart wire run is
        // witnessed by `a_dart_trap_lands_with_its_plate_and_wire`. A later
        // trap's plate can land on an earlier trap's dart cell (the C# has no
        // cross-trap protection either), so every dart comes from a plate but
        // a plate may outlive its dart.
        let plates = w
            .tiles
            .iter()
            .filter(|t| t.kind == PRESSURE_PLATE && t.active())
            .count();
        assert!(
            plates >= darts && darts > 0,
            "each dart has a plate ({plates} vs {darts})"
        );
    }


    /// A corridor tall enough for banners: air rows 61-70, brick ceiling
    /// 58-60, brick floor 71+, dungeon wall 7 throughout.
    fn banner_corridor(width: i32) -> (World, DungeonFootprint) {
        let mut w = framed_world("banner-test", width, 200);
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

    /// `WorldGen.PlaceBanner` (`WorldGen.cs:46714-46756`): three rows hanging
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
        // A banner needs a solid ceiling; mid-air it refuses.
        place_banner(&mut w, 25, 65, BANNER, 13);
        assert_eq!(w.tiles[w.index(25, 65)].kind, 0, "no ceiling, no banner");
        // Give (26,69) a solid ceiling at row 68: the three-row body then
        // runs into the floor brick at row 71, so the `y + 2` term
        // (`WorldGen.cs:46741`) is what refuses it.
        let i = w.index(26, 68);
        w.tiles[i].kind = 41;
        w.tiles[i].flags |= FLAG_ACTIVE;
        place_banner(&mut w, 26, 69, BANNER, 13);
        assert_eq!(
            w.tiles[w.index(26, 69)].kind,
            0,
            "the floor two rows below blocks it"
        );
    }

    /// `DungeonGlobalBanners.Banners` (`DungeonGlobalBanners.cs:29-103`): the
    /// banners hang under the dungeon's ceilings in the colour's styles, and the
    /// style index is `wall variant * 2 + Next(2)` (`:84-95`).
    #[test]
    fn the_banner_pass_hangs_the_dungeon_banners() {
        let (mut w, fp) = banner_corridor(4200);
        // Three wall bands: the base wall and the two painted variants.
        for x in 0..w.width {
            let wall = if x < w.width / 3 {
                7
            } else if x < 2 * w.width / 3 {
                94
            } else {
                95
            };
            for y in 0..w.height {
                let i = w.index(x, y);
                w.tiles[i].wall = wall;
            }
        }
        // Sentinel styles so the wall -> index mapping is readable.
        const STYLES: [i32; 6] = [100, 101, 102, 103, 104, 105];
        let mut r = HallSeed::new(0xBA);
        let placed = place_banners(&mut w, &fp, [7, 94, 95], STYLES, 1.0, &mut r);
        assert!(placed > 0, "banners land");
        let mut cells = 0usize;
        let mut per_wall = std::collections::HashMap::new();
        for y in 0..w.height {
            for x in 0..w.width {
                let t = w.tiles[w.index(x, y)];
                if t.kind != BANNER || !t.active() {
                    continue;
                }
                cells += 1;
                let style = t.frame_x as i32 / 18;
                let pair = match t.wall {
                    7 => [100, 101],
                    94 => [102, 103],
                    95 => [104, 105],
                    other => panic!("a banner on a non-dungeon wall ({other})"),
                };
                assert!(
                    pair.contains(&style),
                    "wall {} picks the styles {pair:?}, got {style}",
                    t.wall
                );
                *per_wall.entry(t.wall).or_insert(0usize) += 1;
                assert!(
                    (0..3).contains(&(t.frame_y as i32 / 18)),
                    "one of its three rows"
                );
            }
        }
        assert_eq!(cells, placed * 3, "three cells per banner ({cells})");
        // ~1/3 of the 200 attempts sample each band and ~10/31 of those reach
        // the ceiling, so every band holds a banner (P(miss) ~ e^-21).
        assert_eq!(per_wall.len(), 3, "all three wall variants are sampled");
        assert!(per_wall.values().all(|&n| n > 0));
    }

    /// A 21-wide banner fixture — `(int)(200f * 21 / 4200)` = 1 attempt — whose
    /// whole box is a valid banner spot on `wall`: row 79 is the ceiling, row
    /// 80 the banner row, `fp.top == 80`.
    fn banner_probe(wall: u16) -> (World, DungeonFootprint) {
        let mut w = framed_world("banner-probe", 21, 120);
        for x in 0..21 {
            for y in 0..120 {
                let i = w.index(x, y);
                w.tiles[i].wall = wall;
                if y == 79 {
                    w.tiles[i].kind = 41;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
        }
        let fp = DungeonFootprint {
            left: 8,
            right: 13,
            top: 80,
            bottom: 81,
            wall,
            cracked: 481,
        };
        (w, fp)
    }

    /// The `wall variant * 2 + Next(2)` half of the banner style roll
    /// (`DungeonGlobalBanners.cs:84-95`): the one-attempt probe exposes the
    /// exact expected index from the same stream, so both the `* 2` and the
    /// `Next(2)` term are witnessed on every wall variant.
    #[test]
    fn the_banner_style_follows_the_wall_variant() {
        const STYLES: [i32; 6] = [100, 101, 102, 103, 104, 105];
        for (wall, base) in [(7u16, 0usize), (94, 2), (95, 4)] {
            let (mut w, fp) = banner_probe(wall);
            let mut expose = HallSeed::new(0x5A);
            let x = expose.range(fp.left as u32, fp.right as u32) as i32;
            let _y = expose.range(fp.top as u32, fp.bottom as u32);
            let arm = expose.next(2) as usize;
            let mut r = HallSeed::new(0x5A);
            assert_eq!(
                place_banners(&mut w, &fp, [7, 94, 95], STYLES, 1.0, &mut r),
                1,
                "the one-attempt budget places on wall {wall}"
            );
            let banner = w.tiles[w.index(x, fp.top)];
            assert_eq!(banner.kind, BANNER, "wall {wall}");
            assert_eq!(
                banner.frame_x as i32 / 18,
                STYLES[base + arm],
                "wall {wall} picks bannerStyles[{base} + {arm}]"
            );
        }
    }

    /// The banner budget is an ATTEMPT count (`DungeonGlobalBanners.cs:27-30`),
    /// so it is the stream length, not the success count, that pins it. The
    /// probe fixture never seats a banner (rows 40..58 are free, the walk stops
    /// on the row-13 ceiling and the active row-14 torch trips the placement
    /// guard), so each attempt burns exactly the two scan draws — no retry, no
    /// style roll. A doubled budget moves the stream position.
    fn banner_budget_probe(width: i32) -> (World, DungeonFootprint) {
        let mut w = World::new("banner-budget".into(), width, 120);
        for x in 0..width {
            for y in 0..120 {
                let i = w.index(x, y);
                w.tiles[i].wall = 7;
                if y == 13 {
                    w.tiles[i].kind = 41;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
                if y == 14 {
                    // Active but not solid (a torch): the walk stops on row 13
                    // and the guard rejects the occupied row below it.
                    w.tiles[i].kind = 4;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
        }
        let fp = DungeonFootprint {
            left: 8,
            right: width - 8,
            top: 40,
            bottom: 58,
            wall: 7,
            cracked: 481,
        };
        (w, fp)
    }

    /// The budget scales with the world width (`:18`) and is an attempt count:
    /// 200 attempts at 4200 and 20 at 420.
    #[test]
    fn the_banner_budget_scales_with_the_world() {
        const STYLES: [i32; 6] = [10, 11, 12, 13, 14, 15];
        for (width, budget) in [(4200usize, 200usize), (420, 20)] {
            let (mut w, fp) = banner_budget_probe(width as i32);
            let mut r = HallSeed::new(7);
            assert_eq!(
                place_banners(&mut w, &fp, [7, 94, 95], STYLES, 1.0, &mut r),
                0,
                "the probe fixture seats no banner"
            );
            let mut oracle = HallSeed::new(7);
            for _ in 0..2 * budget {
                oracle.next(1);
            }
            for _ in 0..8 {
                assert_eq!(
                    r.next(1_000_000),
                    oracle.next(1_000_000),
                    "width {width}: {budget} attempts, two draws each"
                );
            }
        }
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

    /// `world_surface + 25` above the box's bottom: the C# consumes the x
    /// draw (`DungeonGlobalSpikes.cs:40`) and then throws for `Next(lo, hi)`
    /// with `lo > hi` (`UnifiedRandom.cs:121-126`) at `:41`. The port mirrors
    /// the consumed x draw (one draw) and bails with 0 instead of throwing —
    /// deliberate deviation, recorded in docs/ANALYSIS.md.
    #[test]
    fn a_box_above_the_surface_scan_places_nothing() {
        let (mut w, fp) = room(120, 80);
        let mut r = HallSeed::new(1);
        let mut oracle = r.clone();
        let _ = oracle.range(fp.left as u32, fp.right as u32); // `:40` x draw
        assert_eq!(place_spikes(&mut w, &fp, 90.0, 1.0, false, false, false, 90, &mut r), 0);
        for _ in 0..8 {
            assert_eq!(
                r.next(1_000_000),
                oracle.next(1_000_000),
                "one x draw consumed before the bail"
            );
        }
    }

    /// The run budget (`:37-44`): `42 * maxTilesX / 4200`, two halves, each
    /// attempt capped at 1000 scans.
    #[test]
    fn the_run_budget_scales_with_the_world() {
        let (mut w, fp) = room(8400, 80);
        let mut r = HallSeed::new(3);
        let placed = place_spikes(&mut w, &fp, 30.0, 1.0, false, false, false, 30, &mut r);
        // `42 * 8400 / 4200 = 84` runs per half (`DungeonGlobalSpikes.cs:31-32,
        // :37/:134`); the timeout arm still counts a run, so both halves are
        // exact.
        assert_eq!(placed, 168, "two halves of 84 runs");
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

    /// W4-f24 R3: the redrawn range's `lo > hi` case comes AFTER the two scan
    /// draws in the C# (`DungeonGlobalSpikes.cs:40-44`): the x draw and the
    /// world-surface y draw are consumed, then the redraw `Next` throws at
    /// `UnifiedRandom.cs:121-126`. The port burns those two draws and bails
    /// with 0 instead of throwing (deliberate deviation, docs/ANALYSIS.md).
    /// The equal range is NOT guarded: it takes the one `Sample()` draw the C#
    /// makes (`:127-133`). Written NOT run (code-only).
    #[test]
    fn w4_f24_r3_the_redraw_empty_range_guard_burns_the_scan_draws() {
        let (mut w, fp) = room(4200, 80);
        let mut r = HallSeed::new(0xB0B);
        let mut oracle = r.clone();
        let _ = oracle.range(fp.left as u32, fp.right as u32); // `:40` x draw
        let _ = oracle.range(40 + 25, fp.bottom as u32); // `:41` worldSurface y draw
        assert_eq!(
            place_spikes(&mut w, &fp, 40.0, 1.0, false, true, false, 60, &mut r),
            0
        );
        for _ in 0..8 {
            assert_eq!(
                r.next(1_000_000),
                oracle.next(1_000_000),
                "two scan draws consumed before the redraw bail"
            );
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

    /// c3256 — `WorldGen.SetBoulderSolidity(solid: false)` inside
    /// `WorldGen.placeTrap` (`WorldGen.cs:8889-8892`, restored `:8909-8912`,
    /// set again `:9006-9009` for the `type == 0` walk): on a No-Traps seed
    /// the added boulder ids 138/484/664/711..716 read non-solid in the floor
    /// scan and walk (`solid_for_trap`), while 665 (`TileID.Sets.Boulders`
    /// member, omitted from the C# list and never marked solid by
    /// `Main.cs:7748-7759`) stays non-solid in both modes.
    #[test]
    fn c3256_no_traps_boulder_solidity_override() {
        assert_eq!(
            NO_TRAPS_BOULDER_SOLIDITY,
            &[138u16, 484, 664, 711, 712, 713, 714, 715, 716][..],
            "SetBoulderSolidity's id list omits 665 (WorldGen.cs:11035-11046)"
        );
        let (mut w, _fp) = trap_corridor(120, 40);
        for (i, &kind) in NO_TRAPS_BOULDER_SOLIDITY.iter().enumerate() {
            let y = 62 + i as i32;
            let t = w.tile_mut(70, y).unwrap();
            t.kind = kind;
            t.flags |= FLAG_ACTIVE;
        }
        let t = w.tile_mut(70, 72).unwrap();
        t.kind = 665;
        t.flags |= FLAG_ACTIVE;
        for (i, &kind) in NO_TRAPS_BOULDER_SOLIDITY.iter().enumerate() {
            assert!(
                solid_for_trap(&w, 70, 62 + i as i32),
                "boulder {kind} is solid on a classic world"
            );
        }
        assert!(
            !solid_for_trap(&w, 70, 72),
            "665 is not in Main.tileSolid at boot (Main.cs:7748-7759)"
        );
        w.seeds |= crate::seeds::SeedFlags::NO_TRAPS;
        for (i, &kind) in NO_TRAPS_BOULDER_SOLIDITY.iter().enumerate() {
            assert!(
                !solid_for_trap(&w, 70, 62 + i as i32),
                "NO_TRAPS: SetBoulderSolidity(false) makes boulder {kind} non-solid"
            );
        }
        assert!(
            !solid_for_trap(&w, 70, 72),
            "665 stays non-solid (the C# list omits it)"
        );
        assert!(
            solid_for_trap(&w, 80, 62),
            "the brick pillar is unaffected by the boulder window"
        );
    }

    /// Runs [`place_banners_scoped`] once on the 21-wide one-attempt
    /// [`banner_probe`] (seed 0x5A) and returns `(placed, banner_cells, stream)`.
    fn run_banner_probe_gate(wall: u16, gate: &BannerGate<'_>) -> (usize, usize, HallSeed) {
        let (mut w, fp) = banner_probe(wall);
        let mut r = HallSeed::new(0x5A);
        let placed = place_banners_scoped(
            &mut w,
            &fp,
            [7, 94, 95],
            [100, 101, 102, 103, 104, 105],
            1.0,
            gate,
            &mut r,
        );
        let cells = w
            .tiles
            .iter()
            .filter(|t| t.kind == BANNER && t.active())
            .count();
        (placed, cells, r)
    }

    /// c30454 — the `BiomeRugged` style ids (`DungeonGenerationStyles.cs`
    /// `BiomeRoomType = DungeonRoomType.BiomeRugged`): 2..=9 and 11..=14;
    /// 0/1/10/15 are `BiomeStructured`.
    #[test]
    fn biome_rugged_styles_match_dungeon_generation_styles() {
        for style in 2..=9u8 {
            assert!(style_is_biome_rugged(style), "style {style} is BiomeRugged");
        }
        for style in 11..=14u8 {
            assert!(style_is_biome_rugged(style), "style {style} is BiomeRugged");
        }
        for style in [0u8, 1, 10, 15] {
            assert!(!style_is_biome_rugged(style), "style {style} is BiomeStructured");
        }
    }

    /// c3259 — `DungeonData.CanGenerateFeatureAt`'s generated-feature and
    /// generated-room terms (`DungeonData.cs:145-164`) at the
    /// `DungeonGlobalBanners.cs:56` guard: a generated pit/drop-trap/window
    /// bounds refuses banners (`DungeonPitTrap.cs:33-40`,
    /// `DungeonDropTrap.cs:28-31`, `DungeonWindow.cs:11-18`) and so does a
    /// generated `BiomeRuggedDungeonRoom`'s `OuterBounds`
    /// (`BiomeRuggedDungeonRoom.cs:45-52`). The veto fires before the free
    /// scan and style roll (no `Next(2)` draw, only the two scan draws).
    #[test]
    fn c3259_banner_gate_vetoes_feature_and_rugged_room_bounds() {
        let (_, fp) = banner_probe(7);
        let mut probe = HallSeed::new(0x5A);
        let x = probe.range(fp.left as u32, fp.right as u32) as i32;
        let _y = probe.range(fp.top as u32, fp.bottom as u32);
        let y = fp.top;
        let empty = BannerGate {
            styles: &[],
            feature_bounds: &[],
            rugged_room_bounds: &[],
        };
        let (placed, cells, _) = run_banner_probe_gate(7, &empty);
        assert_eq!((placed, cells), (1, 3), "the open gate hangs one banner");

        // Generated pit/drop-trap/window bounds: the candidate cell is inside
        // the half-open hitbox `[x, x+1) x [y, y+1)`.
        let blocked = [(x, y, x + 1, y + 1)];
        let feature_gate = BannerGate {
            styles: &[],
            feature_bounds: &blocked,
            rugged_room_bounds: &[],
        };
        let (placed, cells, mut r) = run_banner_probe_gate(7, &feature_gate);
        assert_eq!((placed, cells), (0, 0), "a generated feature bounds vetoes");
        assert_eq!(
            r.next(1_000_000),
            probe.next(1_000_000),
            "the veto fires before the style roll (2 scan draws only)"
        );
        let rugged_gate = BannerGate {
            styles: &[],
            feature_bounds: &[],
            rugged_room_bounds: &blocked,
        };
        let (placed, cells, _) = run_banner_probe_gate(7, &rugged_gate);
        assert_eq!((placed, cells), (0, 0), "a rugged room outer bounds vetoes");

        // Half-open edges: the candidate must lie strictly inside
        // `left <= x < right, top <= y < bottom`.
        for edge in [
            (x - 1, y, x, y + 1),
            (x + 1, y, x + 2, y + 1),
            (x, y - 1, x + 1, y),
            (x, y + 1, x + 1, y + 2),
        ] {
            let boxes = [edge];
            let gate = BannerGate {
                styles: &[],
                feature_bounds: &boxes,
                rugged_room_bounds: &[],
            };
            assert_eq!(
                run_banner_probe_gate(7, &gate).0,
                1,
                "edge {edge:?} does not contain ({x}, {y})"
            );
        }
    }

    /// c3260 — `DungeonGlobalBanners.cs:77-81`: `GetStyleForWall` resolving to
    /// a row whose `BannerItemTypes` is null (Corruption style 4, wall 3)
    /// skips the cell with NO `Next(2)` style draw.
    #[test]
    fn c3260_null_banner_row_skips_without_a_draw() {
        use crate::worldgen::dungeon_room_content::{
            current_dungeon_style, CAVERN, CORRUPTION, JUNGLE,
        };
        let style0 = current_dungeon_style(41, 481, 7, 91, 96, 8);
        let styles = [CAVERN, CORRUPTION, JUNGLE, style0];
        let (_, fp) = banner_probe(CORRUPTION.brick_wall);
        let gate = BannerGate {
            styles: &styles,
            feature_bounds: &[],
            rugged_room_bounds: &[],
        };
        let (placed, cells, mut r) = run_banner_probe_gate(CORRUPTION.brick_wall, &gate);
        assert_eq!(placed, 0, "Corruption's null BannerItemTypes skips the cell");
        assert_eq!(cells, 0, "no banner was placed");
        // Only the two scan draws (x, y) — the skipped cell draws nothing.
        let mut oracle = HallSeed::new(0x5A);
        oracle.range(fp.left as u32, fp.right as u32);
        oracle.range(fp.top as u32, fp.bottom as u32);
        for _ in 0..8 {
            assert_eq!(r.next(1_000_000), oracle.next(1_000_000));
        }
    }

    /// c3260 — `DungeonGlobalBanners.cs:97-102` + `DungeonGenerationStyles.cs:221`:
    /// on a dual dungeon a Cavern wall (349) resolves to `Cavern`
    /// (`BannerItemTypes = [337, 339, 338, 340, 5497, 5498]`), draws ONE
    /// `Next(6)` and places the item's `DerivedPlacementDetails`
    /// (`Item.cs:4656-4699/:36667-36674`; styles 0/2/1/3/311/312), not the
    /// `bannerStyles` fallback. Desert (`:306`) does the same with `Next(3)`
    /// over `[790, 791, 789]` -> styles 5/6/4.
    #[test]
    fn c3260_non_empty_banner_items_use_derived_placement() {
        use crate::worldgen::dungeon_room_content::{
            current_dungeon_style, CAVERN, CORRUPTION, DESERT, JUNGLE,
        };
        let style0 = current_dungeon_style(41, 481, 7, 91, 96, 8);
        let quad = [CAVERN, CORRUPTION, JUNGLE, style0];
        let items = [337, 339, 338, 340, 5497, 5498];
        let style_of = |item: i32| match item {
            337 => 0,
            339 => 2,
            338 => 1,
            340 => 3,
            5497 => 311,
            5498 => 312,
            _ => unreachable!(),
        };
        for seed in [0x5A, 0x5B, 0x5C, 0x5D] {
            let (mut w, fp) = banner_probe(CAVERN.brick_wall);
            let gate = BannerGate {
                styles: &quad,
                feature_bounds: &[],
                rugged_room_bounds: &[],
            };
            let mut r = HallSeed::new(seed);
            let placed = place_banners_scoped(
                &mut w,
                &fp,
                [7, 94, 95],
                [10, 11, 12, 13, 14, 15],
                1.0,
                &gate,
                &mut r,
            );
            assert_eq!(placed, 1, "seed {seed:#x}: Cavern wall takes the item branch");
            let mut expose = HallSeed::new(seed);
            let x = expose.range(fp.left as u32, fp.right as u32) as i32;
            let _y = expose.range(fp.top as u32, fp.bottom as u32);
            let pick = expose.next(6) as usize;
            let expected = style_of(items[pick]);
            let banner = w.tiles[w.index(x, fp.top)];
            assert_eq!(banner.kind, BANNER, "seed {seed:#x}");
            let mut fx = expected * 18;
            let mut wrapped = expected;
            let mut fy = 0i32;
            while wrapped >= 111 {
                wrapped -= 111;
                fx -= 1998;
                fy += 54;
            }
            assert_eq!(
                banner.frame_x as i32, fx,
                "seed {seed:#x}: pick {pick} -> item {} -> style {expected}",
                items[pick]
            );
            assert_eq!(
                banner.frame_y as i32, fy,
                "seed {seed:#x}: wrap row offset ((expected / 111) * 54 = 108 for styles 311/312), row 0"
            );
            assert_eq!(
                banner.frame_y as i32,
                (expected / 111) * 54,
                "seed {seed:#x}: sheet row 108 for styles 311/312"
            );
        }
        let desert = [DESERT];
        let (mut w, fp) = banner_probe(DESERT.brick_wall);
        let gate = BannerGate {
            styles: &desert,
            feature_bounds: &[],
            rugged_room_bounds: &[],
        };
        let mut r = HallSeed::new(0x5A);
        let placed = place_banners_scoped(
            &mut w,
            &fp,
            [7, 94, 95],
            [10, 11, 12, 13, 14, 15],
            1.0,
            &gate,
            &mut r,
        );
        assert_eq!(placed, 1, "Desert takes the item branch");
        let mut expose = HallSeed::new(0x5A);
        let x = expose.range(fp.left as u32, fp.right as u32) as i32;
        let _y = expose.range(fp.top as u32, fp.bottom as u32);
        let pick = expose.next(3) as usize;
        let expected = [5, 6, 4][pick]; // 790->5, 791->6, 789->4
        let banner = w.tiles[w.index(x, fp.top)];
        assert_eq!(banner.kind, BANNER);
        assert_eq!(banner.frame_x as i32 / 18, expected);
    }

    /// c3260 — `DungeonGlobalBanners.cs:82-96`: with the quad's style-0
    /// wrapper resolved (any `Main.wallDungeon` wall, `DungeonGenerationStyles.cs:749-752`)
    /// the row is empty (`new int[0]`, `:716`), so the
    /// `bannerStyles[wallVariant * 2 + Next(2)]` fallback still runs.
    #[test]
    fn c3260_style_zero_wrapper_keeps_the_fallback_roll() {
        use crate::worldgen::dungeon_room_content::{
            current_dungeon_style, CAVERN, CORRUPTION, JUNGLE,
        };
        let style0 = current_dungeon_style(41, 481, 7, 91, 96, 8);
        let styles = [CAVERN, CORRUPTION, JUNGLE, style0];
        const STYLES: [i32; 6] = [100, 101, 102, 103, 104, 105];
        for (wall, base) in [(7u16, 0usize), (94, 2), (95, 4)] {
            let (mut w, fp) = banner_probe(wall);
            let gate = BannerGate {
                styles: &styles,
                feature_bounds: &[],
                rugged_room_bounds: &[],
            };
            let mut expose = HallSeed::new(0x5A);
            let x = expose.range(fp.left as u32, fp.right as u32) as i32;
            let _y = expose.range(fp.top as u32, fp.bottom as u32);
            let arm = expose.next(2) as usize;
            let mut r = HallSeed::new(0x5A);
            assert_eq!(
                place_banners_scoped(
                    &mut w,
                    &fp,
                    [7, 94, 95],
                    STYLES,
                    1.0,
                    &gate,
                    &mut r,
                ),
                1,
                "wall {wall} fallback places"
            );
            let banner = w.tiles[w.index(x, fp.top)];
            assert_eq!(banner.kind, BANNER, "wall {wall}");
            assert_eq!(
                banner.frame_x as i32 / 18,
                STYLES[base + arm],
                "wall {wall} picks bannerStyles[{base} + {arm}]"
            );
        }
    }

    /// c3255 — `WorldGen.cs:86533-86548`: the tree-trunk triple's vertical
    /// neighbours (`tree3` = (x-1, y-1), `tree` = (x-1, y+1); `tree4` =
    /// (x+1, y-1), `tree2` = (x+1, y+1)) are only read when `nactive()`,
    /// defaulting to `-1` otherwise, so an actuated tree-kind neighbour must
    /// not satisfy `IsTreeType` (`:86553/:86557`). The cell itself carries the
    /// placed SWITCH (136), and the `wall == 0` arm (`:86561-86568`) is the
    /// `None` / `KillTile` result.
    #[test]
    fn c3255_switch_tree_trunk_neighbours_require_nactive() {
        let (x, y) = (20, 40);
        let make = || {
            let mut w = World::new("switch-frame-test".into(), 60, 80);
            for yy in 0..80 {
                for xx in 0..60 {
                    w.tile_mut(xx, yy).unwrap().wall = 7;
                }
            }
            let sw = w.tile_mut(x, y).unwrap();
            sw.kind = SWITCH;
            sw.flags |= FLAG_ACTIVE;
            w
        };
        let set_tree = |w: &mut World, tx: i32, ty: i32| {
            let t = w.tile_mut(tx, ty).unwrap();
            t.kind = 5; // TileID.Sets.IsATreeTrunk
            t.flags |= FLAG_ACTIVE;
        };
        // Left triple: (x-1, y) trunk with (x-1, y-1) and (x-1, y+1) trunks.
        let mut w = make();
        for ty in [y - 1, y, y + 1] {
            set_tree(&mut w, x - 1, ty);
        }
        assert_eq!(switch_frame_x(&w, x, y), Some(18), "the full left triple");
        // Actuating either vertical neighbour turns it into the C# -1 default.
        for ty in [y - 1, y + 1] {
            let mut w2 = make();
            for t in [y - 1, y, y + 1] {
                set_tree(&mut w2, x - 1, t);
            }
            w2.tile_mut(x - 1, ty).unwrap().flags |= crate::tile::FLAG_INACTIVE;
            assert_eq!(
                switch_frame_x(&w2, x, y),
                Some(54),
                "inactive left neighbour at row {ty} falls through to the wall"
            );
        }
        // Right triple mirror: 36 when nactive, 54 when a neighbour is actuated.
        let mut w = make();
        for ty in [y - 1, y, y + 1] {
            set_tree(&mut w, x + 1, ty);
        }
        assert_eq!(switch_frame_x(&w, x, y), Some(36), "the full right triple");
        let mut w = make();
        for ty in [y - 1, y, y + 1] {
            set_tree(&mut w, x + 1, ty);
        }
        w.tile_mut(x + 1, y - 1).unwrap().flags |= crate::tile::FLAG_INACTIVE;
        assert_eq!(switch_frame_x(&w, x, y), Some(54), "actuated right neighbour");
        // `:86561-86568`: with no anchor and wall == 0 the C# calls KillTile.
        let mut w = make();
        w.tile_mut(x, y).unwrap().wall = 0;
        assert_eq!(switch_frame_x(&w, x, y), None, "wall == 0 is the KillTile arm");
    }

    /// c3257 — `WorldGen.SolidTile2` (`WorldGen.cs:71261`): the platform arm
    /// `(Platforms[type] && (halfBrick() || topSlope())) || slope() == 0`
    /// keeps a top-sloped platform solid (the trailing `!halfBrick()` cancels
    /// the `halfBrick()` term).
    #[test]
    fn c3257_solid_tile_2_platform_top_slope_arm() {
        let mut w = World::new("solid-tile-2-test".into(), 20, 20);
        let i = w.index(10, 10);
        w.tiles[i].kind = 19; // TileID.Platforms: wooden platform
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert!(crate::tiledata::SET_PLATFORMS.has(19));
        assert!(crate::tiledata::TILE_SOLID.has(19));
        assert!(solid_tile_2(&w, 10, 10), "flat platform is solid");
        for slope in 1u8..=2 {
            w.tiles[i].set_slope(slope);
            assert!(solid_tile_2(&w, 10, 10), "platform top slope {slope}");
        }
        for slope in 3u8..=4 {
            w.tiles[i].set_slope(slope);
            assert!(!solid_tile_2(&w, 10, 10), "platform bottom slope {slope}");
        }
        // halfBrick is rejected by the trailing `!halfBrick()` even with topSlope.
        w.tiles[i].set_slope(1);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        assert!(!solid_tile_2(&w, 10, 10), "half-brick platform");
        w.tiles[i].flags &= !crate::tile::FLAG_HALF_BRICK;
        w.tiles[i].flags |= crate::tile::FLAG_INACTIVE;
        assert!(!solid_tile_2(&w, 10, 10), "actuated platform");
        w.tiles[i].flags &= !crate::tile::FLAG_INACTIVE;
        w.tiles[i].kind = 41; // brick: no platform arm
        assert!(!solid_tile_2(&w, 10, 10), "top-sloped brick stays non-solid");
        w.tiles[i].set_slope(0);
        assert!(solid_tile_2(&w, 10, 10), "flat brick is solid");
        // `WorldGen.cs:71253-71270`: `Main.tile` is a plain `Tile[,]`, so an
        // out-of-range index throws `IndexOutOfRangeException` into the bare
        // `catch` (`:71266-71268`) and returns false; the empty in-world cell
        // is not solid either.
        assert!(!solid_tile_2(&w, 0, 0), "empty in-world cell is not solid");
        assert!(!solid_tile_2(&w, -1, 0), "negative index falls to the C# catch's false");
        assert!(!solid_tile_2(&w, 20, 20), "out of world falls to the C# catch's false");
    }

    /// c3258 — `Tile.Clear(TileDataType.Tile | TileDataType.TilePaint |
    /// TileDataType.Slope)` (`Tile.cs:744-777`): zeroes `type`/frames, the
    /// block paint/coatings (`ClearBlockPaintAndCoating`, `:904-909`) and the
    /// slope/half-brick, while the wall, wall paint, liquid, wires and the
    /// actuator bits stay (outside the mask).
    #[test]
    fn c3258_place_tile_clear_matches_the_clear_mask() {
        let mut w = World::new("place-tile-clear-test".into(), 12, 12);
        let i = w.index(5, 5);
        let t = &mut w.tiles[i];
        t.kind = 41;
        t.flags |= FLAG_ACTIVE
            | crate::tile::FLAG_HALF_BRICK
            | crate::tile::FLAG_FULLBRIGHT
            | crate::tile::FLAG_INACTIVE
            | crate::tile::FLAG_ACTUATOR;
        t.frame_x = 12;
        t.frame_y = 34;
        t.set_slope(2);
        t.set_paint(5);
        t.liquid = 100;
        t.wall = 7;
        w.set_wall_paint(5, 5, 3);
        w.set_invisible_block(5, 5, true);
        w.wires.set(5, 5, crate::wiring::WireColor::Red, true);

        place_tile_clear_inactive(&mut w, 5, 5);
        let t = w.tiles[i];
        assert_eq!(t.kind, 0, "type zeroed");
        assert!(!t.active(), "active cleared");
        assert_eq!((t.frame_x, t.frame_y), (0, 0), "frames zeroed");
        assert_eq!(t.slope(), 0, "slope cleared");
        assert!(!t.half_brick(), "half-brick cleared");
        assert_eq!(t.paint(), 0, "block paint cleared");
        assert!(!t.fullbright_block(), "glow coating cleared");
        assert!(!w.invisible_block(5, 5), "echo coating cleared");
        assert_eq!(t.wall, 7, "wall survives");
        assert_eq!(w.wall_paint(5, 5), 3, "wall paint is outside the mask");
        assert_eq!(t.liquid, 100, "liquid survives");
        assert!(
            w.wires.get(5, 5, crate::wiring::WireColor::Red),
            "wiring is outside the mask"
        );
        assert!(t.inactive(), "inActive (actuator) survives");
        assert!(t.actuator(), "actuator survives");
    }

    /// c3258 — `WorldGen.placeTrap` places the plate through `PlaceTile`
    /// (`WorldGen.cs:9102-9109`), whose inactive-cell
    /// `tile.Clear(TileDataType.Tile | TileDataType.TilePaint |
    /// TileDataType.Slope)` (`:60070-60073`) runs before case 135's `Place1x1`
    /// + `SquareTileFrame` (`:60726-60736`).
    #[test]
    fn c3258_place_tile_clear_resets_stale_plate_cell_state() {
        let (mut w, _fp) = trap_corridor(240, 40);
        let (px, py) = (100, 80);
        // Stale residue on the inactive plate cell, as a killed tile leaves it.
        let i = w.index(px, py);
        w.tiles[i].frame_x = 77;
        w.tiles[i].frame_y = 88;
        w.tiles[i].set_slope(3);
        w.tiles[i].set_paint(9);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        w.set_invisible_block(px, py, true);
        w.set_wall_paint(px, py, 7);

        let mut r = HallSeed::new(0x1234);
        assert!(place_dart_trap(&mut w, px, 61, &mut r), "the trap places");
        let plate = w.tiles[w.index(px, py)];
        assert_eq!(plate.kind, PRESSURE_PLATE);
        assert!(plate.active());
        assert_eq!(plate.frame_x, 0, "stale frameX cleared before Place1x1");
        assert_eq!(plate.frame_y, 36, "style 2 (wall > 0) * 18");
        assert_eq!(plate.slope(), 0, "stale slope cleared");
        assert!(!plate.half_brick(), "stale half-brick cleared");
        assert_eq!(plate.paint(), 0, "stale block paint cleared");
        assert!(!plate.fullbright_block(), "stale glow coating cleared");
        assert!(!w.invisible_block(px, py), "stale echo coating cleared");
        assert_eq!(w.wall_paint(px, py), 7, "wall paint is outside the Clear mask");
    }

    /// c3261 — `DungeonGlobalBanners.cs:35/:56` calls
    /// `DungeonUtils.IsConsideredDungeonWall(wall)` (`DungeonUtils.cs:1936-1957`),
    /// which ORs `GenVars.CurrentDungeonGenVars.isDungeonWall` — under
    /// dualDungeons every style's `BrickWallType` and `ExtraWallTypes`
    /// (`DungeonCrawler.cs:155-181`) — with static `Main.wallDungeon`.
    #[test]
    fn c3261_banner_gate_accepts_dual_style_walls() {
        use crate::worldgen::dungeon_room_content::DESERT;
        const STYLES: [i32; 6] = [100, 101, 102, 103, 104, 105];
        for wall in [DESERT.brick_wall, DESERT.extra_walls[0], DESERT.extra_walls[1]] {
            assert!(
                !DUNGEON_WALLS.contains(&wall),
                "wall {wall} is only in the dual isDungeonWall set"
            );
            let (mut w, fp) = banner_probe(wall);
            let desert = [DESERT];
            let gate = BannerGate {
                styles: &desert,
                feature_bounds: &[],
                rugged_room_bounds: &[],
            };
            let mut expose = HallSeed::new(0x5A);
            let x = expose.range(fp.left as u32, fp.right as u32) as i32;
            let _y = expose.range(fp.top as u32, fp.bottom as u32);
            let pick = expose.next(3) as usize; // Desert items: 790/791/789
            let mut r = HallSeed::new(0x5A);
            assert_eq!(
                place_banners_scoped(&mut w, &fp, [7, 94, 95], STYLES, 1.0, &gate, &mut r),
                1,
                "dual style wall {wall} counts as a dungeon wall"
            );
            let banner = w.tiles[w.index(x, fp.top)];
            assert_eq!(banner.kind, BANNER, "wall {wall}");
            assert_eq!(
                banner.frame_x as i32 / 18,
                [5, 6, 4][pick],
                "wall {wall} takes the Desert DerivedPlacementDetails style"
            );
        }
    }

    /// The `ChandelierItemTypes`/`LanternItemTypes` tables
    /// (`DungeonGenerationStyles.cs`) resolve through `DerivedPlacementDetails`
    /// (`ItemID.cs:1422-1443`): every chandelier item places tile 34 and every
    /// lantern tile 42 with the item's `placeStyle`; Snow's lantern row carries
    /// both items (`:249`).
    #[test]
    fn light_style_item_tables_match_the_csharp_rows() {
        let empty: &'static [i32] = &[];
        assert_eq!(lantern_items_for_style(2), Some(&[2040, 5810][..]));
        assert_eq!(
            chandelier_items_for_style(1),
            Some(&[106, 107, 108, 710, 711, 712, 5885][..])
        );
        assert_eq!(lantern_items_for_style(0), Some(empty));
        assert_eq!(light_item_placement(2040), Some((LANTERN, 18)));
        assert_eq!(light_item_placement(5804), Some((CHANDELIER, 56)));
        assert_eq!(light_item_placement(5744), Some((CHANDELIER, 53)));
        assert_eq!(light_item_placement(5555), Some((CHANDELIER, 49)));
        for style in 0..=15u8 {
            for &item in chandelier_items_for_style(style).unwrap() {
                assert_eq!(
                    light_item_placement(item).map(|p| p.0),
                    Some(CHANDELIER),
                    "chandelier item {item}"
                );
            }
            for &item in lantern_items_for_style(style).unwrap() {
                assert_eq!(
                    light_item_placement(item).map(|p| p.0),
                    Some(LANTERN),
                    "lantern item {item}"
                );
            }
        }
    }

    /// a06-0010 / `WorldGen.cs:9110` + `:64418-64467`: the dart arm's
    /// `KillTile(num10, num11)` rolls on the live `genRand` (`Main.rand` ==
    /// the dungeon pass stream). When the trap wall cell is a cracked brick
    /// (481-483), the crack chain draws `Next(3)`/`Next(6)` for every ACTIVE
    /// 8-neighbour (`:64420-64458`); `kill_tile_legacy` spent a seed-fresh
    /// stream and left the pass RNG unadvanced. Control = same seed/world with
    /// the cracked pillar cell directly above the dart wall deactivated (one
    /// fewer active neighbour -> exactly one fewer `Next(3)` draw, arm 2
    /// `:64433-64435`).
    #[test]
    fn a06_0010_dart_trap_kill_rolls_on_the_pass_rng() {
        // Seed whose first draw is `Next(3) == 0` (num11 = 80, so the wall
        // cell's row+1 neighbour is the solid brick floor that passes the
        // `SolidTile(num12, num11 + 1)` gate, `:9050-9057`, while the cracked
        // pillar itself reads non-solid), and whose kill-time above-arm draw
        // is nonzero (no nested cracked-brick cascade).
        let seed = (1u64..10_000)
            .find(|&s| {
                let mut probe = HallSeed::new(s);
                probe.next(3) == 0 && {
                    probe.next(2);
                    probe.next(3) != 0
                }
            })
            .expect("a seed with the wanted draw shape");

        // Corridor with cracked-brick pillars (481): rows 61..=80 every 40 cols.
        let cracked_corridor = || {
            let (mut w, fp) = trap_corridor(240, 40);
            for x in (0..w.width).step_by(40) {
                for y in 61..=80 {
                    let i = w.index(x, y);
                    if w.tiles[i].active() && w.tiles[i].kind == 41 {
                        w.tiles[i].kind = 481;
                    }
                }
            }
            (w, fp)
        };

        let (mut wa, _) = cracked_corridor();
        let mut ra = HallSeed::new(seed);
        assert!(place_dart_trap(&mut wa, 100, 61, &mut ra), "the trap places");
        let dart = (0..wa.height)
            .flat_map(|y| (0..wa.width).map(move |x| (x, y)))
            .find(|&(x, y)| {
                let t = wa.tiles[wa.index(x, y)];
                t.kind == DART_TRAP && t.active()
            })
            .expect("a dart trap");
        assert_eq!(dart.1, 80, "the trap sits on the plate row (num11 = 80)");

        let (mut wb, _) = cracked_corridor();
        let above = wb.index(dart.0, dart.1 - 1);
        assert_eq!(wb.tiles[above].kind, 481, "the cell above is cracked brick");
        wb.tiles[above].flags &= !FLAG_ACTIVE;
        let mut rb = HallSeed::new(seed);
        assert!(place_dart_trap(&mut wb, 100, 61, &mut rb), "the trap places");
        let dart_b = (0..wb.height)
            .flat_map(|y| (0..wb.width).map(move |x| (x, y)))
            .find(|&(x, y)| {
                let t = wb.tiles[wb.index(x, y)];
                t.kind == DART_TRAP && t.active()
            })
            .expect("a dart trap");
        assert_eq!(dart_b, dart, "the control run picks the same wall cell");

        // Run A rolled one extra `Next(3)` (the active cracked neighbour above,
        // arm 2) on the pass stream; run B did not.
        let mut expected = rb.take_inner();
        expected.next_max(3);
        assert_eq!(
            expected,
            ra.take_inner(),
            "the cracked-brick kill must advance the dart-trap pass RNG"
        );
    }
}
