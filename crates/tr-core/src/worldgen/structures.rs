//! The world structures — the compact ports of the `GenPassNameID` passes
//! (`ID/GenPassNameID.cs`): the jungle shrines (`JungleShrines`,
//! `WorldGen.cs:16070+`), the shrine + underground chests
//! (`ChestsInJungleShrines` `:17322+`), the demon/crimson altars
//! (`DemonAndCrimsonAltars` `:15836-15897`), the pyramids (`Pyramid`,
//! `Pyramids` `:15437+`) and the pots
//! (`PotsGraveyardsAndBoulderPiles` `:18122+`).
//!
//! Tiles (`TileID.cs`): the rich mahogany brick 119 (the shrine shell — the
//! C#'s `GenVars.jungleHut` pick `:11319`), the torch 4 (the style 3), the
//! chest 21 (2×2 frame-important), the demon altar 26 (3×2, the style by
//! the evil flavour), the pot 28, the sandstone brick 151 (the pyramid
//! hull — `TileID.SandstoneBrick`, `TileID.cs:931`). Walls (`WallID.cs`):
//! the shrine interiors 23/24/42/45/10 (119/120/158/175/45), the sandstone
//! 187, the pyramid's sandstone-brick wall 34.
//!
//! Deviations (ANALYSIS "Structures (M1.4-WGEN-2)" + "Jungle residuals
//! (W4-c31)"): the chest inventories ride the storage task (the chests place
//! as tiles only — the C# `Chest.CreateChest` book is the M7-TE follow-up);
//! the jungle shrines are now FAITHFUL (W4-c31 — the `GenVars.jungleHut`
//! material, the proximity veto, the torch/floor/pillars/roof sweeps); the
//! boulder piles and the graveyards are out of scope. The pyramid is the
//! faithful `Pyramid` port (W4-c33 — the 151 hull, the wall-34 sweep, the
//! entrance shaft, the zig-zag tunnel with the chamber and the post-chamber
//! surface tunnel) plus the `dualDungeons`/`surfaceIsDesert`/`errorWorld`/
//! `tenthAnniversary` vet + loot arms (a02-S2-1/2/3).
//!
//! Solidity-window deviations still open here (`Main.tileSolid` pokes have no
//! mutable port table — the `TILE_SOLID` set is static; per-tile live slots
//! on `World` cover the ones that bite):
//! * the `Main.tileSolid[137] = false` window the `JungleShrines` tail opens
//!   (`:16223`) until the SmoothWorld restore (`:16706`) rides the
//!   `World::tile_solid_137` live slot (cleared at the end of
//!   `pass_jungle_shrines`, restored in `surface::pass_smooth_world`).
//! * the `Main.tileSolid[484] = false` altar-pass head (`:15842`, never
//!   restored) is carried where it bites: `pass_altars`'s own floor gate
//!   refuses a 484 seat (the `Sets.Boulders` veto already covers the
//!   `Place3x2` 26 arm, `:52652`); the other readers are the documented
//!   `desert.rs:35` / `passes2.rs:457` deferral.

use super::{GenOptions, TILE_DIRT, TILE_STONE, WALL_DIRT};
use super::biomes::{TILE_JUNGLE_GRASS, TILE_MUD};
use super::terrain::Layers;
use crate::seeds::{MicroSeedFlags, SeedFlags};
use crate::tile::{
    FLAG_ACTIVE, FLAG_ACTUATOR, FLAG_HALF_BRICK, FLAG_INACTIVE, FLAG_LIQUID_LAVA, LiquidKind, Tile,
};
use crate::tiledata as td;
use crate::world::World;

pub(crate) const TILE_CHEST: u16 = 21;
pub(crate) const TILE_ALTAR: u16 = 26;
pub(crate) const TILE_POT: u16 = 28;
/// `TileID.SandstoneBrick` (`TileID.cs:931`) — the faithful `Pyramid` hull
/// (`WorldGen.cs:27949`: `ushort num = 151`). The shape-level port's 480
/// (BloodMoonMonolith) retired with W4-c33.
pub(crate) const TILE_PYRAMID_BRICK: u16 = 151;
/// `WallID.SandstoneBrick` = 34 — the pyramid's interior wall
/// (`WorldGen.cs:27950`).
pub(crate) const WALL_PYRAMID_BRICK: u16 = 34;
pub(crate) const TILE_SMALL_PILES: u16 = 185;
pub(crate) const TILE_BANNER: u16 = 91;

/// The chest 2×2: the **TOP-left** row `(x, y)` with the frame corners
/// (`WorldGen.PlaceChestDirect`, `WorldGen.cs:58436-58451`: `frame_x =
/// 36 * style`, `18 + 36 * style` for the right column). The C#'s
/// `PlaceChest` takes the BOTTOM row (`TileObjectData` chest origin
/// `(0, 1)`, `TileObjectData.cs:3462-3471`: `Style2x2` = `Width/Height 2`,
/// `Origin = (0, 1)`, `addTile(21)`), so its body rides rows `y..y+1` and
/// its `AnchorBottom` floor row is `y+2` here. `style` is the C#'s resolved
/// `num9` (`:36383-36393`): the caller's `chestStyle` when `>= 0`, else the
/// `flag15` default (1 — the gold chest — below `worldSurface + 25`).
pub(crate) fn place_chest(world: &mut World, x: i32, y: i32, style: i32) -> bool {
    place_chest_kind(world, x, y, TILE_CHEST, style)
}

/// `WorldGen.PlaceChest(x, y, type, notNearOtherChests, style)`
/// (`WorldGen.cs:58401-58434`), the kind-aware twin: the mahogany chest 467
/// shares the 21 frame grid (`TileObjectData`'s chest defs — 36 px per
/// style, 2×2), so only the written kind differs. The `AddBuriedChest`
/// core's remix sky arm (`:36361-36364`) and the 467 retype
/// (`:36439-36443`) place 467 through it (W4-g44, the d103 `buried_chest` graft).
pub(crate) fn place_chest_kind(world: &mut World, x: i32, y: i32, kind: u16, style: i32) -> bool {
    let base = (36 * style) as i16;
    // `TileObject.CanPlace`'s 5-tile margin over the 2×2 footprint
    // (`TileObject.cs:213-215`: `num8 < 5 || num8 + Width > maxTilesX - 5
    // || num9 < 5 || num9 + Height > maxTilesY - 5`; `num8 = x`, `num9 = y`
    // for this top-left seat, `Width = Height = 2`).
    if x < 5 || y < 5 || x + 2 > world.width - 5 || y + 2 > world.height - 5 {
        return false;
    }
    // `:58403-58406`: a boulder under either floor column refuses the chest
    // (`Main.tile[x, y + 1]` with the C# `y` = the bottom row → our `y + 2`).
    for dx in 0..2 {
        if world
            .tile(x + dx, y + 2)
            .is_some_and(|t| TRAP_BOULDERS.contains(&t.kind))
        {
            return false;
        }
    }
    for (dx, dy) in [(0i32, 0i32), (1, 0), (0, 1), (1, 1)] {
        let (px, py) = (x + dx, y + dy);
        // The per-cell CanPlace rejection (`TileObject.cs:342,356-361`):
        // `flag5 = tileSafely.active() && (!Main.tileCut[type] || type == 484
        // || type == 654) && !TileID.Sets.BreakableWhenPlacing[type]` — an
        // active cuttable/breakable plant is overwritten, every other active
        // tile (active dirt 0 included) refuses. Liquid does NOT (`flag3 =
        // !tileData2.LiquidPlace(...)`): the chest def keeps the base
        // `WaterPlacement = LiquidPlacement.Allowed`
        // (`TileObjectData.cs:1767`), so a water chest sits in its basin
        // exactly like vanilla.
        if world.tile(px, py).is_some_and(|t| {
            t.active()
                && (!crate::tileobject::tile_cut(t.kind) || t.kind == 484 || t.kind == 654)
                && !crate::tileobject::breakable_when_placing(t.kind)
        }) {
            return false;
        }
    }
    // The AnchorBottom floor (`TileObject.cs:376-390`): the anchor row is
    // `num9 + Height` = (bottom row + 1) = our `y + 2`, under BOTH columns.
    for dx in 0..2 {
        if !world.tile(x + dx, y + 2).is_some_and(chest_floor) {
            return false;
        }
    }
    for (dx, dy, fx, fy) in [
        (0i32, 0i32, base, 0i16),
        (1, 0, base + 18, 0),
        (0, 1, base, 18),
        (1, 1, base + 18, 18),
    ] {
        let i = world.index(x + dx, y + dy);
        let t = &mut world.tiles[i];
        t.kind = kind;
        t.frame_x = fx;
        t.frame_y = fy;
        t.flags |= FLAG_ACTIVE;
    }
    true
}

/// `TileObject.CanPlace`'s AnchorBottom predicate for the chest 21/467 defs
/// (`TileObjectData.cs:3470`/`:3480`: `SolidTile | SolidWithTop | SolidSide`,
/// evaluated in `TileObject.cs:376-427`): `nactive`, then the SolidTile arm
/// (solid, no solid-top, no attach veto, flat `blockType() == 0`, not an
/// `AnchorInvalidTiles` kind), the SolidWithTop arm (platform with a proper
/// top frame and no half brick, or a solid-top solid) and the SolidSide arm
/// (bottom slopes, `blockType()` 4/5, not an invalid anchor).
fn chest_floor(t: &Tile) -> bool {
    if !t.active() || t.inactive() {
        return false;
    }
    // `TileObject.cs:390/:416`: `isValidTileAnchor` rejects the shared
    // `AnchorInvalidTiles` list (`TileObjectData.cs:2113-2117`).
    let invalid_anchor = crate::tileobject::def_for_tile(TILE_CHEST)
        .is_some_and(|d| d.anchor_invalid_tiles.contains(&t.kind));
    if crate::tiledata::TILE_SOLID.has(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !crate::torch::no_attach_pub(t.kind)
        && crate::tileobject::block_type(t) == 0
        && !invalid_anchor
    {
        return true;
    }
    if crate::tiledata::SET_PLATFORMS.has(t.kind) {
        return !t.half_brick() && crate::torch::platform_proper_top_frame(t.frame_x);
    }
    if crate::tiledata::TILE_SOLID.has(t.kind) && crate::tiledata::TILE_SOLID_TOP.has(t.kind) {
        return true;
    }
    crate::tiledata::TILE_SOLID.has(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && matches!(crate::tileobject::block_type(t), 4 | 5)
        && !invalid_anchor
}

/// The resolved chest style — `AddBuriedChest`'s `num9` arm
/// (`WorldGen.cs:36383-36393`): `1` (the gold chest) once the anchor sits
/// below `worldSurface + 25` (`flag15`; set `:36385`), else `0`. The remix
/// seed flips the predicate to `y < maxTilesY - 400` (`:36386-36389`). The
/// C#`flag15 || num10 > 0` disjunct is dead: `num10` is still 0 at that
/// read (`:36384`) and `mainItemInChest` is only copied into it afterwards
/// (`:36398-36401`), so the caller's item must not influence the style.
pub(crate) fn resolved_chest_style(
    chest_style: i32,
    _main_item: u16,
    y: i32,
    world_surface: f64,
    remix: bool,
    height: i32,
) -> i32 {
    if chest_style >= 0 {
        return chest_style;
    }
    let flag15 = if remix {
        y < height - 400
    } else {
        y as f64 >= world_surface + super::chest_stock::SURFACE_BAND_PAD as f64
    };
    if flag15 {
        1
    } else {
        0
    }
}

/// `GetNextJungleChestItem` (`WorldGen.cs:10144-10171`): the jungle chests'
/// main item — the `JungleItemCount % 4` cycle over the living-wood family
/// {211, 212, 213, 964} with the two rare overrides (`Next(15) == 0` →
/// 2292, else `Next(20) == 0` → 3017), the counter advancing once per
/// item (`:10171`). The vanilla draw order is exact: the cycle pick is
/// branch-free, the `Next(15)` gate rolls first, the `Next(20)` gate only
/// rolls on its else. Drawn at the shrine-chest site per spot (S1-A-4 —
/// the C# calls it before `AddBuriedChest`, even for a failed place).
pub(crate) fn get_next_jungle_chest_item(cycle: &mut u32, rng: &mut super::Rng) -> u16 {
    let mut item = match *cycle % 4 {
        0 => 211,
        1 => 212,
        2 => 213,
        _ => 964,
    };
    if rng.range(0, 15) == 0 {
        item = 2292;
    } else if rng.range(0, 20) == 0 {
        item = 3017;
    }
    *cycle += 1;
    item
}

/// `JungleShrines` (`WorldGen.cs:16070-16226`), the faithful port (W4-c31
/// jungle residuals — replaces the shape-level hut): the `GenVars.jungleHut`
/// material shell, the dungeon-opposite-half origin search with the
/// `num4 > maxTilesX*10` retry valve, the 30-radius hive/temple proximity
/// veto, `structures.CanPlace(area, 1)`, the carved interior with the
/// hut-specific wall, the 100-try torch, the floor carve, the mud pillars,
/// the shrinking roof rows and the `JChestX/Y` publication. Returns the
/// chest spots (the `GenVars.JChestX/Y` slice). Draws on its own fresh
/// `pass_rng("Jungle Chests")` slot (the shape-level pass rode the shared
/// `srng`; the isolation is the recorded stream change).
///
/// Deviations: the hive/temple avoidance is the C#'s own 30-radius
/// tile/wall proximity veto. The `structure-map` stand-in is the shared
/// `GenVars.protected_structures` vec (passed in by the pipeline, which
/// carries the Shimmer 200×200 rect and the earlier passes' protected
/// rectangles, and receives the shrine rects via `AddProtectedStructure`
/// back into the same slice). The `tileSolid[137] = false` window (`:16223`,
/// restored at SmoothWorld `:16706`) rides `World::tile_solid_137`. The
/// sub-vanilla valve: when the y band `[(worldSurface+rockLayer)/2,
/// maxTilesY-400)` collapses (a 512-tall world), the C# `Next` would throw —
/// the port skips the pass.
pub(crate) fn pass_jungle_shrines(
    world: &mut World,
    dungeon_x: i32,
    world_surface: f64,
    rock_layer: f64,
    jungle_hut: u16,
    protected: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut super::Rng,
) -> Vec<(i32, i32)> {
    let mut chests = Vec::new();
    let width = world.width;
    let height = world.height;
    // The y band (`:16075`/`:16090`): `Next((int)(worldSurface + rockLayer)
    // / 2, maxTilesY - 400)`. The sub-vanilla valve — an empty band cannot
    // exist in-world (the C# throws; the port skips before any draw).
    let y_lo = ((world_surface + rock_layer) / 2.0) as i32;
    let y_hi = height - 400;
    if y_hi <= y_lo {
        return chests;
    }
    // The hut material → interior wall map (`:16119-16139`).
    let wall: u16 = match jungle_hut {
        119 => 23,
        120 => 24,
        158 => 42,
        175 => 45,
        45 => 10,
        _ => 0,
    };
    // The two initial draws (`:16074-16075`) - overwritten in the loop but
    // they consume the stream, so they are drawn to keep the schedule.
    let _ = rng.range(40, width - 40);
    let _ = rng.range(y_lo, y_hi);
    // The hut count (`:16076-16077`): `Next(7, 12) * maxTilesX / 4200.0`.
    let count = rng.range(7, 12) as f64 * (width as f64 / 4200.0);
    // The port's dungeon is fixed Right (`plan_spans`' `dungeon_x`, Decision
    // M5-BIOME #10), so `dungeonSide <= Left` is false and the `num +=
    // maxTilesX/2` offset never fires — the shrines sit in the left half
    // (the jungle's dungeon-opposite side). The branch is carried for the
    // shape; `dungeon_x > width/2` selects it.
    let dungeon_left = dungeon_x <= width / 2;
    let mut num4 = 0i32;
    let mut i = 0f64;
    while i < count {
        let mut flag = true;
        while flag {
            num4 += 1;
            let mut num = rng.range(40, width / 2 - 40);
            if dungeon_left {
                num += width / 2;
            }
            let num2 = rng.range(y_lo, y_hi);
            let num5 = rng.range(2, 4);
            let num6 = rng.range(2, 4);
            // `Rectangle area = (num - num5 - 1, num2 - num6 - 1, num5 + 1,
            // num6 + 1)` (`:16093`) — the C#'s own (small) CanPlace rect.
            let area = (num - num5 - 1, num2 - num6 - 1, num5 + 1, num6 + 1);
            if world
                .tile(num, num2)
                .is_some_and(|t| t.active() && t.kind == TILE_JUNGLE_GRASS)
            {
                flag = false;
                // The 30-radius proximity veto (`:16096-16111`): stride-3
                // scan for hive/temple/shrine tiles (225/229/226/119/120)
                // and the hive/temple walls (86/87).
                let num7 = 30;
                let mut j = num - num7;
                while j < num + num7 {
                    let mut k = num2 - num7;
                    while k < num2 + num7 {
                        if let Some(t) = world.tile(j, k) {
                            if t.active()
                                && matches!(t.kind, 225 | 229 | 226 | 119 | 120)
                            {
                                flag = true;
                            }
                            if t.wall == 86 || t.wall == 87 {
                                flag = true;
                            }
                        }
                        k += 3;
                    }
                    j += 3;
                }
                if !can_place_padded(world, area, 1, protected.as_slice()) {
                    flag = true;
                }
            }
            if !flag {
                // The brick shell (`:16140-16149`): active, jungleHut,
                // liquid 0, lava off.
                for l in (num - num5 - 1)..=(num + num5 + 1) {
                    for m in (num2 - num6 - 1)..=(num2 + num6 + 1) {
                        if let Some(t) = world.tile_mut(l, m) {
                            t.flags |= FLAG_ACTIVE;
                            t.kind = jungle_hut;
                            t.liquid = 0;
                            t.flags &= !crate::tile::FLAG_LIQUID_LAVA;
                        }
                    }
                }
                // The carved interior (`:16150-16157`): inactive, hut wall.
                for n in (num - num5)..=(num + num5) {
                    for m in (num2 - num6)..=(num2 + num6) {
                        if let Some(t) = world.tile_mut(n, m) {
                            t.flags &= !FLAG_ACTIVE;
                            t.wall = wall;
                        }
                    }
                }
                // The torch (`:16158-16170`): 100 tries, `PlaceTile(4,
                // style 3)`; the first active-4 cell ends the loop.
                let mut placed_torch = false;
                let mut tries = 0;
                while !placed_torch && tries < 100 {
                    tries += 1;
                    let tx = rng.range(num - num5, num + num5 + 1);
                    let ty = rng.range(num2 - num6, num2 + num6 - 2);
                    if crate::edit::place_torch(world, tx, ty, 3) {
                        placed_torch = true;
                    }
                }
                // The floor carve (`:16171-16184`): the bottom three rows
                // inactive (the C# runs two overlapping sweeps; the second
                // is a subset — one sweep over the union is identical).
                for l in (num - num5 - 1)..=(num + num5 + 1) {
                    for m in (num2 + num6 - 2)..=(num2 + num6) {
                        if let Some(t) = world.tile_mut(l, m) {
                            t.flags &= !FLAG_ACTIVE;
                        }
                    }
                }
                // The mud pillars (`:16185-16196`): up to 4 mud cells below
                // the floor per column, stopping at the first active cell.
                for l in (num - num5 - 1)..=(num + num5 + 1) {
                    let mut m = num2 + num6 + 2;
                    let mut fill = 4;
                    while fill > 0 && m < height {
                        if world.tile(l, m).is_some_and(|t| t.active()) {
                            break;
                        }
                        if let Some(t) = world.tile_mut(l, m) {
                            t.flags |= FLAG_ACTIVE;
                            t.kind = TILE_MUD;
                        }
                        m += 1;
                        fill -= 1;
                    }
                }
                // The shrinking roof rows (`:16197-16208`).
                let mut half = num5 - rng.range(1, 3);
                let mut row = num2 - num6 - 2;
                while half > -1 {
                    for l in (num - half - 1)..=(num + half + 1) {
                        if let Some(t) = world.tile_mut(l, row) {
                            t.flags |= FLAG_ACTIVE;
                            t.kind = jungle_hut;
                        }
                    }
                    half -= rng.range(1, 3);
                    row -= 1;
                }
                // `JChestX/Y[numJChests] = (num, num2)` + the protected
                // rect (`:16209-16212`); `num4 = 0` resets the retry valve.
                chests.push((num, num2));
                protected.push(area);
                num4 = 0;
            } else if num4 > width * 10 {
                // The retry valve (`:16215-16220`): `i++`, reset, break.
                i += 1.0;
                num4 = 0;
                break;
            }
        }
        i += 1.0;
    }
    // `:16223`: the JungleShrines tail opens the dart-trap non-solid window
    // (restored by SmoothWorld `:16706`).
    world.tile_solid_137 = false;
    chests
}

/// `StructureMap.CanPlace(area, padding)` (`StructureMap.cs:24-52`): the
/// bounds gate on the ORIGINAL area, then the protected-rect intersection
/// and the active-tile validity scan over the area inflated by `padding`
/// (`TileID.Sets.GeneralPlacementTiles`). `protected` is the shared
/// `GenVars.protected_structures` structure-map stand-in (the Shimmer rect,
/// earlier passes' rects and the shrine rects registered so far).
fn can_place_padded(
    world: &World,
    area: (i32, i32, i32, i32),
    padding: i32,
    protected: &[(i32, i32, i32, i32)],
) -> bool {
    let (ax, ay, aw, ah) = area;
    if ax < 0 || ay < 0 || ax + aw > world.width - 1 || ay + ah > world.height - 1 {
        return false;
    }
    let (rx, ry, rw, rh) = (ax - padding, ay - padding, aw + padding * 2, ah + padding * 2);
    for &(px, py, pw, ph) in protected {
        if rx < px + pw && rx + rw > px && ry < py + ph && ry + rh > py {
            return false;
        }
    }
    for x in rx..rx + rw {
        for y in ry..ry + rh {
            if world
                .tile(x, y)
                .is_some_and(|t| t.active() && !crate::tiledata::SET_GENERAL_PLACEMENT_TILES.has(t.kind))
            {
                return false;
            }
        }
    }
    true
}

/// `ChestsInJungleShrines` (`WorldGen.cs:17322-17356`): only the shrine
/// spots take chests, through the faithful `AddBuriedChest` floor scan plus
/// the C# carve-and-retry fallback. The cave/buried chests are the separate
/// `UndergroundHousesAndBuriedChests` pass (`:17070+`, ported by
/// `mini_biomes::pass_cave_houses`); this pass places nothing else. S1-A-4:
/// per spot it draws the jungle item (`GetNextJungleChestItem`,
/// `:10144-10171`) and the `Next(2)` x-jitter (`:17332`).
pub(crate) fn pass_chests(
    world: &mut World,
    shrine_spots: &[(i32, i32)],
    jungle_cycle: &mut u32,
    rng: &mut super::Rng,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> u32 {
    let mut placed = 0u32;
    for (x, y) in shrine_spots {
        // `:17331-17332` — the item draw and the `Next(2)` jitter ride the
        // stream per attempted spot, before the placement.
        let main = get_next_jungle_chest_item(jungle_cycle, rng);
        let jitter = rng.range(0, 2);
        let style = 10; // `chestStyle: 10` (`:17332`) — the jungle chest.
        // `:17332`: `AddBuriedChest(JChestX[i] + Next(2), JChestY[i], …)` —
        // the faithful floor scan, not the raw 2×2 writer.
        if add_buried_chest(
            world,
            *x + jitter,
            *y,
            main,
            false,
            style,
            false,
            false,
            true,
            stock.as_deref_mut(),
            rng,
        ) {
            placed += 1;
        } else {
            // `:17334-17340`: `KillTile(j, k)` over the pocket — the shared
            // generation-time strip (`WorldGen.cs:64514-64519` +
            // `:64546-64547`: active(false), frames -1, halfBrick/paint/
            // coating/frameNumber cleared, then `type = 0; inActive(false)`).
            for px in (*x - 1)..=(*x + 1) {
                for py in *y..=(*y + 2) {
                    super::dungeon_room_content::kill_tile_gen(world, px, py);
                }
            }
            for px in (*x - 1)..=(*x + 1) {
                for py in *y..=(*y + 3) {
                    if let Some(t) = world.tile_mut(px, py) {
                        t.set_slope(0);
                        t.flags &= !FLAG_HALF_BRICK;
                    }
                }
            }
            if add_buried_chest(
                world,
                *x,
                *y,
                main,
                false,
                style,
                false,
                false,
                true,
                stock.as_deref_mut(),
                rng,
            ) {
                placed += 1;
            }
        }
    }
    placed
}

/// `WorldGen.DemonAndCrimsonAltars`'s middle-10 % exclusion (`WorldGen.cs:15859`):
/// `(double)num2 > (double)Main.maxTilesX * 0.45 && (double)num2 <
/// (double)Main.maxTilesX * 0.55`. Compared in f64 exactly — the old
/// truncated `(width as f64 * 0.55) as i32` dropped the boundary column
/// (at width 6400 the upper threshold is 3520.0000000000005, so x == 3520 is
/// still in-band).
fn altar_in_mid_band(width: i32, x: i32) -> bool {
    let w = width as f64;
    (x as f64) > w * 0.45 && (x as f64) < w * 0.55
}

/// `DemonAndCrimsonAltars` count (`WorldGen.cs:15844-15852`):
/// `(int)(maxTilesX * maxTilesY * 3.3E-06)`, remix `*= 3`, then
/// dualDungeons `/= 2` in that order.
fn altar_count(width: i32, height: i32, remix: bool, dual: bool) -> i32 {
    let mut count = ((width as f64 * height as f64) * 3.3e-6) as i32;
    // `:15845-15848`: remix triples the count.
    if remix {
        count *= 3;
    }
    // `:15849-15852`: dualDungeons halves it after the remix triple.
    if dual {
        count /= 2;
    }
    count
}

/// `DemonAndCrimsonAltars` (`WorldGen.cs:15836-15897`): the count
/// `tiles × 3.3e-6` (`×3` on remix, `/2` on `dualDungeons`), the 3×2 altar 26
/// placed in the cavern band, skipping the middle 10 % of the world, the
/// ocean bands (`oceanDepths`), the shimmer safety radius and the
/// dual-dungeon inner potential bounds (`InAnyPotentialDungeonBounds`,
/// `inner: true`); the style rides the evil flavour in the X stride
/// (`Place3x2`'s `frameX = 54 · style`), with the drunk half split over
/// `crimson_left`. The remix y band `Next(100, height·0.9)` is reproduced.
/// The `Place3x2` body/floor anchor and the 26 boulder-under veto are the
/// C#'s (`:52616-52659`); the pass head's `tileSolid[484] = false` (`:15842`)
/// is carried by that same `Sets.Boulders` veto.
pub(crate) fn pass_altars(
    world: &mut World,
    crimson: bool,
    crimson_left: bool,
    shimmer_position: Option<(i32, i32)>,
    rng: &mut super::Rng,
) -> u32 {
    let remix = world.seeds.contains(SeedFlags::REMIX);
    let dual = world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS);
    let drunk = world.seeds.contains(SeedFlags::DRUNK);
    let count = altar_count(world.width, world.height, remix, dual);
    let mut placed = 0u32;
    // `:15858`: `Next(281, maxTilesX - 3 - 280)` — the 281-tile ocean
    // margins; the tiny worlds collapse to the inner band without them.
    let x_lo = 281.min(world.width / 4);
    let x_hi = (world.width - 3 - 280).max(x_lo + 1);
    let keep_mid_band = world.width > 1200;
    let y_lo = ((world.world_surface * 2.0 + world.rock_layer) / 3.0) as i32;
    let y_hi = ((world.rock_layer + (world.height - 350) as f64 * 2.0) / 3.0) as i32;
    if y_hi <= y_lo {
        return placed;
    }
    // `:15868`: `oceanDepths(num2, num3)` (`WorldGen.cs:10989-11000`, the
    // `oceanLevel` `:4351`; `:10960-10987` is `BiomeTileCheck`), the shimmer safety radius, and the dualDungeons
    // inner potential-bounds arm (`InAnyPotentialDungeonBounds(num2, num3, 0,
    // inner: true)` — the outer rect shrunk by `innerBuffer` 10,
    // `DungeonUtils.cs:2113-2133`).
    let ocean_level = (world.world_surface + world.rock_layer) / 2.0 + 40.0;
    let shimmer = shimmer_position.unwrap_or((0, 0));
    // Sub-vanilla guard: the beach predicate can only re-roll when inland
    // columns exist (`pass_piles` `inland` precedent).
    let inland = world.width > 2 * super::ocean::ZONE_MARGIN;
    for _ in 0..count {
        // `:15856`: the C# retries each altar up to 10 000 spots.
        for _ in 0..10000 {
            let mut x = rng.range(x_lo, x_hi);
            // `:15859-15862`: the middle 10 % band is excluded (`(double)num2 >
            // (double)Main.maxTilesX * 0.45 && (double)num2 < Main.maxTilesX * 0.55`).
            while keep_mid_band && altar_in_mid_band(world.width, x) {
                x = rng.range(x_lo, x_hi);
            }
            let mut y = rng.range(y_lo, y_hi);
            if remix {
                // `:15864-15867`: the remix y band.
                y = rng.range(100, ((world.height as f64) * 0.9) as i32);
            }
            // `:15868-15880`: the re-roll off the beach/shimmer band and the
            // dualDungeons inner bounds.
            while altar_needs_reroll(world, x, y, inland, ocean_level, shimmer, dual) {
                x = rng.range(x_lo, x_hi);
                while keep_mid_band && altar_in_mid_band(world.width, x) {
                    x = rng.range(x_lo, x_hi);
                }
                y = rng.range(y_lo, y_hi);
                if remix {
                    y = rng.range(100, ((world.height as f64) * 0.9) as i32);
                }
            }
            // `:15881-15885`: the evil style, with the drunk half split.
            let style = if drunk {
                if crimson_left {
                    if x < world.width / 2 { 1 } else { 0 }
                } else if x >= world.width / 2 {
                    1
                } else {
                    0
                }
            } else if crimson {
                1
            } else {
                0
            };
            // `:15886-15893`: the nearby veto (`IsTileNearby(..., 26, 3)`)
            // skips `Place3x2`; the retry is abandoned only when the centre
            // tile is already an altar 26 (`if (Main.tile[num2, num3].type ==
            // 26) break;`).
            if trap_is_tile_nearby(world, x, y, TILE_ALTAR, 3) {
                if world.tile(x, y).is_some_and(|t| t.kind == TILE_ALTAR) {
                    break;
                }
                continue;
            }
            // `Place3x2` (`:52604`): the anchor is the CENTRE of the 3×2,
            // so the body is `x-1..=x+1 × y-1..=y` and the floor row is
            // `y+1` (`:52616`/`:52621-52623`). Every body cell must be
            // clear of active tiles — the C# refuses to overwrite the cave
            // wall (`:52630-52633`).
            let body_clear = (-1..=1).all(|dx| {
                (-1..=0).all(|dy| !world.tile(x + dx, y + dy).is_some_and(|t| t.active()))
            });
            if !body_clear {
                continue;
            }
            // `:52648-52659`: `InvalidTileForPilesOrSpeleothems` does not
            // apply to 26, the `Sets.Boulders` boulder-under veto (`:52652`)
            // does, and then `SolidTile2` under EACH floor column. The
            // altar pass head's `tileSolid[484] = false` (`:15842`) is
            // carried by the boulder veto (484 is in `Sets.Boulders`).
            let floor_ok = (-1..=1).all(|dx| {
                world.tile(x + dx, y + 1).is_some_and(|t| {
                    !TRAP_BOULDERS.contains(&t.kind) && trap_solid2(world, x + dx, y + 1)
                })
            });
            if !floor_ok {
                continue;
            }
            for (dx, dy) in [(-1i32, -1i32), (0, -1), (1, -1), (-1, 0), (0, 0), (1, 0)] {
                let i = world.index(x + dx, y + dy);
                let t = &mut world.tiles[i];
                t.kind = TILE_ALTAR;
                // `:52692`: the style lives in the X stride (`54 · style`);
                // `frameY` is the row stride alone (`:52722`).
                t.frame_x = ((dx + 1) * 18 + style * 54) as i16;
                t.frame_y = ((dy + 1) * 18) as i16;
                t.flags |= FLAG_ACTIVE;
            }
            placed += 1;
            break;
        }
    }
    placed
}

/// `Vector2D.Distance` (`ReLogic/Vector2D.cs`) — the plain Euclidean
/// distance the altar shimmer veto compares against the safety radius.
fn distance(a: (i32, i32), b: (i32, i32)) -> f64 {
    let dx = (a.0 - b.0) as f64;
    let dy = (a.1 - b.1) as f64;
    (dx * dx + dy * dy).sqrt()
}

/// The `:15868` re-roll predicate: `oceanDepths || shimmerDistance ||
/// (dualDungeons && InAnyPotentialDungeonBounds(..., inner: true))`. The port's
/// sub-vanilla `inland` guard only gates the beach arm.
fn altar_needs_reroll(
    world: &World,
    x: i32,
    y: i32,
    inland: bool,
    ocean_level: f64,
    shimmer: (i32, i32),
    dual: bool,
) -> bool {
    (inland
        && (super::traps::ocean_depths_trap(world, x, y, ocean_level)
            || distance((x, y), shimmer) < super::shimmer::SHIMMER_SAFETY_DISTANCE))
        || (dual && in_any_inner_potential_dungeon_bounds(world, x, y, 0))
}

/// `DungeonUtils.CreatePotentialDungeonBounds` (`DungeonUtils.cs:2113-2133`)
/// rect for one dungeon side, as the half-open `(left, top, right, bottom)`.
/// `buffer` is the `innerBuffer` (0 for the outer bounds, 10 for the inner);
/// `left_dungeon` picks the Left or Right band, and the top band switches to
/// `worldSurfaceHigh` when the entrance is underground (`drunkWorld` or
/// `noSurface`, `SpecialSeedFeatures.cs:65-75`). The clamp/hitbox bump lives
/// in `DungeonBounds` (`DungeonBounds.cs:53-98/:310-322`).
fn potential_dungeon_bounds_with_buffer(
    world: &World,
    buffer: i32,
    left_dungeon: bool,
) -> (i32, i32, i32, i32) {
    // `DungeonUtils.cs:2117`: `DungeonEntranceIsUnderground` (`drunkWorld` or
    // `SecretSeed.noSurface`, `SpecialSeedFeatures.cs:65-75`) switches the top
    // band from `worldSurface` to `GenVars.worldSurfaceHigh`; the bottom uses
    // `UnderworldLayer = height - 200`. Both sides come from
    // `super::dungeon_genvars::create_potential_dungeon_bounds`
    // (`DungeonUtils.cs:2113-2133`).
    let underground = world.seeds.contains(SeedFlags::DRUNK)
        || world.micro_seeds.contains(MicroSeedFlags::NO_SURFACE);
    let (inner, outer) = super::dungeon_genvars::create_potential_dungeon_bounds(
        world.width,
        world.height,
        world.world_surface,
        world.surface_high,
        world.height - 200,
        left_dungeon,
        underground,
    );
    let b = if buffer == 0 { outer } else { inner };
    (b.left(), b.top(), b.right(), b.bottom())
}

#[cfg(test)]
fn potential_dungeon_bounds(world: &World) -> (i32, i32, i32, i32) {
    potential_dungeon_bounds_with_buffer(world, 0, world.dungeon_x <= world.width / 2)
}

/// The `inner` potential bounds (`CreatePotentialDungeonBounds`'s default
/// `innerBuffer = 10`, `DungeonUtils.cs:2113/2131-2132`).
#[cfg(test)]
fn potential_dungeon_bounds_inner(world: &World) -> (i32, i32, i32, i32) {
    potential_dungeon_bounds_with_buffer(world, 10, world.dungeon_x <= world.width / 2)
}

/// `DungeonUtils.InAnyPotentialDungeonBounds(x, y, fluff)`
/// (`DungeonUtils.cs:2135-2154`): the point against every dungeon's outer
/// potential-bounds rect inflated by `fluff`.
fn in_any_potential_dungeon_bounds(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    in_any_potential_dungeon_bounds_for(world, x, y, fluff, false)
}

/// `DungeonUtils.InAnyPotentialDungeonBounds(x, y, fluff, inner: true)`
/// (`DungeonUtils.cs:2141-2154`) — the point against every dungeon's inner
/// potential bounds (the outer rect shrunk by `innerBuffer` 10,
/// `DungeonUtils.cs:2131-2132`), inflated by `fluff`.
fn in_any_inner_potential_dungeon_bounds(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    in_any_potential_dungeon_bounds_for(world, x, y, fluff, true)
}

/// Shared body of `InAnyPotentialDungeonBounds` (`DungeonUtils.cs:2141-2154`):
/// C# loops over every `GenVars.dungeonGenVars` entry — both Left and Right on
/// dualDungeons (`WorldGen.cs:11483-11486`), the world's own dungeon side
/// otherwise (`dungeon_x <= width / 2`), testing each rect's outer or inner
/// hitbox inflated by `fluff` (`contains_with_fluff`).
fn in_any_potential_dungeon_bounds_for(
    world: &World,
    x: i32,
    y: i32,
    fluff: i32,
    inner: bool,
) -> bool {
    let dual = world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS);
    let side = world.dungeon_x <= world.width / 2;
    let sides = if dual { [true, false] } else { [side, side] };
    sides[..if dual { 2 } else { 1 }].iter().any(|&left_dungeon| {
        let (l, t, r, b) = potential_dungeon_bounds_with_buffer(
            world,
            if inner { 10 } else { 0 },
            left_dungeon,
        );
        x >= l - fluff && x < r + fluff && y >= t - fluff && y < b + fluff
    })
}

/// `Pyramids` (`GenPassNameID.Pyramids`, `WorldGen.cs:15437-15546`): the
/// `numPyr` loop over the Dunes (`:11564-11579`) / Ocean Sand (`:11659-11664`)
/// published anchors (`:15450-15501`) — the >300/<width-300 gate
/// (`:15461`), the two-clause dungeon-side 15 % exclusion against
/// `generatingDungeonPositionX` (the dungeon's final generating column, a
/// Left dungeon rejects `num < genX + width·0.15`, a Right dungeon rejects
/// `num > genX - width·0.15`), the
/// sand-column descent (`:15463-15465`), the surface-line + sand gate
/// (`:15466`), the nearest-slot 220 spacing (`:15468-15482`; the drunk
/// seed halves it — the port carries that flag) and the `j--` before the
/// `Pyramid` call (`:15484`) plus the dualDungeons bounds shift/skip
/// (`:15485-15496`). The
/// `surfaceIsDesert`/`errorWorld` extra-pyramid loops (`:15502-15544`) and
/// the tenth-anniversary pre-loop (`:15444-15449`) run here too: the
/// `Next(5, 8) * width/4200` count, the `0.47..0.53` re-rolls, the
/// `FindLowestCloud` descent (`micro_surface.rs`) and the
/// `UndergroundDesertLocation` rect / `shimmerPosition` arguments. The
/// Skyblock gate rides `opts`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pass_pyramids(
    world: &mut World,
    pyr_x: &[i32],
    pyr_y: &[i32],
    num_pyr: i32,
    // The dungeon's `generatingDungeonPositionX` (its final generating
    // column from the Dungeon pass, not the Reset `dungeonLocation`).
    dungeon_x: i32,
    // `GenVars.CurrentDungeonGenVars.dungeonSide == DungeonSide.Left`.
    dungeon_side_left: bool,
    drunk: bool,
    underground_desert: Option<super::desert::Rect>,
    shimmer_position: Option<(i32, i32)>,
    rng: &mut super::Rng,
    stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> u32 {
    let mut stock = stock;
    let mut placed = 0u32;
    let tenth = world
        .seeds
        .contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
    let dual = world
        .micro_seeds
        .contains(MicroSeedFlags::DUAL_DUNGEONS);
    let surface_is_desert = world
        .micro_seeds
        .contains(MicroSeedFlags::SURFACE_IS_DESERT);
    let error_world = world.micro_seeds.contains(MicroSeedFlags::ERROR_WORLD);
    let no_surface = world.micro_seeds.contains(MicroSeedFlags::NO_SURFACE);
    // `Rectangle.Contains` (`WorldGen.cs:15461`'s tenth-anniversary clause).
    let desert_contains = |x: i32, y: i32| {
        underground_desert.is_some_and(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h)
    };
    // `:15444-15449`: the tenth-anniversary centre pyramid, skipped under
    // `dualDungeons`.
    if tenth && !dual {
        if let Some(rect) = underground_desert {
            let x = rect.center_x();
            let j = rect.top() - 10;
            if pyramid(world, x, j, 75, 125, false, rng, stock.as_deref_mut()) {
                placed += 1;
            }
        }
    }
    // `:15450-15501`: the anchor loop.
    for i in 0..num_pyr as usize {
        let num = pyr_x[i];
        let mut j = pyr_y[i];
        let pyramid_min_depth = 75;
        let mut num2 = 125;
        // `:15461`: the margin + dungeon-side gate. The C# reads
        // `CurrentDungeonGenVars.generatingDungeonPositionX` and branches on
        // `dungeonSide`: a Left dungeon requires
        // `num >= genX + maxTilesX·0.15`, a Right dungeon `num <= genX -
        // maxTilesX·0.15`. The tail clause is the tenth-anniversary
        // underground-desert exclusion.
        let dungeon_gate = if dungeon_side_left {
            !((num as f64) < (dungeon_x as f64) + (world.width as f64) * 0.15)
        } else {
            !((num as f64) > (dungeon_x as f64) - (world.width as f64) * 0.15)
        };
        if !(num > 300
            && num < world.width - 300
            && dungeon_gate
            && (!tenth || dual || !desert_contains(num, j)))
        {
            continue;
        }
        // `:15463-15465`: the sand-column descent.
        while !world.tile(num, j).is_some_and(|t| t.active()) && (j as f64) < world.world_surface {
            j += 1;
        }
        // `:15466`: the surface-line + sand gate.
        if (j as f64) >= world.world_surface
            || !world
                .tile(num, j)
                .is_some_and(|t| t.kind == super::TILE_SAND)
        {
            continue;
        }
        // `:15468-15482`: the nearest earlier slot, the 220 spacing.
        let mut num3 = world.width;
        for k in 0..i {
            let num4 = (num - pyr_x[k]).abs();
            if num4 < num3 {
                num3 = num4;
            }
        }
        let mut num5 = 220;
        if drunk {
            num5 /= 2;
        }
        if num3 >= num5 {
            // `:15484`: the one-row lift before the call.
            j -= 1;
            // `:15485-15496`: on the dualDungeons seed a probe that hits the
            // potential dungeon bounds lifts the start 50 tiles and shortens
            // the depth to 100; a probe that still hits skips this anchor.
            if dual {
                if in_any_potential_dungeon_bounds(world, num, j + num2, 5) {
                    j -= 50;
                    num2 = 100;
                }
                if in_any_potential_dungeon_bounds(world, num, j + num2, 5) {
                    continue;
                }
            }
            // `:15456-15460`: the `dualDungeons` seed's chamber-only arm.
            let no_tunnel = dual;
            if pyramid(
                world,
                num,
                j,
                pyramid_min_depth,
                num2,
                no_tunnel,
                rng,
                stock.as_deref_mut(),
            ) {
                placed += 1;
            }
        }
    }
    // `:15502-15523`: the `surfaceIsDesert` extra pyramids — count
    // `Next(5, 8) * maxTilesX/4200`, anchor `Next(300, w-300)` with the
    // `0.47..0.53` width re-roll, the sand-column descent from
    // `FindLowestCloud`, then a full `Pyramid(num7, n)`.
    if surface_is_desert {
        let count = rng.range(5, 8) * (world.width / 4200);
        for _ in 0..count {
            let mut num7 = rng.range(300, world.width - 300);
            while (num7 as f64) > world.width as f64 * 0.47
                && (num7 as f64) < world.width as f64 * 0.53
            {
                num7 = rng.range(300, world.width - 300);
            }
            let mut n = super::micro_surface::find_lowest_cloud(world, no_surface);
            while !world.tile(num7, n).is_some_and(|t| t.active())
                && (n as f64) < world.world_surface
                && n + 1 < world.height
            {
                n += 1;
            }
            if (n as f64) < world.world_surface
                && world
                    .tile(num7, n)
                    .is_some_and(|t| t.kind == super::TILE_SAND)
            {
                n -= 1;
                if pyramid(world, num7, n, 75, 125, false, rng, stock.as_deref_mut()) {
                    placed += 1;
                }
            }
        }
    }
    // `:15524-15544`: the `errorWorld` extra pyramids — the same count scaled
    // by `errorWorldAdjustment(1.0)`, `(x, y)` with the `0.47..0.53` and
    // 300-px-shimmer re-rolls, then the `y++`-to-solid / `y--` ladder and a
    // full `Pyramid(num10, num11)`.
    if error_world {
        let mut count = rng.range(5, 8) * (world.width / 4200);
        count /= super::seed_tails::error_world_adjustment(1.0, world.micro_seeds);
        let rock_layer = world.rock_layer as i32;
        // C# `GenVars.shimmerPosition` resets to `Vector2D.Zero` (`:6987`), so
        // a missing position is `(0, 0)` — no `i32::MIN` sentinel (the
        // subtraction below runs in f64 and cannot overflow).
        let (sx, sy) = shimmer_position.unwrap_or((0, 0));
        for _ in 0..count {
            let mut num10 = rng.range(300, world.width - 300);
            let mut num11 = rng.range(
                super::micro_surface::find_lowest_cloud(world, no_surface),
                rock_layer,
            );
            while ((num10 as f64) > world.width as f64 * 0.47
                && (num10 as f64) < world.width as f64 * 0.53)
                || (((num10 as f64 - sx as f64).powi(2)
                    + (num11 as f64 - sy as f64).powi(2))
                .sqrt()
                    < 300.0)
            {
                num10 = rng.range(300, world.width - 300);
                num11 = rng.range(
                    super::micro_surface::find_lowest_cloud(world, no_surface),
                    rock_layer,
                );
            }
            while !world.tile(num10, num11).is_some_and(|t| t.active())
                && num11 + 1 < world.height
            {
                num11 += 1;
            }
            num11 -= 1;
            if pyramid(world, num10, num11, 75, 125, false, rng, stock.as_deref_mut()) {
                placed += 1;
            }
        }
    }
    placed
}

/// `WorldGen.Pyramid` (`WorldGen.cs:27947-28252`): the faithful structure —
/// the 151 sandstone-brick hull, the wall-34 3×3 interior sweep, the
/// entrance shaft, the zig-zag tunnel with the single chamber (the Pharaoh
/// double-roll chest style 1 — the tenthAnniversary 0→1 arm included, the
/// 185 small piles, the four 91 banners, the 28 pot row) and the
/// post-chamber surface tunnel. `no_tunnel` is the `dualDungeons` seed's
/// chamber-only arm (`WorldGen.cs:15456-15460` → `:28087-28090`/`:28190`);
/// the classic path always digs the surface tunnel. The `SquareWallFrame`/
/// `SquareTileFrame` calls ride the port's framing convention (worldgen
/// writes walls/tiles only — the `desert_entrances.rs` precedent).
/// Out-of-world cells skip (the C# would throw; the pass's 300-tile margins
/// keep x inside, the deep surface tunnel can outrun a small world's height).
#[allow(clippy::too_many_arguments)]
fn pyramid(
    world: &mut World,
    i: i32,
    j: i32,
    pyramid_min_depth: i32,
    pyramid_max_depth: i32,
    no_tunnel: bool,
    rng: &mut super::Rng,
    stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> bool {
    let mut stock = stock;
    // `:27951`: the already-a-pyramid guard (the wall-151 disjunct is
    // the C#'s own — verbatim).
    if world
        .tile(i, j)
        .is_some_and(|t| t.active() && (t.kind == TILE_PYRAMID_BRICK || t.wall == 151))
    {
        return false;
    }
    let dual = world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS);
    // `:27955-27958`: the dual-dungeon potential-bounds veto.
    if dual && in_any_potential_dungeon_bounds(world, i, j + pyramid_max_depth, 5) {
        return false;
    }
    // `:27959-27988`: the seed-flavour placement vets. `surfaceIsDesert`/
    // `errorWorld` add the 151/203/25 sweep; all three seeds add 41/43/44.
    let desert = world.micro_seeds.contains(MicroSeedFlags::SURFACE_IS_DESERT);
    let error = world.micro_seeds.contains(MicroSeedFlags::ERROR_WORLD);
    if desert || error || dual {
        if desert || error {
            if trap_is_tile_nearby(world, i, j, 151, 100)
                || trap_is_tile_nearby(world, i, j, 203, 100)
                || trap_is_tile_nearby(world, i, j, 25, 100)
            {
                return false;
            }
        }
        if trap_is_tile_nearby(world, i, j, 41, 100)
            || trap_is_tile_nearby(world, i, j, 43, 100)
            || trap_is_tile_nearby(world, i, j, 44, 100)
        {
            return false;
        }
    }
    // `:27989-27992`: the apex jitter, the shaft offset, the depth roll.
    let num2 = j - rng.range(0, 7);
    let num3 = rng.range(9, 13);
    let mut num4 = 1;
    let num5 = j + rng.range(pyramid_min_depth, pyramid_max_depth);
    // `:27993-28003`: the stepped hull.
    for k in num2..num5 {
        for l in (i - num4)..(i + num4 - 1) {
            if let Some(t) = world.tile_mut(l, k) {
                t.kind = TILE_PYRAMID_BRICK;
                t.flags |= FLAG_ACTIVE;
                t.flags &= !crate::tile::FLAG_HALF_BRICK;
                t.set_slope(0);
            }
        }
        num4 += 1;
    }
    // `:28004-28025`: the wall-34 sweep — a cell takes the wall only when
    // its whole 3×3 neighbourhood is active hull brick.
    for m in (i - num4 - 5)..=(i + num4 + 5) {
        for n in (j - 1)..=(num5 + 1) {
            let mut full = true;
            for n6 in (m - 1)..=(m + 1) {
                for n7 in (n - 1)..=(n + 1) {
                    if !world
                        .tile(n6, n7)
                        .is_some_and(|t| t.active() && t.kind == TILE_PYRAMID_BRICK)
                    {
                        full = false;
                    }
                }
            }
            if full {
                if let Some(t) = world.tile_mut(m, n) {
                    t.wall = WALL_PYRAMID_BRICK;
                }
            }
        }
    }
    // `:28026-28035`: the entrance shaft's side, offset, height, budget.
    let mut num8 = 1;
    if rng.range(0, 2) == 0 {
        num8 = -1;
    }
    let mut num9 = i - num3 * num8;
    let mut num10 = j + num3;
    let num11 = rng.range(5, 8);
    let mut num12 = rng.range(20, 30);
    // `:28036-28063`: the shaft carve — dig down through the hull while the
    // column still bites brick, sand trailing above the dig.
    let mut digging = true;
    while digging {
        digging = false;
        let mut sand_above = false;
        for num13 in num10..=(num10 + num11) {
            let num14 = num9;
            if world
                .tile(num14, num13 - 1)
                .is_some_and(|t| t.active() && t.kind == super::TILE_SAND)
            {
                sand_above = true;
            }
            if world
                .tile(num14, num13)
                .is_some_and(|t| t.active() && t.kind == TILE_PYRAMID_BRICK)
            {
                if let Some(t) = world.tile_mut(num14, num13 + 1) {
                    t.wall = WALL_PYRAMID_BRICK;
                }
                if let Some(t) = world.tile_mut(num14 + num8, num13) {
                    t.wall = WALL_PYRAMID_BRICK;
                }
                if let Some(t) = world.tile_mut(num14, num13) {
                    t.flags &= !FLAG_ACTIVE;
                }
                digging = true;
            }
            if sand_above {
                if let Some(t) = world.tile_mut(num14, num13) {
                    t.kind = super::TILE_SAND;
                    t.flags |= FLAG_ACTIVE;
                    t.flags &= !crate::tile::FLAG_HALF_BRICK;
                    t.set_slope(0);
                }
            }
        }
        num9 -= num8;
    }
    // `:28064-28189`: the zig-zag tunnel with the chamber.
    num9 = i - num3 * num8;
    let mut first_turn = true;
    let mut chamber_done = false;
    let mut tunnelling = true;
    while tunnelling {
        for num15 in num10..=(num10 + num11) {
            if let Some(t) = world.tile_mut(num9, num15) {
                t.flags &= !FLAG_ACTIVE;
            }
        }
        num9 += num8;
        num10 += 1;
        num12 -= 1;
        if num10 >= num5 - num11 * 2 {
            num12 = 10;
        }
        if num12 <= 0 {
            let mut chamber_this_turn = false;
            if !first_turn && !chamber_done {
                // `:28087-28090`: the `noTunnel` seed arm sets the loop flag
                // false BEFORE the chamber carve — the chamber and its
                // furniture still build, the surface tunnel does not.
                if no_tunnel {
                    tunnelling = false;
                }
                chamber_done = true;
                chamber_this_turn = true;
                // `:28093-28122`: the chamber carve — the tapered ends.
                let num16 = rng.range(7, 13);
                let mut num17 = rng.range(23, 28);
                let num18 = num17;
                let num19 = num9;
                while num17 > 0 {
                    for num20 in (num10 - num16 + num11)..=(num10 + num11) {
                        let carve = if num17 == num18 || num17 == 1 {
                            num20 >= num10 - num16 + num11 + 2
                        } else if num17 == num18 - 1
                            || num17 == 2
                            || num17 == num18 - 2
                            || num17 == 3
                        {
                            num20 >= num10 - num16 + num11 + 1
                        } else {
                            true
                        };
                        if carve {
                            if let Some(t) = world.tile_mut(num9, num20) {
                                t.flags &= !FLAG_ACTIVE;
                            }
                        }
                    }
                    num17 -= 1;
                    num9 += num8;
                }
                // `:28123-28130`: the chamber's span.
                let num21 = num9 - num8;
                let (num22, num23) = if num21 > num19 {
                    (num19, num21)
                } else {
                    (num21, num19)
                };
                // `:28131-28151`: the Pharaoh double-roll; the
                // tenthAnniversary 0→1 arm excludes the mask (`:28136`).
                let mut roll = rng.range(0, 3);
                if roll == 0 {
                    roll = rng.range(0, 3);
                }
                if world.seeds.contains(SeedFlags::TENTH_ANNIVERSARY) && roll == 0 {
                    roll = 1;
                }
                let main = match roll {
                    0 => 848, // `Pharaoh'sMask`
                    1 => 857, // `SandstorminaBottle`
                    _ => 934, // `FlyingCarpet`
                };
                // `:28152`: `AddBuriedChest(…, notNearOtherChests: false,
                // 1, trySlope: false, 0)` — the shared placement half.
                add_buried_chest(
                    world,
                    (num22 + num23) / 2,
                    num10,
                    main,
                    false,
                    1,
                    false,
                    true,
                    true,
                    stock.as_deref_mut(),
                    rng,
                );
                // `:28153-28159`: the small piles (the x draw first, then
                // the style — the C# argument order).
                let num25 = rng.range(1, 10);
                for _ in 0..num25 {
                    let px = rng.range(num22, num23);
                    let style = rng.range(16, 19);
                    super::spider_gem_moss::place_small_pile(world, px, num10 + num11, style, 1);
                }
                // `:28160-28163`: the four banners — each `Next(4, 7)`
                // style draws at the call site even when the hang fails.
                for (bx, by) in [
                    (num22 + 2, num10 - num16 + num11 + 1),
                    (num22 + 3, num10 - num16 + num11),
                    (num23 - 2, num10 - num16 + num11 + 1),
                    (num23 - 3, num10 - num16 + num11),
                ] {
                    let style = rng.range(4, 7);
                    super::dungeon_features::place_banner(world, bx, by, TILE_BANNER, style);
                }
                // `:28164-28167`: the pot row.
                for num27 in num22..=num23 {
                    let style = rng.range(25, 28);
                    super::spider_gem_moss::place_pot(world, rng, num27, num10 + num11, style);
                }
            }
            // `:28169-28183`: the turn budgets.
            if first_turn {
                first_turn = false;
                num8 *= -1;
                num12 = rng.range(15, 20);
            } else if chamber_this_turn {
                num12 = rng.range(10, 15);
            } else {
                num8 *= -1;
                num12 = rng.range(20, 40);
            }
        }
        if num10 >= num5 - num11 {
            tunnelling = false;
        }
    }
    // `:28190-28193`: the `noTunnel` seed stops before the surface tunnel.
    if no_tunnel {
        return true;
    }
    // `:28194-28205`: the post-chamber surface tunnel — the brick-lined
    // crawl with the dungeon-wall veto, the two per-row jitter draws and
    // the air-break / hard-cap exits.
    let mut num28 = rng.range(100, 200);
    let mut num29 = rng.range(500, 800);
    let mut crawling = true;
    let num30 = num11;
    num12 = rng.range(10, 50);
    if num8 == 1 {
        num9 -= num30;
    }
    let num31 = rng.range(5, 10);
    while crawling {
        num28 -= 1;
        num29 -= 1;
        num12 -= 1;
        // `:28209`: the C# for-condition re-draws `Next(0, 2)` EVERY
        // iteration (the upper jitter is not a constant) — the while form
        // keeps that draw order exactly, including the final failing test.
        let mut num32 = num9 - num31 - rng.range(0, 2);
        while num32 <= num9 + num30 + num31 + rng.range(0, 2) {
            let num33 = num10;
            let dungeon_wall = world
                .tile(num32, num33)
                .is_some_and(|t| crate::scene::is_dungeon_wall(t.wall));
            if num32 >= num9 && num32 <= num9 + num30 {
                if let Some(t) = world.tile_mut(num32, num33) {
                    t.flags &= !FLAG_ACTIVE;
                }
            } else if !dungeon_wall {
                if let Some(t) = world.tile_mut(num32, num33) {
                    t.kind = TILE_PYRAMID_BRICK;
                    t.flags |= FLAG_ACTIVE;
                    t.flags &= !crate::tile::FLAG_HALF_BRICK;
                    t.set_slope(0);
                }
            }
            if num32 >= num9 - 1 && num32 <= num9 + 1 + num30 && !dungeon_wall {
                if let Some(t) = world.tile_mut(num32, num33) {
                    t.wall = WALL_PYRAMID_BRICK;
                }
            }
            num32 += 1;
        }
        num10 += 1;
        num9 += num8;
        // `:28230-28240`: the air-break — the crawl stops once a whole row
        // under the mouth is open.
        if num28 <= 0 {
            crawling = false;
            for num34 in (num9 + 1)..=(num9 + num30 - 1) {
                if world.tile(num34, num10).is_some_and(|t| t.active()) {
                    crawling = true;
                }
            }
        }
        if num12 < 0 {
            num12 = rng.range(10, 50);
            num8 *= -1;
        }
        if num29 <= 0 {
            crawling = false;
        }
    }
    true
}

/// `WorldGen.AddBuriedChest`'s placement half (`WorldGen.cs:36293-37984` +
/// the slope-restore tail `:37970-37981`), generalised from the temple's
/// private port (W4-c33): the downward floor scan with the shimmer/larva
/// rejections, the `trySlope` top-slope flatten (the style-17 ±30 chest
/// exclusion box) and the ±2 boulder/altar veto, then the 2×2 place one
/// row above the floor and the S1-A-4 stocking hook. The placement itself
/// draws no rng on the classic path — the loot rolls ride the hook on the
/// pass's stream. The early rejections return WITHOUT restoring the
/// flattened slopes (the C#'s own quirk — the restore only runs after a
/// failed `PlaceChest`). `ice_solid`/`spike_solid` carry the pass's
/// `Main.tileSolid[162]`/`[232]` window (the Pyramids slot: both solid;
/// the JungleShrines slot: 162 non-solid from `:17234-17237` until the
/// `:17535` restore, 232 solid; the Water Chests slot: 162 non-solid after
/// `Ice` `:16694`, 232 solid until the temple `:17708`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_buried_chest(
    world: &mut World,
    x: i32,
    y: i32,
    main_item: u16,
    not_near: bool,
    chest_style: i32,
    try_slope: bool,
    ice_solid: bool,
    spike_solid: bool,
    mut stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
    rng: &mut super::Rng,
) -> bool {
    for k in y..(world.height - 10) {
        // `:36320-36321`: the saved slopes reset every row (the C# declares
        // them inside the loop).
        let mut saved_left: i32 = -1;
        let mut saved_here: i32 = -1;
        // `:36322-36329`: the shimmer / larva rejections.
        if world
            .tile(x, k)
            .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Shimmer)
        {
            return false;
        }
        if world
            .tile(x, k)
            .is_some_and(|t| t.active() && t.kind == 231)
        {
            return false;
        }
        // `:36330-36360`: the trySlope flatten + the style-17 exclusion.
        // The gate reads the live `tileSolid` table — the caller's window
        // bits ride it (the Water Chests slot has 162 non-solid).
        if try_slope
            && world.tile(x, k).is_some_and(|t| {
                t.active()
                    && crate::tiledata::TILE_SOLID.has(t.kind)
                    && (t.kind != 162 || ice_solid)
                    && (t.kind != 232 || spike_solid)
                    && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
            })
        {
            if chest_style == 17 {
                for l in (x - 30)..=(x + 30) {
                    for m in (k - 30)..=(k + 30) {
                        if !super::temple::in_world(world, l, m, 5) {
                            return false;
                        }
                        if world
                            .tile(l, m)
                            .is_some_and(|t| t.active() && (t.kind == 21 || t.kind == 467))
                        {
                            return false;
                        }
                    }
                }
            }
            if world.tile(x - 1, k).is_some_and(|t| t.top_slope()) {
                saved_left = world.tile(x - 1, k).unwrap().slope() as i32;
                world.tile_mut(x - 1, k).unwrap().set_slope(0);
            }
            if world.tile(x, k).is_some_and(|t| t.top_slope()) {
                saved_here = world.tile(x, k).unwrap().slope() as i32;
                world.tile_mut(x, k).unwrap().set_slope(0);
            }
        }
        // `:36361-36364`: the remix centre-bottom band refuses the scan (the
        // temple's restored anchor — the buried chest never spawns in the
        // central deep band on a remix world). C# checks it AFTER the
        // trySlope flatten, so the flattened slopes stay flattened.
        if world.seeds.contains(SeedFlags::REMIX)
            && (x as f64) > world.width as f64 * 0.37
            && (x as f64) < world.width as f64 * 0.63
            && k > world.height - 250
        {
            return false;
        }
        // `:36365-36375`: the ±2 boulder/altar veto.
        for n in (x - 2)..=(x + 2) {
            for m in (k - 2)..=(k + 2) {
                if super::temple::in_world(world, n, m, 100)
                    && world.tile(n, m).is_some_and(|t| {
                        t.active()
                            && (crate::tiledata::SET_BOULDERS.has(t.kind)
                                || t.kind == 26
                                || t.kind == 237)
                    })
                {
                    return false;
                }
            }
        }
        // `:36376-36379`: the floor scan.
        if !solid_tile_window(world, x, k, ice_solid, spike_solid) {
            continue;
        }
        // `:36380-36622`: the resolved style / chest-kind dispatch. The
        // seed-conditioned arms run in C# order on the pass stream before
        // `PlaceChest`: the errorWorld shuffle (`:36402-36430`), the desert
        // (`:36439-36464`), notTheBees beach band (`:36465-36479`), ice
        // (`:36480-36504`), jungle (`:36505-36530`), hell style half
        // (`:36531-36541`), living-tree wall probe (`:36550-36557`), remix
        // evil swap (`:36592-36611`), 939 water override (`:36613-36616`)
        // and the noTraps gold→mahogany swap (`:36617-36621`).
        let remix = world.seeds.contains(SeedFlags::REMIX);
        let error_world = world.micro_seeds.contains(MicroSeedFlags::ERROR_WORLD);
        let no_traps = world.seeds.contains(SeedFlags::NO_TRAPS);
        let get_good = world.seeds.contains(SeedFlags::FOR_THE_WORTHY);
        let drunk = world.seeds.contains(SeedFlags::DRUNK);
        let anniversary = world.seeds.contains(SeedFlags::TENTH_ANNIVERSARY);
        let not_the_bees = world.seeds.contains(SeedFlags::NOT_THE_BEES);
        let dont_starve = world.seeds.contains(SeedFlags::DONT_STARVE);
        let world_surface = world.world_surface;
        let rock_layer = world.rock_layer;
        let mut style = resolved_chest_style(
            chest_style,
            main_item,
            k,
            world_surface,
            remix,
            world.height,
        );
        let mut chest_kind = TILE_CHEST;
        let mut main = main_item as i32;
        // `:36402-36430`: the errorWorld style shuffle (Next(2), then Next(3)
        // and the Next(52) redraw skipping 18..=27).
        if error_world && chest_kind == TILE_CHEST && rng.range(0, 2) == 0 {
            let mut num11: i32 = match style {
                1 | 11 | 12 | 13 | 15 => 6,
                0 => 5,
                _ => -1,
            };
            if num11 > -1 {
                if rng.range(0, 3) == 0 {
                    num11 = rng.range(0, 52);
                    while (18..=27).contains(&num11) {
                        num11 = rng.range(0, 52);
                    }
                }
                style = num11;
            }
        }
        // `:36431-36434`: the seed combo flags.
        let flag16 = remix && get_good;
        let flag17 = drunk && anniversary;
        let flag18 = not_the_bees && anniversary;
        let flag19 = chest_kind == TILE_CHEST;
        // `:36439-36464`: the desert arm (flag3).
        if (chest_kind == 467 && chest_style == 10)
            || ((chest_kind == TILE_CHEST && chest_style == 42) & flag16)
            || (main == 0
                && k <= world.height - 205
                && is_underground_desert(world, x, k, world_surface, rock_layer, remix))
        {
            style = 10;
            chest_kind = 467;
            if (flag16 && chest_style == 42) & flag19 {
                style = 42;
                chest_kind = TILE_CHEST;
            }
            // `:36449-36458`: flag20 — the dualDungeons alternation, else the
            // hive-depth split.
            let flag20 = if world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS) {
                let state = world.desert_chest_loot_state;
                world.desert_chest_loot_state = !state;
                state
            } else {
                k > (world.desert_hive_high * 3 + world.desert_hive_low * 4) / 7
            };
            let table: &[u16] = if flag20 {
                &DESERT_CHEST_DEEP
            } else {
                &DESERT_CHEST_SHALLOW
            };
            main = table[rng.range(0, table.len() as i32) as usize] as i32;
            // `:36460-36463`: the getGoodWorld override.
            let num = if anniversary { 45 } else { 15 };
            if get_good && rng.range(0, num) == 0 {
                main = 52;
            }
        }
        // `:36465-36479`: the notTheBees beach band (flag21).
        let mut flag21 = false;
        if not_the_bees && !remix && !dont_starve {
            let num12 = world.lava_line + rng.range(0, 5);
            let num13 = world.world_surface as i32 + rng.range(-2, 3) + 35;
            if k > num13
                && k <= num12
                && (x < 560 - rng.range(-2, 3) || x > world.width - 560 + rng.range(-2, 3))
            {
                flag21 = true;
            }
        }
        // `:36480-36504`: the ice arm (flag2).
        let floor_kind = world.tile(x, k).map_or(0, |t| t.kind);
        if (chest_kind == TILE_CHEST && chest_style == 11)
            || (chest_kind == 467 && chest_style == 24)
            || (main == 0
                && (k as f64) >= world.world_surface + 25.0
                && k <= world.height - 205
                && ((matches!(floor_kind, 147 | 161 | 162 | 197)) | flag21))
        {
            if chest_kind == TILE_CHEST {
                style = 11;
            }
            if flag17 && chest_kind == TILE_CHEST && chest_style == 34 {
                style = 34;
            }
            main = ICE_CHEST[rng.range(0, ICE_CHEST.len() as i32) as usize] as i32;
            if remix && main == 1319 {
                main = 725;
            }
            if rng.range(0, 20) == 0 {
                main = 997;
            }
            let num = if anniversary { 45 } else { 15 };
            if get_good && rng.range(0, num) == 0 {
                main = 52;
            }
        }
        // `:36505-36530`: the jungle arm (flag4).
        if (chest_kind == TILE_CHEST
            && (chest_style == 10
                || ((chest_style == 8 || chest_style == 29)
                    && world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS))
                || ((chest_style == 29) & flag18)))
            || ((chest_kind == 467 && chest_style == 11) & flag18)
            || matches!(main, 211 | 212 | 213 | 753)
        {
            style = 10;
            chest_kind = TILE_CHEST;
            if flag18 {
                if (chest_style == 29) & flag19 {
                    style = 29;
                    chest_kind = TILE_CHEST;
                } else if chest_style == 11 && !flag19 {
                    style = 11;
                    chest_kind = 467;
                }
            }
        }
        // `:36531-36541`: the hell arm's style/kind half (the hellChestItem
        // main pick rides the stocking hook's table).
        if chest_kind == TILE_CHEST && (chest_style == 4 || (k > world.height - 205 && main == 0)) {
            style = 4;
        }
        // `:36550-36557`: the living-tree arm reset on a non-244 wall.
        if chest_kind == TILE_CHEST && style == 12 {
            if world.tile(x - 1, k - 1).map_or(0, |t| t.wall) != 244 {
                style = 0;
                main = 0;
            }
        }
        // `:36592-36611`: the remix evil swap (flag12).
        if chest_kind == TILE_CHEST
            && (style == 13 || matches!(main, 159 | 65 | 158 | 2219))
            && remix
            && !get_good
            && !anniversary
        {
            let mut flag22 = world.crimson;
            if drunk {
                flag22 = (world.crimson_left && x < world.width / 2)
                    || (!world.crimson_left && x > world.width / 2);
            }
            if flag22 {
                style = 43;
            } else {
                chest_kind = 467;
                style = 3;
            }
        }
        // `:36613-36616`: the 939 water override (num10 == 0 only).
        if (main == 939
            || (chest_kind == TILE_CHEST && style == 15)
            || (chest_kind == 467 && style == 2))
            && main == 0
        {
            main = 939;
        }
        // `:36617-36621`: the noTraps gold→mahogany swap.
        if no_traps && style == 1 && chest_kind == TILE_CHEST && (!remix || rng.range(0, 3) == 0) {
            style = 4;
            chest_kind = 467;
        }
        // `:36622-36625`: the place one row above the floor.
        if place_buried_chest_kind(
            world,
            x - 1,
            k - 1,
            not_near,
            style,
            chest_kind,
            ice_solid,
            spike_solid,
        ) {
            super::chest_stock::stock_placed_chest(
                world,
                stock.as_deref_mut(),
                rng,
                x - 1,
                k - 2,
                style,
                chest_kind,
                main as u16,
                not_near,
            );
            return true;
        }
        // `:37970-37981`: the slope restore after a failed place.
        if try_slope {
            if saved_left > -1 {
                if let Some(t) = world.tile_mut(x - 1, k) {
                    t.set_slope(saved_left as u8);
                }
            }
            if saved_here > -1 {
                if let Some(t) = world.tile_mut(x, k) {
                    t.set_slope(saved_here as u8);
                }
            }
        }
        return false;
    }
    false
}

/// `WorldGen.SolidTile` (`WorldGen.cs:70872-70889`) under the caller's
/// `tileSolid[162]`/`[232]` window — the shared `add_buried_chest`'s floor
/// test (the temple's `solid_p2` generalised with the ice bit).
fn solid_tile_window(world: &World, x: i32, y: i32, ice_solid: bool, spike_solid: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        // The C#'s null tile reads solid (`:70876`).
        return true;
    };
    if t.kind == 162 && !ice_solid {
        return false;
    }
    if t.kind == 232 && !spike_solid {
        return false;
    }
    t.active()
        && crate::tiledata::TILE_SOLID.has(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && (t.flags & crate::tile::FLAG_INACTIVE) == 0
}

/// `AddBuriedChest`'s desert main tables (`WorldGen.cs:36459`):
/// `Utils.SelectRandom(genRand, …)` over the shallow four or the deep three.
const DESERT_CHEST_SHALLOW: [u16; 4] = [4056, 4055, 4262, 4263];
const DESERT_CHEST_DEEP: [u16; 3] = [4061, 4062, 4276];
/// The ice-arm main table (`WorldGen.cs:36491`).
const ICE_CHEST: [u16; 7] = [670, 724, 950, 1319, 987, 1579, 6153];

/// `WorldGen.IsUndergroundDesert` (`WorldGen.cs:36171-36197`): the
/// surface/15-85 % band gates, then the ±15 wall-187/216 probe.
fn is_underground_desert(
    world: &World,
    x: i32,
    y: i32,
    world_surface: f64,
    rock_layer: f64,
    remix: bool,
) -> bool {
    if (y as f64) < world_surface {
        return false;
    }
    if (x as f64) < world.width as f64 * 0.15 || (x as f64) > world.width as f64 * 0.85 {
        return false;
    }
    if remix && (y as f64) > rock_layer {
        return false;
    }
    for i in x - 15..=x + 15 {
        for j in y - 15..=y + 15 {
            if world.tile(i, j).is_some_and(|t| t.wall == 187 || t.wall == 216) {
                return true;
            }
        }
    }
    false
}

/// `Chest.NearOtherChests` (`Chest.cs:539-553`): the 50×16 BasicChest scan.
fn near_other_chests_window(world: &World, x: i32, y: i32) -> bool {
    for i in (x - 25)..(x + 25) {
        for j in (y - 8)..(y + 8) {
            if world
                .tile(i, j)
                .is_some_and(|t| t.active() && td::SET_BASIC_CHEST.has(t.kind))
            {
                return true;
            }
        }
    }
    false
}

/// `WorldGen.PlaceChest(x, y, kind, notNearOtherChests, style)`
/// (`WorldGen.cs:58401-58434`) for both chest kinds: the kind-21 arm rides
/// `temple::place_buried_chest`, the 467 arm repeats it against the 467 def.
fn place_buried_chest_kind(
    world: &mut World,
    x: i32,
    y: i32,
    not_near: bool,
    style: i32,
    kind: u16,
    ice_solid: bool,
    spike_solid: bool,
) -> bool {
    if kind == TILE_CHEST {
        return super::temple::place_buried_chest_window(
            world,
            x,
            y,
            not_near,
            style,
            ice_solid,
            spike_solid,
        );
    }
    let Some(def) = crate::tileobject::def_for_tile(kind) else {
        return false;
    };
    if world.tile(x, y + 1).is_some_and(|t| td::SET_BOULDERS.has(t.kind))
        || world
            .tile(x + 1, y + 1)
            .is_some_and(|t| td::SET_BOULDERS.has(t.kind))
    {
        return false;
    }
    if world.tile(x, y + 1).is_some_and(|t| {
        (t.kind == 162 && !ice_solid) || (t.kind == 232 && !spike_solid)
    }) || world.tile(x + 1, y + 1).is_some_and(|t| {
        (t.kind == 162 && !ice_solid) || (t.kind == 232 && !spike_solid)
    })
    {
        return false;
    }
    if not_near && near_other_chests_window(world, x - 1, y - 1) {
        return false;
    }
    let mut rand = std::mem::take(&mut world.place_rng);
    let instance = crate::tileobject::can_place(
        world,
        x,
        y,
        def,
        style,
        1,
        None,
        &mut rand,
        world.tile_object_random_cache,
    );
    world.place_rng = rand;
    let Some(instance) = instance else {
        return false;
    };
    crate::tileobject::place(world, &instance)
}

/// `IsDungeonPlatformOrShelf` (`WorldGen.cs:11518-11531`): an active
/// platform (19) whose `frameY / 18` is 6/7/8 or 9..=12.
fn pot_dungeon_platform_or_shelf(tile: &Tile) -> bool {
    if !tile.active() || tile.kind != 19 {
        return false;
    }
    let row = tile.frame_y / 18;
    matches!(row, 6 | 7 | 8) || (9..=12).contains(&row)
}

/// `PotsGraveyardsAndBoulderPiles` (`WorldGen.cs:18122-18314`, the body
/// `:18203-18312`): the noTraps/errorWorld boulder scatter (`:18138-18202`)
/// then the pot 28 arm — the pot scattered on the cave floors across the
/// underground, at `area * 0.0008` (`ceil` loop) with a 10 000-try budget per
/// pot, the full-column fall scan from `worldSurfaceHigh` (with the
/// progress-band y overrides), the `oceanDepths`/shimmer/lava vetoes, and the
/// floor-type style cascade (`Next(0,4)` default, then the floor/wall arms).
/// The `Main.starGame` `0.2×` count is the runtime joke seed, not a worldgen
/// option, and stays out. The graveyard arm (`SpawnGraveyardBiomesEverywhere`,
/// `:18134-18137`) and the teleporter arm (`:18127-18133`) stay out (neither
/// spawner is ported yet).
pub(crate) fn pass_pots(world: &mut World, layers: &Layers, rng: &mut super::Rng) -> u32 {
    let area = world.width as f64 * world.height as f64;
    let remix = world.seeds.contains(SeedFlags::REMIX);
    let error_world = world.micro_seeds.contains(MicroSeedFlags::ERROR_WORLD);
    // `:18138`: the boulder-scatter gate — `(noTrapsWorldGen ||
    // errorWorld.Enabled) && !actuallyNoTrapsForRealIMeanIt`.
    let boulder_scatter = (world.seeds.contains(SeedFlags::NO_TRAPS) || error_world)
        && !super::pipeline::actually_no_traps_for_real(world.micro_seeds);
    if boulder_scatter {
        // `:18140`/`:18201`: `SetBoulderSolidity(true)` before, `(false)` after
        // the scatter — the boulders are placed against the boot-solid table
        // and then read non-solid by the pot floor scan below.
        let mut num2 = ((world.width * world.height) as f64 * 0.0004) as i32;
        if remix {
            num2 /= 2;
        }
        let dont_starve = world.seeds.contains(SeedFlags::DONT_STARVE);
        let tenth = world.seeds.contains(SeedFlags::TENTH_ANNIVERSARY);
        for i in 0..num2 {
            // `:18148-18149`: the anchor draw.
            let mut num3 = rng.range(50, world.width - 50);
            let mut j = rng.range(world.world_surface as i32, world.height - 250);
            // `:18150-18157`: the dontStarve first-tenth arm.
            if dont_starve && !remix && i < num2 / 10 {
                j = rng.range(100, world.height - 250);
                while (num3 as f64) > world.width as f64 * 0.4
                    && (num3 as f64) < world.width as f64 * 0.6
                {
                    num3 = rng.range(50, world.width - 50);
                }
            }
            // `:18158-18161`: the descent to the first active cell, then up.
            while !world.tile(num3, j).is_some_and(|t| t.active()) && j < world.height - 250 {
                j += 1;
            }
            j -= 1;
            let shimmers = world
                .tile(num3, j)
                .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == LiquidKind::Shimmer);
            if !shimmers {
                // `:18164-18168`: the boulder kind (711 on the anniversary 1/5).
                let mut num4: u16 = 138;
                if tenth && rng.range(0, 5) == 0 {
                    num4 = 711;
                }
                // `:18169-18198`: the three 2×2 boulder placements; on
                // errorWorld each one's 2×2 body turns invisibleBlock.
                if trap_place_tile(world, num3, j, num4, 0, false, rng)
                    && error_world
                    && world.tile(num3, j).is_some_and(|t| t.kind == num4)
                {
                    for k in (num3 - 1)..=num3 {
                        for l in (j - 1)..=j {
                            world.set_invisible_block(k, l, true);
                        }
                    }
                }
                if trap_place_tile(world, num3 + 2, j, num4, 0, false, rng)
                    && error_world
                    && world.tile(num3 + 2, j).is_some_and(|t| t.kind == num4)
                {
                    for m in (num3 + 1)..=(num3 + 2) {
                        for n in (j - 1)..=j {
                            world.set_invisible_block(m, n, true);
                        }
                    }
                }
                if trap_place_tile(world, num3 + 1, j - 2, num4, 0, false, rng)
                    && error_world
                    && world.tile(num3 + 1, j - 2).is_some_and(|t| t.kind == num4)
                {
                    for num5 in num3..=(num3 + 1) {
                        for num6 in (j - 3)..=(j - 2) {
                            world.set_invisible_block(num5, num6, true);
                        }
                    }
                }
            }
        }
    }
    let mut num7 = area * 0.0008;
    let mut num8 = 10000;
    let skyblock = world.seeds.contains(SeedFlags::SKYBLOCK);
    if skyblock {
        // `:18209-18212`: the skyblock valve, one fifth of both.
        num8 = 5;
        num7 /= 5.0;
    }
    let ocean_level = (world.world_surface + world.rock_layer) / 2.0 + 40.0;
    let underworld_layer = world.height - 200; // `Main.cs:3000`
    let mut placed = 0u32;
    let mut num9 = 0i32;
    // `:18214`: `for (num9 = 0; (double)num9 < num7; num9++)`.
    while (num9 as f64) < num7 {
        let num10 = if num7 > 0.0 { num9 as f64 / num7 } else { 0.0 };
        let mut flag = false;
        let mut num11 = 0;
        // `:18220`: the per-pot retry budget.
        while !flag {
            // `:18222`: the fall start, with the progress-band overrides.
            let mut num12 = rng.range(layers.surface_high as i32, world.height - 10);
            if num10 > 0.93 {
                num12 = world.height - 150;
            } else if num10 > 0.75 {
                num12 = layers.surface_low as i32;
            }
            let num13 = rng.range(20, world.width - 20);
            let mut flag2 = false;
            let mut num14 = num12;
            while num14 < world.height - 20 {
                if !flag2 {
                    // `:18237-18243`: the first solid floor below the start —
                    // the live `Main.tileSolid` window: 190/192 (plants/leaf
                    // block), 225 (hive) and 484 (RollingCactus) are non-solid
                    // here (`:16707-16708`, `:17237`, `:17533`, `:15842`), and
                    // the noTraps/errorWorld scatter leaves the boulder family
                    // `SetBoulderSolidity(false)` (`:18201`).
                    if world.tile(num13, num14).is_some_and(|t| {
                        t.active()
                            && td::TILE_SOLID.has(t.kind)
                            && !matches!(t.kind, 190 | 192 | 225 | 484)
                            && !(boulder_scatter
                                && matches!(t.kind, 138 | 664 | 711 | 712 | 713 | 714 | 715 | 716))
                    }) {
                        let above_liquid = world.tile(num13, num14 - 1).is_some_and(|t| {
                            (t.liquid > 0 && t.liquid_kind() == LiquidKind::Lava)
                                || (t.liquid > 0 && t.liquid_kind() == LiquidKind::Shimmer)
                        });
                        if !above_liquid {
                            flag2 = true;
                        }
                    } else if skyblock && (num14 as f64) > world.world_surface + 50.0 {
                        // `:18244-18247`: the skyblock fallback.
                        flag2 = true;
                    }
                } else if (num14 as f64) >= world.world_surface
                    || world.tile(num13, num14).is_some_and(|t| t.wall != 0)
                {
                    // `:18251`: the style default draw fires for every
                    // eligible row, before the floor check.
                    let mut style = rng.range(0, 4);
                    let Some(floor) = world.tile(num13, num14 + 1).copied() else {
                        break;
                    };
                    if floor.active()
                        && !super::traps::ocean_depths_trap(world, num13, num14, ocean_level)
                        && !world.tile(num13, num14).is_some_and(|t| {
                            t.liquid > 0 && t.liquid_kind() == LiquidKind::Shimmer
                        })
                        && !world.tile(num13, num14).is_some_and(|t| {
                            t.liquid > 0 && t.liquid_kind() == LiquidKind::Lava
                        })
                    {
                        // `:18261-18296`: the floor-type / wall cascade.
                        let kind = floor.kind;
                        let wall = world.tile(num13, num14).map(|t| t.wall).unwrap_or(0);
                        if matches!(kind, 147 | 161 | 162) {
                            style = rng.range(4, 7);
                        }
                        if kind == 60 {
                            style = rng.range(7, 10);
                        }
                        if TRAP_DUNGEON_WALLS.contains(&wall)
                            || matches!(kind, 41 | 43 | 44 | 481 | 482 | 483)
                            || pot_dungeon_platform_or_shelf(&floor)
                        {
                            style = rng.range(10, 13);
                        }
                        if matches!(kind, 23 | 25 | 22 | 163) {
                            style = rng.range(16, 19);
                        }
                        if matches!(kind, 199 | 203 | 204 | 200) {
                            style = rng.range(22, 25);
                        }
                        if kind == 367 {
                            style = rng.range(31, 34);
                        }
                        if kind == 226 {
                            style = rng.range(28, 31);
                        }
                        if matches!(wall, 187 | 216 | 223) {
                            style = rng.range(34, 37);
                        }
                        if num14 > underworld_layer {
                            style = rng.range(13, 16);
                        }
                        if super::spider_gem_moss::place_pot(world, rng, num13, num14, style) {
                            flag = true;
                            placed += 1;
                            break;
                        }
                    }
                }
                num14 += 1;
            }
            num11 += 1;
            if num11 >= num8 {
                flag = true;
                break;
            }
        }
        num9 += 1;
    }
    placed
}

const _: (u16, u16, u16) = (TILE_DIRT, TILE_STONE, WALL_DIRT);

pub(crate) const TILE_HIVE: u16 = 225;
pub(crate) const TILE_LARVA: u16 = 231;
pub(crate) const TILE_HELL_BRICK: u16 = 75;
pub(crate) const WALL_HELL_BRICK: u16 = 14;

/// `BeeLarvaInBeehives` (`WorldGen.cs:21035-21066`): the larva ledger the
/// hive pass published (`GenVars.numLarva`/`larvaX`/`larvaY`) — the
/// stand re-clear + `PlaceTile(231)` larva. Thin delegate to the single
/// implementation in `hive::pass_larva` (which carries `PlaceTile`'s
/// pre-write anchor `tile.Clear(Tile | TilePaint | Slope)` and the
/// `SquareTileFrame` tail and is what `pipeline::step_larva` runs); the
/// duplicate copy that lived here skipped the anchor clear.
pub(crate) fn pass_larva(world: &mut World, larva: &[(i32, i32)]) {
    crate::worldgen::hive::pass_larva(world, larva);
}

/// `AddHellHouses`'s fort scan (`WorldGen.cs:32447-32481`) + the faithful
/// `HellFort` room grid (`:32995-33402`, [`hell_fort`]): the middle column
/// band (the outer quarters on drunk/remix), the per-column floor drop
/// from `height - 40`, the `Next(75,77)` / `Next(5)` tile+wall pick (76 on
/// the get-good seed), and the `Next(30,130)` / `Next(10)` / `Next(0,200)`
/// column skips. `HellFort` itself places **no chest** and draws no extra
/// `Next(3)` — the chest stock is not a hell-fort feature (removed).
/// The `AddHellHouses` tail (`:32482-32992`) runs right after the scan on
/// the same stream: the torch scatter, the hell-furniture pass, the
/// hell-painting pass and the banner/chandelier/lantern pass
/// ([`add_hell_houses_tail`]).
pub(crate) fn pass_hell_forts(
    world: &mut World,
    _hell_top: i32,
    rng: &mut super::Rng,
    _stock: Option<&mut super::chest_stock::ChestStockHook<'_>>,
) -> u32 {
    if world.height <= 120 {
        return 0;
    }
    let band = (world.width as f64 * 0.25) as i32;
    let drunk = world.seeds.contains(SeedFlags::DRUNK);
    let remix = world.seeds.contains(SeedFlags::REMIX);
    let get_good = world.seeds.contains(SeedFlags::FOR_THE_WORTHY);
    let mut placed = 0u32;
    let mut x = 100;
    // `:32447`: `for (i = 100; i < maxTilesX - 100; i++)`.
    while x < world.width - 100 {
        // `:32449-32452`: the `continue` skips the middle band on
        // drunk/remix (`i > num && i < maxTilesX - num`) and the outer
        // quarters on a normal world (`i < num || i > maxTilesX - num`);
        // the boundaries stay in the scanned span (`i == num`, `i == max - num`).
        let skip = if drunk || remix {
            x > band && x < world.width - band
        } else {
            x < band || x > world.width - band
        };
        if skip {
            x += 1;
            continue;
        }
        // `:32453-32457`: drop from `height - 40` through air/liquid.
        let mut num2 = world.height - 40;
        while num2 > 0 && world.tile(x, num2).is_some_and(|t| t.active() || t.liquid > 0) {
            num2 -= 1;
        }
        // `:32458`: only a column with a solid floor below gets a fort.
        if !world.tile(x, num2 + 1).is_some_and(|t| t.active()) {
            x += 1;
            continue;
        }
        // `:32460-32473`: the tile/wall pick (75/76 + wall 13/14).
        let mut tile_type: u16 = rng.range(75, 77) as u16;
        let mut wall_type: u16 = 13;
        if rng.range(0, 5) > 0 {
            tile_type = TILE_HELL_BRICK;
        }
        if tile_type == TILE_HELL_BRICK {
            wall_type = WALL_HELL_BRICK;
        }
        if get_good {
            tile_type = 76;
        }
        hell_fort(world, x, num2, tile_type, wall_type, rng);
        placed += 1;
        // `:32475-32479`: the column skips (the `for` still does its `i++`).
        x += rng.range(30, 130) + 1;
        if rng.range(0, 10) == 0 {
            x += rng.range(0, 200);
        }
    }
    add_hell_houses_tail(world, rng);
    placed
}

/// `WorldGen.nearPicture` (`WorldGen.cs:35063-35076`): any active cell in
/// the `(x-4..=x+3, y-3..=y+2)` box (bounds-guarded; the C# reads its
/// null tiles raw).
fn hell_near_picture(world: &World, x: i32, y: i32) -> bool {
    for i in (x - 4)..=(x + 3) {
        for j in (y - 3)..=(y + 2) {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                return true;
            }
        }
    }
    false
}

/// `WorldGen.nearPicture2` (`WorldGen.cs:35078-35107`): a 240/241/242
/// painting in the ±(8,5) box, or the ±(15,10) box on the dungeon walls
/// 7/8/9.
fn hell_near_picture2(world: &World, x: i32, y: i32) -> bool {
    let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
    let (dx, dy) = if wall != 7 && wall != 8 && wall != 9 {
        (8, 5)
    } else {
        (15, 10)
    };
    for i in (x - dx)..=(x + dx) {
        for j in (y - dy)..=(y + dy) {
            if world
                .tile(i, j)
                .is_some_and(|t| t.active() && matches!(t.kind, 240 | 241 | 242))
            {
                return true;
            }
        }
    }
    false
}

/// `WorldGen.RandHellPicture` (`WorldGen.cs:35583-35657`): the hell painting
/// table (240 style 27/29/30/31/32, 242 style 14, 245 style 1/2/4, 246
/// style 0/16/17) with the C# draw order.
fn hell_rand_picture(rng: &mut super::Rng) -> (u16, i32) {
    let mut num = rng.range(0, 4);
    if num == 1 {
        num = rng.range(0, 4);
    }
    match num {
        0 => {
            let style = match rng.range(0, 5) {
                0 => 27,
                1 => 29,
                2 => 30,
                3 => 31,
                _ => 32,
            };
            (240, style)
        }
        1 => (242, 14),
        2 => {
            let style = match rng.range(0,3) {
                0 => 1,
                1 => 2,
                _ => 4,
            };
            (245, style)
        }
        _ => {
            let style = match rng.range(0, 3) {
                0 => 0,
                1 => 16,
                _ => 17,
            };
            (246, style)
        }
    }
}

/// `AddHellHouses`'s tail after the fort scan (`WorldGen.cs:32482-32992`):
/// the torch scatter (`200 * maxTilesX/4200` outer, 1000-attempt cap,
/// `PlaceTile(4, forced: true, style 7)`), the hell-furniture pass
/// (`4200000 / maxTilesX` sites, 100000-attempt cap, the `Next(13)` style
/// table + the `Place4x2` beds/bathtubs), the hell-painting pass
/// (`420000 / maxTilesX`, `RandHellPicture` + `nearPicture`/`nearPicture2`)
/// and the banner/chandelier/lantern pass (`420000 / maxTilesX`, the
/// three distinct `Next(16,22)` styles and the 91/34/42 roll). Every
/// `genRand` draw follows the C# order.
fn add_hell_houses_tail(world: &mut World, rng: &mut super::Rng) {
    let num = (world.width as f64 * 0.25) as i32;
    let drunk = world.seeds.contains(SeedFlags::DRUNK);
    let remix = world.seeds.contains(SeedFlags::REMIX);
    let width = world.width;
    let height = world.height;
    // --- the torch scatter (`:32482-32529`) --------------------------------
    let num4 = (width / 4200) as f32;
    let mut j_torch = 0i32;
    while (j_torch as f32) < 200f32 * num4 {
        j_torch += 1;
        let mut num5 = 0i32;
        let mut flag = false;
        while !flag {
            num5 += 1;
            let num6 = rng.range((width as f64 * 0.2) as i32, (width as f64 * 0.8) as i32);
            let num7 = rng.range(height - 300, height - 20);
            let hit = world
                .tile(num6, num7)
                .is_some_and(|t| t.active() && (t.kind == 75 || t.kind == 76));
            if hit {
                let mut num8 = 0i32;
                if world.tile(num6 - 1, num7).is_some_and(|t| t.wall > 0) {
                    num8 = -1;
                } else if world.tile(num6 + 1, num7).is_some_and(|t| t.wall > 0) {
                    num8 = 1;
                }
                let px = num6 + num8;
                if !world.tile(px, num7).is_some_and(|t| t.active())
                    && !world.tile(px, num7 + 1).is_some_and(|t| t.active())
                {
                    let mut flag2 = false;
                    'torch_scan: for k in (num6 - 8)..(num6 + 8) {
                        for l in (num7 - 8)..(num7 + 8) {
                            if world
                                .tile(k, l)
                                .is_some_and(|t| t.active() && t.kind == 4)
                            {
                                flag2 = true;
                                break 'torch_scan;
                            }
                        }
                    }
                    if !flag2 {
                        trap_place_tile(world, px, num7, 4, 7, true, rng);
                        flag = true;
                    }
                }
            }
            if num5 > 1000 {
                flag = true;
            }
        }
    }
    // --- the hell-furniture pass (`:32530-32788`) --------------------------
    let num9 = 4200000.0 / width as f64;
    let mut m = 0i32;
    while (m as f64) < num9 {
        m += 1;
        let mut num10 = 0i32;
        let mut num11 = rng.range(num, width - num);
        let mut n = rng.range(height - 250, height - 20);
        loop {
            let on_wall = world
                .tile(num11, n)
                .is_some_and(|t| (t.wall == 13 || t.wall == 14) && !t.active());
            if on_wall {
                break;
            }
            num11 = rng.range(num, width - num);
            n = rng.range(height - 250, height - 20);
            if drunk || remix {
                num11 = if rng.range(0, 2) != 0 {
                    rng.range(width - num, width - 50)
                } else {
                    rng.range(50, num)
                };
            }
            num10 += 1;
            if num10 > 100000 {
                break;
            }
        }
        if num10 > 100000 {
            continue;
        }
        while !trap_solid(world, num11, n, true) && n < height - 20 {
            n += 1;
        }
        n -= 1;
        let mut num12 = num11;
        let mut num13 = num11;
        while !world.tile(num12, n).is_some_and(|t| t.active())
            && trap_solid(world, num12, n + 1, true)
        {
            num12 -= 1;
        }
        num12 += 1;
        while !world.tile(num13, n).is_some_and(|t| t.active())
            && trap_solid(world, num13, n + 1, true)
        {
            num13 += 1;
        }
        num13 -= 1;
        let num14 = num13 - num12;
        let num15 = (num13 + num12) / 2;
        let anchor_ok = world
            .tile(num15, n)
            .is_some_and(|t| !t.active() && (t.wall == 13 || t.wall == 14));
        if !anchor_ok || !trap_solid(world, num15, n + 1, true) {
            continue;
        }
        let mut num16 = rng.range(0, 13);
        let (num17, num18) = match num16 {
            0 | 6 | 7 | 8 => (5, 4),
            1 => (4, 3),
            2 | 9 => (3, 5),
            3 => (4, 6),
            4 | 12 => (3, 3),
            5 | 10 => (5, 3),
            _ => (2, 4),
        };
        let room_free = ((num15 - num17)..=(num15 + num17)).all(|xx| {
            ((n - num18)..=n)
                .all(|yy| !world.tile(xx, yy).is_some_and(|t| t.active()))
        });
        if !room_free {
            num16 = -1;
        }
        if (num14 as f64) < (num17 as f64) * 1.75 {
            num16 = -1;
        }
        match num16 {
            0 => {
                // `:32674-32699`
                trap_place_tile(world, num15, n, 14, 13, false, rng);
                let num22 = rng.range(0, 6);
                if num22 < 3 {
                    trap_place_tile(world, num15 + num22, n - 2, 33, 25, false, rng);
                }
                if world.tile(num15, n).is_some_and(|t| t.active()) {
                    if !world.tile(num15 - 2, n).is_some_and(|t| t.active()) {
                        trap_place_tile(world, num15 - 2, n, 15, 16, false, rng);
                        if world.tile(num15 - 2, n).is_some_and(|t| t.active()) {
                            for yy in [n - 1, n] {
                                if let Some(t) = world.tile_mut(num15 - 2, yy) {
                                    t.frame_x += 18;
                                }
                            }
                        }
                    }
                    if !world.tile(num15 + 2, n).is_some_and(|t| t.active()) {
                        trap_place_tile(world, num15 + 2, n, 15, 16, false, rng);
                    }
                }
            }
            1 => {
                // `:32701-32730`
                trap_place_tile(world, num15, n, 18, 14, false, rng);
                let num21 = rng.range(0, 4);
                if num21 < 2 {
                    trap_place_tile(world, num15 + num21, n - 1, 33, 25, false, rng);
                }
                if world.tile(num15, n).is_some_and(|t| t.active()) {
                    if rng.range(0, 2) == 0 {
                        if !world.tile(num15 - 1, n).is_some_and(|t| t.active()) {
                            trap_place_tile(world, num15 - 1, n, 15, 16, false, rng);
                            if world.tile(num15 - 1, n).is_some_and(|t| t.active()) {
                                for yy in [n - 1, n] {
                                    if let Some(t) = world.tile_mut(num15 - 1, yy) {
                                        t.frame_x += 18;
                                    }
                                }
                            }
                        }
                    } else if !world.tile(num15 + 2, n).is_some_and(|t| t.active()) {
                        trap_place_tile(world, num15 + 2, n, 15, 16, false, rng);
                    }
                }
            }
            2 => {
                // `:32731-32733`
                trap_place_tile(world, num15, n, 105, 49, false, rng);
            }
            3 => {
                // `:32734-32735`
                trap_place_tile(world, num15, n, 101, 4, false, rng);
            }
            4 => {
                // `:32737-32748`
                let flip = rng.range(0, 2) == 0;
                trap_place_tile(world, num15, n, 15, 16, false, rng);
                if flip {
                    for yy in [n - 1, n] {
                        if let Some(t) = world.tile_mut(num15, yy) {
                            t.frame_x += 18;
                        }
                    }
                }
            }
            5 => {
                // `:32749-32758`
                let dir = if rng.range(0, 2) == 0 { 1 } else { -1 };
                super::place_helpers::place_4x2(world, num15, n, 79, dir, 8);
            }
            6 => {
                // `:32759-32761`
                trap_place_tile(world, num15, n, 87, 15, false, rng);
            }
            7 => {
                // `:32762-32764`
                trap_place_tile(world, num15, n, 88, 9, false, rng);
            }
            8 => {
                // `:32765-32767`
                trap_place_tile(world, num15, n, 89, 10, false, rng);
            }
            9 => {
                // `:32768-32770`
                trap_place_tile(world, num15, n, 104, 17, false, rng);
            }
            10 => {
                // `:32771-32780`
                let dir = if rng.range(0, 2) == 0 { 1 } else { -1 };
                super::place_helpers::place_4x2(world, num15, n, 90, dir, 25);
            }
            11 => {
                // `:32781-32783`
                trap_place_tile(world, num15, n, 93, 23, false, rng);
            }
            12 => {
                // `:32784-32786`
                trap_place_tile(world, num15, n, 100, 25, false, rng);
            }
            _ => {}
        }
    }
    // --- the hell-painting pass (`:32789-32888`) ---------------------------
    let num9 = 420000.0 / width as f64;
    let mut num23 = 0i32;
    while (num23 as f64) < num9 {
        num23 += 1;
        let mut num24 = 0i32;
        let mut num25 = rng.range(num, width - num);
        let mut num26 = rng.range(height - 250, height - 20);
        loop {
            let ok = world
                .tile(num25, num26)
                .is_some_and(|t| (t.wall == 13 || t.wall == 14) && !t.active());
            if ok {
                break;
            }
            num25 = rng.range(num, width - num);
            num26 = rng.range(height - 250, height - 20);
            if drunk || remix {
                num25 = if rng.range(0, 2) != 0 {
                    rng.range(width - num, width - 50)
                } else {
                    rng.range(50, num)
                };
            }
            num24 += 1;
            if num24 > 100000 {
                break;
            }
        }
        if num24 > 100000 {
            continue;
        }
        let mut num27 = 0i32;
        let mut num28 = 0i32;
        let mut num29 = 0i32;
        let mut num30 = 0i32;
        for _ in 0..2 {
            num27 = num25;
            num28 = num25;
            while !world.tile(num27, num26).is_some_and(|t| t.active())
                && world
                    .tile(num27, num26)
                    .is_some_and(|t| t.wall == 13 || t.wall == 14)
                && num27 > 10
            {
                num27 -= 1;
            }
            num27 += 1;
            while !world.tile(num28, num26).is_some_and(|t| t.active())
                && world
                    .tile(num28, num26)
                    .is_some_and(|t| t.wall == 13 || t.wall == 14)
                && num28 < width - 10
            {
                num28 += 1;
            }
            num28 -= 1;
            num25 = (num27 + num28) / 2;
            num29 = num26;
            num30 = num26;
            while num29 > 0
                && !world.tile(num25, num29).is_some_and(|t| t.active())
                && world
                    .tile(num25, num29)
                    .is_some_and(|t| t.wall == 13 || t.wall == 14)
            {
                num29 -= 1;
            }
            num29 += 1;
            while num30 < height - 1
                && !world.tile(num25, num30).is_some_and(|t| t.active())
                && world
                    .tile(num25, num30)
                    .is_some_and(|t| t.wall == 13 || t.wall == 14)
            {
                num30 += 1;
            }
            num30 -= 1;
            num26 = (num29 + num30) / 2;
        }
        num27 = num25;
        num28 = num25;
        while !world.tile(num27, num26).is_some_and(|t| t.active())
            && !world.tile(num27, num26 - 1).is_some_and(|t| t.active())
            && !world.tile(num27, num26 + 1).is_some_and(|t| t.active())
            && num27 > 10
        {
            num27 -= 1;
        }
        num27 += 1;
        while !world.tile(num28, num26).is_some_and(|t| t.active())
            && !world.tile(num28, num26 - 1).is_some_and(|t| t.active())
            && !world.tile(num28, num26 + 1).is_some_and(|t| t.active())
            && num28 < width - 10
        {
            num28 += 1;
        }
        num28 -= 1;
        num29 = num26;
        num30 = num26;
        while num29 > 0
            && !world.tile(num25, num29).is_some_and(|t| t.active())
            && !world.tile(num25 - 1, num29).is_some_and(|t| t.active())
            && !world.tile(num25 + 1, num29).is_some_and(|t| t.active())
        {
            num29 -= 1;
        }
        num29 += 1;
        while num30 < height - 1
            && !world.tile(num25, num30).is_some_and(|t| t.active())
            && !world.tile(num25 - 1, num30).is_some_and(|t| t.active())
            && !world.tile(num25 + 1, num30).is_some_and(|t| t.active())
        {
            num30 += 1;
        }
        num30 -= 1;
        num25 = (num27 + num28) / 2;
        num26 = (num29 + num30) / 2;
        let num33 = num28 - num27;
        let num31 = num30 - num29;
        if num33 <= 7 || num31 <= 5 {
            continue;
        }
        if !hell_near_picture2(world, num25, num26) {
            let (tile_type, style) = hell_rand_picture(rng);
            if !hell_near_picture(world, num25, num26) {
                trap_place_tile(world, num25, num26, tile_type, style, false, rng);
            }
        }
    }
    // --- the banner/chandelier/lantern pass (`:32889-32992`) ----------------
    let mut array = [
        rng.range(16, 22),
        rng.range(16, 22),
        rng.range(16, 22),
    ];
    while array[1] == array[0] {
        array[1] = rng.range(16, 22);
    }
    while array[2] == array[0] || array[2] == array[1] {
        array[2] = rng.range(16, 22);
    }
    let num9 = 420000.0 / width as f64;
    let mut num35 = 0i32;
    while (num35 as f64) < num9 {
        num35 += 1;
        let mut num36 = 0i32;
        let mut num37 = 0i32;
        let mut num38 = 0i32;
        loop {
            num37 = rng.range(num, width - num);
            num38 = rng.range(height - 250, height - 20);
            if drunk || remix {
                num37 = if rng.range(0, 2) != 0 {
                    rng.range(width - num, width - 50)
                } else {
                    rng.range(50, num)
                };
            }
            num36 += 1;
            let ok = world
                .tile(num37, num38)
                .is_some_and(|t| (t.wall == 13 || t.wall == 14) && !t.active());
            if !(num36 <= 100000 && !ok) {
                break;
            }
        }
        if num36 > 100000 {
            continue;
        }
        while !trap_solid(world, num37, num38, true) && num38 > 10 {
            num38 -= 1;
        }
        num38 += 1;
        if !world
            .tile(num37, num38)
            .is_some_and(|t| t.wall == 13 || t.wall == 14)
        {
            continue;
        }
        let mut num39 = rng.range(0, 3);
        let (num40, num41) = match num39 {
            1 => (3, 3),
            2 => (1, 2),
            _ => (1, 3),
        };
        // `:32957`: the C# re-reads the ANCHOR tile on every iteration
        // (`Tile tile = Main.tile[num37, num38]`), regardless of num42/num43.
        let anchor = world.tile(num37, num38).copied();
        let anchor_active = anchor.is_some_and(|t| t.active());
        let anchor_kind = anchor.map(|t| t.kind).unwrap_or(0);
        for num42 in (num37 - 1)..=(num37 + num40) {
            for _num43 in num38..=(num38 + num41) {
                if num42 < num37 || num42 == num37 + num40 {
                    if anchor_active && matches!(anchor_kind, 10 | 11 | 34 | 42 | 91) {
                        num39 = -1;
                    }
                } else if anchor_active {
                    num39 = -1;
                }
            }
        }
        match num39 {
            0 => {
                let style = array[rng.range(0, 3) as usize];
                trap_place_tile(world, num37, num38, 91, style, false, rng);
            }
            1 => {
                trap_place_tile(world, num37, num38, 34, 32, false, rng);
            }
            2 => {
                trap_place_tile(world, num37, num38, 42, 32, false, rng);
            }
            _ => {}
        }
    }
}

/// The bottom platform-run span (`WorldGen.cs:33366`/`:33375`): C# runs
/// `for (int num44 = num41; num44 <= num42 && num44 >= 10 && num44 <=
/// Main.maxTilesX - 10; num44++)`. The bounds are part of the `for` head, so
/// a span starting below 10 or beyond `width - 10` is empty (the loop is not
/// entered at all), and a span past the right edge stops at `width - 10`.
fn hell_fort_platform_span(width: i32, lo: i32, hi: i32) -> Option<(i32, i32)> {
    let hi = hi.min(width - 10);
    if lo >= 10 && lo <= hi {
        Some((lo, hi))
    } else {
        None
    }
}

/// `WorldGen.HellFort` (`WorldGen.cs:32995-33402`): the 5×10 room-band grid.
/// The five column bands (`array`/`array2`) and ten row bands
/// (`array3`/`array4`) are drawn from the `Next(8/20)` and `Next(6/12)`
/// ladders, the room mask (`array5`) is punched by the two `Next(3)` arm
/// runs, the mid column band (`num4..num5`) always joins the mask, and then
/// each live cell `(band, row)` is carved: the brick border (`tileType`,
/// `halfBrick(false)`, `slope(0)`) with the room wall inside and
/// `liquid = 0` on EVERY cell (`:33184` — there is no lava). The wall-13/14
/// column cull (`:33107-33131`) and the underworld/floor cull
/// (`:33161-33170`) prune the mask first. The band-adjacency door pass
/// (`:33201-33216`), the interior platform-strip + inner-door pass
/// (`:33217-33256`), the three outer/bottom door scans (`:33258-33324`), the
/// bottom platform run (`:33325-33384`) and the wall-crumble pass
/// (`:33385-33401`, `HellFort_CanCrumbleWall`/`_AttemptToCrumbleWall` at
/// `:33404-33452`) are all ported. Every `while (needDoor)` retry carries the
/// 10 000-attempt valve (the C# loop never terminates when its two
/// `SolidTile` probes stay false).
///
/// W5-chest-order: the `let _living_style_main` marker retired with the
/// invented hell-house chest — `HellFort` (`WorldGen.cs:32995-33402`)
/// places no chest, so there is no style to resolve here (B6 fix).
fn hell_fort(
    world: &mut World,
    i: i32,
    j: i32,
    tile_type: u16,
    wall_type: u16,
    rng: &mut super::Rng,
) {
    let drunk = world.seeds.contains(SeedFlags::DRUNK);
    let error = world.micro_seeds.contains(MicroSeedFlags::ERROR_WORLD);
    // `Main.UnderworldLayer` = `maxTilesY - 200` (`Main.cs:3000`).
    let underworld_layer = world.height - 200;
    let mut num = 8i32;
    let mut num2 = 20i32;
    if drunk {
        num /= 2;
        num2 *= 2;
    }
    let mut j = j;
    // `:33008-33018`: the errorWorld extra draws (a taller fort / a shifted
    // anchor). Both draws happen regardless of the branch's effect.
    if error {
        if rng.range(0, 15) == 0 {
            num2 *= 3;
        }
        if rng.range(0, 15) == 0 {
            j -= rng.range(0, 400);
        }
    }
    // `:33019-33028`: the five column bands.
    let mut wall_x = [0i32; 5];
    let mut wall_x2 = [0i32; 5];
    wall_x[2] = i - rng.range(num / 2, num2 / 2);
    wall_x2[2] = i + rng.range(num / 2, num2 / 2);
    wall_x2[1] = wall_x[2];
    wall_x[1] = wall_x2[1] - rng.range(num, num2);
    wall_x2[0] = wall_x[1];
    wall_x[0] = wall_x2[0] - rng.range(num, num2);
    wall_x[3] = wall_x2[2];
    wall_x2[3] = wall_x[3] + rng.range(num, num2);
    wall_x[4] = wall_x2[3];
    wall_x2[4] = wall_x[4] + rng.range(num, num2);
    // `:33029-33042`: the ten row bands.
    num = 6;
    num2 = 12;
    let mut row_top = [0i32; 10];
    let mut row_bot = [0i32; 10];
    row_top[3] = j - rng.range(num, num2);
    row_bot[3] = j;
    for k in 4..10 {
        row_top[k] = row_bot[k - 1];
        row_bot[k] = row_top[k] + rng.range(num, num2);
    }
    for k in (0..=2).rev() {
        row_bot[k] = row_top[k + 1];
        row_top[k] = row_bot[k] - rng.range(num, num2);
    }
    // `:33043-33106`: the two `Next(3)` room arms + the middle column band.
    let mut rooms = [[false; 10]; 5];
    let mut flag = false;
    let mut flag2 = false;
    let mut num4 = 3i32;
    let mut num5 = 3i32;
    for _ in 0..2 {
        if rng.range(0, 3) == 0 || drunk {
            flag = true;
            let mut num6 = rng.range(0, 10).clamp(num4, num5);
            let mut num7 = 1usize;
            if rng.range(0, 2) == 0 || drunk {
                rooms[0][num6 as usize] = true;
                rooms[1][num6 as usize] = true;
                num7 = 0;
            } else {
                rooms[1][num6 as usize] = true;
            }
            let mut num8 = rng.range(0, 2);
            if num8 == 0 {
                num8 = -1;
            }
            let num9 = rng.range(0, 10);
            // `:33072-33077`: no decrement — `num9` is only the `> 0` gate and
            // the arm paints until `num6` leaves `[0, 10)`.
            while num9 > 0 && num6 >= 0 && num6 < 10 {
                rooms[num7][num6 as usize] = true;
                num6 += num8;
            }
        }
        if rng.range(0, 3) == 0 || drunk {
            flag2 = true;
            let mut num10 = rng.range(0, 10).clamp(num4, num5);
            let mut num11 = 3usize;
            if rng.range(0, 2) == 0 || drunk {
                rooms[3][num10 as usize] = true;
                rooms[4][num10 as usize] = true;
                num11 = 4;
            } else {
                rooms[3][num10 as usize] = true;
            }
            let mut num12 = rng.range(0, 2);
            if num12 == 0 {
                num12 = -1;
            }
            let num13 = rng.range(0, 10);
            // `:33099-33104`: same as the first arm — no decrement.
            while num13 > 0 && num10 >= 0 && num10 < 10 {
                rooms[num11][num10 as usize] = true;
                num10 += num12;
            }
        }
    }
    // `:33107-33131`: a band whose column carries a wall below the
    // underworld layer (or sits on the world edge) drops every room.
    for m in 0..5 {
        let col = wall_x[m];
        let mut flag3 = false;
        if col < 10 || col > world.width - 10 {
            flag3 = true;
        } else {
            for n in underworld_layer..world.height {
                if world.tile(col, n).map(|t| t.wall).unwrap_or(0) > 0 {
                    flag3 = true;
                }
            }
        }
        if flag3 {
            for n15 in 0..10 {
                rooms[m][n15] = false;
            }
        }
    }
    // `:33133-33134`: two `Next(10)` draws (the C# clamps them into a
    // discarded `num16`, but the stream burns are real).
    let _ = rng.range(0, 10).max(num4);
    let _ = rng.range(0, 10).min(num5);
    // `:33135-33150`: neither arm fired — widen the mid column band.
    if !flag && !flag2 {
        while num5 - num4 < 5 {
            let n16 = rng.range(0, 10);
            if n16 < num4 {
                num4 = n16;
            }
            let n16 = rng.range(0, 10);
            if n16 > num5 {
                num5 = n16;
            }
        }
    }
    for n17 in num4..=num5 {
        if (0..10).contains(&n17) {
            rooms[2][n17 as usize] = true;
        }
    }
    // `:33155-33171`: the underworld / bottom cull.
    for n18 in 0..5 {
        for n19 in 0..10 {
            if !rooms[n18][n19] {
                continue;
            }
            if row_top[n19] < underworld_layer && !error {
                rooms[n18][n19] = false;
            }
            if row_bot[n19] > world.height - 20 {
                rooms[n18][n19] = false;
            }
        }
    }
    // `:33172-33200`: the per-room carve — brick border, walled interior,
    // `liquid = 0` on every cell (`:33184`).
    for n20 in 0..5 {
        for n21 in 0..10 {
            if !rooms[n20][n21] {
                continue;
            }
            for x in wall_x[n20]..=wall_x2[n20] {
                for y in row_top[n21]..=row_bot[n21] {
                    if !trap_in_world(world, x, y, 10) {
                        break;
                    }
                    let border = x == wall_x[n20]
                        || x == wall_x2[n20]
                        || y == row_top[n21]
                        || y == row_bot[n21];
                    if let Some(t) = world.tile_mut(x, y) {
                        t.liquid = 0;
                        if border {
                            t.flags |= FLAG_ACTIVE;
                            t.kind = tile_type;
                            t.flags &= !FLAG_HALF_BRICK;
                            t.set_slope(0);
                        } else {
                            t.wall = wall_type;
                            t.flags &= !FLAG_ACTIVE;
                        }
                    }
                }
            }
        }
    }
    // `:33201-33216`: the band-adjacency door attempts (the `doorExists2`
    // ledger). The C# `while (needDoor)` spins until a probe succeeds; the
    // port caps it at 10 000 like the C#'s own retry valves.
    let mut door_exists = [[false; 10]; 5];
    let mut door_exists2 = [[false; 10]; 5];
    let door_style = 19;
    for n24 in 0..4 {
        let mut door = [false; 10];
        let mut need = false;
        for n25 in 0..10 {
            if rooms[n24][n25] && rooms[n24 + 1][n25] {
                door[n25] = true;
                need = true;
            }
        }
        let mut guard = 0;
        while need && guard < 10000 {
            guard += 1;
            let pick = rng.range(0, 10) as usize;
            if door[pick] {
                let ok = hell_fort_try_door(world, n24, pick, &wall_x2, &row_bot, wall_type, door_style, rng);
                door_exists2[n24][pick] = ok;
                if ok {
                    need = false;
                }
            }
        }
    }
    // `:33217-33256`: the horizontal platform strips at every internal room
    // boundary (a `PlaceTile(19, style 13)` run at `array3[num27]`) plus the
    // extra inner vertical-door attempts (`Next(3)` on a right-hand
    // neighbour). Both draw even when they place nothing.
    for n26 in 0..5 {
        for n27 in 0..10 {
            if !rooms[n26][n27] || !trap_in_world(world, wall_x2[n26], row_bot[n27], 10) {
                continue;
            }
            if n27 > 0 && rooms[n26][n27 - 1] {
                let mut n28 = rng.range(wall_x[n26] + 2, wall_x2[n26] - 1);
                let mut n29 = rng.range(wall_x[n26] + 2, wall_x2[n26] - 1);
                let mut guard = 0;
                while n29 - n28 < 2 || n29 - n28 > 5 {
                    n28 = rng.range(wall_x[n26] + 2, wall_x2[n26] - 1);
                    n29 = rng.range(wall_x[n26] + 2, wall_x2[n26] - 1);
                    guard += 1;
                    if guard > 10000 {
                        break;
                    }
                }
                if guard > 10000 {
                    break;
                }
                let mut x = n28;
                while x <= n29
                    && x >= 20
                    && x <= world.width - 20
                    && trap_in_world(world, x, row_top[n27], 5)
                {
                    if let Some(t) = world.tile_mut(x, row_top[n27]) {
                        t.flags &= !FLAG_ACTIVE;
                    }
                    trap_place_tile(world, x, row_top[n27], 19, 13, true, rng);
                    if let Some(t) = world.tile_mut(x, row_top[n27]) {
                        t.wall = wall_type;
                    }
                    x += 1;
                }
            }
            if n26 < 4 && rooms[n26 + 1][n27] && rng.range(0, 3) == 0 {
                // The C# calls the explicit `(x, y)` overload once here — no
                // random row pick and no retry loop (`:33251-33255`).
                hell_fort_try_door(world, n26, n27, &wall_x2, &row_bot, wall_type, door_style, rng);
            }
        }
    }
    // `:33258-33324`: the outer-left / outer-right / bottom doors, each a
    // first-live-band scan with the 3-row clearance probe.
    let mut found = false;
    for n32 in 0..5 {
        let mut live = [false; 10];
        for n33 in 0..10 {
            if rooms[n32][n33] {
                found = true;
                live[n33] = true;
            }
        }
        if !found {
            continue;
        }
        let mut need = false;
        for n34 in 0..10 {
            if live[n34] {
                let clear = [-1i32, -2, -3].iter().all(|d| {
                    !world
                        .tile(wall_x[n32] - 1, row_bot[n34] + d)
                        .is_some_and(|t| t.active() || t.liquid > 0)
                });
                if clear {
                    need = true;
                } else {
                    live[n34] = false;
                }
            }
        }
        let mut guard = 0;
        while need && guard < 10000 {
            guard += 1;
            let pick = rng.range(0, 10) as usize;
            if live[pick] {
                let ok = hell_fort_try_door(world, n32, pick, &wall_x, &row_bot, 0, door_style, rng);
                door_exists[n32][pick] = ok;
                if ok {
                    need = false;
                }
            }
        }
        break;
    }
    let mut found = false;
    for n35 in (0..5).rev() {
        let mut live = [false; 10];
        for n36 in 0..10 {
            if rooms[n35][n36] {
                found = true;
                live[n36] = true;
            }
        }
        if !found {
            continue;
        }
        let mut need = false;
        for n37 in 0..10 {
            if live[n37] {
                let clear = [-1i32, -2, -3].iter().all(|d| {
                    !world
                        .tile(wall_x2[n35] + 1, row_bot[n37] + d)
                        .is_some_and(|t| t.active() || t.liquid > 0)
                });
                if clear {
                    need = true;
                } else {
                    live[n37] = false;
                }
            }
        }
        let mut guard = 0;
        while need && guard < 10000 {
            guard += 1;
            let pick = rng.range(0, 10) as usize;
            if live[pick] {
                let ok = hell_fort_try_door(world, n35, pick, &wall_x2, &row_bot, 0, door_style, rng);
                door_exists2[n35][pick] = ok;
                if ok {
                    need = false;
                }
            }
        }
        break;
    }
    // `:33325-33384`: the bottom-row platform run (a `PlaceTile(19, 13)`
    // strip under one random row band). Kept as the C# draw order.
    let mut found = false;
    for n38 in 0..10 {
        let mut live = [false; 5];
        for n39 in 0..5 {
            if rooms[n39][n38] {
                found = true;
                live[n39] = true;
            }
        }
        if !found {
            continue;
        }
        let mut go = true;
        while go {
            let pick = rng.range(0, 5) as usize;
            if !live[pick] {
                continue;
            }
            let lo = wall_x[pick] + 2;
            let hi = wall_x2[pick] - 1;
            if hi <= lo {
                go = false;
                break;
            }
            let mut n41 = rng.range(lo, hi);
            let mut n42 = rng.range(lo, hi);
            let mut guard = 0;
            while n42 - n41 < 2 || n42 - n41 > 5 {
                n41 = rng.range(lo, hi);
                n42 = rng.range(lo, hi);
                guard += 1;
                if guard > 10000 {
                    break;
                }
            }
            if guard > 10000 {
                go = false;
                break;
            }
            let mut clear = true;
            // `:33366-33372`: `num44 >= 10 && num44 <= Main.maxTilesX - 10`
            // is part of the `for` head, so the span is clipped/skipped as
            // [`hell_fort_platform_span`] models it (no y bound).
            let span = hell_fort_platform_span(world.width, n41, n42);
            if let Some((lo, hi)) = span {
                for x in lo..=hi {
                    if world
                        .tile(x, row_top[n38] - 1)
                        .is_some_and(|t| t.active() || t.liquid > 0)
                    {
                        clear = false;
                    }
                }
            }
            if clear {
                if let Some((lo, hi)) = span {
                    for x in lo..=hi {
                        if let Some(t) = world.tile_mut(x, row_top[n38]) {
                            t.flags &= !FLAG_ACTIVE;
                        }
                        trap_place_tile(world, x, row_top[n38], 19, 13, true, rng);
                    }
                }
            }
            go = false;
        }
        break;
    }
    // `:33385-33401`: the wall-crumble pass — every live room cell without a
    // door on its left / right border gets a random vertical bite out of that
    // border when the one-tile-outside probe column is wall-, liquid- and
    // solid-free (`HellFort_CanCrumbleWall` `:33404-33428`,
    // `_AttemptToCrumbleWall` `:33430-33452`).
    for n46 in 0..5 {
        for n47 in 0..10 {
            if !rooms[n46][n47] {
                continue;
            }
            if !door_exists[n46][n47]
                && hell_fort_can_crumble_wall(world, -1, n46, n47, &wall_x, &row_top, &row_bot, rng)
            {
                hell_fort_attempt_to_crumble_wall(
                    world, n46, n47, &wall_x, &row_top, &row_bot, rng,
                );
            }
            if !door_exists2[n46][n47]
                && hell_fort_can_crumble_wall(world, 1, n46, n47, &wall_x2, &row_top, &row_bot, rng)
            {
                hell_fort_attempt_to_crumble_wall(
                    world, n46, n47, &wall_x2, &row_top, &row_bot, rng,
                );
            }
        }
    }
}

/// `HellFort_AttemptToPlaceDoor(doorX, doorY)` (`WorldGen.cs:33470-33488`):
/// the two `SolidTile(..., noDoors: true)` probes (a door tile reads
/// non-solid), then the 3-row clearance + the `PlaceTile(10)` door.
fn hell_fort_try_door(
    world: &mut World,
    x: usize,
    y: usize,
    door_x: &[i32; 5],
    door_y: &[i32; 10],
    wall_type: u16,
    door_style: i32,
    rng: &mut super::Rng,
) -> bool {
    let dx = door_x[x];
    let dy = door_y[y];
    if !trap_in_world(world, dx, dy, 10)
        || !trap_solid_no_doors(world, dx, dy - 4, true)
        || !trap_solid_no_doors(world, dx, dy, true)
    {
        return false;
    }
    for k in 1..=3 {
        if let Some(t) = world.tile_mut(dx, dy - k) {
            t.flags &= !FLAG_ACTIVE;
            if wall_type > 0 {
                t.wall = wall_type;
            }
        }
    }
    trap_place_tile(world, dx, dy - 1, 10, door_style, false, rng);
    true
}

/// `HellFort_CanCrumbleWall(dir, x, y, wallX, wallTop, wallBottom)`
/// (`WorldGen.cs:33404-33428`): the `Next(2)` gate, then a probe of the
/// column one tile outside the band (`dir` = -1 / +1) over the room's rows.
/// Any wall, liquid or `SolidTile` there refuses the bite.
fn hell_fort_can_crumble_wall(
    world: &World,
    dir: i32,
    x: usize,
    y: usize,
    wall_x: &[i32; 5],
    wall_top: &[i32; 10],
    wall_bottom: &[i32; 10],
    rng: &mut super::Rng,
) -> bool {
    if rng.range(0, 2) == 0 {
        return false;
    }
    let num = wall_x[x];
    let num2 = wall_top[y];
    let num3 = wall_bottom[y] - num2;
    if !trap_in_world(world, num, num2, 10) {
        return false;
    }
    let num4 = num + dir;
    for i in 1..num3 {
        let num5 = num2 + i;
        let Some(t) = world.tile(num4, num5) else {
            return false;
        };
        if t.wall > 0 || t.liquid > 0 || trap_solid(world, num4, num5, true) {
            return false;
        }
    }
    true
}

/// `HellFort_AttemptToCrumbleWall(x, y, wallX, wallTop, wallBottom)`
/// (`WorldGen.cs:33430-33452`): the `NextFloat` + `Next(2)` vertical span,
/// then `ClearTile()` (`ClearSlope` + active(false) + inActive(false),
/// `Tile.cs:44-49`) on every active border cell it covers.
fn hell_fort_attempt_to_crumble_wall(
    world: &mut World,
    x: usize,
    y: usize,
    wall_x: &[i32; 5],
    wall_top: &[i32; 10],
    wall_bottom: &[i32; 10],
    rng: &mut super::Rng,
) {
    let num = wall_x[x];
    let num2 = wall_top[y];
    let num3 = wall_bottom[y];
    let num4 = num3 - num2;
    let num5 = num2 + 1;
    let mut num6 = num5 + ((num4 - 3) as f32 * rng.next_f64() as f32) as i32;
    num6 += rng.range(0, 2);
    if num6 - num5 < 2 {
        num6 = num5 + 2;
    }
    num6 = num6.min(num3 - 1);
    for i in num5..=num6 {
        if let Some(t) = world.tile_mut(num, i) {
            if t.active() {
                t.set_slope(0);
                t.flags &= !FLAG_HALF_BRICK;
                t.flags &= !FLAG_ACTIVE;
                t.flags &= !FLAG_INACTIVE;
            }
        }
    }
}

// --- W4-g38 C2: the Traps pass ------------------------------------------------
//
// `WorldGen.cs:18786-18916` (`GenPassNameID.Traps`) + `placeTrap`
// (`:8870-9465`) + `PlaceSandTrap` (`:35878-36155`) + `placeTNTBarrel`
// (`:8834-8855`). The dart/boulder/explosive/geyser traps on cave floors, the
// no-traps-seed TNT barrels, and the underground-desert sand traps.
//
// Deviations (documented, all flag-gated or port-model seams — a classic
// world draws exactly the C# schedule):
// - `Main.tileSolid[379] = false` for the pass (`:18790`, restored
//   `:18914`) and the `SetBoulderSolidity` toggles (`:11035-11046`) ride
//   pass-local flags: [`trap_solid_window`] / [`trap_solid2_window`] /
//   [`trap_solid2_tile_window`] carry the Traps-pass 379 window and the
//   `boulder_solid` parameter carries the boulder window. Outside the pass
//   ([`trap_solid`], the HellFort `SolidTile` probes `:33472`/`:33422`) the
//   bubble 379 is solid through `TILE_SOLID` (`Main.cs:9754`).
// - `WorldGen.placingTraps` (`:18791`/`:18913`) is a UI-only flag
//   (`UIWorldLoad.cs:93`/`:108`) — no worldgen tile/RNG effect, not ported.
// - `Main.starGame` / `starGameMath` (`:18806-18808`) is the runtime
//   star-count joke seed, not a worldgen option — skipped (no draw).
// - `placeTrap_CanContinue`'s dual-dungeon bounds arm (`:8863`) is ported in
//   [`trap_can_continue`] (`MicroSeedFlags::DUAL_DUNGEONS` + every
//   potential-dungeon rect `InAnyPotentialDungeonBounds` iterates, both
//   dungeon sides on dualDungeons; the flag is false during the worldgen Traps pass —
//   `GenVars.cs:206` default + `DungeonGlobalTraps.cs:154` reset).
// - `trapDiag[type, 0/1]` counters (`:4255`) are diagnostics only — no port
//   state.
// - the drunk `Thread.Sleep(10)` delay loop (`:18896-18908`) draws nothing
//   and writes nothing — not ported.
// - `SquareTileFrame` re-frames ride the post-pipeline seam (the d106
//   convention); `KillTile` uses the generation-time strip
//   (`ocean.rs:1907`/`wavy.rs:57`).

/// `TileID.Sets.Boulders` (`TileID.cs:504`) — the kinds `SetBoulderSolidity`
/// toggles and the boulder-trap family upgrades between.
const TRAP_BOULDERS: [u16; 10] = [138, 484, 664, 665, 711, 712, 713, 714, 715, 716];

/// `WorldGen.InWorld(x, y, fluff)` (`WorldGen.cs:9640-9647`).
#[inline]
fn trap_in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// `WorldGen.SolidTile(int, int)` (`WorldGen.cs:70872-70893`): active +
/// `Main.tileSolid[type]` + `!tileSolidTop[type]` + `!halfBrick` + `slope == 0`
/// + `!inActive`. `boulder_solid` is the port's `SetBoulderSolidity` window
/// (`:11035-11046`, false while a trap placement drops boulder solidity);
/// the Traps-pass `Main.tileSolid[379] = false` window (`:18790`) is the
/// separate [`trap_solid_window`] wrapper, so callers outside the pass (the
/// HellFort `SolidTile` probes) keep the default `tileSolid[379] = true`
/// (`Main.cs:9754`, restored `:18914`). Out-of-bounds reads false (the C#
/// catch); the walks guard bounds before calling.
fn trap_solid(world: &World, x: i32, y: i32, boulder_solid: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if !boulder_solid && TRAP_BOULDERS.contains(&t.kind) {
        return false;
    }
    // SmoothWorld clears 190/192 until the Piles tail restores them; Reset
    // clears 659 for the whole pass loop (`WorldGen.cs:11511`).
    if (t.kind == 190 && !world.tile_solid_190)
        || (t.kind == 192 && !world.tile_solid_192)
        || (t.kind == 659 && !world.tile_solid_659)
    {
        return false;
    }
    t.active()
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
}

/// [`trap_solid`] under the Traps pass's `Main.tileSolid[379] = false`
/// window (`WorldGen.cs:18790`): the bubble 379 reads non-solid for the pass.
fn trap_solid_window(world: &World, x: i32, y: i32, boulder_solid: bool) -> bool {
    !world.tile(x, y).is_some_and(|t| t.kind == 379)
        && trap_solid(world, x, y, boulder_solid)
}

/// `WorldGen.SolidTile(i, j, noDoors: true)` (`WorldGen.cs:70882-70885`):
/// a door (type 10) never reads solid.
fn trap_solid_no_doors(world: &World, x: i32, y: i32, boulder_solid: bool) -> bool {
    !world.tile(x, y).is_some_and(|t| t.kind == 10)
        && trap_solid(world, x, y, boulder_solid)
}

/// `WorldGen.SolidTile2(int, int)` (`WorldGen.cs:71253-71270`): the
/// platform half-brick/top-slope exemption OR slope 0.
fn trap_solid2(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if (t.kind == 190 && !world.tile_solid_190)
        || (t.kind == 192 && !world.tile_solid_192)
        || (t.kind == 659 && !world.tile_solid_659)
    {
        return false;
    }
    t.active()
        && td::TILE_SOLID.has(t.kind)
        && ((td::SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope()))
            || t.slope() == 0)
        && !t.half_brick()
        && !t.inactive()
}

/// [`trap_solid2`] under the Traps pass's `Main.tileSolid[379] = false`
/// window (`WorldGen.cs:18790`).
fn trap_solid2_window(world: &World, x: i32, y: i32) -> bool {
    !world.tile(x, y).is_some_and(|t| t.kind == 379) && trap_solid2(world, x, y)
}

/// `WorldGen.SolidTile2(Tile)` (`WorldGen.cs:70895-70927`) — the `Place2x2`
/// floor overload: no platform exemption, no solid-top exclusion.
fn trap_solid2_tile(t: &Tile) -> bool {
    t.active() && td::TILE_SOLID.has(t.kind) && t.slope() == 0 && !t.half_brick() && !t.inactive()
}

/// [`trap_solid2_tile`] under the Traps pass's `Main.tileSolid[379] = false`
/// window (`WorldGen.cs:18790`): the bubble reads non-solid for the pass.
fn trap_solid2_tile_window(t: &Tile) -> bool {
    t.kind != 379 && trap_solid2_tile(t)
}

/// `WorldGen.PlatformProperTopFrame` (`WorldGen.cs:70914-70927`) — the flat
/// platform frame bands (width 18, `TileObjectData.PlatformFrameWidth`).
fn trap_platform_proper_top_frame(frame_x: i16) -> bool {
    let num = i32::from(frame_x) / 18;
    (0..=7).contains(&num) || (12..=16).contains(&num) || (25..=26).contains(&num)
}

/// `WorldGen.SolidTileAllowBottomSlope(int, int)` (`WorldGen.cs:70928-70960`):
/// out-of-world reads solid; active + (solid || solidTop) + (!topSlope ||
/// platform-proper-frame) + !halfBrick + !inActive.
fn trap_solid_allow_bottom_slope(world: &World, x: i32, y: i32) -> bool {
    if !trap_in_world(world, x, y, 0) {
        return true;
    }
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && t.kind != 379
        && !(t.kind == 190 && !world.tile_solid_190)
        && !(t.kind == 192 && !world.tile_solid_192)
        && !(t.kind == 659 && !world.tile_solid_659)
        && (td::TILE_SOLID.has(t.kind) || td::TILE_SOLID_TOP.has(t.kind))
        && (!t.top_slope()
            || (td::SET_PLATFORMS.has(t.kind) && trap_platform_proper_top_frame(t.frame_x)))
        && !t.half_brick()
        && !t.inactive()
}

/// `WorldGen.placeTrap_CanContinue` (`WorldGen.cs:8857-8868`) — the
/// unbreakable wall 350 blocks the walk, and on a `dualDungeons` world a
/// point inside the potential dungeon bounds is refused while
/// `GenVars.DualDungeon_AllowTrapGenerationInDungeon` is false (the value
/// during the worldgen Traps pass: the `GenVars.cs:206` default and the
/// `DungeonGlobalTraps.cs:154` reset are both false).
fn trap_can_continue(world: &World, x: i32, y: i32) -> bool {
    if !world.tile(x, y).is_some_and(|t| t.wall != 350) {
        return false;
    }
    if world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS)
        && in_any_potential_dungeon_bounds(world, x, y, 0)
    {
        return false;
    }
    true
}

/// `Tile.nactive()` — active and not actuated.
fn trap_nactive(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x, y)
        .is_some_and(|t| t.active() && !t.inactive())
}

/// `WorldGen.IsTileNearby` (`WorldGen.cs:8810-8832`) — step 1 except tile
/// 235 (step 3); the traps pass never asks for 235.
fn trap_is_tile_nearby(world: &World, x: i32, y: i32, kind: u16, distance: i32) -> bool {
    let step = if kind == 235 { 3 } else { 1 };
    let mut i = x - distance;
    while i <= x + distance {
        for j in (y - distance)..=(y + distance) {
            if trap_in_world(world, i, j, 0)
                && world.tile(i, j).is_some_and(|t| t.active() && t.kind == kind)
            {
                return true;
            }
        }
        i += step;
    }
    false
}

/// `WorldGen.AreAnyTilesInSetNearby` (`WorldGen.cs:8735-8752`) over the
/// boulder set.
fn trap_boulder_nearby(world: &World, x: i32, y: i32, distance: i32) -> bool {
    for i in (x - distance)..=(x + distance) {
        for j in (y - distance)..=(y + distance) {
            if trap_in_world(world, i, j, 0)
                && world
                    .tile(i, j)
                    .is_some_and(|t| t.active() && TRAP_BOULDERS.contains(&t.kind))
            {
                return true;
            }
        }
    }
    false
}

/// `WorldGen.CanGeneratePressurePlateAt` (`WorldGen.cs:11055-11075`).
fn trap_can_pressure_plate(world: &World, x: i32, y: i32) -> bool {
    if !trap_in_world(world, x, y, 3) {
        return false;
    }
    if !trap_solid_allow_bottom_slope(world, x, y + 1) {
        return false;
    }
    let Some(below) = world.tile(x, y + 1) else {
        return false;
    };
    if TRAP_BOULDERS.contains(&below.kind) {
        return false;
    }
    if below.wall == 350 {
        return false;
    }
    true
}

/// `WorldGen.KillTile`'s generation-time strip (`WorldGen.cs:64485-64548`,
/// the `isGeneratingOrLoadingWorld → noItem` path; `ocean.rs:1907`): the
/// 51-on-wall-62 `Next(4)` draw (`:64485`), the `active(false)`,
/// `halfBrick(false)`, frames -1, `ClearBlockPaintAndCoating()` and
/// `frameNumber(0)` core (`:64514-64519`), the `netMode != 1` liquid arms
/// (`:64522-64536`, with their `Next(2)` draws), the `TruncatesWalls`
/// `SquareWallFrame` (`:64542-64545`), then `type = 0` and
/// `inActive(false)` (`:64546-64547`). The 419 logic-lamp poke is app-side
/// wiring (as in `surface.rs::kill_at`); the item-drop / net arms and the
/// trailing `SquareTileFrame` refit do not exist in the port's worldgen.
fn trap_kill(world: &mut World, x: i32, y: i32, rng: &mut super::Rng) {
    if !trap_in_world(world, x, y, 0) {
        return;
    }
    let i = world.index(x, y);
    let t = &world.tiles[i];
    if !t.active() {
        return;
    }
    let kind = t.kind;
    let wall = t.wall;
    // `:64485-64488`: the 51-on-wall-62 noItem roll still draws during
    // generation (`noItem` is already forced true there; the stream burn is
    // the effect).
    if kind == 51 && wall == 62 {
        let _ = rng.range(0, 4);
    }
    // `:64514-64519`: active(false), halfBrick(false), frameX/Y = -1,
    // ClearBlockPaintAndCoating(), frameNumber(0).
    {
        let t = &mut world.tiles[i];
        t.flags &= !FLAG_ACTIVE;
        t.flags &= !FLAG_HALF_BRICK;
        t.flags &= !crate::tile::FLAG_INACTIVE;
        t.set_slope(0);
        t.frame_x = -1;
        t.frame_y = -1;
        t.set_paint(0);
        t.flags &= !crate::tile::FLAG_FULLBRIGHT;
    }
    world.set_invisible_block(x, y, false);
    world.set_frame_number(i, 0);
    // `:64520-64536`: the `netMode != 1` liquid arms read the original type
    // before the `:64546` clear; the short-circuit order is C#.
    let get_good = world.seeds.contains(SeedFlags::FOR_THE_WORTHY);
    if kind == 58 && y > world.height - 200 {
        // `:64522-64526`: hellstone below `Main.UnderworldLayer`.
        let t = &mut world.tiles[i];
        t.liquid = 128;
        t.set_liquid_kind(LiquidKind::Lava);
    } else if kind == 230 && get_good && rng.range(0, 2) == 0 {
        // `:64527-64531`: crispy honey on a good world.
        let t = &mut world.tiles[i];
        t.liquid = 128;
        t.set_liquid_kind(LiquidKind::Lava);
    } else if kind != 0
        && (kind as usize) < td::TILE_COUNT
        && (kind == 147 || kind == 224 || td::SET_ICES.has(kind))
        && get_good
        && world.seeds.contains(SeedFlags::REMIX)
        && !world.seeds.contains(SeedFlags::DRUNK)
        && rng.range(0, 2) == 0
    {
        // `:64532-64536`: good-world remix ice melt.
        let t = &mut world.tiles[i];
        t.liquid = 64;
        t.set_liquid_kind(LiquidKind::Water);
    }
    // `:64538-64545`: the 419 logic-lamp poke is app-side wiring (the
    // pipeline has no wiring pool, same as `surface.rs::kill_at`);
    // `TruncatesWalls` takes the radius-1 wall reframe.
    if kind != 419 && td::SET_TRUNCATES_WALLS.has(kind) {
        let _ = crate::framing::reframe_walls_area(world, x, y, 1, true);
    }
    let t = &mut world.tiles[i];
    t.kind = 0;
    t.flags &= !crate::tile::FLAG_INACTIVE;
}

/// `WorldGen.Place1x1` (`WorldGen.cs:45626-45673`), the default style branch
/// the pressure plate 135 / explosive 141 ride: `InWorld(x, y, 2)`, the
/// mechanism-on-boulder veto, a `SolidTile2` floor and an empty cell, then
/// active + kind + `frameY = 18 * style` (frameX keeps its cleared 0).
fn trap_place_1x1(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if !trap_in_world(world, x, y, 2) {
        return;
    }
    let below_kind = world.tile(x, y + 1).map(|t| t.kind).unwrap_or(0);
    let mechanism = td::SET_IS_A_MECHANISM.has(kind);
    let veto_ok = !mechanism || !TRAP_BOULDERS.contains(&below_kind);
    if !veto_ok || !trap_solid2_window(world, x, y + 1) {
        return;
    }
    if world.tile(x, y).is_some_and(|t| t.active()) {
        return;
    }
    let i = world.index(x, y);
    let t = &mut world.tiles[i];
    t.flags |= FLAG_ACTIVE;
    t.kind = kind;
    t.frame_y = (18 * style) as i16;
}

/// `WorldGen.Place2x2` (`WorldGen.cs:51859-51948`), the boulder /
/// TNT-barrel body: the 5-tile bounds gate, the 2×2 body `(x-1..x, y-1..y)`
/// empty, both floor columns `nactive && (SolidTile2(Tile) || tileTable)`,
/// then the 2×2 at `(x-1, y-1)` with `frameX = k*18`,
/// `frameY = style*num + l*18` (`num` 38 for the 172 boulder, else 36).
fn trap_place_2x2(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    for i in (x - 1)..x + 1 {
        for j in (y - 1)..y + 1 {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                return;
            }
        }
        let Some(below) = world.tile(i, y + 1) else {
            return;
        };
        if !crate::tileobject::nactive(below)
            || (!trap_solid2_tile_window(below) && !crate::tileobject::is_tile_table(below.kind))
        {
            return;
        }
    }
    let num = if kind == 172 { 38 } else { 36 };
    for k in 0..2 {
        for l in 0..2 {
            let i = world.index(x - 1 + k, y - 1 + l);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.frame_x = (k * 18) as i16;
            t.frame_y = (style * num + l * 18) as i16;
            t.kind = kind;
        }
    }
}

/// `WorldGen.PlaceDoor(i, j, type, style)` (`WorldGen.cs:32083-32113`): the
/// 1×3 door around its middle row `j`, gated by a `nactive` solid tile two
/// rows above (`:32091`) and `SolidTile(i, j + 2)`, then three active
/// type-10 rows at `j-1`/`j`/`j+1` with `frameY = 54*(style%36)+{0,18,36}`
/// and `frameX = 54*(style/36) + Next(3)*18` (one draw per row).
fn trap_place_door(
    world: &mut World,
    i: i32,
    j: i32,
    style: i32,
    rng: &mut super::Rng,
) -> bool {
    if !trap_in_world(world, i, j - 2, 0) || !trap_in_world(world, i, j + 2, 0) {
        return false;
    }
    let top_ok = world
        .tile(i, j - 2)
        .is_some_and(|t| t.active() && !t.inactive() && td::TILE_SOLID.has(t.kind));
    if !top_ok || !trap_solid(world, i, j + 2, true) {
        return false;
    }
    let num = style / 36;
    let num2 = style % 36;
    let num3 = 54 * num;
    let num4 = 54 * num2;
    for row in -1..=1 {
        let i2 = world.index(i, j + row);
        let t = &mut world.tiles[i2];
        t.flags |= FLAG_ACTIVE;
        t.kind = 10;
        t.frame_y = (num4 + (row + 1) * 18) as i16;
        t.frame_x = (num3 + rng.range(0, 3) * 18) as i16;
    }
    true
}

/// `WorldGen.PlaceTile(i, j, kind, mute, forced, -1, style)`
/// (`WorldGen.cs:59939-60891`), the slice the Traps pass runs for kinds
/// {1, 135, 137, 141, 138/484/664/711-716, 654}: the gen-time entry gate
/// (`forced || EmptyTile || !tileSolid[kind]` — no players/NPCs at gen, so
/// `EmptyTile = !active`), the inactive-cell `Clear(Tile|TilePaint|Slope)`,
/// the per-kind dispatch, and the `result = tile.active()` tail. The
/// `SquareTileFrame` re-frame rides the post-pipeline seam. Returns whether
/// the cell ended active.
fn trap_place_tile(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    forced: bool,
    rng: &mut super::Rng,
) -> bool {
    if !trap_in_world(world, x, y, 0) {
        return false;
    }
    let active = world.tile(x, y).is_some_and(|t| t.active());
    // `:59970` entry — the moss/grass special arms are other kinds' paths.
    if !(forced || !active || !td::TILE_SOLID.has(kind)) {
        return false;
    }
    if kind == 4 {
        // `:60395-60438` — the torch arm carries its own Clear/reset + liquid
        // and support gates (`edit::place_torch`).
        return crate::edit::place_torch(world, x, y, style);
    }
    // `:60072`: an inactive cell clears tile + paint/coating + slope.
    if !active {
        let i = world.index(x, y);
        let t = &mut world.tiles[i];
        t.kind = 0;
        t.flags &= !FLAG_ACTIVE;
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_paint(0);
        t.flags &= !crate::tile::FLAG_FULLBRIGHT;
        t.set_slope(0);
        t.flags &= !FLAG_HALF_BRICK;
        world.set_invisible_block(x, y, false);
    } else if td::SET_RESETS_HALF_BRICK_PLACEMENT_ATTEMPT.has(kind)
        && !world
            .tile(x, y)
            .is_some_and(|t| crate::tileobject::frame_important(t.kind))
    {
        // `:60074-60079`: `ResetsHalfBrickPlacementAttempt[num] &&
        // (!tile.active() || !Main.tileFrameImportant[tile.type])` — the
        // active branch reads the existing cell's frame-important flag.
        let i = world.index(x, y);
        let t = &mut world.tiles[i];
        t.flags &= !FLAG_HALF_BRICK;
        t.frame_y = 0;
        t.frame_x = 0;
    }
    // The dispatch (`:60347-60352` dart, `:60726-60736` 135/141, the
    // default block).
    match kind {
        137 => {
            // `:60347-60352`: active + type + frameY = 18*style.
            let i = world.index(x, y);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.kind = 137;
            t.frame_y = (18 * style) as i16;
        }
        135 | 141 => trap_place_1x1(world, x, y, kind, style),
        138 | 484 | 664 | 711 | 712 | 713 | 714 | 715 | 716 | 654 => {
            trap_place_2x2(world, x, y, kind, style);
        }
        14 | 87 | 88 | 89 => super::place_helpers::place_3x2(world, x, y, kind, style),
        15 => super::place_helpers::place_1x2(world, rng, x, y, kind, style),
        18 => super::place_helpers::place_2x1(world, x, y, kind, style),
        19 | 380 => {
            // `:60818-60827`: platform style row `frameY = 18 * style`.
            let i = world.index(x, y);
            let t = &mut world.tiles[i];
            t.frame_y = (18 * style) as i16;
            t.flags |= FLAG_ACTIVE;
            t.kind = kind;
        }
        10 => {
            // `:60440-60479`: the door arm (anchor probe, PlaceDoor, and the
            // downward fallback that returns false when neither fits).
            if !trap_in_world(world, x, y - 3, 0) || !trap_in_world(world, x, y + 3, 0) {
                return false;
            }
            let active_at = |w: &World, yy: i32| w.tile(x, yy).is_some_and(|t| t.active());
            let solid_kind = |w: &World, yy: i32| {
                w.tile(x, yy).is_some_and(|t| td::TILE_SOLID.has(t.kind))
            };
            if !active_at(world, y - 1)
                && !active_at(world, y - 2)
                && active_at(world, y - 3)
                && solid_kind(world, y - 3)
            {
                trap_place_door(world, x, y - 1, style, rng);
            } else if active_at(world, y + 1)
                || active_at(world, y + 2)
                || !active_at(world, y + 3)
                || !solid_kind(world, y + 3)
            {
                return false;
            } else {
                trap_place_door(world, x, y + 1, style, rng);
            }
        }
        33 => super::place_helpers::place_on_table_1x1(world, rng, x, y, 33, style),
        34 => super::dungeon_features::place_chand(world, x, y, 34, style),
        42 => super::dungeon_features::place_1x2_top(world, x, y, 42, style),
        91 => super::dungeon_features::place_banner(world, x, y, 91, style),
        93 => super::place_helpers::place_1x_x(world, x, y, kind, style),
        100 => super::place_helpers::place_2x2(world, x, y, kind, style),
        101 => super::place_helpers::place_3x4(world, x, y, kind, style),
        104 | 105 => super::place_helpers::place_2x_x(world, x, y, kind, style),
        240 => super::place_helpers::place_3x3_wall(world, x, y, 240, style),
        242 => super::place_helpers::place_6x4_wall(world, x, y, 242, style),
        245 => super::place_helpers::place_2x3_wall(world, x, y, 245, style),
        246 => super::place_helpers::place_3x2_wall(world, x, y, 246, style),
        _ => {
            // The default block (`:60831-60845`): active + type (the
            // 53/396/397 paint arms are other kinds').
            let i = world.index(x, y);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.kind = kind;
        }
    }
    world.tile(x, y).is_some_and(|t| t.active())
}

/// The red-wire staircase walk (`WorldGen.cs:9180-9201` and peers): x first,
/// then y, laying the red bit at every step (`Main.tile[..].wire(true)`).
fn trap_wire_walk(world: &mut World, x0: i32, y0: i32, x1: i32, y1: i32) {
    let (mut wx, mut wy) = (x0, y0);
    while wx != x1 || wy != y1 {
        world.wires.set(wx, wy, crate::wiring::WireColor::Red, true);
        if wx > x1 {
            wx -= 1;
        }
        if wx < x1 {
            wx += 1;
        }
        world.wires.set(wx, wy, crate::wiring::WireColor::Red, true);
        if wy > y1 {
            wy -= 1;
        }
        if wy < y1 {
            wy += 1;
        }
        world.wires.set(wx, wy, crate::wiring::WireColor::Red, true);
    }
}

/// `Main.tileDungeon` (`Main.cs:7992-7997`) — the six dungeon brick kinds the
/// boulder-trap headroom veto reads.
const TRAP_DUNGEON_TILES: [u16; 6] = [41, 43, 44, 677, 678, 679];
/// `Main.wallDungeon` (`Main.cs:10598-10606`) — the ghoulder proximity scan.
const TRAP_DUNGEON_WALLS: [u16; 9] = [7, 8, 9, 94, 95, 96, 97, 98, 99];
/// `Main.tileCracked` (`Main.cs:7190-7192`) — the dart-trap wall search.
const TRAP_CRACKED: [u16; 3] = [481, 482, 483];

/// `WorldGen.closeEnoughToSpidersToSpawnSpiderBoulder`
/// (`WorldGen.cs:8778-8792`): wall 62 within 80, step 3.
fn trap_near_spiders(world: &World, x: i32, y: i32) -> bool {
    let mut i = x - 80;
    while i <= x + 80 {
        let mut j = y - 80;
        while j <= y + 80 {
            if trap_in_world(world, i, j, 0) && world.tile(i, j).is_some_and(|t| t.wall == 62) {
                return true;
            }
            j += 3;
        }
        i += 3;
    }
    false
}

/// `WorldGen.closeEnoughToDungeonToSpawnGhoulder`
/// (`WorldGen.cs:8754-8776`): the dungeon-side half gate, then a dungeon wall
/// within 1000, step 10. `dungeon_side` is −1 Left / +1 Right (the port's
/// `spans().dungeon_x` half, `DungeonSide.cs:13-15`).
fn trap_near_dungeon(world: &World, x: i32, y: i32, dungeon_side: i32) -> bool {
    if dungeon_side <= -1 && x > world.width / 2 {
        return false;
    }
    if dungeon_side >= 1 && x < world.width / 2 {
        return false;
    }
    let mut i = x - 1000;
    while i <= x + 1000 {
        let mut j = y - 1000;
        while j <= y + 1000 {
            if trap_in_world(world, i, j, 0)
                && world
                    .tile(i, j)
                    .is_some_and(|t| TRAP_DUNGEON_WALLS.contains(&t.wall))
            {
                return true;
            }
            j += 10;
        }
        i += 10;
    }
    false
}

/// `WorldGen.closeEnoughToLavaToSpawnLavaBoulder`
/// (`WorldGen.cs:8794-8808`): lava within 60, step 3.
fn trap_near_lava(world: &World, x: i32, y: i32) -> bool {
    let mut i = x - 60;
    while i <= x + 60 {
        let mut j = y - 60;
        while j <= y + 60 {
            if trap_in_world(world, i, j, 0)
                && world
                    .tile(i, j)
                    .is_some_and(|t| t.liquid > 0 && t.flags & FLAG_LIQUID_LAVA != 0)
            {
                return true;
            }
            j += 3;
        }
        i += 3;
    }
    false
}

/// The seed-flag bundle the Traps pass reads (the `WorldGen.*WorldGen`
/// booleans, `WorldGen.cs:11115-11123`).
#[derive(Clone, Copy)]
struct TrapSeeds {
    no_traps: bool,
    get_good: bool,
    bees: bool,
    remix: bool,
    // The drunk delay loop (`:18767-18779`) draws/writes nothing — the flag
    // is carried for the seed-bundle parity but never read.
    #[allow(dead_code)]
    drunk: bool,
    tenth: bool,
    dont_starve: bool,
    skyblock: bool,
    poo: bool,
    /// `Main.noSpidersSeed` (`WorldGen.cs:570-572` /
    /// `SecretSeed.Variations.noSpiders`, `:305-313`): the spider-boulder
    /// roll is skipped entirely when set (the draw is NOT made).
    no_spiders: bool,
}

impl TrapSeeds {
    fn from_opts(opts: &GenOptions) -> Self {
        TrapSeeds {
            no_traps: opts.flags.contains(SeedFlags::NO_TRAPS),
            get_good: opts.flags.contains(SeedFlags::FOR_THE_WORTHY),
            bees: opts.flags.contains(SeedFlags::NOT_THE_BEES),
            remix: opts.flags.contains(SeedFlags::REMIX),
            drunk: opts.flags.contains(SeedFlags::DRUNK),
            tenth: opts.flags.contains(SeedFlags::TENTH_ANNIVERSARY),
            dont_starve: opts.flags.contains(SeedFlags::DONT_STARVE),
            skyblock: opts.flags.contains(SeedFlags::SKYBLOCK),
            poo: opts.micro_flags.contains(MicroSeedFlags::POO_EVERYWHERE),
            // `SecretSeed.Variations.noSpiders` (`WorldGen.cs:305-315`):
            // `noSpiderCaves.Enabled && !manySpiderCaves.Enabled`.
            no_spiders: opts.micro_flags.no_spiders(),
        }
    }

    /// The same bundle from the world's own seed flags — the dungeon trap pass
    /// reaches `placeTrap` from `DungeonGlobalTraps` with no `GenOptions`.
    fn from_world(world: &World) -> Self {
        let f = world.seeds;
        TrapSeeds {
            no_traps: f.contains(SeedFlags::NO_TRAPS),
            get_good: f.contains(SeedFlags::FOR_THE_WORTHY),
            bees: f.contains(SeedFlags::NOT_THE_BEES),
            remix: f.contains(SeedFlags::REMIX),
            drunk: f.contains(SeedFlags::DRUNK),
            tenth: f.contains(SeedFlags::TENTH_ANNIVERSARY),
            dont_starve: f.contains(SeedFlags::DONT_STARVE),
            skyblock: f.contains(SeedFlags::SKYBLOCK),
            poo: world.micro_seeds.contains(MicroSeedFlags::POO_EVERYWHERE),
            no_spiders: world.micro_seeds.no_spiders(),
        }
    }
}

/// `placeTrap` case 1 (`WorldGen.cs:9156-9356`) for the dungeon trap pass:
/// `DungeonGlobalTraps.Traps` calls `WorldGen.placeTrap(x, y, 0)`
/// (`DungeonGlobalTraps.cs:46`) and the No-Traps + Tenth-Anniversary roll
/// (`WorldGen.cs:8959-8962`) is NOT gated on `type == -1`, so it promotes the
/// call to the boulder trap. The seed flags come from the world, the dungeon
/// side from `Main.dungeonX` and the pet counter starts empty (only boulder
/// traps on the same seed-family advance it; the dungeon pass runs after the
/// cave passes, `WorldGen.cs:14757`).
pub(crate) fn place_trap_boulder_dungeon(
    world: &mut World,
    x2: i32,
    num: i32,
    rng: &mut super::Rng,
) -> bool {
    let seeds = TrapSeeds::from_world(world);
    let world_surface = world.world_surface;
    let dungeon_side = if world.dungeon_x > world.width / 2 { 1 } else { -1 };
    let mut boulder_pets = 0i32;
    place_trap_boulder(
        world,
        x2,
        num,
        rng,
        &seeds,
        world_surface,
        dungeon_side,
        &mut boulder_pets,
    )
}

/// `WorldGen.placeTrap(x2, y2, type)` (`WorldGen.cs:8870-9465`): the
/// dart (0) / boulder (1) / explosive (2) / geyser (3) trap at a cave-floor
/// point. `type == -1` rolls the variant; the pass always passes −1.
/// `boulder_solid` mirrors the `SetBoulderSolidity` window (true on entry).
/// `shimmer` is `GenVars.shimmerPosition` (Zero when unset).
/// Returns whether a trap placed.
#[allow(clippy::too_many_arguments)]
fn place_trap(
    world: &mut World,
    x2: i32,
    y2: i32,
    mut kind: i32,
    rng: &mut super::Rng,
    seeds: &TrapSeeds,
    world_surface: f64,
    rock_layer: f64,
    lava_line: i32,
    dungeon_side: i32,
    boulder_pets: &mut i32,
    shimmer: (i32, i32),
) -> bool {
    // `:8874-8877`: actuallyNoTrapsForRealIMeanIt reports success without
    // placing (the pass's outer gate already skips it; kept for parity).
    if !trap_can_continue(world, x2, y2) {
        return false;
    }
    // `:8883`: keep traps 100 tiles clear of the shimmer (`Vector2D.Distance`).
    let (sx, sy) = shimmer;
    let (dx, dy) = ((x2 - sx) as f64, (y2 - sy) as f64);
    if (dx * dx + dy * dy).sqrt() < 100.0 {
        return false;
    }
    let mut num = y2;
    let mut lava_here = false;
    let mut near_underworld = false;
    // `:8889-8892`: noTraps drops boulder solidity for the floor walk.
    let walk_solid = !seeds.no_traps;
    while !trap_solid_window(world, x2, num, walk_solid) {
        num += 1;
        if num > world.height - 10 {
            return false;
        }
        if !trap_can_continue(world, x2, num) {
            return false;
        }
        if num >= world.height - 300 {
            near_underworld = true;
        }
    }
    // `:8909-8912`: restore boulder solidity.
    num -= 1;
    if !seeds.no_traps && trap_is_tile_nearby(world, x2, num, 70, 20) {
        return false;
    }
    let floor_wall = world.tile(x2, num).map(|t| t.wall).unwrap_or(0);
    if floor_wall == 87 || floor_wall == 350 {
        return false;
    }
    if world
        .tile(x2, num)
        .is_some_and(|t| t.liquid > 0 && t.flags & FLAG_LIQUID_LAVA != 0)
    {
        lava_here = true;
    }
    // The variant roll (`:8930-8963`).
    if seeds.remix {
        if kind == -1 && rng.range(0, 20) == 0 {
            kind = 2;
        } else if kind == -1 && (num as f64) < rock_layer - 30.0 && rng.range(0, 3) != 0 {
            kind = 3;
        } else if kind == -1 {
            kind = rng.range(0, 2);
        }
    } else {
        if kind == -1 && rng.range(0, 20) == 0 {
            kind = 2;
        } else if kind == -1 && num > lava_line + 30 && rng.range(0, 6) != 0 {
            kind = 3;
        } else if kind == -1 {
            kind = rng.range(0, 2);
        }
        if seeds.no_traps && seeds.tenth && rng.range(0, 4) == 0 {
            kind = 1;
        }
    }
    if !trap_in_world(world, x2, num, 3) {
        return false;
    }
    if lava_here && kind != 3 {
        return false;
    }
    if near_underworld && kind != 3 {
        return false;
    }
    // The 3×3 box above the plate must be free (`:8976`) — the C# cell
    // order: rows num, num-1, num-2; cols x2, x2-1, x2+1.
    for dy in [0, -1, -2] {
        for dx in [0, -1, 1] {
            if trap_nactive(world, x2 + dx, num + dy) {
                return false;
            }
        }
    }
    if world
        .tile(x2, num + 1)
        .is_some_and(|t| t.active() && matches!(t.kind, 48 | 232))
    {
        return false;
    }
    if !trap_can_pressure_plate(world, x2, num) {
        return false;
    }
    // `:8989-9001`: a boulder near snow/ice downgrades to a dart.
    if kind == 1 {
        for i in (x2 - 3)..=(x2 + 3) {
            for j in (num - 3)..=(num + 3) {
                if world
                    .tile(i, j)
                    .is_some_and(|t| t.active() && matches!(t.kind, 147 | 161))
                {
                    kind = 0;
                }
            }
        }
    }
    if seeds.skyblock && kind == 2 {
        return false;
    }
    // `:9006-9009`: noTraps drops boulder solidity for the placement.
    let place_solid = !seeds.no_traps;
    match kind {
        0 => place_trap_dart(world, x2, num, rng, seeds, place_solid),
        1 => place_trap_boulder(
            world, x2, num, rng, seeds, world_surface, dungeon_side, boulder_pets,
        ),
        2 => place_trap_explosive(world, x2, num, rng, place_solid),
        3 => place_trap_geyser(world, x2, num, rng, seeds),
        _ => false,
    }
}

/// `placeTrap` case 0 — the dart trap (`WorldGen.cs:9012-9155`).
fn place_trap_dart(
    world: &mut World,
    x2: i32,
    num: i32,
    rng: &mut super::Rng,
    seeds: &TrapSeeds,
    boulder_solid: bool,
) -> bool {
    let num11 = num - rng.range(0, 3);
    // Walk left to the first solid/cracked cell (`:9016-9024`).
    let mut num10 = x2;
    loop {
        let stuck = trap_solid_window(world, num10, num11, boulder_solid)
            || world
                .tile(num10, num11)
                .is_some_and(|t| t.active() && TRAP_CRACKED.contains(&t.kind));
        if stuck {
            break;
        }
        num10 -= 1;
        if num10 < 0 || !trap_can_continue(world, num10, num11) {
            return false;
        }
    }
    let num12 = num10;
    // Walk right the same way (`:9026-9036`).
    num10 = x2;
    loop {
        let stuck = trap_solid_window(world, num10, num11, boulder_solid)
            || world
                .tile(num10, num11)
                .is_some_and(|t| t.active() && TRAP_CRACKED.contains(&t.kind));
        if stuck {
            break;
        }
        num10 += 1;
        if num10 >= world.width || !trap_can_continue(world, num10, num11) {
            return false;
        }
    }
    let num13 = num10;
    let left_dist = x2 - num12;
    let right_dist = num13 - x2;
    let mut left_ok = left_dist > 5 && left_dist < 50;
    let mut right_ok = right_dist > 5 && right_dist < 50;
    if left_ok && !trap_solid_window(world, num12, num11 + 1, boulder_solid) {
        left_ok = false;
    }
    if right_ok && !trap_solid_window(world, num13, num11 + 1, boulder_solid) {
        right_ok = false;
    }
    let bad = |w: &World, x: i32| {
        w.tile(x, num11)
            .is_some_and(|t| t.active() && matches!(t.kind, 10 | 48))
            || w.tile(x, num11 + 1)
                .is_some_and(|t| t.active() && matches!(t.kind, 10 | 48))
    };
    if left_ok && bad(world, num12) {
        left_ok = false;
    }
    if right_ok && bad(world, num13) {
        right_ok = false;
    }
    let (wall_x, dir) = if left_ok && right_ok {
        if rng.range(0, 2) == 0 {
            (num13, -1)
        } else {
            (num12, 1)
        }
    } else if right_ok {
        (num13, -1)
    } else if left_ok {
        (num12, 1)
    } else {
        return false;
    };
    if world.tile(wall_x, num11).is_some_and(|t| t.kind == 190) {
        return false;
    }
    if world.tile(wall_x, num11).is_some_and(|t| t.wall == 350) {
        return false;
    }
    // The plate: style 2 on a wall, else a 2..3 roll (`:9102-9109`).
    let floor_wall = world.tile(x2, num).map(|t| t.wall).unwrap_or(0);
    if floor_wall > 0 {
        trap_place_tile(world, x2, num, 135, 2, true, rng);
    } else {
        let style = rng.range(2, 4);
        trap_place_tile(world, x2, num, 135, style, true, rng);
    }
    trap_kill(world, wall_x, num11, rng);
    // The dart style (`:9111-9119`): bees+noTraps+!remix rolls 1..2, liquid
    // nearby forces 1.
    let mut num17 = 0i32;
    if seeds.bees && seeds.no_traps && !seeds.remix {
        num17 = rng.range(1, 3);
        let liquid = |w: &World, x: i32| w.tile(x, num11).is_some_and(|t| t.liquid > 0);
        if liquid(world, wall_x) || liquid(world, wall_x - 1) || liquid(world, wall_x + 1) {
            num17 = 1;
        }
    }
    trap_place_tile(world, wall_x, num11, 137, num17, true, rng);
    if num17 > 0 && seeds.dont_starve {
        if let Some(t) = world.tile_mut(wall_x, num11) {
            t.set_paint(27);
        }
    }
    if dir == 1 {
        if let Some(t) = world.tile_mut(wall_x, num11) {
            t.frame_x += 18;
        }
    }
    trap_wire_walk(world, x2, num, wall_x, num11);
    true
}

/// `placeTrap` case 1 — the boulder trap (`WorldGen.cs:9156-9356`).
#[allow(clippy::too_many_arguments)]
fn place_trap_boulder(
    world: &mut World,
    x2: i32,
    num: i32,
    rng: &mut super::Rng,
    seeds: &TrapSeeds,
    world_surface: f64,
    dungeon_side: i32,
    boulder_pets: &mut i32,
) -> bool {
    // The pet budget by world size (`:9158-9168`).
    let world_size = if world.width <= 4200 {
        0
    } else if world.width <= 6400 {
        1
    } else {
        2
    };
    let mut pet_budget = match world_size {
        1 => 4i32,
        2 => 6,
        _ => 2,
    };
    if seeds.no_traps {
        pet_budget *= 2;
    }
    let num21 = x2 + rng.range(-1, 2);
    let mut num22 = num - 8;
    // Scan up for a solid 6×4 headroom block (`:9177-9189`).
    loop {
        let mut all_solid = true;
        let mut dirt_stone_mud = 0i32;
        for i in (num21 - 2)..=(num21 + 3) {
            for j in num22..=(num22 + 3) {
                if !trap_solid_window(world, i, j, true) {
                    all_solid = false;
                }
                if !trap_can_continue(world, i, j) {
                    return false;
                }
                if let Some(t) = world.tile(i, j) {
                    if t.active() {
                        if t.kind == 226 || TRAP_DUNGEON_TILES.contains(&t.kind) {
                            return false;
                        }
                        if t.actuator() || TRAP_BOULDERS.contains(&t.kind) {
                            return false;
                        }
                        if matches!(t.kind, 0 | 1 | 59) {
                            dirt_stone_mud += 1;
                        }
                    }
                }
            }
        }
        num22 -= 1;
        if (num22 as f64) < world_surface {
            return false;
        }
        if all_solid && dirt_stone_mud > 2 {
            break;
        }
    }
    let drop = num - num22;
    if drop <= 5 || drop >= 40 {
        return false;
    }
    if trap_is_tile_nearby(world, num21, num22, 21, 4)
        || trap_is_tile_nearby(world, num21, num22, 467, 4)
    {
        return false;
    }
    if seeds.no_traps {
        if trap_boulder_nearby(world, num21, num22, 6) {
            return false;
        }
    } else if trap_boulder_nearby(world, num21, num22, 10) {
        return false;
    }
    // Carve the 2-wide drop shaft, sparing bubbles (`:9242-9251`).
    for i in num21..=(num21 + 1) {
        for j in num22..=num {
            if world.tile(i, j).map(|t| t.kind).unwrap_or(0) != 379 {
                trap_kill(world, i, j, rng);
            }
        }
    }
    // Stone-ring the 6×6 headroom (`:9252-9261`).
    for i in (num21 - 2)..=(num21 + 3) {
        for j in (num22 - 2)..=(num22 + 3) {
            if trap_solid_window(world, i, j, true) {
                if let Some(t) = world.tile_mut(i, j) {
                    t.kind = 1;
                }
            }
        }
    }
    trap_place_tile(world, x2, num, 135, 7, true, rng);
    trap_place_tile(world, num21, num22 + 2, 1, 0, false, rng);
    trap_place_tile(world, num21 + 1, num22 + 2, 1, 0, false, rng);
    // The boulder-variant roll (`:9265-9316`).
    let mut boulder_kind: u16 = 138;
    let mut max_value = 7i32;
    let mut max_value2 = 2i32;
    let mut max_value3 = 3i32;
    let mut max_value4 = 6i32;
    if seeds.no_traps {
        max_value2 = 1;
        max_value3 = 2;
        max_value4 = 4;
    }
    if seeds.no_traps && !seeds.remix {
        max_value = 5;
    }
    if !seeds.no_spiders && rng.range(0, max_value2) == 0 && trap_near_spiders(world, num21, num22) {
        boulder_kind = 714;
    } else if rng.range(0, max_value4) == 0 && trap_near_dungeon(world, num21, num22, dungeon_side) {
        boulder_kind = 715;
    } else if rng.range(0, max_value3) == 0 && trap_near_lava(world, num21, num22) {
        boulder_kind = 713;
    } else if (seeds.bees || seeds.no_traps || seeds.poo) && rng.range(0, 5) == 0 {
        boulder_kind = 712;
    } else if seeds.tenth && rng.range(0, max_value) == 0 {
        boulder_kind = 711;
    } else if (seeds.tenth || seeds.no_traps) && rng.range(0, 3) == 0 {
        boulder_kind = 664;
    } else if rng.range(0, 25) == 0 {
        boulder_kind = 711;
    } else if rng.range(0, 20) == 0 {
        boulder_kind = 664;
    }
    if boulder_kind == 138 && *boulder_pets < pet_budget {
        *boulder_pets += 1;
        boulder_kind = 716;
    }
    trap_place_tile(world, num21 + 1, num22 + 1, boulder_kind, 0, false, rng);
    num22 += 2;
    // The 2×3 actuated stone floor under the boulder (`:9318-9329`).
    for i in 0..2 {
        for j in 0..3 {
            let px = num21 + i;
            let py = num22 + j;
            trap_place_tile(world, px, py, 1, 0, false, rng);
            world.wires.set(px, py, crate::wiring::WireColor::Red, true);
            if let Some(t) = world.tile_mut(px, py) {
                t.flags |= FLAG_ACTUATOR;
            }
        }
    }
    trap_wire_walk(world, x2, num, num21, num22);
    true
}

/// `placeTrap` case 2 — the explosive trap (`WorldGen.cs:9357-9415`).
fn place_trap_explosive(
    world: &mut World,
    x2: i32,
    num: i32,
    rng: &mut super::Rng,
    boulder_solid: bool,
) -> bool {
    let depth = rng.range(4, 7);
    let num5 = x2 + rng.range(-1, 2);
    let mut num6 = num;
    for _ in 0..depth {
        num6 += 1;
        if !trap_in_world(world, num5, num6, 5)
            || !trap_solid_window(world, num5, num6, boulder_solid)
            || !trap_can_continue(world, num5, num6)
        {
            return false;
        }
    }
    for i in (num5 - 2)..=(num5 + 2) {
        for j in (num6 - 2)..=(num6 + 2) {
            if !trap_in_world(world, i, j, 0)
                || !trap_solid_window(world, i, j, boulder_solid)
                || !trap_can_continue(world, i, j)
            {
                return false;
            }
        }
    }
    trap_kill(world, num5, num6, rng);
    // The explosive write (`:9384-9387`): active + 141 + frameY 18*Next(2).
    let fy = (18 * rng.range(0, 2)) as i16;
    if let Some(t) = world.tile_mut(num5, num6) {
        t.flags |= FLAG_ACTIVE;
        t.kind = 141;
        t.frame_x = 0;
        t.frame_y = fy;
    }
    let style = rng.range(2, 4);
    trap_place_tile(world, x2, num, 135, style, true, rng);
    trap_wire_walk(world, x2, num, num5, num6);
    // `:9413-9414`: trapDiag++ then `break` — the switch falls to the
    // `return false` tail (`:9464`), so the explosive reports failure even
    // though it placed. Ported verbatim.
    false
}

/// `placeTrap` case 3 — the geyser trap (`WorldGen.cs:9416-9463`).
fn place_trap_geyser(
    world: &mut World,
    x2: i32,
    num: i32,
    rng: &mut super::Rng,
    seeds: &TrapSeeds,
) -> bool {
    if world.tile(x2 + 1, num).is_some_and(|t| t.active()) {
        return false;
    }
    if world
        .tile(x2, num)
        .is_some_and(|t| t.liquid > 0 && t.flags & FLAG_LIQUID_LAVA == 0)
    {
        return false;
    }
    if !trap_can_continue(world, x2, num) {
        return false;
    }
    if seeds.no_traps && (seeds.tenth || seeds.bees) {
        if rng.range(0, 3) != 0 {
            return false;
        }
        if trap_is_tile_nearby(world, x2, num, 443, 30) {
            return false;
        }
    }
    for k in x2..=(x2 + 1) {
        if !trap_in_world(world, k, num + 1, 5)
            || !trap_solid_window(world, k, num + 1, !seeds.no_traps)
            || !trap_can_continue(world, k, num + 1)
        {
            return false;
        }
    }
    let style = rng.range(0, 2);
    for l in 0..2 {
        if let Some(t) = world.tile_mut(x2 + l, num) {
            t.flags |= FLAG_ACTIVE;
            t.kind = 443;
            t.frame_x = (18 * l + 36 * style) as i16;
            t.frame_y = 0;
        }
    }
    true
}

/// `WorldGen.placeTNTBarrel(x, y)` (`WorldGen.cs:8834-8855`): drop to the
/// first active tile (bounded by `maxTilesY - 350`), step up one, refuse on
/// shimmer, then `PlaceTile(x, num, 654)`.
fn place_tnt_barrel(world: &mut World, x: i32, y: i32, rng: &mut super::Rng) -> bool {
    let mut num = y;
    while !world.tile(x, num).is_some_and(|t| t.active()) {
        num += 1;
        if num > world.height - 350 {
            return false;
        }
    }
    num -= 1;
    if world
        .tile(x, num)
        .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Shimmer)
    {
        return false;
    }
    trap_place_tile(world, x, num, 654, 0, false, rng)
}

/// `Tile.ClearTile()` (`Tile.cs`): `ClearSlope` + `active(false)` +
/// `inActive(false)`.
fn trap_clear_tile(t: &mut Tile) {
    t.set_slope(0);
    t.flags &= !FLAG_HALF_BRICK;
    t.flags &= !FLAG_ACTIVE;
    t.flags &= !FLAG_INACTIVE;
}

/// `Main.tileSolid[t.type]` under the Traps pass's
/// `Main.tileSolid[379] = false` window (`WorldGen.cs:18786-18916`): the
/// bubble 379 reads non-solid for the whole pass (the sand trap's own
/// `PlaceSandTrap` gate, `:35895`).
fn sand_solid(t: &Tile) -> bool {
    t.kind != 379 && td::TILE_SOLID.has(t.kind)
}

/// `WorldGen.PlaceSandTrap(i, j)` (`WorldGen.cs:35878-36155`): the
/// underground-desert sand trap — a sandstone chamber with an actuated sand
/// plug wired to a pressure plate. `Main.UnderworldLayer` is `maxTilesY -
/// 200` (`Main.cs:3000`). Every solidity read goes through [`sand_solid`]
/// (the pass-local 379 window); the wire probe is the RED bit only
/// (`Tile.wire()`, `:35895`).
fn place_sand_trap(world: &mut World, i: i32, j: i32, rng: &mut super::Rng) -> bool {
    let underworld_layer = world.height - 200;
    // Drop to the first active tile (`:35888-35894`).
    let mut k = j;
    while !world.tile(i, k).is_some_and(|t| t.active()) && k < underworld_layer {
        k += 1;
    }
    if k >= underworld_layer {
        return false;
    }
    let seat = world.tile(i, k).copied();
    let Some(seat) = seat else {
        return false;
    };
    if !sand_solid(&seat) || seat.half_brick() || seat.top_slope() {
        return false;
    }
    if !matches!(seat.kind, 53 | 397 | 396) || !matches!(seat.wall, 216 | 187) {
        return false;
    }
    k -= 1;
    let mut ceiling = -1i32;
    let half_width = rng.range(6, 12);
    let height = rng.range(6, 14);
    // The 50×50 exclusion scan (`:35907-35944`): no wire / chest / painting /
    // door / platform / chair / extractinator / track nearby.
    for l in (i - 25)..=(i + 25) {
        for m in (k - 25)..(k + 25) {
            let Some(t) = world.tile(l, m) else {
                continue;
            };
            // `WorldGen.cs:35911`: `Main.tile[l, m].wire()` — the RED bit
            // only (`Tile.cs:623-626`); wire2/3/4 do not veto.
            if world.wires.get(l, m, crate::wiring::WireColor::Red) {
                return false;
            }
            if td::SET_BASIC_CHEST.has(t.kind) {
                return false;
            }
            if td::SET_PAINTINGS.has(t.kind) {
                return false;
            }
            if matches!(t.kind, 10 | 19 | 15 | 219 | 314) {
                return false;
            }
        }
    }
    // The 5×3 solid floor (`:35945-35954`).
    for n in (i - 2)..=(i + 2) {
        for m in (k + 1)..=(k + 3) {
            if !world.tile(n, m).is_some_and(|t| t.active() && sand_solid(t)) {
                return false;
            }
        }
    }
    if world.tile(i, k + 1).is_some_and(|t| t.kind == 162) {
        return false;
    }
    // Find the sandstone ceiling within 30 above (`:35959-35970`).
    for m in (0..30).map(|d| k - d) {
        if world.tile(i, m).is_some_and(|t| t.active()) {
            if world.tile(i, m).is_some_and(|t| t.kind == 396) {
                ceiling = m;
                break;
            }
            return false;
        }
    }
    if ceiling <= -1 {
        return false;
    }
    if k - ceiling < height + 4 {
        return false;
    }
    // The chamber must be mostly solid with no ore (`:35979-36005`).
    let mut solid_count = 0i32;
    let mid = (k + ceiling) / 2;
    for n in (i - half_width)..=(i + half_width) {
        if world
            .tile(n, mid)
            .is_some_and(|t| t.active() && sand_solid(t))
        {
            return false;
        }
        for m in (ceiling - height)..=ceiling {
            if let Some(t) = world.tile(n, m) {
                if t.active() {
                    if td::SET_ORE.has(t.kind) || t.kind == 404 {
                        return false;
                    }
                    if sand_solid(t) {
                        solid_count += 1;
                    }
                }
            }
        }
    }
    if (solid_count as f64) < ((half_width * 2 + 1) * (height + 1)) as f64 * 0.75 {
        return false;
    }
    // Build the chamber shell (`:36007-36059`).
    for n in (i - half_width - 1)..=(i + half_width + 1) {
        for m in (ceiling - height)..=ceiling {
            let was_solid = world
                .tile(n, m)
                .is_some_and(|t| t.active() && sand_solid(t));
            if m == ceiling {
                if let Some(t) = world.tile_mut(n, m) {
                    t.set_slope(0);
                    t.flags &= !FLAG_HALF_BRICK;
                    if !was_solid {
                        t.flags |= FLAG_ACTIVE;
                        t.kind = 396;
                    }
                }
            } else if m == ceiling - height {
                let above_solid = world
                    .tile(n, m - 1)
                    .is_some_and(|t| t.active() && sand_solid(t));
                if let Some(t) = world.tile_mut(n, m) {
                    trap_clear_tile(t);
                    t.flags |= FLAG_ACTIVE;
                    t.kind = if was_solid && above_solid { 397 } else { 396 };
                }
            } else if n == i - half_width - 1 || n == i + half_width + 1 {
                if let Some(t) = world.tile_mut(n, m) {
                    if !was_solid {
                        trap_clear_tile(t);
                        t.flags |= FLAG_ACTIVE;
                        t.kind = 396;
                    } else {
                        t.set_slope(0);
                        t.flags &= !FLAG_HALF_BRICK;
                    }
                }
            } else if let Some(t) = world.tile_mut(n, m) {
                trap_clear_tile(t);
                t.flags |= FLAG_ACTIVE;
                t.kind = 53;
            }
        }
    }
    // The side-column slope cleanup (`:36060-36092`): the slope/half-brick
    // arms read the LEFT column only; the solid-fill applies to both.
    let lo = (ceiling as f64 - height as f64 * 0.666) as i32;
    let hi = ceiling as f64 - height as f64 * 0.333;
    let left = i - half_width - 2;
    let right = i + half_width + 2;
    let mut m = lo;
    while (m as f64) <= hi {
        if (m as f64) < ceiling as f64 - height as f64 * 0.4 {
            if let Some(t) = world.tile_mut(left, m) {
                if t.bottom_slope() {
                    t.set_slope(0);
                }
            }
        } else if (m as f64) > ceiling as f64 - height as f64 * 0.6 {
            if let Some(t) = world.tile_mut(left, m) {
                if t.top_slope() {
                    t.set_slope(0);
                }
                t.flags &= !FLAG_HALF_BRICK;
            }
        } else if let Some(t) = world.tile_mut(left, m) {
            t.flags &= !FLAG_HALF_BRICK;
            t.set_slope(0);
        }
        for side in [left, right] {
            if !world.tile(side, m).is_some_and(|t| t.active() && sand_solid(t)) {
                if let Some(t) = world.tile_mut(side, m) {
                    t.flags |= FLAG_ACTIVE;
                    t.kind = 396;
                }
            }
        }
        m += 1;
    }
    // Flatten the four inner side columns (`:36093-36103`).
    for m in (ceiling - height)..=ceiling {
        for side in [
            i - half_width - 2,
            i - half_width - 1,
            i - half_width + 1,
            i - half_width + 2,
        ] {
            if let Some(t) = world.tile_mut(side, m) {
                t.set_slope(0);
                t.flags &= !FLAG_HALF_BRICK;
            }
        }
    }
    // The ceiling-row slope cleanup (`:36104-36112`).
    for n in (i - half_width - 1)..(i + half_width + 1) {
        let m = k - height - 1;
        if let Some(t) = world.tile_mut(n, m) {
            if t.bottom_slope() {
                t.set_slope(0);
            }
            t.flags &= !FLAG_HALF_BRICK;
        }
    }
    // Open the plug mouth and set the plate (`:36113-36117`).
    trap_kill(world, i - 2, k, rng);
    trap_kill(world, i - 1, k, rng);
    trap_kill(world, i + 1, k, rng);
    trap_kill(world, i + 2, k, rng);
    trap_place_tile(world, i, k, 135, 7, false, rng);
    // The actuated sand plug + wire (`:36119-36153`).
    for n in (i - half_width)..=(i + half_width) {
        let nf = n as f64;
        let iff = i as f64;
        let hwf = half_width as f64;
        let mut mouth = k;
        if nf < iff - hwf * 0.8 || nf > iff + hwf * 0.8 {
            mouth = k - 3;
        } else if nf < iff - hwf * 0.6 || nf > iff + hwf * 0.6 {
            mouth = k - 2;
        } else if nf < iff - hwf * 0.4 || nf > iff + hwf * 0.4 {
            mouth = k - 1;
        }
        for m in ceiling..=k {
            if n == i {
                world.wires.set(i, m, crate::wiring::WireColor::Red, true);
            }
            if world
                .tile(n, m)
                .is_some_and(|t| t.active() && sand_solid(t))
            {
                // `num21 < num4 + num - 4` with `num = 6` (`:35884`).
                if m < ceiling + 2 {
                    if let Some(t) = world.tile_mut(n, m) {
                        t.flags |= FLAG_ACTUATOR;
                    }
                    world.wires.set(n, m, crate::wiring::WireColor::Red, true);
                } else if m < mouth {
                    trap_kill(world, n, m, rng);
                }
            }
        }
    }
    true
}

/// `Skyblock.denySomeGeneration` (`WorldGen.cs:3086-3100`) — the Traps pass
/// gate (`:18788`). Mirrors `surface.rs`'s C1 copy (the shared helper is
/// private to that module).
fn trap_deny_some_generation(opts: &GenOptions) -> bool {
    if !opts.flags.contains(SeedFlags::SKYBLOCK) {
        return false;
    }
    let rebuilding = MicroSeedFlags::WORLD_IS_FROZEN
        | MicroSeedFlags::SURFACE_IS_DESERT
        | MicroSeedFlags::SURFACE_IS_MUSHROOMS
        | MicroSeedFlags::WORLD_IS_INFECTED
        | MicroSeedFlags::HALLOW_ON_THE_SURFACE
        | MicroSeedFlags::NO_INFECTION
        | MicroSeedFlags::EXTRA_FLOATING_ISLANDS
        | MicroSeedFlags::EXTRA_LIQUID;
    if opts.micro_flags.intersects(rebuilding) {
        return false;
    }
    !opts.micro_flags.contains(MicroSeedFlags::EXTRA_LIVING_TREES)
}

/// The `Traps` pass (`GenPassNameID.Traps`, `WorldGen.cs:18786-18916`):
/// `maxTilesX * 0.05` trap attempts (each up to 1150 point rolls), the
/// no-traps-seed TNT barrels, then `maxTilesX * 0.003` sand-trap attempts
/// (each up to 20000 point rolls). Draws only its own stream.
///
/// The `oceanDepths` re-roll (`:18839-18843`) uses `oceanLevel =
/// (worldSurface + rockLayer) / 2 + 40` (`:4351`) and `beachDistance` 380.
/// The sub-vanilla 512 test world collapses the `[200, width-200)` x band —
/// the port skips the trap loop there (the C# `Next` would throw), drawing
/// nothing, like the mining-explosives width guard.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pass_traps(
    world: &mut World,
    layers: &Layers,
    lava_line: i32,
    dungeon_x: i32,
    rng: &mut super::Rng,
    opts: &GenOptions,
    boulder_pets: &mut i32,
    shimmer: (i32, i32),
) {
    // `:18788`: !denySomeGeneration && !actuallyNoTraps && (!bees || noTraps
    // || remix).
    if trap_deny_some_generation(opts) {
        return;
    }
    if crate::worldgen::pipeline::actually_no_traps_for_real(opts.micro_flags) {
        return;
    }
    let seeds = TrapSeeds::from_opts(opts);
    if seeds.bees && !seeds.no_traps && !seeds.remix {
        return;
    }
    let world_surface = layers.world_surface;
    let rock_layer = layers.rock_layer;
    let dungeon_side = if dungeon_x > world.width / 2 { 1 } else { -1 };
    // The trap count (`:18797-18815`). starGame skipped (runtime joke seed).
    let mut count = world.width as f64 * 0.05;
    if seeds.no_traps {
        count = if (seeds.tenth || seeds.bees) && seeds.remix {
            count * 5.0
        } else if !seeds.tenth && !seeds.bees {
            count * 100.0
        } else {
            count * 2.0
        };
    } else if seeds.get_good {
        count *= 1.5;
    }
    let mut attempts_per = 1150i32;
    if seeds.skyblock {
        count /= 5.0;
        attempts_per = 100;
    }
    let ocean_level = (world_surface + rock_layer) / 2.0 + 40.0;
    let beach = super::ocean::ZONE_MARGIN;
    // The x band must be non-empty (sub-vanilla guard).
    let band_ok = 200 < world.width - 200;
    // `:18817`: `for (int i = 0; (double)i < num; i++)` — the loop runs
    // ceil(num) times (the biomes.rs/evil.rs `.ceil()` convention), NOT the
    // truncated count.
    let trap_count = count.ceil() as i32;
    if band_ok {
        for _ in 0..trap_count {
            for _ in 0..attempts_per {
                if seeds.no_traps {
                    let x = rng.range(50, world.width - 50);
                    let mut y = rng.range(50, world.height - 50);
                    if seeds.remix {
                        y = rng.range(50, world.height - 210);
                    }
                    let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
                    if ((y as f64) > world_surface || wall > 0)
                        && place_trap(
                            world, x, y, -1, rng, &seeds, world_surface, rock_layer,
                            lava_line, dungeon_side, boulder_pets, shimmer,
                        )
                    {
                        break;
                    }
                } else {
                    let mut x = rng.range(200, world.width - 200);
                    let mut y = rng.range(world_surface as i32, world.height - 210);
                    // oceanDepths re-roll (`:18839-18843`).
                    while world.width > beach * 2
                        && (y as f64) <= ocean_level
                        && (x < beach || x > world.width - beach)
                    {
                        x = rng.range(200, world.width - 200);
                        y = rng.range(world_surface as i32, world.height - 210);
                    }
                    let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
                    if wall == 0
                        && place_trap(
                            world, x, y, -1, rng, &seeds, world_surface, rock_layer,
                            lava_line, dungeon_side, boulder_pets, shimmer,
                        )
                    {
                        break;
                    }
                }
            }
        }
    }
    // The no-traps TNT barrels (`:18851-18872`).
    if seeds.no_traps {
        let mut barrel_count = (world.width * 3) as f64;
        if seeds.tenth {
            barrel_count = (world.width / 3) as f64;
        }
        let barrels = barrel_count.ceil() as i32; // `:18862` `(double)k < num`
        if 50 < world.width - 50 {
            for _ in 0..barrels {
                let x = rng.range(50, world.width - 50);
                let y = if seeds.remix {
                    rng.range(
                        world_surface as i32,
                        ((world.height - 350) as f64 + rock_layer) as i32 / 2,
                    )
                } else {
                    rng.range(rock_layer as i32, world.height - 200)
                };
                place_tnt_barrel(world, x, y, rng);
            }
        }
    }
    // The sand traps (`:18874-18895`).
    let mut sand_count = world.width as f64 * 0.003;
    if seeds.no_traps {
        sand_count *= 5.0;
    } else if seeds.get_good {
        sand_count *= 1.5;
    }
    let sand_traps = sand_count.ceil() as i32; // `:18883` `(double)l < num`
    let sand_x_lo = (world.width as f64 * 0.15) as i32;
    let sand_x_hi = (world.width as f64 * 0.85) as i32;
    if sand_x_lo < sand_x_hi {
        for _ in 0..sand_traps {
            for _ in 0..20000 {
                let x = rng.range(sand_x_lo, sand_x_hi);
                let y = rng.range(world_surface as i32 + 20, world.height - 210);
                let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
                if wall == 187 && place_sand_trap(world, x, y, rng) {
                    break;
                }
            }
        }
    }
    // `:18909-18914`: restore boulder solidity + placingTraps=false +
    // tileSolid[379]=true — all pass-local/UI state, no tile writes. The
    // live `Main.tileSolid[484]` slot follows the no-traps
    // `SetBoulderSolidity(solid: true)` (`:18909-18912`).
    if seeds.no_traps {
        world.tile_solid_484 = true;
    }
}

// ============================================================================
// W4-g38 C3 — the Piles pass (`GenPassNameID.Piles`, `WorldGen.cs:18917-19621`)
// ============================================================================
//
// Seven attempt ladders in C# order (cave piles 0.06w `:18940`, hell piles
// 0.01w `:19066`, surface 3×2 piles 0.03w `:19135`, house-interior 3×2 piles
// 0.0035w `:19201`, the big small-pile scatter 0.6w `:19278`, surface small
// piles 0.02w `:19444`, house-wall small piles 0.15w `:19528`), each attempt
// budgeted by `GetPileGenerationAttempts` (`:23911-23919`, width/2). The
// 186/187 large piles are 3×2 objects (`PlaceTile` → `Place3x2`); the 185
// small piles ride `PlaceSmallPile` (1×1 at `pileSize` 0, the 2×1 arm at 1).
//
// Pass-local solidity windows (modelled, no tile writes):
// * `:18923-18933` clears `tileSolid` for {379, 229, 190, 196, 189, 717, 718,
//   719, 202, 460, 484}; `:18934-18937` also clears the boulder family on
//   the no-traps seed (`SetBoulderSolidity(false)`, `:11035-11046`).
// * `192`/`225` (Leaf/Hive, `:16708`/`:18569`), `481-483` (cracked bricks,
//   `:16709`), `162`/`232` (`:17835-17837`, restored `:21064-21065`) and
//   `659` (`:11511`) were cleared by earlier passes and are restored only
//   after Piles (`:19608-19619` / post-Piles), so they read non-solid here.
// * `56` is cleared on FTW (`:16869-16871`, restored `:21074`) and the
//   boulder family also on errorWorld (`:18138-18201`, guarded by
//   `actuallyNoTrapsForRealIMeanIt`).
// * `pile_solid2` is the `SolidTile2(int,int)` read under that window — the
//   floor tests in `Place3x2`/`PlaceSmallPile`/`InvalidTileForPiles...`.
// * `:19608-19619` restores everything (190/192/196/189/717-719/202/225/460/
//   379 + `SetBoulderSolidity(true)`) — pass-local state, the port's
//   `TILE_SOLID` is static.
//
// The float ladder counts (`:18940-18941` etc.): `(float)maxTilesX * 0.06f`
// with `for (int i = 0; (float)i < num2; i++)` — a float product and a ceil
// loop. The port computes the product in f32 and walks the same comparison
// (the biomes.rs/evil.rs `.ceil()` convention, here exact in f32).
//
// Sub-vanilla guard: the point bands `[25, w-25)` and the y bands need
// non-empty ranges — the C# `Next` throws on a collapsed band; the port
// skips the ladder after the count (the mining-explosives precedent).

/// The pass-window non-solid kinds (`:18923-18933`, plus the kinds earlier
/// passes left non-solid and restore only after Piles):
/// * 192/225 — `Main.tileSolid[192] = false` at `:16708`, `[225] = false` at
///   `:18569`, restored only at the Piles tail `:19608-19619`;
/// * 481/482/483 — `SetCrackedBrickSolidity(solid: false)` at `:16709`,
///   never restored before Piles;
/// * 162/232 — cleared at `:17835-17837`, restored only at `:21064-21065`;
/// * 659 — `Main.tileSolid[659] = false` at `:11511` (never restored).
const PILE_NONSOLID: [u16; 19] = [
    379, 229, 190, 196, 189, 717, 718, 719, 202, 460, 484, 192, 225, 481, 482, 483, 162, 232, 659,
];

/// `WorldGen.SolidTile2(int, int)` (`WorldGen.cs:71253-71270`) under the
/// Piles pass's tileSolid window: the cleared kinds (plus the no-traps /
/// errorWorld boulder family and the FTW type 56) read non-solid; everything
/// else is the static set.
fn pile_solid2(world: &World, x: i32, y: i32, no_traps: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if PILE_NONSOLID.contains(&t.kind) {
        return false;
    }
    // `:16869-16871`: FTW clears `Main.tileSolid[56]` at LifeCrystals, restored
    // only at `:21074` (after Piles).
    if t.kind == 56 && world.seeds.contains(SeedFlags::FOR_THE_WORTHY) {
        return false;
    }
    // `SetBoulderSolidity(solid: false)` persists into Piles on the no-traps
    // seed (`:18934-18937`) and on errorWorld (`:18138-18201`, guarded by
    // `actuallyNoTrapsForRealIMeanIt`).
    let boulders_off = no_traps
        || (world.micro_seeds.contains(MicroSeedFlags::ERROR_WORLD)
            && !super::pipeline::actually_no_traps_for_real(world.micro_seeds));
    if boulders_off && TRAP_BOULDERS.contains(&t.kind) && t.kind != 665 {
        // `SetBoulderSolidity` (`:11035-11046`) touches 138/484/664/711-716
        // — 665 is in `Sets.Boulders` but not in the solidity toggle, and
        // 484 is already in PILE_NONSOLID.
        return false;
    }
    t.active()
        && td::TILE_SOLID.has(t.kind)
        && ((td::SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope()))
            || t.slope() == 0)
        && !t.half_brick()
        && !t.inactive()
}

/// `WorldGen.InvalidTileForPilesOrSpeleothems` (`WorldGen.cs:39414-39429`):
/// `InWorld(x, y, 2)` and an active `Sets.Boulders` tile below.
fn pile_invalid_below(world: &World, x: i32, y: i32) -> bool {
    if !trap_in_world(world, x, y, 2) {
        return false;
    }
    world
        .tile(x, y)
        .is_some_and(|t| t.active() && TRAP_BOULDERS.contains(&t.kind))
}

/// `WorldGen.Place3x2` (`WorldGen.cs:52604-52734`), the 186/187 path the
/// Piles pass runs — no RNG: the 5-tile bounds guard, the 3×2 clear scan,
/// the per-column default-case floor (`SolidTile2` under the pass window +
/// the 186/187 `InvalidTileForPilesOrSpeleothems` boulder veto `:52648`),
/// then the row-major frame write (`frameX = 54*style + dx*18`,
/// `frameY = dy*18`). The campfire liquid veto is dead for 186/187
/// (`Sets.Campfires`), the 26 altar veto and the 88 chest ledger are other
/// kinds' paths.
fn pile_place_3x2(world: &mut World, x: i32, y: i32, kind: u16, style: i32, no_traps: bool) {
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    let mut ok = true;
    for i in (x - 1)..(x + 2) {
        for j in (y - 1)..(y + 1) {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                ok = false;
            }
        }
        if pile_invalid_below(world, i, y + 1) {
            ok = false;
        }
        if !pile_solid2(world, i, y + 1, no_traps) {
            ok = false;
        }
    }
    if !ok {
        return;
    }
    let num2 = (54 * style) as i16;
    // The 3×2 write (`:52709-52732`), C# row-major order.
    for (dx, dy) in [(0i32, 0i32), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)] {
        if let Some(t) = world.tile_mut(x - 1 + dx, y - 1 + dy) {
            t.flags |= FLAG_ACTIVE;
            t.frame_y = (dy * 18) as i16;
            t.frame_x = num2 + (dx * 18) as i16;
            t.kind = kind;
        }
    }
}

/// `WorldGen.PlaceSmallPile(i, j, pileStyle, pileSize, 185)`
/// (`WorldGen.cs:47275-47333`): the `anyLava` veto (`Tile.cs:410-417`), the
/// 2×1 `pileSize == 1` arm (the scatter ladders roll it; the satellites
/// always pass 0) with its type-185 boulder-below veto (`:47307`), and the
/// 1×1 write (`frameX = 18*style`, `frameY = 18*size`).
fn pile_place_small(world: &mut World, x: i32, y: i32, style: i32, size: i32, no_traps: bool) -> bool {
    let frame_y = (size * 18) as i16;
    let mut frame_x = (style * 18) as i16;
    // `:46835`: anyLava (`Tile.cs:410-417` + `:345-348`) — the port's
    // canonical liquid decode (`liquid_kind()`, the C2 convention).
    let lava = world
        .tile(x, y)
        .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == LiquidKind::Lava);
    if lava {
        return false;
    }
    if size == 1 {
        frame_x = (style * 36) as i16;
        let mut ok = pile_solid2(world, x, y + 1, no_traps)
            && pile_solid2(world, x + 1, y + 1, no_traps)
            && !world.tile(x, y).is_some_and(|t| t.active())
            && !world.tile(x + 1, y).is_some_and(|t| t.active());
        // `:47307`: the type-185 boulder-below veto on both floor columns.
        if ok && (pile_invalid_below(world, x, y + 1) || pile_invalid_below(world, x + 1, y + 1)) {
            ok = false;
        }
        if ok {
            for (i, fx) in [(x, frame_x), (x + 1, frame_x + 18)] {
                if let Some(t) = world.tile_mut(i, y) {
                    t.flags |= FLAG_ACTIVE;
                    t.frame_y = frame_y;
                    t.frame_x = fx;
                    t.kind = 185;
                }
            }
            return true;
        }
    } else if pile_solid2(world, x, y + 1, no_traps)
        && !world.tile(x, y).is_some_and(|t| t.active())
    {
        if let Some(t) = world.tile_mut(x, y) {
            t.flags |= FLAG_ACTIVE;
            t.frame_y = frame_y;
            t.frame_x = frame_x;
            t.kind = 185;
        }
        return true;
    }
    false
}

/// `WorldGen.PlaceTile(i, j, {186,187}, mute: true, forced: false, -1, style)`
/// (`WorldGen.cs:59939-60891`), the slice the Piles pass runs: the
/// empty/non-solid entry (`:59970` — `tileSolid[186/187]` is false, so the
/// entry always admits), the inactive-cell clear (`:60072`), the
/// `Place3x2(i, j, kind, style)` dispatch (`:60591-60599`) and the
/// `result = tile.active()` tail (`:60852-60891`). The `SquareTileFrame`
/// re-frame rides the post-pipeline seam (the d106 convention).
fn pile_place_tile(world: &mut World, x: i32, y: i32, kind: u16, style: i32, no_traps: bool) {
    // `:59942`: during generation an existing fallen log blocks placement.
    if world.tile(x, y).is_some_and(|t| t.active() && t.kind == 488) {
        return;
    }
    if !trap_in_world(world, x, y, 0) {
        return;
    }
    let active = world.tile(x, y).is_some_and(|t| t.active());
    if !active {
        let i = world.index(x, y);
        let t = &mut world.tiles[i];
        t.kind = 0;
        t.flags &= !FLAG_ACTIVE;
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_paint(0);
        t.flags &= !crate::tile::FLAG_FULLBRIGHT;
        t.set_slope(0);
        t.flags &= !FLAG_HALF_BRICK;
        world.set_invisible_block(x, y, false);
    } else if crate::tiledata::SET_RESETS_HALF_BRICK_PLACEMENT_ATTEMPT.has(kind)
        && !world
            .tile(x, y)
            .is_some_and(|t| crate::tileobject::frame_important(t.kind))
    {
        // `:60074-60079`: `ResetsHalfBrickPlacementAttempt[num] &&
        // (!tile.active() || !Main.tileFrameImportant[tile.type])` — the
        // active branch reads the EXISTING tile's frame-important flag
        // (`tile.type`), not the incoming `num` (186/187 are themselves
        // frame-important, so `!frame_important(kind)` was a constant false).
        let i = world.index(x, y);
        let t = &mut world.tiles[i];
        t.flags &= !FLAG_HALF_BRICK;
        t.frame_y = 0;
        t.frame_x = 0;
    }
    pile_place_3x2(world, x, y, kind, style, no_traps);
}

/// `Tile.anyShimmer()` (`Tile.cs:428-435` + `:379-382`) — the port's
/// canonical liquid decode (`liquid_kind()`, the C2 geyser convention).
fn pile_any_shimmer(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x, y)
        .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == LiquidKind::Shimmer)
}

/// The fall-to-ground scan every ladder runs (`:18829-18831` etc.): walk
/// down while the cell below is inactive, stopping at `maxTilesY - 5`.
fn pile_fall(world: &World, x: i32, mut y: i32) -> i32 {
    while !world.tile(x, y + 1).is_some_and(|t| t.active()) && y < world.height - 5 {
        y += 1;
    }
    y
}

/// The scattered small-pile tail the ladders share (`:19046-19059` etc.):
/// `Next(1, 5)` satellites, each an (x ± 10, y − Next(5)) point fallen to
/// ground, then `PlaceSmallPile(_, _, Next(12, 36), 0, 185)`.
fn pile_satellites(world: &mut World, x: i32, y: i32, rng: &mut super::Rng, no_traps: bool) {
    let n = rng.range(1, 5);
    for _ in 0..n {
        let sx = x + rng.range(-10, 11);
        let sy = y - rng.range(0, 5);
        if !world.tile(sx, sy).is_some_and(|t| t.active()) {
            let sy = pile_fall(world, sx, sy);
            pile_place_small(world, sx, sy, rng.range(12, 36), 0, no_traps);
        }
    }
}

/// The Piles pass (`GenPassNameID.Piles`, `WorldGen.cs:18917-19621`).
/// Draws, in C# order on the pass's own stream, the seven ladders below;
/// the skyblock budget divide (`GetPileGenerationAttempts` `/10`) rides the
/// attempt counter. The `denySomeGeneration` gate (`:18919`) skips the
/// whole pass without draws.
pub(crate) fn pass_piles(world: &mut World, layers: &Layers, rng: &mut super::Rng, opts: &GenOptions) {
    if trap_deny_some_generation(opts) {
        return;
    }
    let no_traps = opts.flags.contains(SeedFlags::NO_TRAPS);
    let skyblock = opts.flags.contains(SeedFlags::SKYBLOCK);
    // `:18933` — the pass head's `Main.tileSolid[484] = false` (the live
    // slot mirror; the pass-local `PILE_NONSOLID` window carries the reads).
    world.tile_solid_484 = false;
    // `:18925` — 190 is cleared here too; 192 is still false from SmoothWorld.
    world.tile_solid_190 = false;
    world.tile_solid_192 = false;
    let world_surface = layers.world_surface;
    // oceanLevel (`WorldGen.cs:4351` = `(worldSurface + rockLayer)/2 + 40`;
    // `oceanDepths` itself is `WorldGen.cs:10989-11000`, the C2/evil.rs convention).
    let ocean_level = (world_surface + layers.rock_layer) / 2.0 + 40.0;
    let beach = super::ocean::ZONE_MARGIN;
    // Sub-vanilla widths (< 2*ZONE_MARGIN) have no inland x; the C#
    // re-roll assumes a normal 4200+ world and would spin forever.
    let inland = world.width > beach * 2;
    // `GetPileGenerationAttempts` (`:23911-23919`).
    let attempts = if skyblock { world.width / 2 / 10 } else { world.width / 2 };
    // The float ladder count (`:18940-18941`): the C# float product + the
    // `(float)i < num2` ceil loop, exact in f32. Captures the width only —
    // the loop bodies mutate the world.
    let width = world.width;
    let ladder = |coeff: f32| -> i32 {
        let num2 = width as f32 * coeff;
        let mut i = 0i32;
        while (i as f32) < num2 {
            i += 1;
        }
        i
    };
    let band_ok = 25 < world.width - 25;

    // ---- Ladder 1: the cave piles (`:18940-19065`), 0.06w -----------------
    if band_ok && (world_surface as i32) < world.height - 300 {
        for _ in 0..ladder(0.06) {
            let mut tries = attempts;
            let mut placed = false;
            while !placed && tries > 0 {
                tries -= 1;
                let mut x = rng.range(25, world.width - 25);
                let mut y = rng.range(world_surface as i32, world.height - 300);
                while inland && (y as f64) <= ocean_level && (x < beach || x > world.width - beach) {
                    x = rng.range(25, world.width - 25);
                    y = rng.range(world_surface as i32, world.height - 300);
                }
                if world.tile(x, y).is_some_and(|t| t.active()) {
                    continue;
                }
                let mut kind = 186u16;
                y = pile_fall(world, x, y);
                let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
                let below = world.tile(x, y + 1).copied().unwrap_or_default();
                if !below.active() {
                    continue;
                }
                // The style ladder (`:18970-19029`), C# if-chain order.
                let mut style = rng.range(0, 22);
                if (16..=22).contains(&style) {
                    style = rng.range(0, 22);
                }
                if (below.kind == 0 || below.kind == 1 || td::TILE_MOSS.has(below.kind))
                    && rng.range(0, 5) == 0
                {
                    style = rng.range(23, 29);
                    kind = 187;
                }
                if y > world.height - 300
                    || TRAP_DUNGEON_WALLS.contains(&wall)
                    || matches!(below.kind, 30 | 19 | 25 | 203)
                {
                    style = rng.range(0, 7);
                    kind = 186;
                }
                if matches!(below.kind, 147 | 161 | 162) {
                    style = rng.range(26, 32);
                    kind = 186;
                }
                if below.kind == 60 {
                    kind = 187;
                    style = rng.range(0, 6);
                }
                if matches!(below.kind, 57 | 58) && rng.range(0, 3) < 2 {
                    kind = 187;
                    style = rng.range(6, 9);
                }
                if below.kind == 226 {
                    kind = 187;
                    style = rng.range(18, 23);
                }
                if below.kind == 70 {
                    style = rng.range(32, 35);
                    kind = 186;
                }
                if matches!(below.kind, 396 | 397 | 404) {
                    style = rng.range(29, 35);
                    kind = 187;
                }
                if below.kind == 368 {
                    style = rng.range(35, 41);
                    kind = 187;
                }
                if below.kind == 367 {
                    style = rng.range(41, 47);
                    kind = 187;
                }
                if kind == 186 && (7..=15).contains(&style) && rng.range(0, 75) == 0 {
                    kind = 187;
                    style = 17;
                }
                // `:19030-19044`: the dungeon-wall 2/3 skip, the shimmer
                // veto, then the placement + success test.
                if TRAP_DUNGEON_WALLS.contains(&wall) && rng.range(0, 3) != 0 {
                    placed = true;
                } else {
                    if !pile_any_shimmer(world, x, y) {
                        pile_place_tile(world, x, y, kind, style, no_traps);
                    }
                    if world.tile(x, y).is_some_and(|t| matches!(t.kind, 186 | 187)) {
                        placed = true;
                    }
                    if placed && kind == 186 && style <= 7 {
                        pile_satellites(world, x, y, rng, no_traps);
                    }
                }
            }
        }
    }

    // ---- Ladder 2: the hell piles (`:19066-19134`), 0.01w -----------------
    // The y band is `Next(height-300, height-10)`; the guard must reject a
    // non-positive lower bound (the old `height-300 < height-10` was a
    // tautology and drew negative rows on sub-300 worlds).
    if band_ok && world.height > 300 {
        for _ in 0..ladder(0.01) {
            let mut tries = attempts;
            let mut placed = false;
            while !placed && tries > 0 {
                tries -= 1;
                let x = rng.range(25, world.width - 25);
                let mut y = rng.range(world.height - 300, world.height - 10);
                if world.tile(x, y).is_some_and(|t| t.active()) {
                    continue;
                }
                let mut kind = 186u16;
                y = pile_fall(world, x, y);
                let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
                let below = world.tile(x, y + 1).copied().unwrap_or_default();
                if !below.active() {
                    continue;
                }
                // The style ladder (`:19091-19108`).
                let mut style = rng.range(0, 22);
                if (16..=22).contains(&style) {
                    style = rng.range(0, 22);
                }
                if y > world.height - 300
                    || TRAP_DUNGEON_WALLS.contains(&wall)
                    || matches!(below.kind, 30 | 19)
                {
                    style = rng.range(0, 7);
                }
                if matches!(below.kind, 57 | 58) && rng.range(0, 3) < 2 {
                    kind = 187;
                    style = rng.range(6, 9);
                }
                if matches!(below.kind, 147 | 161 | 162) {
                    style = rng.range(26, 32);
                }
                pile_place_tile(world, x, y, kind, style, no_traps);
                if world.tile(x, y).is_some_and(|t| matches!(t.kind, 186 | 187)) {
                    placed = true;
                }
                if placed && kind == 186 && style <= 7 {
                    pile_satellites(world, x, y, rng, no_traps);
                }
            }
        }
    }

    // ---- Ladder 3: the surface 3×2 piles (`:19135-19200`), 0.03w ----------
    if band_ok && 10 < world_surface as i32 {
        for _ in 0..ladder(0.03) {
            let mut tries = attempts;
            let mut placed = false;
            while !placed && tries > 0 {
                tries -= 1;
                let mut kind = 186u16;
                let mut x = rng.range(25, world.width - 25);
                let mut y = rng.range(10, world_surface as i32);
                while inland && (y as f64) <= ocean_level && (x < beach || x > world.width - beach) {
                    x = rng.range(25, world.width - 25);
                    y = rng.range(10, world_surface as i32);
                }
                if world.tile(x, y).is_some_and(|t| t.active()) {
                    continue;
                }
                y = pile_fall(world, x, y);
                let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
                let below = world.tile(x, y + 1).copied().unwrap_or_default();
                if !below.active() {
                    continue;
                }
                // The style ladder (`:19165-19188`).
                let mut style = rng.range(7, 13);
                if y > world.height - 300
                    || TRAP_DUNGEON_WALLS.contains(&wall)
                    || matches!(below.kind, 30 | 19 | 25 | 204 | 234 | 112)
                    || TRAP_DUNGEON_TILES.contains(&below.kind)
                {
                    style = -1;
                }
                if matches!(below.kind, 147 | 161 | 162) {
                    style = rng.range(26, 32);
                }
                if below.kind == 53 {
                    kind = 187;
                    style = rng.range(52, 55);
                }
                let grass_side = |w: &World, sx: i32| {
                    w.tile(sx, y + 1).is_some_and(|t| t.active() && t.kind == 2)
                };
                if below.kind == 2 || grass_side(world, x - 1) || grass_side(world, x + 1) {
                    kind = 187;
                    style = rng.range(14, 17);
                }
                if matches!(below.kind, 151 | 274) {
                    kind = 186;
                    style = rng.range(0, 7);
                }
                if style >= 0 {
                    pile_place_tile(world, x, y, kind, style, no_traps);
                }
                // `:19193-19196`: `type == num19` — no active() test; the
                // seat's stale kind can match and end the attempt.
                if world.tile(x, y).is_some_and(|t| t.kind == kind) {
                    placed = true;
                }
            }
        }
    }

    // ---- Ladder 4: the house-interior piles (`:19201-19277`), 0.0035w -----
    if band_ok && 10 < world_surface as i32 {
        for _ in 0..ladder(0.0035) {
            let mut tries = attempts;
            let mut placed = false;
            while !placed && tries > 0 {
                tries -= 1;
                let x = rng.range(25, world.width - 25);
                let mut y = rng.range(10, world_surface as i32);
                let cell = world.tile(x, y).copied().unwrap_or_default();
                if cell.active() || cell.wall == 0 {
                    continue;
                }
                let mut kind = 186u16;
                y = pile_fall(world, x, y);
                let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
                let below = world.tile(x, y + 1).copied().unwrap_or_default();
                if !below.active() {
                    continue;
                }
                // The style ladder (`:19226-19248`).
                let mut style = rng.range(7, 13);
                if y > world.height - 300
                    || TRAP_DUNGEON_WALLS.contains(&wall)
                    || matches!(below.kind, 30 | 19)
                    || TRAP_DUNGEON_TILES.contains(&below.kind)
                {
                    style = -1;
                }
                if below.kind == 25 {
                    style = rng.range(0, 7);
                }
                if matches!(below.kind, 147 | 161 | 162) {
                    style = rng.range(26, 32);
                }
                let grass_side = |w: &World, sx: i32| {
                    w.tile(sx, y + 1).is_some_and(|t| t.active() && t.kind == 2)
                };
                if below.kind == 2 || grass_side(world, x - 1) || grass_side(world, x + 1) {
                    kind = 187;
                    style = rng.range(14, 17);
                }
                if matches!(below.kind, 151 | 274) {
                    kind = 186;
                    style = rng.range(0, 7);
                }
                if style >= 0 {
                    pile_place_tile(world, x, y, kind, style, no_traps);
                }
                if world.tile(x, y).is_some_and(|t| t.kind == kind) {
                    placed = true;
                }
                if placed && style <= 7 {
                    pile_satellites(world, x, y, rng, no_traps);
                }
            }
        }
    }

    // ---- Ladder 5: the big small-pile scatter (`:19278-19443`), 0.6w ------
    if band_ok && (world_surface as i32) < world.height - 20 {
        for _ in 0..ladder(0.6) {
            let mut tries = attempts;
            let mut placed = false;
            while !placed && tries > 0 {
                tries -= 1;
                let mut x = rng.range(25, world.width - 25);
                let mut y = rng.range(world_surface as i32, world.height - 20);
                // `:19293-19297`: the wall-87 (spider) half re-roll.
                if world.tile(x, y).is_some_and(|t| t.wall == 87) && rng.range(0, 2) == 0 {
                    x = rng.range(25, world.width - 25);
                    y = rng.range(world_surface as i32, world.height - 20);
                }
                while inland && (y as f64) <= ocean_level && (x < beach || x > world.width - beach) {
                    x = rng.range(25, world.width - 25);
                    y = rng.range(world_surface as i32, world.height - 20);
                }
                if world.tile(x, y).is_some_and(|t| t.active()) {
                    continue;
                }
                y = pile_fall(world, x, y);
                let cell = world.tile(x, y).copied().unwrap_or_default();
                let below = world.tile(x, y + 1).copied().unwrap_or_default();
                if !below.active() {
                    continue;
                }
                // The size/style ladder (`:19312-19410`).
                let size = rng.range(0, 2);
                let mut style = rng.range(0, 36);
                if (28..=35).contains(&style) {
                    style = rng.range(0, 36);
                }
                if size == 1 {
                    style = rng.range(0, 25);
                    if (16..=24).contains(&style) {
                        style = rng.range(0, 25);
                    }
                }
                if y > world.height - 300 {
                    if size == 0 {
                        style = rng.range(12, 28);
                    }
                    if size == 1 {
                        style = rng.range(6, 16);
                    }
                }
                if TRAP_DUNGEON_WALLS.contains(&cell.wall)
                    || cell.wall == 87
                    || matches!(below.kind, 30 | 19 | 25 | 203)
                {
                    if size == 0 && style < 12 {
                        style += 12;
                    }
                    if size == 1 && style < 6 {
                        style += 6;
                    }
                    if size == 1 && style >= 17 {
                        style -= 10;
                    }
                }
                if matches!(below.kind, 147 | 161 | 162) {
                    if size == 0 && style < 12 {
                        style += 36;
                    }
                    if size == 1 && style >= 20 {
                        style += 6;
                    }
                    if size == 1 && style < 6 {
                        style += 25;
                    }
                }
                if cell.liquid == 0 && matches!(below.kind, 53 | 397 | 396) {
                    if size == 0 {
                        style = rng.range(73, 78);
                    }
                    if size == 1 {
                        style = rng.range(62, 65);
                    }
                }
                if matches!(below.kind, 151 | 274) {
                    if size == 0 {
                        style = rng.range(12, 28);
                    }
                    if size == 1 {
                        style = rng.range(12, 19);
                    }
                }
                if below.kind == 368 {
                    if size == 0 {
                        style = rng.range(60, 66);
                    }
                    if size == 1 {
                        style = rng.range(47, 53);
                    }
                }
                if below.kind == 367 {
                    if size == 0 {
                        style = rng.range(66, 72);
                    }
                    if size == 1 {
                        style = rng.range(53, 59);
                    }
                }
                // `:19411-19422`: the dungeon-tile skip, the dungeon-wall
                // 2/3 skip, the shimmer veto, then PlaceSmallPile.
                if TRAP_DUNGEON_TILES.contains(&below.kind) {
                    placed = false;
                } else if TRAP_DUNGEON_WALLS.contains(&cell.wall) && rng.range(0, 3) != 0 {
                    placed = true;
                } else if !pile_any_shimmer(world, x, y) {
                    placed = pile_place_small(world, x, y, style, size, no_traps);
                }
                if placed && size == 1 && (6..=15).contains(&style) {
                    pile_satellites(world, x, y, rng, no_traps);
                }
            }
        }
    }

    // ---- Ladder 6: the surface small piles (`:19444-19527`), 0.02w --------
    if band_ok && 15 < world_surface as i32 {
        for _ in 0..ladder(0.02) {
            let mut tries = attempts;
            let mut placed = false;
            while !placed && tries > 0 {
                tries -= 1;
                let mut x = rng.range(25, world.width - 25);
                let mut y = rng.range(15, world_surface as i32);
                while inland && (y as f64) <= ocean_level && (x < beach || x > world.width - beach) {
                    x = rng.range(25, world.width - 25);
                    y = rng.range(15, world_surface as i32);
                }
                if world.tile(x, y).is_some_and(|t| t.active()) {
                    continue;
                }
                y = pile_fall(world, x, y);
                let cell = world.tile(x, y).copied().unwrap_or_default();
                let below = world.tile(x, y + 1).copied().unwrap_or_default();
                if !below.active() {
                    continue;
                }
                // The size/style ladder (`:19473-19519`).
                let size = rng.range(0, 2);
                let mut style = rng.range(0, 11);
                if size == 1 {
                    style = rng.range(0, 5);
                }
                if matches!(below.kind, 147 | 161 | 162) {
                    if size == 0 && style < 12 {
                        style += 36;
                    }
                    if size == 1 && style >= 20 {
                        style += 6;
                    }
                    if size == 1 && style < 6 {
                        style += 25;
                    }
                }
                if cell.liquid == 0 && matches!(below.kind, 53 | 397 | 396) {
                    if size == 0 {
                        style = rng.range(73, 77);
                    }
                    if size == 1 {
                        style = rng.range(62, 65);
                    }
                }
                if below.kind == 2 && size == 1 {
                    style = rng.range(38, 41);
                }
                if matches!(below.kind, 151 | 274) {
                    if size == 0 {
                        style = rng.range(12, 28);
                    }
                    if size == 1 {
                        style = rng.range(12, 19);
                    }
                }
                // `:19520`: the long veto chain — the dungeon wall, the
                // wood/ebonstone/shadewood/pearlwood family, the ore bars,
                // the cracked bricks, the dungeon tiles.
                if !TRAP_DUNGEON_WALLS.contains(&cell.wall)
                    && !matches!(
                        below.kind,
                        30 | 19 | 41 | 43 | 44 | 481 | 482 | 483 | 45 | 46 | 47 | 175 | 176
                            | 177 | 25 | 203
                    )
                    && !TRAP_DUNGEON_TILES.contains(&below.kind)
                {
                    placed = pile_place_small(world, x, y, style, size, no_traps);
                }
            }
        }
    }

    // ---- Ladder 7: the house-wall small piles (`:19528-19606`), 0.15w -----
    if band_ok && 15 < world_surface as i32 {
        for _ in 0..ladder(0.15) {
            let mut tries = attempts;
            let mut placed = false;
            while !placed && tries > 0 {
                tries -= 1;
                let x = rng.range(25, world.width - 25);
                let mut y = rng.range(15, world_surface as i32);
                let cell0 = world.tile(x, y).copied().unwrap_or_default();
                if cell0.active() || !matches!(cell0.wall, 2 | 40) {
                    continue;
                }
                y = pile_fall(world, x, y);
                let cell = world.tile(x, y).copied().unwrap_or_default();
                let below = world.tile(x, y + 1).copied().unwrap_or_default();
                if !below.active() {
                    continue;
                }
                // The size/style ladder (`:19552-19598`) — ladder 6's with
                // the same constants.
                let size = rng.range(0, 2);
                let mut style = rng.range(0, 11);
                if size == 1 {
                    style = rng.range(0, 5);
                }
                if matches!(below.kind, 147 | 161 | 162) {
                    if size == 0 && style < 12 {
                        style += 36;
                    }
                    if size == 1 && style >= 20 {
                        style += 6;
                    }
                    if size == 1 && style < 6 {
                        style += 25;
                    }
                }
                if cell.liquid == 0 && matches!(below.kind, 53 | 397 | 396) {
                    if size == 0 {
                        style = rng.range(73, 77);
                    }
                    if size == 1 {
                        style = rng.range(62, 65);
                    }
                }
                if below.kind == 2 && size == 1 {
                    style = rng.range(38, 41);
                }
                if matches!(below.kind, 151 | 274) {
                    if size == 0 {
                        style = rng.range(12, 28);
                    }
                    if size == 1 {
                        style = rng.range(12, 19);
                    }
                }
                // `:19599`: ladder 6's veto chain plus the full-sand-water
                // head `(liquid != 255 || below != 53 || wall != 0)`.
                if (cell.liquid != u8::MAX || below.kind != 53 || cell.wall != 0)
                    && !TRAP_DUNGEON_WALLS.contains(&cell.wall)
                    && !matches!(
                        below.kind,
                        30 | 19 | 41 | 43 | 44 | 481 | 482 | 483 | 45 | 46 | 47 | 175 | 176
                            | 177 | 25 | 203
                    )
                    && !TRAP_DUNGEON_TILES.contains(&below.kind)
                {
                    placed = pile_place_small(world, x, y, style, size, no_traps);
                }
            }
        }
    }
    // `:19608-19619`: the solidity restores (190/192/196/189/717-719/202/
    // 225/460/379 + SetBoulderSolidity(true)) — pass-local state, no tile
    // writes; the port's TILE_SOLID is static. The live `Main.tileSolid[484]`
    // slot follows `SetBoulderSolidity(solid: true)` (`:19619`), and the
    // 190/192 live slots follow `:19608-19609`.
    world.tile_solid_484 = true;
    world.tile_solid_190 = true;
    world.tile_solid_192 = true;
}

#[cfg(test)]
mod pile_tests {
    use super::*;
    use crate::tiledata::TILE_COUNT;

    /// A flat stone floor at row 40 with air above — the pile seat.
    fn floor_world() -> World {
        let mut w = World::new("piles".into(), 120, 120);
        w.frame_important = vec![false; TILE_COUNT];
        for x in 0..120 {
            for y in 40..120 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        w
    }

    /// W4-g38 C3: `pile_solid2` honours the pass window — EVERY cleared
    /// kind (`PILE_NONSOLID`: 379/229/190/196/189/717-719/202/460/484 plus
    /// the leaf 192 and hive 225 the earlier passes left non-solid) reads
    /// non-solid, and on the no-traps seed the boulder family goes too (but
    /// not 665 — `SetBoulderSolidity` never touches it, and 665 is not solid
    /// in the static table anyway).
    #[test]
    fn w4_g38_c3_pile_solid2_window() {
        let mut w = floor_world();
        assert!(pile_solid2(&w, 60, 40, false));
        let i = w.index(60, 40);
        // Every windowed kind: non-solid in both seed arms.
        for k in PILE_NONSOLID {
            w.tiles[i].kind = k;
            assert!(!pile_solid2(&w, 60, 40, false), "{k} is windowed out");
            assert!(!pile_solid2(&w, 60, 40, true), "{k} is windowed out (no-traps)");
        }
        // A boulder: solid on the classic seed, non-solid on no-traps.
        w.tiles[i].kind = 138;
        assert!(pile_solid2(&w, 60, 40, false));
        assert!(!pile_solid2(&w, 60, 40, true));
        // `:16869-16871`: FTW clears type 56 until `:21074` (after Piles).
        w.tiles[i].kind = 56;
        assert!(pile_solid2(&w, 60, 40, false), "56 solid on classic");
        w.seeds |= SeedFlags::FOR_THE_WORTHY;
        assert!(!pile_solid2(&w, 60, 40, false), "56 windowed on FTW");
        w.seeds = SeedFlags::none();
        // `:18138-18201`: errorWorld leaves the boulder family non-solid,
        // unless actuallyNoTrapsForRealIMeanIt vetoes the pass.
        w.tiles[i].kind = 138;
        w.micro_seeds = MicroSeedFlags::from_sum(MicroSeedFlags::ERROR_WORLD);
        assert!(!pile_solid2(&w, 60, 40, false), "errorWorld boulders are off");
        w.micro_seeds.insert(MicroSeedFlags::ACTUALLY_NO_TRAPS);
        assert!(pile_solid2(&w, 60, 40, false), "actuallyNoTraps skips the clear");
        w.micro_seeds = MicroSeedFlags::none();
        // The expanded static window: 481-483, 162, 232, 659 read non-solid.
        for k in [481u16, 482, 483, 162, 232, 659] {
            assert!(PILE_NONSOLID.contains(&k), "{k} in PILE_NONSOLID");
        }
    }

    /// W4-g38 C3: `pile_place_3x2` writes the 3×2 frames
    /// (`frameX = 54*style + dx*18`) and vetoes a boulder floor
    /// (`InvalidTileForPilesOrSpeleothems` `:39414`, the 186/187 veto `:52648`).
    #[test]
    fn w4_g38_c3_pile_place_3x2_frames_and_boulder_veto() {
        let mut w = floor_world();
        pile_place_3x2(&mut w, 60, 39, 186, 3, false);
        for dx in 0..3 {
            for dy in 0..2 {
                let t = w.tile(59 + dx, 38 + dy).unwrap();
                assert!(t.active());
                assert_eq!(t.kind, 186);
                assert_eq!(t.frame_x, (54 * 3 + dx * 18) as i16);
                assert_eq!(t.frame_y, (dy * 18) as i16);
            }
        }
        // A boulder under one column vetoes the whole write.
        let mut w2 = floor_world();
        let i = w2.index(60, 40);
        w2.tiles[i].kind = 138;
        pile_place_3x2(&mut w2, 60, 39, 186, 3, false);
        assert!(!w2.tile(59, 38).unwrap().active());
    }

    /// W4-g38 C3: `pile_place_small` — the 1×1 arm writes
    /// `frameX = 18*style` / `frameY = 18*size`, the lava veto refuses, and
    /// the 2×1 arm needs both floor columns.
    #[test]
    fn w4_g38_c3_pile_place_small_arms() {
        let mut w = floor_world();
        assert!(pile_place_small(&mut w, 60, 39, 12, 0, false));
        let t = w.tile(60, 39).unwrap();
        assert!(t.active());
        assert_eq!(t.kind, 185);
        assert_eq!(t.frame_x, 12 * 18);
        assert_eq!(t.frame_y, 0);
        // The 2×1 arm at (62, 39): both columns at row 40 are stone.
        assert!(pile_place_small(&mut w, 62, 39, 5, 1, false));
        assert_eq!(w.tile(62, 39).unwrap().frame_x, 5 * 36);
        assert_eq!(w.tile(63, 39).unwrap().frame_x, 5 * 36 + 18);
        // Lava refuses.
        let i = w.index(66, 39);
        w.tiles[i].liquid = 200;
        w.tiles[i].set_liquid_kind(LiquidKind::Lava);
        assert!(!pile_place_small(&mut w, 66, 39, 12, 0, false));
        assert!(!w.tile(66, 39).unwrap().active());
    }

    /// W4-g38 C3: `pile_fall` walks to the first active cell below, capped
    /// at `height - 5`.
    #[test]
    fn w4_g38_c3_pile_fall_walks_to_the_floor() {
        let w = floor_world();
        assert_eq!(pile_fall(&w, 60, 10), 39);
        // An already-seated point does not move.
        assert_eq!(pile_fall(&w, 60, 39), 39);
        // The bottom cap: an all-air column stops at height-5.
        let mut w2 = World::new("air".into(), 120, 120);
        w2.frame_important = vec![false; TILE_COUNT];
        assert_eq!(pile_fall(&w2, 60, 10), 115);
    }

    /// W4-g38 C3: the `denySomeGeneration` gate skips the whole pass without
    /// draws (the skyblock-without-rebuild arm).
    #[test]
    fn w4_g38_c3_pass_gate_skips_without_draws() {
        let layers = Layers {
            avg_surface: 40.0,
            world_surface: 40.0,
            rock_layer: 60.0,
            hell_top: 100,
            surface_low: 40.0,
            surface_high: 40.0,
            rock_low: 56.0,
            rock_high: 64.0,
        };
        let mut opts = GenOptions::default();
        opts.flags.insert(SeedFlags::SKYBLOCK);
        let mut w = floor_world();
        let before = w.tiles.clone();
        let mut rng = super::super::Rng(9);
        pass_piles(&mut w, &layers, &mut rng, &opts);
        assert_eq!(w.tiles, before);
        assert_eq!(rng.next_u32(), super::super::Rng(9).next_u32(), "no draw");
    }

    /// c3395 / `WorldGen.cs:60074`: the active-seat reset reads the EXISTING
    /// tile's frame-important flag (`!Main.tileFrameImportant[tile.type]`),
    /// not the incoming kind. 186/187 are frame-important themselves, so the
    /// old `!frame_important(kind)` made the reset dead.
    #[test]
    fn c3395_pile_place_tile_resets_against_the_existing_tile_flag() {
        // Active non-frame-important seat (stone 1): reset runs before the
        // refused 3×2 (no solid floor below -> the placement fails).
        let mut w = floor_world();
        let (x, y) = (60i32, 39i32);
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind: 1,
            flags: FLAG_ACTIVE | FLAG_HALF_BRICK,
            frame_x: 5,
            frame_y: 6,
            ..Default::default()
        };
        let fi = w.index(x, 40);
        w.tiles[fi] = Tile::default();
        pile_place_tile(&mut w, x, y, 186, 0, false);
        let t = w.tile(x, y).unwrap();
        assert!(!t.half_brick(), "halfBrick(false) on a non-important seat");
        assert_eq!((t.frame_x, t.frame_y), (0, 0), "frameX/Y = 0");
        assert!(t.active() && t.kind == 1, "the refused place keeps the seat");

        // Active frame-important seat (altar 26): the reset must not run.
        let mut w2 = floor_world();
        let i = w2.index(x, y);
        w2.tiles[i] = Tile {
            kind: 26,
            flags: FLAG_ACTIVE | FLAG_HALF_BRICK,
            frame_x: 36,
            frame_y: 18,
            ..Default::default()
        };
        let fi = w2.index(x, 40);
        w2.tiles[fi] = Tile::default();
        pile_place_tile(&mut w2, x, y, 186, 0, false);
        let t = w2.tile(x, y).unwrap();
        assert!(t.half_brick(), "frame-important seat keeps halfBrick");
        assert_eq!((t.frame_x, t.frame_y), (36, 18), "frames kept");
    }

    /// c3397 / `WorldGen.cs:59942`: `pile_place_tile` runs the gen-time
    /// existing-488 veto before the clear/reset arms (the Piles pass's large
    /// piles go through the full `PlaceTile`, not a bare `Place3x2`).
    #[test]
    fn c3397_pile_place_tile_vetoes_an_existing_fallen_log() {
        let mut w = floor_world();
        let i = w.index(60, 39);
        w.tiles[i] = Tile {
            kind: 488,
            flags: FLAG_ACTIVE,
            frame_x: 7,
            frame_y: 8,
            ..Default::default()
        };
        pile_place_tile(&mut w, 60, 39, 186, 0, false);
        let t = w.tile(60, 39).unwrap();
        assert!(t.active() && t.kind == 488, "the 488 veto leaves the log");
        assert_eq!((t.frame_x, t.frame_y), (7, 8), "the log is untouched");
    }

    /// c3396 / `WorldGen.cs:71257-71269`: `pile_floor` returns false for an
    /// out-of-bounds cell (SolidTile2's catch -> false), and the Piles-pass
    /// `tileSolid` window applies only to the Piles pass — the LivingTrees
    /// caller `place_small_pile_window` (`:28865`, inside `:15562-15802`)
    /// seats on the plain static table (192 is still solid until `:15800`).
    #[test]
    fn c3396_pile_floor_oob_and_living_trees_window() {
        let mut w = floor_world();
        assert!(!pile_floor(&w, -1, 40, false, true), "x < 0 is non-solid");
        assert!(!pile_floor(&w, 120, 40, false, true), "x >= width is non-solid");
        assert!(!pile_floor(&w, 60, -1, false, false), "y < 0 is non-solid");
        let i = w.index(60, 40);
        for k in [190u16, 192, 225] {
            w.tiles[i].kind = k;
            assert!(pile_floor(&w, 60, 40, false, false), "{k} solid in LivingTrees");
            assert!(!pile_floor(&w, 60, 40, false, true), "{k} windowed in Piles");
        }
        w.tiles[i].kind = 190;
        assert!(place_small_pile_window(&mut w, 60, 39, 12, 0));
        assert!(w.tile(60, 39).is_some_and(|t| t.active() && t.kind == 185));
        let mut w2 = floor_world();
        let i2 = w2.index(60, 40);
        w2.tiles[i2].kind = 190;
        assert!(
            !place_small_pile_window_trapped(&mut w2, 60, 39, 12, 0, false),
            "the Piles window refuses the 190 seat"
        );
    }
}

#[cfg(test)]
mod trap_tests {
    use super::*;
    use crate::tiledata::TILE_COUNT;

    /// A flat stone floor at row 40 with air above — the cave-floor seat the
    /// trap walks find.
    fn floor_world() -> World {
        let mut w = World::new("traps".into(), 120, 120);
        w.frame_important = vec![false; TILE_COUNT];
        for x in 0..120 {
            for y in 40..120 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        w
    }

    fn seeds_classic() -> TrapSeeds {
        TrapSeeds {
            no_traps: false,
            get_good: false,
            bees: false,
            remix: false,
            drunk: false,
            tenth: false,
            dont_starve: false,
            skyblock: false,
            poo: false,
            no_spiders: false,
        }
    }

    /// W4-g38 C2 (+ c3391): `trap_solid` is `WorldGen.SolidTile`
    /// (`WorldGen.cs:70872-70893`): the bubble 379 follows `Main.tileSolid`
    /// (`Main.cs:9754` = true; only the Traps pass clears it `:18790` and
    /// restores `:18914`), so the HellFort `SolidTile` probes (`:33472`,
    /// `:33422`) see 379 solid, while the Traps-pass wrapper
    /// [`trap_solid_window`] sees it non-solid; the boulder family rides the
    /// `SetBoulderSolidity` window (`:11035-11046`).
    #[test]
    fn w4_g38_c2_trap_solid_bubble_and_boulder_windows() {
        let mut w = floor_world();
        // Stone is solid in both windows.
        assert!(trap_solid(&w, 60, 40, true));
        assert!(trap_solid(&w, 60, 40, false));
        // A bubble 379 is solid outside the Traps pass (`tileSolid[379] =
        // true`, Main.cs:9754) and non-solid inside it (`:18790`).
        let i = w.index(60, 40);
        w.tiles[i].kind = 379;
        assert!(trap_solid(&w, 60, 40, true));
        assert!(trap_solid(&w, 60, 40, false));
        assert!(!trap_solid_window(&w, 60, 40, true));
        assert!(!trap_solid_window(&w, 60, 40, false));
        // A boulder 138 is solid only while boulder_solid is true.
        w.tiles[i].kind = 138;
        assert!(trap_solid(&w, 60, 40, true));
        assert!(!trap_solid(&w, 60, 40, false));
        assert!(trap_solid_window(&w, 60, 40, true));
        assert!(!trap_solid_window(&w, 60, 40, false));
    }

    /// c3391 / `WorldGen.cs:33470-33488`: `HellFort_AttemptToPlaceDoor` runs
    /// from `AddHellHouses` (`:32474`), where `Main.tileSolid[379]` is true
    /// (`Main.cs:9754`; the Traps pass's `:18790` clear is long restored at
    /// `:18914`). Both `SolidTile(..., noDoors: true)` probes must accept a
    /// bubble 379 and the door lands at `doorY - 1`.
    #[test]
    fn c3391_hell_fort_door_probes_treat_bubble_379_as_solid() {
        let mut w = floor_world();
        let i = w.index(60, 36);
        w.tiles[i] = Tile {
            kind: 379,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let i = w.index(60, 40);
        w.tiles[i].kind = 379;
        let door_x = [60i32; 5];
        let door_y = [40i32; 10];
        let mut rng = super::super::Rng(1);
        assert!(
            hell_fort_try_door(&mut w, 0, 0, &door_x, &door_y, 0, 0, &mut rng),
            "379 is solid for the HellFort SolidTile probes"
        );
        // `PlaceDoor(dx, doorY - 2, 10, style 0)` (`WorldGen.cs:32093-32104`):
        // all three rows (37..=39) active type 10, frameY 0/18/36, one
        // `Next(3)` draw per row in top-to-bottom order.
        let mut expect = super::super::Rng(1);
        for (row, fy) in [(37i32, 0i16), (38, 18), (39, 36)] {
            let t = w.tile(60, row).unwrap();
            assert!(t.active() && t.kind == 10, "door row {row}");
            assert_eq!(t.frame_y, fy, "frameY row {row}");
            assert_eq!(
                t.frame_x,
                (expect.range(0, 3) * 18) as i16,
                "frameX row {row}"
            );
        }
        assert_eq!(rng.next_u32(), expect.next_u32(), "three Next(3) draws");
    }

    /// c31695 + c31696/c31698/c31699: `PlaceTile`'s active-cell
    /// `ResetsHalfBrickPlacementAttempt` reset (`WorldGen.cs:60074-60079`)
    /// clears halfBrick + frames on a non-frame-important cell before the
    /// `case 19` arm (`:60818-60822`) writes `frameY = 18 * style`.
    #[test]
    fn c31695_place_tile_active_reset_and_platform_style_row() {
        let mut w = floor_world();
        let i = w.index(60, 39);
        w.tiles[i] = Tile {
            kind: 1,
            flags: FLAG_ACTIVE | FLAG_HALF_BRICK,
            frame_x: 54,
            frame_y: 36,
            ..Default::default()
        };
        let mut rng = super::super::Rng(1);
        assert!(trap_place_tile(&mut w, 60, 39, 19, 13, true, &mut rng));
        let t = w.tile(60, 39).unwrap();
        assert!(t.active());
        assert_eq!(t.kind, 19);
        assert_eq!(t.frame_y, 234);
        assert_eq!(t.frame_x, 0);
        assert!(!t.half_brick());
    }

    /// W4-g38 C2: `trap_place_1x1` — the pressure plate needs a solid floor
    /// and an empty cell, and writes `frameY = 18 * style`.
    #[test]
    fn w4_g38_c2_place_1x1_plate_frames_and_floor() {
        let mut w = floor_world();
        trap_place_1x1(&mut w, 60, 39, 135, 7);
        let t = w.tile(60, 39).unwrap();
        assert!(t.active());
        assert_eq!(t.kind, 135);
        assert_eq!(t.frame_y, 126);
        // An occupied cell is refused.
        let before = w.tiles.clone();
        trap_place_1x1(&mut w, 60, 39, 135, 2);
        assert_eq!(w.tiles, before);
        // No floor → refused.
        trap_place_1x1(&mut w, 60, 20, 135, 2);
        assert!(!w.tile(60, 20).unwrap().active());
    }

    /// W4-g38 C2: `trap_place_2x2` — the boulder body writes the 2×2 frames
    /// at `(x-1, y-1)` and needs both floor columns solid. Style 0 pins the
    /// plain `frameY = l*18`; style 1 shifts every row by `num` (36, or 38
    /// for the 172 boulder).
    #[test]
    fn w4_g38_c2_place_2x2_boulder_frames() {
        let mut w = floor_world();
        trap_place_2x2(&mut w, 60, 39, 138, 0);
        for (dx, dy) in [(0i32, 0i32), (1, 0), (0, 1), (1, 1)] {
            let t = w.tile(59 + dx, 38 + dy).unwrap();
            assert!(t.active());
            assert_eq!(t.kind, 138);
            assert_eq!(t.frame_x, (dx * 18) as i16);
            assert_eq!(t.frame_y, (dy * 18) as i16);
        }
        // A non-zero style rides the frameY base (`style * num`).
        let mut w3 = floor_world();
        trap_place_2x2(&mut w3, 60, 39, 138, 1);
        assert_eq!(w3.tile(59, 38).unwrap().frame_y, 36, "style 1 row 0");
        assert_eq!(w3.tile(59, 39).unwrap().frame_y, 54, "style 1 row 1");
        // A missing floor column vetoes the whole write.
        let mut w2 = floor_world();
        let i = w2.index(60, 40);
        w2.tiles[i] = Tile::default();
        trap_place_2x2(&mut w2, 60, 39, 138, 0);
        assert!(!w2.tile(59, 38).unwrap().active());
    }

    /// W4-g38 C2: the dart trap places a plate + dart + red wire on a flat
    /// floor with solid walls to both sides.
    #[test]
    fn w4_g38_c2_dart_trap_places_plate_dart_and_wire() {
        let mut w = floor_world();
        // Build two stone walls at x=40 and x=80, rows 30..40, so the dart
        // walk finds a housing 5..50 tiles from the plate at x=60.
        for y in 30..40 {
            for x in [40, 80] {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
            }
        }
        let seeds = seeds_classic();
        let mut rng = super::super::Rng(11);
        // The plate seat is row 39 (air over the row-40 floor).
        let ok = place_trap_dart(&mut w, 60, 39, &mut rng, &seeds, true);
        assert!(ok, "the dart trap places");
        // The plate at (60, 39).
        assert!(w.tile(60, 39).is_some_and(|t| t.active() && t.kind == 135));
        // The dart 137 sits in a WALL column (40 or 80 — the two housing
        // walls), on the wire row, and the plate row carries no dart.
        let darts: Vec<(i32, i32)> = (0..w.width)
            .flat_map(|x| (0..w.height).map(move |y| (x, y)))
            .filter(|&(x, y)| {
                w.tile(x, y).is_some_and(|t| t.active() && t.kind == 137)
            })
            .collect();
        assert_eq!(darts.len(), 1, "exactly one dart trap ({darts:?})");
        let (dx, dy) = darts[0];
        assert!(
            dx == 40 || dx == 80,
            "the dart housing is one of the fixture walls ({dx})"
        );
        assert!((36..=39).contains(&dy), "the dart row is the wire row ({dy})");
        assert!(
            w.wires.get(dx, dy, crate::wiring::WireColor::Red),
            "the dart cell is wired"
        );
        assert!(w.wires.get(60, 39, crate::wiring::WireColor::Red));
        assert!(
            !w.tile(60, 39).is_some_and(|t| t.active() && t.kind == 137),
            "the plate cell is not a dart"
        );
    }

    /// W4-g38 C2: the pass gates — actuallyNoTraps and the bees gate skip
    /// without drawing; the sub-vanilla width guard skips the trap loop.
    #[test]
    fn w4_g38_c2_pass_gates_skip_without_draws() {
        let layers = Layers {
            avg_surface: 40.0,
            world_surface: 40.0,
            rock_layer: 60.0,
            hell_top: 100,
            surface_low: 40.0,
            surface_high: 40.0,
            rock_low: 56.0,
            rock_high: 64.0,
        };
        // actuallyNoTraps skips the whole pass (no draws).
        let mut opts = GenOptions::default();
        opts.micro_flags.insert(MicroSeedFlags::ACTUALLY_NO_TRAPS);
        let mut w = floor_world();
        let before = w.tiles.clone();
        let mut pets = 0;
        let mut rng = super::super::Rng(5);
        pass_traps(&mut w, &layers, 80, 100, &mut rng, &opts, &mut pets, (0, 0));
        assert_eq!(w.tiles, before);
        assert_eq!(rng.next_u32(), super::super::Rng(5).next_u32(), "no draw");
        // bees && !noTraps && !remix skips too.
        let mut bees = GenOptions::default();
        bees.flags.insert(SeedFlags::NOT_THE_BEES);
        let mut rng2 = super::super::Rng(5);
        pass_traps(&mut w, &layers, 80, 100, &mut rng2, &bees, &mut pets, (0, 0));
        assert_eq!(w.tiles, before);
        assert_eq!(rng2.next_u32(), super::super::Rng(5).next_u32(), "no draw");
    }

    /// c3393: `TrapSeeds.no_spiders` is `SecretSeed.Variations.noSpiders`
    /// (`WorldGen.cs:305-315`: `noSpiderCaves.Enabled && !manySpiderCaves.Enabled`),
    /// not the old `< 4` secret-seed proxy.
    #[test]
    fn trap_seeds_no_spiders_follows_the_many_spider_caves_veto() {
        let mut opts = GenOptions::default();
        assert!(!TrapSeeds::from_opts(&opts).no_spiders, "off by default");
        opts.micro_flags.insert(MicroSeedFlags::NO_SPIDER_CAVES);
        assert!(
            TrapSeeds::from_opts(&opts).no_spiders,
            "noSpiderCaves alone"
        );
        opts.micro_flags.insert(MicroSeedFlags::MANY_SPIDER_CAVES);
        assert!(
            !TrapSeeds::from_opts(&opts).no_spiders,
            "manySpiderCaves vetoes noSpiderCaves (:309-312)"
        );
    }

    /// c3392 / `WorldGen.cs:64514-64518` + `Tile.cs:904-909`: `trap_kill`
    /// runs `ClearBlockPaintAndCoating` — clears paint, the fullbright
    /// (Glow) flag and the world invisible-block (Echo) coating too.
    #[test]
    fn c3392_trap_kill_clears_fullbright_and_invisible_coating() {
        let mut w = floor_world();
        let (x, y) = (60i32, 30i32);
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind: 1,
            flags: FLAG_ACTIVE | crate::tile::FLAG_FULLBRIGHT,
            ..Default::default()
        };
        w.tiles[i].set_paint(5);
        w.set_invisible_block(x, y, true);
        trap_kill(&mut w, x, y, &mut super::super::Rng(1));
        let t = w.tile(x, y).unwrap();
        assert!(!t.active(), "active(false)");
        assert_eq!(t.kind, 0, "type zeroed");
        assert_eq!(t.paint(), 0, "color(0)");
        assert!(!t.fullbright_block(), "fullbrightBlock(false)");
        assert!(!w.invisible_block(x, y), "invisibleBlock(false)");
    }

    /// c3394 / `WorldGen.cs:8863`: on a dualDungeons world
    /// `placeTrap_CanContinue` refuses a point inside the potential dungeon
    /// bounds (`DualDungeon_AllowTrapGenerationInDungeon` is false in the
    /// worldgen Traps pass, `GenVars.cs:206` + `DungeonGlobalTraps.cs:154`);
    /// a classic world and an out-of-bounds dual point are accepted.
    #[test]
    fn c3394_trap_can_continue_dual_dungeon_bounds() {
        let w = floor_world();
        let (left, top, right, bottom) = potential_dungeon_bounds(&w);
        let (ix, iy) = ((left + right) / 2, (top + bottom) / 2);
        let ox = left - 1;
        assert!(trap_can_continue(&w, ix, iy), "classic accepts in-bounds");
        assert!(trap_can_continue(&w, ox, iy), "classic accepts out-of-bounds");
        let mut dual = floor_world();
        dual.micro_seeds.insert(MicroSeedFlags::DUAL_DUNGEONS);
        assert!(
            !trap_can_continue(&dual, ix, iy),
            "dualDungeons refuses inside the potential dungeon bounds"
        );
        assert!(
            trap_can_continue(&dual, ox, iy),
            "dualDungeons accepts outside the bounds"
        );
        // The wall-350 veto still wins independent of the seed flags.
        let mut wall = floor_world();
        let i = wall.index(ix, iy);
        wall.tiles[i].wall = 350;
        assert!(!trap_can_continue(&wall, ix, iy), "wall 350 refuses");
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use super::super::noise::Rng;

    /// A mud world with a jungle-grass (60) band in the shrine y-range —
    /// the origin gate (`tile.type == 60`) passes inside it.
    fn jungle_world(width: i32, height: i32) -> World {
        let mut w = World::new("shrines".into(), width, height);
        for x in 0..width {
            for y in 0..height {
                let i = w.index(x, y);
                w.tiles[i] = Tile { kind: 59, wall: 15, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for x in 40..width / 2 - 40 {
            for y in 300..500 {
                let i = w.index(x, y);
                w.tiles[i].kind = 60;
            }
        }
        w
    }

    /// The faithful pass places hut shells of the picked material with the
    /// matching interior wall, and returns one chest spot per hut.
    #[test]
    fn the_shrine_pass_places_the_hut_material_and_wall() {
        let mut w = jungle_world(1200, 1000);
        let spots = pass_jungle_shrines(
            &mut w,
            1000,
            250.0,
            450.0,
            119,
            &mut Vec::new(),
            &mut Rng(0x5EED),
        );
        assert!(!spots.is_empty(), "the pass places huts on the grass band");
        for &(x, y) in &spots {
            // The hut half-extents roll `Next(2, 4)` (2 or 3), so the shell
            // corner is 3 or 4 cells out; accept whichever size this hut rolled.
            let shell_ok = [(-3, -3), (-3, -4), (-4, -3), (-4, -4)].iter().any(|&(dx, dy)| {
                w.tile(x + dx, y + dy)
                    .is_some_and(|t| t.active() && t.kind == 119)
            });
            assert!(shell_ok, "the shell at ({x},{y})");
            // The interior carries the hut wall (23 for 119) and is carved:
            // the C# writes `active(false)` + the wall on every interior
            // cell (`:16154-16155`). At most one cell of the 3×3 around the
            // origin holds the torch, so >= 8 inactive cells pin the carve.
            let inner = w.tile(x, y).unwrap();
            assert_eq!(inner.wall, 23, "the interior wall at ({x},{y})");
            let inactive = (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dy| (dx, dy)))
                .filter(|&(dx, dy)| w.tile(x + dx, y + dy).is_some_and(|t| !t.active()))
                .count();
            assert!(
                inactive >= 8,
                "the interior is carved at ({x},{y}) ({inactive}/9 inactive)"
            );
        }
    }

    /// The a == b determinism witness: two runs over identical worlds draw
    /// identical streams and write identical tiles (the full Tile).
    #[test]
    fn the_shrine_pass_is_reproducible_for_a_seed() {
        let run = || {
            let mut w = jungle_world(1200, 1000);
            let spots = pass_jungle_shrines(
                &mut w,
                1000,
                250.0,
                450.0,
                120,
                &mut Vec::new(),
                &mut Rng(42),
            );
            (w, spots)
        };
        let (a, sa) = run();
        let (b, sb) = run();
        assert_eq!(sa, sb, "the chest spots");
        assert_eq!(a.tiles, b.tiles, "a == b — the full tile state");
    }

    /// The sub-vanilla valve: a collapsed y band skips the pass before any
    /// draw (the C# `Next` would throw on the empty range).
    #[test]
    fn the_shrine_pass_skips_a_collapsed_band() {
        let mut w = jungle_world(1200, 512);
        let spots = pass_jungle_shrines(
            &mut w,
            1000,
            250.0,
            450.0,
            119,
            &mut Vec::new(),
            &mut Rng(7),
        );
        assert!(spots.is_empty(), "the collapsed band places nothing");
    }

    /// The proximity veto: a hive tile (225) inside the 30-radius scan
    /// refuses THAT origin; the shrine band around it still builds huts.
    /// (The old test repainted the whole band with 225, so every origin
    /// failed the type-60 gate before the veto was ever reached and the
    /// `spots.is_empty()` assert was satisfied by the wrong gate.)
    #[test]
    fn the_shrine_pass_refuses_near_a_hive() {
        let mut hived = jungle_world(1200, 1000);
        for x in 290..330 {
            for y in 390..430 {
                let i = hived.index(x, y);
                hived.tiles[i].kind = 225;
            }
        }
        let spots_hived = pass_jungle_shrines(
            &mut hived,
            1000,
            250.0,
            450.0,
            119,
            &mut Vec::new(),
            &mut Rng(3),
        );
        assert!(
            !spots_hived.is_empty(),
            "the hive-free origins still build (the veto is local)"
        );
        // The same seed over the hive-free band: the stamped box must change
        // at least one accept/retry, proving the scan really ran.
        let mut clean = jungle_world(1200, 1000);
        let spots_clean = pass_jungle_shrines(
            &mut clean,
            1000,
            250.0,
            450.0,
            119,
            &mut Vec::new(),
            &mut Rng(3),
        );
        assert!(
            spots_hived != spots_clean,
            "the hive box changed the origin walk (the veto fired)"
        );
    }

    /// c31637-c31639 / `WorldGen.cs:16112` + `StructureMap.cs:33-39`: the
    /// shrine `CanPlace` reads the SHARED protected map (the Shimmer 200×200
    /// rect and any earlier pass's rects) and pushes each placed hut's area
    /// back into it (`:16211`).
    #[test]
    fn the_shrine_pass_shares_the_protected_map() {
        let mut clean = jungle_world(1200, 1000);
        let mut shared: Vec<(i32, i32, i32, i32)> = Vec::new();
        let spots = pass_jungle_shrines(
            &mut clean,
            1000,
            250.0,
            450.0,
            119,
            &mut shared,
            &mut Rng(3),
        );
        assert!(!spots.is_empty(), "the clean band builds huts");
        assert_eq!(shared.len(), spots.len(), "each hut registers its area rect");
        // A prior protected rect covering the whole hut band vetoes every
        // origin (the C# global `_protectedStructures` check).
        let mut blocked = jungle_world(1200, 1000);
        let mut prior: Vec<(i32, i32, i32, i32)> = vec![(0, 200, 600, 400)];
        let refused = pass_jungle_shrines(
            &mut blocked,
            1000,
            250.0,
            450.0,
            119,
            &mut prior,
            &mut Rng(3),
        );
        assert!(refused.is_empty(), "the shared protected rect vetoes the band");
        assert_eq!(prior.len(), 1, "nothing is registered on a veto");
        assert!(!blocked.tile(300, 400).is_some_and(|t| t.kind == 119), "no hut shell");
    }

    /// A sand world: air above row 100, solid sand below, the surface line
    /// BELOW the first sand row (110) — the C# descent loop stops on the
    /// first active tile and the `j >= worldSurface` gate must not fire, so
    /// the surface line has to sit under the sand top.
    fn sand_world(w: i32, h: i32) -> World {
        let mut world = World::new("pyr".into(), w, h);
        world.world_surface = 110.0;
        world.rock_layer = 300.0;
        for x in 0..w {
            for y in 100..h {
                let i = world.index(x, y);
                world.tiles[i].kind = super::super::TILE_SAND;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        world
    }

    /// W4-c33: the anchor loop's gates — a slot inside the 300 margins on
    /// sand builds the 151 hull (never the retired 480); a slot in the
    /// dungeon's 15 % band builds nothing.
    #[test]
    fn the_pyramid_anchor_loop_gates_and_builds_the_151_hull() {
        let mut world = sand_world(1200, 600);
        // The dungeon sits right (x 900): its 15 % exclusion band is
        // x > 900 - 180 = 720. The anchor at 500 passes; 800 fails.
        let mut rng = super::super::Rng(0x9E37);
        let placed = pass_pyramids(
            &mut world,
            &[500, 800],
            &[100, 100],
            2,
            900,
            false,
            false,
            None,
            None,
            &mut rng,
            None,
        );
        assert_eq!(placed, 1, "only the clear anchor builds");
        let brick = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == TILE_PYRAMID_BRICK)
            .count();
        assert!(brick > 500, "the 151 hull ({brick})");
        assert!(
            !world.tiles.iter().any(|t| t.active() && t.kind == 480),
            "the retired 480 hull never appears"
        );
        // The wall-34 sweep ran inside the hull.
        let walls = world
            .tiles
            .iter()
            .filter(|t| t.wall == WALL_PYRAMID_BRICK)
            .count();
        assert!(walls > 100, "the wall-34 interiors ({walls})");
    }

    /// W4-c33: the 220 spacing — two anchors closer than 220 build one
    /// pyramid; the drunk seed's 110 spacing admits the pair at 150 apart.
    #[test]
    fn the_pyramid_spacing_gate_halves_under_drunk() {
        let mut world = sand_world(1200, 600);
        let mut rng = super::super::Rng(7);
        let placed = pass_pyramids(
            &mut world,
            &[400, 550],
            &[100, 100],
            2,
            1100,
            false,
            false,
            None,
            None,
            &mut rng,
            None,
        );
        assert_eq!(placed, 1, "150 < 220 — the second slot skips");
        let mut world = sand_world(1200, 600);
        let mut rng = super::super::Rng(7);
        let placed = pass_pyramids(
            &mut world,
            &[400, 550],
            &[100, 100],
            2,
            1100,
            false,
            true,
            None,
            None,
            &mut rng,
            None,
        );
        assert_eq!(placed, 2, "drunk: 150 >= 110 — both slots build");
    }

    /// W4-c33: the chamber furniture — the style-1 chest (the Pharaoh
    /// family), the 185 piles, the 91 banners and the 28 pots all land
    /// inside a built pyramid.
    #[test]
    fn the_pyramid_chamber_carries_its_furniture() {
        let mut world = sand_world(1200, 600);
        let mut rng = super::super::Rng(0xC33);
        let placed = pass_pyramids(&mut world, &[500], &[100], 1, 1100, false, false, None, None, &mut rng, None);
        assert_eq!(placed, 1);
        let count = |kind: u16| {
            world
                .tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind)
                .count()
        };
        assert!(
            count(TILE_CHEST) >= 4,
            "the chamber chest ({})",
            count(TILE_CHEST)
        );
        assert!(count(TILE_SMALL_PILES) > 0, "the small piles");
        assert!(count(TILE_BANNER) > 0, "the banners");
        assert!(count(TILE_POT) > 0, "the pot row");
        // The chest's style is 1 (the gold frame base: the 2-wide chest
        // sheet is 36 px per style, so the base column is 36*1 = 36).
        let chest = world
            .tiles
            .iter()
            .find(|t| t.active() && t.kind == TILE_CHEST && t.frame_y == 0)
            .unwrap();
        assert_eq!(chest.frame_x, 36, "the style-1 frame column");
    }
    /// W4-c33 witness PORTED onto d103's signature (research/120 section 5): a
    /// water-filled basin over a sand floor takes style-17 chests (frame
    /// base column 36x17 = 612, right sibling 630 — the two-column chest
    /// grid of `PlaceChestDirect`, `WorldGen.cs:58436-58451`).
    ///
    /// a02-S8-4: the treasure arm is gated on `liquid > 250`
    /// (`WorldGen.cs:17377`) and the scatter arm is the separate
    /// `9 * width / 4200` loop (`:17389`), so the test pins both: a
    /// scatter-only run (`num_ocean_cave_treasure = 0`) still stocks the
    /// basin, and a dry run places nothing.
    #[test]
    fn the_water_chests_pass_stocks_the_basin() {
        let basin = |water: bool, height: i32| {
            let mut world = World::new("wc".into(), 1200, height);
            world.world_surface = 100.0;
            world.rock_layer = 300.0;
            for x in 0..1200 {
                for y in 140..height {
                    let i = world.index(x, y);
                    world.tiles[i].kind = super::super::TILE_SAND;
                    world.tiles[i].flags |= FLAG_ACTIVE;
                }
                if water {
                    for y in 100..140 {
                        let i = world.index(x, y);
                        world.tiles[i].liquid = 255;
                    }
                }
            }
            world
        };
        let run = |treasure: i32, water: bool, height: i32| {
            let mut world = basin(water, height);
            let mut gv = crate::worldgen::pipeline::GenVars::default();
            gv.num_ocean_cave_treasure = treasure;
            gv.ocean_cave_treasure = [(300, 120), (900, 120)];
            let mut rng = super::super::Rng(0x0CEA);
            crate::worldgen::water_chests::pass_water_chests(
                &mut world,
                &mut gv,
                100.0,
                300.0,
                crate::worldgen::buried_chest::ChestSeedFlags::default(),
                false,
                &mut rng,
                None,
            );
            world
        };
        let chests_of = |w: &World| {
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == TILE_CHEST && t.frame_y == 0)
                .count()
        };
        let a = run(2, true, 600);
        let b = run(2, true, 600);
        for (ta, tb) in a.tiles.iter().zip(&b.tiles) {
            assert_eq!(ta, tb, "the a == b determinism half");
        }
        // Every placed chest is the style-17 water chest (frame base
        // 36*17 = 612).
        let chests: Vec<_> = a
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == TILE_CHEST && t.frame_y == 0)
            .collect();
        assert!(!chests.is_empty(), "the basin takes water chests");
        for c in chests {
            // The 2x2 chest has TWO top-row cells: the left at the style
            // base (36*17 = 612) and its right sibling at +18 (630) —
            // `PlaceChestDirect` writes `36 * style` / `18 + 36 * style`.
            assert!(
                c.frame_x == 612 || c.frame_x == 630,
                "the style-17 frame columns ({})",
                c.frame_x
            );
        }
        // The scatter arm alone still stocks the basin.
        let scatter_only = run(0, true, 600);
        assert!(
            chests_of(&scatter_only) > 0,
            "the 9·width/4200 scatter stocks the basin without treasure anchors"
        );
        // A dry basin places nothing: the treasure arm gates on the water
        // column (`:17377`). The scatter redraw is UNBOUNDED in the C#
        // (`:17436-17440` spins until a water cell appears), so a waterless
        // fixture must not enter it — the port's sub-vanilla size guard
        // (`uw < 1`, the module note) is the documented escape. The 200-tall
        // world keeps the full 1200-wide basin and both in-bounds anchors,
        // and only shortens the depth so that guard trips before the
        // scatter.
        let dry = run(2, false, 200);
        assert_eq!(chests_of(&dry), 0, "no water, no water chest");
    }

    /// c3384 / `WorldGen.cs:15859`: the altar middle-10 % band compares as
    /// doubles (`(double)num2 > maxTilesX * 0.45 && (double)num2 <
    /// maxTilesX * 0.55`). At width 6400 the upper threshold is
    /// 3520.0000000000005, so x == 3520 is still in-band (the old
    /// `x < (6400 * 0.55) as i32` truncated to 3520 and accepted it).
    #[test]
    fn c3384_altar_mid_band_uses_the_double_thresholds() {
        assert!(altar_in_mid_band(6400, 3520), "3520 < 3520.0000000000005");
        assert!(!altar_in_mid_band(6400, 3521));
        assert!(!altar_in_mid_band(6400, 2880), "2880 > 2880.0 is false");
        assert!(altar_in_mid_band(6400, 2881));
        assert!(!altar_in_mid_band(4200, 1890), "1890 > 1890.0 is false");
        assert!(altar_in_mid_band(4200, 1891));
        assert!(altar_in_mid_band(4200, 2309));
        assert!(!altar_in_mid_band(4200, 2310));
    }

    /// c3385 / `WorldGen.cs:15886-15893`: `IsTileNearby` skips `Place3x2`,
    /// then an already-altar centre (`type == 26`) breaks the retry loop
    /// without burning the 10 000-spot retry stream. The fixture width 1200
    /// keeps C#'s `Next(281, maxTilesX - 3 - 280)` = `Next(281, 917)` valid
    /// (the old 378-wide fixture's `[94, 95)` band was the port's sub-vanilla
    /// clamp, not a C#-derivable band: `Next(281, 95)` throws in C#).
    #[test]
    fn c3385_altar_nearby_centre_breaks_without_retrying() {
        // width 1200 -> x band Next(281, 917); height 500 with the surface
        // lines below -> y band Next(0, 33), all above oceanLevel -10 (so no
        // beach re-roll) and > 150 from the (0, 0) shimmer; count = 1.
        let mut w = World::new("altar".into(), 1200, 500);
        w.world_surface = 100.0;
        w.rock_layer = -200.0;
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        let mut expect = Rng(7);
        let x = expect.range(281, 917);
        let y = expect.range(0, 33);
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind: TILE_ALTAR, flags: FLAG_ACTIVE, ..Default::default() };
        let mut rng = Rng(7);
        let placed = pass_altars(&mut w, false, false, None, &mut rng);
        assert_eq!(placed, 0, "an existing altar is not re-placed");
        assert_eq!(w.tile(x, y).unwrap().kind, TILE_ALTAR);
        assert_eq!(
            rng.next_u32(),
            expect.next_u32(),
            "only the x + y draws: the nearby centre altar breaks out"
        );
    }

    /// c3383 / `WorldGen.cs:15844-15852`: the altar count is
    /// `(int)(maxTilesX * maxTilesY * 3.3E-06)`, remix `*= 3`, then
    /// dualDungeons `/= 2` (integer division, in that order).
    #[test]
    fn c3383_altar_count_halves_under_dual_dungeons() {
        // 4200x1200 -> 16; x3 remix -> 48; /2 dual -> 24.
        assert_eq!(altar_count(4200, 1200, false, false), 16);
        assert_eq!(altar_count(4200, 1200, true, false), 48);
        assert_eq!(altar_count(4200, 1200, false, true), 8);
        assert_eq!(altar_count(4200, 1200, true, true), 24);
        // 1000x1000 -> 3; dual truncates to 1; remix 9 -> dual 4.
        assert_eq!(altar_count(1000, 1000, false, false), 3);
        assert_eq!(altar_count(1000, 1000, false, true), 1);
        assert_eq!(altar_count(1000, 1000, true, true), 4);
    }

    /// c3383 / `WorldGen.cs:15868` + `DungeonUtils.cs:2113-2133/2141-2154`:
    /// the dualDungeons re-roll tests the inner potential bounds — the outer
    /// rect shrunk by `innerBuffer` 10 on every side — and is not gated by
    /// the port's sub-vanilla `inland` guard.
    #[test]
    fn c3383_altar_rerolls_inside_dual_dungeon_inner_bounds() {
        let mut w = sand_world(1400, 600);
        w.micro_seeds.insert(MicroSeedFlags::DUAL_DUNGEONS);
        w.dungeon_x = 1400; // the world-side dungeon sits Right
        // The world-side (Right) outer and inner rects.
        let (ol, ot, orr, ob) = potential_dungeon_bounds(&w);
        let (il, it, ir, ib) = potential_dungeon_bounds_inner(&w);
        assert_eq!((il, it, ir, ib), (ol + 10, ot + 10, orr - 10, ob - 10));
        assert!(in_any_potential_dungeon_bounds(&w, il - 1, it, 0));
        assert!(!in_any_inner_potential_dungeon_bounds(&w, il - 1, it, 0));
        assert!(in_any_inner_potential_dungeon_bounds(&w, il, it, 0));
        assert!(in_any_inner_potential_dungeon_bounds(&w, ir - 1, ib - 1, 0));
        assert!(!in_any_inner_potential_dungeon_bounds(&w, ir, ib - 1, 0));
        assert!(!in_any_inner_potential_dungeon_bounds(&w, il, ib, 0));
        // dualDungeons registers the second (Left) dungeon too
        // (`WorldGen.cs:11483-11486`, `DungeonUtils.cs:2144-2147`): both rects
        // veto; the old single right-side rect missed the Left dungeon.
        let (ll, lt, lr, lb) = potential_dungeon_bounds_with_buffer(&w, 0, true);
        let (lil, lit, lir, lib) = potential_dungeon_bounds_with_buffer(&w, 10, true);
        assert!(lr < ol, "the Left rect sits before the Right ({lr} < {ol})");
        assert_eq!((lil, lit, lir, lib), (ll + 10, lt + 10, lr - 10, lb - 10));
        assert!(in_any_potential_dungeon_bounds(&w, ll, lt, 0));
        assert!(!in_any_potential_dungeon_bounds(&w, ll - 1, lt, 0));
        assert!(in_any_inner_potential_dungeon_bounds(&w, lil, lit, 0));
        assert!(!in_any_inner_potential_dungeon_bounds(&w, lil - 1, lit, 0));
        // Underground-entrance seeds switch the top band to worldSurfaceHigh
        // (`DungeonUtils.cs:2117`, `SpecialSeedFeatures.cs:65-75`).
        let mut drunk = sand_world(1400, 600);
        drunk.seeds.insert(SeedFlags::DRUNK);
        let (_, dt, _, _) = potential_dungeon_bounds_with_buffer(&drunk, 0, true);
        assert!(dt > ot, "drunk top band uses worldSurfaceHigh ({dt} > {ot})");
        let (x, y) = (il + 10, it + 10);
        let ocean_level = (w.world_surface + w.rock_layer) / 2.0 + 40.0;
        assert!(
            !altar_needs_reroll(&w, x, y, true, ocean_level, (0, 0), false),
            "classic accepts an inner-bounds point"
        );
        assert!(
            altar_needs_reroll(&w, x, y, true, ocean_level, (0, 0), true),
            "dualDungeons re-rolls an inner-bounds point"
        );
        assert!(
            !altar_needs_reroll(&w, x, y, false, ocean_level, (0, 0), false),
            "sub-vanilla guard still skips the beach arm"
        );
        assert!(
            altar_needs_reroll(&w, x, y, false, ocean_level, (0, 0), true),
            "the dualDungeons inner arm runs even when the beach guard is off"
        );
    }

    /// c3386 / `WorldGen.cs:15485-15496`: on the dualDungeons seed the
    /// pyramid anchor probes `InAnyPotentialDungeonBounds(num, k + num2, 5)`
    /// after `k--`; a hit lifts `k` by 50 and shortens `num2` to 100, and a
    /// probe that still hits skips the anchor (`continue`).
    #[test]
    fn c3386_pyramid_dual_dungeon_bounds_shift_and_continue() {
        // Outer bounds for 1200x600 (surface 110): x [660, 1140), y [120, 390);
        // fluff 5 -> x [655, 1145), y [115, 395).
        // 1) Anchor 700, first sand row 100: after `k--` k = 99, probe y =
        //    99 + 125 = 224 hits; the shift gives k = 49, num2 = 100, probe
        //    y = 149 still hits -> `continue` (no pyramid).
        let mut dual_skip = sand_world(1200, 600);
        dual_skip.micro_seeds.insert(MicroSeedFlags::DUAL_DUNGEONS);
        let mut rng = super::super::Rng(7);
        let placed = pass_pyramids(
            &mut dual_skip,
            &[700],
            &[100],
            1,
            1100,
            false,
            false,
            None,
            None,
            &mut rng,
            None,
        );
        assert_eq!(placed, 0, "still in bounds after the shift -> continue");
        assert!(!dual_skip
            .tiles
            .iter()
            .any(|t| t.active() && t.kind == TILE_PYRAMID_BRICK));

        // 2) First sand row 60: after `k--` k = 59, probe y = 184 hits; the
        //    shift gives k = 9, num2 = 100, probe y = 109 < 115 misses ->
        //    the pyramid builds (its own dual veto at 9 + 100 = 109 misses).
        let mut dual_shift = sand_world(1200, 600);
        dual_shift.micro_seeds.insert(MicroSeedFlags::DUAL_DUNGEONS);
        for x in 0..1200 {
            for y in 60..100 {
                let i = dual_shift.index(x, y);
                dual_shift.tiles[i].kind = super::super::TILE_SAND;
                dual_shift.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut rng = super::super::Rng(7);
        let placed = pass_pyramids(
            &mut dual_shift,
            &[700],
            &[60],
            1,
            1100,
            false,
            false,
            None,
            None,
            &mut rng,
            None,
        );
        assert_eq!(placed, 1, "the 50-tile lift + num2=100 clears the bounds");
        assert!(dual_shift
            .tiles
            .iter()
            .any(|t| t.active() && t.kind == TILE_PYRAMID_BRICK));

        // 3) The same 100-row anchor is accepted on a classic world.
        let mut classic = sand_world(1200, 600);
        let mut rng = super::super::Rng(7);
        let placed = pass_pyramids(
            &mut classic,
            &[700],
            &[100],
            1,
            1100,
            false,
            false,
            None,
            None,
            &mut rng,
            None,
        );
        assert_eq!(placed, 1, "classic has no dual dungeon bounds veto");
    }
}


/// `TileID.Hellforge` (`TileID.cs`: 77) — the 3×2 forge the hell houses
/// host (`WorldGen.cs:60677-60681` routes it through `Place3x2`).
/// Restored from the coherent parent `f1f03a45e^2:691-693` (the constant
/// was lost in the union although all call sites survived).
pub(crate) const TILE_HELLFORGE: u16 = 77;

/// `WorldGen.PlaceTile(i, j, 77)` (`WorldGen.cs:59939-60891`), the slice
/// the Hellforge pass runs — the g37 B7 PlaceTile route grafted onto this
/// lane's correctly-ordered pass (research/86 §6.2; g37 research/75 §2.7
/// recommended the graft, its own slot ordering was the bug). The arms
/// that bind for kind 77:
/// - `:59942` the gen-time existing-488 veto;
/// - `:59970` the entry gate `forced || EmptyTile || !tileSolid[77]` —
///   `Main.tileSolid[77]` is FALSE (no `Main.cs` assignment; the port's
///   generated `TILE_SOLID` bit 77 is 0), so the entry ALWAYS admits,
///   even over an active solid cell (the Place3x2 body scan then
///   refuses); `Collision.EmptyTile` reduces to `!active` at gen time;
/// - `:60051-60069` the liquid gate — 77 is neither a torch nor in the
///   refusal list, so liquid never vetoes;
/// - `:60072` the inactive-cell `Clear(Tile|TilePaint|Slope)`
///   (`Tile.cs:744-790` — type/active/frames zeroed, paint + coatings +
///   slope + halfBrick cleared; wall, liquid, wiring, actuator survive);
/// - `:60074-60079` the `ResetsHalfBrickPlacementAttempt[77]` arm (the
///   set is default-true, `TileID.cs:497` — 77 is NOT in the false
///   list): an active non-frame-important cell loses halfBrick + frames
///   even when the placement then fails;
/// - `:60677-60681` the 77 dispatch → `Place3x2` + `SquareTileFrame`;
/// - `:60852-60891` the tail: `TruncatesWalls[77]` is false
///   (`TileID.cs:595`), the second `SquareTileFrame` runs, `result` =
///   the centre cell ended active. The sound/dust block is gen-inert.
/// Returns the C# `result`; the pass itself checks `type == 77`.
fn place_tile_hellforge(world: &mut World, x: i32, y: i32) -> bool {
    // `:59942`: during generation an existing fallen log blocks placement.
    if world.tile(x, y).is_some_and(|t| t.active() && t.kind == 488) {
        return false;
    }
    // `:59946` (`77 < TileID.Count`) and `:59951` (bounds).
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return false;
    }
    let active_here = world.tile(x, y).is_some_and(|t| t.active());
    // `:59970`: `forced(false) || EmptyTile || !tileSolid[77]` — the
    // third disjunct always admits (77 is non-solid); ported verbatim.
    let entry = !active_here || !crate::tiledata::TILE_SOLID.has(TILE_HELLFORGE);
    if !entry {
        return false;
    }
    // `:59976-60050`: the grass/moss/coral/drip guards — other kinds.
    // `:60051-60069`: the liquid gate passes for 77 (see the doc).
    if !active_here {
        // `:60072`: `Clear(Tile | TilePaint | Slope)`.
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = 0;
            t.flags &= !FLAG_ACTIVE;
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_paint(0);
            t.flags &= !crate::tile::FLAG_FULLBRIGHT;
            t.set_slope(0);
            t.flags &= !crate::tile::FLAG_HALF_BRICK;
        }
        world.set_invisible_block(x, y, false);
    } else if !world
        .tile(x, y)
        .is_some_and(|t| crate::tileobject::frame_important(t.kind))
    {
        // `:60074-60079`: `ResetsHalfBrickPlacementAttempt[77]` is true —
        // an active non-frame-important cell loses halfBrick + frames.
        if let Some(t) = world.tile_mut(x, y) {
            t.flags &= !crate::tile::FLAG_HALF_BRICK;
            t.frame_y = 0;
            t.frame_x = 0;
        }
    }
    // `:60677-60681`: the 77 dispatch — `Place3x2` + `SquareTileFrame`.
    super::evil::place_3x2(world, x, y, TILE_HELLFORGE, 0);
    crate::edit::square_tile_frame_gen_legacy(world, x, y);
    // `:60852-60891`: the tail re-frame + result (`TruncatesWalls[77]`
    // is false — no `SquareWallFrame`).
    if world.tile(x, y).is_some_and(|t| t.active()) {
        crate::edit::square_tile_frame_gen_legacy(world, x, y);
        return true;
    }
    false
}


/// The `Hellforge` pass (`WorldGen.cs:18315-18365`, W4-d104 pass 30):
/// `maxTilesX / 200` forges, each a retry loop — the `Next(1, maxTilesX)`
/// column + the `Next(maxTilesY - 250, maxTilesY - 30)` row, the wall
/// 13/14 (the hell-house brick walls) gate, the drop to the first active
/// cell (`j < maxTilesY - 20` bound), then `PlaceTile(num3, j - 1, 77)`
/// (the full PlaceTile route — [`place_tile_hellforge`], the g37 B7
/// graft). The 10000-failure valve ends the retry. The C#'s `try/catch`
/// covers the out-of-bounds reads — the port's bounds-checked `tile`
/// reads stand in (a miss counts as a failure). The slot stays AFTER
/// `hell forts` (the wall-14 producer, `AddHellHouses` `:13904` inside
/// Underworld `:13708`) — g37's before-hell-forts slot never fires
/// (research/86 §1 B7 / §6.2).
pub(crate) fn pass_hellforge(world: &mut World, rng: &mut super::Rng) -> u32 {
    let num = world.width / 200;
    // The sub-vanilla guard (the g37 graft): the C#
    // `Next(maxTilesY - 250, maxTilesY - 30)` band goes negative below
    // height 250 (the C# throws); a zero count draws nothing.
    if world.height <= 250 || num <= 0 {
        return 0;
    }
    let mut placed = 0u32;
    for _ in 0..num {
        let mut flag = false;
        let mut num2 = 0;
        while !flag {
            let num3 = rng.range(1, world.width);
            let mut j = rng.range(world.height - 250, world.height - 30);
            let wall = world.tile(num3, j).map(|t| t.wall).unwrap_or(0);
            if wall == 13 || wall == 14 {
                // The drop scan (`:18335`): the first active cell,
                // bounded by `maxTilesY - 20`.
                while !world.tile(num3, j).is_some_and(|t| t.active()) && j < world.height - 20 {
                    j += 1;
                }
                j -= 1;
                // `PlaceTile(num3, j, 77)` — the full route (the entry
                // gate, the Clear arm, the halfBrick reset, the Place3x2
                // dispatch + the SquareTileFrame calls).
                place_tile_hellforge(world, num3, j);
                if world.tile(num3, j).is_some_and(|t| t.kind == TILE_HELLFORGE) {
                    flag = true;
                    placed += 1;
                } else {
                    num2 += 1;
                    if num2 >= 10000 {
                        flag = true;
                    }
                }
            }
            // The C#'s wall-miss arm draws again with no failure count
            // (only the place-failure and the catch arms bump `num2`).
        }
    }
    placed
}

// --- Piles (W4-d104 pass 35) -------------------------------------------------

/// `Main.tileDungeon` (`Main.cs:7992-7997`).
fn pile_tile_dungeon(kind: u16) -> bool {
    matches!(kind, 41 | 43 | 44 | 677 | 678 | 679)
}

/// `Main.wallDungeon` (`Main.cs:10596-10607`).
fn pile_wall_dungeon(wall: u16) -> bool {
    matches!(wall, 7 | 8 | 9 | 94..=99)
}

/// `WorldGen.GetPileGenerationAttempts` (`WorldGen.cs:23911-23919`):
/// `maxTilesX / 2`, the skyblock /10.
fn pile_attempts(world: &World) -> i32 {
    let mut num = world.width / 2;
    if world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK) {
        num /= 10;
    }
    num
}

/// The Piles window's `SolidTile2(int, int)` floor predicate
/// (`WorldGen.cs:71253-71270`): the pass flips the cloud/sunplate/geyser/
/// boulder/leaf/hive kinds non-solid (`:18923-18933` + 192/225), so those
/// seats read non-solid ONLY inside the Piles pass (`piles_window`); the
/// LivingTrees caller (`place_small_pile_window`, `:28865`) runs before any
/// of those clears (192 is set only at `:15800`, 190/192 at `:16707-16708`,
/// 225/484 at `:18569-18570`, the Piles head at `:18923-18933`) and uses the
/// plain static table. Out-of-bounds reads false (the C# index fault →
/// catch → false, matching [`pile_solid2`]). The platform half-brick/
/// top-slope exemption is the (int,int) overload's, which
/// `PlaceSmallPile`/`Place3x2` call.
fn pile_floor(world: &World, x: i32, y: i32, no_traps: bool, piles_window: bool) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if piles_window && PILE_NONSOLID.contains(&t.kind) {
        return false;
    }
    // `:16869-16871`: FTW type 56 stays non-solid through Piles (`:21074`).
    if piles_window
        && t.kind == 56
        && world.seeds.contains(SeedFlags::FOR_THE_WORTHY)
    {
        return false;
    }
    // `SetBoulderSolidity(solid: false)` (`:18934-18937`, plus the errorWorld
    // arm `:18138-18201`): the boulder family (665 excepted) reads non-solid
    // in the Piles pass.
    let boulders_off = no_traps
        || (world.micro_seeds.contains(MicroSeedFlags::ERROR_WORLD)
            && !super::pipeline::actually_no_traps_for_real(world.micro_seeds));
    if piles_window && boulders_off && TRAP_BOULDERS.contains(&t.kind) && t.kind != 665 {
        return false;
    }
    t.active()
        && crate::tiledata::TILE_SOLID.has(t.kind)
        && ((crate::tiledata::SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope()))
            || t.slope() == 0)
        && !t.half_brick()
        && !t.inactive()
}

/// `WorldGen.PlaceSmallPile` (`WorldGen.cs:47275-47333`) under the LivingTrees
/// context — the seat reads [`pile_floor`] with the plain static table and
/// the 185 boulder-below veto (`InvalidTileForPilesOrSpeleothems`, `:47307`)
/// refuses a boulder floor. The Piles pass's `tileSolid` window is NOT
/// applied here: its caller (`:28865`, inside the LivingTrees pass
/// `:15562-15802`) runs before the Piles head and before 192 is cleared
/// (`:15800`); [`place_small_pile_window_trapped`] carries the Piles pass's
/// window + no-traps boulder toggle.
pub(crate) fn place_small_pile_window(
    world: &mut World,
    x: i32,
    y: i32,
    pile_style: i32,
    pile_size: i32,
) -> bool {
    place_small_pile_seat(world, x, y, pile_style, pile_size, false, false)
}

/// [`place_small_pile_window`] with the Piles pass's window + no-traps
/// boulder toggle.
fn place_small_pile_window_trapped(
    world: &mut World,
    x: i32,
    y: i32,
    pile_style: i32,
    pile_size: i32,
    no_traps: bool,
) -> bool {
    place_small_pile_seat(world, x, y, pile_style, pile_size, no_traps, true)
}

/// The shared seat body: `no_traps` toggles the boulder solidity and
/// `piles_window` the Piles-pass `tileSolid` clears (see [`pile_floor`]).
fn place_small_pile_seat(
    world: &mut World,
    x: i32,
    y: i32,
    pile_style: i32,
    pile_size: i32,
    no_traps: bool,
    piles_window: bool,
) -> bool {
    let frame_y = (pile_size * 18) as i16;
    if world
        .tile(x, y)
        .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava)
    {
        return false;
    }
    if pile_size == 1 {
        let frame_x = (pile_style * 36) as i16;
        let seat = pile_floor(world, x, y + 1, no_traps, piles_window)
            && pile_floor(world, x + 1, y + 1, no_traps, piles_window)
            && !world.tile(x, y).is_some_and(|t| t.active())
            && !world.tile(x + 1, y).is_some_and(|t| t.active())
            // `:47307`: the type-185 boulder-below veto on both floor columns.
            && !pile_invalid_below(world, x, y + 1)
            && !pile_invalid_below(world, x + 1, y + 1);
        if !seat {
            return false;
        }
        for (i, fx) in [(x, frame_x), (x + 1, frame_x + 18)] {
            if let Some(t) = world.tile_mut(i, y) {
                t.kind = 185;
                t.flags |= FLAG_ACTIVE;
                t.frame_x = fx;
                t.frame_y = frame_y;
            }
        }
        true
    } else if pile_floor(world, x, y + 1, no_traps, piles_window)
        && !world.tile(x, y).is_some_and(|t| t.active())
    {
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = 185;
            t.flags |= FLAG_ACTIVE;
            t.frame_x = (pile_style * 18) as i16;
            t.frame_y = frame_y;
        }
        true
    } else {
        false
    }
}

/// The small-pile cluster the large-pile scatters append
/// (`:19046-19059` etc.): `Next(1, 5)` satellites at `±Next(-10, 11)` /
/// `-Next(5)`, each dropped to its floor and `PlaceSmallPile(Next(12, 36),
/// 0, 185)`.
fn pile_cluster(world: &mut World, x: i32, y: i32, rng: &mut super::Rng, no_traps: bool) {
    let num7 = rng.range(1, 5);
    for _ in 0..num7 {
        let num8 = x + rng.range(-10, 11);
        let mut l = y - rng.range(0, 5);
        if !world.tile(num8, l).is_some_and(|t| t.active()) {
            while !world.tile(num8, l + 1).is_some_and(|t| t.active()) && l < world.height - 5 {
                l += 1;
            }
            place_small_pile_window_trapped(world, num8, l, rng.range(12, 36), 0, no_traps);
        }
    }
}

/// The `Piles` pass (`WorldGen.cs:18917-19621`, W4-d104 pass 35): the
/// seven decor scatters — the large-pile underground (`width*0.06`), the
/// large-pile deep (`width*0.01`), the large-pile surface (`width*0.03`),
/// the large-pile walled-surface (`width*0.0035`), the small-pile
/// underground (`width*0.6`), the small-pile surface (`width*0.02`), the
/// small-pile dirt/snow-wall surface (`width*0.15`). The
/// `Skyblock.denySomeGeneration` gate rides the step adapter; the
/// `tileSolid` window rides [`pile_floor`].
///
/// **Dead duplicate** (a02-S9-1, `PARTIAL`): the wired pass is [`pass_piles`]
/// (the pipeline step); this copy has no caller now that the `w4_d104_35`
/// witness drives the live pass. Its large piles now route through
/// [`pile_place_tile`] like the live pass (c3397 — the PlaceTile 488 veto,
/// Clear/reset arms and the `no_traps` boulder window), so the copy is
/// semantically aligned while deletion remains a02-S9-1.
/// The counts use the same C# float `(float)i < num` ceil loop as the live
/// pass.
#[allow(dead_code)]
pub(crate) fn pass_piles_surface_bands(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    rng: &mut super::Rng,
) {
    // The sub-vanilla width guard: the column draw `Next(25, width-25)`
    // throws on a ≤50-wide world.
    if world.width <= 50 {
        return;
    }
    let no_traps = world.seeds.contains(SeedFlags::NO_TRAPS);
    let ocean_level = (world_surface + rock_layer) / 2.0 + 40.0;
    let attempts = pile_attempts(world);
    // `:18810-18811` etc.: the C# float product + `(float)i < num2` ceil
    // loop (the live `pass_piles` `ladder` closure convention), not `as i32`.
    let width = world.width;
    let ladder = |coeff: f32| -> i32 {
        let num2 = width as f32 * coeff;
        let mut i = 0i32;
        while (i as f32) < num2 {
            i += 1;
        }
        i
    };
    // --- scatter 1: the large-pile underground (`:18940-19063`) ---------
    let num2 = ladder(0.06);
    for _ in 0..num2 {
        let mut num3 = attempts;
        let mut flag = false;
        while !flag && num3 > 0 {
            num3 -= 1;
            let mut num4 = rng.range(25, world.width - 25);
            let mut j = rng.range(world_surface as i32, world.height - 300);
            while super::traps::ocean_depths_trap(world, num4, j, ocean_level) {
                num4 = rng.range(25, world.width - 25);
                j = rng.range(world_surface as i32, world.height - 300);
            }
            if !world.tile(num4, j).is_some_and(|t| t.active()) {
                let mut num5: u16 = 186;
                while !world.tile(num4, j + 1).is_some_and(|t| t.active()) && j < world.height - 5 {
                    j += 1;
                }
                let wall = world.tile(num4, j).map(|t| t.wall).unwrap_or(0);
                let shimmer = world
                    .tile(num4, j)
                    .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Shimmer);
                let Some(below) = world.tile(num4, j + 1).copied() else {
                    continue;
                };
                if below.active() {
                    let mut num6 = rng.range(0, 22);
                    if (16..=22).contains(&num6) {
                        num6 = rng.range(0, 22);
                    }
                    if (below.kind == 0 || below.kind == 1 || crate::tiledata::TILE_MOSS.has(below.kind))
                        && rng.range(0, 5) == 0
                    {
                        num6 = rng.range(23, 29);
                        num5 = 187;
                    }
                    if j > world.height - 300
                        || pile_wall_dungeon(wall)
                        || below.kind == 30
                        || below.kind == 19
                        || below.kind == 25
                        || below.kind == 203
                    {
                        num6 = rng.range(0, 7);
                        num5 = 186;
                    }
                    if matches!(below.kind, 147 | 161 | 162) {
                        num6 = rng.range(26, 32);
                        num5 = 186;
                    }
                    if below.kind == 60 {
                        num5 = 187;
                        num6 = rng.range(0, 6);
                    }
                    if matches!(below.kind, 57 | 58) && rng.range(0, 3) < 2 {
                        num5 = 187;
                        num6 = rng.range(6, 9);
                    }
                    if below.kind == 226 {
                        num5 = 187;
                        num6 = rng.range(18, 23);
                    }
                    if below.kind == 70 {
                        num6 = rng.range(32, 35);
                        num5 = 186;
                    }
                    if matches!(below.kind, 396 | 397 | 404) {
                        num6 = rng.range(29, 35);
                        num5 = 187;
                    }
                    if below.kind == 368 {
                        num6 = rng.range(35, 41);
                        num5 = 187;
                    }
                    if below.kind == 367 {
                        num6 = rng.range(41, 47);
                        num5 = 187;
                    }
                    if num5 == 186 && (7..=15).contains(&num6) && rng.range(0, 75) == 0 {
                        num5 = 187;
                        num6 = 17;
                    }
                    if pile_wall_dungeon(wall) && rng.range(0, 3) != 0 {
                        flag = true;
                    } else {
                        // `:18903`: the `anyShimmer` veto.
                        if !shimmer {
                            pile_place_tile(world, num4, j, num5, num6, no_traps);
                        }
                        if world.tile(num4, j).is_some_and(|t| t.kind == 186 || t.kind == 187) {
                            flag = true;
                        }
                        if flag && num5 == 186 && num6 <= 7 {
                            pile_cluster(world, num4, j, rng, no_traps);
                        }
                    }
                }
            }
        }
    }
    // --- scatter 2: the large-pile deep (`:18928-18993`) ----------------
    let num2 = ladder(0.01);
    for _ in 0..num2 {
        let mut num9 = attempts;
        let mut flag2 = false;
        while !flag2 && num9 > 0 {
            num9 -= 1;
            let mut num10 = rng.range(25, world.width - 25);
            let mut n = rng.range(world.height - 300, world.height - 10);
            if !world.tile(num10, n).is_some_and(|t| t.active()) {
                let mut num11: u16 = 186;
                while !world.tile(num10, n + 1).is_some_and(|t| t.active()) && n < world.height - 5 {
                    n += 1;
                }
                let wall = world.tile(num10, n).map(|t| t.wall).unwrap_or(0);
                let Some(below) = world.tile(num10, n + 1).copied() else {
                    continue;
                };
                if below.active() {
                    let mut num12 = rng.range(0, 22);
                    if (16..=22).contains(&num12) {
                        num12 = rng.range(0, 22);
                    }
                    if n > world.height - 300 || pile_wall_dungeon(wall) || below.kind == 30 || below.kind == 19 {
                        num12 = rng.range(0, 7);
                    }
                    if matches!(below.kind, 57 | 58) && rng.range(0, 3) < 2 {
                        num11 = 187;
                        num12 = rng.range(6, 9);
                    }
                    if matches!(below.kind, 147 | 161 | 162) {
                        num12 = rng.range(26, 32);
                    }
                    pile_place_tile(world, num10, n, num11, num12, no_traps);
                    if world.tile(num10, n).is_some_and(|t| t.kind == 186 || t.kind == 187) {
                        flag2 = true;
                    }
                    if flag2 && num11 == 186 && num12 <= 7 {
                        pile_cluster(world, num10, n, rng, no_traps);
                    }
                }
            }
        }
    }
    // --- scatter 3: the large-pile surface (`:18994-19054`) -------------
    let num2 = ladder(0.03);
    for _ in 0..num2 {
        let mut num18 = attempts;
        let mut flag3 = false;
        while !flag3 && num18 > 0 {
            num18 -= 1;
            let mut num19: u16 = 186;
            let mut num20 = rng.range(25, world.width - 25);
            let mut num21 = rng.range(10, world_surface as i32);
            while super::traps::ocean_depths_trap(world, num20, num21, ocean_level) {
                num20 = rng.range(25, world.width - 25);
                num21 = rng.range(10, world_surface as i32);
            }
            if !world.tile(num20, num21).is_some_and(|t| t.active()) {
                while !world.tile(num20, num21 + 1).is_some_and(|t| t.active()) && num21 < world.height - 5 {
                    num21 += 1;
                }
                let wall = world.tile(num20, num21).map(|t| t.wall).unwrap_or(0);
                let Some(below) = world.tile(num20, num21 + 1).copied() else {
                    continue;
                };
                if below.active() {
                    let mut num22 = rng.range(7, 13);
                    if num21 > world.height - 300
                        || pile_wall_dungeon(wall)
                        || matches!(below.kind, 30 | 19 | 25 | 204 | 234 | 112)
                        || pile_tile_dungeon(below.kind)
                    {
                        num22 = -1;
                    }
                    if matches!(below.kind, 147 | 161 | 162) {
                        num22 = rng.range(26, 32);
                    }
                    if below.kind == 53 {
                        num19 = 187;
                        num22 = rng.range(52, 55);
                    }
                    let grass_side = |world: &World, px: i32| {
                        world.tile(px, num21 + 1).is_some_and(|t| t.active() && t.kind == 2)
                    };
                    if below.kind == 2 || grass_side(world, num20 - 1) || grass_side(world, num20 + 1) {
                        num19 = 187;
                        num22 = rng.range(14, 17);
                    }
                    if matches!(below.kind, 151 | 274) {
                        num19 = 186;
                        num22 = rng.range(0, 7);
                    }
                    if num22 >= 0 {
                        pile_place_tile(world, num20, num21, num19, num22, no_traps);
                    }
                    if world.tile(num20, num21).is_some_and(|t| t.kind == num19) {
                        flag3 = true;
                    }
                }
            }
        }
    }
    // --- scatter 4: the large-pile walled surface (`:19055-19125`) ------
    let num2 = ladder(0.0035);
    for _ in 0..num2 {
        let mut num24 = attempts;
        let mut flag4 = false;
        while !flag4 && num24 > 0 {
            num24 -= 1;
            let mut num25 = rng.range(25, world.width - 25);
            let mut num26 = rng.range(10, world_surface as i32);
            if world.tile(num25, num26).is_some_and(|t| !t.active() && t.wall > 0) {
                let mut num27: u16 = 186;
                while !world.tile(num25, num26 + 1).is_some_and(|t| t.active()) && num26 < world.height - 5 {
                    num26 += 1;
                }
                let wall = world.tile(num25, num26).map(|t| t.wall).unwrap_or(0);
                let Some(below) = world.tile(num25, num26 + 1).copied() else {
                    continue;
                };
                if below.active() {
                    let mut num28 = rng.range(7, 13);
                    if num26 > world.height - 300
                        || pile_wall_dungeon(wall)
                        || below.kind == 30
                        || below.kind == 19
                        || pile_tile_dungeon(below.kind)
                    {
                        num28 = -1;
                    }
                    if below.kind == 25 {
                        num28 = rng.range(0, 7);
                    }
                    if matches!(below.kind, 147 | 161 | 162) {
                        num28 = rng.range(26, 32);
                    }
                    let grass_side = |world: &World, px: i32| {
                        world.tile(px, num26 + 1).is_some_and(|t| t.active() && t.kind == 2)
                    };
                    if below.kind == 2 || grass_side(world, num25 - 1) || grass_side(world, num25 + 1) {
                        num27 = 187;
                        num28 = rng.range(14, 17);
                    }
                    if matches!(below.kind, 151 | 274) {
                        num27 = 186;
                        num28 = rng.range(0, 7);
                    }
                    if num28 >= 0 {
                        pile_place_tile(world, num25, num26, num27, num28, no_traps);
                    }
                    if world.tile(num25, num26).is_some_and(|t| t.kind == num27) {
                        flag4 = true;
                    }
                    if flag4 && num28 <= 7 {
                        pile_cluster(world, num25, num26, rng, no_traps);
                    }
                }
            }
        }
    }
    // --- scatter 5: the small-pile underground (`:19126-19287`) ---------
    let num2 = ladder(0.6);
    for _ in 0..num2 {
        let mut num34 = attempts;
        let mut flag5 = false;
        while !flag5 && num34 > 0 {
            num34 -= 1;
            let mut num35 = rng.range(25, world.width - 25);
            let mut num36 = rng.range(world_surface as i32, world.height - 20);
            if world.tile(num35, num36).is_some_and(|t| t.wall == 87) && rng.range(0, 2) == 0 {
                num35 = rng.range(25, world.width - 25);
                num36 = rng.range(world_surface as i32, world.height - 20);
            }
            while super::traps::ocean_depths_trap(world, num35, num36, ocean_level) {
                num35 = rng.range(25, world.width - 25);
                num36 = rng.range(world_surface as i32, world.height - 20);
            }
            if !world.tile(num35, num36).is_some_and(|t| t.active()) {
                while !world.tile(num35, num36 + 1).is_some_and(|t| t.active()) && num36 < world.height - 5 {
                    num36 += 1;
                }
                let (wall, liquid, shimmer) = world
                    .tile(num35, num36)
                    .map(|t| {
                        (
                            t.wall,
                            t.liquid,
                            t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Shimmer,
                        )
                    })
                    .unwrap_or((0, 0, false));
                let Some(below) = world.tile(num35, num36 + 1).copied() else {
                    continue;
                };
                if below.active() {
                    let num37 = rng.range(0, 2);
                    let mut num38 = rng.range(0, 36);
                    if (28..=35).contains(&num38) {
                        num38 = rng.range(0, 36);
                    }
                    if num37 == 1 {
                        num38 = rng.range(0, 25);
                        if (16..=24).contains(&num38) {
                            num38 = rng.range(0, 25);
                        }
                    }
                    if num36 > world.height - 300 {
                        if num37 == 0 {
                            num38 = rng.range(12, 28);
                        }
                        if num37 == 1 {
                            num38 = rng.range(6, 16);
                        }
                    }
                    if pile_wall_dungeon(wall)
                        || wall == 87
                        || matches!(below.kind, 30 | 19 | 25 | 203)
                    {
                        if num37 == 0 && num38 < 12 {
                            num38 += 12;
                        }
                        if num37 == 1 && num38 < 6 {
                            num38 += 6;
                        }
                        if num37 == 1 && num38 >= 17 {
                            num38 -= 10;
                        }
                    }
                    if matches!(below.kind, 147 | 161 | 162) {
                        if num37 == 0 && num38 < 12 {
                            num38 += 36;
                        }
                        if num37 == 1 && num38 >= 20 {
                            num38 += 6;
                        }
                        if num37 == 1 && num38 < 6 {
                            num38 += 25;
                        }
                    }
                    if liquid == 0 && matches!(below.kind, 53 | 397 | 396) {
                        if num37 == 0 {
                            num38 = rng.range(73, 78);
                        }
                        if num37 == 1 {
                            num38 = rng.range(62, 65);
                        }
                    }
                    if matches!(below.kind, 151 | 274) {
                        if num37 == 0 {
                            num38 = rng.range(12, 28);
                        }
                        if num37 == 1 {
                            num38 = rng.range(12, 19);
                        }
                    }
                    if below.kind == 368 {
                        if num37 == 0 {
                            num38 = rng.range(60, 66);
                        }
                        if num37 == 1 {
                            num38 = rng.range(47, 53);
                        }
                    }
                    if below.kind == 367 {
                        if num37 == 0 {
                            num38 = rng.range(66, 72);
                        }
                        if num37 == 1 {
                            num38 = rng.range(53, 59);
                        }
                    }
                    if pile_tile_dungeon(below.kind) {
                        flag5 = false;
                    } else if pile_wall_dungeon(wall) && rng.range(0, 3) != 0 {
                        flag5 = true;
                    } else if !shimmer {
                        // `:19269`: the `anyShimmer` veto.
                        flag5 = place_small_pile_window_trapped(
                            world, num35, num36, num38, num37, no_traps,
                        );
                    }
                    if flag5 && num37 == 1 && (6..=15).contains(&num38) {
                        pile_cluster(world, num35, num36, rng, no_traps);
                    }
                }
            }
        }
    }
    // --- scatter 6: the small-pile surface (`:19288-19366`) -------------
    let num2 = ladder(0.02);
    for _ in 0..num2 {
        let mut num44 = attempts;
        let mut flag6 = false;
        while !flag6 && num44 > 0 {
            num44 -= 1;
            let mut num45 = rng.range(25, world.width - 25);
            let mut num46 = rng.range(15, world_surface as i32);
            while super::traps::ocean_depths_trap(world, num45, num46, ocean_level) {
                num45 = rng.range(25, world.width - 25);
                num46 = rng.range(15, world_surface as i32);
            }
            if !world.tile(num45, num46).is_some_and(|t| t.active()) {
                while !world.tile(num45, num46 + 1).is_some_and(|t| t.active()) && num46 < world.height - 5 {
                    num46 += 1;
                }
                let (wall, liquid) = world
                    .tile(num45, num46)
                    .map(|t| (t.wall, t.liquid))
                    .unwrap_or((0, 0));
                let Some(below) = world.tile(num45, num46 + 1).copied() else {
                    continue;
                };
                if below.active() {
                    let num47 = rng.range(0, 2);
                    let mut num48 = rng.range(0, 11);
                    if num47 == 1 {
                        num48 = rng.range(0, 5);
                    }
                    if matches!(below.kind, 147 | 161 | 162) {
                        if num47 == 0 && num48 < 12 {
                            num48 += 36;
                        }
                        if num47 == 1 && num48 >= 20 {
                            num48 += 6;
                        }
                        if num47 == 1 && num48 < 6 {
                            num48 += 25;
                        }
                    }
                    if liquid == 0 && matches!(below.kind, 53 | 397 | 396) {
                        if num47 == 0 {
                            num48 = rng.range(73, 77);
                        }
                        if num47 == 1 {
                            num48 = rng.range(62, 65);
                        }
                    }
                    if below.kind == 2 && num47 == 1 {
                        num48 = rng.range(38, 41);
                    }
                    if matches!(below.kind, 151 | 274) {
                        if num47 == 0 {
                            num48 = rng.range(12, 28);
                        }
                        if num47 == 1 {
                            num48 = rng.range(12, 19);
                        }
                    }
                    if !pile_wall_dungeon(wall)
                        && !matches!(below.kind, 30 | 19 | 41 | 43 | 44 | 481 | 482 | 483 | 45 | 46 | 47 | 175 | 176 | 177 | 25 | 203)
                        && !pile_tile_dungeon(below.kind)
                    {
                        flag6 = place_small_pile_window_trapped(
                            world, num45, num46, num48, num47, no_traps,
                        );
                    }
                }
            }
        }
    }
    // --- scatter 7: the small-pile dirt/snow-wall surface (`:19367-19440`)
    let num2 = ladder(0.15);
    for _ in 0..num2 {
        let mut num50 = attempts;
        let mut flag7 = false;
        while !flag7 && num50 > 0 {
            num50 -= 1;
            let mut num51 = rng.range(25, world.width - 25);
            let mut num52 = rng.range(15, world_surface as i32);
            if world.tile(num51, num52).is_some_and(|t| !t.active() && (t.wall == 2 || t.wall == 40)) {
                while !world.tile(num51, num52 + 1).is_some_and(|t| t.active()) && num52 < world.height - 5 {
                    num52 += 1;
                }
                let (wall, liquid) = world
                    .tile(num51, num52)
                    .map(|t| (t.wall, t.liquid))
                    .unwrap_or((0, 0));
                let Some(below) = world.tile(num51, num52 + 1).copied() else {
                    continue;
                };
                if below.active() {
                    let num53 = rng.range(0, 2);
                    let mut num54 = rng.range(0, 11);
                    if num53 == 1 {
                        num54 = rng.range(0, 5);
                    }
                    if matches!(below.kind, 147 | 161 | 162) {
                        if num53 == 0 && num54 < 12 {
                            num54 += 36;
                        }
                        if num53 == 1 && num54 >= 20 {
                            num54 += 6;
                        }
                        if num53 == 1 && num54 < 6 {
                            num54 += 25;
                        }
                    }
                    if liquid == 0 && matches!(below.kind, 53 | 397 | 396) {
                        if num53 == 0 {
                            num54 = rng.range(73, 77);
                        }
                        if num53 == 1 {
                            num54 = rng.range(62, 65);
                        }
                    }
                    if below.kind == 2 && num53 == 1 {
                        num54 = rng.range(38, 41);
                    }
                    if matches!(below.kind, 151 | 274) {
                        if num53 == 0 {
                            num54 = rng.range(12, 28);
                        }
                        if num53 == 1 {
                            num54 = rng.range(12, 19);
                        }
                    }
                    if (liquid != u8::MAX || below.kind != 53 || wall != 0)
                        && !pile_wall_dungeon(wall)
                        && !matches!(below.kind, 30 | 19 | 41 | 43 | 44 | 481 | 482 | 483 | 45 | 46 | 47 | 175 | 176 | 177 | 25 | 203)
                        && !pile_tile_dungeon(below.kind)
                    {
                        flag7 = place_small_pile_window_trapped(
                            world, num51, num52, num54, num53, no_traps,
                        );
                    }
                }
            }
        }
    }
    /// W4-d104 pass 30: the forge lands on a hell-house wall column's
    /// floor, and two same-stream runs replay byte-equal (a == b).
    #[test]
    fn w4_d104_30_the_hellforge_places_and_replays() {
        let build = || {
            let mut w = World::new("hf".into(), 400, 600);
            // A hell-house block: wall 14 over rows 400..500, the floor
            // at 500 (the drop scan stops there).
            for x in 100..140 {
                for y in 400..500 {
                    let i = w.index(x, y);
                    w.tiles[i].wall = 14;
                }
                for y in 500..600 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = TILE_HELL_BRICK;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                    w.tiles[i].wall = 14;
                }
            }
            w
        };
        let mut a = build();
        let mut b = build();
        let pa = pass_hellforge(&mut a, &mut crate::worldgen::noise::Rng(42));
        let pb = pass_hellforge(&mut b, &mut crate::worldgen::noise::Rng(42));
        assert_eq!(a.tiles, b.tiles, "a == b: the pass stream replays");
        assert_eq!(pa, pb);
        assert!(pa > 0, "the forge placed ({pa})");
        assert!(
            a.tiles.iter().any(|t| t.active() && t.kind == TILE_HELLFORGE),
            "the 77 tiles exist"
        );
    }

    /// a02-S10-4: the wall-13/14 gate (`WorldGen.cs:18333`) and the `j--`
    /// seat (`:18338-18339`). Both accepted wall ids place, and every placed
    /// 77 sits one row above the first active cell.
    ///
    /// c3398: the C# gate has no failure counter on the wall-miss arm
    /// (`while (!flag)` at `:18327-18362` only bumps `num3` on a place
    /// failure or the catch), so an all-wall-0 world never terminates — in
    /// C# too. `pass_hellforge` mirrors that loop verbatim and must not be
    /// fed a wall-0 world; the gate is exercised through its accepting side
    /// (the wall-13 and wall-14 fixtures).
    #[test]
    fn w4_d104_30_the_hellforge_wall_gate_and_seat() {
        for wall in [13u16, 14u16] {
            // The wall-13/14 fixture: every 77 sits above an active cell.
            let mut w = World::new("hf".into(), 400, 600);
            for x in 100..140 {
                for y in 400..500 {
                    let i = w.index(x, y);
                    w.tiles[i].wall = wall;
                }
                for y in 500..600 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = TILE_HELL_BRICK;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                    w.tiles[i].wall = wall;
                }
            }
            let placed = pass_hellforge(&mut w, &mut crate::worldgen::noise::Rng(42));
            assert!(placed > 0, "the wall-{wall} fixture places ({placed})");
            for (x, y) in (0..w.width)
                .flat_map(|x| (0..w.height).map(move |y| (x, y)))
                .collect::<Vec<_>>()
            {
                let Some(t) = w.tile(x, y) else { continue };
                if !(t.active() && t.kind == TILE_HELLFORGE) {
                    continue;
                }
                assert!(
                    w.tile(x, y + 1).is_some_and(|b| b.active()),
                    "the forge at ({x},{y}) seats on the first active cell"
                );
            }
        }
    }


    /// W4-d104 pass 30 graft (research/86 §6.2): the PlaceTile-77 Clear
    /// arm (`:60072`) — an inactive seat carrying stale
    /// frames/paint/coating/slope/halfBrick is cleared BEFORE the
    /// Place3x2 write (the bare pre-graft route left them on the forge).
    #[test]
    fn w4_d104_30_the_placetile_clear_arm_cleans_the_seat() {
        let mut w = World::new("hf".into(), 100, 100);
        // A solid floor at row 61 under columns 49..52.
        for x in 49..52 {
            let i = w.index(x, 61);
            w.tiles[i].kind = TILE_STONE;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        // The seat (50, 60): inactive but carrying residue.
        let i = w.index(50, 60);
        w.tiles[i].kind = TILE_STONE;
        w.tiles[i].frame_x = 99;
        w.tiles[i].frame_y = 54;
        w.tiles[i].set_paint(5);
        w.tiles[i].set_slope(2);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        w.set_invisible_block(50, 60, true);
        assert!(place_tile_hellforge(&mut w, 50, 60), "the forge places");
        let t = w.tile(50, 60).unwrap();
        assert_eq!(t.kind, TILE_HELLFORGE);
        assert_eq!(t.paint(), 0, "Clear zeroed the paint");
        assert_eq!(t.slope(), 0, "Clear zeroed the slope");
        assert!(!t.half_brick(), "Clear dropped the halfBrick");
        assert!(!t.fullbright_block(), "Clear dropped the Glow coating");
        assert!(!w.invisible_block(50, 60), "Clear dropped the Echo coating");
        assert_eq!(t.frame_x, 18, "the Place3x2 centre frame (54*0 + 18)");
        assert_eq!(t.frame_y, 18, "the Place3x2 bottom-row frame");
    }

    /// W4-d104 pass 30 graft: the `ResetsHalfBrickPlacementAttempt[77]`
    /// arm (`:60074-60079`, the set is default-true — `TileID.cs:497`) —
    /// an ACTIVE non-frame-important seat loses halfBrick + frames even
    /// though the Place3x2 body scan then refuses the placement. The
    /// entry gate itself always admits (`tileSolid[77]` is false). The
    /// C# `result` is the centre-cell-active flag (`:60852-60891`), so
    /// it reads TRUE here — the pass's own `type == 77` check is what
    /// counts the failure.
    #[test]
    fn w4_d104_30_the_halfbrick_reset_fires_on_a_refused_seat() {
        let mut w = World::new("hf".into(), 100, 100);
        // An active half-bricked stone seat with a stale frame.
        let i = w.index(50, 60);
        w.tiles[i].kind = TILE_STONE;
        w.tiles[i].flags |= FLAG_ACTIVE | crate::tile::FLAG_HALF_BRICK;
        w.tiles[i].frame_x = 54;
        w.tiles[i].frame_y = 18;
        assert!(
            place_tile_hellforge(&mut w, 50, 60),
            "result = centre active (the stone seat stays active)"
        );
        let t = w.tile(50, 60).unwrap();
        assert_eq!(t.kind, TILE_STONE, "the body scan refused the forge");
        assert!(t.active());
        assert!(!t.half_brick(), "the reset dropped the halfBrick");
        assert_eq!(t.frame_x, 0, "the reset zeroed frameX");
        assert_eq!(t.frame_y, 0, "the reset zeroed frameY");
    }

    /// a02-S8-6: the liquid gate passes for 77 (`WorldGen.cs:60051-60069` —
    /// 77 is NOT in the refusal list) and `TruncatesWalls[77]` is false
    /// (`TileID.cs:365`, 77 absent from `CreateBoolSet(false, 54, 328, 459,
    /// 748)`), so the forge seats in water and no `SquareWallFrame` runs.
    #[test]
    fn w4_d104_30_the_hellforge_seats_in_liquid_without_wall_framing() {
        let mut w = World::new("hf".into(), 100, 100);
        for x in 49..52 {
            let i = w.index(x, 61);
            w.tiles[i].kind = TILE_STONE;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let i = w.index(50, 60);
        w.tiles[i].wall = 14;
        w.tiles[i].liquid = 255; // water on the seat
        assert!(
            place_tile_hellforge(&mut w, 50, 60),
            "the liquid gate does not veto 77"
        );
        let t = w.tile(50, 60).unwrap();
        assert_eq!(t.kind, TILE_HELLFORGE);
        assert_eq!(t.liquid, 255, "Clear(Tile) keeps the liquid");
        assert_eq!(
            t.wall, 14,
            "TruncatesWalls[77] is false — the wall is untouched"
        );
    }

    /// W4-d104 pass 30 graft: the gen-time existing-488 veto (`:59942`)
    /// refuses before any write.
    #[test]
    fn w4_d104_30_the_existing_log_vetoes() {
        let mut w = World::new("hf".into(), 100, 100);
        let i = w.index(50, 60);
        w.tiles[i].kind = 488;
        w.tiles[i].flags |= FLAG_ACTIVE | crate::tile::FLAG_HALF_BRICK;
        assert!(!place_tile_hellforge(&mut w, 50, 60));
        let t = w.tile(50, 60).unwrap();
        assert_eq!(t.kind, 488, "the log stays");
        assert!(t.half_brick(), "the veto ran before the reset arm");
    }

    /// W4-d104 pass 35: the wired Piles pass (`pass_piles`) lands decor on
    /// the cave floors and two same-stream runs replay byte-equal (a == b).
    /// The old witness drove the dead `pass_piles_surface_bands` duplicate
    /// (a02-S10-2); the pipeline step is `pass_piles`.
    #[test]
    fn w4_d104_35_the_piles_place_and_replay() {
        let build = || {
            let mut w = World::new("pi".into(), 900, 600);
            // A stone floor at row 200 with air above (the drop scans
            // seat the piles on it).
            for x in 0..w.width {
                for y in 200..w.height {
                    let i = w.index(x, y);
                    w.tiles[i].kind = 1;
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            w.world_surface = 100.0;
            w
        };
        let layers = Layers {
            avg_surface: 100.0,
            world_surface: 100.0,
            rock_layer: 300.0,
            hell_top: 400,
            surface_low: 100.0,
            surface_high: 100.0,
            rock_low: 296.0,
            rock_high: 304.0,
        };
        let opts = GenOptions::default();
        let mut a = build();
        let mut b = build();
        pass_piles(&mut a, &layers, &mut crate::worldgen::noise::Rng(42), &opts);
        pass_piles(&mut b, &layers, &mut crate::worldgen::noise::Rng(42), &opts);
        assert_eq!(a.tiles, b.tiles, "a == b: the pass stream replays");
        assert!(
            a.tiles.iter().any(|t| t.active() && matches!(t.kind, 185 | 186 | 187)),
            "a pile landed"
        );

    }

    /// A mud world with a hive-sized air pocket and a hive floor.
    fn hive_world(width: i32, height: i32) -> World {
        let mut w = World::new("larva".into(), width, height);
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[TILE_LARVA as usize] = true;
        for x in 0..width {
            for y in 0..height {
                let i = w.index(x, y);
                w.tiles[i].kind = TILE_MUD;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w
    }

    /// `pass_larva` (`WorldGen.cs:21035-21063`): the anchor's 3×4 box — the
    /// three upper rows cleared, the floor row hive 225, the 3×3 larva 231
    /// object with the k*18 / l*18 frames.
    #[test]
    fn the_larva_pass_places_the_3x3_object() {
        let mut w = hive_world(200, 200);
        // Clear the 3×4 box above the floor at (100, 101).
        for j in 99..=101 {
            for k in 98..=101 {
                let i = w.index(j, k);
                w.tiles[i].flags &= !FLAG_ACTIVE;
            }
        }
        pass_larva(&mut w, &[(100, 100)]);
        // The floor row (y 101) is hive 225.
        for j in 99..=101 {
            let t = w.tile(j, 101).unwrap();
            assert!(t.active() && t.kind == TILE_HIVE, "the floor at {j}");
        }
        // The 3×3 larva object at (99..101, 98..100).
        for k in 0..3 {
            for l in 0..3 {
                let t = w.tile(99 + k, 98 + l).unwrap();
                assert!(t.active() && t.kind == TILE_LARVA);
                assert_eq!(t.frame_x, (k * 18) as i16);
                assert_eq!(t.frame_y, (l * 18) as i16);
            }
        }
    }

    /// The empty ledger is a byte-for-byte no-op (the C# `for (i <
    /// numLarva)` zero-iteration case, `WorldGen.cs:21041`), and a non-empty
    /// ledger really runs the pass (a 231 lands).
    #[test]
    fn the_larva_pass_with_no_anchors_is_a_noop() {
        let mut w = hive_world(200, 200);
        let before = w.tiles.clone();
        pass_larva(&mut w, &[]);
        assert_eq!(w.tiles, before, "an empty ledger: no tile writes at all");
        // A non-empty ledger places its object — the pass is not inert.
        for j in 99..=101 {
            for k in 98..=101 {
                let i = w.index(j, k);
                w.tiles[i].flags &= !FLAG_ACTIVE;
            }
        }
        pass_larva(&mut w, &[(100, 100)]);
        assert!(
            w.tiles.iter().any(|t| t.active() && t.kind == TILE_LARVA),
            "a non-empty ledger places the 231"
        );
    }

    /// The WIRED hive pass publishes the larva anchors into the ledger:
    /// `HiveBiome.CreateStandForLarva` is UNCONDITIONAL (`HiveBiome.cs:109`),
    /// so every placed hive adds exactly one anchor — no 1/2 roll (that
    /// invented draw lived in the retired `structures::pass_beehives`).
    #[test]
    fn the_hive_pass_publishes_the_larva_ledger() {
        let mut any = false;
        for seed in 1..16u64 {
            let mut w = hive_world(400, 600);
            // A jungle-grass band so the 15-disc mud/hive gate sees 60s.
            for x in 40..360 {
                for y in 100..400 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = 60;
                }
            }
            w.world_surface = 100.0;
            w.rock_layer = 180.0;
            let mut anchors = crate::worldgen::hive::LarvaAnchors::default();
            let mut rng = crate::worldgen::noise::Rng::from_seed(seed);
            let placed = crate::worldgen::hive::pass_beehives(
                &mut w, 100.0, 180.0, &mut anchors, &mut rng,
            );
            // One anchor per placed hive (the C# is unconditional).
            assert_eq!(
                anchors.num, placed as usize,
                "seed {seed}: every hive publishes exactly one larva anchor"
            );
            // Every anchor is inside the 5-border.
            for i in 0..anchors.num {
                let (x, y) = (anchors.x[i], anchors.y[i]);
                assert!(x >= 5 && x <= w.width - 5, "anchor x {x}");
                assert!(y >= 5 && y <= w.height - 5, "anchor y {y}");
            }
            // The hive pass defers the 231 placement to the Larva pass.
            let larva_tiles =
                w.tiles.iter().filter(|t| t.active() && t.kind == TILE_LARVA).count();
            assert_eq!(larva_tiles, 0, "the hive pass defers the larva placement");
            any |= placed > 0;
        }
        assert!(any, "at least one seed places a hive");
    }
}

#[cfg(test)]
mod hell_fort_tests {
    use super::*;
    use crate::tiledata::TILE_COUNT;
    use super::super::Rng;

    /// W5-chest-order: the hell-house chest is the flag8 hell family — but
    /// it is NOT a `HellFort` feature. `AddHellHouses` (`WorldGen.cs:32444-
    /// 32481` + the torch/furniture tails) and `HellFort` (`:32995-33402`)
    /// place only the brick rooms, furniture and paintings; neither contains
    /// a `Chest` / `AddBuriedChest` / `PlaceChest` call, so the old invented
    /// hell-house chest and its extra `Next(3)` draw were removed (c1175 B6).
    ///
    /// The underworld's chests are the `Chests` pass's deep loop
    /// (`:17133-17159`): `AddBuriedChest(x, y, 0, notNearOtherChests: false,
    /// -1, ...)` with `num10 == 0` below `maxTilesY - 205` trips the flag8
    /// arm (`:36531-36540`) — `num10 = GenVars.hellChestItem[...]`
    /// overwrites the main, `num9 = 4` sets the hell style, `flag14`
    /// advances the counter (`:36626-36632`). A caller's living-tree
    /// 832/4281 roll never reaches it (`num10 != 0` at `:36398`), and the
    /// style-12 arm (`:36550-36565`) only survives on a wall-244 living
    /// tree, so a `chestStyle == 12` chest buried in hell resets to plain
    /// wood instead of borrowing the hell family.
    #[test]
    fn w5_chest_order_the_hell_house_chest_resolves_to_the_hell_family() {
        // Half 1: `HellFort` places no chest — the pass hands the stock
        // seam no event at all. A wide classic world keeps the middle band
        // inside the `x < width - 100` scan, so forts really place. The
        // solid floor starts at row 400 (the underworld layer is
        // `height - 200 = 400`), so the scan seats at j = 399 and the
        // `HellFort` row bands (`row_top >= 400` for rows 5..9) survive the
        // `array3[num19] < Main.UnderworldLayer` cull (`WorldGen.cs:33161`)
        // and actually carve hell-brick tiles.
        let mut w = World::new("hell".into(), 1200, 600);
        w.world_surface = 100.0;
        w.rock_layer = 200.0;
        w.frame_important = vec![false; TILE_COUNT];
        for x in 0..1200 {
            for y in 400..600 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        let mut events: Vec<(u16, i32)> = Vec::new();
        let mut forts = 0;
        {
            let mut hook = |ev: &super::super::chest_stock::ChestSiteEvent,
                            _rng: &mut dyn super::super::chest_stock::WorldGenRand|
             -> Vec<crate::save::ChestItem> {
                events.push((ev.main_item, ev.chest_style));
                Vec::new()
            };
            let mut stock: Option<&mut super::super::chest_stock::ChestStockHook<'_>> =
                Some(&mut hook);
            forts = pass_hell_forts(&mut w, 300, &mut super::super::Rng(0x1234), stock);
        }
        assert!(forts > 0, "the wide world places at least one fort");
        assert!(
            w.tiles
                .iter()
                .any(|t| t.active() && matches!(t.kind, 75 | 76)),
            "the fort carved hell-brick tiles (the fixture reaches the underworld band)"
        );
        assert!(
            events.is_empty(),
            "HellFort/AddHellHouses place no chest: the stock hook is never called"
        );
        // The claim is checked on the TILES, not through the unreachable
        // hook: `HellFort`/`AddHellHouses` place no chest (`WorldGen.cs:
        // 32444-33402` has no `Chest`/`PlaceChest` call).
        assert!(
            !w.tiles
                .iter()
                .any(|t| t.active() && matches!(t.kind, 21 | 467)),
            "no chest tile appears in the hell-fort band"
        );

        // Half 2: the deep `AddBuriedChest` chest is the flag8 hell family.
        // Everything solid but a pocket at rows 390-395 over the floor row
        // 396 (`> height - 205 = 395`), so the down-scan seats the chest
        // inside the hell band with the deep loop's `(-1, 0)` arguments.
        let mut w = World::new("hell".into(), 400, 600);
        w.world_surface = 100.0;
        w.rock_layer = 200.0;
        for x in 0..400 {
            for y in 0..600 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        for x in 45..=55 {
            for y in 390..=395 {
                let i = w.index(x, y);
                w.tiles[i] = Tile::default();
            }
        }
        let mut hell_counter = 0usize;
        let mut rng = super::super::Rng(0x1234);
        let place = super::super::buried_chest::add_buried_chest(
            &mut w,
            50,
            390,
            0,
            false,
            -1,
            false,
            0,
            100.0,
            200.0,
            super::super::buried_chest::ChestSeedFlags::default(),
            500,
            0,
            &mut hell_counter,
            &[274, 220, 112, 218, 3019],
            &mut rng,
        )
        .expect("the deep pocket takes the chest");
        assert_eq!(place.kind, 21, "the wooden chest tile");
        assert_eq!(
            (place.style, place.hell),
            (4, true),
            "flag8 sets style 4 + the hell arm"
        );
        // a02-S10-5: `num10 = GenVars.hellChestItem[GenVars.hellChest]`
        // (`WorldGen.cs:36534`) — the core now returns the shuffled table's
        // current entry (counter 0 at this first hell chest).
        assert_eq!(
            place.main_item, 274,
            "flag8 sets the hellChestItem entry (`:36534`)"
        );
        assert_eq!(
            hell_counter, 1,
            "flag14 advances GenVars.hellChest (`:36210-36217`)"
        );

        // The pass's stock seam reports the hell family off the placed
        // chest: main 0 (the flag8 override) and style 4.
        let mut events: Vec<(u16, i32)> = Vec::new();
        let mut rng = super::super::Rng(0x1234);
        {
            let mut hook = |ev: &super::super::chest_stock::ChestSiteEvent,
                            _rng: &mut dyn super::super::chest_stock::WorldGenRand|
             -> Vec<crate::save::ChestItem> {
                events.push((ev.main_item, ev.chest_style));
                Vec::new()
            };
            super::super::chest_stock::stock_placed_chest(
                &mut w,
                Some(&mut hook),
                &mut rng,
                place.x,
                place.y,
                place.style,
                place.kind,
                place.main_item,
                false,
            );
        }
        assert_eq!(
            events.len(),
            1,
            "the placed chest reaches the stock seam once"
        );
        let (main, style) = events[0];
        // a02-S10-5: C# sets `num10 = GenVars.hellChestItem[GenVars.hellChest]`
        // (`WorldGen.cs:36534`) — the core surfaces the table's entry, so the
        // stock seam sees the concrete item (counter 0 -> 274).
        assert_eq!(
            main, 274,
            "the core surfaces hellChestItem (`:36534`)"
        );
        assert_eq!(style, 4, "style 4 selects the hell family");
    }

    /// A fully-solid underworld fixture for a bare `hell_fort` call.
    fn fort_world() -> World {
        let mut w = World::new("fort".into(), 800, 600);
        w.frame_important = vec![false; TILE_COUNT];
        for x in 0..800 {
            for y in 300..600 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        w
    }

    /// a02-S3-1: the interior platform strips (`WorldGen.cs:33217-33256`) run
    /// at every internal room boundary — a `PlaceTile(19, 13)` row at
    /// `array3[num27]` whenever the row above is live in the same band. The
    /// bottom run (`:33325-33384`) can only fill ONE row band, so two distinct
    /// platform rows in a fort mean the strips ran. The same seed replays
    /// bit-for-bit.
    #[test]
    fn hell_fort_lays_the_interior_platform_strips() {
        // Determinism: two identical runs of the same seed agree on every tile.
        let mut a = fort_world();
        let mut b = fort_world();
        let mut ra = super::super::Rng(7);
        hell_fort(&mut a, 200, 480, TILE_HELL_BRICK, WALL_HELL_BRICK, &mut ra);
        let mut rb = super::super::Rng(7);
        hell_fort(&mut b, 200, 480, TILE_HELL_BRICK, WALL_HELL_BRICK, &mut rb);
        assert_eq!(a.tiles, b.tiles, "the fort stream replays");

        let mut saw_two_platform_rows = false;
        for seed in 1..=32u64 {
            let mut w = fort_world();
            let mut rng = super::super::Rng(seed);
            hell_fort(&mut w, 200, 480, TILE_HELL_BRICK, WALL_HELL_BRICK, &mut rng);
            let mut rows = std::collections::BTreeSet::new();
            for y in 0..600 {
                for x in 0..800 {
                    if w
                        .tile(x, y)
                        .is_some_and(|t| t.active() && t.kind == 19)
                    {
                        rows.insert(y);
                    }
                }
            }
            if rows.len() >= 2 {
                saw_two_platform_rows = true;
                break;
            }
        }
        assert!(
            saw_two_platform_rows,
            "a fort with stacked rooms lays the 19 strips on >1 row (`:33217-33256`)"
        );
    }

    /// a02-S3-1: `HellFort_AttemptToCrumbleWall` (`WorldGen.cs:33430-33452`)
    /// clears a contiguous run of active border cells with `ClearTile()`
    /// semantics (half-brick and slope reset, `active` down); the span always
    /// covers at least three rows (`num6 = num5 + 2` floor at `:33439-33442`).
    #[test]
    fn hell_fort_crumbles_the_doorless_border() {
        let mut w = fort_world();
        for y in 8..=22 {
            let i = w.index(100, y);
            w.tiles[i] = Tile {
                kind: TILE_HELL_BRICK,
                flags: FLAG_ACTIVE | FLAG_HALF_BRICK,
                ..Default::default()
            };
            w.tiles[i].set_slope(1);
        }
        let wall_x = [100i32; 5];
        let wall_top = [10i32; 10];
        let wall_bottom = [20i32; 10];
        let mut rng = super::super::Rng(3);
        hell_fort_attempt_to_crumble_wall(
            &mut w, 0, 0, &wall_x, &wall_top, &wall_bottom, &mut rng,
        );
        let cleared: Vec<i32> = (11..=20)
            .filter(|&y| w.tile(100, y).is_some_and(|t| !t.active()))
            .collect();
        assert!(
            cleared.len() >= 3,
            "the bite covers at least num5..=num5+2 (got {cleared:?})"
        );
        for y in &cleared {
            let t = w.tile(100, *y).unwrap();
            assert!(!t.half_brick() && t.slope() == 0, "ClearTile at y {y}");
        }
        // Outside the bite the brick + its half-brick flag survive.
        assert!(w.tile(100, 20).is_some_and(|t| t.active()));
    }

    /// `AddHellHouses`'s column filter (`WorldGen.cs:32449-32452`): the
    /// `continue` skips the MIDDLE band on drunk/remix (`i > num && i <
    /// maxTilesX - num`) and the OUTER quarters on a normal world (`i < num ||
    /// i > maxTilesX - num`). The scan starts at 100 (`:32447`) and the kept
    /// span keeps its boundary columns (`i == num`, `i == maxTilesX - num`).
    #[test]
    fn w5_hell_fort_band_filter_matches_add_hell_houses() {
        use crate::seeds::SeedFlags;
        let place = |seeds: SeedFlags, x0: i32, x1: i32| -> u32 {
            let mut w = World::new("hell".into(), 1200, 600);
            w.world_surface = 100.0;
            w.rock_layer = 200.0;
            w.frame_important = vec![false; TILE_COUNT];
            w.seeds = seeds;
            for x in x0..x1 {
                for y in 300..600 {
                    let i = w.index(x, y);
                    w.tiles[i] = Tile {
                        kind: 1,
                        flags: FLAG_ACTIVE,
                        ..Default::default()
                    };
                }
            }
            // The AddHellHouses tail (`:32482-32992`) probes hell walls
            // 13/14 over y in [height-250, height-20) = [350, 580): give the
            // inactive cells of rows 350..400 a hell wall (above the
            // underworld-layer cull row 400, so the fort scan is unaffected)
            // so the tail's 100000-attempt retry ladder does not spin here.
            for x in 0..1200 {
                for y in 350..400 {
                    let i = w.index(x, y);
                    if !w.tiles[i].active() {
                        w.tiles[i].wall = 13;
                    }
                }
            }
            pass_hell_forts(&mut w, 300, &mut super::super::Rng(0x1234), None)
        };
        // band = (int)(1200 * 0.25) = 300; the scan covers x in [100, 1100).
        let classic = SeedFlags::none();
        assert_eq!(place(classic, 100, 300), 0, "classic skips the outer left");
        assert_eq!(place(classic, 901, 1100), 0, "classic skips the outer right");
        assert_eq!(place(classic, 299, 300), 0, "classic skips i < num");
        assert_eq!(place(classic, 901, 902), 0, "classic skips i > max - num");
        assert!(place(classic, 300, 900) > 0, "classic scans the middle");
        assert!(place(classic, 300, 301) > 0, "classic keeps i == num");
        assert!(place(classic, 900, 901) > 0, "classic keeps i == max - num");
        let drunk = SeedFlags::from(SeedFlags::DRUNK);
        assert_eq!(place(drunk, 301, 899), 0, "drunk skips the middle");
        assert!(place(drunk, 100, 300) > 0, "drunk scans the outer left");
        assert!(place(drunk, 900, 1100) > 0, "drunk scans the outer right");
        assert!(place(drunk, 300, 301) > 0, "drunk keeps i == num");
        assert!(place(drunk, 900, 901) > 0, "drunk keeps i == max - num");
    }

    /// A stone world with an empty 6×6 pocket over the stone floor row 22;
    /// a chest at top-left `(20, 20)` sits its 2×2 body in rows 20-21.
    fn chest_fixture() -> World {
        let mut w = World::new("chest".into(), 64, 64);
        for i in 0..w.tiles.len() {
            w.tiles[i] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
        }
        for y in 16..22 {
            for x in 16..22 {
                let i = w.index(x, y);
                w.tiles[i] = Tile::default();
            }
        }
        w
    }

    /// c3380 / `TileObject.cs:213-215`: the 5-tile margin covers the 2×2
    /// footprint (`num8 + Width > maxTilesX - 5 || num9 + Height >
    /// maxTilesY - 5`), so the last legal top-left column is `width - 7`
    /// (`x + 2 <= width - 5`), not `width - 5`.
    #[test]
    fn c3380_place_chest_kind_margin_covers_the_2x2_footprint() {
        let seat = |px: i32, py: i32| -> bool {
            let mut w = World::new("margin".into(), 40, 40);
            for i in 0..w.tiles.len() {
                w.tiles[i] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
            }
            for dy in 0..2 {
                for dx in 0..2 {
                    let i = w.index(px + dx, py + dy);
                    w.tiles[i] = Tile::default();
                }
            }
            place_chest_kind(&mut w, px, py, TILE_CHEST, 0)
        };
        assert!(seat(33, 20), "x = width - 7: x + 2 = width - 5 allowed");
        assert!(!seat(34, 20), "x = width - 6: x + 2 > width - 5 refused");
        assert!(seat(20, 33), "y = height - 7: y + 2 = height - 5 allowed");
        assert!(!seat(20, 34), "y = height - 6: y + 2 > height - 5 refused");
        assert!(!seat(4, 20), "x = 4 < 5 refused");
    }

    /// c3390 / `WorldGen.cs:33366`/`:33375`: the HellFort bottom platform
    /// run's loops carry `x >= 10 && x <= Main.maxTilesX - 10` in the `for`
    /// head — a span starting below 10 or past `width - 10` is empty, and a
    /// span over the right edge is clipped to `width - 10`.
    #[test]
    fn c3390_hell_fort_platform_span_matches_the_csharp_bounds() {
        assert_eq!(hell_fort_platform_span(1200, 5, 20), None, "lo < 10: body never runs");
        assert_eq!(hell_fort_platform_span(1200, 10, 20), Some((10, 20)), "lo == 10 kept");
        assert_eq!(
            hell_fort_platform_span(1200, 1190, 1200),
            Some((1190, 1190)),
            "hi clipped to width - 10"
        );
        assert_eq!(hell_fort_platform_span(1200, 1191, 1200), None, "lo > width - 10: empty");
        assert_eq!(hell_fort_platform_span(1200, 20, 15), None, "lo > hi: empty");
    }

    /// c31635/c31636 / `TileObject.cs:386-418` + `TileObjectData.cs:3470`:
    /// the chest AnchorBottom floor gate takes the SolidTile arm (flat solid,
    /// no solid-top, no tileNoAttach, not an AnchorInvalidTiles kind), the
    /// SolidWithTop arm (proper-top platform or solid-top block) and the
    /// SolidSide arm (bottom slopes, blockType 4/5).
    #[test]
    fn c31635_chest_floor_covers_all_chest_anchor_bottom_arms() {
        let floor = |kind: u16, setup: fn(&mut Tile)| {
            let mut w = chest_fixture();
            let idx = w.index(20, 22);
            let mut t = Tile { kind, flags: FLAG_ACTIVE, ..Default::default() };
            setup(&mut t);
            w.tiles[idx] = t;
            let idx2 = w.index(21, 22);
            w.tiles[idx2] =
                Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
            place_chest_kind(&mut w, 20, 20, TILE_CHEST, 0)
        };
        assert!(floor(1, |_| {}), "flat stone: SolidTile arm");
        assert!(!floor(10, |_| {}), "tileNoAttach solid 10 refuses SolidTile");
        assert!(!floor(484, |_| {}), "AnchorInvalidTiles 484 refuses");
        assert!(floor(19, |t| t.frame_x = 0), "platform proper top: SolidWithTop");
        assert!(
            !floor(19, |t| {
                t.frame_x = 0;
                t.flags |= FLAG_HALF_BRICK;
            }),
            "half-brick platform refuses"
        );
        assert!(floor(1, |t| t.set_slope(3)), "bottom slope 3 (blockType 4): SolidSide");
        assert!(floor(1, |t| t.set_slope(4)), "bottom slope 4 (blockType 5): SolidSide");
        assert!(!floor(1, |t| t.set_slope(1)), "top slope 1 (blockType 2) refuses");
    }

    /// c3381 / `TileObject.cs:356-361`: the body-cell gate is
    /// `active() && (!Main.tileCut[type] || type == 484 || type == 654) &&
    /// !TileID.Sets.BreakableWhenPlacing[type]` — active dirt 0 refuses,
    /// cuttable/BreakableWhenPlacing plants are overwritten, and the 484/654
    /// tileCut exemptions still refuse.
    #[test]
    fn c3381_place_chest_gate_matches_tileobject_can_place() {
        let place_with = |kind: u16| {
            let mut w = chest_fixture();
            let i = w.index(20, 20);
            w.tiles[i] = Tile { kind, flags: FLAG_ACTIVE, ..Default::default() };
            place_chest_kind(&mut w, 20, 20, TILE_CHEST, 0)
        };
        assert!(!place_with(0), "active dirt (kind 0) is an occupied cell");
        assert!(!place_with(1), "stone refuses");
        assert!(!place_with(26), "non-cut frame-important refuses");
        assert!(place_with(3), "tileCut grass is overwritten");
        assert!(place_with(185), "BreakableWhenPlacing 185 is overwritten");
        assert!(!place_with(484), "tileCut exemption 484 still refuses");
        assert!(!place_with(654), "tileCut exemption 654 still refuses");
        // The overwrite writes the full 2×2 chest body. Use a `Main.tileCut`
        // plant (3): active kind 60 (jungle grass) is NOT cuttable and refuses
        // (`TileObject.cs:356-361` + `Main.cs` tileCut list).
        let mut w = chest_fixture();
        *w.tile_mut(20, 20).unwrap() = Tile { kind: 3, flags: FLAG_ACTIVE, ..Default::default() };
        assert!(place_chest_kind(&mut w, 20, 20, TILE_CHEST, 0));
        for (dx, dy) in [(0i32, 0i32), (1, 0), (0, 1), (1, 1)] {
            let t = w.tile(20 + dx, 20 + dy).unwrap();
            assert!(t.active() && t.kind == TILE_CHEST, "chest body at ({dx},{dy})");
        }
    }

    /// c3382 / `WorldGen.cs:64514-64519` + `:64546-64547`: the
    /// `ChestsInJungleShrines` fallback `KillTile(j, k)` over the pocket
    /// resets `type = 0`, `inActive(false)`, frames -1, half-brick/slope,
    /// paint/coating and `frameNumber`, keeping wall + liquid.
    #[test]
    fn c3382_pass_chests_fallback_kill_tile_strips_the_pocket() {
        let mut world = World::new("jc".into(), 64, 80);
        let (px, py) = (30i32, 30i32);
        let idx = world.index(px, py);
        world.tiles[idx] = Tile {
            kind: 60,
            wall: 15,
            frame_x: 11,
            frame_y: 12,
            liquid: 100,
            flags: FLAG_ACTIVE | FLAG_HALF_BRICK | FLAG_INACTIVE | crate::tile::FLAG_FULLBRIGHT,
            ..Default::default()
        };
        world.tiles[idx].set_slope(2);
        world.tiles[idx].set_paint(7);
        world.set_frame_number(idx, 2);
        world.set_invisible_block(px, py, true);
        let mut cycle = 0u32;
        let mut rng = super::super::Rng(0x5EED);
        let placed = pass_chests(&mut world, &[(px, py)], &mut cycle, &mut rng, None);
        assert_eq!(placed, 0, "no floor -> both AddBuriedChest calls fail");
        let t = world.tile(px, py).unwrap();
        assert!(!t.active(), "active(false)");
        assert_eq!(t.kind, 0, "tile.type = 0");
        assert!(!t.inactive(), "inActive(false)");
        assert_eq!((t.frame_x, t.frame_y), (-1, -1), "frameX/Y = -1");
        assert!(!t.half_brick(), "halfBrick(false)");
        assert_eq!(t.slope(), 0, "the slope sweep clears it");
        assert_eq!(t.paint(), 0, "ClearBlockPaintAndCoating");
        assert!(!t.fullbright_block(), "Glow coat cleared");
        assert!(!world.invisible_block(px, py), "Echo coat cleared");
        assert_eq!(world.frame_number(idx), 0, "frameNumber(0)");
        assert_eq!(t.wall, 15, "wall survives");
        assert_eq!(t.liquid, 100, "liquid survives");
    }
}
