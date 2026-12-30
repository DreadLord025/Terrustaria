//! `Terraria.WaterfallManager` port: finding, animating and drawing waterfalls.
//!
//! The manager keeps the same 30-frame rescan cadence, the same 8.5 Hz / 20 Hz
//! frame counters and the same per-step geometry walk as the original. The app
//! turns the returned [`WaterfallDraw`] records into sprites; lighting, the
//! shimmer vertex-colour path and dust sparkles are applied there.
//!
//! The `DrawWaterfall` geometry walk lives in [`draw`].

mod draw;

use self::draw::solid_tile;
use crate::lighting::{DynamicLight, LightMap, LightStyle};
use crate::tile::{LiquidKind, Tile};
use crate::UnifiedRandom;
use crate::world::World;
use crate::particles::{DustPool, SpawnCtx};

/// `WaterfallManager.maxTypes`: `Images/Waterfall_0..27`.
pub const MAX_TYPES: usize = 28;

/// `WaterfallManager.maxWaterfallCountDefault`.
const MAX_WATERFALL_COUNT_DEFAULT: usize = 1000;

#[derive(Clone, Copy, Default, Debug)]
struct Waterfall {
    x: i32,
    y: i32,
    kind: i32,
    stop_at_step: i32,
}

/// `WaterfallManager`'s own pass-local layers (`WaterfallManager.cs:70-72`):
/// its `Begin`/`End` is a separate `TileBatch` pass, so these restart at 0.
/// The batch sorts by `(LayerStack, Texture)` (`TileBatch.cs:49`, `:675`), so
/// EVERY `Layer_Rain` quad composites under EVERY `Layer_Waterfall` quad.
pub const WATERFALL_LAYER_RAIN: u8 = 0;
pub const WATERFALL_LAYER_FALLS: u8 = 1;

/// One textured waterfall quad, in world pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterfallDraw {
    /// `Main.tileBatch`'s pass-local layer: [`WATERFALL_LAYER_RAIN`] for the
    /// type-11/22/26 rain arms (`SetLayer(Layer_Rain, 0)`,
    /// `WaterfallManager.cs:457`) and [`WATERFALL_LAYER_FALLS`] for every
    /// geometry-walk quad (`:734`). The consumer composites 0 before 1.
    pub layer: u8,
    /// `Images/Waterfall_{texture}` index.
    pub texture: u8,
    /// Top-left position in world pixels.
    pub pos: [f32; 2],
    /// Source rectangle inside the 512x40 / 144x18 sheet.
    pub source: [i32; 4],
    /// `SpriteEffects.FlipHorizontally`.
    pub flip: bool,
    /// Premultiplied-by-opacity tint, matching `Color * alpha`. The shimmer
    /// fall (type 25) DISCARDS it: `WaterfallManager.DrawWaterfall(int, ...)`
    /// (`WaterfallManager.cs:972-980`) replaces the colour with the
    /// `SetShimmerVertexColors` base/sparkle pair — the consumer rebuilds it
    /// from [`Self::cell`] + [`Self::opacity`].
    pub color: [f32; 4],
    /// The walked cell `(num13, num14)` the `DrawWaterfall` overload receives
    /// (`WaterfallManager.cs:969`): the shimmer vertex colours sample
    /// `GetCornerColors(x, y)` and the per-corner wave functions here.
    pub cell: [i32; 2],
    /// The overload's `opacity` argument — `GetAlpha`'s result, NOT the
    /// stylized tint. `SetShimmerVertexColors` / `_Sparkle` scale the base and
    /// sparkle colours by it (`WaterfallManager.cs:975`/`:978`).
    pub opacity: f32,
}

/// A `WaterfallManager.TrySparkling` spawn: the `Dust.NewDust` position in world
/// pixels (`x*16 - direction*7, y*16 + 6`, `WaterfallManager.cs:1061`). The dust
/// has zero velocity and `DustID.Sparkle`'s frame 43. `frame_y` is the
/// `Dust.NewDust` row (`10 * Next(3)`, `Dust.cs:182`) and `scale` the initial
/// `Dust.scale` (`(1 + Next(-20,21)*0.01) * 0.5`, `Dust.cs:197-198`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SparkleSpawn {
    pub x: f32,
    pub y: f32,
    pub frame_y: u8,
    pub scale: f32,
}

/// One `Main.ambient*fallX/Y/Strength` triple `DrawWaterfall` leaves behind —
/// the water-style scan (`WaterfallManager.cs:328-332` init, `:709-732`
/// accumulation, `:962-964` store) or the lavafall scan (`:333-337` init,
/// `:685-708` accumulation, `:965-967` store): the summed near-screen strength
/// of the contributing falls and the nearest segment's cell-centre world pixel
/// (`x*16+8` / `y*16+8`). `x`/`y` stay `-1` when no contributing fall was
/// visited (honey falls contribute to neither scan); `Main.cs:2383-2399`
/// field initializers reset both triples on world load.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmbientScan {
    pub x: f32,
    pub y: f32,
    pub strength: f32,
}

impl Default for AmbientScan {
    fn default() -> Self {
        Self {
            x: -1.0,
            y: -1.0,
            strength: 0.0,
        }
    }
}

/// `Main.screenPosition` / `screenWidth` / `screenHeight` in pixels, the inputs
/// of the two ambience distance scans (`WaterfallManager.cs:687-691` /
/// `:710-714`) and the rain-arm view cull (`:381`).
#[derive(Clone, Copy, Debug)]
pub struct ScreenInfo {
    /// `Main.screenPosition`: the view's top-left corner.
    pub position: [f32; 2],
    pub width: f32,
    pub height: f32,
}

impl ScreenInfo {
    /// `Main.screenPosition + (screenWidth/2, screenHeight/2)` — the scan's
    /// distance origin (`WaterfallManager.cs:687-688`). `Main.screenWidth` is
    /// an `int`, so the halving truncates before the float add.
    pub(super) fn centre(&self) -> [f32; 2] {
        [
            self.position[0] + (self.width as i32 / 2) as f32,
            self.position[1] + (self.height as i32 / 2) as f32,
        ]
    }
}

/// `WaterfallManager`.
pub struct WaterfallManager {
    waterfalls: Vec<Waterfall>,
    quality_max: usize,
    current_max: usize,
    waterfall_dist: i32,
    /// `WaterfallManager.maxWaterfallCount` (`WaterfallManager.cs:81-85`):
    /// `preferences.Get("WaterfallDrawLimit", 1000)`. The setting UI is not
    /// ported, so it stays at the vanilla default; the field keeps the
    /// formula structural for a future settings seam.
    max_waterfall_count: usize,
    /// `Main.gfxQuality` (`WaterfallManager.cs:116-117`/`:952`), fed live by
    /// the app's `gfx_quality` pass (E6-11). 1.0 = the full distance/count.
    gfx_quality: f32,
    find_waterfall_count: i32,
    /// The `Main.ambientWaterfallX/Y/Strength` static triple. `Draw` never
    /// resets it (`WaterfallManager.cs:1165-1221` only re-arms each fall and
    /// clears `Main.drewLava`); the stores happen inside each `DrawWaterfall`
    /// call (`:962-967`), so a frame with **no** active pass keeps the previous
    /// frame's last-pass values. Seeded with the `Main.cs:2383-2399` field
    /// initializers (`AmbientScan::default()`) because the port's manager is per-world.
    water_ambient: AmbientScan,
    /// `Main.ambientLavafallX/Y/Strength`, same lifetime as [`Self::water_ambient`].
    lava_ambient: AmbientScan,
    /// Bumped when a rescan changes the list, for the G6 world-range cache.
    list_revision: u64,

    w_fall_fr_counter: i32,
    regular_frame: i32,
    w_fall_fr_counter2: i32,
    slow_frame: i32,
    rain_frame_counter: i32,
    rain_frame_foreground: i32,
    rain_frame_background: i32,
    lava_rain_frame_counter: i32,
    lava_rain_frame_foreground: i32,
    lava_rain_frame_background: i32,
    snow_frame_counter: i32,
    snow_frame_foreground: i32,

    /// `Main.DiscoR/G/B` (`Main.cs:1042-1045`) for the disco waterfall (tile
    /// 160). The cycle itself is `Main.DoUpdate_AnimateDiscoRGB`
    /// (`Main.cs:19871-19928`), owned by the app's shared disco state
    /// (`world_sim::clock::advance_disco`); the manager only READS the
    /// statics — `StylizeColor` case 2 (`WaterfallManager.cs:1011-1014`) and
    /// `AddLight` case 2 (`:1091-1096`) — so the app feeds them through
    /// [`Self::set_disco_rgb`] before every `draw`, exactly like the
    /// `set_show_invisible` latch. (W4-g75 final sweep `d118f7ba`, folded.)
    disco_r: i32,
    disco_g: i32,
    disco_b: i32,

    /// `TrySparkling` spawns accumulated by the last `draw` — the caller drains
    /// them into its dust particles after the frame.
    pending_sparkles: Vec<SparkleSpawn>,
    /// The `WaterfallDraw` quads of the last `draw`. The walk runs once per
    /// frame in the fixed pre-draw phase (deterministically, whether or not the
    /// G6 world range rebuilds); the tile pass consumes the buffered quads.
    pending_quads: Vec<WaterfallDraw>,
    /// Reusable collection buffer for the `AddLight` rows of a `draw` pass
    /// (C1102): the rows are collected here (clear + push) and the caller gets
    /// a copy, so the allocation survives across frames much like the C#'s
    /// static `Main.tileBatch`/light lists.
    pending_lights: Vec<DynamicLight>,

    /// `WaterfallManager._shouldShowInvisibleBlocksAndWalls` (`:74`): the
    /// static latch `Draw()` refreshes per frame (`:1167`) and `GetAlpha`
    /// reads (`:1039`). False until the app latches it.
    show_invisible_blocks_and_walls: bool,
}

impl Default for WaterfallManager {
    fn default() -> Self {
        Self::new()
    }
}

impl WaterfallManager {
    pub fn new() -> Self {
        Self {
            waterfalls: vec![Waterfall::default(); MAX_WATERFALL_COUNT_DEFAULT],
            quality_max: MAX_WATERFALL_COUNT_DEFAULT,
            current_max: 0,
            waterfall_dist: (75.0 * 1.0) as i32 + 25,
            max_waterfall_count: MAX_WATERFALL_COUNT_DEFAULT,
            gfx_quality: 1.0,
            // `WaterfallManager.findWaterfallCount` starts at 0 (implicit field
            // default); `FindWaterfalls` increments before testing `< 30`
            // (`WaterfallManager.cs:109-114`), so the scan runs on the 30th
            // call. The C# manager is constructed once at game start
            // (`Main.cs:6468`); one per world here, so a fresh world keeps the
            // vanilla 0-29-frame delay before its first scan.
            find_waterfall_count: 0,
            // `Main.ambient*fall*` start at the `Main.cs:2383-2399` field
            // initializers; a no-active-pass frame keeps the previous frame's values.
            water_ambient: AmbientScan::default(),
            lava_ambient: AmbientScan::default(),
            list_revision: 0,
            w_fall_fr_counter: 0,
            regular_frame: 0,
            w_fall_fr_counter2: 0,
            slow_frame: 0,
            rain_frame_counter: 0,
            rain_frame_foreground: 0,
            rain_frame_background: 0,
            lava_rain_frame_counter: 0,
            lava_rain_frame_foreground: 0,
            lava_rain_frame_background: 0,
            snow_frame_counter: 0,
            snow_frame_foreground: 0,
            // `Main.Initialize` (`Main.cs:66780`): `DiscoR = 255`, G/B 0.
            // The app's shared cycle feeds the live values via `set_disco_rgb`.
            disco_r: 255,
            disco_g: 0,
            disco_b: 0,
            pending_sparkles: Vec::new(),
            pending_quads: Vec::new(),
            pending_lights: Vec::new(),
            show_invisible_blocks_and_walls: false,
        }
    }

    pub fn count(&self) -> usize {
        self.current_max
    }

    /// `Main.DiscoR/G/B`: the rainbow cycle, shared with the lighting scanner
    /// (disco torches, gemspark, painted lamps) so both read the same phase.
    pub fn disco_rgb(&self) -> [u8; 3] {
        [
            self.disco_r.clamp(0, 255) as u8,
            self.disco_g.clamp(0, 255) as u8,
            self.disco_b.clamp(0, 255) as u8,
        ]
    }

    /// Feed the shared `Main.DiscoR/G/B` statics the disco fall reads
    /// (`StylizeColor` case 2, `WaterfallManager.cs:1011-1014`; `AddLight`
    /// case 2, `:1091-1096`). The C# manager has NO cycle of its own —
    /// `Main.DoUpdate_AnimateDiscoRGB` (`Main.cs:19871-19928`) steps the
    /// statics once per update; the app owns that cycle
    /// (`world_sim::clock::advance_disco`) and latches the values here
    /// before every `draw`, the `set_show_invisible` pattern.
    /// (W4-g75 final sweep `d118f7ba`, folded.)
    pub fn set_disco_rgb(&mut self, disco: [u8; 3]) {
        self.disco_r = disco[0] as i32;
        self.disco_g = disco[1] as i32;
        self.disco_b = disco[2] as i32;
    }

    /// `WaterfallManager.CheckForWaterfall`.
    pub fn check_for_waterfall(&self, x: i32, y: i32) -> bool {
        self.waterfalls[..self.current_max]
            .iter()
            .any(|w| w.x == x && w.y == y)
    }

    /// Cache key for the animated quads. Zero when no waterfall is visible, so a
    /// quiet world does not invalidate the G6 range on every animation frame.
    pub fn anim_key(&self) -> u64 {
        if self.current_max == 0 {
            return 0;
        }
        (self.regular_frame as u64)
            | (self.slow_frame as u64) << 4
            | (self.rain_frame_foreground as u64) << 8
            | (self.rain_frame_background as u64) << 12
            | (self.lava_rain_frame_foreground as u64) << 16
            | (self.lava_rain_frame_background as u64) << 20
            | (self.snow_frame_foreground as u64) << 24
            | self.list_revision << 32
    }

    /// `WaterfallManager.UpdateFrame` (`WaterfallManager.cs:257-323`) — advances
    /// once per 60 Hz tick. The disco cycle is NOT here: the C# manager has no
    /// `DiscoR/G/B` state, `Main.DoUpdate_AnimateDiscoRGB` (`Main.cs:19871-19928`)
    /// steps the shared statics and the app latches them via `set_disco_rgb`.
    /// `Main.mouseTextColor` (the light flicker) lives in `crate::lighting`.
    pub fn update_tick(&mut self) {
        self.w_fall_fr_counter += 1;
        if self.w_fall_fr_counter > 2 {
            self.w_fall_fr_counter = 0;
            self.regular_frame += 1;
            if self.regular_frame > 15 {
                self.regular_frame = 0;
            }
        }

        self.w_fall_fr_counter2 += 1;
        if self.w_fall_fr_counter2 > 6 {
            self.w_fall_fr_counter2 = 0;
            self.slow_frame += 1;
            if self.slow_frame > 15 {
                self.slow_frame = 0;
            }
        }

        self.rain_frame_counter += 1;
        if self.rain_frame_counter > 0 {
            self.rain_frame_foreground += 1;
            if self.rain_frame_foreground > 7 {
                self.rain_frame_foreground -= 8;
            }
            if self.rain_frame_counter > 2 {
                self.rain_frame_counter = 0;
                self.rain_frame_background -= 1;
                if self.rain_frame_background < 0 {
                    self.rain_frame_background = 7;
                }
            }
        }

        self.lava_rain_frame_counter += 1;
        if self.lava_rain_frame_counter == 1 || self.lava_rain_frame_counter == 3 {
            self.lava_rain_frame_foreground += 1;
            if self.lava_rain_frame_foreground > 7 {
                self.lava_rain_frame_foreground -= 8;
            }
        } else if self.lava_rain_frame_counter > 3 {
            self.lava_rain_frame_counter = 0;
            self.lava_rain_frame_background -= 1;
            if self.lava_rain_frame_background < 0 {
                self.lava_rain_frame_background = 7;
            }
        }

        self.snow_frame_counter += 1;
        if self.snow_frame_counter > 3 {
            self.snow_frame_counter = 0;
            self.snow_frame_foreground += 1;
            if self.snow_frame_foreground > 7 {
                self.snow_frame_foreground = 0;
            }
        }
    }

    /// `WaterfallManager.FindWaterfalls`' view-rectangle head
    /// (`WaterfallManager.cs:119-122`): the four `(int)` casts TRUNCATE toward
    /// zero (C# `(int)` on a float, not a floor), and the `-1`/`+2` margins are
    /// applied by [`Self::find_waterfalls`] itself — this returns the raw
    /// `[num+1, num3+1, num2-2, num4-2]` so the existing scan keeps its
    /// verbatim `view[0]-1-dist` / `view[2]+2+dist` / `view[3]+2+20` shape.
    /// `position` is the raw unscaled `Main.screenPosition` (world pixels),
    /// `width`/`height` the raw `Main.screenWidth`/`Height`.
    pub fn scan_view(position: [f32; 2], width: f32, height: f32) -> [i32; 4] {
        [
            (position[0] / 16.0) as i32,
            (position[1] / 16.0) as i32,
            ((position[0] + width) / 16.0) as i32,
            ((position[1] + height) / 16.0) as i32,
        ]
    }

    /// `WaterfallManager.FindWaterfalls`.
    ///
    /// `view` is [`Self::scan_view`]'s truncating tile rectangle
    /// `[x0, y0, x1, y1]`; the `-1`/`+2` margins and the `waterfallDist`/`+20`
    /// pads (`WaterfallManager.cs:123-126`) are applied here verbatim.
    /// `forced` is the call-site flag: `Main.instantBGTransitionCounter == 10`
    /// at the draw-time call (`Main.cs:63543-63545`) or the capture-time `true`
    /// (`Main.cs:58581`).
    pub fn find_waterfalls(&mut self, world: &World, view: [i32; 4], forced: bool) {
        self.find_waterfall_count += 1;
        if self.find_waterfall_count < 30 && !forced {
            return;
        }
        self.find_waterfall_count = 0;

        self.waterfall_dist = (75.0 * self.gfx_quality) as i32 + 25;
        self.quality_max = (self.max_waterfall_count as f32 * self.gfx_quality) as usize;
        let mut current = 0usize;
        let mut next: Vec<Waterfall> = Vec::with_capacity(self.quality_max.min(64));

        let mut x0 = view[0] - 1 - self.waterfall_dist;
        let mut x1 = view[2] + 2 + self.waterfall_dist;
        let mut y0 = view[1] - 1 - self.waterfall_dist;
        let mut y1 = view[3] + 2 + 20;
        if x0 <= 0 {
            x0 = 1;
        }
        if x1 >= world.width {
            x1 = world.width - 1;
        }
        if y0 <= 0 {
            y0 = 1;
        }
        if y1 >= world.height {
            y1 = world.height - 1;
        }

        for i in x0..x1 {
            for j in y0..y1 {
                let Some(tile) = world.tile(i, j) else {
                    continue;
                };
                if !tile.active() {
                    continue;
                }
                if tile.half_brick() {
                    let above = world.tile(i, j - 1).copied().unwrap_or_default();
                    if above.liquid < 16 || solid_tile(&above) {
                        let left = world.tile(i - 1, j).copied().unwrap_or_default();
                        let right = world.tile(i + 1, j).copied().unwrap_or_default();
                        if (left.liquid > 160 || right.liquid > 160)
                            && ((left.liquid == 0 && !solid_tile(&left) && left.slope() == 0)
                                || (right.liquid == 0 && !solid_tile(&right) && right.slope() == 0))
                            && current < self.quality_max
                        {
                            let mut kind = 0;
                            if any_liquid_kind(LiquidKind::Lava, &[&above, &left, &right]) {
                                kind = 1;
                            } else if any_liquid_kind(LiquidKind::Honey, &[&above, &left, &right]) {
                                kind = 14;
                            } else if any_liquid_kind(LiquidKind::Shimmer, &[&above, &left, &right])
                            {
                                kind = 25;
                            }
                            push_waterfall(&mut next, i, j, kind);
                            current += 1;
                        }
                    }
                }
                if tile.kind == 196 {
                    let below = world.tile(i, j + 1).copied().unwrap_or_default();
                    if !solid_tile(&below)
                        && below.liquid == 0
                        && below.slope() == 0
                        && current < self.quality_max
                    {
                        push_waterfall(&mut next, i, j + 1, 11);
                        current += 1;
                    }
                }
                if tile.kind == 460 {
                    let below = world.tile(i, j + 1).copied().unwrap_or_default();
                    if !solid_tile(&below)
                        && below.liquid == 0
                        && below.slope() == 0
                        && current < self.quality_max
                    {
                        push_waterfall(&mut next, i, j + 1, 22);
                        current += 1;
                    }
                }
                if tile.kind == 717 {
                    let below = world.tile(i, j + 1).copied().unwrap_or_default();
                    if !solid_tile(&below)
                        && below.liquid == 0
                        && below.slope() == 0
                        && current < self.quality_max
                    {
                        push_waterfall(&mut next, i, j + 1, 26);
                        current += 1;
                    }
                }
            }
        }

        // Preserve the original scan order and only invalidate the world range
        // when the visible set actually changed.
        let changed = current != self.current_max
            || self.waterfalls[..current]
                .iter()
                .zip(next.iter())
                .any(|(a, b)| a.x != b.x || a.y != b.y || a.kind != b.kind);
        self.waterfalls[..current].copy_from_slice(&next[..current]);
        self.current_max = current;
        if changed {
            self.list_revision = self.list_revision.wrapping_add(1);
        }
    }

    /// `WaterfallManager.Draw`'s head latch (`WaterfallManager.cs:1167`):
    /// `_shouldShowInvisibleBlocksAndWalls = Main.ShouldShowInvisibleBlocksAndWalls()`
    /// — read by `GetAlpha`'s default arm (`:1039`) so the Echo coating /
    /// monolith view keeps the wall damp. The app passes its
    /// `LightParams::draw_invisible_walls` (`Main.cs:59650-59657`).
    pub fn set_show_invisible(&mut self, show: bool) {
        self.show_invisible_blocks_and_walls = show;
    }

    /// `Main.gfxQuality` (`Main.cs:953`) for the waterfall budgets
    /// (`WaterfallManager.cs:116-117`/`:952`, E6-11): the app feeds its
    /// live `gfx_quality.quality` before each scan/draw.
    pub fn set_gfx_quality(&mut self, quality: f32) {
        self.gfx_quality = quality.clamp(0.0, 1.0);
    }

    /// `WaterfallManager.Draw` (`WaterfallManager.cs:1165-1221`): resets
    /// `stopAtStep` and runs one `DrawWaterfall(style, liquidAlpha[i])` pass per
    /// water style with a non-zero alpha. The water-style index maps to the
    /// waterfall texture pass (`liquidAlpha[0]→0`, `liquidAlpha[2]→3`,
    /// `liquidAlpha[3]→4`, `liquidAlpha[4]→5`, `liquidAlpha[5..9]→6..10`,
    /// `liquidAlpha[10]→13`, `liquidAlpha[12]→23`, `liquidAlpha[13]→24`); lava,
    /// honey and shimmer falls carry their own type and draw in every active
    /// pass, exactly like the original. The walk also collects `AddLight`
    /// sources and `TrySparkling` spawns for the caller to drain.
    ///
    /// `screen` is the C#'s raw `Main.screenPosition` /
    /// `Main.screenWidth`/`Height` in pixels, used by the rain-branch cull
    /// (`:381`) and both ambience scans (`:687-691` / `:710-714`); the caller
    /// derives them from the camera exactly as the original's unscaled screen.
    ///
    /// `drew_lava` is `Main.drewLava` at entry (`Main.cs:1101`): the reset at
    /// the top of this method (`WaterfallManager.cs:1172`) leaves it false
    /// for every pass, so in the port's single-call shape it only gates the
    /// typed/rain/disco skips when a caller passes a stale true — the
    /// `DoDraw_Waterfalls` site (`Main.cs:63281`) runs after `DrawWaters`,
    /// which sets it true (`:57938`), but `Draw()` clears it first.
    ///
    /// Returns the `AddLight` rows plus the `Main.ambientWaterfallX/Y/Strength`
    /// and `Main.ambientLavafallX/Y/Strength` scans of the LAST active pass
    /// (`WaterfallManager.cs:962-967` — each `DrawWaterfall` call overwrites
    /// both triples after resetting its locals at `:328-337`). Honey falls
    /// (kind 14) feed neither scan: the second ambience arm excludes them
    /// verbatim (`:709`). `Draw` never resets the statics, so a frame with no
    /// active pass returns the previous frame's last-pass values (the
    /// `Main.cs:2383-2399` field initializers only until the first pass stores).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        world: &World,
        light: &LightMap,
        style: &LightStyle,
        time: f32,
        liquid_alpha: &[f32; 15],
        mouse_text: u8,
        sparkle_seed: u64,
        screen: ScreenInfo,
        drew_lava: bool,
    ) -> (Vec<DynamicLight>, AmbientScan, AmbientScan) {
        // Deterministic wrapper: seed a fresh Main.rand stand-in from the
        // seed; the app path is [`Self::draw_with_rng`], which receives the
        // global `Main.rand` stream (`WaterfallManager.cs:1048`/`:1061-1064`).
        let mut sparkle_rng = UnifiedRandom::new(sparkle_seed as i32);
        self.draw_with_rng(
            world,
            light,
            style,
            time,
            liquid_alpha,
            mouse_text,
            &mut sparkle_rng,
            screen,
            drew_lava,
            None,
        )
    }

    /// `WaterfallManager.Draw` on the caller's `Main.rand` stream
    /// (`WaterfallManager.cs:1046-1065`): `TrySparkling`'s 1-in-20000 roll and
    /// the six `Dust.NewDust` draws consume the global stream (the six draws
    /// run only when the off-screen cull passes).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_with_rng(
        &mut self,
        world: &World,
        light: &LightMap,
        style: &LightStyle,
        time: f32,
        liquid_alpha: &[f32; 15],
        mouse_text: u8,
        sparkle_rng: &mut UnifiedRandom,
        screen: ScreenInfo,
        drew_lava: bool,
        // `WaterfallManager.cs:1063`: production passes the shared `Main.dust`
        // pool + spawn ctx so `TrySparkling` allocates the type-43 dust inline
        // through `Dust.NewDust` (occupancy, pressure, cull, slot budget).
        // `None` keeps the legacy recorded-spawn lane for the deterministic
        // `draw` wrapper / unit tests.
        dust: Option<(&mut DustPool, &SpawnCtx)>,
    ) -> (Vec<DynamicLight>, AmbientScan, AmbientScan) {
        let (mut dust_pool, spawn_ctx) = match dust {
            Some((d, c)) => (Some(d), Some(c)),
            None => (None, None),
        };
        for w in &mut self.waterfalls[..self.current_max] {
            w.stop_at_step = self.waterfall_dist;
        }
        // `WaterfallManager.Draw` (`WaterfallManager.cs:1172`): the walk
        // clears `Main.drewLava` before the first pass, so every pass of this
        // call sees false regardless of the value at entry (`drew_lava`
        // documents the call-site state — `Main.cs:63281` runs after
        // `DrawWaters` left it true, `:57938`).
        let _entry_drew_lava = drew_lava;
        let drew_lava = false;
        self.pending_sparkles.clear();
        // Collect into the manager's resident buffers: `draw_waterfall` also
        // mutates the fall list's `stop_at_step` bookkeeping, so it cannot
        // borrow `self` twice; the buffers are moved out, cleared, and stored
        // back below so their allocations are reused every frame (C1102;
        // C# writes straight into `Main.tileBatch`).
        let mut quads = std::mem::take(&mut self.pending_quads);
        quads.clear();
        let mut lights = std::mem::take(&mut self.pending_lights);
        lights.clear();
        // `Main.ambientWaterfall*`/`ambientLavafall*` are manager-persistent
        // statics: each pass overwrites both triples (`WaterfallManager.cs:962-967`),
        // so the last active pass wins, and a frame with no active pass carries
        // the previous frame's values forward instead of resetting them.
        let mut water_ambient = self.water_ambient;
        let mut lava_ambient = self.lava_ambient;
        for (idx, fall_style) in [
            (0usize, 0usize),
            (2, 3),
            (3, 4),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 8),
            (8, 9),
            (9, 10),
            (10, 13),
            (12, 23),
            (13, 24),
        ] {
            if liquid_alpha[idx] > 0.0 {
                (water_ambient, lava_ambient) = self.draw_waterfall(
                    fall_style as i32,
                    liquid_alpha[idx],
                    world,
                    light,
                    style,
                    time,
                    mouse_text,
                    &mut *sparkle_rng,
                    screen,
                    drew_lava,
                    dust_pool.as_deref_mut(),
                    spawn_ctx,
                    &mut quads,
                    &mut lights,
                );
            }
        }
        self.pending_quads = quads;
        self.pending_lights = lights;
        self.water_ambient = water_ambient;
        self.lava_ambient = lava_ambient;
        // Hand out an owned copy while the filled buffer stays resident for
        // the next frame (the public API returns `Vec`, so the consumer owns
        // its copy; the manager's allocation is what is reused).
        (self.pending_lights.clone(), water_ambient, lava_ambient)
    }

    /// The `TrySparkling` spawns accumulated by the last [`Self::draw`].
    pub fn take_sparkles(&mut self) -> Vec<SparkleSpawn> {
        std::mem::take(&mut self.pending_sparkles)
    }

    /// Takes the quads of the last [`Self::draw`], for the tile pass to sprite.
    /// Clears the resident buffer in place (copying into the returned `Vec`
    /// only when non-empty), so the next draw reuses its capacity instead of
    /// regrowing from zero (C1102).
    pub fn take_quads(&mut self) -> Vec<WaterfallDraw> {
        let out = self.pending_quads.clone();
        self.pending_quads.clear();
        out
    }

    /// D2 cache-key contribution of the waterfall `AddLight` list: the lights
    /// change exactly when the fall list does (their flicker rides the light
    /// params' `mouse_text_color`). Zero keeps the cache key untouched, so a
    /// waterfall-free world never invalidates the light map.
    pub fn lights_key(&self) -> u64 {
        if self.current_max == 0 {
            return 0;
        }
        self.list_revision
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (self.current_max as u64) << 32
    }

    /// Test helper: current waterfall list `(x, y, type)`.
    #[cfg(test)]
    fn entries(&self) -> Vec<(i32, i32, i32)> {
        self.waterfalls[..self.current_max]
            .iter()
            .map(|w| (w.x, w.y, w.kind))
            .collect()
    }
}

fn push_waterfall(list: &mut Vec<Waterfall>, x: i32, y: i32, kind: i32) {
    list.push(Waterfall {
        x,
        y,
        kind,
        stop_at_step: 0,
    });
}

/// Any of the three tiles around a half-brick spout holds `kind`, mirroring the
/// original's `tile2.lava() || tile4.lava() || tile3.lava()` order
/// (`WaterfallManager.cs:182/:186/:190`). The C# probes are PURE header-bit
/// tests (`Tile.cs:345-348/:362-365/:379-382`: `(bTileHeader & 0x60) == kind`)
/// — no liquid-amount check — so a stale kind flag on a drained (liquid == 0)
/// tile still classifies the spout; the packed port reads the same flag bits
/// through `liquid_kind()`. A free function replacing the `LiquidKindChecks`
/// port artifact (the original has no such trait).
fn any_liquid_kind(kind: LiquidKind, tiles: &[&Tile; 3]) -> bool {
    tiles.iter().any(|t| t.liquid_kind() == kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{
        FLAG_ACTIVE, FLAG_HALF_BRICK, FLAG_INACTIVE, FLAG_LIQUID_HONEY, FLAG_LIQUID_LAVA,
        FLAG_LIQUID_SHIMMER,
    };

    fn world_with_air() -> World {
        let mut w = World::new("test".into(), 80, 60);
        w.world_surface = 10.0;
        w
    }

    fn stone(kind: u16) -> Tile {
        let mut t = Tile::default();
        t.kind = kind;
        t.flags |= FLAG_ACTIVE;
        t
    }

    fn put(w: &mut World, x: i32, y: i32, t: Tile) {
        let i = w.index(x, y);
        w.tiles[i] = t;
    }

    fn put_liquid(w: &mut World, x: i32, y: i32, amount: u8) {
        let i = w.index(x, y);
        w.tiles[i].liquid = amount;
    }

    #[test]
    fn finds_half_brick_spout_with_liquid_to_the_side() {
        let mut w = world_with_air();
        // Half brick at (10, 10), water running down the right-hand side.
        let mut brick = stone(1);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        put_liquid(&mut w, 11, 9, 255);
        put_liquid(&mut w, 11, 10, 200);

        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert_eq!(mgr.entries(), vec![(10, 10, 0)]);
    }

    #[test]
    fn fast_liquid_does_not_make_a_waterfall() {
        let mut w = world_with_air();
        let mut brick = stone(1);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        put_liquid(&mut w, 10, 9, 10);
        put_liquid(&mut w, 11, 9, 10);
        put_liquid(&mut w, 11, 10, 10);
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert!(mgr.entries().is_empty());
    }

    #[test]
    fn lava_spout_uses_type_one() {
        let mut w = world_with_air();
        let mut brick = stone(1);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        let mut lava = Tile::default();
        lava.liquid = 255;
        lava.flags |= FLAG_LIQUID_LAVA;
        put(&mut w, 11, 9, lava);
        put(&mut w, 11, 10, lava);
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert_eq!(mgr.entries(), vec![(10, 10, 1)]);
    }

    #[test]
    fn waterfall_tile_196_drops_below() {
        let mut w = world_with_air();
        put(&mut w, 12, 8, stone(196));
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert_eq!(mgr.entries(), vec![(12, 9, 11)]);
    }

    /// `WaterfallManager.cs:182` + `Tile.cs:345-348`: the kind probes are pure
    /// header-bit tests — `tile2.lava()` never reads `liquid`. A drained
    /// (liquid == 0) tile above the half brick with a stale lava flag still
    /// classifies the spout as type 1 (the `liquid > 0` guard the first port
    /// pass carried was an invention).
    #[test]
    fn a_stale_liquid_flag_classifies_without_any_liquid_amount() {
        let mut w = world_with_air();
        let mut brick = stone(1);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        // Above: liquid 0 (passes the `< 16` head gate) with a lava flag.
        let mut stale = Tile::default();
        stale.flags |= FLAG_LIQUID_LAVA;
        put(&mut w, 10, 9, stale);
        // Right: plain water > 160 supplies the spout condition; left is air.
        put_liquid(&mut w, 11, 10, 200);
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert_eq!(mgr.entries(), vec![(10, 10, 1)]);
    }

    /// `WaterfallManager.cs:119-122`: the four `(int)` casts truncate toward
    /// zero. `scan_view` returns that un-margined basis `[num, num3, num2,
    /// num4]`; the `-1`/`+2` margins are applied by `find_waterfalls`. The
    /// `x0 <= 0 -> 1` / `x1 >= width` / `y1 >= height` clamps (`:127-142`)
    /// make the trunc-vs-floor choice unobservable in the scan window, so this
    /// is a plain `scan_view` unit test, not a C#-replay witness.
    #[test]
    fn the_scan_view_truncates_like_the_csharp_int_casts() {
        // position (-8, -8), screen 640x480: scan_view's own casts see
        // (-0.5, -0.5) -> (0, 0) (truncation toward zero) and
        // (632/16, 472/16) -> (39, 29); find_waterfalls then applies the
        // `-1`/`+2` margins. Exact-grid inputs pass through unchanged.
        assert_eq!(
            WaterfallManager::scan_view([-8.0, -8.0], 640.0, 480.0),
            [0, 0, 39, 29]
        );
        // Exact-grid coordinates are unchanged by the truncation.
        assert_eq!(
            WaterfallManager::scan_view([160.0, 320.0], 640.0, 480.0),
            [10, 20, 50, 50]
        );
    }

    /// `Main.cs:63543-63545`: `FindWaterfalls(instantBGTransitionCounter == 10)` —
    /// the forced flag bypasses the 30-tick gate mid-window, exactly like the
    /// load-time `forced: true` (`WaterfallManager.cs:110`).
    #[test]
    fn the_forced_flag_bypasses_the_thirty_tick_rescan_gate() {
        let mut w = world_with_air();
        put(&mut w, 12, 8, stone(196));
        let mut mgr = WaterfallManager::new();
        // One unforced call right after a scan: the counter is 1, so no scan.
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        let mut w2 = world_with_air();
        put(&mut w2, 13, 8, stone(196));
        mgr.find_waterfalls(&w2, [5, 5, 20, 20], false);
        assert_eq!(mgr.entries(), vec![(12, 9, 11)], "the unforced call skipped");
        // The forced call rescans immediately.
        mgr.find_waterfalls(&w2, [5, 5, 20, 20], true);
        assert_eq!(mgr.entries(), vec![(13, 9, 11)]);
    }

    /// `WaterfallManager.cs:236-251`: the lava fountain (tile 717) spawns a
    /// type-26 fall one row below when the cell underneath is open — the
    /// third cloud arm (196 → 11, 460 → 22, 717 → 26). (The `:709` scan
    /// list omits 26, but the rain arm `continue`s at `:525` before the
    /// scan block — see the draw witness's fold correction.)
    /// (W4-g75 final sweep `f4e3071f`, folded; supersedes the closeout's
    /// duplicate `lava_cloud_tile_717_drops_below`.)
    #[test]
    fn lava_fountain_tile_717_drops_below() {
        let mut w = world_with_air();
        put(&mut w, 12, 8, stone(717));
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert_eq!(mgr.entries(), vec![(12, 9, 26)]);
        // A solid cell underneath blocks the spawn (`:244`).
        let mut w2 = world_with_air();
        put(&mut w2, 12, 8, stone(717));
        put(&mut w2, 12, 9, stone(1));
        let mut mgr2 = WaterfallManager::new();
        mgr2.find_waterfalls(&w2, [5, 5, 20, 20], true);
        assert!(mgr2.entries().is_empty());
    }

    /// `WaterfallManager.cs:116-117`: `waterfallDist = (int)(75f*gfxQuality) + 25`
    /// and `qualityMax = (int)(maxWaterfallCount*gfxQuality)` — the scan-time
    /// budgets scale with `Main.gfxQuality` ([`WaterfallManager::set_gfx_quality`],
    /// clamped to 0..1). The `:179`/`:212`/`:228`/`:244` gates read `qualityMax`.
    #[test]
    fn gfx_quality_scales_the_waterfall_budgets() {
        let mut w = world_with_air();
        put(&mut w, 12, 8, stone(196));
        // 0.5: (int)(37.5) + 25 = 62 tiles; 1000 * 0.5 = 500 falls.
        let mut half = WaterfallManager::new();
        half.set_gfx_quality(0.5);
        half.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert_eq!((half.waterfall_dist, half.quality_max), (62, 500));
        // Above 1.0 clamps to the full budget.
        let mut full = WaterfallManager::new();
        full.set_gfx_quality(2.0);
        full.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert_eq!((full.waterfall_dist, full.quality_max), (100, 1000));
        // 0.0: `qualityMax == 0` refuses every arm (`current < quality_max`).
        let mut none = WaterfallManager::new();
        none.set_gfx_quality(0.0);
        none.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert_eq!(none.quality_max, 0);
        assert!(none.entries().is_empty(), "quality_max 0 must gate every arm");
    }

    #[test]
    fn frame_counters_match_the_original_rates() {
        let mut mgr = WaterfallManager::new();
        for _ in 0..3 {
            mgr.update_tick();
        }
        assert_eq!(mgr.regular_frame, 1);
        for _ in 0..21 {
            mgr.update_tick();
        }
        // 24 ticks: regular advances every 3 (8), slow every 7 (3).
        assert_eq!(mgr.regular_frame, 8);
        assert_eq!(mgr.slow_frame, 3);
    }

    #[test]
    fn draw_emits_a_falling_water_quad() {
        let mut w = world_with_air();
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        put_liquid(&mut w, 11, 9, 255);
        put_liquid(&mut w, 11, 10, 255);
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let alpha = {
            let mut a = [0.0f32; 15];
            a[0] = 1.0;
            a
        };
        let (lights, _, _) = mgr.draw(
            &w, &light, &style, 0.0, &alpha, 190, 0,
            ScreenInfo { position: [0.0, 0.0], width: 640.0, height: 640.0 },
            false,
        );
        let out: Vec<WaterfallDraw> = mgr.take_quads();
        assert!(!out.is_empty());
        assert!(out.iter().any(|d| d.texture == 0));
        assert!(out.iter().any(|d| d.pos[0] == 160.0 && d.pos[1] == 160.0));
        assert!(out.iter().all(|d| d.source[2] > 0 && d.source[3] > 0));
        // Type-0 water falls emit no `AddLight` glow.
        assert!(lights.is_empty());
    }

    #[test]
    fn the_draw_walk_is_deterministic_for_the_same_seed_chain() {
        // Two identical managers fed the same per-frame seed chain must stay
        // equal frame by frame: quads, `AddLight` rows and the `TrySparkling`
        // grants. This is the contract the app's `TR_SHOT` harness relies on —
        // the waterfall walk runs every frame, outside the G6 world cache, and
        // its `AddLight` list feeds the light map (frame.rs). The world is tall
        // enough for the walk to pass the k > 50 sparkle gate and a torch lights
        // the deep cells, so the `r/g/b > 20` guard can actually fire.
        let build = || {
            let mut w = World::new("test".into(), 80, 140);
            let mut brick = stone(2);
            brick.flags |= FLAG_HALF_BRICK;
            put(&mut w, 10, 10, brick);
            put_liquid(&mut w, 11, 9, 255);
            put_liquid(&mut w, 11, 10, 255);
            // `TrySparkling` only runs at k > 50 (draw.rs:311) and needs a lit
            // cell (`WaterfallManager.cs:679-682`). Torches inside the walked
            // column 9 keep every k > 50 cell above the r/g/b > 20 guard.
            for y in (52..140).step_by(6) {
                put(&mut w, 9, y, stone(4));
            }
            w
        };
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let alpha = {
            let mut a = [0.0f32; 15];
            a[0] = 1.0;
            a
        };
        let (wa, wb) = (build(), build());
        let params = crate::lighting::LightParams {
            sky: [0.0; 3],
            ..Default::default()
        };
        let la = crate::lighting::LightMap::compute(&wa, 0, 0, 40, 140, &params);
        let lb = crate::lighting::LightMap::compute(&wb, 0, 0, 40, 140, &params);
        let mut a = WaterfallManager::new();
        let mut b = WaterfallManager::new();
        a.find_waterfalls(&wa, [5, 5, 20, 20], true);
        b.find_waterfalls(&wb, [5, 5, 20, 20], true);
        let mut spawned = 0usize;
        for frame in 0..600u64 {
            a.update_tick();
            b.update_tick();
            // The rescan gate (`find_waterfall_count < 30`) runs inside.
            a.find_waterfalls(&wa, [5, 5, 20, 20], false);
            b.find_waterfalls(&wb, [5, 5, 20, 20], false);
            let seed = frame
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ 0x0123_4567_89AB_CDEF;
            let screen = ScreenInfo {
                // The `TrySparkling` box cull (draw.rs:977-991) adds a 400 px
                // margin to the view; the k > 50 cells sit at y >= 61 (world
                // 976+ px), so the camera must cover them for the spawn path.
                position: [0.0, 800.0],
                width: 640.0,
                height: 640.0,
            };
            let (lights_a, wamb_a, lamb_a) =
                a.draw(&wa, &la, &style, frame as f32 / 60.0, &alpha, 190, seed, screen, false);
            let (lights_b, wamb_b, lamb_b) =
                b.draw(&wb, &lb, &style, frame as f32 / 60.0, &alpha, 190, seed, screen, false);
            assert_eq!(lights_a, lights_b);
            assert_eq!(wamb_a, wamb_b);
            assert_eq!(lamb_a, lamb_b);
            assert_eq!(a.take_quads(), b.take_quads());
            assert_eq!(a.pending_sparkles, b.pending_sparkles);
            spawned += a.pending_sparkles.len();
        }
        assert_eq!(a.pending_sparkles, b.pending_sparkles);
        assert!(spawned > 0, "the lit walk must grant a sparkle over 600 frames");
    }

    #[test]
    fn lava_falls_collect_lava_light_and_the_style_passes_dispatch() {
        let mut w = world_with_air();
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        // A lava spout: `put_liquid` writes plain water, so set the kind bits.
        let mut lava = Tile::default();
        lava.liquid = 255;
        lava.flags |= FLAG_LIQUID_LAVA;
        put(&mut w, 11, 9, lava);
        put(&mut w, 11, 10, lava);
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let alpha = {
            let mut a = [0.0f32; 15];
            a[0] = 1.0;
            a
        };
        let (lights, wamb_single, lamb_single) = mgr.draw(
            &w, &light, &style, 0.0, &alpha, 255, 0,
            ScreenInfo { position: [0.0, 0.0], width: 640.0, height: 640.0 },
            false,
        );
        let out: Vec<WaterfallDraw> = mgr.take_quads();
        assert!(out.iter().any(|d| d.texture == 1));
        // Single-pass witness: the typed lava fall draws once per active style
        // (`WaterfallManager.cs:1173-1220`), so a two-pass draw must push
        // exactly twice as many of its quads. (The scans alone cannot tell the
        // passes apart — the walk geometry is style-invariant.)
        let single_lava = out.iter().filter(|d| d.texture == 1).count();
        // `AddLight(1, ...)`: `(0.55 + (270 - 255) / 900) * 0.4` red-dominant.
        let first = lights.first().expect("lava fall lights its cells");
        assert!((first.rgb[0] - (0.55 + 15.0 / 900.0) * 0.4).abs() < 1e-5);
        assert!(first.rgb[0] > first.rgb[1] && first.rgb[1] > first.rgb[2]);
        // A second active water style runs a second pass (vanilla double-draws
        // the typed falls during a style transition).
        let mut alpha2 = [0.0f32; 15];
        alpha2[0] = 0.5;
        alpha2[2] = 0.5;
        let (_, wamb_both, lamb_both) = mgr.draw(
            &w, &light, &style, 0.0, &alpha2, 255, 0,
            ScreenInfo { position: [0.0, 0.0], width: 640.0, height: 640.0 },
            false,
        );
        let out2: Vec<WaterfallDraw> = mgr.take_quads();
        let lava_quads = out2.iter().filter(|d| d.texture == 1).count();
        assert!(lava_quads > 0);
        assert_eq!(lava_quads, 2 * single_lava);
        // Both passes walk the same cells, so the stored triples stay
        // pass-invariant (style only picks the texture/frame).
        assert_eq!((wamb_both, lamb_both), (wamb_single, lamb_single));
    }

    #[test]
    fn anim_key_is_zero_without_waterfalls() {
        let mgr = WaterfallManager::new();
        assert_eq!(mgr.anim_key(), 0);
        assert_eq!(mgr.lights_key(), 0);
    }

    /// Water-spout fixture: half brick at (10, 10), water on the right — the
    /// walk bends LEFT off the half-brick head (`WaterfallManager.cs:625-634`):
    /// cells (10,10), (9,10), then column 9 down to the world edge (the g75
    /// re-derivation of the g74 fixture: the fixed 51-cell left-bend walk).
    /// The 51 count is the PORT's world-edge break (`world.tile` answers None /
    /// `in_world` culls in draw.rs); a C# world stops on the solid floor first,
    /// so the exact count has no C# counterpart (only the cell set does).
    fn water_spout_world() -> World {
        let mut w = world_with_air();
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        put_liquid(&mut w, 11, 9, 255);
        put_liquid(&mut w, 11, 10, 255);
        w
    }

    /// Lava-spout fixture (the g74 lane, fixed 51-cell left-bend walk): half
    /// brick at (10, 10), lava on the right — the fall bends LEFT off the
    /// head (`WaterfallManager.cs:625-634`): cells (10,10), (9,10), then
    /// column 9 down to the world edge.
    fn lava_spout_world() -> World {
        let mut w = world_with_air();
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        let mut lava = Tile::default();
        lava.liquid = 255;
        lava.flags |= FLAG_LIQUID_LAVA;
        put(&mut w, 11, 9, lava);
        put(&mut w, 11, 10, lava);
        w
    }

    fn active_alpha() -> [f32; 15] {
        let mut a = [0.0f32; 15];
        a[0] = 1.0;
        a
    }

    fn screen_at(x: f32, y: f32) -> ScreenInfo {
        ScreenInfo {
            position: [x, y],
            width: 640.0,
            height: 640.0,
        }
    }

    /// `WaterfallManager.cs:1173-1220`: the twelve `liquidAlpha`-index →
    /// `DrawWaterfall(style, alpha)` passes ({0→0, 2→3, 3→4, 4→5, 5→6, 6→7,
    /// 7→8, 8→9, 9→10, 10→13, 12→23, 13→24}). Nothing else pins the table: the
    /// other draw tests only ever activate index 0, so a swapped mapping (say
    /// 2→5) would draw the wrong liquid-style sprite and stay green.
    #[test]
    fn the_liquid_alpha_index_maps_to_the_draw_style() {
        let w = water_spout_world();
        let style_map = [
            (0usize, 0u8),
            (2, 3),
            (3, 4),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 8),
            (8, 9),
            (9, 10),
            (10, 13),
            (12, 23),
            (13, 24),
        ];
        for (idx, tex) in style_map {
            let mut mgr = WaterfallManager::new();
            mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
            mgr.update_tick();
            let mut alpha = [0.0f32; 15];
            alpha[idx] = 1.0;
            let light = LightMap::new();
            let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
            mgr.draw(
                &w, &light, &style, 0.0, &alpha, 190, 0,
                ScreenInfo { position: [0.0, 0.0], width: 640.0, height: 640.0 },
                false,
            );
            let out: Vec<WaterfallDraw> = mgr.take_quads();
            assert!(!out.is_empty(), "alpha index {idx} drew nothing");
            // The spout's water fall (kind 0) takes the pass style as its
            // texture (`draw.rs:177-178` / `WaterfallManager.cs:1177`), and a
            // single active pass means every quad carries that one style.
            assert!(
                out.iter().all(|d| d.texture == tex),
                "alpha index {idx} must draw style {tex}, got {:?}",
                out.iter().map(|d| d.texture).collect::<Vec<_>>()
            );
        }
    }

    /// `WaterfallManager.cs:685-708` + `:965-967`: the lavafall triple is the
    /// summed near-screen strength of the kind-1 segments and the nearest
    /// segment's cell-centre world pixels; no lava fall leaves the
    /// `Main.cs:2383-2399` field initializers (-1, -1, 0).
    #[test]
    fn lavafall_scan_sums_strength_and_tracks_the_nearest_cell() {
        let w = lava_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        // Screen centred on the spout's first cell (168, 168): every walked
        // segment is inside the 2x box, so each contributes
        // `1 - dist/(640*0.75)`; the nearest cell is the spout head itself.
        let screen = screen_at(168.0 - 320.0, 168.0 - 320.0);
        let (_, _, scan) = mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen, false);
        assert_eq!(scan.x, 10.0 * 16.0 + 8.0);
        assert_eq!(scan.y, 10.0 * 16.0 + 8.0);
        // The head bends LEFT off the half-brick spout (the lava-filled right
        // neighbour, `WaterfallManager.cs:625-634`), then the drop runs down
        // column 9 until the world edge (y = 59): cells (10,10), (9,10),
        // (9,11..59). Hand-summed C# replay:
        let mut cells = vec![(10, 10), (9, 10)];
        cells.extend((11..60).map(|y| (9, y)));
        let mut expected = 0.0f32;
        for (cx, cy) in cells {
            let dx = (cx as f32 * 16.0 + 8.0 - 168.0).abs();
            let dy = (cy as f32 * 16.0 + 8.0 - 168.0).abs();
            if dx < 640.0 * 2.0 && dy < 640.0 * 2.0 {
                let s = 1.0 - (dx * dx + dy * dy).sqrt() / (640.0 * 0.75);
                if s > 0.0 {
                    expected += s;
                }
            }
        }
        assert!((scan.strength - expected).abs() < 1e-3, "{} vs {}", scan.strength, expected);
        assert!(scan.strength > 0.0);
    }

    /// A water-only world leaves the lavafall triple at the load reset —
    /// the kind-1 arm never runs (`WaterfallManager.cs:685`).
    #[test]
    fn water_falls_leave_the_lavafall_triple_at_the_reset() {
        let w = water_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let (_, _, scan) = mgr.draw(
            &w, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false,
        );
        assert_eq!(scan, AmbientScan::default());
    }

    /// `WaterfallManager.cs:965-967`: each `DrawWaterfall` pass overwrites the
    /// triple. With two active water styles both passes re-draw the lava fall
    /// (only the rain arm zeroes stopAtStep, `:524`), so the last pass's scan
    /// equals the first's segment-for-segment — the store is the last pass's.
    #[test]
    fn the_last_active_pass_overwrites_the_lavafall_triple() {
        let w = lava_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let mut alpha = [0.0f32; 15];
        alpha[0] = 1.0;
        alpha[2] = 1.0;
        let near = screen_at(168.0 - 320.0, 168.0 - 320.0);
        let mut single = [0.0f32; 15];
        single[0] = 1.0;
        let (_, _, scan_single) = mgr.draw(&w, &light, &style, 0.0, &single, 190, 0, near, false);
        assert!(scan_single.strength > 0.0);
        let (_, _, scan_both) = mgr.draw(&w, &light, &style, 0.0, &alpha, 190, 0, near, false);
        assert_eq!(scan_both, scan_single);
    }

    /// `WaterfallManager.cs:358`: the lava fall animates on `32 * slowFrame`
    /// (the 7-tick counter), not the 3-tick regular frame the water falls use.
    #[test]
    fn lava_frames_ride_the_slow_counter() {
        let w = lava_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let screen = screen_at(0.0, 0.0);
        let lava_x = |mgr: &mut WaterfallManager| -> i32 {
            mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen, false);
            mgr.take_quads()
                .iter()
                // The head cell bends LEFT off the half-brick spout
                // (`WaterfallManager.cs:625-634`, the honey-filled right
                // neighbour), so the straight drop runs down column 9; its
                // quads take the `[num21, 0, ...]` source (`:829`/`:842`).
                .find(|d| d.texture == 1 && d.pos[0] == 9.0 * 16.0)
                .expect("the lava fall draws")
                .source[0]
        };
        // Tick 0: slowFrame 0 — the sheet's first 32 px column.
        assert_eq!(lava_x(&mut mgr), 0);
        // 7 ticks advance slowFrame to 1 (`UpdateFrame`'s >6 gate).
        for _ in 0..7 {
            mgr.update_tick();
        }
        assert_eq!(lava_x(&mut mgr), 32);
        // 7 more: slowFrame 2. The regular frame has advanced 4 times by now
        // (ticks 3/6/9/12) — a regular-frame fall would sit at 128, not 64.
        for _ in 0..7 {
            mgr.update_tick();
        }
        assert_eq!(lava_x(&mut mgr), 64);
    }

    /// `WaterfallManager.StylizeColor` case 1 (`WaterfallManager.cs:997-1010`):
    /// the lava tint floors every channel at `190 * alpha` — an unlit fall
    /// still glows at 190/255, and `GetAlpha` keeps lava at alpha 1.0 even
    /// below `worldSurface` (`:1036`).
    #[test]
    fn lava_quads_carry_the_190_self_glow_floor() {
        // A tall world so the fall walks the full 100 steps and reaches
        // `GetAlpha`'s last-10-steps fade (k > 90).
        let mut w = World::new("test".into(), 80, 140);
        w.world_surface = 5.0;
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        let mut lava = Tile::default();
        lava.liquid = 255;
        lava.flags |= FLAG_LIQUID_LAVA;
        put(&mut w, 11, 9, lava);
        put(&mut w, 11, 10, lava);
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new(); // unlit: GetColor returns black
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        mgr.draw(
            &w, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false,
        );
        let out = mgr.take_quads();
        let lava: Vec<&WaterfallDraw> = out.iter().filter(|d| d.texture == 1).collect();
        assert!(!lava.is_empty());
        // The head segment: (int)(190 * 1.0) / 255 on every channel, alpha 255.
        assert_eq!(lava[0].color, [190.0 / 255.0, 190.0 / 255.0, 190.0 / 255.0, 1.0]);
        // The fade tail (`GetAlpha`'s last-10-steps ramp, `:1041-1044`) scales
        // the floor with alpha: the final segment (k = 99) fades to 0.1.
        let last = lava.last().unwrap();
        assert!((last.color[0] - 19.0 / 255.0).abs() < 1e-6);
        assert!(last.color[0] < 190.0 / 255.0);
    }

    /// `WaterfallManager.AddLight` case 1 (`WaterfallManager.cs:1073-1081`):
    /// `(0.55 + (270 - mouseTextColor)/900) * 0.4` red-dominant, one row per
    /// walked cell — the flicker rides the shared `mouseTextColor` pulse.
    #[test]
    fn lava_glow_flickers_with_mouse_text_color() {
        let w = lava_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let screen = screen_at(0.0, 0.0);
        let (mtc190, _, _) =
            mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen, false);
        let (mtc255, _, _) =
            mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 255, 0, screen, false);
        assert_eq!(mtc190.len(), mtc255.len());
        assert!(!mtc190.is_empty());
        let n_190 = (0.55 + (270.0 - 190.0) / 900.0) * 0.4;
        let n_255 = (0.55 + (270.0 - 255.0) / 900.0) * 0.4;
        assert!((mtc190[0].rgb[0] - n_190).abs() < 1e-6);
        assert!((mtc255[0].rgb[0] - n_255).abs() < 1e-6);
        // `(270 - mouseTextColor)` DECREASES as the pulse rises: the glow is
        // brightest at the LOW end of the pulse (MTc 190 > 255).
        assert!(mtc190[0].rgb[0] > mtc255[0].rgb[0]);
        for l in mtc190.iter().chain(mtc255.iter()) {
            assert!((l.rgb[1] - l.rgb[0] * 0.3).abs() < 1e-6);
            assert!((l.rgb[2] - l.rgb[0] * 0.1).abs() < 1e-6);
        }
        // One light per walked cell, in walk order: the head (10,10), the
        // left bend (9,10) (`WaterfallManager.cs:625-634`), then column 9
        // down to the world edge.
        let mut cells = vec![(10, 10), (9, 10)];
        cells.extend((11..60).map(|y| (9, y)));
        assert_eq!(mtc190.len(), cells.len());
        for (cell, l) in cells.iter().zip(mtc190.iter()) {
            assert_eq!((l.x, l.y), *cell);
        }
    }

    /// Honey-spout fixture: half brick at (10, 10), honey on the right — the
    /// `FindWaterfalls` kind probe sets type 14 (`WaterfallManager.cs:186-188`).
    /// The walk bends left off the half-brick head (`:625-634`): cells
    /// (10,10), (9,10), then column 9 down to the world edge.
    fn honey_spout_world() -> World {
        let mut w = world_with_air();
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        let mut honey = Tile::default();
        honey.liquid = 255;
        honey.flags |= FLAG_LIQUID_HONEY;
        put(&mut w, 11, 9, honey);
        put(&mut w, 11, 10, honey);
        w
    }

    /// `WaterfallManager.cs:186-188`: the honey spout takes waterfall type 14
    /// (not the lava 1 checked first, not the water 0 default).
    #[test]
    fn honey_spout_uses_type_fourteen() {
        let w = honey_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert_eq!(mgr.entries(), vec![(10, 10, 14)]);
    }

    /// `WaterfallManager.cs:352-358`: the honey fall shares the typed-fall arm
    /// with lava/shimmer — `num21 = 32 * slowFrame` (the 7-tick counter), not
    /// the 3-tick regular frame the water falls use.
    #[test]
    fn honey_frames_ride_the_slow_counter() {
        let w = honey_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let screen = screen_at(0.0, 0.0);
        let honey_x = |mgr: &mut WaterfallManager| -> i32 {
            mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen, false);
            mgr.take_quads()
                .iter()
                .find(|d| d.texture == 14)
                .expect("the honey fall draws")
                .source[0]
        };
        // The head cell is the half-brick spout with honey on its right, so
        // the walk bends LEFT (`WaterfallManager.cs:625-634`) and the head
        // quad takes the num32 = -1 arm's `16 + num21` source (`:891-924`, line 922).
        // Tick 0: slowFrame 0 — 16 px into the sheet's first 32 px frame.
        assert_eq!(honey_x(&mut mgr), 16);
        // 7 ticks advance slowFrame to 1 (`UpdateFrame`'s >6 gate).
        for _ in 0..7 {
            mgr.update_tick();
        }
        assert_eq!(honey_x(&mut mgr), 16 + 32);
        // 7 more: slowFrame 2. The regular frame has advanced 4 times by now
        // (ticks 3/6/9/12) — a regular-frame fall would sit at 16 + 128.
        for _ in 0..7 {
            mgr.update_tick();
        }
        assert_eq!(honey_x(&mut mgr), 16 + 64);
    }

    /// `WaterfallManager.GetAlpha` (`WaterfallManager.cs:1032-1046`): honey rides a
    /// flat 0.8 (`:1037`) — no wall/surface 0.6 damp, no pass-alpha multiply (unlike the
    /// water default arm), and `StylizeColor` has no case 14 (`:989-1030`), so
    /// an unlit fall stays black: no 190 self-glow floor like lava's. The
    /// last-10-steps fade (`:1041-1044`) still scales the 0.8.
    #[test]
    fn honey_alpha_is_flat_point_eight_without_a_glow_floor() {
        // A tall world so the fall walks the full 100 steps (k > 90 fade).
        let mut w = World::new("test".into(), 80, 300);
        w.world_surface = 5.0; // every walked row is below the surface
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        let mut honey = Tile::default();
        honey.liquid = 255;
        honey.flags |= FLAG_LIQUID_HONEY;
        put(&mut w, 11, 9, honey);
        put(&mut w, 11, 10, honey);
        // A stone wall behind the fall column: proves GetAlpha's type-14 arm
        // never takes the default arm's wall 0.6 damp (`:1039`).
        for y in 9..115 {
            let i = w.index(9, y);
            w.tiles[i].wall = 1;
            let i = w.index(10, y);
            w.tiles[i].wall = 1;
        }
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new(); // unlit: GetColor returns black
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        // Pass alpha 0.5 must NOT scale the typed-fall 0.8 (`:1032-1040`).
        let mut alpha = [0.0f32; 15];
        alpha[0] = 0.5;
        mgr.draw(&w, &light, &style, 0.0, &alpha, 190, 0, screen_at(0.0, 0.0), false);
        let out = mgr.take_quads();
        let honey_quads: Vec<&WaterfallDraw> =
            out.iter().filter(|d| d.texture == 14).collect();
        assert!(!honey_quads.is_empty());
        // Unlit: colour = (int)(0 * 0.8) = 0 on RGB, alpha = (int)(255 * 0.8).
        assert_eq!(honey_quads[0].color, [0.0, 0.0, 0.0, 204.0 / 255.0]);
        // The fade tail: k = 99 fades 0.8 -> 0.08, alpha (int)(255*0.08) = 20.
        let last = honey_quads.last().unwrap();
        assert!((last.color[3] - 20.0 / 255.0).abs() < 1e-6);
        // The lit leg: a torch 6 tiles STRAIGHT ABOVE the head. (The fixture
        // sits at the world's left edge, and the blur's fixed 18-tile
        // `NonVisiblePadding` makes the left/up halves of the border band
        // sweep-only — a torch to the RIGHT of the head would not reach it,
        // exactly as the C# `LightMap.Blur` behaves at a map edge.) Sunlight
        // off (sky 0) keeps the head dim — below lava's 190 floor — so the
        // tint proves StylizeColor has no case 14 lift. The expected value
        // replays the port's exact chain (shade -> byte/255 -> *255*alpha ->
        // (int)).
        let torch = stone(4);
        put(&mut w, 10, 4, torch);
        let params = crate::lighting::LightParams {
            sky: [0.0; 3],
            ..Default::default()
        };
        let lit = crate::lighting::LightMap::compute(&w, 0, 0, 40, 40, &params);
        assert!(lit.get(10, 10)[0] > 0.0, "the torch must light the head");
        mgr.draw(&w, &lit, &style, 0.0, &alpha, 190, 0, screen_at(0.0, 0.0), false);
        let out = mgr.take_quads();
        let head = out
            .iter()
            .find(|d| d.texture == 14 && d.pos == [160.0, 160.0])
            .expect("the honey head segment draws");
        let shaded = style.shade(lit.get(10, 10), 10, 10, 0.0);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as i32;
        let tint = byte(shaded[0]) as f32 / 255.0;
        let expected = (tint * 255.0 * 0.8).clamp(0.0, 255.0) as i32 as f32 / 255.0;
        assert!((head.color[0] - expected).abs() < 1e-6);
        // No StylizeColor case 14: the tint is exactly the light times 0.8,
        // never lifted to lava's floor. Control: the same dim cell as a kind-1
        // lava fall still takes `max(num, 190*alpha)` (`:997-1010`), so honey
        // must stay strictly below it.
        for (x, y) in [(11, 9), (11, 10)] {
            let i = w.index(x, y);
            w.tiles[i].flags &= !FLAG_LIQUID_HONEY;
            w.tiles[i].flags |= FLAG_LIQUID_LAVA;
        }
        let mut lava_mgr = WaterfallManager::new();
        lava_mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        lava_mgr.update_tick();
        lava_mgr.draw(&w, &lit, &style, 0.0, &alpha, 190, 0, screen_at(0.0, 0.0), false);
        let lava_out = lava_mgr.take_quads();
        let lava_head = lava_out
            .iter()
            .find(|d| d.texture == 1 && d.pos == [160.0, 160.0])
            .expect("the lava head segment draws");
        assert!(
            lava_head.color[0] >= 190.0 / 255.0,
            "kind-1 self-glow floor is 190"
        );
        assert!(
            head.color[0] < lava_head.color[0],
            "honey takes no glow floor"
        );
        assert!(head.color[0] > 0.0, "a lit honey fall is visible");
    }

    /// `WaterfallManager.AddLight` (`WaterfallManager.cs:1069-1163`) has no
    /// case 14: the honey fall emits no light. And both ambience scans skip
    /// it — the kind-1 arm (`:685`) and the water arm's verbatim exclusion
    /// (`:709` `num12 != 14`) — so a honey-only world leaves BOTH triples at
    /// the `Main.cs:2383-2399` field initializers.
    #[test]
    fn honey_falls_emit_no_light_and_feed_neither_ambience_scan() {
        let w = honey_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        // Screen centred on the spout head: the fall would sum strength if it
        // were not excluded.
        let screen = screen_at(168.0 - 320.0, 168.0 - 320.0);
        let (lights, water_scan, lava_scan) =
            mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 255, 0, screen, false);
        assert!(lights.is_empty());
        assert_eq!(water_scan, AmbientScan::default());
        assert_eq!(lava_scan, AmbientScan::default());
        assert!(mgr.take_quads().iter().any(|d| d.texture == 14));
    }

    /// `WaterfallManager.cs:709-732` + `:962-964`: the water triple is the
    /// summed near-screen strength of the walked water segments and the
    /// nearest segment's cell-centre world pixels — the arm the honey fall
    /// is excluded from. The walk geometry replays the C# direction chain:
    /// the half-brick head cannot fall straight (`:609`'s `!tile3.halfBrick()`
    /// gate), and the liquid-filled right neighbour bends it left (`:625-634`),
    /// so the 51 visited cells are (10,10), (9,10), then (9,11..59) until the
    /// world edge. Also pins the verbatim `:727-731` quirk: the Y sentinel
    /// stores the X distance (`num3 = num38`), which is 0 at the head, so the
    /// stored Y never updates again. (g75's re-derivation of the g74 fixture
    /// walk — same cell set as the original g73 replay.)
    #[test]
    fn waterfall_scan_sums_strength_and_tracks_the_nearest_cell() {
        let w = water_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let screen = screen_at(168.0 - 320.0, 168.0 - 320.0);
        let (_, scan, lava) =
            mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen, false);
        // The head is nearest on both axes (dx = dy = 0); the bent column 9
        // never beats it (the Y arm's num3 = num38 quirk pins 0 at the head).
        assert_eq!(scan.x, 10.0 * 16.0 + 8.0);
        assert_eq!(scan.y, 10.0 * 16.0 + 8.0);
        assert_eq!(lava, AmbientScan::default());
        // Hand-summed C# replay over the walked cells:
        let mut cells = vec![(10, 10), (9, 10)];
        cells.extend((11..60).map(|y| (9, y)));
        let mut expected = 0.0f32;
        for (cx, cy) in cells {
            let dx = (cx as f32 * 16.0 + 8.0 - 168.0).abs();
            let dy = (cy as f32 * 16.0 + 8.0 - 168.0).abs();
            if dx < 640.0 * 2.0 && dy < 640.0 * 2.0 {
                let s = 1.0 - (dx * dx + dy * dy).sqrt() / (640.0 * 0.75);
                if s > 0.0 {
                    expected += s;
                }
            }
        }
        assert!((scan.strength - expected).abs() < 1e-3, "{} vs {}", scan.strength, expected);
        assert!(scan.strength > 0.0);
    }

    /// `WaterfallManager.cs:727-731` verbatim quirk: the Y-distance arm tests
    /// num39 but stores num38 (the X distance) into the num3 sentinel. On a
    /// straight drop num38 is 0 for every row, so the head row already pins
    /// num3 = 0 and no later row can pass the strict `<` — ambientWaterfallY
    /// freezes at the head even when a later row's centre is nearer to the
    /// screen centre (a corrected `num3 = num39` would track it).
    #[test]
    fn waterfall_scan_y_arm_keeps_the_num3_equals_num38_quirk() {
        let w = water_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        // Screen centre y = 184 (row 11's centre): head row 10 has num39 = 16
        // but stores num3 = num38 = 0 (y = 168); row 11 has num39 = 0, which
        // fails the strict `0 < 0`, and every later row has num39 > 0 — the
        // nearest row (11) never wins. The corrected arm would report y = 184.
        let screen = screen_at(168.0 - 320.0, 184.0 - 320.0);
        let (_, scan, _) =
            mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen, false);
        assert_eq!(scan.x, 10.0 * 16.0 + 8.0);
        assert_eq!(scan.y, 10.0 * 16.0 + 8.0, "the quirk freezes Y at the head");
    }

    /// `WaterfallManager.cs:703-707`: the LAVAFALL Y arm carries the same
    /// verbatim quirk — it tests the Y distance num36 but stores the X distance
    /// num35 into the num8 sentinel, so the stored Y freezes at the head. Screen
    /// centre y = 184: head row 10 has num36 = 16 but stores num8 = num35 = 0
    /// (y = 168); row 11 has num36 = 0, which fails the strict `0 < 0`, and
    /// every later row has num36 > 0. A corrected `num8 = num36` arm would
    /// report y = 184 (draw.rs:360-367).
    #[test]
    fn lavafall_scan_y_arm_keeps_the_num8_equals_num35_quirk() {
        let w = lava_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let screen = screen_at(168.0 - 320.0, 184.0 - 320.0);
        let (_, _, lava) =
            mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen, false);
        assert_eq!(lava.x, 10.0 * 16.0 + 8.0);
        assert_eq!(lava.y, 10.0 * 16.0 + 8.0, "the quirk freezes Y at the head");
    }

    // ---- g73 union witnesses folded back ----

    /// A world without falls runs one active pass over an empty list: the
    /// locals reset (`WaterfallManager.cs:328-337`) is stored verbatim
    /// (`:962-967`) — (-1, -1, 0) on BOTH triples, the `Main.cs:2383-2399`
    /// field initializers.
    #[test]
    fn an_empty_pass_stores_the_load_reset_triple() {
        let w = world_with_air();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let (_, scan, lava) = mgr.draw(
            &w, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false,
        );
        assert_eq!(scan, AmbientScan::default());
        assert_eq!(lava, AmbientScan::default());
    }

    /// `WaterfallManager.cs:962-964`: each `DrawWaterfall` pass overwrites the
    /// triple. With two active water styles both passes re-draw the water fall
    /// (only the rain arm zeroes stopAtStep, `:524`), so the last pass's scan
    /// equals the first's segment-for-segment — the store is the last pass's.
    #[test]
    fn the_last_active_pass_overwrites_the_waterfall_triple() {
        let w = water_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let mut alpha = [0.0f32; 15];
        alpha[0] = 1.0;
        alpha[2] = 1.0;
        let near = screen_at(168.0 - 320.0, 168.0 - 320.0);
        let (_, scan_single, _) = mgr.draw(
            &w, &light, &style, 0.0, &active_alpha(), 190, 0, near, false,
        );
        let single_quads = mgr.take_quads().len();
        assert!(scan_single.strength > 0.0);
        let (_, scan_both, _) = mgr.draw(
            &w, &light, &style, 0.0, &alpha, 190, 0, near, false,
        );
        let both_quads = mgr.take_quads().len();
        // The second active style really ran: the water fall re-draws once per
        // pass, so the quad count doubles.
        assert_eq!(both_quads, 2 * single_quads, "pass 2 must re-draw the fall");
        assert_eq!(scan_both, scan_single);
        // The store follows the CURRENT pass, not a stale earlier draw: the
        // same single pass at a different screen overwrites the triple.
        let (_, scan_far, _) = mgr.draw(
            &w, &light, &style, 0.0, &active_alpha(), 190, 0,
            screen_at(0.0, 0.0), false,
        );
        mgr.take_quads();
        assert_ne!(scan_far, scan_single, "the triple follows the current screen");
    }

    /// The scan runs per visited CELL, not per quad: a fall boxed in on both
    /// sides with liquid in the cell takes the `num29++` else (`:640-645`)
    /// and the case-0 arm skips the body quad (`liquid > 0 && !halfBrick`,
    /// `:926-930`) — but the scan block (`:709-732`) already ran for it, so
    /// the cell contributes its full strength 1.0. Also pins the verbatim
    /// `:727-731` quirk: the Y sentinel stores the X distance (`num3 =
    /// num38`), so the stored Y stays the FIRST cell's row (10) even though
    /// the screen centre sits on row 12 — only the X minimum keeps updating.
    #[test]
    fn the_scan_visits_cells_the_quad_list_skips() {
        let mut w = water_spout_world();
        // The spout steps away from its source liquid (`:625-634`), so the
        // fall drops down column 9. Box the last cell in: stone sides at
        // row 12, floor at 13, water pooled in (9, 12).
        put(&mut w, 8, 12, stone(1));
        put(&mut w, 10, 12, stone(1));
        put(&mut w, 9, 13, stone(1));
        put_liquid(&mut w, 9, 12, 200);
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        // Screen centred on the head's column at the boxed-in row (168, 200):
        // the head's X distance is 0, so BOTH sentinels freeze at the head —
        // the verbatim quirk (`num3 = num38`) keeps Y at the head's row.
        let screen = screen_at(168.0 - 320.0, 200.0 - 320.0);
        let (_, scan, _) = mgr.draw(
            &w, &light, &style, 0.0, &active_alpha(), 190, 0, screen, false,
        );
        let out = mgr.take_quads();
        // The boxed-in cell emits no row-0 body quad (the row-24 cap of
        // `:777-798` may still draw); every body quad sits above it.
        assert!(out.iter().filter(|d| d.source[1] == 0).all(|d| d.pos[1] < 12.0 * 16.0));
        // Visited cells: the head (10,10), then (9,10), (9,11), (9,12).
        let cells = [(10, 10), (9, 10), (9, 11), (9, 12)];
        let mut expected = 0.0f32;
        for (cx, cy) in cells {
            let dx = (cx as f32 * 16.0 + 8.0 - 168.0).abs();
            let dy = (cy as f32 * 16.0 + 8.0 - 200.0).abs();
            let s = 1.0 - (dx * dx + dy * dy).sqrt() / (640.0 * 0.75);
            if s > 0.0 {
                expected += s;
            }
        }
        assert!((scan.strength - expected).abs() < 1e-3, "{} vs {}", scan.strength, expected);
        assert!(scan.strength > 3.5); // includes the body-quad-less cell's ~0.95
        // Both minima freeze at the head (its X distance is 0).
        assert_eq!(scan.x, 10.0 * 16.0 + 8.0);
        assert_eq!(scan.y, 10.0 * 16.0 + 8.0);
    }

    /// The waterfall-specific slope transitions (`WaterfallManager.cs`):
    /// the spout head steps left onto column 9, falls two cells, then meets
    /// a slope-1 top at (9,12). Hand-walked C# replay of the entry cell
    /// (9,11) — arm 1 (`:590-607`) sets num30/num32/num17 = 1, num31 = -1:
    /// * the flag2 direction-change cap (`:733-743`): 32x14 at row 24,
    ///   `(x*16, y*16+14)`, unflipped (num31 != 1);
    /// * the num30 entry sheet (`:799-819`): 32x16 at row 24, `(x*16,
    ///   y*16)`, unflipped;
    /// * the 8-slice slope fan (`:860-873`): 2x8 strips, source X descending
    ///   30..16, the first two strips pinned to num48 = 4;
    /// then the run over the flat floor at (10,12) (`:886`, flipped, num11
    /// = 8) and the exit back to vertical at (11,12)/(11,13) (`:840` row-0
    /// with the num11 = 8 offset, `:844` row-24 exit sheet at x-16).
    #[test]
    fn slope_entry_and_exit_draw_the_transition_sheets() {
        let mut w = water_spout_world();
        let mut slope = stone(1);
        slope.set_slope(1);
        put(&mut w, 9, 12, slope);
        put(&mut w, 10, 13, stone(1));
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick(); // regular_frame stays 0 → num21 = 0
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        mgr.draw(
            &w, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false,
        );
        let out = mgr.take_quads();
        let has = |pos: [f32; 2], src: [i32; 4], flip: bool| {
            out.iter()
                .any(|d| d.texture == 0 && d.pos == pos && d.source == src && d.flip == flip)
        };
        // The flag2 direction-change cap: 16 - num41 - 2 = 14 tall.
        assert!(has([144.0, 190.0], [0, 24, 32, 14], false));
        // The num30 entry sheet.
        assert!(has([144.0, 176.0], [0, 24, 32, 16], false));
        // The 8-slice fan: y = 176 + 8 + num48, num48 = 4 for m < 2 (and
        // m = 2 coincides), then 2m; source X = 16 + (14 - 2m).
        for m in 0..8i32 {
            let num48 = if m < 2 { 4 } else { m * 2 };
            assert!(
                has(
                    [144.0 + (m * 2) as f32, 184.0 + num48 as f32],
                    [30 - m * 2, 0, 2, 8],
                    true,
                ),
                "slice {m}"
            );
        }
        // The horizontal run over the floor: num11 = 8 lift, flipped.
        assert!(has([160.0, 200.0], [16, 0, 16, 16], true));
        // The exit to vertical keeps the num11 = 8 offset for one cell.
        assert!(has([176.0, 200.0], [0, 0, 16, 16], true));
        // The row-24 exit sheet at x - 16, flipped.
        assert!(has([160.0, 208.0], [0, 24, 32, 16], true));
        // Every quad carries GetAlpha's below-surface 0.6 dim on alpha
        // (world_surface = 10, every visited row >= 10): (int)(255*0.6)=153.
        assert!(out.iter().all(|d| (d.color[3] - 153.0 / 255.0).abs() < 1e-6));
    }

    /// `WaterfallManager.cs:381`: the rain arm culls against the raw
    /// `Main.screenPosition`/`screenWidth` — a fountain (tile 196 → kind 11)
    /// at column 12 draws when the screen covers it and vanishes when the
    /// screen sits 40 tiles below (num14 + num22 = 34 < 40) or 100 tiles
    /// right (12 < 100 - 20).
    #[test]
    fn the_rain_arm_culls_against_the_raw_screen() {
        let mut w = world_with_air();
        put(&mut w, 12, 8, stone(196));
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let rain_quads = |mgr: &mut WaterfallManager, screen: ScreenInfo| -> usize {
            mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen, false);
            mgr.take_quads()
                .iter()
                .filter(|d| d.texture == 11 || d.texture == 12)
                .count()
        };
        assert!(rain_quads(&mut mgr, screen_at(0.0, 0.0)) > 0);
        assert_eq!(rain_quads(&mut mgr, screen_at(0.0, 640.0)), 0);
        assert_eq!(rain_quads(&mut mgr, screen_at(1600.0, 0.0)), 0);
        // Only the fourth clause can cull this one: right bound
        // (-1600 + 640) / 16 + 20 = -40, so `12 > -40`; the left bound
        // -1600/16 - 20 = -120 keeps the third clause false.
        assert_eq!(rain_quads(&mut mgr, screen_at(-1600.0, 0.0)), 0);
    }

    // ---- FALLS RESIDUALS census witnesses ----

    fn shimmer_spout_world() -> World {
        let mut w = world_with_air();
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        let mut shimmer = Tile::default();
        shimmer.liquid = 255;
        shimmer.flags |= FLAG_LIQUID_SHIMMER;
        put(&mut w, 11, 9, shimmer);
        put(&mut w, 11, 10, shimmer);
        w
    }

    /// `WaterfallManager.cs:190-192`: the shimmer spout takes waterfall type
    /// 25 — after the lava (1) and honey (14) checks, before the water 0
    /// default. A honey cell anywhere around the spout outranks the shimmer.
    #[test]
    fn shimmer_spout_uses_type_twenty_five_and_honey_outranks_it() {
        let w = shimmer_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert_eq!(mgr.entries(), vec![(10, 10, 25)]);
        // The `else if` chain (`:182-197`): honey above the spout wins even
        // with shimmer on the side. The above-liquid must stay < 16 for the
        // `:165` gate; the kind probes are pure header-bit tests
        // (`Tile.cs:362-365` — no liquid-amount check at all, the W4-g73
        // falls-adjacent residual).
        let mut w2 = shimmer_spout_world();
        let mut honey = Tile::default();
        honey.liquid = 10;
        honey.flags |= FLAG_LIQUID_HONEY;
        put(&mut w2, 10, 9, honey);
        let mut mgr2 = WaterfallManager::new();
        mgr2.find_waterfalls(&w2, [5, 5, 20, 20], true);
        assert_eq!(mgr2.entries(), vec![(10, 10, 14)]);
    }

    /// `WaterfallManager.cs:352-358`: the shimmer fall shares the typed-fall
    /// arm with lava/honey — `num21 = 32 * slowFrame` on the 7-tick counter.
    /// The half-brick head bends LEFT (`:625-634`), so the head quad rides
    /// the `16 + num21` source like the honey witness.
    #[test]
    fn shimmer_frames_ride_the_slow_counter() {
        let w = shimmer_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let screen = screen_at(0.0, 0.0);
        let shimmer_x = |mgr: &mut WaterfallManager| -> i32 {
            mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen, false);
            mgr.take_quads()
                .iter()
                .find(|d| d.texture == 25)
                .expect("the shimmer fall draws")
                .source[0]
        };
        assert_eq!(shimmer_x(&mut mgr), 16);
        for _ in 0..7 {
            mgr.update_tick();
        }
        assert_eq!(shimmer_x(&mut mgr), 16 + 32);
        for _ in 0..7 {
            mgr.update_tick();
        }
        assert_eq!(shimmer_x(&mut mgr), 16 + 64);
    }

    /// `WaterfallManager.GetAlpha` (`WaterfallManager.cs:1032-1046`): shimmer rides
    /// a flat 0.75 (`:1038`) — no wall/surface damp, no pass-alpha multiply; no
    /// `StylizeColor` case 25, so the `color5` argument's RGB is just the
    /// (unlit) light and alpha is `(int)(255 * 0.75) = 191`. The C# type-25
    /// `DrawWaterfall(int, ...)` overload DISCARDS that RGB and rebuilds the
    /// vertex colours from `Lighting.GetCornerColors` +
    /// `SetShimmerVertexColors` (`LiquidRenderer.cs:746-759`), so only the
    /// alpha is meaningful here. The `:1041-1044` tail fade still scales it.
    #[test]
    fn shimmer_alpha_is_flat_point_seven_five() {
        let mut w = World::new("test".into(), 80, 300);
        w.world_surface = 5.0;
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        let mut shimmer = Tile::default();
        shimmer.liquid = 255;
        shimmer.flags |= FLAG_LIQUID_SHIMMER;
        put(&mut w, 11, 9, shimmer);
        put(&mut w, 11, 10, shimmer);
        // A wall behind the column: the type-25 arm never takes the 0.6 damp.
        for y in 9..115 {
            let i = w.index(9, y);
            w.tiles[i].wall = 1;
            let i = w.index(10, y);
            w.tiles[i].wall = 1;
        }
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let mut alpha = [0.0f32; 15];
        alpha[0] = 0.5; // must NOT scale the typed-fall 0.75
        mgr.draw(&w, &light, &style, 0.0, &alpha, 190, 0, screen_at(0.0, 0.0), false);
        let out = mgr.take_quads();
        let quads: Vec<&WaterfallDraw> = out.iter().filter(|d| d.texture == 25).collect();
        assert!(!quads.is_empty());
        // `color` is the discarded type-25 `color5` argument (the C# overload
        // rebuilds the corners from the cell, LiquidRenderer.cs:746-759); only
        // the opacity survives here.
        assert!((quads[0].color[3] - 191.0 / 255.0).abs() < 1e-6);
        // k = 99: 0.75 * (100-99)/10 = 0.075 → (int)(255*0.075) = 19.
        let last = quads.last().unwrap();
        assert!((last.color[3] - 19.0 / 255.0).abs() < 1e-6);
    }

    /// `WaterfallManager.cs:971-987`: the `DrawWaterfall(int, ...)` overload
    /// receives the walked cell `(num13, num14)` and `GetAlpha`'s opacity —
    /// the shimmer consumer's `GetCornerColors(x, y)` /
    /// `SetShimmerVertexColors(..., opacity, x, y)` inputs. Every quad of a
    /// step carries that step's cell, captured before the cell advances.
    #[test]
    fn shimmer_quads_carry_the_walked_cell_and_opacity() {
        // A tall world so the fall walks the full 100 steps (the k > 90 fade).
        let mut w = World::new("test".into(), 80, 300);
        w.world_surface = 5.0;
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        let mut shimmer = Tile::default();
        shimmer.liquid = 255;
        shimmer.flags |= FLAG_LIQUID_SHIMMER;
        put(&mut w, 11, 9, shimmer);
        put(&mut w, 11, 10, shimmer);
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false);
        let out = mgr.take_quads();
        let quads: Vec<&WaterfallDraw> = out.iter().filter(|d| d.texture == 25).collect();
        assert!(!quads.is_empty());
        // The head step walks (10,10); the bend step (9,10); the column
        // steps (9,11..59) — the g75 fixture geometry.
        assert_eq!(quads[0].cell, [10, 10]);
        assert_eq!(quads[0].opacity, 0.75);
        // k = 99: 0.75 * (100-99)/10 = 0.075 — the overload's opacity is the
        // FADED GetAlpha result, captured per step.
        assert!((quads.last().unwrap().opacity - 0.075).abs() < 1e-6);
        let col9: Vec<&WaterfallDraw> = quads.iter().copied().filter(|q| q.cell[0] == 9).collect();
        assert!(!col9.is_empty());
        assert!(col9.iter().all(|q| q.cell[1] >= 10));
    }

    /// `WaterfallManager.AddLight` case 25 (`WaterfallManager.cs:1153-1161`):
    /// the shimmer fall DOES emit light — `num = 0.7 + (270-mouseTextColor)/900`,
    /// green `(0.7 + (270-mtc)/125) * 0.25` — while both ambience scans still
    /// exclude it (`:685` kind-1 arm, `:709`'s verbatim `num12 != 25`).
    #[test]
    fn shimmer_falls_emit_light_but_feed_neither_ambience_scan() {
        let w = shimmer_spout_world();
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let screen = screen_at(168.0 - 320.0, 168.0 - 320.0);
        let (lights, water_scan, lava_scan) =
            mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 255, 0, screen, false);
        assert!(!lights.is_empty(), "case 25 lights every walked cell");
        // mouseTextColor 255: num = 0.7 + 15/900, num2 = 0.7 + 15/125.
        let n = 0.7f32 + 15.0 / 900.0;
        let n2 = 0.7f32 + 15.0 / 125.0;
        let expected = [n * 0.6, n2 * 0.25, n * 0.9];
        for (a, b) in lights[0].rgb.iter().zip(expected.iter()) {
            assert!((a - b).abs() < 1e-6, "{} vs {}", a, b);
        }
        assert_eq!(water_scan, AmbientScan::default());
        assert_eq!(lava_scan, AmbientScan::default());
    }

    /// `WaterfallManager.cs:220-235`: the sand fountain (tile 460) spawns a
    /// type-22 fall one row below when the cell underneath is open — the
    /// third member of the `:709` exclusion list (11/12/22).
    #[test]
    fn sand_fountain_tile_460_drops_below() {
        let mut w = world_with_air();
        put(&mut w, 10, 10, stone(460));
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert_eq!(mgr.entries(), vec![(10, 11, 22)]);
        // A solid cell underneath blocks the spawn (`:228`).
        let mut w2 = world_with_air();
        put(&mut w2, 10, 10, stone(460));
        put(&mut w2, 10, 11, stone(1));
        let mut mgr2 = WaterfallManager::new();
        mgr2.find_waterfalls(&w2, [5, 5, 20, 20], true);
        assert!(mgr2.entries().is_empty());
    }

    /// The sand-fall draw arm (`WaterfallManager.cs:364-525`): type 22 draws
    /// ONE sheet (texture 22, no background — `:478-480`), even columns lead
    /// the snow frame by 3 (`:391-397`), odd columns ride it raw (`:428-430`),
    /// the last 8 steps fade (`:468-473`), and the walk zeroes `stopAtStep`
    /// (`:524`) so the next pass's `:381` cull skips the fall.
    #[test]
    fn sand_fall_draws_one_sheet_with_the_even_column_lead_and_fade() {
        // A tall world so the sand walk reaches its full num22 = 100/2 = 50
        // steps (the 60-row fixture stops at the world edge after 49). The
        // head row 11 stays ABOVE worldSurface 30 so GetAlpha's default arm
        // rides the undamped 1.0 (a wall-free cell).
        let mut w = World::new("test".into(), 80, 200);
        w.world_surface = 30.0;
        put(&mut w, 10, 10, stone(460));
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        // 4 ticks: snowFrameCounter > 3 once → snowFrameForeground = 1.
        for _ in 0..4 {
            mgr.update_tick();
        }
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false);
        let out = mgr.take_quads();
        let sand: Vec<&WaterfallDraw> = out.iter().filter(|d| d.texture == 22).collect();
        assert!(!sand.is_empty());
        // No background sheet for the sand fall (the 26/11 arms draw two).
        assert!(out.iter().all(|d| d.texture == 22));
        // Even column 10: num23 = snowFrameForeground + 3 = 4 → x = 4*18.
        assert_eq!(sand[0].source, [4 * 18, 0, 16, 16]);
        // Head colour: unlit RGB 0, alpha = the rain arm's 0.6 tint
        // (`color * num25`, `WaterfallManager.cs:463` — the rain/sand arms
        // never run `GetAlpha`; that 0.6 is the sprite tint, NOT the wall
        // damp). The fade tail (`j > num22 - 8`) scales it further:
        // `num25 *= (num22 - j) / 8`.
        assert_eq!(sand[0].color[3], 0.6);
        assert!(sand.last().unwrap().color[3] < sand[0].color[3]);
        // Exact tail value (`WaterfallManager.cs:468-473`): j = 49 of 50 ->
        // num25 = 0.6 * (50-49)/8 = 0.075 -> (int)(255 * 0.075) = 19.
        assert_eq!(sand.last().unwrap().color[3], 19.0 / 255.0);
        // `:524` stopAtStep = 0 → the `:381` cull skips the fall in the NEXT
        // PASS of the same Draw() (Draw()'s `:1168-1171` entry reset restores
        // it next frame). Two active water-style passes must draw the sand
        // fall ONCE, not twice.
        let mut two = [0.0f32; 15];
        two[0] = 1.0;
        two[2] = 1.0;
        mgr.draw(&w, &light, &style, 0.0, &two, 190, 0, screen_at(0.0, 0.0), false);
        let twice = mgr.take_quads();
        assert_eq!(twice.len(), out.len(), "the second pass skips the rain arm");
        // Odd column 11: num23 = snowFrameForeground raw = 1 → x = 18.
        let mut w2 = world_with_air();
        put(&mut w2, 11, 10, stone(460));
        let mut mgr2 = WaterfallManager::new();
        mgr2.find_waterfalls(&w2, [5, 5, 20, 20], true);
        for _ in 0..4 {
            mgr2.update_tick();
        }
        mgr2.draw(&w2, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false);
        let out2 = mgr2.take_quads();
        assert_eq!(out2[0].source, [18, 0, 16, 16]);
    }

    /// `WaterfallManager.GetAlpha`'s default arm (`WaterfallManager.cs:1039`):
    /// an Echo-coated wall (`invisibleWall()`) or the glass wall 318 skips the
    /// 0.6 damp above `worldSurface` — unless the `_shouldShowInvisible...`
    /// latch (`:1167`, `Main.ShouldShowInvisibleBlocksAndWalls`) is on.
    #[test]
    fn echo_and_glass_walls_skip_the_get_alpha_damp_until_the_latch() {
        let build = |wall: u16, echo: bool| {
            let mut w = world_with_air();
            w.world_surface = 30.0; // the head row 10 is ABOVE the surface
            let mut brick = stone(2);
            brick.flags |= FLAG_HALF_BRICK;
            put(&mut w, 10, 10, brick);
            put_liquid(&mut w, 11, 9, 255);
            put_liquid(&mut w, 11, 10, 255);
            let i = w.index(10, 10);
            w.tiles[i].wall = wall;
            if echo {
                w.set_invisible_wall(10, 10, true);
            }
            w
        };
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let head_alpha = |w: &World, latch: bool| -> f32 {
            let mut mgr = WaterfallManager::new();
            mgr.find_waterfalls(w, [5, 5, 20, 20], true);
            mgr.set_show_invisible(latch);
            mgr.draw(w, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false);
            mgr.take_quads()
                .iter()
                .find(|d| d.texture == 0 && d.pos == [160.0, 160.0])
                .expect("the head quad draws")
                .color[3]
        };
        // Plain wall: the 0.6 damp → (int)(255*0.6) = 153.
        assert!((head_alpha(&build(1, false), false) - 153.0 / 255.0).abs() < 1e-6);
        // Echo-coated wall: no damp → alpha 1.0.
        assert_eq!(head_alpha(&build(1, true), false), 1.0);
        // Glass wall 318: no damp either.
        assert_eq!(head_alpha(&build(318, false), false), 1.0);
        // The latch restores the damp for both.
        assert!((head_alpha(&build(1, true), true) - 153.0 / 255.0).abs() < 1e-6);
        assert!((head_alpha(&build(318, false), true) - 153.0 / 255.0).abs() < 1e-6);
    }

    /// `WorldGen.SolidTile` reads `nactive()` (`WorldGen.cs:70717-70734`,
    /// nactive check at `:70725`; `Tile.cs:240-247`): an actuated (framed-off) stone on the dry side of
    /// the spout is NOT solid, so `FindWaterfalls`' `:179` dry-side test
    /// passes and the spout is found. (The old port's `active()`-only check
    /// treated the actuated stone as solid and dropped the fall.)
    #[test]
    fn an_actuated_dry_side_still_admits_the_spout() {
        let mut w = world_with_air();
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        put_liquid(&mut w, 11, 9, 255);
        put_liquid(&mut w, 11, 10, 255);
        let mut ghost = stone(1);
        ghost.flags |= FLAG_INACTIVE;
        put(&mut w, 9, 10, ghost);
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        assert_eq!(mgr.entries(), vec![(10, 10, 0)]);
    }

    /// The walk's solid-break (`WaterfallManager.cs:555`) reads `nactive()`
    /// too: an actuated stone in the fall's column does not stop the walk —
    /// the quads continue below it.
    #[test]
    fn an_actuated_stone_in_the_column_does_not_stop_the_walk() {
        let mut w = world_with_air();
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        put_liquid(&mut w, 11, 9, 255);
        put_liquid(&mut w, 11, 10, 255);
        // The bent column is x = 9 (the g75 fixture); actuate (9, 20).
        let mut ghost = stone(1);
        ghost.flags |= FLAG_INACTIVE;
        put(&mut w, 9, 20, ghost);
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false);
        let out = mgr.take_quads();
        // Quads below row 20 prove the walk passed the actuated stone.
        assert!(
            out.iter().any(|d| d.cell == [9, 25]),
            "the walk continues past the actuated stone"
        );
    }

    // ---- W4-g73 closeout: the per-fountain-type frame tables (census rows
    // 196/460/717 → waterfall types 11/22/26) ----

    /// `WaterfallManager.UpdateFrame` (`WaterfallManager.cs:279-322`): the
    /// three rain-family counters advance at their OWN rates — rain fg every
    /// tick / bg every 3rd descending (`:279-296`), lava-rain fg only on
    /// counter 1 and 3 / bg every 4th descending (`:297-314`), snow fg every
    /// 4th ascending (`:315-322`). Hand-replayed tick traces from all-zero.
    #[test]
    fn the_fountain_frame_counters_ride_their_own_rates() {
        let mut mgr = WaterfallManager::new();
        for _ in 0..3 {
            mgr.update_tick();
        }
        // Rain: fg = tick mod 8; bg descends on every 3rd tick (0 → 7).
        assert_eq!((mgr.rain_frame_foreground, mgr.rain_frame_background), (3, 7));
        mgr.update_tick();
        // Lava rain: ticks 1+3 bumped fg (2), tick 4 reset the counter and
        // dropped bg to 7. Snow: tick 4 bumped fg once.
        assert_eq!(
            (mgr.lava_rain_frame_foreground, mgr.lava_rain_frame_background),
            (2, 7)
        );
        assert_eq!(mgr.snow_frame_foreground, 1);
        for _ in 0..4 {
            mgr.update_tick();
        }
        // 8 ticks: rain fg 8 → 0, bg descended twice (ticks 3+6: 0 → 7 → 6).
        assert_eq!((mgr.rain_frame_foreground, mgr.rain_frame_background), (0, 6));
        // Lava rain: the second 4-tick cycle adds 2 fg (4) and one bg drop (6).
        assert_eq!(
            (mgr.lava_rain_frame_foreground, mgr.lava_rain_frame_background),
            (4, 6)
        );
        // Snow: 8/4 = 2.
        assert_eq!(mgr.snow_frame_foreground, 2);
    }

    /// The lava-fountain draw arm (`WaterfallManager.cs:481-484`): type 26
    /// draws TWO sheets — the background texture 27 at 0.4 × the fade and the
    /// foreground texture 26 at 0.9 × the fade, both with the flat
    /// `Color(255,255,255,127)` tint (`:463`), and every cell seeds `AddLight`
    /// case 26 (`:464`/`:1082-1090`: `(0.55 + (270-mouseText)/900) * 0.6`).
    /// Even columns lead the lava-rain frames by 3/2 (`:398-408`), odd columns
    /// ride them raw (`:431-433`). (W4-g75 final sweep `f4e3071f`, folded;
    /// replaces the closeout's duplicate draft.)
    ///
    /// FOLD CORRECTION (C# re-verification): `f4e3071f`'s draft asserted
    /// `water_scan.strength > 0` for this fixture, but the type-26 arm
    /// `continue`s at `:525` BEFORE the typed-walk scan block (`:685-729`) —
    /// the rain-arm falls (11/22/26 alike) feed NEITHER ambience triple from
    /// their own draw arm. The `:709` list's omission of 26 only matters for
    /// a fall CONVERTED to a non-excluded type mid-walk (`:663-677`). The
    /// corrected assertions keep every other hand-replay; recorded in
    /// ANALYSIS "W4-g73 FALLS CLOSEOUT".
    #[test]
    fn lava_fountain_draws_the_two_sheet_pair_and_lights_every_cell() {
        let mut w = World::new("test".into(), 80, 200);
        w.world_surface = 30.0;
        put(&mut w, 10, 10, stone(717));
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        // 4 ticks: lavaRainFrameCounter cycles 1,2,3,0 → foreground advances
        // on 1 and 3 → 2; background decrements once → 7.
        for _ in 0..4 {
            mgr.update_tick();
        }
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let (lights, water_scan, lava_scan) = mgr.draw(
            &w, &light, &style, 0.0, &active_alpha(), 255, 0, screen_at(0.0, 0.0), false,
        );
        let out = mgr.take_quads();
        assert_eq!(out.len(), 50, "num22 = 100/4 = 25 steps x two sheets");
        let fg: Vec<&WaterfallDraw> = out.iter().filter(|d| d.texture == 26).collect();
        let bg: Vec<&WaterfallDraw> = out.iter().filter(|d| d.texture == 27).collect();
        assert!(!fg.is_empty() && fg.len() == bg.len(), "the pair draws together");
        // Even column 10: num23 = 2 + 3 = 5 → x = 90; num24 = 7 + 2 = 9 > 7
        // → 1 → x = 18.
        assert_eq!(fg[0].source, [5 * 18, 0, 16, 16]);
        assert_eq!(bg[0].source, [18, 0, 16, 16]);
        // The background quad comes FIRST (`:482` before `:483`); head row
        // 11 is odd → pos = (x*16+8, y*16+8) - origin (8,8).
        assert_eq!(out[0].texture, 27);
        assert_eq!(out[0].pos, [160.0, 176.0]);
        // The flat white-127 tint scaled by 0.9 / 0.4 (`:459-475`): the head
        // cell (j = 0, no fade) keeps RGB (int)(255*0.9) = 229 / 102 and
        // alpha (int)(127*0.9) = 114 / 50 — the XNA byte multiply truncates
        // each channel independently.
        assert_eq!(fg[0].color, [229.0 / 255.0, 229.0 / 255.0, 229.0 / 255.0, 114.0 / 255.0]);
        assert_eq!(bg[0].color, [102.0 / 255.0, 102.0 / 255.0, 102.0 / 255.0, 50.0 / 255.0]);
        // The last step (j = 24) fades by (25-24)/8 = 0.125:
        // (int)(255*0.9*0.125) = 28, (int)(127*0.9*0.125) = 14.
        assert_eq!(fg.last().unwrap().color[0], 28.0 / 255.0);
        assert_eq!(fg.last().unwrap().color[3], 14.0 / 255.0);
        // AddLight case 26 on every walked cell: (0.55 + 15/900) * 0.6.
        assert_eq!(lights.len(), 25);
        let n = (0.55 + 15.0 / 900.0) * 0.6;
        assert!(lights.iter().any(|l| l.x == 10 && l.y == 11
            && (l.rgb[0] - n).abs() < 1e-6
            && (l.rgb[1] - n * 0.3).abs() < 1e-6
            && (l.rgb[2] - n * 0.1).abs() < 1e-6));
        // The rain arm `continue`s at `:525` before the typed-walk scan
        // (`:685-729`): type 26 feeds NEITHER triple from its own draw arm.
        assert_eq!(water_scan, AmbientScan::default(), "the rain arm never reaches the scan");
        assert_eq!(lava_scan, AmbientScan::default());
    }

    /// The rain-fountain draw arm (`WaterfallManager.cs:410-421`/`:485-488`):
    /// type 11 draws the background `waterfallTexture[12]` then the foreground
    /// `[11]`, tinted by the cell's LIGHT colour at 0.6/0.3 (no fixed white,
    /// no `AddLight`); the even column leads the rain counters by 3/2, the
    /// odd column rides them raw (`:435-438`).
    #[test]
    fn rain_fountain_draws_two_lit_sheets_with_the_even_column_lead() {
        let mut w = world_with_air();
        put(&mut w, 12, 8, stone(196));
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        // 6 ticks: rain fg 6, bg 6 (the counter trace above).
        for _ in 0..6 {
            mgr.update_tick();
        }
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let (lights, _, _) =
            mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false);
        let out = mgr.take_quads();
        assert_eq!(out.len(), 50, "num22 = 100/4 = 25 steps x two sheets");
        // Even column 12: num23 = 6+3 = 9 → 1; num24 = 6+2 = 8 → 0.
        assert_eq!(out[0].texture, 12);
        assert_eq!(out[0].source, [0, 0, 16, 16]);
        assert_eq!(out[1].texture, 11);
        assert_eq!(out[1].source, [18, 0, 16, 16]);
        // Unlit cell: RGB 0; alpha (int)(255*0.6) = 153 / (int)(255*0.3) = 76.
        assert_eq!(out[1].color, [0.0, 0.0, 0.0, 153.0 / 255.0]);
        assert_eq!(out[0].color, [0.0, 0.0, 0.0, 76.0 / 255.0]);
        // No AddLight for the rain arm (only 26 lights, `:461-464`).
        assert!(lights.is_empty());
        // Odd column 13: raw counters — fg 6 → 6*18, bg 6 → 6*18.
        let mut w2 = world_with_air();
        put(&mut w2, 13, 8, stone(196));
        let mut mgr2 = WaterfallManager::new();
        mgr2.find_waterfalls(&w2, [5, 5, 20, 20], true);
        for _ in 0..6 {
            mgr2.update_tick();
        }
        mgr2.draw(&w2, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false);
        let out2 = mgr2.take_quads();
        assert_eq!(out2[0].source, [6 * 18, 0, 16, 16]);
        assert_eq!(out2[1].source, [6 * 18, 0, 16, 16]);
    }

    /// The disco fall (tile 160 → type 2, `WaterfallManager.cs:665-666`)
    /// reads the SHARED `Main.DiscoR/G/B` statics, not a manager-local cycle:
    /// `StylizeColor` case 2 (`:1011-1014`) and `AddLight` case 2 (`:1091-1096`).
    /// The app latches them via `set_disco_rgb` (the `set_show_invisible`
    /// pattern); the fixture puts the disco ball under the bent column so
    /// the cell above it converts (`num34 = tile5.type`, `:654-661`).
    /// (W4-g75 final sweep `d118f7ba`, folded.)
    #[test]
    fn the_disco_fall_reads_the_shared_disco_latch() {
        let mut w = world_with_air(); // world_surface = 10
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        put_liquid(&mut w, 11, 9, 255);
        put_liquid(&mut w, 11, 10, 255);
        // The bent column is x = 9; the ball at (9, 12) converts cell (9, 11).
        put(&mut w, 9, 12, stone(160));
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.set_disco_rgb([255, 0, 0]);
        let light = LightMap::new(); // unlit: StylizeColor case 2 replaces RGB
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let (lights, _, _) = mgr.draw(
            &w, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false,
        );
        let out = mgr.take_quads();
        let disco = out
            .iter()
            .find(|d| d.texture == 2 && d.cell == [9, 11])
            .expect("the cell above the disco ball converts to type 2");
        // GetAlpha's default arm: y = 11 >= worldSurface 10 → 0.6 damp;
        // StylizeColor case 2: (int)(255 * 0.6) = 153 on the latched red.
        assert!((disco.color[0] - 153.0 / 255.0).abs() < 1e-6);
        assert_eq!(disco.color[1], 0.0);
        assert_eq!(disco.color[2], 0.0);
        // AddLight case 2 (`:1091-1096`): DiscoR/255 * 0.2. The C# `AddLight` runs
        // at the TOP of the step (`:548`), BEFORE the `:663-677` conversion —
        // so the converted cell (9, 11) DRAWS type 2 but lights with its OLD
        // type 0 (no source). The ball's kind 160 IS solid
        // (`Main.tileSolid[160] = true`, `Main.cs:7733`), so the solid
        // `tile5` turns the walk's lean LEFT: the next step is (8, 11), whose
        // AddLight is the first to see num12 = 2, and the latched colour
        // lands there (column 8 then continues down).
        assert!(
            lights.iter().any(|l| l.x == 8 && l.y == 11
                && (l.rgb[0] - 0.2).abs() < 1e-6 && l.rgb[1] == 0.0 && l.rgb[2] == 0.0),
            "the disco cell lights with the latched colour"
        );
        // A new latch re-tints the next pass (the cycle lives in the app).
        // `draw`'s head re-arms stop_at_step for every fall (:1168-1171), so
        // the second pass walks the same cells without a rescan.
        mgr.set_disco_rgb([0, 255, 0]);
        mgr.draw(&w, &light, &style, 0.0, &active_alpha(), 190, 0, screen_at(0.0, 0.0), false);
        let out = mgr.take_quads();
        let disco = out
            .iter()
            .find(|d| d.texture == 2 && d.cell == [9, 11])
            .expect("the disco cell still converts");
        assert_eq!(disco.color[0], 0.0);
        assert!((disco.color[1] - 153.0 / 255.0).abs() < 1e-6);
    }

    /// `WaterfallManager.UpdateFrame` (`WaterfallManager.cs:257-323`) has NO
    /// disco arm — the C# manager carries no `DiscoR/G/B` state at all;
    /// `Main.DoUpdate_AnimateDiscoRGB` (`Main.cs:19871-19928`) owns the cycle
    /// and the manager only reads the statics. The port's `update_tick` must
    /// not advance a private cycle (the old port did, out of phase with the
    /// app's shared one); the init value is `Main.Initialize`'s `DiscoR = 255`
    /// (`Main.cs:66780`). (W4-g75 final sweep `d118f7ba`, folded.)
    #[test]
    fn update_tick_does_not_cycle_the_disco_rgb() {
        let mut mgr = WaterfallManager::new();
        assert_eq!(mgr.disco_rgb(), [255, 0, 0], "Main.Initialize's DiscoR");
        for _ in 0..300 {
            mgr.update_tick();
        }
        assert_eq!(mgr.disco_rgb(), [255, 0, 0], "no manager-local cycle");
        // Only the app's latch moves the values.
        mgr.set_disco_rgb([10, 20, 30]);
        assert_eq!(mgr.disco_rgb(), [10, 20, 30]);
    }

    /// C1102: the draw collection buffers live in the manager and
    /// `take_quads` clears in place, so consecutive frames reuse the same quad
    /// and light allocations instead of regrowing from zero.
    #[test]
    fn a5_c1102_draw_reuses_resident_quad_and_light_buffers() {
        let mut w = world_with_air();
        let mut brick = stone(2);
        brick.flags |= FLAG_HALF_BRICK;
        put(&mut w, 10, 10, brick);
        let mut lava = Tile::default();
        lava.liquid = 255;
        lava.flags |= FLAG_LIQUID_LAVA;
        put(&mut w, 11, 9, lava);
        put(&mut w, 11, 10, lava);
        let mut mgr = WaterfallManager::new();
        mgr.find_waterfalls(&w, [5, 5, 20, 20], true);
        mgr.update_tick();
        let light = LightMap::new();
        let style = LightStyle::for_mode(crate::lighting::LightMode::Color);
        let alpha = {
            let mut a = [0.0f32; 15];
            a[0] = 1.0;
            a
        };
        let screen = ScreenInfo { position: [0.0, 0.0], width: 640.0, height: 640.0 };
        let (lights1, _, _) = mgr.draw(&w, &light, &style, 0.0, &alpha, 255, 0, screen, false);
        assert!(!lights1.is_empty(), "the lava spout emits AddLight rows");
        let quads_cap = mgr.pending_quads.capacity();
        let lights_cap = mgr.pending_lights.capacity();
        let quads_ptr = mgr.pending_quads.as_ptr();
        let lights_ptr = mgr.pending_lights.as_ptr();
        assert!(quads_cap > 0 && lights_cap > 0);
        let quads1 = mgr.take_quads();
        assert!(!quads1.is_empty());
        assert!(mgr.pending_quads.is_empty());
        assert!(mgr.take_quads().is_empty(), "take_quads drains the list");
        assert_eq!(mgr.pending_quads.capacity(), quads_cap, "capacity survives take_quads");
        assert_eq!(mgr.pending_quads.as_ptr(), quads_ptr);
        // Second identical frame reuses both resident allocations.
        let (lights2, _, _) = mgr.draw(&w, &light, &style, 0.0, &alpha, 255, 0, screen, false);
        assert_eq!(mgr.pending_quads.as_ptr(), quads_ptr, "quad buffer reused");
        assert_eq!(mgr.pending_lights.as_ptr(), lights_ptr, "light buffer reused");
        assert_eq!(mgr.pending_quads.capacity(), quads_cap);
        assert_eq!(mgr.pending_lights.capacity(), lights_cap);
        assert_eq!(lights1, lights2);
        let quads2 = mgr.take_quads();
        assert_eq!(quads1, quads2, "same seed/state draws the same quads");
        let src = include_str!("mod.rs").replace("\r\n", "\n");
        let prod = src.split("#[cfg(test)]").next().expect("production section");
        assert!(!prod.contains("let mut quads = Vec::new();"));
        assert!(!prod.contains("let mut lights = Vec::new();"));
        let take = prod
            .find("pub fn take_quads(")
            .expect("take_quads");
        let take = &prod[take..];
        let take = &take[..take.find("\n    }").expect("take_quads end")];
        assert!(
            !take.contains("std::mem::take(&mut self.pending_quads)")
                && take.contains("self.pending_quads.clear()"),
            "take_quads clears the resident buffer in place"
        );
    }
}
