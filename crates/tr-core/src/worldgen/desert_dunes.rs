//! The `Dunes` pass (`DunesAndPyramidLocations`, `WorldGen.cs:11551-11613`)
//! with `DunesBiome` (`GameContent/Biomes/DunesBiome.cs`) — the surface dune
//! carver and the pyramid-slot anchors, ported under the golden rule.
//!
//! Call graph (the C# `genRand` is the port's per-pass [`Rng`]; `GenBase._random`
//! IS `WorldGen.genRand` — `GenBase.cs:8` — so every roll below comes off the
//! one stream, in the order the C# makes them):
//!
//! ```text
//! Dunes (WorldGen.cs:11551) — Count groups, each two dune carvers
//!   ├── DunesBiome.Place (:53-64)            — two heights + two width rolls
//!   │     └── PlaceSingle (:66-87)           — ridge hills + centre hills
//!   │           └── PlaceHill (:89-108)      — the 3-point quadratic Bézier
//!   │                 └── PlaceCurvedLine (:110-161) — the crest + sand fill
//!   └── the pyramid slot (:11597-11610)      — the column's first active row
//! ```
//!
//! Deviation: the port's per-pass `pass_rng` stream replaces the C# global
//! `genRand` (the documented re-seed model, `WorldGenerator.cs:497`). The
//! special-seed arms (the dual-dungeon setup, the `SecretSeed.noSurface`/
//! `Skyblock` gate and `drunkWorldGen`'s forced pyramid chance) live in the
//! driver `pipeline.rs::step_dunes` (`WorldGen.cs:11553-11568`).

use crate::tile::{Tile, FLAG_ACTIVE};
use crate::wiring::WireColor;
use crate::world::World;
use super::desert::Rect;
use super::noise::Rng;
use super::pipeline::GenVars;

/// `TileID.Sets.Clouds` (`TileID.cs:505`) — the surface scan skips these.
const CLOUD_KINDS: [u16; 6] = [189, 196, 460, 717, 718, 719];
/// `TileID.Sand` (`TileID.cs:735`) — the dune fill.
const TILE_SAND: u16 = 53;
/// The surface scan's start row (`SurfaceMap.cs:51`).
const SCAN_TOP: i32 = 50;

/// `SurfaceMap` (`Desert/SurfaceMap.cs:6-74`): the dune carver's own surface
/// line — the first non-cloud active tile per column.
#[derive(Clone)]
pub(crate) struct DuneSurface {
    heights: Vec<i32>,
    x: i32,
}

impl DuneSurface {
    /// `SurfaceMap.FromArea` (`SurfaceMap.cs:44-74`): per column, the first
    /// non-cloud active tile scanning y = 50 … 50 + maxTilesY/2; a column with
    /// no solid ends at `maxTilesY/2 + 50`.
    pub(crate) fn from_area(world: &World, start_x: i32, width: i32) -> Self {
        let scan = world.height / 2;
        let mut heights = Vec::with_capacity(width.max(0) as usize);
        for i in start_x..start_x + width {
            let mut found = false;
            let mut num2 = 0i32;
            let mut j = SCAN_TOP;
            while j < SCAN_TOP + scan {
                if let Some(t) = world.tile(i, j) {
                    if t.active() {
                        if CLOUD_KINDS.contains(&t.kind) {
                            found = false;
                        } else if !found {
                            num2 = j;
                            found = true;
                        }
                    }
                }
                if !found {
                    num2 = scan + SCAN_TOP;
                }
                j += 1;
            }
            heights.push(num2);
        }
        Self {
            heights,
            x: start_x,
        }
    }

    /// `this[absoluteX]` (`SurfaceMap.cs:19`).
    pub(crate) fn height(&self, x: i32) -> i32 {
        let idx = (x - self.x) as usize;
        if idx < self.heights.len() {
            self.heights[idx]
        } else {
            *self.heights.last().unwrap_or(&0)
        }
    }

    /// `Bottom` (`SurfaceMap.cs:34-38`): the deepest row, clamped to
    /// `Main.worldSurface - 10`.
    pub(crate) fn bottom(&self, world_surface: f64) -> i32 {
        let max = *self.heights.iter().max().unwrap_or(&0);
        max.min((world_surface - 10.0) as i32)
    }

    /// `Top` (`SurfaceMap.cs:39`): the shallowest row.
    pub(crate) fn top(&self) -> i32 {
        *self.heights.iter().min().unwrap_or(&0)
    }

    /// `Average` (`SurfaceMap.cs:40`).
    pub(crate) fn average(&self) -> f64 {
        let sum: i64 = self.heights.iter().map(|h| *h as i64).sum();
        sum as f64 / self.heights.len() as f64
    }
}

/// `DunesBiome.DunesDescription` (`DunesBiome.cs:12-37`): one dune's rect, its
/// surface line and its wind direction.
#[derive(Clone)]
struct DunesDescription {
    area: Rect,
    surface: DuneSurface,
    wind_left: bool,
}

impl DunesDescription {
    /// `CreateFromPlacement` (`:26-36`): the rect, the padded surface line and
    /// the `Next(2)` wind roll.
    fn create_from_placement(
        world: &World,
        origin_x: i32,
        origin_y: i32,
        width: i32,
        height: i32,
        rng: &mut Rng,
    ) -> Self {
        Self {
            area: Rect::new(origin_x - width / 2, origin_y - height / 2, width, height),
            surface: DuneSurface::from_area(world, origin_x - width / 2 - 20, width + 40),
            wind_left: rng.chance(2),
        }
    }
}

/// `DunesAndPyramidLocations` (`WorldGen.cs:11551-11613`): the pass body — the
/// `Count` dune groups over the map, each two carvers, plus the pyramid-slot
/// anchors (`GenVars.PyrX/PyrY/numPyr`, `:11604-11606`). Returns the anchors;
/// the driver appends them to `gv`.
pub(crate) fn dunes(
    world: &mut World,
    gv: &mut GenVars,
    world_surface: f64,
    count: i32,
    chance_of_pyramid: f64,
    rng: &mut Rng,
) -> Vec<(i32, i32)> {
    let mut anchors = Vec::new();
    let width = world.width;
    let height = world.height;
    // `GenVars.snowOriginLeft/Right` (`WorldGen.cs:11584`, drawn in Reset
    // `:11445-11446`): the two-origin snow band, published by `reset_genvars`.
    let snow_left = gv.snow_origin_left;
    let snow_right = gv.snow_origin_right;
    for _ in 0..count {
        // `RandomWorldPoint(0, 500, 0, 500)` (`WorldGen.cs:11581`) with the
        // jungle/centre/snow rejections (`:11582-11594`).
        let mut origin = (0i32, 0i32);
        let mut tries = 0;
        loop {
            // `RandomWorldPoint(top: 0, right: 500, bottom: 0, left: 500)`
            // (`WorldGen.cs:27386-27388`): `genRand.Next(left, maxTilesX -
            // right)` for X, then `genRand.Next(top, maxTilesY - bottom)` for
            // Y — so X sits in the 500-inset band while Y spans the whole map.
            // The C# `Next(min, max)` degenerates to a value under `min` when
            // `max < min` (a sub-vanilla 512 test world); the port's `range`
            // requires `hi >= lo`, so the X draw keeps that guard. `height` is
            // always > 0, so the Y draw needs none.
            origin = (
                rng.range(500, (width - 500).max(500)),
                rng.range(0, height),
            );
            // The three independent veto flags (`WorldGen.cs:11582-11584`);
            // the retry relaxation below clears exactly the one C# clears.
            let mut near_jungle =
                (origin.0 - gv.jungle_origin_x).abs() < (600.0 * (width as f64 / 4200.0)) as i32;
            let near_center = (origin.0 - width / 2).abs() < 300;
            let mut near_snow = origin.0 > snow_left - 300 && origin.0 < snow_right + 300;
            tries += 1;
            // `:11586-11592`: at `maxTilesX` the jungle veto lifts; at
            // `2*maxTilesX` the snow veto lifts (the centre veto never does).
            if tries >= width {
                near_jungle = false;
            }
            if tries >= width * 2 {
                near_snow = false;
            }
            if !(near_jungle || near_center || near_snow) {
                break;
            }
        }
        // `DunesBiome.cs:86`: `structures.AddStructure(description.Area, 20)`
        // writes the NON-protected `StructureMap._structures` list (which no
        // `CanPlace` reads), never `_protectedStructures` (A06-0047).
        dunes_biome_place(world, origin, world_surface, &mut gv.structures, rng);
        // The pyramid slot (`:11597-11610`).
        if rng.next_f64() <= chance_of_pyramid {
            let num4 = rng.range(origin.0 - 200, origin.0 + 200);
            for j in 0..height {
                if let Some(t) = world.tile(num4, j) {
                    if t.active() {
                        anchors.push((num4, j + 20));
                        break;
                    }
                }
            }
        }
    }
    anchors
}

/// `DunesBiome.Place` (`DunesBiome.cs:53-64`): two dune carvers around the
/// origin — the heights `Next(60,100)` and the widths from the JSON
/// `SingleDunesWidth` 150-250 (`Configuration.json:26-31`).
fn dunes_biome_place(
    world: &mut World,
    origin: (i32, i32),
    world_surface: f64,
    structures: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut Rng,
) {
    let height = rng.range(60, 100);
    let height2 = rng.range(60, 100);
    let random = rng.range(150, 251);
    let random2 = rng.range(150, 251);
    let left =
        DunesDescription::create_from_placement(world, origin.0 - random / 2 + 30, origin.1, random, height, rng);
    let right = DunesDescription::create_from_placement(
        world,
        origin.0 + random2 / 2 - 30,
        origin.1,
        random2,
        height2,
        rng,
    );
    place_single(world, &left, world_surface, structures, rng);
    place_single(world, &right, world_surface, structures, rng);
}

/// `PlaceSingle` (`DunesBiome.cs:66-87`): the `Next(3)+8` ridge hills with the
/// triangular scale profile, then the `Next(2)+1` centre hills at 0.8.
fn place_single(
    world: &mut World,
    desc: &DunesDescription,
    world_surface: f64,
    structures: &mut Vec<(i32, i32, i32, i32)>,
    rng: &mut Rng,
) {
    let num = rng.range(0, 3) + 8;
    for i in 0..num - 1 {
        let num2 = (2.0 / num as f64 * desc.area.w as f64) as i32;
        let num3 = (i as f64 / num as f64 * desc.area.w as f64) as i32
            + desc.area.x
            + num2 * 2 / 5
            + rng.range(-5, 6);
        let scale = (1.0 - (i as f64 / (num - 2) as f64 - 0.5).abs() * 2.0) * 0.3 + 0.2;
        place_hill(world, num3 - num2 / 2, num3 + num2 / 2, scale, desc, world_surface, rng);
    }
    let num4 = rng.range(0, 2) + 1;
    for _ in 0..num4 {
        let num5 = desc.area.w / 2;
        let num6 = desc.area.center_x() + rng.range(-10, 11);
        place_hill(world, num6 - num5 / 2, num6 + num5 / 2, 0.8, desc, world_surface, rng);
    }
    // `structures.AddStructure(description.Area, 20)` (`DunesBiome.cs:86`,
    // `StructureMap.cs:72-79`): adds to the non-protected `_structures` list
    // only; `CanPlace` reads `_protectedStructures`, so dunes do NOT veto
    // later passes (A06-0047).
    structures.push((
        desc.area.x - 20,
        desc.area.y - 20,
        desc.area.w + 40,
        desc.area.h + 40,
    ));
}

/// `PlaceHill` (`DunesBiome.cs:89-108`): the 3-point Bézier — surface
/// endpoints around a wind-jittered apex lifted `35 * scale`, walked by two
/// `PlaceCurvedLine` halves.
fn place_hill(
    world: &mut World,
    start_x: i32,
    end_x: i32,
    scale: f64,
    desc: &DunesDescription,
    world_surface: f64,
    rng: &mut Rng,
) {
    let start = (start_x, desc.surface.height(start_x));
    let end = (end_x, desc.surface.height(end_x));
    let mut apex_x = (start.0 + end.0) / 2;
    let apex_y = (start.1 + end.1) / 2 - (35.0 * scale) as i32;
    let num = (end.0 - apex_x) / 4;
    let min_value = (end.0 - apex_x) / 16;
    // The wind offset roll rides the C# global `genRand` (`:96-103`), the same
    // stream as every other roll here (`GenBase._random` IS `genRand`).
    let offset = rng.range(min_value, num + 1);
    if desc.wind_left {
        apex_x -= offset;
    } else {
        apex_x += offset;
    }
    let handle = (0, (scale * 12.0) as i32);
    let handle_mirror = (-handle.0 / 2, -handle.1 / 2);
    let apex = (apex_x, apex_y);
    place_curved_line(world, start, apex, if desc.wind_left { handle } else { handle_mirror }, desc, world_surface);
    place_curved_line(world, apex, end, if desc.wind_left { handle_mirror } else { handle }, desc, world_surface);
}

/// `PlaceCurvedLine` (`DunesBiome.cs:110-161`): the quadratic Bézier walk —
/// clears the non-sand roof notch 10 rows above the crest, then fills sand
/// from the crest down to `Surface[x] + (int)(sqrt(distFromCentre) * 3.0)`.
/// The skirt distance goes negative on the outer ridge column, so C# takes
/// `Sqrt` of a negative: NaN, cast to `int.MinValue`, and the fill loop is
/// empty (`DunesBiome.cs:147-148`, [`csharp_int_cast_f64`]).
fn place_curved_line(
    world: &mut World,
    start: (i32, i32),
    end: (i32, i32),
    anchor_offset: (i32, i32),
    desc: &DunesDescription,
    world_surface: f64,
) {
    let mut control = ((start.0 + end.0) / 2, (start.1 + end.1) / 2);
    control.0 += anchor_offset.0;
    control.1 += anchor_offset.1;
    let span = end.0 - start.0;
    if span == 0 {
        return;
    }
    let step = 0.5 / span as f64;
    let mut previous = (-1i32, -1i32);
    let mut num2 = 0.0;
    while num2 <= 1.0 {
        // `Vector2D.Lerp(Lerp(start, ctrl, t), Lerp(ctrl, end, t), t).ToPoint()`.
        let p = quadratic_point(start, control, end, num2);
        if p != previous {
            previous = p;
            let num3 = desc.area.w / 2 - (p.0 - desc.area.center_x()).abs();
            // `:148` truncates **after** the multiply (`(int)(Math.Sqrt(num3) * 3.0)`),
            // so the skirt depth rounds down once, not `sqrt` then `* 3`. `num3`
            // goes negative on the outer ridge column (the hill starts up to ~11
            // tiles left of `Area.Left`), so C# takes `Sqrt` of a negative — NaN —
            // and the unchecked cast yields `int.MinValue`; the add wraps and the
            // fill `for (j = Y; j < num4)` is simply empty there. Hence no
            // `.max(0)`: that clamp would carve skirt sand C# never places.
            let skirt = (num3 as f64).sqrt() * 3.0;
            let num4 = desc.surface.height(p.0).wrapping_add(csharp_int_cast_f64(skirt));
            // The roof notch (`:149-155`): non-sand tiles above the crest clear.
            for i in (p.1 - 10)..p.1 {
                let clear = world
                    .tile(p.0, i)
                    .is_some_and(|t| t.active() && t.kind != TILE_SAND);
                if clear {
                    // `GenBase._tiles[..].ClearEverything()` (`DunesBiome.cs:153`,
                    // `Tile.cs:110-121`): type, wall, liquid, every header bit,
                    // both frames and `bTileHeader3` (the wall autotile cell),
                    // plus the `World` side tables the headers map to (`extras`,
                    // `wires`, `variants`).
                    if let Some(t) = world.tile_mut(p.0, i) {
                        t.kind = 0;
                        t.flags = 0;
                        t.meta = 0;
                        t.liquid = 0;
                        t.frame_x = 0;
                        t.frame_y = 0;
                        t.wall = 0;
                        t.wall_frame = 0;
                    }
                    let idx = world.index(p.0, i);
                    world.set_frame_number(idx, 0);
                    world.set_wall_frame_number(idx, 0);
                    world.set_extras_at(idx, 0);
                    for color in [WireColor::Red, WireColor::Blue, WireColor::Green, WireColor::Yellow] {
                        world.wires.set(p.0, i, color, false);
                    }
                }
            }
            // The sand fill (`:156-159`): `ResetToType(53)` down to the skirt.
            // `Tile.ResetToType` (`Tile.cs:249-259`) zeroes `bTileHeader2`/
            // `bTileHeader3` — the wall autotile cell among them (`Tile.cs:454-
            // 492`) — while leaving `wall` itself untouched, like the
            // `ClearEverything` branch above which sets `wall_frame = 0`.
            // `bTileHeader` (wall paint) and the wire bits clear with it too.
            for j in p.1..num4 {
                if let Some(t) = world.tile_mut(p.0, j) {
                    t.kind = TILE_SAND;
                    t.flags = FLAG_ACTIVE;
                    t.meta = 0;
                    t.liquid = 0;
                    t.frame_x = 0;
                    t.frame_y = 0;
                    t.wall_frame = 0;
                }
                let idx = world.index(p.0, j);
                world.set_frame_number(idx, 0);
                world.set_wall_frame_number(idx, 0);
                world.set_extras_at(idx, 0);
                for color in [WireColor::Red, WireColor::Blue, WireColor::Green, WireColor::Yellow] {
                    world.wires.set(p.0, j, color, false);
                }
            }
        }
        num2 += step;
    }
    let _ = world_surface;
}

/// The C# unchecked `(int)` double cast (ECMA-335 `conv.i4`): NaN and any
/// out-of-range value (incl. ±inf) become `int.MinValue` on the x86
/// `cvttsd2si` the vanilla runs — NOT Rust's saturating `as i32`
/// (`particles.rs::csharp_int_cast` is the f32 twin). `PlaceCurvedLine` feeds
/// it `Math.Sqrt(num3) * 3.0` where `num3` can be negative
/// (`DunesBiome.cs:147-148`).
fn csharp_int_cast_f64(x: f64) -> i32 {
    // The in-range window: [-2^31, 2^31). NaN fails `contains`.
    if (-2147483648.0..2147483648.0).contains(&x) {
        x as i32
    } else {
        i32::MIN
    }
}

/// The quadratic Bézier point at `t` (`Vector2D.Lerp` twice, `DunesBiome.cs:139-141`).
/// C# keeps the two `Vector2D.Lerp` results as doubles and truncates **once**
/// at `ToPoint()` (`Utils.cs:1822-1825`); truncating each leg early would move
/// a crest column at fractional `t`.
fn quadratic_point(a: (i32, i32), b: (i32, i32), c: (i32, i32), t: f64) -> (i32, i32) {
    let lerp = |p: f64, q: f64| p + (q - p) * t;
    let ab = (lerp(a.0 as f64, b.0 as f64), lerp(a.1 as f64, b.1 as f64));
    let bc = (lerp(b.0 as f64, c.0 as f64), lerp(b.1 as f64, c.1 as f64));
    (lerp(ab.0, bc.0) as i32, lerp(ab.1, bc.1) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat stone world with the surface at row 40 — the dune fixture.
    fn flat(w: i32, h: i32) -> (World, GenVars) {
        let mut world = World::new("dunes".into(), w, h);
        for x in 0..w {
            for y in 40..h {
                let i = world.index(x, y);
                world.tiles[i].kind = 1;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut gv = GenVars::default();
        gv.jungle_origin_x = -10_000;
        (world, gv)
    }

    #[test]
    fn surface_line_finds_the_first_solid_row() {
        let (world, _) = flat(200, 300);
        let line = DuneSurface::from_area(&world, 10, 50);
        // The scan starts at y = 50 (`SurfaceMap.cs:51`) — the flat fixture
        // fills from row 40, so the line reports 50.
        assert_eq!(line.height(10), 50);
        assert_eq!(line.height(59), 50);
        assert_eq!(line.average(), 50.0);
        assert_eq!(line.top(), 50);
        assert_eq!(line.bottom(world.world_surface), 50);
    }

    #[test]
    fn dunes_carve_sand_above_the_flat_surface() {
        let (mut world, mut gv) = flat(4200, 1200);
        let before = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == TILE_SAND)
            .count();
        let mut rng = Rng(0x5EED);
        let surface_cap = world.world_surface;
        let anchors = dunes(&mut world, &mut gv, surface_cap, 2, 0.8, &mut rng);
        let after = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == TILE_SAND)
            .count();
        assert!(after > before, "the dunes drop sand ({before} -> {after})");
        // `DunesBiome.cs:86`: every carver registers its area inflated by 20 in
        // the non-protected `_structures` list, not `_protectedStructures` (A06-0047).
        assert_eq!(gv.structures.len(), 4, "two groups x two carvers");
        assert!(gv.protected_structures.is_empty(), "dunes must not veto CanPlace");
        // The sand sits at or above the flat surface row plus the dune skirt.
        let width = world.width as usize;
        let shallow = world.tiles.iter().enumerate().any(|(i, t)| {
            let x = (i % width) as i32;
            let y = (i / width) as i32;
            t.active() && t.kind == TILE_SAND && x > 600 && x < world.width - 600 && y < 40
        });
        assert!(shallow, "no dune crest above the flat row");
    }

    /// A06-0047 / `DunesBiome.cs:86` + `StructureMap.cs:33-39,72-79`:
    /// `AddStructure(description.Area, 20)` appends the inflated rect to the
    /// non-protected `_structures` list only; `_protectedStructures` (which
    /// `CanPlace` scans) stays untouched.
    #[test]
    fn a06_0047_dunes_register_only_in_non_protected_structures() {
        let (mut world, mut gv) = flat(400, 400);
        let surface = DuneSurface::from_area(&mut world, 0, 400);
        let desc = DunesDescription {
            area: Rect::new(100, 20, 200, 60),
            surface,
            wind_left: true,
        };
        let mut rng = Rng(0x5EED);
        let cap = world.world_surface;
        place_single(&mut world, &desc, cap, &mut gv.structures, &mut rng);
        assert_eq!(gv.structures, vec![(80, 0, 240, 100)]);
        assert!(
            gv.protected_structures.is_empty(),
            "AddStructure must not register in the protected list"
        );
    }

    #[test]
    fn the_sqrt_skirt_deepens_the_centre_columns() {
        // One hill over a flat surface: the sand depth follows
        // `Surface[x] + (int)(sqrt(W/2 - |x - centreX|) * 3.0)` — deepest at the
        // dune centre (`DunesBiome.cs:147-148`).
        let (mut world, _) = flat(400, 400);
        let surface = DuneSurface::from_area(&mut world, 0, 400);
        let desc = DunesDescription {
            area: Rect::new(100, 20, 200, 60),
            surface,
            wind_left: true,
        };
        let mut rng = Rng(0x5EED);
        let cap = world.world_surface;
        place_hill(&mut world, 150, 250, 0.5, &desc, cap, &mut rng);
        let depth = |x: i32| {
            let mut n = 0;
            for y in 0..80 {
                if let Some(t) = world.tile(x, y) {
                    if t.active() && t.kind == TILE_SAND {
                        n += 1;
                    }
                }
            }
            n
        };
        let centre = depth(200);
        let edge = depth(151);
        assert!(centre >= edge, "centre {centre} < edge {edge}");
    }

    #[test]
    fn sand_fill_resets_the_wall_frame_and_keeps_the_wall() {
        // `PlaceCurvedLine`'s sand fill calls `Tile.ResetToType(53)`
        // (`DunesBiome.cs:156-159`), which zeroes `bTileHeader2`/
        // `bTileHeader3` — the wall autotile cell (`Tile.cs:454-492`) — and
        // leaves `Tile.wall` untouched (`Tile.cs:249-259`).
        let (mut world, _) = flat(40, 200);
        for y in 40..200 {
            for x in 0..40 {
                let i = world.index(x, y);
                world.tiles[i].wall = 4;
                world.tiles[i].wall_frame = 0x21;
            }
        }
        let surface = DuneSurface::from_area(&world, 0, 40);
        let desc = DunesDescription {
            area: Rect::new(0, 10, 40, 60),
            surface,
            wind_left: true,
        };
        place_curved_line(&mut world, (10, 50), (30, 50), (0, -10), &desc, 40.0);
        let t = world.tile(20, 50).expect("the centre column is inside the world");
        assert_eq!(t.kind, TILE_SAND, "the fill planted sand");
        assert_eq!(t.wall, 4, "ResetToType keeps the wall");
        assert_eq!(t.wall_frame, 0, "ResetToType zeroes the wall frame");
        for y in 45..63 {
            let t = world.tile(20, y).expect("inside the world");
            if t.active() && t.kind == TILE_SAND {
                assert_eq!(t.wall_frame, 0, "sand at row {y} keeps a stale wall frame");
            }
        }
    }

    #[test]
    fn place_curved_line_clears_side_table_headers() {
        // `ClearEverything` (`Tile.cs:110-121`) and `ResetToType`
        // (`Tile.cs:249-259`) zero all headers: extras (wall paint/coatings),
        // the four wire channels and frame numbers (the `World` side tables).
        let (mut world, _) = flat(40, 200);
        let surface = DuneSurface::from_area(&world, 0, 40);
        let desc = DunesDescription {
            area: Rect::new(0, 10, 40, 60),
            surface,
            wind_left: true,
        };
        let colours = [WireColor::Red, WireColor::Blue, WireColor::Green, WireColor::Yellow];
        for &(x, y) in &[(20, 42), (20, 55)] {
            let idx = world.index(x, y);
            world.set_extras_at(idx, 0x1f);
            world.set_frame_number(idx, 2);
            world.set_wall_frame_number(idx, 3);
            for c in colours {
                world.wires.set(x, y, c, true);
            }
        }
        place_curved_line(&mut world, (10, 50), (30, 50), (0, -10), &desc, 40.0);
        for &(x, y) in &[(20, 42), (20, 55)] {
            let idx = world.index(x, y);
            assert_eq!(world.extras_at(idx), 0, "extras survived at ({x},{y})");
            assert_eq!(world.frame_number(idx), 0, "frame number survived at ({x},{y})");
            assert_eq!(world.wall_frame_number(idx), 0, "wall frame number survived at ({x},{y})");
            for c in colours {
                assert!(!world.wires.get(x, y, c), "wire {c:?} survived at ({x},{y})");
            }
        }
    }

    #[test]
    fn dunes_are_deterministic_for_a_seed() {
        // A 4200×1200 world: the origin X rolls need the `Next(500, W-500)`
        // band the C# `RandomWorldPoint(0, 500, 0, 500)` makes, so the fixture
        // is the default-world size (Y spans the whole map, `Next(0, H)`).
        let (mut a, mut ga) = flat(4200, 1200);
        let (mut b, mut gb) = flat(4200, 1200);
        let mut ra = Rng(0xD1CE);
        let mut rb = Rng(0xD1CE);
        let cap_a = a.world_surface;
        let anchors_a = dunes(&mut a, &mut ga, cap_a, 2, 0.8, &mut ra);
        let cap_b = b.world_surface;
        let anchors_b = dunes(&mut b, &mut gb, cap_b, 2, 0.8, &mut rb);
        assert_eq!(anchors_a, anchors_b);
        assert_eq!(a.tiles.len(), b.tiles.len());
        for (n, (ta, tb)) in a.tiles.iter().zip(b.tiles.iter()).enumerate() {
            assert_eq!(
                (ta.kind, ta.active(), ta.wall),
                (tb.kind, tb.active(), tb.wall),
                "tile {n} diverges"
            );
        }
    }
}
