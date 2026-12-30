//! Tile lighting: a port of `Terraria.Graphics.Light.TileLightScanner` (seed light
//! per tile, see [`crate::tile_light`]) and `LightMap` (directional blur that
//! spreads it, attenuated by tile opacity).
//!
//! The original computes lighting for the visible screen area inflated by 28 tiles
//! and blurs it in two passes of four line sweeps. We do the same on demand for the
//! rect the renderer is about to draw, so panning never shows unlit tiles. The
//! compute/blur rect here is 60 tiles per side — that 28 plus the D3 `CACHE_MARGIN`
//! (32), a deliberate deviation recorded in `docs/ANALYSIS.md:801-807`; vanilla stops
//! at 28 (`LightingEngine.cs:120`).
//!
//! [`LightEngine`] is the seam the renderer and simulation code talk through,
//! mirroring `Terraria.Graphics.Light.ILightingEngine`; [`LightMap`] is the built-in
//! engine behind it. The mode/style descriptors live in [`params`], the blur sweeps
//! and the tile-medium classification in [`blur`].

mod blur;
pub mod legacy;
mod params;

use std::sync::OnceLock;

use crate::tile::*;
use crate::tile_light::{self, FastRandom};
use crate::world::World;
use rayon::prelude::*;

use blur::{Mask, DEFAULT_WATER_DECAY};
use params::LightKey;
pub use params::{LightMode, LightParams, LightStyle, GLOBAL_BRIGHTNESS};

/// Extra tiles around the visible rect (`LightingEngine.AREA_PADDING`); the blur pulls
/// light in from outside the screen, so the border must not be visible.
pub const AREA_PADDING: i32 = 28;
/// D3: extra tiles cached around the visible rect. A repeated call inside the cached
/// valid region can reuse the previous light map without recomputing (same-frame only —
/// the cache key carries the per-frame `mouse_text_color`/`rng_seed`), and the visible area
/// always keeps at least `AREA_PADDING` of computed context around it. The seeded and
/// blurred rect is therefore `AREA_PADDING + CACHE_MARGIN` = 60 tiles per side, not
/// vanilla's 28 (`LightingEngine.cs:120`, `area.Inflate(28, 28)`) — a deliberate D3
/// deviation documented in `docs/ANALYSIS.md:801-807`, not a defect.
pub const CACHE_MARGIN: i32 = 32;

/// Rects with at least this many cells seed and sweep rows on Rayon's persistent
/// global pool; smaller ones stay sequential. Measured on the reference laptop, task
/// dispatch makes the parallel path a net loss below ~100k cells (light 0.20 → 0.55 ms
/// at zoom 1.5), so real zooms (~20k cells max) keep the sequential path and only the
/// zoom-0.25 debug view (~128k cells) goes parallel.
const PAR_LIGHT_MIN_CELLS: usize = 96 * 1024;

/// The lighting seam, mirroring `Terraria.Graphics.Light.ILightingEngine`
/// (`ILightingEngine.cs:5-16`): the renderer only ever talks to this surface, so the
/// built-in blur engine can be swapped for another implementation the way the C#
/// constructor accepts any `ILightingEngine`. `Rebuild`/`AddLight`/`Clear` have no
/// counterpart here — the per-frame light list does not exist in this port.
pub trait LightEngine {
    /// The processed area in world tile coordinates as `(x0, y0, w, h)`
    /// (`LightingEngine._activeProcessedArea`); [`LightEngine::get_color`] is zero
    /// outside it.
    fn get_area(&self) -> (i32, i32, i32, i32);

    /// `ILightingEngine.GetColor` (`ILightingEngine.cs:13`) — light at a tile, zero
    /// outside the processed area.
    fn get_color(&self, x: i32, y: i32) -> [f32; 3];

    /// `ILightingEngine.ProcessArea` (`ILightingEngine.cs:11`) — make light
    /// available for the inclusive tile rect, reusing cached results when nothing
    /// that feeds the computation changed.
    fn compute(&mut self, world: &World, x0: i32, y0: i32, x1: i32, y1: i32, params: &LightParams);
}

impl LightEngine for LightMap {
    fn get_area(&self) -> (i32, i32, i32, i32) {
        (self.x0, self.y0, self.w, self.h)
    }

    fn get_color(&self, x: i32, y: i32) -> [f32; 3] {
        self.get(x, y)
    }

    fn compute(&mut self, world: &World, x0: i32, y0: i32, x1: i32, y1: i32, params: &LightParams) {
        self.compute_into(world, x0, y0, x1, y1, params);
    }
}

/// A rectangle of per-tile light colours, in world tile coordinates.
pub struct LightMap {
    pub x0: i32,
    pub y0: i32,
    pub w: i32,
    pub h: i32,
    /// The caller's visible rect (the pre-padding `compute` args), as the
    /// INCLUSIVE tile bounds `[x0, x0 + w - 1]` the C# `Rectangle` carries
    /// (`LightingEngine.cs:249-276`); `visible_x0 + visible_w` is the
    /// exclusive end the map export loops to. `x0/y0/w/h` above are the
    /// padded computation rect; consumers that mirror the engine's `area`
    /// (the map export) read this pair AS-IS. `ExportToMiniMap`'s `+28 / -56`
    /// is applied to `_activeProcessedArea` (the already 28-inflated scan
    /// rect from `ProcessScan`, `:118`), so it collapses to this rect — the
    /// map consumer must NOT inset it a second time. Zeroed (`Rectangle.Empty`)
    /// while the map holds a legacy presentation (`present_legacy`): the legacy
    /// engine has no `_activeProcessedArea` and exports to the map from
    /// `LegacyLighting.TryUpdatingMapWithLight` (`LegacyLighting.cs:371-433`)
    /// with its own `_requestedRect*`, not through `ExportToMiniMap`.
    pub visible_x0: i32,
    pub visible_y0: i32,
    pub visible_w: i32,
    pub visible_h: i32,
    colors: Vec<[f32; 3]>,
    mask: Vec<Mask>,
    /// Tiles that actually received light (debug/statistics).
    pub lit_tiles: u32,
    /// D2/D3: key of the last computation and the world rect whose values are valid
    /// (the computed rect shrunk by `AREA_PADDING` on every side).
    cache_key: Option<LightKey>,
    valid_x0: i32,
    valid_y0: i32,
    valid_x1: i32,
    valid_y1: i32,
    /// Incremented whenever the map is recomputed (not on cache hits); the world
    /// instance cache keys on it so reused tile colours are never stale.
    generation: u64,
    /// `LightingEngine._state` (`LightingEngine.cs:13-20`, `:49`): the 4-state
    /// `ProcessArea` cycle `0` MinimapUpdate, `1` ExportMetrics, `2` Scan,
    /// `3` Blur (`:82-110`; `IncrementState` wraps mod 4). The draw path steps
    /// it once per `Lighting.LightTiles` call: the tile scanner's `NextSeed`
    /// runs only in Scan (`:124`) and the visible map is recomputed/presented
    /// only on Blur, as in C#.
    pub engine_state: u8,
    /// `LightMap._random` (`LightMap.cs:13`): the blur's own stream, advanced
    /// once per `Blur()` (after its two passes) and sampled per water cell via
    /// `WithModifier(index).Next(98,100)`.
    blur_rng: FastRandom,
    /// `LightMap.LightDecayThroughWater` (`LightMap.cs:49-53`) — the
    /// double-buffered pair: C# keeps one slot per `LightMap` and swaps the
    /// active/working maps on `Present` (`LightingEngine.cs:140`), so the
    /// value a blur reads is the one that map held as *active* two blurs ago.
    /// `UpdateLightDecay` only assigns it for the styles its switch lists
    /// (`LightingEngine.cs:150-185`, no `default`), so an unlisted style keeps
    /// the slot's old vector instead of resetting to [`DEFAULT_WATER_DECAY`].
    pub(super) water_decay: [[f32; 3]; 2],
    /// Which `water_decay` slot the next blur reads/writes; flipped on
    /// `Present` (`LightingEngine.cs:140`).
    pub(super) water_decay_parity: usize,
    /// A06-0091: the Scan call's seed-time snapshot (`ProcessScan`,
    /// `LightingEngine.cs:118-129`). `TileLightScanner` seeds the working map
    /// with the `Main` statics and the `GetAreaToLight` rect of the Scan call;
    /// the Blur call one `LightTiles` later (`:131-136,144-209`) only supplies
    /// the decay/buff/waterStyle fields and blurs that seeded map. `None` =
    /// no Scan step since construction / [`LightMap::rebuild`].
    scan_snapshot: Option<ScanSnapshot>,
}

/// A06-0091: the seed-time inputs of the engine's Scan state (2): the frame's
/// `LightParams` and the inclusive `Main.GetAreaToLight` tile rect.
#[derive(Clone, Copy)]
pub struct ScanSnapshot {
    pub params: LightParams,
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Default for LightMap {
    fn default() -> Self {
        Self::new()
    }
}

impl LightMap {
    pub fn new() -> Self {
        Self {
            x0: 0,
            y0: 0,
            w: 0,
            h: 0,
            visible_x0: 0,
            visible_y0: 0,
            visible_w: 0,
            visible_h: 0,
            colors: Vec::new(),
            mask: Vec::new(),
            lit_tiles: 0,
            cache_key: None,
            valid_x0: 1,
            valid_y0: 1,
            valid_x1: 0,
            valid_y1: 0,
            generation: 0,
            // `LightingEngine` construction (`LightingEngine.cs:49`): the state
            // field defaults to `MinimapUpdate` (0).
            engine_state: 0,
            // `LightMap._random` (`LightMap.cs:13`) is
            // `FastRandom.CreateWithRandomSeed()` in C#; the port pins seed 0 so
            // the `WithModifier(i).Next(98,100)` water jitter (S1-A-6) stays
            // deterministic — a documented deviation in `docs/ANALYSIS.md`
            // ("Deviation (blur RNG seed)", S1-A-6).
            blur_rng: FastRandom::new(0),
            // `LightMap()` constructor (`LightMap.cs:49-53`).
            water_decay: [DEFAULT_WATER_DECAY; 2],
            water_decay_parity: 0,
            scan_snapshot: None,
        }
    }

    /// `LightingEngine.Rebuild` (`LightingEngine.cs:240-247`), driven by
    /// `Lighting.Initialize` (`Lighting.cs:89-98`) at startup, on every
    /// `SetDisplayMode` resolution change (`Main.cs:68265`) and around every
    /// capture chunk (`Main.cs:58332`, `:58692`): both processed areas become
    /// `Rectangle.Empty`, the 4-state cycle restarts at `MinimapUpdate` (0)
    /// and both light maps are replaced by fresh `LightMap()` instances
    /// (default water-decay slots, blur RNG, empty colours/mask, no cache).
    /// A06-0090.
    pub fn rebuild(&mut self) {
        let generation = self.generation.wrapping_add(1);
        *self = Self::new();
        // Keep the world-instance cache key monotonic across the reset.
        self.generation = generation;
    }

    /// A06-0091: record the Scan call's frame statics and area; the next
    /// `compute_into*` (the Blur call) seeds with them while keeping its own
    /// `params` decay/buff/waterStyle fields.
    pub fn set_scan_snapshot(&mut self, snapshot: ScanSnapshot) {
        self.scan_snapshot = Some(snapshot);
    }

    /// `LightMap.Clear` (`LightMap.cs:70-77`): zero the stored colours; the
    /// cache/valid rect are dropped so the next `compute_into` recomputes
    /// instead of serving the zeroed buffer from the D2 cache. The
    /// `Lighting.Clear` arm `BlackFadeCameraTeleport` runs (`Main.cs:64269`).
    pub fn clear(&mut self) {
        for c in self.colors.iter_mut() {
            *c = [0.0; 3];
        }
        self.cache_key = None;
        self.valid_x0 = 1;
        self.valid_y0 = 1;
        self.valid_x1 = 0;
        self.valid_y1 = 0;
        // `LightMap.Clear` zeroes the working map's mask too (`LightMap.cs:
        // 70-79`), so a Scan snapshot pending for the next Blur is dropped.
        self.scan_snapshot = None;
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// S1-E-19: serve the legacy engine's presented colours through this map
    /// (`LegacyLighting.GetColor`, `LegacyLighting.cs:211-219`) without
    /// touching the modern compute path. The legacy engine owns its own RNG
    /// streams and state; a later `compute_into` recomputes the modern result
    /// byte-identically (the cache key is invalidated here).
    ///
    /// C# `Present` swaps BOTH the light map and the processed area
    /// (`LightingEngine.cs:138-142`). The legacy engine has no
    /// `_activeProcessedArea` / `ExportToMiniMap`: its map export is
    /// `TryUpdatingMapWithLight` (`LegacyLighting.cs:371-433`), which uses its
    /// own `_requestedRect*` and sets `Main.updateMap` itself. The modern
    /// `visible_*` export rect is therefore cleared to `Rectangle.Empty`
    /// (`LightingEngine.cs:242`) so a stale rect from an earlier Color-mode
    /// `compute_into` can never be read as the legacy frame's visible area.
    /// C0639: returns the previously stored `colors` buffer so the legacy
    /// engine can reuse it as its scratch next frame (no per-frame allocation).
    pub(super) fn present_legacy(
        &mut self,
        x0: i32,
        y0: i32,
        w: i32,
        h: i32,
        colors: Vec<[f32; 3]>,
        lit_tiles: u32,
    ) -> Vec<[f32; 3]> {
        self.x0 = x0;
        self.y0 = y0;
        self.w = w;
        self.h = h;
        self.visible_x0 = 0;
        self.visible_y0 = 0;
        self.visible_w = 0;
        self.visible_h = 0;
        let old = std::mem::replace(&mut self.colors, colors);
        self.lit_tiles = lit_tiles;
        self.cache_key = None;
        self.generation = self.generation.wrapping_add(1);
        old
    }

    /// C0639: [`Self::present_legacy`] variant for the legacy per-frame
    /// `present_into`: writes the colours into the EXISTING `self.colors`
    /// buffer (`clear` keeps the capacity) instead of swapping in a freshly
    /// allocated `Vec` every frame; `fill` pushes exactly `w * h` row-major
    /// cells and returns the lit count.
    pub(super) fn present_legacy_reuse(
        &mut self,
        x0: i32,
        y0: i32,
        w: i32,
        h: i32,
        fill: impl FnOnce(&mut Vec<[f32; 3]>) -> u32,
    ) {
        self.x0 = x0;
        self.y0 = y0;
        self.w = w;
        self.h = h;
        self.visible_x0 = 0;
        self.visible_y0 = 0;
        self.visible_w = 0;
        self.visible_h = 0;
        self.colors.clear();
        self.lit_tiles = fill(&mut self.colors);
        self.cache_key = None;
        self.generation = self.generation.wrapping_add(1);
    }

    /// Light colour for a tile. Outside the computed rect the world is unlit.
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> [f32; 3] {
        let lx = x - self.x0;
        let ly = y - self.y0;
        if lx < 0 || ly < 0 || lx >= self.w || ly >= self.h {
            return [0.0; 3];
        }
        self.colors[(ly * self.w + lx) as usize]
    }

    /// Light for a point in world pixels, sampling the tile that contains it.
    #[inline]
    pub fn get_px(&self, wx: f32, wy: f32, tile_px: f32) -> [f32; 3] {
        self.get((wx / tile_px).floor() as i32, (wy / tile_px).floor() as i32)
    }

    /// `Lighting.GetColor9Slice` (`Lighting.cs:284-295`): the nine **raw** 3x3
    /// samples with no centre blend. Slice `i` is indexed row-major (top-left
    /// first), exactly like the original's `slices` array, which the draw pass
    /// maps onto the 4/8/4 px quad grid of a solid block. The vanilla tile
    /// consumer performs the single `(slice + own) * 0.5`
    /// (`GameContent/Drawing/TileDrawing.cs:3552` call, `:3603-3605` average);
    /// [`Self::slice9`] folds the centre in for the cave-background consumer,
    /// which averages inline (`Main.cs:54377` call, `:54458-54460` average).
    pub fn slice9_raw(&self, x: i32, y: i32) -> [[f32; 3]; 9] {
        let mut out = [[0.0f32; 3]; 9];
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                out[((dy + 1) * 3 + (dx + 1)) as usize] = self.get(x + dx, y + dy);
            }
        }
        out
    }

    /// `Lighting.GetColor9Slice` folded with the centre tile: nine 3x3 light
    /// samples averaged with the centre (`(neighbour + own) * 0.5`). This is
    /// the cave-background consumer's `(color + slice) / 2` (`Main.cs:54458-54460`);
    /// the tile consumer must use [`Self::slice9_raw`] so its own
    /// `(slice + own) * 0.5` (`GameContent/Drawing/TileDrawing.cs:3603-3605`) averages exactly once.
    pub fn slice9(&self, x: i32, y: i32) -> [[f32; 3]; 9] {
        let own = self.get(x, y);
        let mut out = self.slice9_raw(x, y);
        for s in &mut out {
            *s = [
                (own[0] + s[0]) * 0.5,
                (own[1] + s[1]) * 0.5,
                (own[2] + s[2]) * 0.5,
            ];
        }
        out
    }

    /// `Lighting.GetCornerColors`: each corner averages this tile with its two
    /// orthogonal neighbours and the diagonal between them. Ordered TL, TR, BL, BR.
    /// The sum keeps the C# addition order `(orth1 + diagonal + orth2 + center)`
    /// (`Lighting.cs:310`, `:328`, `:346`, `:364`) so the f32 rounding matches.
    /// The original clamps after applying `GlobalBrightness`; the draw pass does
    /// that once it has run the value through the light style.
    pub fn corner4(&self, x: i32, y: i32) -> [[f32; 3]; 4] {
        let c = self.get(x, y);
        let up = self.get(x, y - 1);
        let down = self.get(x, y + 1);
        let left = self.get(x - 1, y);
        let right = self.get(x + 1, y);
        let up_left = self.get(x - 1, y - 1);
        let up_right = self.get(x + 1, y - 1);
        let down_left = self.get(x - 1, y + 1);
        let down_right = self.get(x + 1, y + 1);
        let avg = |a: [f32; 3], b: [f32; 3], d: [f32; 3]| {
            [
                (a[0] + d[0] + b[0] + c[0]) * 0.25,
                (a[1] + d[1] + b[1] + c[1]) * 0.25,
                (a[2] + d[2] + b[2] + c[2]) * 0.25,
            ]
        };
        [
            avg(up, left, up_left),
            avg(up, right, up_right),
            avg(down, left, down_left),
            avg(down, right, down_right),
        ]
    }

    /// `Lighting.GetColor4Slice` (`Lighting.cs:548-590`): four **raw** quadrant
    /// samples. Each quadrant takes the **darker** of its two axis neighbours
    /// with no centre blend. [`Self::quad4`] folds the centre in for the
    /// cave-background consumer; the tile consumer averages once itself
    /// (`(slice + own) * 0.5`, `GameContent/Drawing/TileDrawing.cs:3635` call,
    /// `:3661-3663` average).
    pub fn quad4_raw(&self, x: i32, y: i32) -> [[f32; 3]; 4] {
        let up = self.get(x, y - 1);
        let down = self.get(x, y + 1);
        let left = self.get(x - 1, y);
        let right = self.get(x + 1, y);
        let sum = |c: [f32; 3]| c[0] + c[1] + c[2];
        // `if (up >= left) slice = left else slice = up`: the darker neighbour wins.
        let pick = |a: [f32; 3], b: [f32; 3]| if sum(a) >= sum(b) { b } else { a };
        [
            pick(up, left),
            pick(up, right),
            pick(down, left),
            pick(down, right),
        ]
    }

    /// `Lighting.GetColor4Slice` folded with the centre tile: four quadrant
    /// samples, each the **darker** axis neighbour averaged with this tile
    /// (`(slice + own) * 0.5`) — the cave-background consumer's form. The tile
    /// consumer must use [`Self::quad4_raw`] so it averages exactly once
    /// (`GameContent/Drawing/TileDrawing.cs:3635` call, `:3661-3663` average).
    pub fn quad4(&self, x: i32, y: i32) -> [[f32; 3]; 4] {
        let own = self.get(x, y);
        self.quad4_raw(x, y).map(|n| {
            [
                (own[0] + n[0]) * 0.5,
                (own[1] + n[1]) * 0.5,
                (own[2] + n[2]) * 0.5,
            ]
        })
    }

    /// Average brightness across the map (debug overlay).
    pub fn mean_brightness(&self) -> f32 {
        if self.colors.is_empty() {
            return 0.0;
        }
        let sum: f32 = self.colors.iter().map(|c| (c[0] + c[1] + c[2]) / 3.0).sum();
        sum / self.colors.len() as f32
    }

    /// Computes light for the caller's rect — INCLUSIVE tile bounds `[x0, x1]`
    /// / `[y0, y1]` (the C# `Rectangle` shape `LightingEngine.cs:118-122`
    /// receives: `visible_w = x1 - x0 + 1`), expanding it
    /// by `AREA_PADDING` plus the D3 `CACHE_MARGIN` (60 tiles per side) so the blurred
    /// result has no visible border.
    pub fn compute(
        world: &World,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        params: &LightParams,
    ) -> Self {
        let mut map = Self::new();
        map.compute_into(world, x0, y0, x1, y1, params);
        map
    }

    /// Same as [`LightMap::compute`], but reuses the colour/mask storage (D1). The
    /// per-frame cost drops to zeroing the vectors instead of allocating 1.7 MB.
    ///
    /// D2: when the rect, ambient parameters and world revision match the previous
    /// call, the storage already holds the correct colours and the compute is a no-op.
    pub fn compute_into(
        &mut self,
        world: &World,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        params: &LightParams,
    ) {
        self.compute_into_impl(world, x0, y0, x1, y1, params, None, &[], 0);
    }

    /// `compute_into` plus `Lighting.AddLight` sources: `lights` are seeded as a
    /// per-cell maximum before the blur, so their glow spreads exactly like a
    /// tile seed. `lights_key` must change whenever the light set changes — it
    /// folds into the D2 cache key. Vanilla applies the waterfall lights one
    /// frame late (the engine keeps the previous frame's `AddLight` list when
    /// `LightTiles` runs), and the caller here does the same.
    pub fn compute_into_with_lights(
        &mut self,
        world: &World,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        params: &LightParams,
        lights: &[DynamicLight],
        lights_key: u64,
    ) {
        self.compute_into_impl(world, x0, y0, x1, y1, params, None, lights, lights_key);
    }

    /// Test hook: forces the sequential or parallel path regardless of rect size.
    #[cfg(test)]
    fn compute_into_with(
        &mut self,
        world: &World,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        params: &LightParams,
        parallel: bool,
    ) {
        self.compute_into_impl(world, x0, y0, x1, y1, params, Some(parallel), &[], 0);
    }

    #[allow(clippy::too_many_arguments)]
    fn compute_into_impl(
        &mut self,
        world: &World,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        params: &LightParams,
        force_parallel: Option<bool>,
        lights: &[DynamicLight],
        lights_key: u64,
    ) {
        // A06-0091: the fused compute runs on the Blur call. If a Scan
        // snapshot exists, seed with the Scan call's statics and area
        // (`ProcessScan`, `LightingEngine.cs:99-102,118-129`) and keep this
        // call's `params` for the blur-time fields (`UpdateLightDecay` /
        // `ApplyPerFrameLights` / `Blur`, `:103-107,131-136,144-209`): the seed
        // fields are everything `TileLightScanner` reads; the blur-only ones
        // are `water_style`, `air_light_decay`, `solid_light_decay` and the
        // four buff flags.
        let mut effective = *params;
        let (x0, y0, x1, y1) = if let Some(scan) = self.scan_snapshot {
            let s = &scan.params;
            effective.sky = s.sky;
            effective.hell_glow = s.hell_glow;
            effective.mouse_text_color = s.mouse_text_color;
            effective.demon_torch = s.demon_torch;
            effective.disco = s.disco;
            effective.global_time = s.global_time;
            effective.time_for_visuals = s.time_for_visuals;
            effective.time = s.time;
            effective.day_time = s.day_time;
            effective.raining = s.raining;
            effective.shimmer_darken = s.shimmer_darken;
            effective.shimmer_alpha = s.shimmer_alpha;
            effective.sundial_cooldown = s.sundial_cooldown;
            effective.moondial_cooldown = s.moondial_cooldown;
            effective.cage_mode = s.cage_mode;
            effective.rng_seed = s.rng_seed;
            effective.draw_invisible_walls = s.draw_invisible_walls;
            effective.net_mode = s.net_mode;
            effective.my_player = s.my_player;
            (scan.x0, scan.y0, scan.x1, scan.y1)
        } else {
            (x0, y0, x1, y1)
        };
        let params = &effective;
        let mut key = params.key(world.revision);
        // C0641: the extras (wall paint / Echo / Glow) are folded into
        // `world.revision` by `World::set_extras_at` (every extras setter bumps
        // it), so the D2 key stays exact without walking `world.extras` on
        // every compute. `lights` is only ever compared for equality, so its
        // exact meaning is free here.
        key.lights = lights_key.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        // The caller's visible rect (INCLUSIVE tile bounds, the C# `Rectangle`
        // shape), clamped to the world. Consumers mirroring `LightingEngine`'s
        // `area` export (`:249-276`) read this, not the padded compute rect.
        let vx0 = x0.clamp(0, world.width - 1);
        let vy0 = y0.clamp(0, world.height - 1);
        let vx1 = x1.clamp(0, world.width - 1);
        let vy1 = y1.clamp(0, world.height - 1);
        self.visible_x0 = vx0;
        self.visible_y0 = vy0;
        self.visible_w = (vx1 - vx0 + 1).max(0);
        self.visible_h = (vy1 - vy0 + 1).max(0);
        // `TR_NOCACHE=1` forces the full compute every frame so benchmarks can
        // measure the uncached path.
        static NO_CACHE: OnceLock<bool> = OnceLock::new();
        let no_cache = *NO_CACHE.get_or_init(|| std::env::var_os("TR_NOCACHE").is_some());
        // D3: the cached map covers the previous visible rect plus CACHE_MARGIN, but
        // the key carries the volatile per-frame `mouse_text_color`/`rng_seed` (both
        // change the output), so a hit only coalesces repeated calls *within* one
        // frame — the four-`LightTiles` census. Across frames the map is recomputed,
        // exactly like C# rescanning on every `ProcessScan`.
        if !no_cache
            && self.cache_key == Some(key)
            && x0 >= self.valid_x0
            && y0 >= self.valid_y0
            && x1 <= self.valid_x1
            && y1 <= self.valid_y1
        {
            return;
        }
        self.cache_key = Some(key);
        self.generation = self.generation.wrapping_add(1);

        // C# `ProcessScan` inflates the visible area by 28 (`LightingEngine.cs:
        // 120`, `area.Inflate(28, 28)`) WITHOUT clamping it to the world: the
        // cells outside the world stay in the map as zero-seeded `None` cells
        // (`TileLightScanner.cs:26-32`), so every visible cell keeps the full
        // `NonVisiblePadding` (18) margin from the map edge inside both blur
        // sweeps. Clamping here would drop that ring and leave the outer 18
        // world columns/rows blurred one way only (c28367/c28368).
        let rx0 = x0 - AREA_PADDING - CACHE_MARGIN;
        let ry0 = y0 - AREA_PADDING - CACHE_MARGIN;
        let rx1 = x1 + AREA_PADDING + CACHE_MARGIN;
        let ry1 = y1 + AREA_PADDING + CACHE_MARGIN;
        // The valid visible rect is the computed one shrunk by AREA_PADDING on
        // every side — the blurred border ring must never be drawn; with the
        // unclamped rect it is the caller's rect plus CACHE_MARGIN on each side.
        self.valid_x0 = rx0 + AREA_PADDING;
        self.valid_y0 = ry0 + AREA_PADDING;
        self.valid_x1 = rx1 - AREA_PADDING;
        self.valid_y1 = ry1 - AREA_PADDING;
        let w = (rx1 - rx0 + 1).max(0);
        let h = (ry1 - ry0 + 1).max(0);
        let n = (w * h).max(0) as usize;

        self.x0 = rx0;
        self.y0 = ry0;
        self.w = w;
        self.h = h;
        self.lit_tiles = 0;
        self.colors.clear();
        self.colors.resize(n, [0.0; 3]);
        self.mask.clear();
        self.mask.resize(n, Mask::Air);
        if w <= 0 || h <= 0 {
            return;
        }

        // C1/C3: seeding goes to Rayon's persistent global pool once the rect is
        // large enough to amortise task dispatch; see `PAR_LIGHT_MIN_CELLS`.
        let wu = w as usize;
        let width = world.width as usize;
        let parallel = force_parallel.unwrap_or(n >= PAR_LIGHT_MIN_CELLS);
        self.lit_tiles = if parallel {
            self.colors
                .par_chunks_mut(wu)
                .zip(self.mask.par_chunks_mut(wu))
                .enumerate()
                .map(|(ly, (colors_row, mask_row))| {
                    seed_row_range(
                        world,
                        rx0,
                        ry0 + ly as i32,
                        wu,
                        width,
                        params,
                        colors_row,
                        mask_row,
                    )
                })
                .sum()
        } else {
            self.colors
                .chunks_mut(wu)
                .zip(self.mask.chunks_mut(wu))
                .enumerate()
                .map(|(ly, (colors_row, mask_row))| {
                    seed_row_range(
                        world,
                        rx0,
                        ry0 + ly as i32,
                        wu,
                        width,
                        params,
                        colors_row,
                        mask_row,
                    )
                })
                .sum()
        };

        // `Lighting.AddLight`: dynamic sources take the maximum against the tile
        // seeds before the blur spreads them (the engine's per-tile light is the
        // maximum over every reference that reaches it).
        for l in lights {
            let (lx, ly) = (l.x - rx0, l.y - ry0);
            if lx < 0 || ly < 0 || lx >= w || ly >= h {
                continue;
            }
            let idx = (ly * w + lx) as usize;
            let c = &mut self.colors[idx];
            c[0] = c[0].max(l.rgb[0]);
            c[1] = c[1].max(l.rgb[1]);
            c[2] = c[2].max(l.rgb[2]);
        }

        // `LightMap.Blur` (`LightMap.cs:86-91`): two passes, then advance the
        // blur random once (the water-jitter stream, S1-A-6).
        blur::blur(self, params, parallel);
    }
}

/// One `Lighting.AddLight(x, y, r, g, b)` source (`Terraria.Lighting.AddLight`):
/// a world-tile position and the additive colour it contributes. Seeded as a
/// per-cell maximum before the blur, the way the original engine takes the
/// maximum of the seed and every light reference that reaches the tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DynamicLight {
    pub x: i32,
    pub y: i32,
    pub rgb: [f32; 3],
}

/// Seeds one row of the light map (`TileLightScanner` per tile). Returns how many
/// tiles received light. Rows never share cells, so this is callable from Rayon tasks.
#[allow(clippy::too_many_arguments)]
fn seed_row_range(
    world: &World,
    rx0: i32,
    y: i32,
    wu: usize,
    width: usize,
    params: &LightParams,
    colors_row: &mut [[f32; 3]],
    mask_row: &mut [Mask],
) -> u32 {
    // The compute rect extends AREA_PADDING (+ the D3 margin) beyond the world
    // (`area.Inflate(28, 28)`, `LightingEngine.cs:120`), so the row can lie
    // outside `world.tiles`; `row` is only used for in-world cells.
    let in_y = y >= 1 && y < world.height - 1;
    let row = if in_y { y as usize * width } else { 0 };
    let mut lit = 0u32;
    for lx in 0..wu {
        let x = rx0 + lx as i32;
        // `TileLightScanner.IsTileNullOrTouchingNull` (`TileLightScanner.cs:
        // 45-56`, the ExportTo gate `:28-32`): the dense tile array never
        // holds null, so the check reduces to `WorldGen.InWorld(x, y, 1)`
        // (`WorldGen.cs:9640-9647`) — the 1-tile world border and the ring
        // outside the world seed zero (W4-d66; the legacy engine already kept
        // this gate).
        if !in_y || x < 1 || x >= world.width - 1 {
            mask_row[lx] = Mask::Air;
            colors_row[lx] = [0.0; 3];
            continue;
        }
        let idx = row + x as usize;
        let tile = &world.tiles[idx];
        // C0643: one `World.extras` probe per seeded cell (none when the map
        // is empty) instead of 4 SipHash lookups: `invisible_block` /
        // `invisible_wall` / `wall_paint` in `seed` plus the `invisible_block`
        // probe inside `blur::mask_of`.
        let extra = if world.extras.is_empty() {
            0
        } else {
            world.extras_at(idx)
        };
        let (inv, wall_paint) = decode_extras(extra);
        mask_row[lx] = mask_of_with_invisible(
            tile,
            inv.block,
            params.draw_invisible_walls,
            params.day_time,
        );
        let c = seed(world, tile, x, y, inv, wall_paint, params);
        if c[0] > 0.0 || c[1] > 0.0 || c[2] > 0.0 {
            lit += 1;
        }
        colors_row[lx] = c;
    }
    lit
}

/// C0643: split one `World.extras` byte into the Echo bits and the wall
/// paint (`Tile.cs:335-343,528-548`; `World::wall_paint`,
/// `World::invisible_block` and `World::invisible_wall` read these fields).
#[inline]
fn decode_extras(byte: u8) -> (tile_light::InvisibleBits, u8) {
    (
        tile_light::InvisibleBits {
            block: byte & 0x20 != 0,
            wall: byte & 0x40 != 0,
        },
        byte & 0x1f,
    )
}

/// C0643: `blur::mask_of`'s body with the `invisibleBlock` bit supplied by
/// the caller, so seeding does not probe the sparse `World.extras` map again.
fn mask_of_with_invisible(
    tile: &Tile,
    invisible_block: bool,
    draw_invisible: bool,
    day_time: bool,
) -> Mask {
    if tile_light::light_blocked(tile, invisible_block, draw_invisible, day_time)
        && tile.kind != 131
        && !tile.inactive()
        && tile.slope() == 0
    {
        if crate::tiledata::SET_CRACKED_BRICKS.has(tile.kind) {
            return Mask::CrackedBricks;
        }
        return Mask::Solid;
    }
    if tile.liquid > 128 && tile.liquid_kind() != LiquidKind::Lava {
        return match tile.liquid_kind() {
            LiquidKind::Honey => Mask::Honey,
            _ => Mask::Water,
        };
    }
    Mask::Air
}

/// `TileLightScanner.GetTileLight` (`TileLightScanner.cs:89`): surface/hell ambient,
/// walls, the self-lit tile types and liquids, each taking the maximum.
fn seed(
    world: &World,
    tile: &Tile,
    x: i32,
    y: i32,
    inv: tile_light::InvisibleBits,
    wall_paint: u8,
    p: &LightParams,
) -> [f32; 3] {
    let mut c = [0.0f32; 3];
    // `TileLightScanner._random.WithModifier(x, y)` (`TileLightScanner.cs:93`): one
    // stream per tile.
    let mut rng = FastRandom::new(p.rng_seed).with_modifier(x, y);
    // `TileLightScanner.GetTileLight` (`TileLightScanner.cs:94`): surface light
    // seeds every tile up to the GLOBAL `(int)Main.worldSurface`, never a
    // per-column terrain/liquid cutoff. A valley whose floor lies below the
    // average surface line therefore gets no direct sun seed and is lit only by
    // the blur spilling in from the slopes above, exactly like vanilla (E1-6).
    if y <= world.world_surface as i32 {
        tile_light::apply_surface_light(world, tile, x, y, &mut rng, p, inv, &mut c);
    } else if y > world.height - 200 {
        tile_light::apply_hell_light(world, tile, x, y, p, inv, &mut c);
    }
    tile_light::apply_wall_light(tile, wall_paint, inv, &mut rng, p, &mut c);
    if tile.active() {
        tile_light::apply_tile_light(world, tile, x, y, &mut rng, p, &mut c);
    }
    liquid_light(tile, &mut c, p);
    c
}

/// `TileLightScanner.ApplyLiquidLight` (`TileLightScanner.cs:110`): lava and shimmer
/// emit light. The original compares every channel against the unscaled base and
/// then stores the scaled value, which is why the green channel can end up brighter
/// than the test.
fn liquid_light(tile: &Tile, c: &mut [f32; 3], p: &LightParams) {
    if tile.liquid == 0 {
        return;
    }
    let delta = (270.0 - p.mouse_text_color as f32) / 900.0;
    match tile.liquid_kind() {
        LiquidKind::Lava => {
            let n = 0.55 + delta;
            if c[0] < n {
                c[0] = n;
            }
            if c[1] < n {
                c[1] = n * 0.6;
            }
            if c[2] < n {
                c[2] = n * 0.2;
            }
        }
        LiquidKind::Shimmer => {
            let n2 = 0.7 + delta;
            // `TileLightScanner.cs:138`: a second `(270 - mouseTextColor) / 125f`
            // division — NOT `delta * (900/125)` (W4-d66: distinct f32 rounding).
            let n3 = 0.7 + (270.0 - p.mouse_text_color as f32) / 125.0;
            if c[0] < n2 {
                c[0] = n2 * 0.6;
            }
            if c[1] < n3 {
                c[1] = n3 * 0.25;
            }
            if c[2] < n2 {
                c[2] = n2 * 0.9;
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i].kind = kind;
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn open_sky_is_lit() {
        let mut w = World::new("t".into(), 64, 400);
        w.world_surface = 10.0;
        let lm = LightMap::compute(&w, 20, 4, 30, 8, &LightParams::default());
        let c = lm.get(25, 6);
        assert!(c[0] > 0.95, "sky tile should be fully lit, got {c:?}");
    }

    #[test]
    fn solid_ground_shadows_below() {
        let mut w = World::new("t".into(), 64, 400);
        w.world_surface = 10.0;
        for x in 0..64 {
            for y in 10..14 {
                set(&mut w, x, y, 0); // dirt
            }
        }
        let lm = LightMap::compute(&w, 20, 4, 30, 20, &LightParams::default());
        let above = lm.get(25, 9);
        let below = lm.get(25, 16);
        assert!(above[0] > 0.9, "above ground {above:?}");
        assert!(
            below[0] < above[0] * 0.5,
            "below ground {below:?} vs {above:?}"
        );
    }

    /// E1-6: `GetTileLight` seeds surface light for every tile with
    /// `y <= (int)Main.worldSurface` (`TileLightScanner.cs:94`) — a single
    /// GLOBAL line, never a per-column terrain/liquid cutoff. Air below the
    /// line gets no direct sky seed and is lit only by the `LightMap` blur
    /// carried down from the seeded rows above: 0.91^5 ≈ 0.624 at five rows
    /// below the line. The old per-column model seeded the whole column to its
    /// floor (here `column_surface == height`, so it seeded every air cell at
    /// 1.0), the deliberate deviation this task removes.
    #[test]
    fn surface_seed_stops_at_the_global_world_surface() {
        let mut w = World::new("valley".into(), 64, 100);
        w.world_surface = 10.0;
        w.compute_column_surface();
        assert_eq!(w.column_surface[25], 100, "open column has no terrain cut");
        // Tall enough that the top vertical sweep (`h - 18` rows) spans the
        // probe; a short test rect would skip the blur entirely (S1-G-10).
        let lm = LightMap::compute(&w, 20, 2, 44, 50, &LightParams::default());
        let above = lm.get(25, 5); // y <= worldSurface: direct sun seed
        let valley = lm.get(25, 15); // five rows below the line: blur only
        assert!(
            above[0] > 0.95,
            "air above the surface is sunlit: {above:?}"
        );
        assert!(
            (0.55..0.70).contains(&valley[0]),
            "the valley must see 0.91^5 of blur, not a 1.0 direct seed: {valley:?}"
        );
        assert!(
            valley[0] < above[0] * 0.8,
            "valley {valley:?} must be darker than the open sky {above:?}"
        );
    }

    /// E1-6 (liquid arm): `ApplySurfaceLight` keeps seeding through a liquid
    /// cell above the surface via its `liquid < 200` / shimmer arms
    /// (`TileLightScanner.cs:3172-3188`); the removed column cutoff stopped at
    /// the first liquid and left the air above the line below it unseeded.
    #[test]
    fn surface_seed_does_not_stop_at_liquid() {
        let mut w = World::new("lake".into(), 64, 100);
        w.world_surface = 10.0;
        for x in 0..64 {
            let i = w.index(x, 6);
            w.tiles[i].liquid = 255; // one full water row above the line
        }
        w.compute_column_surface();
        assert_eq!(w.column_surface[25], 100, "liquid is not a solid cut");
        let lm = LightMap::compute(&w, 20, 2, 44, 18, &LightParams::default());
        // y=8 is above worldSurface and below the water row: vanilla still
        // seeds it directly (the old per-column cutoff stopped at y=6).
        let air = lm.get(25, 8);
        assert!(
            air[0] > 0.9,
            "water above the line must not cut the sun seed: {air:?}"
        );
    }

    #[test]
    fn torch_lights_the_room() {
        let mut w = World::new("t".into(), 64, 400);
        w.world_surface = 0.0; // no sunlight anywhere
        set(&mut w, 32, 32, 4);
        let i = w.index(32, 32);
        w.tiles[i].frame_x = 0;
        w.tiles[i].frame_y = 0;
        let lm = LightMap::compute(&w, 22, 22, 42, 42, &LightParams::default());
        let near = lm.get(32, 33);
        let far = lm.get(22, 42);
        assert!(near[0] > 0.5, "near torch {near:?}");
        assert!(near[0] > far[0], "torch should fade with distance");
    }

    /// W4-d66 witness: `ExportTo`'s `IsTileNullOrTouchingNull` gate
    /// (`TileLightScanner.cs:26-30/43-54`) seeds the 1-tile world border zero
    /// with the None mask — the modern path had dropped it (only the legacy
    /// engine kept it). The border torch must not glow; its interior twin does.
    /// c28371: assert the SEED contract, not a zero blurred value — `ProcessScan`
    /// inflates the scan area by 28 without clamping (`LightingEngine.cs:120`),
    /// so world x=0 sits at map index 28 (60 with the D3 margin) and the reverse
    /// horizontal sweep (`LightMap.cs:112`) carries the (1, 32) torch into it
    /// (~0.91x its seed); in C# the post-blur value at (0, 32) is therefore NOT
    /// zero. Row 0 still reads zero because the visible top is world y=28.
    #[test]
    fn world_border_seeds_zero_like_the_null_gate() {
        // A 400-row world so the probe rows (0..36) stay out of the hell band
        // (`y > height - 200`, `TileLightScanner.GetTileLight`): a 64-row test
        // world would put every row in the hell band and blur its ambient into
        // the border row.
        let mut w = World::new("t".into(), 64, 400);
        w.world_surface = 0.0;
        // Torch on the left border column and one just inside it.
        set(&mut w, 0, 32, 4);
        set(&mut w, 1, 32, 4);
        let lm = LightMap::compute(&w, 0, 28, 8, 36, &LightParams::default());
        // Seed/mask witness: the same world WITHOUT the border torch must
        // produce the identical blurred map — (0, 32) seeded zero (None mask)
        // and contributed nothing.
        let mut no_border = World::new("t".into(), 64, 400);
        no_border.world_surface = 0.0;
        set(&mut no_border, 1, 32, 4);
        let reference = LightMap::compute(&no_border, 0, 28, 8, 36, &LightParams::default());
        assert_eq!(lm.colors, reference.colors, "border torch must seed zero");
        // The border cell is still lit from the (1, 32) torch through the blur
        // sweep, exactly as in C# (`LightMap.BlurLine` air decay 0.91 —
        // `LightDecayThroughAir`): non-zero and ~0.91 x the interior seed.
        let inner = lm.get(1, 32);
        let border = lm.get(0, 32);
        assert!(
            border[0] > 0.5,
            "border tile is lit by the interior torch via the reverse sweep: {border:?}"
        );
        for c in 0..3 {
            assert!(
                (border[c] - 0.91 * inner[c]).abs() < 1e-3,
                "border channel {c} = 0.91 x interior ({border:?} vs {inner:?})"
            );
        }
        // Row 0 is border too: seeded zero, so far from the torch it stays
        // unlit (the 0.0185 BlurLine cutoff stops the 0.91^59 leak).
        assert_eq!(
            lm.get(60, 0),
            [0.0; 3],
            "border row far from the torch must stay unlit"
        );
    }

    #[test]
    fn parallel_light_is_bit_identical_to_sequential() {
        let mut w = World::new("par".into(), 420, 420);
        w.world_surface = 120.0;
        for y in 1..419 {
            for x in 1..419 {
                let i = w.index(x, y);
                let n = (x * 31 + y * 17).rem_euclid(113);
                if n < 70 {
                    w.tiles[i].kind = [0u16, 1, 2, 4, 30, 51][(n % 6) as usize];
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
                if (x * 7 + y * 11) % 23 == 0 {
                    w.tiles[i].wall = 2;
                }
                if (x * 5 + y * 3) % 211 == 0 {
                    w.tiles[i].liquid = 255;
                    if n % 2 == 0 {
                        w.tiles[i].flags |= FLAG_LIQUID_LAVA;
                    }
                }
            }
        }
        let params = LightParams::default();
        let mut seq = LightMap::new();
        seq.compute_into_with(&w, 20, 20, 400, 400, &params, false);
        let mut par = LightMap::new();
        par.compute_into_with(&w, 20, 20, 400, 400, &params, true);

        assert_eq!((seq.w, seq.h), (par.w, par.h));
        assert_eq!(seq.lit_tiles, par.lit_tiles);
        assert_eq!(seq.colors, par.colors, "parallel light diverged");
    }

    #[test]
    fn lava_glows_and_hell_is_warm() {
        let mut w = World::new("t".into(), 64, 400);
        w.world_surface = 0.0;
        let i = w.index(30, 30);
        w.tiles[i].liquid = 255;
        w.tiles[i].flags |= FLAG_LIQUID_LAVA;
        let lm = LightMap::compute(&w, 24, 24, 38, 38, &LightParams::default());
        let c = lm.get(30, 31);
        assert!(c[0] > 0.3 && c[0] > c[2], "lava light {c:?}");
    }

    /// S1-G-13 consumers (the four `LightTiles` census): `DrawCapture`'s
    /// `for (j = 0; j < 4; j++) Lighting.LightTiles(area)`
    /// (`Main.cs:58332-58337`) walks the modern engine's four-state cycle
    /// exactly once — MinimapUpdate (map off → no-op) → ExportMetrics →
    /// Scan → Blur+Present (`LightingEngine.cs:76-113,237-244`): the four
    /// calls are four DIFFERENT engine states, so one 4-call cycle yields one
    /// scan+blur. "Equivalent" is structural only: the port does one
    /// scan+blur of the same four-sweep shape with a wider scan ring
    /// (AREA_PADDING + CACHE_MARGIN = 60 vs vanilla 28 — a17-lm-01-1).
    ///
    /// c28372: the D2/D3 memo pinned here is a PORT-ONLY optimisation absent
    /// from C# — every C# `Scan` re-runs `TileLightScanner.Update` + `ExportTo`
    /// and every `Blur` re-runs both passes + `_random.NextSeed()`
    /// (`LightingEngine.cs:118-136`, `LightMap.cs:86-91`; no memo exists).
    /// Deliberate deviation recorded in `docs/ANALYSIS.md` "Lighting" item 1
    /// (D2/D3 region) and the D2/D3 cache note after the deviation list.
    #[test]
    fn repeated_compute_into_the_same_rect_is_a_cache_hit() {
        let mut w = World::new("t".into(), 64, 400);
        w.world_surface = 10.0;
        for x in 0..64 {
            for y in 10..14 {
                set(&mut w, x, y, 0);
            }
        }
        set(&mut w, 32, 20, 4); // a torch below ground
        let params = LightParams::default();
        let mut lm = LightMap::new();
        lm.compute_into(&w, 20, 4, 40, 30, &params);
        let colors = lm.colors.clone();
        let generation = lm.generation();
        // The three extra `LightTiles` calls of the C# loop: same rect,
        // same params, same world revision → the D2 key matches and the
        // compute early-returns (`compute_into_impl`'s cache arm).
        for _ in 0..3 {
            lm.compute_into(&w, 20, 4, 40, 30, &params);
        }
        assert_eq!(lm.generation(), generation, "no recompute on a cache hit");
        assert_eq!(lm.colors, colors, "the light is unchanged — one scan+blur");
    }

    /// c28372: witness that the D2/D3 cache key is sensitive to the volatile
    /// per-frame inputs — an identical key is the ONLY cache hit (first call
    /// above); changing `mouse_text_color` or `rng_seed` must force a
    /// recompute (C# has no memo and always rescans/blurs,
    /// `LightingEngine.cs:118-136`). Documented deviation: `docs/ANALYSIS.md`
    /// "Lighting" item 1 (D2/D3 region) and the D2/D3 cache note.
    #[test]
    fn changing_a_volatile_param_forces_a_recompute() {
        let mut w = World::new("t".into(), 64, 400);
        w.world_surface = 10.0;
        set(&mut w, 32, 20, 4);
        let base = LightParams::default();
        let mut lm = LightMap::new();
        lm.compute_into(&w, 20, 4, 40, 30, &base);
        let gen0 = lm.generation();
        lm.compute_into(&w, 20, 4, 40, 30, &base);
        assert_eq!(lm.generation(), gen0, "identical key is the D2 cache hit");
        let mut p = base;
        p.mouse_text_color = p.mouse_text_color.wrapping_add(60);
        lm.compute_into(&w, 20, 4, 40, 30, &p);
        let gen1 = lm.generation();
        assert_eq!(
            gen1,
            gen0.wrapping_add(1),
            "mouse_text_color must force a recompute"
        );
        let mut p = base;
        p.rng_seed = p.rng_seed.wrapping_add(1);
        lm.compute_into(&w, 20, 4, 40, 30, &p);
        assert_eq!(
            lm.generation(),
            gen1.wrapping_add(1),
            "rng_seed must force a recompute"
        );
    }

    /// The M1.5-LIGHT-3 wall: `LightIsBlocked` (`TileLightScanner.cs:154-165`)
    /// treats an `invisibleBlock` tile as blocking only while invisible blocks
    /// are shown; hidden, light passes through — pinned at the mask level, the
    /// exact spot the vanilla branch lives in (`GetTileMask` → `Solid`).
    #[test]
    fn invisible_block_is_transparent_when_hidden() {
        let mut w = World::new("t".into(), 8, 8);
        let i = w.index(4, 4);
        w.tiles[i].kind = 1; // dirt: in TILE_BLOCK_LIGHT
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.set_invisible_block(4, 4, true);
        assert!(
            blur::mask_of(&w.tiles[i], 4, 4, false, &w, true) != blur::Mask::Solid,
            "hidden invisible block must not form the Solid mask"
        );
        assert_eq!(
            blur::mask_of(&w.tiles[i], 4, 4, true, &w, true),
            blur::Mask::Solid,
            "shown invisible block keeps blocking"
        );
        // The visible twin keeps blocking regardless of the flag.
        let j = w.index(5, 4);
        w.tiles[j].kind = 1;
        w.tiles[j].flags |= FLAG_ACTIVE;
        assert_eq!(
            blur::mask_of(&w.tiles[j], 5, 4, false, &w, true),
            blur::Mask::Solid
        );
    }

    /// W4-d66 witness: `GetTileMask` (`TileLightScanner.cs:68`) includes
    /// `!tile.inActive()` — an actuated block is air to the modern blur mask
    /// too, not just the legacy swipes. The old `mask_of` dropped the term.
    #[test]
    fn actuated_block_is_air_to_the_modern_mask() {
        let mut w = World::new("t".into(), 8, 8);
        let i = w.index(4, 4);
        w.tiles[i].kind = 1; // stone: TILE_BLOCK_LIGHT
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert_eq!(
            blur::mask_of(&w.tiles[i], 4, 4, false, &w, true),
            blur::Mask::Solid
        );
        w.tiles[i].flags |= crate::tile::FLAG_INACTIVE;
        assert_ne!(
            blur::mask_of(&w.tiles[i], 4, 4, false, &w, true),
            blur::Mask::Solid,
            "actuated block must not form the Solid mask"
        );
    }

    /// A06-0044: `GetTileMask` → `LightIsBlocked` reads the live
    /// `Main.tileBlockLight[718]` toggled by `UpdateTime` (`Main.cs:66996-67003`):
    /// StarCloud is air to the mask by day and `Solid` at night.
    #[test]
    fn a06_0044_star_cloud_mask_follows_day_time() {
        let mut w = World::new("t".into(), 8, 8);
        let i = w.index(4, 4);
        w.tiles[i].kind = 718;
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert_ne!(
            blur::mask_of(&w.tiles[i], 4, 4, false, &w, true),
            blur::Mask::Solid,
            "day StarCloud must stay air to the mask"
        );
        assert_eq!(
            blur::mask_of(&w.tiles[i], 4, 4, false, &w, false),
            blur::Mask::Solid,
            "night StarCloud must form the Solid mask"
        );
    }

    /// `TileLightScanner.cs:3170`: a hidden invisible sun-blocking tile still
    /// receives the sun seed when the exemption's four neighbours are dry.
    /// Pinned at the seed level (`apply_surface_light`) — the blur would flood
    /// the probe from its neighbours and hide the gate.
    #[test]
    fn hidden_invisible_block_still_receives_sun() {
        let mut w = World::new("t".into(), 8, 64);
        w.world_surface = 30.0;
        // Kind 11 is in `TILE_NO_SUN_LIGHT`; no wall, dry neighbours.
        let i = w.index(4, 20);
        w.tiles[i].kind = 11;
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.set_invisible_block(4, 20, true);
        let mut c = [0.0f32; 3];
        let mut rng = FastRandom::new(0).with_modifier(4, 20);
        tile_light::apply_surface_light(
            &w,
            &w.tiles[i],
            4,
            20,
            &mut rng,
            &LightParams::default(),
            tile_light::InvisibleBits {
                block: true,
                wall: false,
            },
            &mut c,
        );
        assert!(c[0] > 0.5, "hidden invisible block receives sun: {c:?}");

        // The visible twin gets no direct sun (the type is in the no-sun set).
        let mut c2 = [0.0f32; 3];
        let mut rng2 = FastRandom::new(0).with_modifier(4, 20);
        tile_light::apply_surface_light(
            &w,
            &w.tiles[i],
            4,
            20,
            &mut rng2,
            &LightParams::default(),
            tile_light::InvisibleBits::default(),
            &mut c2,
        );
        assert_eq!(c2, [0.0; 3], "visible no-sun tile gets no seed");
    }

    /// `TileLightScanner.cs:3170`: a hidden invisibleWall qualifies for the sun
    /// seed like a light-passing wall; shown, it behaves like a normal wall.
    #[test]
    fn hidden_invisible_wall_admits_sun() {
        let mut w = World::new("t".into(), 8, 64);
        w.world_surface = 30.0;
        let i = w.index(4, 20);
        w.tiles[i].wall = 1; // dirt wall: not in WALL_LIGHT
        let inv_hidden = tile_light::InvisibleBits {
            block: false,
            wall: true,
        };
        let mut c = [0.0f32; 3];
        let mut rng = FastRandom::new(0).with_modifier(4, 20);
        tile_light::apply_surface_light(
            &w,
            &w.tiles[i],
            4,
            20,
            &mut rng,
            &LightParams::default(),
            inv_hidden,
            &mut c,
        );
        assert!(c[0] > 0.5, "hidden invisible wall admits sun: {c:?}");

        // Shown (or not invisible at all), the non-light wall blocks the seed.
        let mut c2 = [0.0f32; 3];
        let mut rng2 = FastRandom::new(0).with_modifier(4, 20);
        let shown_params = LightParams {
            draw_invisible_walls: true,
            ..LightParams::default()
        };
        tile_light::apply_surface_light(
            &w,
            &w.tiles[i],
            4,
            20,
            &mut rng2,
            &shown_params,
            inv_hidden,
            &mut c2,
        );
        assert_eq!(c2, [0.0; 3], "shown invisible wall blocks the seed");
    }

    #[test]
    fn nine_slice_averages_with_neighbours() {
        let mut w = World::new("t".into(), 32, 32);
        w.world_surface = 0.0;
        for y in 0..32 {
            for x in 0..32 {
                let i = w.index(x, y);
                w.tiles[i].wall = 1; // no light
            }
        }
        let i = w.index(10, 10);
        w.tiles[i].kind = 4; // torch seeds a tile-local light
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tiles[i].frame_x = 0;
        w.tiles[i].frame_y = 0;
        let lm = LightMap::compute(&w, 4, 4, 26, 26, &LightParams::default());
        let own = lm.get(10, 10);
        let right = lm.get(11, 10);
        let s = lm.slice9(10, 10);
        // Center slice is the tile itself, right edge sits between the two.
        assert!((s[4][0] - own[0]).abs() < 1e-6, "center {:?}", s[4]);
        assert!(s[5][0] < s[4][0] && s[5][0] > right[0], "right edge {s:?}");
    }

    /// c3070: C# `Present` swaps BOTH the light map and the processed area
    /// (`LightingEngine.cs:138-142`); the legacy engine has no
    /// `_activeProcessedArea`/`ExportToMiniMap` and exports to the map from
    /// `LegacyLighting.TryUpdatingMapWithLight` (`LegacyLighting.cs:371-433`).
    /// Presenting a legacy frame must clear the modern export rect so a stale
    /// `visible_*` from the previous Color-mode compute cannot be read as it.
    #[test]
    fn present_legacy_zeroes_the_visible_export_rect() {
        let mut w = World::new("t".into(), 64, 100);
        w.world_surface = 10.0;
        let mut map = LightMap::compute(&w, 20, 4, 30, 8, &LightParams::default());
        assert_eq!(
            (
                map.visible_x0,
                map.visible_y0,
                map.visible_w,
                map.visible_h
            ),
            (20, 4, 11, 5)
        );
        let generation = map.generation;
        map.present_legacy(5, 6, 12, 10, vec![[0.5; 3]; 120], 7);
        assert_eq!(
            (
                map.visible_x0,
                map.visible_y0,
                map.visible_w,
                map.visible_h
            ),
            (0, 0, 0, 0),
            "legacy presentation must clear the modern export rect"
        );
        assert_eq!((map.x0, map.y0, map.w, map.h), (5, 6, 12, 10));
        assert_eq!(map.colors.len(), 120);
        assert_eq!(map.lit_tiles, 7);
        assert!(map.cache_key.is_none());
        assert_eq!(map.generation, generation.wrapping_add(1));
    }

    /// c3071: `Lighting.GetCornerColors` sums each corner in the order
    /// `(orth1 + diagonal + orth2 + center)` (`Lighting.cs:310`, `:328`, `:346`,
    /// `:364`). For these f32 inputs the old `(center + orth1 + orth2 + diagonal)`
    /// association rounds to `0x3ea59583`, one ULP above the C# order's
    /// `0x3ea59582`.
    #[test]
    fn corner4_sums_each_corner_in_the_csharp_order() {
        let mut lm = LightMap::new();
        lm.x0 = 10;
        lm.y0 = 10;
        lm.w = 3;
        lm.h = 3;
        lm.colors = vec![[0.25; 3]; 9];
        // Center `c` (index 4), up (index 1), left (index 3), up_left (index 0).
        let c = f32::from_bits(0x3dfe_7fa3); // ~0.124266885
        let up = f32::from_bits(0x3edd_a9d3); // ~0.432936281
        let left = f32::from_bits(0x3f0f_e460); // ~0.562078476
        let up_left = f32::from_bits(0x3e32_871e); // ~0.174343556
        lm.colors[4] = [c; 3];
        lm.colors[1] = [up; 3];
        lm.colors[3] = [left; 3];
        lm.colors[0] = [up_left; 3];
        let corners = lm.corner4(11, 11);
        // C# TopLeft (`Lighting.cs:310`): `color2 + color6 + color4 + color`
        // = up + up_left + left + center, averaged by 0.25 here.
        let expected = (up + up_left + left + c) * 0.25;
        assert_eq!(expected.to_bits(), 0x3ea5_9582);
        assert_eq!(
            corners[0][0].to_bits(),
            expected.to_bits(),
            "TopLeft must add up + up_left + left + center in C# order"
        );
    }

    /// D2/D3 (c28372): panning within `CACHE_MARGIN` reuses the previous map.
    /// This memo is a PORT-ONLY optimisation absent from C# (`LightingEngine.cs:
    /// 118-136` rescans and blurs on every frame, no cache; deliberate deviation
    /// recorded in `docs/ANALYSIS.md` "Lighting" item 1, D2/D3 region). The
    /// cached visible values must still equal a fresh computation.
    #[test]
    fn panning_within_the_margin_reuses_the_cache() {
        let mut w = World::new("t".into(), 256, 256);
        for x in 0..256 {
            for y in 140..200 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            }
        }
        let torch = w.index(120, 138);
        w.tiles[torch].kind = 4;
        w.tiles[torch].flags |= crate::tile::FLAG_ACTIVE;
        let params = LightParams {
            sky: [0.7; 3],
            ..Default::default()
        };
        let mut map = LightMap::new();
        map.compute_into(&w, 80, 110, 160, 170, &params);
        let rect = (map.x0, map.y0, map.w, map.h);
        map.compute_into(&w, 84, 110, 164, 170, &params);
        assert_eq!(
            (map.x0, map.y0, map.w, map.h),
            rect,
            "a small pan must reuse the cached map"
        );
        // The visible area keeps the same values as a fresh computation.
        let fresh = LightMap::compute(&w, 84, 110, 164, 170, &params);
        for y in 110..=170 {
            for x in 84..=164 {
                assert_eq!(map.get(x, y), fresh.get(x, y), "light changed at {x},{y}");
            }
        }
    }

    #[test]
    fn light_engine_seam_matches_the_map() {
        let mut w = World::new("t".into(), 64, 400);
        w.world_surface = 10.0;
        let params = LightParams::default();
        let direct = LightMap::compute(&w, 20, 4, 30, 8, &params);
        let mut engine: Box<dyn LightEngine> = Box::new(LightMap::new());
        engine.compute(&w, 20, 4, 30, 8, &params);
        assert_eq!(
            engine.get_area(),
            (direct.x0, direct.y0, direct.w, direct.h)
        );
        assert!(engine.get_color(25, 6)[0] > 0.95, "seam should serve light");
        assert_eq!(engine.get_color(25, 6), direct.get(25, 6));
        // Outside the processed area the seam reports darkness, like `GetColor`.
        assert_eq!(engine.get_color(25, 300), [0.0; 3]);
    }

    #[test]
    fn water_jitter_uses_fastrandom_with_modifier_next_98_100() {
        // `LightMap.cs:223`: `(float)_random.WithModifier((ulong)i).Next(98, 100) / 100f` (S1-A-6).
        //
        // `(i, seed after WithModifier(i), seed after Next(98,100), Next result, jitter)`,
        // computed independently from the C# `FastRandom` (`FastRandom.cs:27-30`,
        // `:42-51`, `:63-83`) for the `FastRandom(0)` stream:
        //   WithModifier(i) = new FastRandom(NextSeed(i) ^ 0)
        //   Next(98, 100)   = Next(2) + 98, and since 2 is a power of two that is
        //                     ((2L * (seed >> 17)) >> 31) + 98
        // The literal columns are NOT derived from `with_modifier_u64`/`next_range`,
        // so a shared bug in those helpers cannot make this witness pass.
        let cases: [(usize, u64, u64, i32, f32); 8] = [
            (0, 11, 277363943098, 98, 0.98),
            (1, 25_214_903_928, 206_026_503_483_683, 99, 0.99),
            (2, 50_429_807_845, 130_300_666_313_612, 98, 0.98),
            (17, 428_653_366_600, 120_313_015_605_171, 98, 0.98),
            (255, 6_429_800_498_846, 111_962_278_610_257, 98, 0.98),
            (1024, 25_820_061_611_019, 144_113_673_931_450, 99, 0.99),
            (65535, 245_083_844_647_326, 274_327_785_626_705, 99, 0.99),
            (1_000_000, 163_630_989_751_627, 220_516_690_858_746, 99, 0.99),
        ];
        let rng = FastRandom::new(0);
        for (i, seed_after_modifier, seed_after_next, next_result, expected) in cases {
            let mut modified = rng.with_modifier_u64(i as u64);
            assert_eq!(
                modified.seed, seed_after_modifier,
                "WithModifier({i}) seed after modifier"
            );
            let drawn = modified.next_range(98, 100);
            assert_eq!(
                modified.seed, seed_after_next,
                "Next(98,100) seed after the 31-bit draw for {i}"
            );
            assert_eq!(drawn, next_result, "Next(98,100) for index {i}");
            let j = blur::water_jitter(&rng, i);
            assert_eq!(j, expected, "water_jitter({i})");
        }
        // Must differ from the pre-S1-A-6 hash range (0.985..0.999 in 0.001 steps).
        assert_ne!(
            blur::water_jitter(&rng, 0),
            0.985 + (((0u32).wrapping_mul(2_654_435_761) % 15) as f32) * 0.001
        );
    }

    #[test]
    fn blur_advances_the_map_rng_once_per_blur() {
        // `LightMap.Blur` (`LightMap.cs:86-91`): two passes, then `_random.NextSeed()` once.
        let mut map = LightMap::new();
        let before = map.blur_rng.seed;
        map.w = 4;
        map.h = 4;
        map.colors = vec![[0.0; 3]; 16];
        map.mask = vec![blur::Mask::Air; 16];
        blur::blur(&mut map, &LightParams::default(), false);
        assert_ne!(map.blur_rng.seed, before, "Blur must advance NextSeed once");
        let once = map.blur_rng.seed;
        let mut expected = FastRandom::new(0);
        expected.next_seed_in_place();
        assert_eq!(once, expected.seed, "Blur must advance the seed exactly once");
    }

    /// W4-d66 re-census witness: `ApplyLiquidLight`'s shimmer arm keeps the
    /// SECOND `(270 - mouseTextColor) / 125f` division
    /// (`TileLightScanner.cs:138`) — folding it into `delta * (900/125)` is
    /// one f32 ULP off at mouseTextColor 192 (Y: 0.33100000 vs 0.33099997).
    /// The lava arm's compare-against-base / store-scaled quirk (`:116-128`)
    /// is pinned alongside.
    #[test]
    fn liquid_seeds_keep_the_second_division_and_scaled_stores() {
        let mut p = LightParams::default();
        p.mouse_text_color = 192;
        let mut t = Tile::default();
        t.liquid = 255;
        t.set_liquid_kind(LiquidKind::Shimmer);
        let mut c = [0.0f32; 3];
        liquid_light(&t, &mut c, &p);
        let n2 = 0.7f32 + (270.0 - 192.0) / 900.0;
        let n3 = 0.7f32 + (270.0 - 192.0) / 125.0;
        assert_eq!(c[0].to_bits(), (n2 * 0.6).to_bits());
        assert_eq!(c[1].to_bits(), (n3 * 0.25).to_bits());
        assert_eq!(c[2].to_bits(), (n2 * 0.9).to_bits());
        // The folded form is a distinct f32 — this is the discriminating pin.
        let delta = (270.0f32 - 192.0) / 900.0;
        let folded = (0.7f32 + delta * (900.0f32 / 125.0)) * 0.25;
        assert_ne!(c[1].to_bits(), folded.to_bits());
        // Lava: every channel compares against the UNSCALED base n, then
        // stores the scaled value (`:117-127`).
        t.set_liquid_kind(LiquidKind::Lava);
        let mut c = [0.0f32; 3];
        liquid_light(&t, &mut c, &p);
        let n = 0.55f32 + (270.0 - 192.0) / 900.0;
        assert_eq!(c, [n, n * 0.6, n * 0.2]);
        // The quirk cuts both ways: a green BETWEEN n*0.6 and n still passes
        // the `< num` test and is LOWERED to n*0.6 (`:121-123` compares the
        // unscaled base, stores the scaled value).
        let mut c = [0.0f32, n * 0.8, 0.0];
        liquid_light(&t, &mut c, &p);
        assert_eq!(c[1].to_bits(), (n * 0.6).to_bits(), "green below n is lowered");
        // Only a green already at/above the unscaled base survives.
        let mut c = [0.0f32, n, 0.0];
        liquid_light(&t, &mut c, &p);
        assert_eq!(c[1], n, "green at the base must survive");
    }

    /// A06-0090 — `LightingEngine.Rebuild` (`LightingEngine.cs:240-247`) via
    /// `Lighting.Initialize` (`Lighting.cs:89-98`): the processed area becomes
    /// `Rectangle.Empty`, the 4-state cycle restarts at `MinimapUpdate` (0),
    /// both water-decay slots and the pinned blur RNG return to a fresh
    /// `LightMap()` and the cache is invalidated (`get` reads zero, generation
    /// advances so downstream caches never serve the old colours).
    #[test]
    fn a06_0090_rebuild_resets_engine_state_area_and_water_decay() {
        let mut w = World::new("t".into(), 64, 400);
        w.world_surface = 10.0;
        let mut map = LightMap::new();
        map.compute_into(
            &w,
            20,
            4,
            30,
            8,
            &LightParams {
                water_style: 2,
                ..Default::default()
            },
        );
        assert!(map.get(25, 6)[0] > 0.9, "sky lit before the rebuild");
        assert_ne!(map.water_decay[0], DEFAULT_WATER_DECAY);
        map.engine_state = 3;
        let gen_before = map.generation();
        map.rebuild();
        assert_eq!(map.engine_state, 0, "state restarts at MinimapUpdate");
        assert_eq!((map.x0, map.y0, map.w, map.h), (0, 0, 0, 0));
        assert_eq!(
            (map.visible_x0, map.visible_y0, map.visible_w, map.visible_h),
            (0, 0, 0, 0)
        );
        assert_eq!(map.get(25, 6), [0.0; 3], "GetColor returns 0 outside Empty");
        assert_eq!(map.water_decay, [DEFAULT_WATER_DECAY; 2]);
        assert_eq!(map.water_decay_parity, 0);
        assert_eq!(map.blur_rng.seed, FastRandom::new(0).seed);
        assert_eq!(map.generation(), gen_before.wrapping_add(1));
    }

    /// A06-0091 — `LightingEngine.cs:99-107,118-136`: the Scan call seeds the
    /// working map with its own frame's statics and `GetAreaToLight` area
    /// (`ProcessScan`), and the Blur call one `LightTiles` later only supplies
    /// `UpdateLightDecay`'s waterStyle/buff fields and blurs that seeded map.
    /// The fused Rust compute must therefore take the seed fields + area from
    /// the Scan snapshot, not from the Blur frame's params.
    #[test]
    fn a06_0091_blur_uses_scan_snapshot_seed_fields_and_area() {
        let mut w = World::new("t".into(), 64, 400);
        w.world_surface = 10.0;
        let scan = LightParams {
            sky: [1.0; 3],
            mouse_text_color: 255,
            ..Default::default()
        };
        let blur_frame = LightParams {
            sky: [0.0; 3],
            mouse_text_color: 190,
            water_style: 2,
            ..Default::default()
        };
        let mut map = LightMap::new();
        map.set_scan_snapshot(ScanSnapshot {
            params: scan,
            x0: 20,
            y0: 4,
            x1: 30,
            y1: 8,
        });
        // The Blur frame asks for a different view and a black sky.
        map.compute_into(&w, 24, 6, 34, 10, &blur_frame);
        let c = map.get(25, 6);
        assert!(c[0] > 0.9, "the Scan-frame sky must seed the map, got {c:?}");
        assert_eq!(
            (map.visible_x0, map.visible_y0, map.visible_w, map.visible_h),
            (20, 4, 11, 5),
            "the presented area is the Scan call's area"
        );
        // The blur-time water decay still comes from the Blur call's params
        // (`UpdateLightDecay`, `LightingEngine.cs:150-185`).
        assert_eq!(map.water_decay[0], [0.94 * 0.91, 0.85 * 0.91, 1.01 * 0.91]);
        // Without a Scan snapshot the same params seed a black-sky map.
        let dark = LightMap::compute(&w, 24, 6, 34, 10, &blur_frame);
        assert_eq!(dark.get(25, 6), [0.0; 3], "the Blur frame's own sky is black");
    }

    // ---- AUDIT-5 fix7: C0641 revision cache key / C0643 single extras probe ----

    /// C0641: the light cache key follows `world.revision`, which every
    /// extras setter bumps (`World::set_extras_at`) — no per-compute walk over
    /// `world.extras`, yet an extras edit still invalidates the cache.
    #[test]
    fn a5_c0641_light_cache_key_tracks_world_revision() {
        let mut w = World::new("t".into(), 64, 100);
        w.world_surface = 10.0;
        let params = LightParams::default();
        let mut map = LightMap::new();
        map.compute_into(&w, 20, 4, 30, 8, &params);
        let gen1 = map.generation;
        map.compute_into(&w, 20, 4, 30, 8, &params);
        assert_eq!(map.generation, gen1, "same params + same revision is a cache hit");
        w.set_wall_paint(25, 6, 4);
        map.compute_into(&w, 20, 4, 30, 8, &params);
        assert_eq!(
            map.generation,
            gen1.wrapping_add(1),
            "extras edit bumps world.revision and invalidates the cache"
        );
        let key = map.cache_key;
        assert!(key.is_some());
        map.compute_into(&w, 20, 4, 30, 8, &params);
        assert_eq!(map.cache_key, key);
        assert_eq!(map.generation, gen1.wrapping_add(1));
    }

    /// C0643: one extras byte decodes to the same Echo/wall-paint bits the
    /// `World` accessors expose, and the seeded mask helper agrees with
    /// `blur::mask_of` for hidden/shown invisible blocks.
    #[test]
    fn a5_c0643_extras_byte_decode_and_mask_parity() {
        let mut w = World::new("t".into(), 16, 16);
        let i = w.index(4, 4);
        for byte in [0u8, 0x1f, 0x20, 0x40, 0x60, 0x85, 0xff] {
            w.set_extras_at(i, byte);
            let (inv, paint) = decode_extras(byte);
            assert_eq!(inv.block, w.invisible_block(4, 4), "block bit {byte:#x}");
            assert_eq!(inv.wall, w.invisible_wall(4, 4), "wall bit {byte:#x}");
            assert_eq!(paint, w.wall_paint(4, 4), "wall paint {byte:#x}");
        }
        w.set_extras_at(i, 0);
        w.tiles[i] = Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        for (hidden, draw) in [(false, false), (false, true), (true, false), (true, true)] {
            w.set_invisible_block(4, 4, hidden);
            let t = w.tiles[i];
            let (inv, _) = decode_extras(w.extras_at(i));
            assert_eq!(
                mask_of_with_invisible(&t, inv.block, draw, true),
                blur::mask_of(&t, 4, 4, draw, &w, true),
                "hidden={hidden} draw={draw}"
            );
        }
    }
}
