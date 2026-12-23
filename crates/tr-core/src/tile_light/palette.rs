//! Colour tables and the per-tile random source used by the tile-light scanner.
//!
//! These are the leaf pieces of `Terraria.Graphics.Light.TileLightScanner`: the
//! `FastRandom` stream, the torch palette, the HSL/paint helpers and the shimmer
//! wave. `scanner.rs` is the dispatch over tile kinds; everything here is a pure
//! function of its inputs.

use crate::lighting::LightParams;

/// `Main.cageFrames`.
pub const CAGE_FRAMES: usize = 25;

/// `Terraria.Utilities.FastRandom`, the scanner's per-tile random source.
///
/// `TileLightScanner` keeps one `FastRandom` that is re-seeded every frame
/// (`Update()` → `NextSeed()`, `TileLightScanner.cs:58`), then derives a per-tile
/// stream with `WithModifier(x, y)` (`TileLightScanner.cs:91`). That is what makes
/// torch light jitter per tile instead of pulsing uniformly.
#[derive(Clone, Copy, Debug)]
pub struct FastRandom {
    pub seed: u64,
}

impl FastRandom {
    const MULTIPLIER: u64 = 25214903917;
    const ADD: u64 = 11;
    const MASK: u64 = 281474976710655;

    pub fn new(seed: u64) -> Self {
        Self { seed }
    }

    #[inline]
    fn next_seed(seed: u64) -> u64 {
        seed.wrapping_mul(Self::MULTIPLIER).wrapping_add(Self::ADD) & Self::MASK
    }

    /// `FastRandom.NextSeed` (`FastRandom.cs:42`).
    pub fn next_seed_in_place(&mut self) {
        self.seed = Self::next_seed(self.seed);
    }

    /// `FastRandom.WithModifier(int x, int y)` (`FastRandom.cs:32`).
    pub fn with_modifier(&self, x: i32, y: i32) -> Self {
        let modifier = (x as i64 as u64)
            .wrapping_add(2654435769)
            .wrapping_add((y as i64 as u64) << 6)
            .wrapping_add((y as i64 as u64) >> 2);
        self.with_modifier_u64(modifier)
    }

    /// `FastRandom.WithModifier(ulong modifier)` (`FastRandom.cs:27`): the
    /// modifier advanced once, then XORed into the current seed — the hive-wide
    /// re-seed the `DesertHive` carve opens with (`DesertHive.cs:226`) and the
    /// granite biome's (`GraniteBiome.cs:298`).
    pub fn with_modifier_u64(&self, modifier: u64) -> Self {
        Self {
            seed: Self::next_seed(modifier) ^ self.seed,
        }
    }

    /// `FastRandom.NextBits` (`FastRandom.cs:47`).
    #[inline]
    fn next_bits(&mut self, bits: u32) -> i32 {
        self.seed = Self::next_seed(self.seed);
        (self.seed >> (48 - bits)) as i32
    }

    /// `FastRandom.NextFloat` (`FastRandom.cs:53`).
    pub fn next_float(&mut self) -> f32 {
        self.next_bits(24) as f32 * 5.9604645e-8
    }

    /// `FastRandom.NextDouble` (`FastRandom.cs:58`): the f32 quirk kept
    /// verbatim — the 32-bit draw widens through `float` (so it can read
    /// negative) and scales by 2^-31, the C#'s `4.656613E-10f`.
    pub fn next_double(&mut self) -> f64 {
        (self.next_bits(32) as f32 * f32::from_bits(0x3000_0000)) as f64
    }

    /// `FastRandom.Next(int max)` (`FastRandom.cs:63-76`): uniform in `0..max`.
    /// `Next(min, max)` is `Next(max - min) + min` (`:78-81`), so this is the
    /// same draw as [`Self::next_range`] with `min = 0`.
    pub fn next(&mut self, max: i32) -> i32 {
        self.next_range(0, max)
    }

    /// `FastRandom.Next(int min, int max)` (`FastRandom.cs:80`, the
    /// `Next(max - min) + min` overload).
    pub fn next_range(&mut self, min: i32, max: i32) -> i32 {
        let range = max - min;
        if range == 0 {
            // `FastRandom.Next(0)` still evaluates its fast path's argument
            // `(long)max * NextBits(31)` (`FastRandom.cs:63-76`), so the
            // empty range consumes ONE 31-bit draw before returning `min`.
            // W5 arch-dead — the old early return made the stream diverge
            // from the C# on every `Next(x, x)` call.
            let _ = self.next_bits(31);
            return min;
        }
        // `if ((max & -max) == max)` — a power of two takes the fast path.
        if range & range.wrapping_neg() == range {
            return (((range as i64) * (self.next_bits(31) as i64)) >> 31) as i32 + min;
        }
        loop {
            let num = self.next_bits(31);
            let num2 = num % range;
            // C#'s unchecked arithmetic: the sum wraps past `int.MaxValue` to
            // negative exactly for the rejected draws, so the `>= 0` check
            // must wrap too (FastRandom.cs:80) — otherwise large ranges
            // (e.g. `Sandstorm.UpdateTime`'s `Next(64800)`) panic in debug.
            if num.wrapping_sub(num2).wrapping_add(range - 1) >= 0 {
                return num2 + min;
            }
        }
    }
}

/// `TorchID.TorchColor` (`TorchID.cs:164`) — base colour per torch id. Ids 7
/// (demon), 14 (disco) and 23 (shimmer) are animated and resolved by
/// [`torch_color`].
pub const TORCH_LIGHT: [[f32; 3]; 24] = [
    [1.0, 0.95, 0.8],
    [0.0, 0.1, 1.3],
    [1.0, 0.1, 0.1],
    [0.0, 1.0, 0.1],
    [0.9, 0.0, 0.9],
    [1.4, 1.4, 1.4],
    [0.9, 0.9, 0.0],
    // Demon torch: `0.5 * demonTorch + (1 - demonTorch)` / `0.3` /
    // `demonTorch + 0.5 * (1 - demonTorch)`.
    [0.8, 0.35, 0.35],
    [1.0, 1.6, 0.5],
    [0.75, 0.85, 1.4],
    [1.0, 0.5, 0.0],
    // 1.3499999f (`TorchID.cs:149`) — one f32 ULP below 1.35 (W4-d66).
    [1.4, 1.4, 0.7],
    [0.75, 1.3499999, 1.5],
    [0.95, 0.75, 1.3],
    // Disco torch: `Main.DiscoR/G/B / 255`.
    [0.85, 0.85, 0.85],
    [1.0, 0.0, 1.0],
    [1.4, 0.85, 0.55],
    [0.25, 1.3, 0.8],
    [0.95, 0.4, 1.4],
    [1.4, 0.7, 0.5],
    [1.25, 0.6, 1.2],
    [0.75, 1.45, 0.9],
    [0.3, 0.78, 1.2],
    // Shimmer torch: animated by `mouseTextColor`.
    [0.7, 0.55, 0.9],
];

/// `TorchID.TorchColor(torchID, out R, out G, out B)` (`TorchID.cs:164`), including
/// the animated providers (`DemonTorchLight`, `DiscoTorchLight`, `ShimmerTorchLight`).
pub fn torch_color(id: i32, p: &LightParams) -> [f32; 3] {
    if !(0..TORCH_LIGHT.len() as i32).contains(&id) {
        return [0.0; 3];
    }
    match id {
        7 => [
            0.5 * p.demon_torch + (1.0 - p.demon_torch),
            0.3,
            p.demon_torch + 0.5 * (1.0 - p.demon_torch),
        ],
        14 => [
            p.disco[0] as f32 / 255.0,
            p.disco[1] as f32 / 255.0,
            p.disco[2] as f32 / 255.0,
        ],
        23 => {
            // `ShimmerTorchLight`: base 0.9 with the mouseTextColor deltas.
            let mut num = 0.9 + (270.0 - p.mouse_text_color as f32) / 900.0;
            let mut num2 = 0.9 + (270.0 - p.mouse_text_color as f32) / 125.0;
            num = num.clamp(0.0, 1.0);
            num2 = num2.clamp(0.0, 1.0);
            [num * 0.9, num2 * 0.55, num * 1.2]
        }
        _ => TORCH_LIGHT[id as usize],
    }
}

/// `Main.hue2rgb`.
fn hue2rgb(mut c: f64, t1: f64, t2: f64) -> f64 {
    if c < 0.0 {
        c += 1.0;
    }
    if c > 1.0 {
        c -= 1.0;
    }
    if 6.0 * c < 1.0 {
        return t1 + (t2 - t1) * 6.0 * c;
    }
    if 2.0 * c < 1.0 {
        return t2;
    }
    if 3.0 * c < 2.0 {
        return t1 + (t2 - t1) * (2.0 / 3.0 - c) * 6.0;
    }
    t1
}

/// `Main.hslToRgb(Hue, Saturation, Luminosity)` (`Main.cs:49226`) — byte-quantised
/// like the original (`Math.Round`, which is banker's rounding in .NET; Rust's
/// `round` is half-away from zero, so the .NET `Math.Round(double)` overload is
/// reproduced explicitly).
pub fn hsl_to_rgb(hue: f32, saturation: f32, luminosity: f32) -> [f32; 3] {
    let round = |v: f64| -> f32 {
        // .NET Math.Round(double) = banker's rounding, then the unchecked
        // `(byte)` cast: truncate toward zero to i64, wrap mod 256 (`as u8`
        // on an f64 would saturate a negative channel to 0 instead of
        // wrapping, e.g. -128.0 -> 128 as in the C#).
        let r = v.round_ties_even() as i64 as u8;
        r as f32 / 255.0
    };
    if saturation == 0.0 {
        let v = round(luminosity as f64 * 255.0);
        return [v, v, v];
    }
    let hue = hue as f64;
    let sat = saturation as f64;
    let lum = luminosity as f64;
    let num2 = if lum < 0.5 {
        // `< 0.5` arm is f64 in the C#: `(double)Luminosity * (1.0 + (double)Saturation)`.
        lum * (1.0 + sat)
    } else {
        // `>= 0.5` arm is `(double)(Luminosity + Saturation - Luminosity * Saturation)`
        // (`Main.cs:49240`): every operand is a float, so the sum/product round to f32
        // before the widening. Keep the f64 subtraction/multiply order and widen only
        // the finished f32 value.
        ((lum as f32) + (sat as f32) - (lum as f32) * (sat as f32)) as f64
    };
    let t = 2.0 * lum - num2;
    let c = hue + 1.0 / 3.0;
    let c2 = hue;
    let c3 = hue - 1.0 / 3.0;
    [
        round(hue2rgb(c, t, num2) * 255.0),
        round(hue2rgb(c2, t, num2) * 255.0),
        round(hue2rgb(c3, t, num2) * 255.0),
    ]
}

/// `WorldGen.paintColor(color)` (`WorldGen.cs:44359`) — the byte table itself:
/// the C# builds a `Color` from these exact bytes (never floats), so every
/// consumer that reads `color.R/G/B` must read these, not a re-quantisation.
pub fn paint_color_bytes(color: u8) -> [u8; 3] {
    match color {
        1 | 13 => (255, 0, 0),
        2 | 14 => (255, 127, 0),
        3 | 15 => (255, 255, 0),
        4 | 16 => (127, 255, 0),
        5 | 17 => (0, 255, 0),
        6 | 18 => (0, 255, 127),
        7 | 19 => (0, 255, 255),
        8 | 20 => (0, 127, 255),
        9 | 21 => (0, 0, 255),
        10 | 22 => (127, 0, 255),
        11 | 23 => (255, 0, 255),
        12 | 24 => (255, 0, 127),
        25 => (75, 75, 75),
        26 => (255, 255, 255),
        27 => (175, 175, 175),
        28 => (255, 178, 125),
        29 => (25, 25, 25),
        30 => (200, 200, 200),
        _ => (255, 255, 255),
    }
    .into()
}

/// `WorldGen.paintColor(color)` (`WorldGen.cs:44359`) — the paint colour used when a
/// lamp is painted, normalised to the scanner's float space.
pub fn paint_color(color: u8) -> [f32; 3] {
    let [r, g, b] = paint_color_bytes(color);
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

/// `LiquidRenderer.GetShimmerWave` (`LiquidRenderer.cs:762-765`): the C#
/// computes `(x + y/6)/10` in f32, subtracts `timeForVisualEffects / 360.0`
/// in DOUBLE (`Main.timeForVisualEffects` is a `double`, `Main.cs:1280`),
/// multiplies by `6.2831854820251465` and takes the double sin before
/// narrowing to f32 (W4-d66 — the old all-f32 `mul_add(TAU)` drifted at
/// large tick counts). c3159: `time` is f64 so the phase keeps the full
/// tick count (previously the f32 argument rounded it before `/ 360.0`).
fn shimmer_wave(x: f32, y: f32, time: f64) -> f32 {
    let pos = (x + y / 6.0) / 10.0;
    ((pos as f64 - time / 360.0) * 6.2831854820251465).sin() as f32
}

/// `LiquidRenderer.GetShimmerBaseColor(x, y)`: a lerp between two purples driven by
/// the shimmer wave, sampled at tile coordinates. The lerp amount is f32
/// (`0.1f + wave * 0.4f`, `LiquidRenderer.cs:807`), the endpoints are f32
/// divisions — `14f/15f` included (W4-d66: 0.93333334, not double 14/15).
///
/// `time` is `Main.timeForVisualEffects` in double (`Main.cs:1280`); the
/// `impl Into<f64>` keeps the public API source-compatible with the older
/// f32 call sites (a f32 widens losslessly to f64) while f64 callers (the
/// tile scanner) no longer narrow the tick count before `/ 360.0` (c3159).
pub fn shimmer_base_color(x: i32, y: i32, time: impl Into<f64>) -> [f32; 3] {
    let w = shimmer_wave(x as f32, y as f32, time.into());
    let amount = 0.1 + w * 0.4;
    let a = [165.0f32 / 255.0, 130.0 / 255.0, 14.0 / 15.0];
    let b = [205.0f32 / 255.0, 205.0 / 255.0, 1.0];
    [
        a[0] + (b[0] - a[0]) * amount,
        a[1] + (b[1] - a[1]) * amount,
        a[2] + (b[2] - a[2]) * amount,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3]) {
        for i in 0..3 {
            assert!((a[i] - b[i]).abs() < 1e-5, "channel {i}: {a:?} != {b:?}");
        }
    }

    #[test]
    fn fast_random_matches_the_original_stream() {
        // Golden draws of the C# LCG: `Seed = (Seed * 25214903917 + 11) &
        // 0xFFFFFFFFFFFF`, `NextBits(bits) = Seed >> (48 - bits)`
        // (`FastRandom.cs:42-52`); literals evaluated from the C# expression.
        let mut bits = FastRandom::new(0);
        assert_eq!(bits.next_bits(31), 0);
        assert_eq!(bits.next_bits(31), 2_116_118);
        assert_eq!(bits.next_bits(31), 89_401_895);
        assert_eq!(bits.next_bits(31), 379_337_186);
        // `Next(100)` from seed 0 is that first draw (`0 * ... >> 31`), and one
        // `NextSeed` advances the LCG from 0 to 0x0B.
        let mut one = FastRandom::new(0);
        assert_eq!(one.next(100), 0);
        assert_eq!(one.seed, 0x0B);
        // `NextFloat` from seed 0: `NextBits(24) * 5.9604645E-08f`.
        let mut floats = FastRandom::new(0);
        assert_eq!(floats.next_float(), 0.0);
        assert_eq!(floats.next_float(), 0.000985384);
        assert_eq!(floats.next_float(), 0.041630983);
        // Seed 12345: `Next(100)`, then `NextFloat`, then `NextDouble`.
        let mut mixed = FastRandom::new(12345);
        assert_eq!(mixed.next(100), 37);
        assert_eq!(mixed.next_float(), 0.7982597);
        assert_eq!(mixed.next_double(), 0.03211791440844536);
        // The `NextRange(0, 100)` sequence from seed 0 (one or more 31-bit draws
        // per call, so it diverges from the raw `NextBits` stream).
        let mut range = FastRandom::new(0);
        assert_eq!(range.next_range(0, 100), 0);
        assert_eq!(range.next_range(0, 100), 18);
        assert_eq!(range.next_range(0, 100), 95);
        assert_eq!(range.next_range(0, 100), 86);
        assert_eq!(range.next_range(0, 100), 66);
        // WithModifier is a pure function of the seed and the position; the mixed
        // seed is the C# `NextSeed(modifier) ^ Seed` (`FastRandom.cs:27-32`).
        let a = FastRandom::new(7).with_modifier(11, 13);
        let b = FastRandom::new(7).with_modifier(11, 13);
        assert_eq!(a.seed, b.seed);
        assert_eq!(a.seed, 0xF91F_8C68_8601);
        assert_eq!(
            FastRandom::new(7).with_modifier(11, 14).seed,
            0xFA97_47A2_2141
        );
    }

    #[test]
    fn hsl_to_rgb_matches_primary_colours() {
        close(hsl_to_rgb(0.0, 1.0, 0.5), [1.0, 0.0, 0.0]);
        close(hsl_to_rgb(1.0 / 3.0, 1.0, 0.5), [0.0, 1.0, 0.0]);
        close(hsl_to_rgb(2.0 / 3.0, 1.0, 0.5), [0.0, 0.0, 1.0]);
        // `Math.Round(127.5)` is banker's rounding -> 128.
        close(hsl_to_rgb(0.0, 0.0, 0.5), [128.0 / 255.0; 3]);
    }

    /// c15340 — `Main.cs:49250` casts `(byte)Math.Round(num3 * 255.0)` unchecked:
    /// with the unnormalised negative hue (-1, -2/3) the blue term is negative
    /// and wraps mod 256 (hue -0.75: `hue2rgb(c3)*255 = -127.49999999999989`,
    /// `Math.Round` = -127, `(byte)(-127)` = 129), not the saturating `0` an
    /// f64 `as u8` gives.
    #[test]
    fn hsl_to_rgb_wraps_the_negative_blue_channel_like_the_c_sharp() {
        close(
            hsl_to_rgb(-0.75, 1.0, 0.5),
            [128.0 / 255.0, 1.0, 129.0 / 255.0],
        );
    }
    #[test]
    fn fast_random_next_n_matches_the_next_zero_min_range() {
        // `Next(max)` is the same draw as `Next(0, max)` (`FastRandom.cs:78-81`).
        let mut a = FastRandom::new(0xDEAD_BEEF);
        let mut b = FastRandom::new(0xDEAD_BEEF);
        // Golden C# values for the sequential draws on one seed 0xDEADBEEF
        // instance (they interleave: non-power-of-two ranges retry, so each
        // `Next` consumes a different number of 31-bit draws).
        let golden = [(1, 0), (2, 0), (3, 2), (5, 3), (8, 2), (121, 16)];
        for (n, want) in golden {
            let v = a.next(n);
            assert_eq!(v, want, "n = {n}");
            assert_eq!(v, b.next_range(0, n), "n = {n}");
            assert!((0..n).contains(&v), "n = {n}, v = {v}");
        }
        // `Next(1)` is always 0 (the only value in 0..1).
        let mut one = FastRandom::new(7);
        for _ in 0..16 {
            assert_eq!(one.next(1), 0);
        }
    }

    /// W4-d66 witness: `TorchID.cs:149` seeds UltraBright with `1.3499999f` —
    /// one f32 ULP BELOW 1.35. The old table folded it to 1.35.
    #[test]
    fn ultra_bright_torch_green_keeps_the_ulp() {
        assert_eq!(TORCH_LIGHT[12][1].to_bits(), 1.3499999f32.to_bits());
        assert_ne!(TORCH_LIGHT[12][1].to_bits(), 1.35f32.to_bits());
    }

    /// W4-d66 witness: `GetShimmerWave` (`LiquidRenderer.cs:762`) subtracts
    /// `timeForVisualEffects / 360.0` in DOUBLE and sins in double before the
    /// f32 narrowing. Values pinned from an f32/f64-split reference evaluation
    /// of the C# expression; the old all-f32 wave drifted at large tick counts
    /// (wave(10,20,200000): -0.98482203 all-f32 vs -0.98482466 C#).
    #[test]
    fn shimmer_wave_sins_in_double_like_the_original() {
        // Tolerance 1e-6: still discriminates the old all-f32 drift (2.6e-6)
        // while tolerating libm last-ULP differences in the double sin.
        let w = shimmer_wave(10.0, 20.0, 200000.0f64);
        assert!(
            (w - (-0.9848246574401855f64 as f32)).abs() < 1e-6,
            "wave {w}"
        );
        // Base colour at the same inputs: the f32 lerp of the C# endpoints
        // (`14f/15f` is the f32 0.93333334, not the double 14/15).
        let c = shimmer_base_color(10, 20, 200000.0f64);
        let want = [0.6009522080421448f32, 0.42335399985313416, 0.9137380123138428];
        for i in 0..3 {
            assert!((c[i] - want[i]).abs() < 1e-6, "channel {i}: {c:?}");
        }
        let c0 = shimmer_base_color(10, 20, 0.0f64);
        let want0 = [0.7170839905738831f32, 0.641101062297821, 0.9630939960479736];
        for i in 0..3 {
            assert!((c0[i] - want0[i]).abs() < 1e-6, "channel {i}: {c0:?}");
        }
        // c3159 witness: `Main.timeForVisualEffects` is double (`Main.cs:1280`)
        // and `GetShimmerWave` subtracts `Main.timeForVisualEffects / 360.0` in
        // double (`LiquidRenderer.cs:764`); a tick count that is not an f32 must
        // not be pre-rounded through f32.
        let t = 200000.123456789f64;
        let pos = ((10.0f32 + 20.0f32 / 6.0) / 10.0) as f64;
        let want_f64 = ((pos - t / 360.0) * 6.2831854820251465).sin() as f32;
        let w_f64 = shimmer_wave(10.0, 20.0, t);
        assert_eq!(w_f64.to_bits(), want_f64.to_bits(), "wave keeps f64 time");
        let narrowed = ((pos - (t as f32 as f64) / 360.0) * 6.2831854820251465).sin() as f32;
        assert!(
            (want_f64 - narrowed).abs() > 1e-6,
            "witness must discriminate the old f32 narrowing: {want_f64} vs {narrowed}"
        );
        assert_ne!(w_f64.to_bits(), narrowed.to_bits());
    }
}
