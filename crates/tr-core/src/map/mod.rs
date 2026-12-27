//! The world map: `Terraria.Map.WorldMap` + the `MapHelper` colour state.
//!
//! - [`colors`] — the packed `colorLookup` table and the biome gradients
//!   (`MapHelper.Initialize`).
//! - [`option`] — tile/wall/background colour selection (`GetTileType`,
//!   `GetTileBaseOption`, `GetWallType`, `GetBackgroundType`).
//! - [`file`] — `.map` v326 persistence (`InternalSaveMap`, `LoadMapVersion2`).
//! - this module — the `MapTile` bitfield, paint application (`MapColor`),
//!   `CreateMapTile` and the reveal/lighting-update entry points.

mod colors;
mod file;
mod option;

pub use colors::{
    color_table, dirt_gradient, rock_gradient, sky_gradient, LIQUID_COLORS, MapColorTable,
};
pub use file::{
    decode_tiles, decode_tiles_compressed, decode_tiles_compressed_streaming, decode_tiles_v1,
    encode_tiles, guid_string, map_file_name, read_map_metadata, read_map_prefix,
    vanilla_map_paths, write_map_header, write_map_header_with_metadata, write_option_tables,
    MapHeader, MapPrefix, MAP_FORMAT_VERSION, MAP_METADATA_MIN_RELEASE,
    MAP_VERSION_COMPRESSED_FLAG, MAP_VERSION_RELEASE_MASK,
};
pub use option::get_tile_base_option;
use option::{get_background_type, get_tile_type, get_wall_type};

use crate::lighting::LightMap;
use crate::scene::SceneMetrics;
use crate::tile::LiquidKind;
use crate::world::World;

/// One world-map pixel (`Terraria.Map.MapTile`).
///
/// `extra` mirrors the C# `_extraData` byte: bit 7 `IsChanged`, bit 6
/// `UpdateQueued`, bits 0-4 `Color` (`MapTile.cs:9-59`).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct MapTile {
    /// Packed `colorLookup` index: `baseType + baseOption`.
    pub ty: u16,
    /// Map light 0..=255; `0` means the tile is not revealed.
    pub light: u8,
    pub extra: u8,
}

impl MapTile {
    const CHANGED: u8 = 0x80;
    const QUEUED: u8 = 0x40;
    const COLOR_MASK: u8 = 0x1f;

    /// `MapTile.Color` (`MapTile.cs:49-59`).
    #[inline]
    pub fn color(&self) -> u8 {
        self.extra & Self::COLOR_MASK
    }

    #[inline]
    pub fn set_color(&mut self, c: u8) {
        self.extra = (self.extra & !Self::COLOR_MASK) | (c & Self::COLOR_MASK);
    }

    /// `MapTile.IsChanged` (`MapTile.cs:11-28`).
    #[inline]
    pub fn is_changed(&self) -> bool {
        self.extra & Self::CHANGED != 0
    }

    #[inline]
    pub fn set_changed(&mut self, v: bool) {
        if v {
            self.extra |= Self::CHANGED;
        } else {
            self.extra &= !Self::CHANGED;
        }
    }

    /// `MapTile.UpdateQueued` (`MapTile.cs:30-47`).
    #[inline]
    pub fn update_queued(&self) -> bool {
        self.extra & Self::QUEUED != 0
    }

    #[inline]
    pub fn set_update_queued(&mut self, v: bool) {
        if v {
            self.extra |= Self::QUEUED;
        } else {
            self.extra &= !Self::QUEUED;
        }
    }

    /// `MapTile.Create` (`MapTile.cs:98-101`): the changed bit is always set.
    #[inline]
    pub fn create(ty: u16, light: u8, color: u8) -> Self {
        Self {
            ty,
            light,
            extra: color | Self::CHANGED,
        }
    }

    /// `MapTile.Clear` (`MapTile.cs:86-91`).
    #[inline]
    pub fn clear(&mut self) {
        self.ty = 0;
        self.light = 0;
        self.extra = 0;
    }

    /// `MapTile.WithLight` (`MapTile.cs:93-96`): sets the changed bit.
    #[inline]
    pub fn with_light(&self, light: u8) -> Self {
        Self {
            ty: self.ty,
            light,
            extra: self.extra | Self::CHANGED,
        }
    }

    /// `MapTile.Equals` (`MapTile.cs:68-75`).
    #[inline]
    pub fn equals_all(&self, o: &Self) -> bool {
        self.light == o.light && self.ty == o.ty && self.color() == o.color()
    }

    /// `MapTile.EqualsWithoutLight` (`MapTile.cs:77-84`).
    #[inline]
    pub fn equals_without_light(&self, o: &Self) -> bool {
        self.ty == o.ty && self.color() == o.color()
    }
}

/// `WorldMap.IsRevealed` (`WorldMap.cs:44-47`): `Light > 0`.
#[inline]
pub fn is_revealed(t: MapTile) -> bool {
    t.light > 0
}

/// `Tile.liquidType()` -> the `LIQUID_COLORS` slot (`MapHelper.cs:1996-1998`).
pub fn liquid_index(kind: LiquidKind) -> u16 {
    match kind {
        LiquidKind::Water => 0,
        LiquidKind::Lava => 1,
        LiquidKind::Honey => 2,
        LiquidKind::Shimmer => 3,
    }
}

/// `MapHelper.IsBackground` (`MapHelper.cs:1895-1898`).
#[inline]
pub fn is_background(map_type: u16) -> bool {
    map_type >= color_table().sky_position
}

/// `MapHelper.MapColor` (`MapHelper.cs:1824-1875`).
///
/// `paintColor(c)` is the exact byte table from [`crate::tile_light::paint_color_bytes`]
/// — the C# `MapColor` multiplies `color.R/G/B` (bytes), so the old float
/// re-quantisation (ruling 7) is replaced by the exact bytes (S1-L-5).
fn map_color(ty: u16, old: &mut [u8; 3], color_type: u8) {
    let color = crate::tile_light::paint_color_bytes(color_type);
    // Sort so `num` is the largest channel (MapHelper.cs:1826-1840).
    let mut num = old[0] as f32 / 255.0;
    let mut num2 = old[1] as f32 / 255.0;
    let mut num3 = old[2] as f32 / 255.0;
    if num2 > num {
        std::mem::swap(&mut num, &mut num2);
    }
    if num3 > num {
        std::mem::swap(&mut num, &mut num3);
    }
    let table = color_table();
    match color_type {
        29 => {
            // Shadow paint (MapHelper.cs:1843-1850).
            let num7 = num3 * 0.3;
            old[0] = (color[0] as f32 * num7) as u8;
            old[1] = (color[1] as f32 * num7) as u8;
            old[2] = (color[2] as f32 * num7) as u8;
        }
        30 => {
            // Negative paint inverts, or halves a wall (MapHelper.cs:1851-1864).
            if ty >= table.wall_range_start && ty <= table.wall_range_end {
                old[0] = ((255 - old[0]) as f32 * 0.5) as u8;
                old[1] = ((255 - old[1]) as f32 * 0.5) as u8;
                old[2] = ((255 - old[2]) as f32 * 0.5) as u8;
            } else {
                old[0] = 255 - old[0];
                old[1] = 255 - old[1];
                old[2] = 255 - old[2];
            }
        }
        _ => {
            // Default paint multiplies by the max channel (MapHelper.cs:1865-1872).
            old[0] = (color[0] as f32 * num) as u8;
            old[1] = (color[1] as f32 * num) as u8;
            old[2] = (color[2] as f32 * num) as u8;
        }
    }
}

/// `MapHelper.GetMapTileXnaColor` (`MapHelper.cs:1877-1894`).
///
/// `i`/`j` are unused in the C# too; kept for signature parity (ruling 10).
pub fn get_map_tile_color(t: MapTile, _i: i32, _j: i32) -> [u8; 3] {
    let mut old = color_table().color(t.ty);
    let color = t.color();
    if color > 0 {
        map_color(t.ty, &mut old, color);
    }
    if t.light == 255 {
        return old;
    }
    let num = t.light as f32 / 255.0;
    old[0] = (old[0] as f32 * num) as u8;
    old[1] = (old[1] as f32 * num) as u8;
    old[2] = (old[2] as f32 * num) as u8;
    old
}

/// `MapHelper.CreateMapTile` (`MapHelper.cs:1901-1924`).
pub fn create_map_tile(
    world: &World,
    map: &[MapTile],
    i: i32,
    j: i32,
    light: u8,
    background_override: u16,
) -> MapTile {
    create_map_tile_with_scene(world, map, i, j, light, background_override, None)
}

/// [`create_map_tile`] with the per-frame `Main.SceneMetrics` snapshot the
/// scene-dependent option/background cases read (`GetTileBaseOption` 461/80/
/// 529/530 and `GetBackgroundType`'s `sceneArea`/`sceneSnowiness`).
pub fn create_map_tile_with_scene(
    world: &World,
    map: &[MapTile],
    i: i32,
    j: i32,
    light: u8,
    background_override: u16,
    scene: Option<&SceneMetrics>,
) -> MapTile {
    let Some(tile) = world.tile(i, j) else {
        return MapTile::default();
    };
    let mut new_color = 0i32;
    let mut new_light = light as i32;
    let mut base_type = 0i32;
    let mut base_option = 0i32;
    get_tile_type(
        i,
        j,
        tile,
        &mut new_color,
        &mut new_light,
        &mut base_type,
        &mut base_option,
        world,
        scene,
    );
    if base_type == 0 {
        get_wall_type(
            i,
            j,
            tile,
            world,
            &mut new_color,
            &mut new_light,
            &mut base_type,
            &mut base_option,
        );
    }
    if base_type == 0 {
        new_color = 0;
        new_light = light as i32;
        base_type = if background_override == 0 {
            get_background_type(world, map, i, j, &mut new_light, scene) as i32
        } else {
            background_override as i32
        };
    }
    MapTile::create(
        (base_type + base_option) as u16,
        new_light as u8,
        new_color as u8,
    )
}

/// `WorldMap.UpdateLighting` (`WorldMap.cs:49-63`): keep the brighter of the old
/// and new light, rebuild the tile with `CreateMapTile`, and return true when it
/// changed (`MapTile.Equals`, which ignores the changed bit). Out of bounds →
/// false.
pub fn update_map_lighting(
    world: &World,
    map: &mut [MapTile],
    x: i32,
    y: i32,
    light: u8,
) -> bool {
    update_map_lighting_with_scene(world, map, x, y, light, None)
}

/// [`update_map_lighting`] with the scene snapshot forwarded to
/// [`create_map_tile_with_scene`].
pub fn update_map_lighting_with_scene(
    world: &World,
    map: &mut [MapTile],
    x: i32,
    y: i32,
    light: u8,
    scene: Option<&SceneMetrics>,
) -> bool {
    if !world.in_bounds(x, y) {
        return false;
    }
    let idx = world.index(x, y);
    let other = map[idx];
    if light == 0 && other.light == 0 {
        return false; // WorldMap.cs:52-55
    }
    let new = create_map_tile_with_scene(world, map, x, y, other.light.max(light), 0, scene); // :56
    if new.equals_all(&other) {
        return false; // :57-60
    }
    map[idx] = new;
    true
}

/// `WorldMap.UpdateType` (`WorldMap.cs:65-93`): the queued tile re-derives
/// its type from the current world state, keeping its light. `tile_loaded`
/// is the C#'s `Main.sectionManager.TileLoaded(x, y)` gate (`:81-84`); the
/// caller supplies the section grid's answer (the app's
/// `map_sections::MapSections`), so an unloaded section consumes the queued
/// flag without re-deriving, exactly like the C#.
///
/// The scene-less convenience wrapper: it forwards `None` to
/// [`update_type_with_scene`]. The C# has no such case — `MapHelper.CreateMapTile`
/// reads the live `Main.SceneMetrics` (the `461` zone option,
/// `MapHelper.cs:2111-2124`) and the `MapHelper.sceneArea`/`sceneSnowiness`
/// pair (`:2045-2068`), so a tile rebuilt through this form keeps option `0`
/// and the +/-36/30 map scan. Production's queue drain
/// (`MapUpdateQueue::update_with_loaded`, `crates/tr-app/src/map.rs`) routes
/// through [`update_type_with_scene`] with the live snapshot (a15-map01-3);
/// this wrapper remains for callers without a scene.
pub fn update_type(world: &World, map: &mut [MapTile], x: i32, y: i32, tile_loaded: bool) -> bool {
    update_type_with_scene(world, map, x, y, tile_loaded, None)
}

/// [`update_type`] with the per-frame `Main.SceneMetrics` snapshot forwarded
/// to [`create_map_tile_with_scene`] — the live drain's tiles sit inside the
/// scan window, so the `461` zone tint and the background snowiness read the
/// same state the C#'s statics do.
pub fn update_type_with_scene(
    world: &World,
    map: &mut [MapTile],
    x: i32,
    y: i32,
    tile_loaded: bool,
    scene: Option<&SceneMetrics>,
) -> bool {
    if !world.in_bounds(x, y) {
        return false;
    }
    let idx = world.index(x, y);
    let mut map_tile = map[idx];
    if !map_tile.update_queued() {
        return false; // :71-74
    }
    // `:75` writes through the C#'s `ref mapTile` — the clear persists on
    // every early-return path (the port's copy needs the explicit
    // write-back).
    map_tile.set_update_queued(false);
    map[idx] = map_tile;
    if map_tile.light == 0 {
        return false; // :76-79
    }
    if !tile_loaded {
        return false; // :81-84
    }
    // `:85`: `backgroundOverride = IsBackground(mapTile.Type) ? Type : 0`.
    let bg = if is_background(map_tile.ty) { map_tile.ty } else { 0 };
    let new = create_map_tile_with_scene(world, map, x, y, map_tile.light, bg, scene);
    if new.equals_all(&map_tile) {
        return false; // :86-89
    }
    map[idx] = new;
    true
}

/// `WorldMap.QueueUpdate` (`WorldMap.cs:95-105`): arms the re-derive flag —
/// a dark tile or an already-queued one refuses.
pub fn queue_update(map: &mut [MapTile], x: i32, y: i32, width: i32, height: i32) -> bool {
    if x < 0 || y < 0 || x >= width || y >= height {
        return false;
    }
    let idx = y as usize * width as usize + x as usize;
    let map_tile = map[idx];
    if map_tile.light == 0 || map_tile.update_queued() {
        return false; // :99-102
    }
    map[idx].set_update_queued(true); // :103-105
    true
}

/// `WorldMap.UnlockMapSection`'s clamped section rect (`WorldMap.cs:111-119`),
/// half-open `(x0, y0, x1, y1)`: the 200x150 section clamped into the world
/// inset 40 (`num3`, `:115`). The clamp is `Utils.Clamp` (`Utils.cs:223-234`)
/// — the max is tested FIRST: a value above `max - 40` folds onto it, a value
/// below 40 lifts to 40, so on a world smaller than the inset the range
/// INVERTS (x0 = 40 > x1 = max - 40) and walks empty (vanilla's minimum is
/// 4200x1200, so this only binds on test-sized worlds). Shared by the reveal
/// walk and the driver's dirty-rect push so the two cannot drift.
pub fn section_rect(world: &World, sx: i32, sy: i32) -> (i32, i32, i32, i32) {
    let clamp = crate::wind::cs_clamp;
    (
        clamp(sx * 200, 40, world.width - 40),
        clamp(sy * 150, 40, world.height - 40),
        clamp(sx * 200 + 200, 40, world.width - 40),
        clamp(sy * 150 + 150, 40, world.height - 40),
    )
}

/// `WorldMap.UnlockMapSection` (`WorldMap.cs:110-139`): the 200x150 section
/// clamped into the world inset 40 — the `DebugOptions.unlockMap == 2`
/// pretty walk or the full `UpdateLighting(255)` sweep. The debug-option
/// read rides the caller.
///
/// The scene-less wrapper (tests / headless callers): forwards `None` to
/// [`unlock_map_section_with_scene`]. The C# instead reads
/// `Main.SceneMetrics` inside every `CreateMapTile`.
pub fn unlock_map_section(world: &World, map: &mut [MapTile], sx: i32, sy: i32, pretty: bool) {
    unlock_map_section_with_scene(world, map, sx, sy, pretty, None)
}

/// [`unlock_map_section`] with the per-frame `Main.SceneMetrics` snapshot
/// threaded through the reveal walk ([`update_map_lighting_with_scene`] or
/// [`unlock_map_tile_pretty_with_scene`]).
pub fn unlock_map_section_with_scene(
    world: &World,
    map: &mut [MapTile],
    sx: i32,
    sy: i32,
    pretty: bool,
    scene: Option<&SceneMetrics>,
) {
    let (x0, y0, x1, y1) = section_rect(world, sx, sy);
    if pretty {
        for i in x0..x1 {
            for j in y0..y1 {
                unlock_map_tile_pretty_with_scene(world, map, i, j, scene);
            }
        }
        return;
    }
    for k in x0..x1 {
        for l in y0..y1 {
            update_map_lighting_with_scene(world, map, k, l, u8::MAX, scene);
        }
    }
}

/// `WorldMap.UnlockMapTilePretty` (`WorldMap.cs:141-175`): the 11x11
/// Manhattan falloff reveal — solid tiles and non-lava liquid cells skip,
/// a wall multiplies the light 0.8 and underground 0.7.
///
/// The scene-less wrapper: forwards `None` to
/// [`unlock_map_tile_pretty_with_scene`].
pub fn unlock_map_tile_pretty(world: &World, map: &mut [MapTile], x: i32, y: i32) {
    unlock_map_tile_pretty_with_scene(world, map, x, y, None)
}

/// [`unlock_map_tile_pretty`] with the per-frame `Main.SceneMetrics` snapshot
/// forwarded to every [`update_map_lighting_with_scene`] falloff cell.
pub fn unlock_map_tile_pretty_with_scene(
    world: &World,
    map: &mut [MapTile],
    x: i32,
    y: i32,
    scene: Option<&SceneMetrics>,
) {
    // `WorldGen.InWorld(x, y, 12)` + `WorldGen.SolidTile(x, y)` (`:136-139`).
    if x < 12 || y < 12 || x >= world.width - 12 || y >= world.height - 12 {
        return;
    }
    let tile = world.tiles[world.index(x, y)];
    if tile.active()
        && tile.flags & crate::tile::FLAG_INACTIVE == 0
        && crate::tiledata::TILE_SOLID.has(tile.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(tile.kind)
        && !tile.half_brick()
        && tile.slope() == 0
    {
        return;
    }
    let num = 5i32;
    let mut num2 = 255.0f32;
    if tile.liquid > 0 && tile.liquid_kind() != LiquidKind::Lava {
        return; // :144-147
    }
    if tile.wall > 0 {
        num2 *= 0.8; // :148-151
    }
    if y as f64 >= world.world_surface {
        num2 *= 0.7; // :152-155
    }
    for i in -num..=num {
        for j in -num..=num {
            let x2 = x + i;
            let y2 = y + j;
            let num3 = num as f32 - (i.abs() + j.abs()) as f32;
            if num3 >= 0.0 {
                update_map_lighting_with_scene(
                    world,
                    map,
                    x2,
                    y2,
                    (num2 * (num3 / num as f32)) as u8,
                    scene,
                );
            }
        }
    }
}

/// `WorldMap.ClearEdges` (`WorldMap.cs:261-291`): the 40-tile world border
/// bands clear after a map load (`:211`).
///
/// The C# walks the literal 0..40 bands (`:265`, `:272`, `:277`, `:284`) and
/// indexes `_tiles[i, j]`, so a map shorter than 40 rows (or narrower than 40
/// columns with `height > 80`) throws `IndexOutOfRangeException`, caught by
/// `WorldMap.Load` (`:218-231`: crash log + `.bad` copy + `Clear()`). The `Err`
/// return mirrors that throw in the same band order; where the C# inner loop is
/// empty (e.g. `MaxHeight <= 80` for the left/right columns) the body never runs
/// and no error is reported.
pub fn clear_edges(map: &mut [MapTile], width: i32, height: i32) -> Result<(), String> {
    let w = width as usize;
    let h = height as usize;
    let clear = |map: &mut [MapTile], x: usize, y: usize| -> Result<(), String> {
        if x < w && y < h {
            if let Some(tile) = map.get_mut(y * w + x) {
                tile.clear();
                return Ok(());
            }
        }
        Err(format!("clear_edges: ({x}, {y}) outside {w}x{h}"))
    };
    // `:263-269`: the top 40 rows, every column.
    for i in 0..w {
        for j in 0..40 {
            clear(map, i, j)?;
        }
    }
    // `:270-276`: the bottom 40 rows, every column.
    for k in 0..w {
        for l in h.saturating_sub(40)..h {
            clear(map, k, l)?;
        }
    }
    // `:277-283`: the left 40 columns, rows 40..MaxHeight - 40.
    for m in 0..40 {
        for n in 40..h.saturating_sub(40) {
            clear(map, m, n)?;
        }
    }
    // `:284-290`: the right 40 columns, rows 40..MaxHeight - 40.
    for num in w.saturating_sub(40)..w {
        for num2 in 40..h.saturating_sub(40) {
            clear(map, num, num2)?;
        }
    }
    Ok(())
}

/// `LightingEngine.ExportToMiniMap` (`LightingEngine.cs:249-276`): sample the
/// light map per tile with `light = min(255, max(r, g, b) * 255)` and reveal only
/// the tiles whose pixels changed (Task 6 uploads exactly these). Tiles outside
/// the computed light rect read `[0, 0, 0]` and stay dark. The rect is
/// HALF-OPEN `[x0, x1) x [y0, y1)`, x outer / y inner — the C#
/// `FastParallel.For(area.Left, area.Right)` column walk with the
/// `for j = area.Top; j < area.Bottom` inner loop (`:257-262`); `Rectangle`
/// edges are exclusive, so an inclusive walk revealed one extra column/row.
pub fn reveal_rect(
    world: &World,
    map: &mut [MapTile],
    light: &LightMap,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) -> Vec<(i32, i32)> {
    reveal_rect_with_scene(world, map, light, x0, y0, x1, y1, None)
}

/// [`reveal_rect`] with `Main.SceneMetrics` — the live driver captures it
/// into `MapHelper.sceneArea`/`sceneSnowiness` before `ExportToMiniMap`
/// (`MapHelper.cs:1818-1822`, `LightingEngine.cs:253-261`).
pub fn reveal_rect_with_scene(
    world: &World,
    map: &mut [MapTile],
    light: &LightMap,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    scene: Option<&SceneMetrics>,
) -> Vec<(i32, i32)> {
    let mut changed = Vec::new();
    for x in x0..x1 {
        for y in y0..y1 {
            let [r, g, b] = light.get(x, y);
            // LightingEngine.cs:270: `(byte)Math.Min(255, (int)(max * 255f))`.
            let l = ((r.max(g).max(b) * 255.0) as i32).clamp(0, 255) as u8;
            if update_map_lighting_with_scene(world, map, x, y, l, scene) {
                changed.push((x, y));
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- Task 3: MapTile + CreateMapTile + colour ----

    use crate::tile::{Tile, FLAG_ACTIVE};
    use crate::world::World;

    fn blank_map(world: &World) -> Vec<MapTile> {
        vec![MapTile::default(); (world.width * world.height) as usize]
    }

    fn active_stone(world: &mut World, x: i32, y: i32) -> &mut Tile {
        let t = world.tile_mut(x, y).unwrap();
        t.kind = 1; // TileID.Stone, map colour [128, 128, 128]
        t.flags |= FLAG_ACTIVE;
        t
    }

    /// A lit torch (`TileID.Torch`: kind 4, frame 0) — a deterministic light
    /// source for the reveal tests. `reveal_world` is deliberately below the
    /// surface (no sky seed), so the light map would be all-zero without one.
    fn add_torch(world: &mut World, x: i32, y: i32) {
        let t = world.tile_mut(x, y).unwrap();
        t.kind = 4;
        t.flags |= FLAG_ACTIVE;
    }

    #[test]
    fn stone_tile_maps_to_its_lookup() {
        let mut world = World::new("test".into(), 20, 20);
        active_stone(&mut world, 5, 5);
        let map = blank_map(&world);
        let mt = create_map_tile(&world, &map, 5, 5, 255, 0);
        assert_eq!(mt.ty, color_table().tile_lookup[1]);
        assert_ne!(mt.ty, 0);
    }

    #[test]
    fn unlit_tile_is_not_revealed() {
        let mut world = World::new("test".into(), 20, 20);
        active_stone(&mut world, 5, 5);
        let map = blank_map(&world);
        let mt = create_map_tile(&world, &map, 5, 5, 0, 0);
        assert_eq!(mt.light, 0);
        assert!(!is_revealed(mt));
    }

    #[test]
    fn wall_only_tile_uses_a_wall_colour() {
        let mut world = World::new("test".into(), 20, 20);
        world.tile_mut(5, 5).unwrap().wall = 1; // WallID.Stone
        let map = blank_map(&world);
        let mt = create_map_tile(&world, &map, 5, 5, 255, 0);
        let table = color_table();
        assert!(
            mt.ty >= table.wall_range_start && mt.ty <= table.wall_range_end,
            "ty {} not in wall range {}..={}",
            mt.ty,
            table.wall_range_start,
            table.wall_range_end
        );
    }

    #[test]
    fn water_maps_to_a_liquid_colour() {
        let mut world = World::new("test".into(), 20, 20);
        world.tile_mut(5, 5).unwrap().liquid = 200;
        let map = blank_map(&world);
        let mt = create_map_tile(&world, &map, 5, 5, 255, 0);
        assert_eq!(mt.ty, color_table().liquid_position);
    }

    #[test]
    fn surface_air_uses_the_sky_gradient() {
        let world = World::new("test".into(), 20, 1000); // world_surface == 250
        let map = blank_map(&world);
        let j = 100;
        let mt = create_map_tile(&world, &map, 5, j, 0, 0);
        // CalcSkyGradient (MapHelper.cs:2079): (byte)(255 * (j / worldSurface)).
        let expected =
            color_table().sky_position + (255.0 * (j as f64 / world.world_surface)) as u8 as u16;
        assert_eq!(mt.ty, expected);
        // The surface branch sets newLight = 255 (MapHelper.cs:2037).
        assert_eq!(mt.light, 255);
    }

    #[test]
    fn deep_air_uses_dirt_then_rock_then_hell() {
        let world = World::new("test".into(), 20, 2000); // surface 500, rock 900
        let map = blank_map(&world);
        let table = color_table();

        // `MapHelper.cs:2070-2074`: scene=None and a blank map leave the snow
        // byte b = 0, so the gradient is exactly dirtPosition / rockPosition.
        let dirt = create_map_tile(&world, &map, 5, 600, 255, 0);
        assert_eq!(dirt.ty, table.dirt_position);

        let rock = create_map_tile(&world, &map, 5, 1000, 255, 0);
        assert_eq!(rock.ty, table.rock_position);

        // UnderworldLayer == height - 200 (Main.cs:3000), so j == 1900 >= 1800.
        let hell = create_map_tile(&world, &map, 5, 1900, 255, 0);
        assert_eq!(hell.ty, table.hell_position);
    }

    #[test]
    fn negative_paint_inverts_the_colour() {
        // Grey stone [128,128,128] with paint 30 → MapHelper.cs:1851-1863 inverts.
        let mut world = World::new("test".into(), 20, 20);
        active_stone(&mut world, 5, 5).set_paint(30);
        let map = blank_map(&world);
        let mt = create_map_tile(&world, &map, 5, 5, 255, 0);
        assert_eq!(mt.color(), 30);
        assert_eq!(get_map_tile_color(mt, 5, 5), [127, 127, 127]);
    }

    #[test]
    fn paint_multiplies_by_max_channel() {
        // Paint 1 is red; only the red channel survives (MapHelper.cs:1865-1872).
        let mut world = World::new("test".into(), 20, 20);
        active_stone(&mut world, 5, 5).set_paint(1);
        let map = blank_map(&world);
        let mt = create_map_tile(&world, &map, 5, 5, 255, 0);
        assert_eq!(mt.color(), 1);
        assert_eq!(get_map_tile_color(mt, 5, 5), [128, 0, 0]);
    }

    #[test]
    fn painted_wall_half_inverts() {
        // A wall-range type with paint 30 → (255 - c) / 2 (MapHelper.cs:1852-1856).
        let table = color_table();
        let ty = table.wall_lookup[1]; // WallID.Stone == [52, 52, 52]
        assert_eq!(table.color(ty), [52, 52, 52]);
        let mt = MapTile::create(ty, 255, 30);
        assert_eq!(get_map_tile_color(mt, 5, 5), [101, 101, 101]);
    }

    #[test]
    fn fully_lit_returns_the_raw_colour() {
        let ty = color_table().tile_lookup[1];
        let mt = MapTile::create(ty, 255, 0);
        assert_eq!(get_map_tile_color(mt, 0, 0), color_table().color(ty));
        assert_eq!(get_map_tile_color(mt, 0, 0), [128, 128, 128]);
    }

    #[test]
    fn map_color_uses_the_exact_paint_color_bytes() {
        // The C# `WorldGen.paintColor` builds a `Color` from these exact bytes
        // (`WorldGen.cs:44359-44472`); `MapHelper.MapColor` multiplies them
        // (`MapHelper.cs:1844-1871`). The byte table itself is pinned here and
        // `map_color` reads it directly — no float re-quantisation in between.
        let c = crate::tile_light::paint_color_bytes;
        assert_eq!(c(0), [255, 255, 255]);
        assert_eq!(c(1), [255, 0, 0]);
        assert_eq!(c(5), [0, 255, 0]);
        assert_eq!(c(9), [0, 0, 255]);
        assert_eq!(c(13), [255, 0, 0]);
        assert_eq!(c(25), [75, 75, 75]);
        assert_eq!(c(26), [255, 255, 255]);
        assert_eq!(c(27), [175, 175, 175]);
        assert_eq!(c(28), [255, 178, 125]);
        assert_eq!(c(29), [25, 25, 25]);
        assert_eq!(c(30), [200, 200, 200]);
        assert_eq!(c(200), [255, 255, 255]); // the C# default is the untouched white
    }

    #[test]
    fn changed_bit_is_set_by_create_and_with_light() {
        let created = MapTile::create(1, 2, 3);
        assert!(created.is_changed());
        assert_eq!(created.color(), 3);
        assert!(MapTile::default().with_light(7).is_changed());
    }

    // ---- Task 5: reveal the map from the light map ----

    use crate::lighting::{LightMap, LightParams};

    /// A 64x400 world whose whole column is below the surface (so
    /// `create_map_tile` never forces light 255, `MapHelper.cs:2037`) but still
    /// above the underworld (`height - 200`). The width must exceed
    /// `2 * NON_VISIBLE_PADDING` (36) so the blur's horizontal sweeps span the
    /// interior — a 20-wide map only sweeps the two edge cells (S1-G-10's fixed
    /// 18-cell padding), which would not spread a central light source.
    fn reveal_world() -> World {
        let mut w = World::new("t".into(), 64, 400);
        w.world_surface = 0.0;
        w.rock_layer = 200.0;
        w
    }

    #[test]
    fn light_zero_tile_is_never_revealed() {
        let world = reveal_world();
        let mut map = blank_map(&world);
        assert!(!update_map_lighting(&world, &mut map, 1, 1, 0));
        assert_eq!(map[world.index(1, 1)].light, 0);
    }

    #[test]
    fn brighter_light_wins() {
        let world = reveal_world();
        let mut map = blank_map(&world);
        let i = world.index(1, 1);
        assert!(update_map_lighting(&world, &mut map, 1, 1, 50));
        assert!(update_map_lighting(&world, &mut map, 1, 1, 120));
        assert_eq!(map[i].light, 120);
        assert!(update_map_lighting(&world, &mut map, 1, 1, 200));
        assert!(!update_map_lighting(&world, &mut map, 1, 1, 100));
        assert_eq!(map[i].light, 200);
    }

    #[test]
    fn out_of_bounds_is_ignored() {
        let world = reveal_world();
        let mut map = blank_map(&world);
        assert!(!update_map_lighting(&world, &mut map, -1, 0, 255));
        assert!(!update_map_lighting(&world, &mut map, 0, 400, 255));
    }

    #[test]
    fn reveal_rect_only_touches_lit_tiles() {
        let mut world = reveal_world();
        add_torch(&mut world, 8, 8); // a light source inside the reveal rect
        let mut map = blank_map(&world);
        let light = LightMap::compute(&world, 5, 5, 10, 10, &LightParams::default());
        let changed = reveal_rect(&world, &mut map, &light, 0, 0, 16, 16);
        let mut revealed = 0;
        for y in 0..16 {
            for x in 0..16 {
                if light.get(x, y) == [0.0; 3] {
                    assert_eq!(
                        map[world.index(x, y)].light,
                        0,
                        "dark tile ({x},{y}) must stay dark"
                    );
                } else if map[world.index(x, y)].light > 0 {
                    revealed += 1;
                }
            }
        }
        assert!(revealed > 0, "the computed light rect must reveal a tile");
        // `changed` is exactly the set of newly revealed tiles.
        assert_eq!(changed.len(), revealed);
    }

    /// W4-e18 witness (written, not run — code-only): the walk is HALF-OPEN —
    /// `FastParallel.For(area.Left, area.Right)` + `j < area.Bottom`
    /// (`LightingEngine.cs:257-262`). The window `[2, 6) x [0, 5)` reveals
    /// exactly the lit cells strictly inside it; column 6 and row 5 stay dark
    /// even though the light map's padded rect covers them with light. Row 0
    /// is the surface-seed row (`reveal_world`'s surface is 0), so the window
    /// interior is lit by construction; the air below the surface keeps the
    /// passed light (`GetBackgroundType`'s dirt arm, no sky override).
    #[test]
    fn reveal_rect_is_half_open_x_outer() {
        let mut world = reveal_world();
        // A torch in the window's bottom-right interior so the light map is
        // non-zero there (the world is below the surface, so no sky seed) and
        // its immediate glow lights the exclusive x1/y1 edges for the
        // half-open checks.
        add_torch(&mut world, 5, 4);
        let mut map = blank_map(&world);
        // The compute pads by AREA_PADDING + CACHE_MARGIN, so the light map
        // carries non-zero light well past the window's exclusive edges.
        let light = LightMap::compute(&world, 2, 0, 5, 4, &LightParams::default());
        let byte_light = |x: i32, y: i32| {
            let [r, g, b] = light.get(x, y);
            ((r.max(g).max(b) * 255.0) as i32).clamp(0, 255) as u8
        };
        let changed = reveal_rect(&world, &mut map, &light, 2, 0, 6, 5);
        let mut inside = 0;
        for y in 0..5 {
            for x in 2..6 {
                if byte_light(x, y) > 0 {
                    inside += 1;
                    assert_eq!(map[world.index(x, y)].light, byte_light(x, y));
                }
            }
        }
        assert!(inside > 0, "the window must contain lit cells");
        assert_eq!(changed.len(), inside, "only the half-open interior");
        // The exclusive edges stay dark despite the light map covering them.
        let mut lit_x_edge = 0;
        for y in 0..5 {
            if byte_light(6, y) > 0 {
                lit_x_edge += 1;
            }
            assert_eq!(map[world.index(6, y)].light, 0, "x1 is exclusive");
        }
        let mut lit_y_edge = 0;
        for x in 2..6 {
            if byte_light(x, 5) > 0 {
                lit_y_edge += 1;
            }
            assert_eq!(map[world.index(x, 5)].light, 0, "y1 is exclusive");
        }
        assert!(lit_x_edge > 0, "the padding lights the x1 edge");
        assert!(lit_y_edge > 0, "the padding lights the y1 edge");
        // An empty (or inverted) window walks nothing.
        assert!(reveal_rect(&world, &mut map, &light, 5, 5, 5, 9).is_empty());
        assert!(reveal_rect(&world, &mut map, &light, 6, 5, 2, 9).is_empty());
    }

    // ---- ClearEdges (WorldMap.cs:261-291) ----

    #[test]
    fn clear_edges_clears_the_left_band_at_width_40() {
        // `WorldMap.cs:277-283` clears columns 0..40 unconditionally; an
        // earlier `w > 40` gate skipped that band on a 40-wide map.
        let mut map = vec![MapTile::create(1, 255, 0); 40 * 100];
        clear_edges(&mut map, 40, 100).unwrap();
        for y in 40..60 {
            for x in 0..40 {
                assert_eq!(map[y * 40 + x].light, 0, "({x},{y}) must clear");
            }
        }
        assert_eq!(map[39 * 40 + 39].light, 0, "the top band `:265`");
        assert_eq!(map[60 * 40].light, 0, "the bottom band `:272`");
    }

    #[test]
    fn clear_edges_keeps_the_interior_and_clears_both_side_bands() {
        // A 100x120 map: the right band (`:284-290`) starts at w - 40 = 60.
        let mut map = vec![MapTile::create(1, 255, 0); 100 * 120];
        clear_edges(&mut map, 100, 120).unwrap();
        // Left 40 columns (`:277-283`), rows 40..80.
        assert_eq!(map[50 * 100].light, 0);
        assert_eq!(map[50 * 100 + 39].light, 0);
        // Right 40 columns (`:284-290`), rows 40..80.
        assert_eq!(map[50 * 100 + 60].light, 0);
        assert_eq!(map[50 * 100 + 99].light, 0);
        // The 20-wide interior column stays.
        assert_eq!(map[50 * 100 + 50].light, 255);
    }

    #[test]
    fn clear_edges_errors_on_maps_smaller_than_the_border() {
        // C# `ClearEdges` indexes `_tiles[i, 39]` on a MaxHeight < 40 map and
        // throws IndexOutOfRangeException (`WorldMap.cs:265`, caught by
        // `WorldMap.Load` at `:218-231`); the port returns `Err` so `load`
        // can take the same catch arm (`clear_edges: (0, 20) outside 20x20`).
        let mut map = vec![MapTile::default(); 20 * 20];
        let err = clear_edges(&mut map, 20, 20).unwrap_err();
        assert!(err.starts_with("clear_edges:"), "{err}");
    }

    #[test]
    fn clear_edges_errors_on_a_map_narrower_than_the_border() {
        // C# `:277-283` indexes `_tiles[39, n]` on a MaxWidth < 40 map with
        // MaxHeight > 80 and throws the same exception
        // (`clear_edges: (39, 40) outside 20x100`).
        let mut map = vec![MapTile::default(); 20 * 100];
        let err = clear_edges(&mut map, 20, 100).unwrap_err();
        assert!(err.starts_with("clear_edges:"), "{err}");
        // `MaxHeight <= 80` leaves the side-band inner loops empty in C#
        // (`:279`, `:286`): nothing throws, and the top (0..40) + bottom
        // (20..60) bands together cover every row.
        let mut short = vec![MapTile::create(1, 255, 0); 20 * 60];
        assert!(clear_edges(&mut short, 20, 60).is_ok());
        assert_eq!(short[0].light, 0, "the top band still clears");
        assert_eq!(short[30 * 20 + 10].light, 0, "the overlapping bottom band");
    }
}
