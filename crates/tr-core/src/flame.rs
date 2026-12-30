//! Tile flames: the per-type flame-sheet data, the flame-spread quads and the
//! glow-mask overlays of `DrawSingleTile_Flames`.
//!
//! Three pieces of `Terraria.GameContent.Drawing.TileDrawing` live here:
//!
//! * [`tile_flame_data`] — `GetTileFlameData` (`TileDrawing.cs:1870-2705`), the
//!   per-type flame sheet / count / colour / spread table.
//! * [`flame_quads`] — the inline flame branch of `DrawSingleTile_Flames`
//!   (`TileDrawing.cs:2849-3487`), which duplicates the type→sheet switch and
//!   hard-codes its own per-style loops. The two C# tables disagree in a few
//!   places (colour of style 13/14, discarded offsets for sheet 7); both are
//!   ported literally and kept separate on purpose.
//! * [`glow_quads`] — the remaining `DrawSingleTile_Flames` branches
//!   (`TileDrawing.cs:2707-2848`, `:3488-3514`): the per-type glow-mask /
//!   jar / campfire / sundial overlays. Type 85's graveyard flames
//!   (`:2747-2773`) have no arm because they draw nothing upstream: the branch
//!   reads `GetTileFlameData`, which bails at `:1897`
//!   (`if (!Main.tileFlame[type]) return default;`) and `Main.tileFlame[85]` is
//!   never set (`Main.cs:9586-9598`), so `flameCount == 0` at `:2761` and the
//!   draw loop never runs (its `flameTexture` would be null too). The port
//!   therefore needs no `Main.GraveyardVisualIntensity` in [`FlameEnv`]. The
//!   separate
//!   `Main.tileGlowMask` table (`Main.cs:10024+`, consumed inside
//!   `DrawSingleTile` at `TileDrawing.cs:1178`) is its own wide task.
//!
//! The shared 48-bit LCG behind `Utils.RandomInt` is also here because the
//! flame spread is its only tile-render consumer. `Main.TileFrameSeed` is the
//! seed source: C# initialises it from `Guid.NewGuid().GetHashCode()`
//! (`Main.cs:425`) and advances it before the first draw (`Main.cs:427` makes
//! `_drawCycleCounter` start at 0) and every fifth draw after that
//! (`Main.cs:63404-63408`). The port starts from a fixed 32-bit constant, so
//! flame jitter is deterministic across runs while staying distribution-
//! identical to the original.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::drawdata::TileDrawData;

/// `Main.TileFrameSeed`'s port start value. C# uses
/// `(ulong)Guid.NewGuid().GetHashCode()` (`Main.cs:425`) — any 32-bit value;
/// this one is fixed so two runs render identical frames.
pub const TILE_FRAME_SEED_INIT: u64 = 0x5F37_59DF;

/// `Utils.RandomNextSeed` (`Utils.cs:2290-2293`): one step of the shared
/// 48-bit LCG (`seed * 25214903917 + 11`, masked to 48 bits).
#[inline]
pub fn random_next_seed(seed: u64) -> u64 {
    seed.wrapping_mul(25214903917).wrapping_add(11) & 0xFFFF_FFFF_FFFF
}

/// `Utils.RandomNext(ref seed, bits)` (`Utils.cs:2295-2299`).
#[inline]
fn random_next(seed: &mut u64, bits: u32) -> i32 {
    *seed = random_next_seed(*seed);
    (*seed >> (48 - bits)) as u32 as i32
}

/// `Utils.RandomInt(ref seed, max)` (`Utils.cs:2310-2331`).
fn random_int_max(seed: &mut u64, max: i32) -> i32 {
    if (max & max.wrapping_neg()) == max {
        // C#: `(int)((long)max * (long)RandomNext(seed, 31) >> 31)`.
        return (((max as i64) * (random_next(seed, 31) as i64)) >> 31) as i32;
    }
    loop {
        let num = random_next(seed, 31);
        let num2 = num % max;
        if num.wrapping_sub(num2).wrapping_add(max - 1) >= 0 {
            return num2;
        }
    }
}

/// `Utils.RandomInt(ref seed, min, max)` (`Utils.cs:2332-2335`).
#[inline]
pub fn random_int(seed: &mut u64, min: i32, max: i32) -> i32 {
    random_int_max(seed, max - min) + min
}

/// `Main.TileFrameSeed ^ ((long)tileX << 32 | (uint)tileY)`
/// (`TileDrawing.cs:1901`, repeated at `:2752`, `:2781` and `:2851`).
/// `(uint)tileY` zero-extends, so the high word never depends on `tileY`'s sign.
#[inline]
pub fn frame_seed_for(tile_frame_seed: u64, tile_x: i32, tile_y: i32) -> u64 {
    tile_frame_seed ^ (((tile_x as i64) << 32) as u64 | (tile_y as u32) as u64)
}

/// `Main.DoDraw`'s seed schedule (`Main.cs:63404-63408`) rebuilt as a pure
/// function of the animation clock: C# advances `Main.TileFrameSeed` before
/// the first draw (`_drawCycleCounter` is zero-initialised, `Main.cs:427`) and
/// then once every fifth rendered frame, which at the game's 60 fps is 12
/// advances per second. Deliberate deviation (docs/ANALYSIS.md): the port has
/// no deterministic frame counter, so it derives the advances from
/// `Main.animTime`-equivalent seconds at the same 12 Hz cadence — with the
/// `+ 1` so the first draw is already advanced once, exactly as in C# — and
/// the flame jitter stays a pure function of time.
///
/// The `steps`-th iterate is evaluated by square-and-multiply on the affine map
/// `x -> 25214903917 * x + 11 (mod 2^48)` instead of replaying the loop: the
/// composition is exact modulo 2^48, so the value is bit-identical to
/// [`random_next_seed`] iterated `steps` times, but the cost is `O(log steps)`
/// and no longer grows with the session's uptime.
///
/// The render pass calls this once per visible tile per frame while
/// `anim_time` is constant for the frame, so the last result is memoised:
/// one atomic holds `(seed << 16) | steps` (`steps >= 1`, `0` = empty; the
/// seed is 48-bit and `steps` is at most 43201 inside the wrapped hour). The
/// pair is a single atomic so a concurrent reader never mixes a seed from a
/// different time step. Steps above `u16::MAX` (clocks past ~5461 s, outside
/// the wrapped hour) bypass the cache.
static TILE_FRAME_SEED_CACHE: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
const TILE_FRAME_SEED_TEST_STEP: u64 = 1477;
#[cfg(test)]
static TILE_FRAME_SEED_TEST_COMPUTES: AtomicU64 = AtomicU64::new(0);

pub fn tile_frame_seed_at(anim_time: f32) -> u64 {
    const MASK: u128 = 0xFFFF_FFFF_FFFF;
    let steps = 1 + (anim_time.max(0.0) * 12.0) as u64;
    if steps <= 0xFFFF {
        let cached = TILE_FRAME_SEED_CACHE.load(Ordering::Acquire);
        if cached != 0 && cached & 0xFFFF == steps {
            return cached >> 16;
        }
    }
    // `acc` is the identity map, `base` is `f^(2^i)`; `acc = base ∘ acc` on a
    // set bit, `base = base ∘ base` each round. `f(x) = 25214903917*x + 11`,
    // so `(m, b)` means `x -> m*x + b` and composes as
    // `(m2, b2) ∘ (m1, b1) = (m2*m1, m2*b1 + b2)`. All products stay under
    // 2^96, which `u128` holds exactly.
    let (mut acc_m, mut acc_b) = (1u128, 0u128);
    let (mut base_m, mut base_b) = (25214903917u128, 11u128);
    let mut n = steps;
    while n != 0 {
        if n & 1 == 1 {
            acc_m = (base_m * acc_m) & MASK;
            acc_b = (base_m * acc_b + base_b) & MASK;
        }
        let sq_m = (base_m * base_m) & MASK;
        let sq_b = (base_m * base_b + base_b) & MASK;
        base_m = sq_m;
        base_b = sq_b;
        n >>= 1;
    }
    let seed = ((acc_m * TILE_FRAME_SEED_INIT as u128 + acc_b) & MASK) as u64;
    #[cfg(test)]
    if steps == TILE_FRAME_SEED_TEST_STEP {
        TILE_FRAME_SEED_TEST_COMPUTES.fetch_add(1, Ordering::Relaxed);
    }
    if steps <= 0xFFFF {
        TILE_FRAME_SEED_CACHE.store((seed << 16) | steps, Ordering::Release);
    }
    seed
}

/// The `Main`-state snapshot the flame and glow passes consume
/// (`DrawSingleTile_Flames` reads these straight off `Main`).
#[derive(Clone, Copy, Debug)]
pub struct FlameEnv {
    /// `Main.TileFrameSeed` for this frame ([`tile_frame_seed_at`]).
    pub tile_frame_seed: u64,
    /// `Main.GlobalTimeWrappedHourly` (seconds mod 3600).
    pub global_time: f32,
    /// `Main.DiscoR/G/B` (the rainbow torch colour cycle).
    pub disco: [u8; 3],
    /// `Main.mouseTextColor` (190..=255): the moondial/teleporter pulse.
    pub mouse_text_color: u8,
    /// `Main.moonPhase` (0..7 at runtime): the moondial glow's source row;
    /// the `.wld` stores the raw `int` (`WorldFile.cs:2100`).
    pub moon_phase: i32,
    /// `Main.sundialCooldown`.
    pub sundial_cooldown: i32,
    /// `Main.moondialCooldown`.
    pub moondial_cooldown: i32,
}

/// `Main.tileFlame` (`Main.cs:9586-9598`): tiles that draw the animated
/// `Images/Flame_N` overlay in `DrawSingleTile_Flames`.
const TILE_FLAME: &[u16] = &[4, 33, 34, 35, 42, 49, 93, 98, 100, 173, 174, 372, 646];

/// The tile types with a glow branch in `DrawSingleTile_Flames` outside the
/// `Main.tileFlame` table (`TileDrawing.cs:2707-2847`, `:3488-3514`). Type 85
/// (the graveyard tombstone flames, `:2747-2773`) is excluded because that
/// branch is a no-op upstream — `Main.tileFlame[85]` is false, so
/// `GetTileFlameData` returns `default` with `flameCount == 0` — see
/// [`glow_quads`].
const GLOW_BRANCH: &[u16] = &[
    548, 613, 614, 593, 594, 215, 356, 663, 286, 582, 391, 619, 270, 271, 581, 316, 317, 318,
    149, 300, 302, 303, 306, 144, 237, 658,
];

/// `Main.tileFlame[type]` (O(1) `match` jump table, AUDIT-5 C1078/C0635).
#[inline]
pub fn tile_flame(kind: u16) -> bool {
    matches!(
        kind,
        4 | 33 | 34 | 35 | 42 | 49 | 93 | 98 | 100 | 173 | 174 | 372 | 646
    )
}

/// Whether [`glow_quads`] can emit anything for this tile type (the cheap
/// per-tile early-out of the render pass; O(1) `match`, AUDIT-5 C1078/C0635).
#[inline]
pub fn has_glow_branch(kind: u16) -> bool {
    matches!(
        kind,
        548 | 613
            | 614
            | 593
            | 594
            | 215
            | 356
            | 663
            | 286
            | 582
            | 391
            | 619
            | 270
            | 271
            | 581
            | 316
            | 317
            | 318
            | 149
            | 300
            | 302
            | 303
            | 306
            | 144
            | 237
            | 658
    )
}

/// The `int num = 0; switch (type)` selection of the `Images/Flame_N` sheet
/// (`TileDrawing.cs:1903-1940`, duplicated at `:2854-2891`).
#[inline]
pub fn flame_sheet(kind: u16) -> usize {
    match kind {
        4 => 0,
        33 | 174 => 1,
        100 | 173 => 2,
        34 => 3,
        93 => 4,
        49 => 5,
        98 => 6,
        35 => 7,
        42 => 13,
        372 => 16,
        646 => 17,
        _ => 0,
    }
}

/// `TileDrawing.TileFlameData` (`TileDrawing.cs:37-60`), with `flameTexture`
/// replaced by the `Images/Flame_N` sheet index and colours normalised.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileFlameData {
    /// `TextureAssets.Flames[num]` sheet index.
    pub sheet: usize,
    /// `flameSeed`.
    pub seed: u64,
    /// `flameCount`.
    pub count: i32,
    /// `flameColor` as a normalized RGBA tint.
    pub color: [f32; 4],
    /// `flameRangeXMin/Max`.
    pub rx: (i32, i32),
    /// `flameRangeYMin/Max`.
    pub ry: (i32, i32),
    /// `flameRangeMultX`.
    pub mx: f32,
    /// `flameRangeMultY`.
    pub my: f32,
}

impl Default for TileFlameData {
    /// C# `default(TileFlameData)`: sheet 0, zero seed/count, `Color(0,0,0,0)`,
    /// zero ranges and multipliers (`TileDrawing.cs:37-60`).
    fn default() -> Self {
        Self {
            sheet: 0,
            seed: 0,
            count: 0,
            color: [0.0; 4],
            rx: (0, 0),
            ry: (0, 0),
            mx: 0.0,
            my: 0.0,
        }
    }
}

/// `Color(r, g, b, a)` as the normalized tint the renderer consumes.
#[inline]
fn col(r: u8, g: u8, b: u8, a: u8) -> [f32; 4] {
    [
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        a as f32 / 255.0,
    ]
}

/// `Utils.WrappedLerp` (`Utils.cs:305-312`): a triangle wave between
/// `value1` and `value2`.
fn wrapped_lerp(value1: f32, value2: f32, percent: f32) -> f32 {
    let mut num = percent * 2.0;
    if num > 1.0 {
        num = 2.0 - num;
    }
    // `MathHelper.Lerp`.
    value1 + (value2 - value1) * num
}

/// `TileDrawing.GetFallenStarFurnitureFlameColor` (`TileDrawing.cs:1830-1835`).
fn fallen_star_furniture_flame_color(global_time: f32) -> [f32; 4] {
    let num = (150.0 * wrapped_lerp(0.5, 1.0, global_time % 2.0 / 2.0)) as i32;
    [
        150.0 / 255.0,
        num as f32 / 255.0,
        num as f32 / 255.0,
        50.0 / 255.0,
    ]
}

/// `TileDrawing.GetHallowedFurnitureFlameColor` (`TileDrawing.cs:1837-1842`).
fn hallowed_furniture_flame_color(global_time: f32) -> [f32; 4] {
    let num = (170.0 * wrapped_lerp(0.5, 1.0, global_time % 2.0 / 2.0)) as i32;
    [
        170.0 / 255.0,
        num as f32 / 255.0,
        num as f32 / 255.0,
        75.0 / 255.0,
    ]
}

/// `TileDrawing.GetWrappedFurnitureFlameColor` (`TileDrawing.cs:1864-1868`):
/// `baseColor * WrappedLerp(min, max, GlobalTimeWrappedHourly % 2 / 2)`.
/// XNA's `Color * float` builds a new `Color` through `(int)(channel * num)`,
/// so each channel truncates through a byte — mirrored here (e.g. `255 * 0.75`
/// is 191/255, not the float 0.75).
fn wrapped_furniture_flame_color(base: [f32; 4], global_time: f32, min: f32) -> [f32; 4] {
    let w = wrapped_lerp(min, 1.0, global_time % 2.0 / 2.0);
    let quantize = |c: f32| (c * 255.0 * w) as i32 as f32 / 255.0;
    [quantize(base[0]), quantize(base[1]), quantize(base[2]), quantize(base[3])]
}

/// `GetCloudFurnitureFlameColor` (`:1844-1847`), `GetLibrarianFurnitureFlameColor`
/// (`:1849-1852`), `GetForbiddenFurnitureFlameColor` (`:1854-1857`),
/// `GetBoulderFurnitureFlameColor` (`:1859-1862`): white with a different
/// minimum. `style` 0 = cloud (0.75), 1 = librarian/forbidden/boulder (0.25).
fn wrapped_white_furniture_flame_color(style: u8, global_time: f32) -> [f32; 4] {
    wrapped_furniture_flame_color(
        [1.0, 1.0, 1.0, 0.0],
        global_time,
        match style {
            0 => 0.75,
            _ => 0.25,
        },
    )
}

/// One assigned row of the `GetTileFlameData` result table.
fn set(
    d: &mut TileFlameData,
    count: i32,
    color: [f32; 4],
    rx: (i32, i32),
    ry: (i32, i32),
    mx: f32,
    my: f32,
) {
    d.count = count;
    d.color = color;
    d.rx = rx;
    d.ry = ry;
    d.mx = mx;
    d.my = my;
}

/// The plain style groups shared by several sheet cases: a single steady flame
/// with the spread table filled in (count 1, multiplier 0) and the "steady,
/// zero-range" group whose ranges stay at the C# default (0, 0) — the RNG
/// consumption differs (max 0 takes the power-of-two branch), so the two are
/// kept apart.
fn steady(d: &mut TileFlameData, color: [f32; 4], y_max: i32) {
    set(d, 1, color, (-10, 11), (-10, y_max), 0.0, 0.0);
}

fn zero_range(d: &mut TileFlameData, color: [f32; 4]) {
    set(d, 1, color, (0, 0), (0, 0), 0.0, 0.0);
}

/// `TileDrawing.GetTileFlameData` (`TileDrawing.cs:1870-2705`).
///
/// `frame_x`/`frame_y` are `Main.tile[tileX, tileY].frameX/frameY` (the C#
/// method reads them straight off the tile except for the `tileFrameY`
/// parameter of the sheet-13 switch, which carries the same value).
/// `tile_frame_seed` is `Main.TileFrameSeed`; `global_time` is
/// `Main.GlobalTimeWrappedHourly`; `disco` is `Main.DiscoR/G/B`.
pub fn tile_flame_data(
    tile_x: i32,
    tile_y: i32,
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    tile_frame_seed: u64,
    global_time: f32,
    disco: [u8; 3],
) -> TileFlameData {
    // `TileDrawing.cs:1872-1894`: the three jar types use their own textures and
    // never reach the flame-sheet table.
    match kind {
        270 => {
            return TileFlameData {
                sheet: 0,
                count: 1,
                color: col(200, 200, 200, 0),
                ..Default::default()
            };
        }
        271 => {
            return TileFlameData {
                sheet: 0,
                count: 1,
                color: col(200, 200, 200, 0),
                ..Default::default()
            };
        }
        581 => {
            return TileFlameData {
                sheet: 0,
                count: 1,
                color: col(200, 100, 100, 0),
                ..Default::default()
            };
        }
        _ => {}
    }
    // `TileDrawing.cs:1897-1900`: `if (!Main.tileFlame[type]) return default;`
    if !tile_flame(kind) {
        return TileFlameData::default();
    }
    // `TileDrawing.cs:1901`.
    let seed = frame_seed_for(tile_frame_seed, tile_x, tile_y);
    let sheet = flame_sheet(kind);
    let mut d = TileFlameData {
        sheet,
        seed,
        ..Default::default()
    };
    // `TileDrawing.cs:1903-2701`.
    match sheet {
        // `TileDrawing.cs:1948-1957` — sheet 7 (candelabra, type 35).
        7 => set(&mut d, 4, col(50, 50, 50, 0), (-10, 11), (-10, 10), 0.0, 0.0),
        // `TileDrawing.cs:1958-2097` — sheet 1 (chandeliers, types 33/174),
        // styled by `Main.tile[x, y].frameY / 22`.
        1 => match frame_y as i32 / 22 {
            5 | 6 | 7 | 10 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 11), 0.075, 0.075),
            8 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 11), 0.3, 0.3),
            12 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 1), 0.1, 0.15),
            14 => set(&mut d, 8, col(75, 75, 75, 0), (-10, 11), (-10, 11), 0.1, 0.1),
            16 => set(&mut d, 4, col(75, 75, 75, 0), (-10, 11), (-10, 11), 0.15, 0.15),
            27 | 28 => steady(&mut d, col(75, 75, 75, 0), 11),
            43 => set(&mut d, 1, fallen_star_furniture_flame_color(global_time), (0, 0), (0, 0), 0.0, 0.0),
            44 => set(&mut d, 3, col(200, 200, 200, 150), (-10, 11), (-10, 1), 0.15, 0.35),
            45 => set(&mut d, 1, hallowed_furniture_flame_color(global_time), (0, 0), (0, 0), 0.0, 0.0),
            56 => set(&mut d, 1, wrapped_white_furniture_flame_color(0, global_time), (0, 0), (0, 0), 0.0, 0.0),
            57 | 60 => zero_range(&mut d, col(200, 200, 200, 150)),
            58 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
            61 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
            63 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
            47 | 48 | 49 | 51 | 52 | 54 => d.count = 0,
            _ => set(&mut d, 7, col(100, 100, 100, 0), (-10, 11), (-10, 1), 0.15, 0.35),
        },
        // `TileDrawing.cs:2098-2234` — sheet 2 (types 100/173), styled by
        // `Main.tile[x, y].frameY / 36`.
        2 => match frame_y as i32 / 36 {
            3 => set(&mut d, 3, col(50, 50, 50, 0), (-10, 11), (-10, 11), 0.05, 0.15),
            6 => set(&mut d, 5, col(75, 75, 75, 0), (-10, 11), (-10, 11), 0.15, 0.15),
            9 => set(&mut d, 7, col(100, 100, 100, 0), (-10, 11), (-10, 11), 0.3, 0.3),
            11 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 1), 0.1, 0.15),
            13 => set(&mut d, 8, col(75, 75, 75, 0), (-10, 11), (-10, 11), 0.1, 0.1),
            28 | 29 => steady(&mut d, col(75, 75, 75, 0), 1),
            44 => set(&mut d, 1, fallen_star_furniture_flame_color(global_time), (0, 0), (0, 0), 0.0, 0.0),
            45 => set(&mut d, 3, col(200, 200, 200, 150), (-10, 11), (-10, 1), 0.15, 0.35),
            46 => set(&mut d, 1, hallowed_furniture_flame_color(global_time), (0, 0), (0, 0), 0.0, 0.0),
            57 => set(&mut d, 1, wrapped_white_furniture_flame_color(0, global_time), (0, 0), (0, 0), 0.0, 0.0),
            58 | 61 => zero_range(&mut d, col(200, 200, 200, 150)),
            59 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
            62 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
            64 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
            48 | 49 | 50 | 52 | 53 | 55 => d.count = 0,
            _ => set(&mut d, 7, col(100, 100, 100, 0), (-10, 11), (-10, 1), 0.15, 0.35),
        },
        // `TileDrawing.cs:2235-2389` — sheet 3 (chandeliers, type 34), styled by
        // `frameY / 54` plus `37 * (frameX / 108)` from `frameX >= 108`.
        3 => {
            let mut n = frame_y as i32 / 54;
            if frame_x >= 108 {
                n += 37 * (frame_x as i32 / 108);
            }
            match n {
                8 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 11), 0.075, 0.075),
                9 => set(&mut d, 3, col(50, 50, 50, 0), (-1, 1), (-1, 1), 2.0, 2.0),
                11 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 11), 0.3, 0.3),
                15 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 1), 0.1, 0.15),
                17 | 20 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 11), 0.075, 0.075),
                18 => set(&mut d, 8, col(75, 75, 75, 0), (-10, 11), (-10, 11), 0.1, 0.1),
                34 | 35 => steady(&mut d, col(75, 75, 75, 0), 11),
                50 => set(&mut d, 1, fallen_star_furniture_flame_color(global_time), (0, 0), (0, 0), 0.0, 0.0),
                51 => set(&mut d, 3, col(200, 200, 200, 150), (-10, 11), (-10, 1), 0.15, 0.35),
                52 => set(&mut d, 1, hallowed_furniture_flame_color(global_time), (0, 0), (0, 0), 0.0, 0.0),
                63 => set(&mut d, 1, wrapped_white_furniture_flame_color(0, global_time), (0, 0), (0, 0), 0.0, 0.0),
                64 | 67 => zero_range(&mut d, col(200, 200, 200, 150)),
                65 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
                68 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
                70 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
                54 | 55 | 56 | 58 | 59 | 61 => d.count = 0,
                _ => set(&mut d, 7, col(100, 100, 100, 0), (-10, 11), (-10, 1), 0.15, 0.35),
            }
        }
        // `TileDrawing.cs:2390-2547` — sheet 4 (type 93), styled by
        // `Main.tile[x, y].frameY / 54`.
        4 => match frame_y as i32 / 54 {
            1 => set(&mut d, 3, col(50, 50, 50, 0), (-10, 11), (-10, 11), 0.15, 0.15),
            2 | 4 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 11), 0.075, 0.075),
            3 => set(&mut d, 7, col(100, 100, 100, 0), (-10, 11), (-20, 1), 0.2, 0.35),
            5 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 11), 0.3, 0.3),
            9 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 1), 0.1, 0.15),
            13 => set(&mut d, 8, col(50, 50, 50, 0), (-10, 11), (-10, 11), 0.1, 0.1),
            12 => set(&mut d, 1, col(100, 100, 100, 0), (-10, 11), (-10, 11), 0.01, 0.01),
            28 | 29 => steady(&mut d, col(75, 75, 75, 0), 11),
            44 => set(&mut d, 1, fallen_star_furniture_flame_color(global_time), (0, 0), (0, 0), 0.0, 0.0),
            45 => set(&mut d, 3, col(200, 200, 200, 150), (-10, 11), (-10, 1), 0.15, 0.35),
            46 => set(&mut d, 1, hallowed_furniture_flame_color(global_time), (0, 0), (0, 0), 0.0, 0.0),
            57 => set(&mut d, 1, wrapped_white_furniture_flame_color(0, global_time), (0, 0), (0, 0), 0.0, 0.0),
            58 | 61 => zero_range(&mut d, col(200, 200, 200, 150)),
            59 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
            62 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
            64 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
            48 | 49 | 50 | 52 | 53 | 55 => d.count = 0,
            _ => set(&mut d, 7, col(100, 100, 100, 0), (-10, 11), (-10, 1), 0.15, 0.35),
        },
        // `TileDrawing.cs:2548-2686` — sheet 13 (candles, type 42), styled by the
        // `tileFrameY / 36` parameter.
        13 => match frame_y as i32 / 36 {
            1 | 3 | 6 | 8 | 19 | 27 | 29 | 30 | 31 | 32 | 36 | 39 | 53 | 57 | 60 | 62 | 66 | 69 => {
                set(&mut d, 7, col(100, 100, 100, 0), (-10, 11), (-10, 1), 0.15, 0.35)
            }
            2 | 16 | 25 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 1), 0.15, 0.1),
            11 => set(&mut d, 7, col(50, 50, 50, 0), (-10, 11), (-10, 11), 0.075, 0.075),
            34 | 35 => steady(&mut d, col(75, 75, 75, 0), 1),
            44 => set(&mut d, 7, col(100, 100, 100, 0), (-10, 11), (-10, 1), 0.15, 0.35),
            50 => set(&mut d, 1, fallen_star_furniture_flame_color(global_time), (0, 0), (0, 0), 0.0, 0.0),
            51 => set(&mut d, 3, col(200, 200, 200, 150), (-10, 11), (-10, 1), 0.15, 0.35),
            52 => set(&mut d, 1, hallowed_furniture_flame_color(global_time), (0, 0), (0, 0), 0.0, 0.0),
            63 => set(&mut d, 1, wrapped_white_furniture_flame_color(0, global_time), (0, 0), (0, 0), 0.0, 0.0),
            64 | 67 => zero_range(&mut d, col(200, 200, 200, 150)),
            65 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
            68 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
            70 => set(&mut d, 1, wrapped_white_furniture_flame_color(1, global_time), (0, 0), (0, 0), 0.0, 0.0),
            54 | 55 | 56 | 58 | 59 | 61 => d.count = 0,
            _ => d.count = 0,
        },
        // `TileDrawing.cs:2687-2700` — every other sheet index (torches are
        // sheet 0), with the disco-torch colour override.
        _ => {
            let color = if frame_y as i32 / 22 == 14 {
                col(disco[0], disco[1], disco[2], 0)
            } else {
                col(100, 100, 100, 0)
            };
            set(&mut d, 7, color, (-10, 11), (-10, 1), 0.15, 0.35);
        }
    }
    d
}

/// A small inline (stack) buffer for [`flame_quads`]/[`glow_quads`].
/// AUDIT-5 C0633: `DrawSingleTile_Flames` draws straight into the C# sprite
/// batch; this port used to allocate a fresh `Vec` per visible flame/glow
/// tile per frame. The branches emit at most 8 quads (sundial 7, spreads <= 8),
/// so a 16-slot inline buffer covers every arm with no heap allocation, while
/// still dereferencing to a slice (`.len()`, `.iter()`, indexing).
#[derive(Clone, Debug, PartialEq)]
pub struct InlineQuads<T, const N: usize> {
    items: [T; N],
    len: usize,
}

impl<T: Copy + Default, const N: usize> InlineQuads<T, N> {
    #[inline]
    fn new() -> Self {
        Self {
            items: [T::default(); N],
            len: 0,
        }
    }

    #[inline]
    fn push(&mut self, value: T) {
        assert!(self.len < N, "InlineQuads capacity exceeded");
        self.items[self.len] = value;
        self.len += 1;
    }
}

impl<T, const N: usize> std::ops::Deref for InlineQuads<T, N> {
    type Target = [T];
    #[inline]
    fn deref(&self) -> &[T] {
        &self.items[..self.len]
    }
}

impl<T, const N: usize> IntoIterator for InlineQuads<T, N> {
    type Item = T;
    type IntoIter = std::iter::Take<std::array::IntoIter<T, N>>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        let len = self.len;
        self.items.into_iter().take(len)
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a InlineQuads<T, N> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.items[..self.len].iter()
    }
}

/// Inline result of [`flame_quads`] (no heap allocation).
pub type FlameQuads = InlineQuads<FlameQuad, 16>;
/// Inline result of [`glow_quads`] (no heap allocation).
pub type GlowQuads = InlineQuads<GlowQuad, 16>;

/// One flame sprite of [`flame_quads`]: an offset from the tile's flame anchor
/// (`tileX * 16 - (tileWidth - 16) / 2`, `tileY * 16 + tileTop`), a tint and
/// the absolute source-rectangle top-left inside the `Images/Flame_N` sheet
/// (the tile's own frame coordinates, optionally shifted by `addFr`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlameQuad {
    pub dx: f32,
    pub dy: f32,
    pub color: [f32; 4],
    pub src_x: i16,
    pub src_y: i16,
}

impl Default for FlameQuad {
    fn default() -> Self {
        Self {
            dx: 0.0,
            dy: 0.0,
            color: [0.0; 4],
            src_x: 0,
            src_y: 0,
        }
    }
}

/// The inline flame branch of `DrawSingleTile_Flames`
/// (`TileDrawing.cs:2849-3487`). Callers draw every quad on
/// `TextureAssets.Flames[flame_sheet(kind)]` at the anchor plus `(dx, dy)`
/// with the tile's own frame rectangle shifted by `(src_x, src_y)`.
///
/// The C# branch hard-codes per-style loops that read the same tile frame but
/// disagree with `GetTileFlameData` in colour/offset for a few styles; this
/// port mirrors the drawing branch exactly (that is the one that renders).
#[allow(clippy::too_many_arguments)]
pub fn flame_quads(
    kind: u16,
    tile_x: i32,
    tile_y: i32,
    frame_x: i16,
    frame_y: i16,
    add_fr_x: i16,
    add_fr_y: i16,
    tile_frame_seed: u64,
    global_time: f32,
    disco: [u8; 3],
) -> FlameQuads {
    let mut out = FlameQuads::new();
    // `TileDrawing.cs:2851`.
    let mut seed = frame_seed_for(tile_frame_seed, tile_x, tile_y);
    let sheet = flame_sheet(kind);
    let fx = frame_x;
    let fy = frame_y;
    // Source rectangles: the plain tile frame and the `addFr`-shifted one.
    let plain = (fx, fy);
    let added = (fx + add_fr_x, fy + add_fr_y);

    // A hard-coded spread loop: `count` flames with per-axis jitter
    // `RandomInt(min, max) * mult`, drawn at the anchor plus the offset.
    fn spread(
        out: &mut FlameQuads,
        seed: &mut u64,
        count: i32,
        rx: (i32, i32),
        mx: f32,
        ry: (i32, i32),
        my: f32,
        color: [f32; 4],
        src: (i16, i16),
    ) {
        for _ in 0..count {
            let dx = random_int(seed, rx.0, rx.1) as f32 * mx;
            let dy = random_int(seed, ry.0, ry.1) as f32 * my;
            out.push(FlameQuad {
                dx,
                dy,
                color,
                src_x: src.0,
                src_y: src.1,
            });
        }
    }

    // A single flame with no jitter (`TileDrawing.cs:2965-2968` and peers).
    fn single(out: &mut FlameQuads, color: [f32; 4], src: (i16, i16)) {
        out.push(FlameQuad {
            dx: 0.0,
            dy: 0.0,
            color,
            src_x: src.0,
            src_y: src.1,
        });
    }

    // The `GetTileFlameData`-driven path (`TileDrawing.cs:2969-2984` and peers):
    // the seed quirk `if (seed2 == 0L) seed2 = tileFlameData.flameSeed;` is a
    // no-op by construction (both are `TileFrameSeed ^ position`), ported anyway.
    fn from_data(
        out: &mut FlameQuads,
        seed_in: u64,
        tile_x: i32,
        tile_y: i32,
        kind: u16,
        frame_x: i16,
        frame_y: i16,
        tile_frame_seed: u64,
        global_time: f32,
        disco: [u8; 3],
        src: (i16, i16),
    ) {
        let mut data = tile_flame_data(
            tile_x,
            tile_y,
            kind,
            frame_x,
            frame_y,
            tile_frame_seed,
            global_time,
            disco,
        );
        let mut s = seed_in;
        if s == 0 {
            s = data.seed;
        }
        data.seed = s;
        for _ in 0..data.count {
            let dx = random_int(&mut data.seed, data.rx.0, data.rx.1) as f32 * data.mx;
            let dy = random_int(&mut data.seed, data.ry.0, data.ry.1) as f32 * data.my;
            out.push(FlameQuad {
                dx,
                dy,
                color: data.color,
                src_x: src.0,
                src_y: src.1,
            });
        }
    }

    // `TileDrawing.cs:2892-3485` (`switch (num9)`).
    match sheet {
        // `TileDrawing.cs:2894-2905` — sheet 7: four flames whose offsets are
        // drawn from the seed but drawn at `+ 0f` (C# computes `num93/num94`
        // and discards them; the RNG consumption is the only effect).
        7 => {
            for _ in 0..4 {
                let _dx = random_int(&mut seed, -10, 11) as f32 * 0.15;
                let _dy = random_int(&mut seed, -10, 10) as f32 * 0.15;
                single(&mut out, col(50, 50, 50, 0), plain);
            }
        }
        // `TileDrawing.cs:2906-3013` — sheet 1 (types 33/174).
        1 => {
            let n = frame_y as i32 / 22;
            let flag = n >= 44;
            match n {
                5 | 6 | 7 | 10 => spread(&mut out, &mut seed, 7, (-10, 11), 0.075, (-10, 11), 0.075, col(50, 50, 50, 0), plain),
                8 => spread(&mut out, &mut seed, 7, (-10, 11), 0.3, (-10, 11), 0.3, col(50, 50, 50, 0), plain),
                12 => spread(&mut out, &mut seed, 7, (-10, 11), 0.1, (-10, 1), 0.15, col(50, 50, 50, 0), plain),
                14 => spread(&mut out, &mut seed, 8, (-10, 11), 0.1, (-10, 11), 0.1, col(75, 75, 75, 0), plain),
                16 => spread(&mut out, &mut seed, 4, (-10, 11), 0.15, (-10, 11), 0.15, col(75, 75, 75, 0), plain),
                27 | 28 => single(&mut out, col(75, 75, 75, 0), plain),
                43 => from_data(&mut out, seed, tile_x, tile_y, kind, frame_x, frame_y, tile_frame_seed, global_time, disco, plain),
                _ => {
                    if flag {
                        from_data(&mut out, seed, tile_x, tile_y, kind, frame_x, frame_y, tile_frame_seed, global_time, disco, plain);
                    } else {
                        spread(&mut out, &mut seed, 7, (-10, 11), 0.15, (-10, 1), 0.35, col(100, 100, 100, 0), plain);
                    }
                }
            }
        }
        // `TileDrawing.cs:3014-3118` — sheet 2 (types 100/173).
        2 => {
            let n = frame_y as i32 / 36;
            let flag = n >= 45;
            match n {
                3 => spread(&mut out, &mut seed, 3, (-10, 11), 0.05, (-10, 11), 0.15, col(50, 50, 50, 0), plain),
                6 => spread(&mut out, &mut seed, 5, (-10, 11), 0.15, (-10, 11), 0.15, col(75, 75, 75, 0), plain),
                9 => spread(&mut out, &mut seed, 7, (-10, 11), 0.3, (-10, 11), 0.3, col(100, 100, 100, 0), plain),
                11 => spread(&mut out, &mut seed, 7, (-10, 11), 0.1, (-10, 1), 0.15, col(50, 50, 50, 0), plain),
                13 => spread(&mut out, &mut seed, 8, (-10, 11), 0.1, (-10, 11), 0.1, col(75, 75, 75, 0), plain),
                28 | 29 => single(&mut out, col(75, 75, 75, 0), plain),
                44 => from_data(&mut out, seed, tile_x, tile_y, kind, frame_x, frame_y, tile_frame_seed, global_time, disco, added),
                _ => {
                    if flag {
                        from_data(&mut out, seed, tile_x, tile_y, kind, frame_x, frame_y, tile_frame_seed, global_time, disco, added);
                    } else {
                        spread(&mut out, &mut seed, 7, (-10, 11), 0.15, (-10, 1), 0.35, col(100, 100, 100, 0), added);
                    }
                }
            }
        }
        // `TileDrawing.cs:3119-3238` — sheet 3 (type 34).
        3 => {
            let mut n = frame_y as i32 / 54;
            if frame_x >= 108 {
                n += 37 * (frame_x as i32 / 108);
            }
            let flag = n >= 51;
            match n {
                8 => spread(&mut out, &mut seed, 7, (-10, 11), 0.075, (-10, 11), 0.075, col(50, 50, 50, 0), plain),
                9 => spread(&mut out, &mut seed, 3, (-10, 11), 0.05, (-10, 11), 0.15, col(50, 50, 50, 0), plain),
                11 => spread(&mut out, &mut seed, 7, (-10, 11), 0.3, (-10, 11), 0.3, col(50, 50, 50, 0), plain),
                15 => spread(&mut out, &mut seed, 7, (-10, 11), 0.1, (-10, 1), 0.15, col(50, 50, 50, 0), plain),
                17 | 20 => spread(&mut out, &mut seed, 7, (-10, 11), 0.075, (-10, 11), 0.075, col(50, 50, 50, 0), plain),
                18 => spread(&mut out, &mut seed, 8, (-10, 11), 0.1, (-10, 11), 0.1, col(75, 75, 75, 0), plain),
                34 | 35 => single(&mut out, col(75, 75, 75, 0), plain),
                50 => from_data(&mut out, seed, tile_x, tile_y, kind, frame_x, frame_y, tile_frame_seed, global_time, disco, added),
                _ => {
                    if flag {
                        from_data(&mut out, seed, tile_x, tile_y, kind, frame_x, frame_y, tile_frame_seed, global_time, disco, plain);
                    } else {
                        spread(&mut out, &mut seed, 7, (-10, 11), 0.15, (-10, 1), 0.35, col(100, 100, 100, 0), added);
                    }
                }
            }
        }
        // `TileDrawing.cs:3239-3361` — sheet 4 (type 93). Note the drawing
        // branch styles case 13 with (75,75,75,0) while `GetTileFlameData`
        // uses (50,50,50,0); the C# tables genuinely disagree and both are
        // ported as written.
        4 => {
            let n = frame_y as i32 / 54;
            let flag = n >= 45;
            match n {
                1 => spread(&mut out, &mut seed, 3, (-10, 11), 0.15, (-10, 11), 0.15, col(50, 50, 50, 0), plain),
                2 | 4 => spread(&mut out, &mut seed, 7, (-10, 11), 0.075, (-10, 11), 0.075, col(50, 50, 50, 0), plain),
                3 => spread(&mut out, &mut seed, 7, (-10, 11), 0.2, (-20, 1), 0.35, col(100, 100, 100, 0), plain),
                5 => spread(&mut out, &mut seed, 7, (-10, 11), 0.3, (-10, 11), 0.3, col(50, 50, 50, 0), plain),
                9 => spread(&mut out, &mut seed, 7, (-10, 11), 0.1, (-10, 1), 0.15, col(50, 50, 50, 0), plain),
                13 => spread(&mut out, &mut seed, 8, (-10, 11), 0.1, (-10, 11), 0.1, col(75, 75, 75, 0), plain),
                // `TileDrawing.cs:3306-3312`: two jitter axes at 0.01 and the
                // colour drawn from three more `RandomInt(90, 111)` calls.
                12 => {
                    let dx = random_int(&mut seed, -10, 11) as f32 * 0.01;
                    let dy = random_int(&mut seed, -10, 11) as f32 * 0.01;
                    let r = random_int(&mut seed, 90, 111) as u8;
                    let g = random_int(&mut seed, 90, 111) as u8;
                    let b = random_int(&mut seed, 90, 111) as u8;
                    out.push(FlameQuad {
                        dx,
                        dy,
                        color: col(r, g, b, 0),
                        src_x: plain.0,
                        src_y: plain.1,
                    });
                }
                28 | 29 => single(&mut out, col(75, 75, 75, 0), plain),
                44 => from_data(&mut out, seed, tile_x, tile_y, kind, frame_x, frame_y, tile_frame_seed, global_time, disco, added),
                _ => {
                    if flag {
                        from_data(&mut out, seed, tile_x, tile_y, kind, frame_x, frame_y, tile_frame_seed, global_time, disco, added);
                    } else {
                        spread(&mut out, &mut seed, 7, (-10, 11), 0.15, (-10, 1), 0.35, col(100, 100, 100, 0), added);
                    }
                }
            }
        }
        // `TileDrawing.cs:3362-3455` — sheet 13 (type 42, candles). The nested
        // `default` re-lists `case 29` (unreachable — 29 is in the first
        // group); the port keeps only the reachable arms.
        13 => {
            let n = frame_y as i32 / 36;
            let flag = n >= 51;
            match n {
                1 | 3 | 6 | 8 | 19 | 27 | 29 | 30 | 31 | 32 | 36 | 39 => {
                    spread(&mut out, &mut seed, 7, (-10, 11), 0.15, (-10, 1), 0.35, col(100, 100, 100, 0), plain)
                }
                2 | 16 | 25 => spread(&mut out, &mut seed, 7, (-10, 11), 0.15, (-10, 1), 0.1, col(50, 50, 50, 0), plain),
                34 | 35 => single(&mut out, col(75, 75, 75, 0), plain),
                50 => from_data(&mut out, seed, tile_x, tile_y, kind, frame_x, frame_y, tile_frame_seed, global_time, disco, added),
                _ => {
                    if flag {
                        from_data(&mut out, seed, tile_x, tile_y, kind, frame_x, frame_y, tile_frame_seed, global_time, disco, plain);
                    }
                }
            }
        }
        // `TileDrawing.cs:3456-3485` — torches (sheet 0) and every other sheet:
        // the disco/ultrabright overrides keyed on the torch style.
        _ => {
            let mut color = col(100, 100, 100, 0);
            if kind == 4 {
                match frame_y as i32 / 22 {
                    14 => color = col(disco[0], disco[1], disco[2], 0),
                    22 => color = col(50, 50, 100, 20),
                    23 => color = col(255, 255, 255, 200),
                    _ => {}
                }
            }
            if kind == 646 {
                color = col(100, 100, 100, 150);
            }
            spread(&mut out, &mut seed, 7, (-10, 11), 0.15, (-10, 1), 0.35, color, plain);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// `DrawSingleTile_Flames`' glow branches (`TileDrawing.cs:2707-2848`,
// `:3488-3514`). Every branch draws on the shared anchor
// `(tileX * 16 - (tileWidth - 16) / 2, tileY * 16 + tileTop)` with a source
// rectangle built from the tile's own frame, except the teleporter pulse
// (`:3496`), which centres on `tileX * 16 - tileWidth / 2`, rises 10 px and
// samples the whole sheet. Type 85 (`:2747-2773`, the graveyard tombstone
// flames) has no arm because it renders nothing upstream: the branch is gated
// on `Main.GraveyardVisualIntensity > 0` but takes its data from
// `GetTileFlameData`, which returns `default` for type 85 (`Main.tileFlame[85]`
// is never set, `Main.cs:9586-9598`), so `flameCount == 0` (`:2761`) and the
// draw loop is skipped.

/// Which sheet a [`GlowQuad`] samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GlowSheet {
    /// `TextureAssets.GlowMask[id]` = `Images/Glow_{id}`
    /// (`AssetInitializer.cs:352-354`).
    GlowMask(u16),
    /// `TextureAssets.Flames[i]` = `Images/Flame_{i}`.
    Flames(usize),
    /// A named single sheet (`TextureAssets.FireflyJar`, `Timer`, ...).
    Named(&'static str),
}

impl Default for GlowSheet {
    fn default() -> Self {
        GlowSheet::GlowMask(0)
    }
}

/// One glow overlay quad of `DrawSingleTile_Flames`. `dx`/`dy` are relative to
/// the tile cell origin (`tileX * 16`, `tileY * 16`); the draw size is the
/// source rectangle's (w, h) — except `src.w == 0`, which means the whole
/// sheet at its own pixel size (the `value.Frame()` draws).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlowQuad {
    pub sheet: GlowSheet,
    /// The source rectangle inside the sheet (x, y, w, h); w == 0 selects the
    /// whole sheet.
    pub src: [i32; 4],
    pub dx: f32,
    pub dy: f32,
    /// The normalized `Color(r, g, b, a)` tint.
    pub color: [f32; 4],
}

impl Default for GlowQuad {
    fn default() -> Self {
        Self {
            sheet: GlowSheet::default(),
            src: [0; 4],
            dx: 0.0,
            dy: 0.0,
            color: [0.0; 4],
        }
    }
}

/// The glow overlays of one flame-capable tile (`TileDrawing.cs:2707-2848`,
/// `:3488-3514`). `dd` carries the `GetTileDrawData` metrics (anchor offset,
/// `addFrX`/`addFrY`); `env` the `Main` state the branches read.
#[allow(clippy::too_many_arguments)]
pub fn glow_quads(
    kind: u16,
    tile_x: i32,
    tile_y: i32,
    frame_x: i16,
    frame_y: i16,
    dd: &TileDrawData,
    env: &FlameEnv,
) -> GlowQuads {
    let mut out = GlowQuads::new();
    // `dx`/`dy` are cell-origin-relative: the renderer's anchor already
    // applies `-(tileWidth - 16) / 2` and `tileTop`
    // (`crates/tr-app/src/render/tiles.rs:4730-4733`), so a plain quad sits on
    // `(tileX * 16, tileY * 16)` and only the jitter below (and the
    // teleporter's own `-tileWidth / 2` centring) offsets it.
    let (dx0, dy0) = (0.0f32, 0.0f32);
    let (fx, fy) = (frame_x as i32, frame_y as i32);
    let (w, h) = (dd.width as i32, dd.height as i32);
    // The source-rectangle shapes the branches build: the frame shifted by
    // both `addFr`s, by `addFrX` only (`:2790-2800` — the jars and 581 drop
    // `addFrY`), and the plain / `addFrY`-only frames.
    let full = [fx + dd.add_fr_x as i32, fy + dd.add_fr_y as i32, w, h];
    let no_add_y = [fx + dd.add_fr_x as i32, fy, w, h];
    let plain = [fx, fy, w, h];
    let add_fr_y = [fx, fy + dd.add_fr_y as i32, w, h];
    let opaque = [1.0, 1.0, 1.0, 1.0];

    // `TileDrawing.cs:2709-2728` — the five per-type glow-mask sheets.
    if kind == 548 && fx / 54 > 6 {
        out.push(GlowQuad { sheet: GlowSheet::GlowMask(297), src: full, dx: dx0, dy: dy0, color: opaque });
    }
    if kind == 613 {
        out.push(GlowQuad { sheet: GlowSheet::GlowMask(298), src: full, dx: dx0, dy: dy0, color: opaque });
    }
    if kind == 614 {
        out.push(GlowQuad { sheet: GlowSheet::GlowMask(299), src: full, dx: dx0, dy: dy0, color: opaque });
    }
    if kind == 593 {
        out.push(GlowQuad { sheet: GlowSheet::GlowMask(295), src: full, dx: dx0, dy: dy0, color: opaque });
    }
    if kind == 594 {
        out.push(GlowQuad { sheet: GlowSheet::GlowMask(296), src: full, dx: dx0, dy: dy0, color: opaque });
    }
    // `TileDrawing.cs:2729-2746` — the trophy pedestal's `Flames[15]`
    // overlay, colour-switched on `tileFrameX / 54`.
    if kind == 215 && frame_y < 36 {
        let color = match fx / 54 {
            5 => [
                env.disco[0] as f32 / 255.0,
                env.disco[1] as f32 / 255.0,
                env.disco[2] as f32 / 255.0,
                0.0,
            ],
            14 => col(50, 50, 100, 20),
            15 => col(255, 255, 255, 200),
            _ => col(255, 255, 255, 0),
        };
        out.push(GlowQuad { sheet: GlowSheet::Flames(15), src: add_fr_y, dx: dx0, dy: dy0, color });
    }
    // `TileDrawing.cs:2774-2788` — the sundial's seven-jitter glow. The seed
    // mixes the tile's own cell minus the frame offset
    // (`tileX - tileFrameX / 18`), so the whole multi-cell sundial jitters as
    // one flame.
    if kind == 356 && env.sundial_cooldown == 0 {
        let mut seed = frame_seed_for(
            env.tile_frame_seed,
            tile_x - fx / 18,
            tile_y - fy / 18,
        );
        for _ in 0..7 {
            let dx = random_int(&mut seed, -10, 11) as f32 * 0.15;
            let dy = random_int(&mut seed, -10, 1) as f32 * 0.35;
            out.push(GlowQuad {
                sheet: GlowSheet::GlowMask(325),
                src: add_fr_y,
                dx: dx0 + dx,
                dy: dy0 + dy,
                color: col(100, 100, 100, 0),
            });
        }
    }
    // `TileDrawing.cs:2789-2795` — the moondial glow, one source row per moon
    // phase, tinted `Color.White * mouseTextColor / 255` (all four channels —
    // the alpha rides along, unlike the other glow tints).
    if kind == 663 && env.moondial_cooldown == 0 {
        let m = env.mouse_text_color as f32 / 255.0;
        out.push(GlowQuad {
            sheet: GlowSheet::GlowMask(335),
            src: [fx, fy + dd.add_fr_y as i32 + 54 * env.moon_phase, w, h],
            dx: dx0,
            dy: dy0,
            color: [m, m, m, m],
        });
    }
    // `TileDrawing.cs:2796-2831` — the static per-type overlays.
    if kind == 286 {
        out.push(GlowQuad { sheet: GlowSheet::Named("GlowSnail"), src: full, dx: dx0, dy: dy0, color: col(75, 100, 255, 0) });
    }
    if kind == 582 {
        out.push(GlowQuad { sheet: GlowSheet::GlowMask(293), src: full, dx: dx0, dy: dy0, color: col(200, 100, 100, 0) });
    }
    if kind == 391 {
        out.push(GlowQuad { sheet: GlowSheet::GlowMask(131), src: full, dx: dx0, dy: dy0, color: col(250, 250, 250, 200) });
    }
    if kind == 619 {
        out.push(GlowQuad { sheet: GlowSheet::GlowMask(300), src: full, dx: dx0, dy: dy0, color: col(75, 100, 255, 0) });
    }
    if kind == 270 {
        out.push(GlowQuad { sheet: GlowSheet::Named("FireflyJar"), src: no_add_y, dx: dx0, dy: dy0, color: col(200, 200, 200, 0) });
    }
    if kind == 271 {
        out.push(GlowQuad { sheet: GlowSheet::Named("LightningBugJar"), src: no_add_y, dx: dx0, dy: dy0, color: col(200, 200, 200, 0) });
    }
    if kind == 581 {
        out.push(GlowQuad { sheet: GlowSheet::GlowMask(291), src: no_add_y, dx: dx0, dy: dy0, color: col(200, 200, 200, 0) });
    }
    // `TextureAssets.JellyfishBowl[type - 316]` = `Images/jellyfishBowl{1..3}`
    // (`AssetInitializer.cs:329-330`).
    if (316..=318).contains(&kind) {
        let name = match kind {
            316 => "jellyfishBowl1",
            317 => "jellyfishBowl2",
            _ => "jellyfishBowl3",
        };
        out.push(GlowQuad { sheet: GlowSheet::Named(name), src: full, dx: dx0, dy: dy0, color: col(200, 200, 200, 0) });
    }
    // `TileDrawing.cs:2828-2831` — the Christmas-light strand's lit bulbs.
    if kind == 149 && frame_x < 54 {
        out.push(GlowQuad { sheet: GlowSheet::Named("XmasLight"), src: plain, dx: dx0, dy: dy0, color: col(200, 200, 200, 0) });
    }
    // `TileDrawing.cs:2832-2848` — the campfire variants on `Flames[9..12]`.
    if matches!(kind, 300 | 302 | 303 | 306) {
        let sheet = match kind {
            302 => 10,
            303 => 11,
            306 => 12,
            _ => 9,
        };
        out.push(GlowQuad { sheet: GlowSheet::Flames(sheet), src: add_fr_y, dx: dx0, dy: dy0, color: col(200, 200, 200, 0) });
    }
    // `TileDrawing.cs:3488-3495` — the timer face and the sun altar.
    if kind == 144 {
        out.push(GlowQuad { sheet: GlowSheet::Named("Timer"), src: plain, dx: dx0, dy: dy0, color: col(200, 200, 200, 0) });
    }
    if kind == 237 {
        // `new Color(Main.mouseTextColor / 2, ..., 0)` — integer division.
        let m = (env.mouse_text_color / 2) as f32 / 255.0;
        out.push(GlowQuad { sheet: GlowSheet::Named("SunAltar"), src: plain, dx: dx0, dy: dy0, color: [m, m, m, 0.0] });
    }
    // `TileDrawing.cs:3496-3513` — the teleporter pulse: only the top-left
    // cell of the 3x3 frame draws, on the whole `Glow_334` sheet, 10 px up
    // and centred on `tileX * 16 - tileWidth / 2`.
    if kind == 658 && fx % 36 == 0 && fy % 54 == 0 {
        let n = fy / 54;
        if n != 2 {
            let m = env.mouse_text_color as f32 / 255.0;
            let mut color = [m, m, m, 0.0];
            if n == 0 {
                // `color5 *= 0.75f` (`TileDrawing.cs:3507-3511`): XNA's
                // `Color * float` multiplies each byte and truncates
                // (`(byte)(value.R * 0.75f)`), so quantise through 0..255
                // before renormalising — with mouseTextColor 225 that is
                // 168/255, not 168.75/255.
                for c in color.iter_mut() {
                    *c = ((*c * 255.0 * 0.75) as i32 as f32) / 255.0;
                }
            }
            out.push(GlowQuad {
                sheet: GlowSheet::GlowMask(334),
                // `src = [0, 0, 0, 0]`: the renderer resolves the whole-sheet
                // frame (`value3.Frame()`).
                src: [0, 0, 0, 0],
                // The caller's anchor already subtracts `(tileWidth - 16) / 2`;
                // the C# pulse centres on `-tileWidth / 2`, so the remainder
                // here is `-tileWidth/2 + (tileWidth-16)/2` = -8 px.
                dx: -(dd.width as f32) * 0.5 + (dd.width as f32 - 16.0) * 0.5,
                dy: dy0 - 10.0,
                color,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shared seed for the oracles below: `0x5F3759DF` (the port's
    /// [`TILE_FRAME_SEED_INIT`]) at tile (10, 10), i.e.
    /// `TileFrameSeed ^ (10 << 32 | 10)`.
    fn seed0() -> u64 {
        frame_seed_for(TILE_FRAME_SEED_INIT, 10, 10)
    }

    #[test]
    fn random_int_matches_the_csharp_lcg() {
        // Values precomputed with the exact C# algorithm
        // (`Utils.RandomNextSeed`/`RandomNext`/`RandomInt`):
        // seed=0xa5f3759d5 → RandomInt(-10,11) = -9, then -1, -3, 10, 0, 5, 2.
        let mut s = seed0();
        let seq: Vec<i32> = (0..7).map(|_| random_int(&mut s, -10, 11)).collect();
        assert_eq!(seq, [-9, -1, -3, 10, 0, 5, 2]);
        // RandomInt(-10,1) draws: 0, -10, -1, -8, -8, -6, -7.
        let mut s = seed0();
        let seq: Vec<i32> = (0..7).map(|_| random_int(&mut s, -10, 1)).collect();
        assert_eq!(seq, [0, -10, -1, -8, -8, -6, -7]);
        // Power-of-two range consumes the generator through the shift branch:
        // RandomInt(0, 16) from a fresh seed 0x5F3759DF.
        let mut s = TILE_FRAME_SEED_INIT;
        let seq: Vec<i32> = (0..4).map(|_| random_int(&mut s, 0, 16)).collect();
        assert_eq!(seq, [13, 12, 15, 7]);
    }

    #[test]
    fn frame_seed_mixes_the_tile_position() {
        // `Main.TileFrameSeed ^ ((long)tileX << 32 | (uint)tileY)`.
        assert_eq!(frame_seed_for(0, 0, 0), 0);
        assert_eq!(frame_seed_for(0x1234, 10, 10), 0x1234 ^ 0xA_0000_000A);
        // Negative X sign-extends into the high word, like the C# `(long)x << 32`.
        assert_eq!(frame_seed_for(0, -1, 0), 0xFFFF_FFFF_0000_0000);
        // `(uint)tileY` zero-extends, so a negative Y only fills the low word
        // (the sundial seeds `tileY - tileFrameY / 18`, negative near the top).
        assert_eq!(frame_seed_for(0, 0, -1), 0x0000_0000_FFFF_FFFF);
        assert_eq!(frame_seed_for(0, 1, 5), 1 << 32 | 5);
    }

    #[test]
    fn flame_sheet_matches_the_type_switch() {
        // `TileDrawing.cs:1903-1940`.
        let table = [
            (4u16, 0usize),
            (33, 1),
            (174, 1),
            (100, 2),
            (173, 2),
            (34, 3),
            (93, 4),
            (49, 5),
            (98, 6),
            (35, 7),
            (42, 13),
            (372, 16),
            (646, 17),
        ];
        for (kind, sheet) in table {
            assert_eq!(flame_sheet(kind), sheet, "type {kind}");
        }
        // Unknown types keep the C# `num = 0` initialiser.
        assert_eq!(flame_sheet(999), 0);
    }

    #[test]
    fn tile_flame_table_lists_the_main_types() {
        // `Main.cs:9586-9598`.
        for kind in [4, 33, 34, 35, 42, 49, 93, 98, 100, 173, 174, 372, 646] {
            assert!(tile_flame(kind), "type {kind}");
        }
        for kind in [0, 1, 2, 19, 270, 271, 581, 300] {
            assert!(!tile_flame(kind), "type {kind}");
        }
    }

    #[test]
    fn torch_flame_uses_the_default_spread() {
        // `TileDrawing.cs:2687-2700` (num 0 → default): 7 flames,
        // Color(100,100,100,0), x in [-10,11]*0.15, y in [-10,1]*0.35.
        let d = tile_flame_data(10, 10, 4, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [255, 0, 0]);
        assert_eq!(d.sheet, 0);
        assert_eq!(d.count, 7);
        assert_eq!(d.color, col(100, 100, 100, 0));
        assert_eq!((d.rx, d.ry), ((-10, 11), (-10, 1)));
        assert_eq!((d.mx, d.my), (0.15, 0.35));
        assert_eq!(d.seed, seed0());
    }

    #[test]
    fn torch_disco_style_gets_the_disco_colour() {
        // `TileDrawing.cs:2690-2693`: `tileFrameY / 22 == 14` (disco torch).
        let d = tile_flame_data(10, 10, 4, 0, 14 * 22, TILE_FRAME_SEED_INIT, 0.0, [12, 34, 56]);
        assert_eq!(d.color, col(12, 34, 56, 0));
        // Style 22/23 override in the *drawing* branch only; `GetTileFlameData`
        // keeps the plain/Disco colour split.
        let d22 = tile_flame_data(10, 10, 4, 0, 22 * 22, TILE_FRAME_SEED_INIT, 0.0, [12, 34, 56]);
        assert_eq!(d22.color, col(100, 100, 100, 0));
    }

    #[test]
    fn candelabra_sheet_seven_is_four_steady_flames() {
        // `TileDrawing.cs:1948-1957`.
        let d = tile_flame_data(10, 10, 35, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        assert_eq!(d.sheet, 7);
        assert_eq!(d.count, 4);
        assert_eq!(d.color, col(50, 50, 50, 0));
        assert_eq!(d.ry, (-10, 10)); // note: XMax 11, YMax 10 in C#
        assert_eq!(d.rx, (-10, 11));
    }

    #[test]
    fn chandelier_styles_map_to_their_table_rows() {
        // `TileDrawing.cs:1958-2097`, sheet 1 keyed on `frameY / 22`.
        let mk = |fy: i16| tile_flame_data(10, 10, 33, 0, fy, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        let d = mk(5 * 22);
        assert_eq!((d.count, d.mx, d.my), (7, 0.075, 0.075));
        assert_eq!(d.color, col(50, 50, 50, 0));
        let d = mk(8 * 22);
        assert_eq!((d.count, d.mx, d.my), (7, 0.3, 0.3));
        let d = mk(12 * 22);
        assert_eq!((d.count, d.ry), (7, (-10, 1)));
        let d = mk(14 * 22);
        assert_eq!((d.count, d.color), (8, col(75, 75, 75, 0)));
        let d = mk(16 * 22);
        assert_eq!((d.count, d.mx), (4, 0.15));
        let d = mk(27 * 22);
        assert_eq!((d.count, d.mx), (1, 0.0));
        // 43 = fallen-star furniture colour; at time 0 the lerp is 0.5 → 75.
        let d = mk(43 * 22);
        assert_eq!(d.count, 1);
        assert_eq!(d.color, [150.0 / 255.0, 75.0 / 255.0, 75.0 / 255.0, 50.0 / 255.0]);
        // 44 = three (200,200,200,150) flames.
        let d = mk(44 * 22);
        assert_eq!((d.count, d.color), (3, col(200, 200, 200, 150)));
        // Off rows draw nothing.
        let d = mk(47 * 22);
        assert_eq!(d.count, 0);
    }

    #[test]
    fn chandelier_sheet_three_adds_the_frame_x_block() {
        // `TileDrawing.cs:2237-2241`: `num2 += 37 * (frameX / 108)` once
        // `frameX >= 108`.
        let d = tile_flame_data(10, 10, 34, 108, 8 * 54, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        // 8 + 37*1 = 45 → falls through to the default row.
        assert_eq!(d.count, 7);
        assert_eq!(d.color, col(100, 100, 100, 0));
        let d = tile_flame_data(10, 10, 34, 0, 8 * 54, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        assert_eq!((d.count, d.mx, d.my), (7, 0.075, 0.075));
        let d = tile_flame_data(10, 10, 34, 216, 9 * 54, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        // 9 + 74 = 83 → default row.
        assert_eq!(d.count, 7);
        let d = tile_flame_data(10, 10, 34, 0, 9 * 54, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        // Style 9: three wide flames, ±2 px jitter.
        assert_eq!((d.count, d.rx, d.mx), (3, (-1, 1), 2.0));
    }

    #[test]
    fn sheet_four_style_three_spreads_downwards() {
        // `TileDrawing.cs:2414-2423`: y in [-20, 1], mult 0.35.
        let d = tile_flame_data(10, 10, 93, 0, 3 * 54, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        assert_eq!(d.sheet, 4);
        assert_eq!(d.ry, (-20, 1));
        assert_eq!((d.mx, d.my), (0.2, 0.35));
        assert_eq!(d.color, col(100, 100, 100, 0));
    }

    #[test]
    fn candle_styles_key_on_frame_y_over_36() {
        // `TileDrawing.cs:2548-2686`, sheet 13.
        let mk = |fy: i16| tile_flame_data(10, 10, 42, 0, fy, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        let d = mk(1 * 36);
        assert_eq!((d.count, d.color, d.my), (7, col(100, 100, 100, 0), 0.35));
        let d = mk(2 * 36);
        assert_eq!((d.count, d.color, d.my), (7, col(50, 50, 50, 0), 0.1));
        let d = mk(11 * 36);
        assert_eq!((d.count, d.ry), (7, (-10, 11)));
        let d = mk(34 * 36);
        assert_eq!(d.count, 1);
        // Off styles and the unknown default both give count 0 here.
        assert_eq!(mk(54 * 36).count, 0);
        assert_eq!(mk(700 * 36).count, 0);
    }

    #[test]
    fn jar_types_use_their_own_table_rows() {
        // `TileDrawing.cs:1872-1894`.
        let d = tile_flame_data(10, 10, 270, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        assert_eq!((d.count, d.color), (1, col(200, 200, 200, 0)));
        let d = tile_flame_data(10, 10, 271, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        assert_eq!((d.count, d.color), (1, col(200, 200, 200, 0)));
        let d = tile_flame_data(10, 10, 581, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        assert_eq!((d.count, d.color), (1, col(200, 100, 100, 0)));
        // Non-flame tiles get the zeroed struct.
        assert_eq!(
            tile_flame_data(10, 10, 1, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]),
            TileFlameData::default()
        );
    }

    #[test]
    fn furniture_colours_follow_the_time_triangle() {
        // `GetFallenStarFurnitureFlameColor`: `(int)(150 * WrappedLerp(0.5, 1, t))`.
        // t = 1.0 → triangle 1.0 → 150; t = 2.0 → triangle 0.5 → 75.
        let full = tile_flame_data(10, 10, 33, 0, 43 * 22, TILE_FRAME_SEED_INIT, 1.0, [0, 0, 0]);
        assert_eq!(full.color, [150.0 / 255.0, 150.0 / 255.0, 150.0 / 255.0, 50.0 / 255.0]);
        let half = tile_flame_data(10, 10, 33, 0, 43 * 22, TILE_FRAME_SEED_INIT, 2.0, [0, 0, 0]);
        assert_eq!(half.color, [150.0 / 255.0, 75.0 / 255.0, 75.0 / 255.0, 50.0 / 255.0]);
        // Hallowed: base (170,170,170,75); t = 1.0 → scale 1.0.
        let d = tile_flame_data(10, 10, 33, 0, 45 * 22, TILE_FRAME_SEED_INIT, 1.0, [0, 0, 0]);
        assert_eq!(d.color, [170.0 / 255.0, 170.0 / 255.0, 170.0 / 255.0, 75.0 / 255.0]);
        // `GetWrappedFurnitureFlameColor` (`TileDrawing.cs:1864-1868`) applies
        // `WrappedLerp(min, 1f, GlobalTimeWrappedHourly % 2f / 2f)` and XNA's
        // `Color * float` truncates every channel through a byte. The triangle
        // peaks at t = 1.0 (percent 0.5 → num 1.0 → scale 1.0), so the
        // truncation is only visible on a ramp: t = 0.5 → percent 0.25 →
        // num 0.5 → scale 0.875 (cloud, min 0.75) and 0.625 (librarian /
        // forbidden / boulder, min 0.25), i.e. bytes 223/255 and 159/255 —
        // not the float 0.875 / 0.625.
        let c = wrapped_white_furniture_flame_color(0, 0.5);
        assert_eq!(c, [223.0 / 255.0, 223.0 / 255.0, 223.0 / 255.0, 0.0]);
        let c = wrapped_white_furniture_flame_color(1, 0.5);
        assert_eq!(c, [159.0 / 255.0, 159.0 / 255.0, 159.0 / 255.0, 0.0]);
        // At the peak every channel is already 255, so no truncation loss.
        let c = wrapped_white_furniture_flame_color(0, 1.0);
        assert_eq!(c, [1.0, 1.0, 1.0, 0.0]);
    }

    #[test]
    fn torch_quads_follow_the_lcg_sequence() {
        // `TileDrawing.cs:3456-3485`: seven quads, colour (100,100,100,0),
        // offsets (RandomInt(-10,11)*0.15, RandomInt(-10,1)*0.35). The oracle
        // sequence was precomputed with the exact C# algorithm:
        // (-9,-10) (-3,-8) (0,-6) (2,-2) (-3,-4) (1,-9) (-8,-3).
        let q = flame_quads(4, 10, 10, 0, 0, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [255, 0, 0]);
        assert_eq!(q.len(), 7);
        let expect = [
            (-9.0, -10.0),
            (-3.0, -8.0),
            (0.0, -6.0),
            (2.0, -2.0),
            (-3.0, -4.0),
            (1.0, -9.0),
            (-8.0, -3.0),
        ];
        for (quad, (x, y)) in q.iter().zip(expect) {
            assert_eq!((quad.dx, quad.dy), (x * 0.15, y * 0.35));
            assert_eq!(quad.color, col(100, 100, 100, 0));
            assert_eq!((quad.src_x, quad.src_y), (0, 0));
        }
        // All quads sample the sheet-0 texture at the tile's 20x20 frame.
        assert_eq!(flame_sheet(4), 0);
    }

    #[test]
    fn candelabra_quads_discard_their_offsets() {
        // `TileDrawing.cs:2894-2905`: four flames at (0,0); the two
        // RandomInt calls per flame only advance the seed. Oracle:
        // (-9,-8) (-3,-9) (0,0) (2,-2).
        let q = flame_quads(35, 10, 10, 44, 0, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        assert_eq!(q.len(), 4);
        for quad in &q {
            assert_eq!((quad.dx, quad.dy), (0.0, 0.0));
            assert_eq!(quad.color, col(50, 50, 50, 0));
            assert_eq!((quad.src_x, quad.src_y), (44, 0));
        }
        // The seed advanced by 8 RandomInt calls: the next draw with the same
        // tile is NOT a repeat of the oracle sequence (unlike a stateless call).
        let q2 = flame_quads(35, 10, 10, 44, 0, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        assert_eq!(q, q2, "flame quads are a pure function of the seed");
    }

    #[test]
    fn candle_quads_use_the_style_multipliers() {
        // Style 2 (`frameY / 36 == 2`): 7 flames, x*0.15, y*0.1, colour (50,50,50,0).
        let q = flame_quads(42, 10, 10, 0, 2 * 36, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        assert_eq!(q.len(), 7);
        // The pair oracle for the x/y draw order: (-9,-10) (-3,-8) (0,-6) ...
        assert_eq!((q[0].dx, q[0].dy), (-9.0 * 0.15, -10.0 * 0.1));
        assert_eq!((q[1].dx, q[1].dy), (-3.0 * 0.15, -8.0 * 0.1));
        assert_eq!(q[0].color, col(50, 50, 50, 0));
        // Style 34/35: a single steady flame.
        let q = flame_quads(42, 10, 10, 0, 34 * 36, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        assert_eq!(q.len(), 1);
        assert_eq!((q[0].dx, q[0].dy), (0.0, 0.0));
    }

    #[test]
    fn sheet_four_style_twelve_draws_the_random_colour() {
        // `TileDrawing.cs:3306-3312`: dx/dy at 0.01 then three RandomInt(90,111).
        // Oracle from seed 0xa5f3759d5: dx=-9, dy=-1, rgb=(97,110,100).
        let q = flame_quads(93, 10, 10, 0, 12 * 54, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        assert_eq!(q.len(), 1);
        assert_eq!((q[0].dx, q[0].dy), (-9.0 * 0.01, -1.0 * 0.01));
        assert_eq!(q[0].color, col(97, 110, 100, 0));
    }

    #[test]
    fn data_driven_paths_forward_to_get_tile_flame_data() {
        // Sheet 2 style 44 (`TileDrawing.cs:3074-3089`): one fallen-star flame
        // on the `addFr`-shifted source rect; at time 1.0 the colour is
        // (150,150,150,50). The source rect is absolute: (frameX + addFrX,
        // frameY + addFrY) = (22, 44*36 + 6).
        let q = flame_quads(100, 10, 10, 18, 44 * 36, 4, 6, TILE_FRAME_SEED_INIT, 1.0, [0, 0, 0]);
        assert_eq!(q.len(), 1);
        assert_eq!((q[0].dx, q[0].dy), (0.0, 0.0));
        assert_eq!(q[0].color, [150.0 / 255.0, 150.0 / 255.0, 150.0 / 255.0, 50.0 / 255.0]);
        assert_eq!((q[0].src_x, q[0].src_y), (22, 44 * 36 + 6));
        // Sheet 13 style 51+ uses the flag path (`TileDrawing.cs:3434-3452`).
        let q = flame_quads(42, 10, 10, 0, 51 * 36, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        // GetTileFlameData sheet 13, style 51 → 3 (200,200,200,150) flames.
        assert_eq!(q.len(), 3);
        assert_eq!(q[0].color, col(200, 200, 200, 150));
    }

    #[test]
    fn shadow_candle_overrides_the_default_colour() {
        // `TileDrawing.cs:3474-3477`: type 646 → Color(100,100,100,150).
        let q = flame_quads(646, 10, 10, 0, 0, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [0, 0, 0]);
        assert_eq!(q.len(), 7);
        assert_eq!(q[0].color, col(100, 100, 100, 150));
    }

    #[test]
    fn tile_frame_seed_advances_on_the_vanilla_cadence() {
        // `Main.cs:63404-63408`: `_drawCycleCounter` starts at 0 (`Main.cs:427`),
        // so the very first draw already steps `TileFrameSeed` once and every
        // fifth draw after that — 12 steps per second at 60 fps. The port
        // folds the same `1 + elapsed` steps out of the animation clock, so
        // equal times give equal seeds and the seed always moves forward.
        let first = random_next_seed(TILE_FRAME_SEED_INIT);
        assert_eq!(tile_frame_seed_at(0.0), first);
        assert_eq!(tile_frame_seed_at(1.0 / 12.0), random_next_seed(first));
        let mut expected = TILE_FRAME_SEED_INIT;
        for _ in 0..25 {
            expected = random_next_seed(expected);
        }
        assert_eq!(tile_frame_seed_at(2.0), expected);
        // Sub-steps truncate: below the first 12 Hz boundary only the
        // pre-first-draw step has happened.
        assert_eq!(tile_frame_seed_at(0.08), first);
        // Negative clocks clamp to the first-draw seed.
        assert_eq!(tile_frame_seed_at(-5.0), first);
    }

    #[test]
    fn tile_frame_seed_jump_ahead_matches_the_lcg_loop() {
        // The O(log steps) affine jump must reproduce the straight
        // `random_next_seed` chain bit for bit. `anim_time` is nudged just past
        // the 12 Hz boundary so the `as u64` truncation lands on `n` exactly;
        // the first draw already carries the pre-first-draw step.
        let mut expected = random_next_seed(TILE_FRAME_SEED_INIT);
        for n in 0..=200u64 {
            assert_eq!(
                tile_frame_seed_at(n as f32 / 12.0 + 1.0e-4),
                expected,
                "steps {n}"
            );
            expected = random_next_seed(expected);
        }
    }

    #[test]
    fn a5_c0145_tile_frame_seed_caches_per_time_step() {
        // 123.0 s → steps = 1 + 123*12 = 1477. Verify the cached result equals
        // the straight LCG chain, then that repeat per-tile calls in a frame
        // (and sub-step times in the same 12 Hz bucket) neither recompute nor
        // change the value, while the next bucket does recompute.
        let t = 123.0f32;
        let mut expected = TILE_FRAME_SEED_INIT;
        for _ in 0..1477 {
            expected = random_next_seed(expected);
        }
        let before = TILE_FRAME_SEED_TEST_COMPUTES.load(Ordering::Relaxed);
        assert_eq!(tile_frame_seed_at(t), expected);
        assert_eq!(
            TILE_FRAME_SEED_TEST_COMPUTES.load(Ordering::Relaxed),
            before + 1,
            "first call for a time step computes the jump"
        );
        for _ in 0..1000 {
            assert_eq!(tile_frame_seed_at(t), expected);
        }
        assert_eq!(tile_frame_seed_at(t + 0.01), expected);
        assert_eq!(
            TILE_FRAME_SEED_TEST_COMPUTES.load(Ordering::Relaxed),
            before + 1,
            "repeat calls at one anim_time must hit the cache"
        );
        for _ in 0..12 {
            expected = random_next_seed(expected);
        }
        assert_eq!(tile_frame_seed_at(124.0), expected);
        assert_eq!(TILE_FRAME_SEED_TEST_COMPUTES.load(Ordering::Relaxed), before + 1);
    }

    fn env() -> FlameEnv {
        FlameEnv {
            tile_frame_seed: TILE_FRAME_SEED_INIT,
            global_time: 0.0,
            disco: [255, 0, 0],
            mouse_text_color: 225,
            moon_phase: 3,
            sundial_cooldown: 0,
            moondial_cooldown: 0,
        }
    }

    /// AUDIT-5 C0633 — the flame/glow branches return inline stack buffers
    /// (no per-tile `Vec` heap allocation) and still iterate by value/reference.
    #[test]
    fn a5_c0633_quad_buffers_are_inline_not_heap_vecs() {
        let f = std::mem::size_of::<FlameQuad>();
        let g = std::mem::size_of::<GlowQuad>();
        assert!(
            std::mem::size_of::<FlameQuads>() >= 16 * f,
            "FlameQuads must hold 16 quads inline, not a Vec header"
        );
        assert!(
            std::mem::size_of::<GlowQuads>() >= 16 * g,
            "GlowQuads must hold 16 quads inline, not a Vec header"
        );
        let q = flame_quads(4, 10, 10, 0, 0, 0, 0, TILE_FRAME_SEED_INIT, 0.0, [255, 0, 0]);
        assert_eq!(q.len(), 7);
        let mut seen = 0;
        for quad in q {
            assert_eq!(quad.color, col(100, 100, 100, 0));
            seen += 1;
        }
        assert_eq!(seen, 7, "by-value IntoIterator yields every quad");
        let dd = TileDrawData::default();
        let e = env();
        let gq = glow_quads(356, 10, 10, 36, 54, &dd, &e);
        assert_eq!(gq.len(), 7);
        assert_eq!((&gq).into_iter().count(), 7, "by-ref IntoIterator yields every quad");
        let mut borrowed = 0;
        for quad in &gq {
            assert_eq!(quad.sheet, GlowSheet::GlowMask(325));
            borrowed += 1;
        }
        assert_eq!(borrowed, 7);
        // A by-value renderer loop consumes the inline buffer without a Vec.
        let mut drawn = 0;
        for quad in glow_quads(613, 10, 10, 36, 54, &dd, &e) {
            assert_eq!(quad.sheet, GlowSheet::GlowMask(298));
            drawn += 1;
        }
        assert_eq!(drawn, 1);
    }

    #[test]
    fn glow_quads_match_the_branch_table() {
        let dd = TileDrawData::default();
        let e = env();
        // `TileDrawing.cs:2713-2716`: type 613 draws GlowMask[298] on the
        // `addFr`-shifted tile frame, white, on the standard anchor.
        let q = glow_quads(613, 10, 10, 36, 54, &dd, &e);
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].sheet, GlowSheet::GlowMask(298));
        assert_eq!(q[0].src, [36, 54, 16, 16]);
        assert_eq!((q[0].dx, q[0].dy), (0.0, 0.0));
        assert_eq!(q[0].color, [1.0; 4]);
        // `:2828-2831`: Xmas lights only glow on the first strand cell.
        assert!(glow_quads(149, 10, 10, 54, 0, &dd, &e).is_empty());
        let q = glow_quads(149, 10, 10, 0, 0, &dd, &e);
        assert_eq!(q[0].sheet, GlowSheet::Named("XmasLight"));
        assert_eq!(q[0].color, col(200, 200, 200, 0));
        // `:2832-2848`: the campfire picks Flames[9..12] per variant.
        for (kind, sheet) in [(300u16, 9usize), (302, 10), (303, 11), (306, 12)] {
            let q = glow_quads(kind, 10, 10, 0, 0, &dd, &e);
            assert_eq!(q[0].sheet, GlowSheet::Flames(sheet), "kind {kind}");
            assert_eq!(q[0].color, col(200, 200, 200, 0));
        }
        // `:3488-3495`: the sun altar tints with `mouseTextColor / 2`.
        let q = glow_quads(237, 10, 10, 0, 0, &dd, &e);
        assert_eq!(q[0].color, col(112, 112, 112, 0));
        // Non-glow tiles stay empty.
        assert!(glow_quads(4, 10, 10, 0, 0, &dd, &e).is_empty());
        assert!(glow_quads(1, 10, 10, 0, 0, &dd, &e).is_empty());
        // `:2747-2773`: type 85's graveyard branch emits nothing even at full
        // `GraveyardVisualIntensity`, because `GetTileFlameData(85)` is
        // `default` (`Main.tileFlame[85]` is false → `flameCount == 0`, `:2761`).
        assert!(glow_quads(85, 10, 10, 0, 0, &dd, &e).is_empty());
    }

    #[test]
    fn dial_glows_follow_their_cooldown_and_phase() {
        let dd = TileDrawData::default();
        // `TileDrawing.cs:2774-2788`: the sundial draws seven jittered quads on
        // `GlowMask[325]`; the seed mixes `tile - frame / 18`.
        let q = glow_quads(356, 10, 10, 36, 54, &dd, &env());
        assert_eq!(q.len(), 7);
        let mut seed = frame_seed_for(TILE_FRAME_SEED_INIT, 10 - 36 / 18, 10 - 54 / 18);
        for quad in &q {
            assert_eq!(
                (quad.dx, quad.dy),
                (
                    random_int(&mut seed, -10, 11) as f32 * 0.15,
                    random_int(&mut seed, -10, 1) as f32 * 0.35
                )
            );
            assert_eq!(quad.color, col(100, 100, 100, 0));
        }
        // A non-zero cooldown silences it.
        let mut e = env();
        e.sundial_cooldown = 1;
        assert!(glow_quads(356, 10, 10, 36, 54, &dd, &e).is_empty());
        // `:2789-2795`: the moondial rides the moon phase's 54 px row and
        // `Color.White * mouseTextColor / 255` (alpha included).
        let q = glow_quads(663, 10, 10, 0, 0, &dd, &env());
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].src, [0, 54 * 3, 16, 16]);
        assert_eq!(q[0].color, [225.0 / 255.0; 4]);
        let mut e = env();
        e.moondial_cooldown = 1;
        assert!(glow_quads(663, 10, 10, 0, 0, &dd, &e).is_empty());
    }

    #[test]
    fn teleporter_pulse_draws_one_cell() {
        // `TileDrawing.cs:3496-3513`: the pulse draws for the frame cells with
        // `frameX % 36 == 0` (the left/right columns of the 3x3 — 0 and 36 of
        // {0,18,36}) and `frameY % 54 == 0` (the top row), on the whole
        // `Glow_334` sheet (src w == 0), 10 px up and centred on
        // `tileX * 16 - tileWidth / 2`.
        let dd = TileDrawData {
            width: 48,
            height: 48,
            ..TileDrawData::default()
        };
        let e = env();
        assert!(glow_quads(658, 10, 10, 18, 0, &dd, &e).is_empty(), "middle column");
        assert!(glow_quads(658, 10, 10, 0, 18, &dd, &e).is_empty(), "middle row");
        // Top-left cell → row `num136 == 0` → `color5 *= 0.75f`
        // (`TileDrawing.cs:3507-3511`): XNA's byte multiply truncates
        // 225 * 0.75 = 168.75 to the byte 168, so the normalised tint is
        // 168/255 (rgb only — the alpha started at 0).
        let m = 168.0f32 / 255.0;
        let q = glow_quads(658, 10, 10, 0, 0, &dd, &e);
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].sheet, GlowSheet::GlowMask(334));
        assert_eq!(q[0].src, [0, 0, 0, 0]);
        // The renderer anchor already carries `-(tileWidth - 16) / 2`, so the
        // quad only adds the remaining `-8` (`-tileWidth/2 + (tileWidth-16)/2`).
        assert_eq!((q[0].dx, q[0].dy), (-8.0, -10.0));
        assert_eq!(q[0].color, [m, m, m, 0.0]);
        // Top-right cell is row 0 too and draws the same pulse.
        let q = glow_quads(658, 10, 10, 36, 0, &dd, &e);
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].color, [m, m, m, 0.0]);
        // Non-zero rows (`num136 == 2`) draw nothing.
        assert!(glow_quads(658, 10, 10, 0, 108, &dd, &e).is_empty());
    }

    /// C1078/C0635 — `tile_flame`/`has_glow_branch` are O(1) `match` lookups
    /// and stay identical to the `Main.tileFlame` / `GLOW_BRANCH` tables.
    #[test]
    fn a5_c1078_flame_lookups_match_their_tables_for_all_ids() {
        for kind in 0..=1024u16 {
            assert_eq!(
                tile_flame(kind),
                TILE_FLAME.contains(&kind),
                "tile_flame({kind})"
            );
            assert_eq!(
                has_glow_branch(kind),
                GLOW_BRANCH.contains(&kind),
                "has_glow_branch({kind})"
            );
        }
    }
}
