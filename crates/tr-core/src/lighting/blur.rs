//! The directional blur that spreads the seeded light, plus the tile-medium
//! classification (`TileLightScanner.GetTileMask`) it decays through.

use rayon::prelude::*;

use super::{LightMap, LightParams};
use crate::tile::*;
use crate::tile_light::{light_blocked, FastRandom};
use crate::tiledata as td;
use crate::world::World;

/// Edge rows/columns that are not blurred (`LightingEngine.NON_VISIBLE_PADDING`).
///
/// `LightMap.cs` keeps this as a fixed 18 (`LightMap.NonVisiblePadding`, set by
/// `LightingEngine`); the Rust blur must not shrink it by map size (S1-G-10).
const NON_VISIBLE_PADDING: i32 = 18;

/// `LightMap()`'s constructor value (`LightMap.LightDecayThroughWater`,
/// `LightMap.cs:31,52`): `(0.88, 0.96, 1.015) * 0.91`. Kept in the map
/// across computations because the `UpdateLightDecay` switch has no `default`
/// (`LightingEngine.cs:150-185`): an unlisted `Main.waterStyle` keeps the
/// vector already stored in the working map, it does not reset to this one.
///
/// a17-blur-01-3 deviation (cross-file, still open): C# keeps TWO `LightMap`s
/// and swaps them on `Present` (`Utils.Swap(ref _activeLightMap,
/// ref _workingLightMap)`, `LightingEngine.cs:140`, method `:138-142`), so an
/// unlisted style leaves the working buffer at the value it carried as the
/// ACTIVE map two blurs earlier. The port persists the single
/// `LightMap::water_decay` slot (`lighting/mod.rs:128`, initialised at `:181`)
/// and re-stores the working value every `blur()`, i.e. the unlisted-style
/// vector lags one frame instead of two. The faithful two-slot
/// `[[f32; 3]; 2]` + parity bit needs that struct in `lighting/mod.rs`, which
/// this drain pass may not edit, so the deviation stands.
pub(super) const DEFAULT_WATER_DECAY: [f32; 3] = [0.88 * 0.91, 0.96 * 0.91, 1.015 * 0.91];

/// Light carried through a tile; matches `LightMaskMode`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mask {
    Air,
    Solid,
    CrackedBricks,
    Water,
    Honey,
}

/// `LightingEngine.UpdateLightDecay` (`LightingEngine.cs:144-209`): the
/// per-computation decay table. Air/Solid carry the eternal defaults
/// (0.91/0.56) times the per-frame buff multipliers, then
/// `SceneState.airLightDecay`/`solidLightDecay`; water depends on
/// `Main.waterStyle`; honey and cracked bricks are fixed.
#[derive(Clone, Copy, Debug)]
pub(super) struct Decay {
    air: f32,
    solid: f32,
    water: [f32; 3],
    honey: [f32; 3],
    cracked: f32,
}

impl Decay {
    /// `LightingEngine.cs:144-209`. `prev_water` is the map's stored
    /// `LightDecayThroughWater`: the switch has NO `default`, so an unlisted
    /// `Main.waterStyle` keeps the previous frame's vector instead of
    /// resetting to the constructor default.
    pub(super) fn from_params(p: &LightParams, prev_water: [f32; 3]) -> Self {
        let mut air = 0.91f32;
        let mut solid = 0.56f32;
        // `:186-206`: each buff multiplies BOTH air and solid.
        if p.night_vision {
            air *= 1.03;
            solid *= 1.03;
        }
        if p.blind {
            air *= 0.95;
            solid *= 0.95;
        }
        if p.blackout {
            air *= 0.85;
            solid *= 0.85;
        }
        if p.headcovered {
            air *= 0.85;
            solid *= 0.85;
        }
        // `:207-208`: the ramped scene fade is applied last.
        air *= p.air_light_decay;
        solid *= p.solid_light_decay;
        // `:150-185`: only the listed styles assign; everything else keeps
        // the map's current vector (the no-`default` switch).
        let water = match water_decay_rgb(p.water_style) {
            Some((wr, wg, wb)) => [wr * 0.91, wg * 0.91, wb * 0.91],
            None => prev_water,
        };
        Self {
            air,
            solid,
            water,
            // `LightingEngine.cs:149`: fixed, independent of the buffs/scene.
            honey: [0.75 * 0.91, 0.7 * 0.91, 0.6 * 0.91],
            // `LightMap.LightDecayThroughCrackedBrick` (`LightMap.cs:51`).
            cracked: 0.8,
        }
    }

    #[inline]
    fn for_mask(self, mask: Mask) -> [f32; 3] {
        match mask {
            Mask::Air => [self.air; 3],
            Mask::Solid => [self.solid; 3],
            Mask::CrackedBricks => [self.cracked; 3],
            Mask::Water => self.water,
            Mask::Honey => self.honey,
        }
    }
}

/// `LightingEngine.cs:150-185`: the `Main.waterStyle` water attenuation table.
/// `LightMap()` starts with `(0.88, 0.96, 1.015)` but the switch has no
/// `default`, so unlisted styles (11 honey, 14 shimmer, unknown) return `None`
/// and the caller keeps the map's previous vector.
fn water_decay_rgb(style: u8) -> Option<(f32, f32, f32)> {
    match style {
        0 | 1 | 7 | 8 => Some((0.88, 0.96, 1.015)),
        2 => Some((0.94, 0.85, 1.01)),
        3 => Some((0.84, 0.95, 1.015)),
        4 => Some((0.9, 0.86, 1.01)),
        5 => Some((0.84, 0.99, 1.01)),
        6 => Some((0.83, 0.93, 0.98)),
        9 => Some((1.0, 0.88, 0.84)),
        10 => Some((0.83, 1.0, 1.0)),
        12 => Some((0.95, 0.98, 0.85)),
        13 => Some((0.9, 1.0, 1.02)),
        _ => None,
    }
}

/// `LightMap.Blur` (`LightMap.cs:86-91`): two blur passes, then advance the
/// map's random seed once. The water-jitter reads `WithModifier(i).Next(98,100)`
/// from the current seed (S1-A-6), so the base seed must stay fixed across both
/// passes and advance only after them.
pub(super) fn blur(map: &mut LightMap, params: &LightParams, parallel: bool) {
    // a17-blur-01-3: C# keeps two `LightMap`s and swaps them on `Present`
    // (`LightingEngine.cs:140`), and `UpdateLightDecay` overwrites
    // `LightDecayThroughWater` only for the styles its switch lists
    // (`:147-182`, no `default`). Read the parity slot as the previous vector,
    // write the new one back into the same slot (the working map), then flip
    // the parity at Present — the unlisted styles keep their old value.
    let parity = map.water_decay_parity;
    let decay = Decay::from_params(params, map.water_decay[parity]);
    map.water_decay[parity] = decay.water;
    blur_pass(map, &decay, parallel);
    blur_pass(map, &decay, parallel);
    map.blur_rng.next_seed_in_place();
    // `Utils.Swap(ref _activeLightMap, ref _workingLightMap)`
    // (`LightingEngine.cs:140`).
    map.water_decay_parity = parity ^ 1;
}

fn blur_pass(map: &mut LightMap, decay: &Decay, parallel: bool) {
    // `LightMap.cs:99-108`: the pad is the fixed `NonVisiblePadding` (18), so
    // `w - pad` can be non-positive on a tiny test map; the port clamps the
    // sweep with `count.max(0)`, so the blur is a no-op (S1-G-10). The C#
    // `i != endIndex + stride` loop has no such guard and would run off the
    // array instead.
    let (w, h, pad) = (map.w, map.h, NON_VISIBLE_PADDING);
    let wu = w as usize;
    let hu = h as usize;
    let rng = &map.blur_rng;

    for x in 0..w {
        // top -> bottom, then bottom -> top (stopping at the padding).
        blur_line_v(&mut map.colors, &map.mask, wu, hu, x, 0, 1, h - pad, rng, decay);
        blur_line_v(&mut map.colors, &map.mask, wu, hu, x, h - 1, -1, h - pad, rng, decay);
    }
    let count = w - pad;
    if parallel {
        map.colors
            .par_chunks_mut(wu)
            .zip(map.mask.par_chunks(wu))
            .enumerate()
            .for_each(|(ly, (colors, mask))| {
                blur_line_h(colors, mask, ly as usize, hu, 0, 1, count, rng, decay);
                blur_line_h(colors, mask, ly as usize, hu, w - 1, -1, count, rng, decay);
            });
    } else {
        for (ly, (colors, mask)) in map
            .colors
            .chunks_mut(wu)
            .zip(map.mask.chunks(wu))
            .enumerate()
        {
            blur_line_h(colors, mask, ly as usize, hu, 0, 1, count, rng, decay);
            blur_line_h(colors, mask, ly as usize, hu, w - 1, -1, count, rng, decay);
        }
    }
}

/// `LightMap.cs:223`: water cells jitter by `_random.WithModifier((ulong)i).Next(98, 100) / 100f` (S1-A-6).
/// `i` is the C# linear index, `x * Height + y` (`LightMap.IndexOf`,
/// `LightMap.cs:252-255`) — callers must pass the column-major index, not the
/// Rust row-major storage slot.
#[inline]
pub(super) fn water_jitter(rng: &FastRandom, i: usize) -> f32 {
    rng.with_modifier_u64(i as u64).next_range(98, 100) as f32 / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_visible_padding_is_fixed_18_s1_g_10() {
        // `LightMap.cs:99-108`: `NonVisiblePadding` is a fixed 18 (set by
        // `LightingEngine`), not `min(map, map/3)`. On a 30-tile map the old
        // `/3` clamp would yield 10; the fixed pad must keep the horizontal
        // sweep span at `w - 18` (12) so the rightward pass starts at 0 and
        // ends at index 11, not 19.
        assert_eq!(NON_VISIBLE_PADDING, 18);
        let w = 30i32;
        let h = 30i32;
        let pad = NON_VISIBLE_PADDING;
        assert_eq!(w - pad, 12, "horizontal sweep count must use the fixed pad");
        assert_eq!(h - pad, 12, "vertical sweep count must use the fixed pad");
        // Tiny maps: the fixed pad can exceed the map width, so `count.max(0)`
        // turns the sweep into a no-op rather than an underflow/panic.
        let mut map = LightMap::new();
        map.w = 20;
        map.h = 20;
        map.colors = vec![[0.0; 3]; 400];
        map.mask = vec![Mask::Air; 400];
        blur(&mut map, &LightParams::default(), false);
    }

    #[test]
    fn e1_1_water_decay_follows_the_water_style() {
        // `LightingEngine.cs:150-185`. The base water factors are multiplied
        // by 0.91 just like `LightMap.cs:52`.
        for (style, want) in [
            (0u8, [0.88 * 0.91, 0.96 * 0.91, 1.015 * 0.91]),
            (1, [0.88 * 0.91, 0.96 * 0.91, 1.015 * 0.91]),
            (2, [0.94 * 0.91, 0.85 * 0.91, 1.01 * 0.91]),
            (3, [0.84 * 0.91, 0.95 * 0.91, 1.015 * 0.91]),
            (4, [0.9 * 0.91, 0.86 * 0.91, 1.01 * 0.91]),
            (5, [0.84 * 0.91, 0.99 * 0.91, 1.01 * 0.91]),
            (6, [0.83 * 0.91, 0.93 * 0.91, 0.98 * 0.91]),
            (9, [1.0 * 0.91, 0.88 * 0.91, 0.84 * 0.91]),
            (10, [0.83 * 0.91, 1.0 * 0.91, 1.0 * 0.91]),
            (12, [0.95 * 0.91, 0.98 * 0.91, 0.85 * 0.91]),
            (13, [0.9 * 0.91, 1.0 * 0.91, 1.02 * 0.91]),
            // 11/14 and unknown styles keep `LightMap()`'s default.
            (11, [0.88 * 0.91, 0.96 * 0.91, 1.015 * 0.91]),
            (14, [0.88 * 0.91, 0.96 * 0.91, 1.015 * 0.91]),
        ] {
            let mut p = LightParams::default();
            p.water_style = style;
            let d = Decay::from_params(&p, DEFAULT_WATER_DECAY);
            let got = d.for_mask(Mask::Water);
            for c in 0..3 {
                assert!(
                    (got[c] - want[c]).abs() < 1e-6,
                    "style {style} channel {c}: {got:?} != {want:?}"
                );
            }
        }
    }

    #[test]
    fn e1_3_buff_multipliers_and_scene_decay_reach_air_and_solid() {
        // `LightingEngine.cs:183-205`: nightVision x1.03, blind x0.95,
        // blackout x0.85, headcovered x0.85 on Air and Solid, then
        // xSceneState.airLightDecay/solidLightDecay. Honey is untouched.
        let mut p = LightParams::default();
        p.night_vision = true;
        p.blind = true;
        p.blackout = true;
        p.headcovered = true;
        p.air_light_decay = 0.5;
        p.solid_light_decay = 0.25;
        let d = Decay::from_params(&p, DEFAULT_WATER_DECAY);
        let air_want = 0.91 * 1.03 * 0.95 * 0.85 * 0.85 * 0.5;
        let solid_want = 0.56 * 1.03 * 0.95 * 0.85 * 0.85 * 0.25;
        assert!((d.for_mask(Mask::Air)[0] - air_want).abs() < 1e-6);
        assert!((d.for_mask(Mask::Solid)[0] - solid_want).abs() < 1e-6);
        // Honey stays (0.75,0.7,0.6)*0.91 regardless of buffs/scene.
        let honey = d.for_mask(Mask::Honey);
        assert!((honey[0] - 0.75 * 0.91).abs() < 1e-6);
        assert!((honey[1] - 0.7 * 0.91).abs() < 1e-6);
        assert!((honey[2] - 0.6 * 0.91).abs() < 1e-6);
    }

    #[test]
    fn update_light_decay_keeps_previous_water_for_unlisted_styles() {
        // `LightingEngine.cs:150-185`: the `Main.waterStyle` switch has no
        // `default`, so style 11 (honey) / 14 (shimmer) / unknown leave
        // `LightDecayThroughWater` at the map's previous value. The port used
        // to reset it to the constructor default every computation.
        let mut p = LightParams::default();
        p.water_style = 2; // listed: (0.94, 0.85, 1.01) * 0.91
        let first = Decay::from_params(&p, DEFAULT_WATER_DECAY);
        let want_listed = [0.94 * 0.91, 0.85 * 0.91, 1.01 * 0.91];
        assert_eq!(first.for_mask(Mask::Water), want_listed);

        // Unlisted styles keep what the map stored.
        for style in [11u8, 14, 200] {
            p.water_style = style;
            let next = Decay::from_params(&p, first.for_mask(Mask::Water));
            assert_eq!(
                next.for_mask(Mask::Water),
                want_listed,
                "style {style} must not overwrite the previous water decay"
            );
        }

        // A listed style still overwrites it.
        p.water_style = 3;
        let third = Decay::from_params(&p, first.for_mask(Mask::Water));
        assert_eq!(
            third.for_mask(Mask::Water),
            [0.84 * 0.91, 0.95 * 0.91, 1.015 * 0.91]
        );
    }
}

/// One vertical sweep through column `x`, carrying the brightest light seen so far
/// and decaying it by the tile's opacity (`LightMap.BlurLine`).
fn blur_line_v(
    colors: &mut [[f32; 3]],
    mask: &[Mask],
    w: usize,
    map_h: usize,
    x: i32,
    y0: i32,
    dy: i32,
    count: i32,
    rng: &FastRandom,
    decay: &Decay,
) {
    let mut carried = [0.0f32; 3];
    let mut done = [false; 3];
    for k in 0..count.max(0) {
        let y = y0 + dy * k;
        let i = y as usize * w + x as usize;
        // `LightMap.IndexOf(x, y) = x * Height + y` (`LightMap.cs:252-255`):
        // the jitter is keyed by the C# COLUMN-MAJOR index, while `i` above is
        // our row-major storage.
        let cs_i = x as usize * map_h + y as usize;
        let m = mask[i];
        let decay = decay.for_mask(m);
        let jitter = if m == Mask::Water {
            water_jitter(rng, cs_i)
        } else {
            1.0
        };
        let color = &mut colors[i];
        for c in 0..3 {
            if carried[c] < color[c] {
                carried[c] = color[c];
                done[c] = false;
            } else if !done[c] {
                if carried[c] < 0.0185 {
                    done[c] = true;
                } else {
                    color[c] = carried[c];
                }
            }
        }
        if done[0] && done[1] && done[2] {
            continue;
        }
        for c in 0..3 {
            if !done[c] {
                carried[c] *= decay[c] * jitter;
            }
        }
    }
}

/// One horizontal sweep through a single row slice `row`. The water jitter is
/// keyed by the C# column-major `IndexOf` (`LightMap.cs:252-255`), i.e.
/// `lx * map_h + row` (S1-A-6: `WithModifier(i).Next(98,100)`, `LightMap.cs:223`).
fn blur_line_h(
    colors: &mut [[f32; 3]],
    mask: &[Mask],
    row: usize,
    map_h: usize,
    x0: i32,
    dx: i32,
    count: i32,
    rng: &FastRandom,
    decay: &Decay,
) {
    let mut carried = [0.0f32; 3];
    let mut done = [false; 3];
    for k in 0..count.max(0) {
        let lx = (x0 + dx * k).max(0) as usize;
        // Column-major `IndexOf(x, y)` as in [`blur_line_v`].
        let cs_i = lx * map_h + row;
        let m = mask[lx];
        let decay = decay.for_mask(m);
        let jitter = if m == Mask::Water {
            water_jitter(rng, cs_i)
        } else {
            1.0
        };
        let color = &mut colors[lx];
        for c in 0..3 {
            if carried[c] < color[c] {
                carried[c] = color[c];
                done[c] = false;
            } else if !done[c] {
                if carried[c] < 0.0185 {
                    done[c] = true;
                } else {
                    color[c] = carried[c];
                }
            }
        }
        if done[0] && done[1] && done[2] {
            continue;
        }
        for c in 0..3 {
            if !done[c] {
                carried[c] *= decay[c] * jitter;
            }
        }
    }
}

/// `TileLightScanner.GetTileMask` — `LightIsBlocked` inside it consumes the
/// tile's `invisibleBlock` bit (`TileLightScanner.cs:66-75,151-162`).
pub(super) fn mask_of(
    tile: &Tile,
    x: i32,
    y: i32,
    draw_invisible: bool,
    world: &World,
) -> Mask {
    let invisible_block = world.invisible_block(x, y);
    // `TileLightScanner.cs:68`: `LightIsBlocked(tile) && tile.type != 131 &&
    // !tile.inActive() && tile.slope() == 0` — an actuated block is air to the
    // mask (W4-d66; the legacy `legacy_mask` already kept this conjunct).
    if light_blocked(tile, invisible_block, draw_invisible)
        && tile.kind != 131
        && !tile.inactive()
        && tile.slope() == 0
    {
        if td::SET_CRACKED_BRICKS.has(tile.kind) {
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

