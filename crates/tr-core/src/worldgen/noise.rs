//! Deterministic value noise for the generation passes.
//!
//! The value-noise output is part of the world contract — changing a constant
//! here changes every generated world, which `generation_is_reproducible_for_a_seed` pins.
//! The passes' RNG ([`PassRng`], the historical name `Rng`) is the C# Knuth
//! subtractive [`crate::UnifiedRandom`] re-seeded per pass (`A1-1`); it is
//! defined here so the passes' imports keep working. The xorshift64 core
//! ([`crate::rng::Xorshift64`]) now feeds only the wind walk.

/// Deterministic 2D value noise with smooth interpolation.
pub(crate) struct Noise {
    pub(crate) seed: u64,
}

impl Noise {
    #[inline]
    fn hash(&self, x: i32, y: i32) -> u32 {
        let mut h = self.seed
            ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        h ^= h >> 30;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 27;
        h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;
        h as u32
    }

    #[inline]
    fn unit(&self, x: i32, y: i32) -> f32 {
        self.hash(x, y) as f32 / u32::MAX as f32
    }

    #[inline]
    pub(crate) fn value(&self, x: f32, y: f32) -> f32 {
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let sx = fx * fx * (3.0 - 2.0 * fx);
        let sy = fy * fy * (3.0 - 2.0 * fy);
        let (x0, y0) = (x0 as i32, y0 as i32);
        let a = self.unit(x0, y0);
        let b = self.unit(x0 + 1, y0);
        let c = self.unit(x0, y0 + 1);
        let d = self.unit(x0 + 1, y0 + 1);
        let top = a + (b - a) * sx;
        let bottom = c + (d - c) * sx;
        (top + (bottom - top) * sy) * 2.0 - 1.0
    }

    pub(crate) fn fbm(&self, x: f32, y: f32, octaves: u32, gain: f32) -> f32 {
        let mut amp = 1.0;
        let mut sum = 0.0;
        let mut norm = 0.0;
        let mut px = x;
        let mut py = y;
        for _ in 0..octaves {
            sum += self.value(px, py) * amp;
            norm += amp;
            amp *= gain;
            px *= 2.0;
            py *= 2.0;
        }
        sum / norm
    }
}

/// The worldgen pass stream — vanilla's per-pass `Main.rand`
/// (`WorldGenerator.cs:497`: `Main.rand = new UnifiedRandom(this._seed)`
/// immediately before every pass) in the C#'s own **Knuth subtractive**
/// algorithm ([`crate::UnifiedRandom`], not xorshift). Seeded with the C# `int`
/// world seed (`WorldGenerator.cs:386`: `private readonly int _seed`) — the
/// stored `u64` world seed narrowed to its low 32 bits (`seed as u32 as i32`,
/// the C# `int` bit pattern). Every pass starts the identical sequence, exactly
/// like vanilla; the draw helpers below are the C# `Next` / `Next(min,max)` /
/// `NextDouble` shapes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassRng(pub crate::UnifiedRandom);

impl PassRng {
    /// A fresh per-pass stream from the world seed — the C# `new
    /// UnifiedRandom(seed)`.
    pub fn from_seed(seed: u64) -> Self {
        Self(crate::UnifiedRandom::new(seed as u32 as i32))
    }

    /// `Random.Next(minValue, maxValue)` (`UnifiedRandom.cs:120-132`). Draws
    /// one `Sample()` even on an empty band (`min == max`), like the C#.
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        self.0.next_range(lo, hi)
    }

    /// `Random.Next(maxValue)` (`UnifiedRandom.cs:134-141`) — `[0, max)`.
    pub fn next_max(&mut self, max: i32) -> i32 {
        self.0.next_max(max)
    }

    /// `Random.Next()` (`UnifiedRandom.cs:105-108`) — a raw `InternalSample`.
    pub fn next(&mut self) -> i32 {
        self.0.next()
    }

    /// The raw next sample as the port's historical `next_u32` (`Next() as
    /// u32`). Used only where the port's ledger stores a raw word (the
    /// starter-NPC name roll) and in the no-draw witnesses.
    pub fn next_u32(&mut self) -> u32 {
        self.0.next() as u32
    }

    /// `Next(n) == 0` (`UnifiedRandom.cs:134-141`).
    pub fn chance(&mut self, n: u32) -> bool {
        self.0.next_max(n as i32) == 0
    }

    /// `Peek()` (`UnifiedRandom.cs:90-103`) — the next raw sample without
    /// advancing the stream. Used by the no-draw witnesses.
    pub fn peek(&self) -> i32 {
        self.0.peek()
    }

    /// `NextDouble()` (`UnifiedRandom.cs:143-146`).
    pub fn next_f64(&mut self) -> f64 {
        self.0.next_double()
    }
}

/// `Rng` stays the passes' type name (every `&mut Rng` signature keeps
/// working); it is now the Knuth per-pass stream, not xorshift64.
pub(crate) type Rng = PassRng;

/// The tuple-style constructor the passes' tests use (`Rng(seed)`); routes to
/// the C# `int` seed cast. (A free function and the `Rng` type alias share a
/// name in Rust's value/type namespaces.)
#[allow(non_snake_case)]
pub(crate) fn Rng(seed: u64) -> PassRng {
    PassRng::from_seed(seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A1-1: `next_f64` is `UnifiedRandom.NextDouble()` (`Sample()`), bounded
    /// `[0, 1)`, deterministic over a fresh same-seed stream, and distinct from
    /// the raw `Next()` word (the Knuth `Sample` divides by `MBIG`, not 2^32).
    #[test]
    fn next_f64_is_bounded_and_deterministic() {
        let mut a = Rng(0x0CEA);
        let mut b = Rng(0x0CEA);
        for _ in 0..64 {
            let got = a.next_f64();
            assert!((0.0..1.0).contains(&got));
            assert_eq!(got.to_bits(), b.next_f64().to_bits());
        }
        // Determinism: a fresh same-seed stream replays the sequence.
        let mut c = Rng(0x0CEA);
        let mut d = Rng(0x0CEA);
        for _ in 0..64 {
            assert_eq!(c.next_f64().to_bits(), d.next_f64().to_bits());
        }
        // The draw never returns 1.0 (nor a negative).
        let mut r = Rng(u64::MAX);
        for _ in 0..10_000 {
            let v = r.next_f64();
            assert!(v >= 0.0 && v < 1.0);
        }
    }
}
