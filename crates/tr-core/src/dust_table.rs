//! The per-type dust colour table: `Dust.GetAlpha` (`Dust.cs:2502-2804`),
//! `Dust.GetColor` (`Dust.cs:2806-2850`) and the two visual accessors
//! (`Dust.cs:2852-2868`).
//!
//! # Scope (S1-E-2)
//!
//! This is the *data* half of the ROADMAP row: the per-type **colour** and
//! **fade** columns as pure functions over a [`Dust`] record. The row's other
//! columns belong to the tasks that own their consumers, so nothing is
//! duplicated here:
//!
//! - **gravity / `noGravity` / velocity scaling** - the spawn-time half is
//!   already verbatim in [`crate::particles::DustPool::new_dust`]
//!   (`Dust.cs:221-259`, S1-E-1); the per-tick half is the `UpdateDust` chain
//!   (`Dust.cs:1894-1904`) and is sequenced by S1-E-3.
//! - **light** - the ~70 `Lighting.AddLight` arms spread over
//!   `Dust.cs:496-2389` need the entity-light seam, i.e. S1-E-5.
//! - **the id names** - `DustID`'s 184 primary named constants (+ the 23
//!   `t_*`/Gem aliases, 207 rows) are transcribed at
//!   `tr-app::id_tables::DUST_ID` (S1-F-6); the port keeps no second copy.
//!
//! Two arms read `Main` globals: type 157 reads `Main.mouseTextColor`
//! (`Dust.cs:2707`) and type 327 reads `Main.rand` + `Main.Disco*` +
//! `Main.dayTime` (`Dust.cs:2735-2753`). They are ported at
//! [`get_alpha_with_globals`] (W4-d54 gap-closure G3/G4, research/131 §7.2):
//! the pure [`get_alpha`] keeps its two-argument shape for callers that
//! draw only global-free types, and the globals seam folds the two arms in
//! at their exact C# positions. The 327 arm carries a verbatim C# quirk —
//! `(int)(sum) * 255` truncates BEFORE the multiply, the sum is always
//! `< 1`, so the colour never changes but the three `NextFloat` draws still
//! ride the stream.
//!
//! KEEP-ONE (W4-g13 retire phase, research/210 §6): this file is edited on
//! BOTH `task/W4-g13-dust-main-sites-3` and `task/W4-d54-dust-sites-world`;
//! d54's single-seam shape (`DustDrawGlobals` + `get_alpha_with_globals`)
//! is canonical and taken VERBATIM from d54 tip `1d16ef4e` (blob
//! `58305d0a8`), retiring g13's two staged seams
//! (`get_alpha_mouse_text`/`get_alpha_disco`, `daf7b780`). The merger
//! resolves per-fn by the research/210 §6 dedupe table: every d54-canonical
//! item is byte-identical here; the g13-only census witnesses
//! (`w4_g13_globals_seam_gate_census`, `w4_g13_draw_tint_census_pins`) are
//! additive keeps with no d54 counterpart.
//!
//! # Numeric conventions
//!
//! [`Color`] carries sRGB bytes, so every XNA `new Color(int, int, int, int)`
//! becomes a truncating `as u8` (the ctor byte-casts, wrapping past 255 - the
//! same convention the 213 draw already relies on, `minecart.rs:1143-1146`),
//! and `Color * float` scales all four channels before that cast. `Color.Lerp`
//! is MonoGame's float lerp + `(int)` cast per channel.

use crate::particles::{Color, Dust, DustRng};

/// The `Main` statics the two globals-reading `GetAlpha` arms need
/// (`Dust.cs:2704-2753`), sampled once per draw pass (W4-d54 gap-closure
/// G3/G4, research/131 §7.2).
#[derive(Clone, Copy)]
pub struct DustDrawGlobals {
    /// `Main.mouseTextColor` (`Main.cs:1683`, byte; the 190..=255 pulse,
    /// `Main.cs:18216-18224`). Type 157 (`Dust.cs:2707`).
    pub mouse_text_color: u8,
    /// `Main.dayTime` (`Main.cs:1177`). The type-327 gate (`Dust.cs:2735`).
    pub day_time: bool,
    /// `Main.DiscoR/G/B` (`Main.cs:959-963`, ints; the ±7 cycle clamped to
    /// 0..=255, `DoUpdate_AnimateDiscoRGB` `Main.cs:19591-19648`; init
    /// `DiscoR = 255` at `Main.cs:66780`). The type-327 tint
    /// (`Dust.cs:2737-2739`). The waterfall lane's `set_disco_rgb` latch
    /// (g75 `d118f7ba`) is the port-wide feed precedent.
    pub disco_rgb: [i32; 3],
}

/// `(byte)` of an XNA `new Color(int, …)` argument: truncate, wrap past 255.
const fn byte(v: i32) -> u8 {
    v as u8
}

/// XNA `Color * float` (`MonoGame Color.cs`): every channel scales, then the
/// `(int)` cast of the ctor.
fn scale_color(c: Color, s: f32) -> Color {
    Color::new(
        byte((c.r as f32 * s) as i32),
        byte((c.g as f32 * s) as i32),
        byte((c.b as f32 * s) as i32),
        byte((c.a as f32 * s) as i32),
    )
}

/// XNA `Color.Lerp` (`MonoGame Color.cs`): `MathHelper.Lerp` per channel, then
/// the ctor's truncating cast. Public since W4-e5 (the HitEffect wave-B
/// `AI_121_QueenSlime_GetDustColor` port reuses it).
pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let ch = |x: u8, y: u8| {
        let (x, y) = (x as f32, y as f32);
        byte((x + (y - x) * t) as i32)
    };
    Color::new(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b), ch(a.a, b.a))
}

/// `Color.ToVector3` * `Color`'s `ToVector3`, back through
/// `new Color(Vector3)` (`Dust.cs:2667`, `:2731`). MonoGame builds that ctor
/// from the normalised channels, so this is `per-channel product / 255`.
fn mul_rgb(a: Color, b: Color) -> [u8; 3] {
    let ch = |x: u8, y: u8| byte(((x as f32 / 255.0) * (y as f32 / 255.0) * 255.0) as i32);
    [ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b)]
}

/// `Dust.GetAlpha(Color newColor)` (`Dust.cs:2502-2804`): the per-type colour
/// of one dust over the light colour the caller sampled at its position.
pub fn get_alpha(d: &Dust, new_color: Color) -> Color {
    // `:2504-2507`.
    if d.full_bright {
        return Color::WHITE;
    }
    // B557-1: type 157 has no globals-free C# arm - it always reads
    // `Main.mouseTextColor` (`Dust.cs:2707`) - so reaching this pure entry
    // with it would draw the default fade instead of the mouse-text tint.
    // Every caller must route 157 through `get_alpha_with_globals`;
    // full-bright is exempt because it returns above before the C# reads the
    // colour. (327 is intentionally NOT asserted: the C# arm is gated on
    // `!Main.dayTime`, so by day the original falls through to the default
    // formula and the globals seam legitimately delegates 327-by-day here.)
    debug_assert!(
        d.dust_type != 157,
        "pure get_alpha must not see dust 157; route it through get_alpha_with_globals",
    );
    // `:2508` - the alpha fraction the default path folds in.
    let num = (255 - d.alpha) as f32 / 255.0;
    // `:2509-2532` - the switch.
    match d.dust_type {
        323 => return Color::WHITE,                         // `:2511-2512`
        308 | 309 => return Color::new(225, 200, 250, 190), // `:2513-2515`
        324 => return scale_color(Color::new(225, 200, 250, 190), num), // `:2516-2517`
        299 | 300 | 301 | 305 => {
            // `:2518-2532` - the nested type switch; its `_` arm (`:2530`) is
            // unreachable for these four ids.
            return match d.dust_type {
                299 => Color::new(50, 255, 50, 200),
                300 => Color::new(50, 200, 255, 255),
                301 => Color::new(255, 50, 125, 200),
                305 => Color::new(200, 50, 200, 200),
                _ => Color::new(255, 150, 150, 200),
            };
        }
        _ => {}
    }
    // `:2533-2802` - the `default:` block.
    if d.dust_type == 304 {
        return scale_color(Color::WHITE, num); // `:2535-2538`
    }
    if d.dust_type == 306 {
        return scale_color(d.color, num); // `:2539-2542`
    }
    if d.dust_type == 292 {
        return Color::WHITE; // `:2543-2546`
    }
    if d.dust_type == 259 {
        return Color::new(230, 230, 230, 230); // `:2547-2550`
    }
    if d.dust_type == 261 {
        return Color::new(230, 230, 230, 115); // `:2551-2554`
    }
    if d.dust_type == 254 || d.dust_type == 255 {
        return Color::new(255, 255, 255, 0); // `:2555-2558`
    }
    if d.dust_type == 258 {
        return Color::new(150, 50, 50, 0); // `:2559-2562`
    }
    if d.dust_type == 263 || d.dust_type == 264 {
        // `:2563-2566` - integer halving on R and A, full +127 on G/B, then a
        // 0.5 scale of the byte-cast colour.
        let c = Color::new(
            byte(d.color.r as i32 / 2 + 127),
            byte(d.color.g as i32 + 127),
            byte(d.color.b as i32 + 127),
            byte(d.color.a as i32 / 8),
        );
        return scale_color(c, 0.5);
    }
    if d.dust_type == 235 {
        return Color::new(255, 255, 255, 0); // `:2567-2570`
    }
    if ((86..=91).contains(&d.dust_type)
        || d.dust_type == 262
        || d.dust_type == 286
        || d.dust_type == 138
        || d.dust_type == 325)
        && !d.no_light
    {
        return Color::new(255, 255, 255, 0); // `:2571-2574`
    }
    if d.dust_type == 213 || d.dust_type == 260 {
        let n = (d.scale / 2.5 * 255.0) as i32; // `:2577`
        return Color::new(byte(n), byte(n), byte(n), byte(n));
    }
    if d.dust_type == 64 && d.alpha == 255 && d.no_light {
        return Color::new(255, 255, 255, 0); // `:2580-2583`
    }
    if d.dust_type == 197 {
        return Color::new(250, 250, 250, 150); // `:2584-2587`
    }
    if (110..=114).contains(&d.dust_type)
        || d.dust_type == 311
        || d.dust_type == 312
        || d.dust_type == 313
    {
        return Color::new(200, 200, 200, 0); // `:2588-2591`
    }
    if d.dust_type == 204 {
        return Color::new(255, 255, 255, 0); // `:2592-2595`
    }
    if d.dust_type == 181 {
        return Color::new(200, 200, 200, 0); // `:2596-2599`
    }
    if d.dust_type == 182 || d.dust_type == 206 {
        return Color::new(255, 255, 255, 0); // `:2600-2603`
    }
    if d.dust_type == 159 {
        return Color::new(250, 250, 250, 50); // `:2604-2607`
    }
    if d.dust_type == 163 || d.dust_type == 205 {
        return Color::new(250, 250, 250, 0); // `:2608-2611`
    }
    if d.dust_type == 170 {
        return Color::new(200, 200, 200, 100); // `:2612-2615`
    }
    if d.dust_type == 180 {
        return Color::new(200, 200, 200, 0); // `:2616-2619`
    }
    if d.dust_type == 175 {
        return Color::new(200, 200, 200, 0); // `:2620-2623`
    }
    if d.dust_type == 183 {
        return Color::new(50, 0, 0, 0); // `:2624-2627`
    }
    if d.dust_type == 172 {
        return Color::new(250, 250, 250, 150); // `:2628-2631`
    }
    if d.dust_type == 160 || d.dust_type == 162 || d.dust_type == 164 || d.dust_type == 173 {
        let n = (250.0 * d.scale) as i32; // `:2634`
        return Color::new(byte(n), byte(n), byte(n), 0);
    }
    if d.dust_type == 92 || d.dust_type == 106 || d.dust_type == 107 {
        return Color::new(255, 255, 255, 0); // `:2637-2640`
    }
    if d.dust_type == 185 {
        return Color::new(200, 200, 255, 125); // `:2641-2644`
    }
    if d.dust_type == 127 || d.dust_type == 187 {
        return Color::new(new_color.r, new_color.g, new_color.b, 25); // `:2645-2648`
    }
    if d.dust_type == 156 || d.dust_type == 230 || d.dust_type == 234 {
        return Color::new(255, 255, 255, 0); // `:2649-2652`
    }
    if d.dust_type == 270 {
        return Color::new(
            byte(new_color.r as i32 / 2 + 127),
            byte(new_color.g as i32 / 2 + 127),
            byte(new_color.b as i32 / 2 + 127),
            25,
        ); // `:2653-2656`
    }
    if d.dust_type == 271 {
        return Color::new(
            byte(new_color.r as i32 / 2 + 127),
            byte(new_color.g as i32 / 2 + 127),
            byte(new_color.b as i32 / 2 + 127),
            127,
        ); // `:2657-2660`
    }
    if matches!(
        d.dust_type,
        6 | 242 | 174 | 135 | 75 | 20 | 21 | 231 | 169 | 130
            ..=134 | 158 | 293 | 294 | 295 | 296 | 297 | 298 | 307 | 310
    ) {
        return Color::new(new_color.r, new_color.g, new_color.b, 25); // `:2661-2664`
    }
    if d.dust_type == 278 {
        // `:2665-2670`.
        let [r, g, b] = mul_rgb(new_color, d.color);
        return Color::new(r, g, b, 25);
    }
    if (219..=223).contains(&d.dust_type) {
        let c = lerp_color(new_color, Color::WHITE, 0.5); // `:2671-2675`
        return Color::new(c.r, c.g, c.b, 25);
    }
    if d.dust_type == 226 || d.dust_type == 272 || d.dust_type == 228 {
        let c = lerp_color(new_color, Color::WHITE, 0.8); // `:2676-2685`
        return Color::new(c.r, c.g, c.b, 25);
    }
    if d.dust_type == 279 {
        // `:2686-2691` - the original alpha survives the lerp, then the whole
        // colour scales by `min(scale, 1)`.
        let a = new_color.a;
        let c = lerp_color(new_color, Color::WHITE, 0.8);
        return scale_color(Color::new(c.r, c.g, c.b, a), d.scale.min(1.0));
    }
    if d.dust_type == 229 || d.dust_type == 269 {
        let c = lerp_color(new_color, Color::WHITE, 0.6); // `:2692-2696`
        return Color::new(c.r, c.g, c.b, 25);
    }
    if (d.dust_type == 68 || d.dust_type == 70) && d.no_gravity {
        return Color::new(255, 255, 255, 0); // `:2697-2700`
    }
    // `:2704-2728` (type 157, `Main.mouseTextColor`) and `:2735-2753` (type
    // 327, `Main.rand` + `Main.Disco*` + `Main.dayTime`) need Main globals —
    // they are ported at `get_alpha_with_globals` (G3/G4). Type 327 is gated
    // on `!Main.dayTime`, so by day the C# itself falls through to the
    // default formula below — that fall-through is correct, not a gap. Type
    // 157 has no such gate: the C# always reads `Main.mouseTextColor`, so the
    // invariant `dust_type != 157` is asserted at the top of this fn (B557-1).
    if d.dust_type == 284 {
        // `:2729-2734` - the Vector4 product; the alpha is overwritten.
        let [r, g, b] = mul_rgb(new_color, d.color);
        return Color::new(r, g, b, d.color.a);
    }
    if d.dust_type == 58 {
        return Color::new(255, 255, 255, 0); // `:2754-2757`
    }
    // `:2758-2788` - the slow-fade lists and the small constant returns.
    let num = if matches!(
        d.dust_type,
        15 | 274 | 20 | 21 | 29 | 35 | 41 | 44 | 27 | 45 | 55 | 56 | 57 | 58 | 73 | 74
    ) {
        (num + 3.0) / 4.0
    } else if d.dust_type == 43 {
        (num + 9.0) / 10.0
    } else {
        if (244..=247).contains(&d.dust_type) {
            return Color::new(255, 255, 255, 0); // `:2768-2771`
        }
        if d.dust_type == 66 {
            return Color::new(new_color.r, new_color.g, new_color.b, 0); // `:2772-2775`
        }
        if d.dust_type == 267 {
            return Color::new(d.color.r, d.color.g, d.color.b, 0); // `:2776-2779`
        }
        if d.dust_type == 71 {
            return Color::new(200, 200, 200, 0); // `:2780-2783`
        }
        if d.dust_type == 72 {
            return Color::new(200, 200, 200, 200); // `:2784-2787`
        }
        num
    };
    // `:2789-2801`.
    let r = byte((new_color.r as f32 * num) as i32);
    let g = byte((new_color.g as f32 * num) as i32);
    let b = byte((new_color.b as f32 * num) as i32);
    let a = byte((new_color.a as i32 - d.alpha).clamp(0, 255));
    Color::new(r, g, b, a)
}

/// [`get_alpha`] plus the two globals-reading arms at their exact C#
/// positions (W4-d54 gap-closure G3/G4, research/131 §7.2). Types 157/327
/// match NO earlier arm of `Dust.cs:2504-2700` (mechanical set check), so
/// gating on the type first is behaviour-identical to splicing the arms
/// into the chain; every other type — and 327 by day, where the `!dayTime`
/// gate fails and the C# falls to the default formula — delegates to the
/// pure entry WITHOUT touching `rng`. `rng` is the DRAW-pass `Main.rand`
/// (`Dust.cs:2737-2739` draws there, not in `UpdateDust`).
pub fn get_alpha_with_globals(
    d: &Dust,
    new_color: Color,
    globals: &DustDrawGlobals,
    rng: &mut impl DustRng,
) -> Color {
    if !d.full_bright {
        if d.dust_type == 157 {
            // `:2706-2727` — num4/5/6 all start at 255, scale by
            // `mouseTextColor / 100f - 1.6f`, +50, clamp >255 only (the
            // ctor byte-casts negatives, the module `byte` convention).
            let num7 = globals.mouse_text_color as f32 / 100.0 - 1.6;
            let a2 = (100.0 * num7) as i32;
            let mut n = (255.0 * num7) as i32 + 50;
            if n > 255 {
                n = 255;
            }
            return Color::new(byte(n), byte(n), byte(n), byte(a2));
        }
        if d.dust_type == 327 && !globals.day_time {
            // `:2735-2753` — THREE NextFloat draws on the draw-pass stream.
            // VERBATIM QUIRK: the C# is `(int)(sum) * 255` — the cast binds
            // to the sum (max 0.04 + 0.1 + 255/800 < 1), so each channel
            // computes 0 and the `> newColor` lifts never fire; the colour
            // passes through unchanged but the draws still advance the
            // stream. Ported structurally, not folded to a constant.
            let mut c = new_color;
            let n4 = ((rng.next_float() * 0.04 + 0.1 + globals.disco_rgb[0] as f32 / 800.0)
                as i32)
                * 255;
            let n5 = ((rng.next_float() * 0.04 + 0.1 + globals.disco_rgb[1] as f32 / 800.0)
                as i32)
                * 255;
            let n6 = ((rng.next_float() * 0.04 + 0.1 + globals.disco_rgb[2] as f32 / 800.0)
                as i32)
                * 255;
            if n4 > c.r as i32 {
                c.r = byte(n4);
            }
            if n5 > c.g as i32 {
                c.g = byte(n5);
            }
            if n6 > c.b as i32 {
                c.b = byte(n6);
            }
            return c;
        }
    }
    get_alpha(d, new_color)
}

/// `Dust.GetColor(Color newColor)` (`Dust.cs:2806-2850`): the overlay pass -
/// `this.color - (255 - newColor)` per channel, clamped to `0..=255`.
pub fn get_color(d: &Dust, new_color: Color) -> Color {
    if d.dust_type == 284 {
        return Color::TRANSPARENT; // `:2809-2812`
    }
    let ch = |c: u8, n: u8| byte((c as i32 - (255 - n as i32)).clamp(0, 255));
    Color::new(
        ch(d.color.r, new_color.r),
        ch(d.color.g, new_color.g),
        ch(d.color.b, new_color.b),
        ch(d.color.a, new_color.a),
    )
}

/// `Dust.GetVisualRotation` (`Dust.cs:2852-2859`): 304 draws unrotated.
pub fn get_visual_rotation(d: &Dust) -> f32 {
    if d.dust_type == 304 {
        return 0.0;
    }
    d.rotation
}

/// `Dust.GetVisualScale` (`Dust.cs:2861-2868`): 304 draws at scale 1.
pub fn get_visual_scale(d: &Dust) -> f32 {
    if d.dust_type == 304 {
        return 1.0;
    }
    d.scale
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dust of `t` at `scale`, every other field at its default.
    fn at(t: i32) -> Dust {
        Dust {
            dust_type: t,
            scale: 1.0,
            ..Dust::default()
        }
    }

    /// The light colour the draw pass sampled: mid grey, opaque.
    const LIGHT: Color = Color::new(128, 128, 128, 255);

    /// S1-E-2 - the `GetAlpha` `switch` arms (`Dust.cs:2509-2532`) and the
    /// `fullBright` short-circuit (`:2504-2507`).
    #[test]
    fn s1_e_2_get_alpha_switch_and_full_bright() {
        assert_eq!(get_alpha(&at(323), LIGHT), Color::WHITE, ":2511");
        assert_eq!(
            get_alpha(&at(308), LIGHT),
            Color::new(225, 200, 250, 190),
            ":2513"
        );
        assert_eq!(
            get_alpha(&at(309), LIGHT),
            Color::new(225, 200, 250, 190),
            ":2514"
        );
        // 324 scales that colour by the alpha fraction `(255-alpha)/255`.
        let d = Dust {
            alpha: 0,
            ..at(324)
        };
        assert_eq!(
            get_alpha(&d, LIGHT),
            Color::new(225, 200, 250, 190),
            ":2517"
        );
        let d = Dust {
            alpha: 255,
            ..at(324)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::TRANSPARENT, ":2517 alpha 255");
        // The four-colour nested switch (`:2525-2530`).
        assert_eq!(get_alpha(&at(299), LIGHT), Color::new(50, 255, 50, 200));
        assert_eq!(get_alpha(&at(300), LIGHT), Color::new(50, 200, 255, 255));
        assert_eq!(get_alpha(&at(301), LIGHT), Color::new(255, 50, 125, 200));
        assert_eq!(get_alpha(&at(305), LIGHT), Color::new(200, 50, 200, 200));
        // `fullBright` wins over every arm (`:2504`).
        let d = Dust {
            full_bright: true,
            ..at(299)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::WHITE);
    }

    /// S1-E-2 - the constant-colour `default:` arms
    /// (`Dust.cs:2535-2700`), each asserted against the C# literal.
    #[test]
    fn s1_e_2_get_alpha_constant_arms() {
        let cases: &[(i32, Color)] = &[
            (292, Color::new(255, 255, 255, 255)), // `:2543`
            (259, Color::new(230, 230, 230, 230)), // `:2547`
            (261, Color::new(230, 230, 230, 115)), // `:2551`
            (254, Color::new(255, 255, 255, 0)),   // `:2555`
            (255, Color::new(255, 255, 255, 0)),   // `:2555`
            (258, Color::new(150, 50, 50, 0)),     // `:2559`
            (235, Color::new(255, 255, 255, 0)),   // `:2567`
            (197, Color::new(250, 250, 250, 150)), // `:2584`
            (204, Color::new(255, 255, 255, 0)),   // `:2592`
            (181, Color::new(200, 200, 200, 0)),   // `:2596`
            (182, Color::new(255, 255, 255, 0)),   // `:2600`
            (206, Color::new(255, 255, 255, 0)),   // `:2600`
            (159, Color::new(250, 250, 250, 50)),  // `:2604`
            (163, Color::new(250, 250, 250, 0)),   // `:2608`
            (205, Color::new(250, 250, 250, 0)),   // `:2608`
            (170, Color::new(200, 200, 200, 100)), // `:2612`
            (180, Color::new(200, 200, 200, 0)),   // `:2616`
            (175, Color::new(200, 200, 200, 0)),   // `:2620`
            (183, Color::new(50, 0, 0, 0)),        // `:2624`
            (172, Color::new(250, 250, 250, 150)), // `:2628`
            (92, Color::new(255, 255, 255, 0)),    // `:2637`
            (106, Color::new(255, 255, 255, 0)),   // `:2637`
            (107, Color::new(255, 255, 255, 0)),   // `:2637`
            (185, Color::new(200, 200, 255, 125)), // `:2641`
            (156, Color::new(255, 255, 255, 0)),   // `:2649`
            (230, Color::new(255, 255, 255, 0)),   // `:2649`
            (234, Color::new(255, 255, 255, 0)),   // `:2649`
            (58, Color::new(255, 255, 255, 0)),    // `:2754`
            (244, Color::new(255, 255, 255, 0)),   // `:2768`
            (247, Color::new(255, 255, 255, 0)),   // `:2768`
            (71, Color::new(200, 200, 200, 0)),    // `:2780`
            (72, Color::new(200, 200, 200, 200)),  // `:2784`
        ];
        for &(t, want) in cases {
            assert_eq!(get_alpha(&at(t), LIGHT), want, "type {t}");
        }
        // `:2588` - the 110..=114 / 311..=313 grey family.
        for t in [110, 111, 112, 113, 114, 311, 312, 313] {
            assert_eq!(
                get_alpha(&at(t), LIGHT),
                Color::new(200, 200, 200, 0),
                "type {t}"
            );
        }
        // `:2661` - the 25-alpha "light through" family.
        for t in [
            6, 242, 174, 135, 75, 20, 21, 231, 169, 130, 131, 132, 133, 134, 158, 293, 294, 295,
            296, 297, 298, 307, 310,
        ] {
            assert_eq!(
                get_alpha(&at(t), LIGHT),
                Color::new(128, 128, 128, 25),
                "type {t}"
            );
        }
        // `:2571` - the noLight gate on the gem/torch family.
        for t in [86, 87, 88, 89, 90, 91, 262, 286, 138, 325] {
            assert_eq!(
                get_alpha(&at(t), LIGHT),
                Color::new(255, 255, 255, 0),
                "type {t} lit"
            );
            let d = Dust {
                no_light: true,
                ..at(t)
            };
            assert_ne!(
                get_alpha(&d, LIGHT),
                Color::new(255, 255, 255, 0),
                "type {t} noLight"
            );
        }
        // `:2580` - type 64 needs both alpha 255 and noLight.
        let d = Dust {
            alpha: 255,
            no_light: true,
            ..at(64)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::new(255, 255, 255, 0));
        assert_ne!(
            get_alpha(
                &Dust {
                    alpha: 254,
                    no_light: true,
                    ..at(64)
                },
                LIGHT
            ),
            Color::new(255, 255, 255, 0)
        );
        // `:2697` - 68/70 need noGravity.
        for t in [68, 70] {
            let d = Dust {
                no_gravity: true,
                ..at(t)
            };
            assert_eq!(
                get_alpha(&d, LIGHT),
                Color::new(255, 255, 255, 0),
                "type {t}"
            );
            assert_ne!(
                get_alpha(&at(t), LIGHT),
                Color::new(255, 255, 255, 0),
                "type {t} gravity"
            );
        }
    }

    /// S1-E-2 - the formula arms: `this.color`/`scale`/`newColor` operands
    /// (`Dust.cs:2535-2734`).
    #[test]
    fn s1_e_2_get_alpha_formula_arms() {
        // `:2539` - 306 is `this.color * num`.
        let d = Dust {
            alpha: 0,
            color: Color::new(40, 80, 120, 200),
            ..at(306)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::new(40, 80, 120, 200));
        let d = Dust {
            alpha: 51,
            color: Color::new(40, 80, 120, 200),
            ..at(306)
        };
        // (255-51)/255 = 0.8 → 32 / 64 / 96 / 160.
        assert_eq!(get_alpha(&d, LIGHT), Color::new(32, 64, 96, 160));
        // `:2535` - 304 is `Color.White * num`.
        assert_eq!(get_alpha(&at(304), LIGHT), Color::WHITE);
        // `:2563` - 263/264 halve R and A, +127 G/B, then scale 0.5.
        let d = Dust {
            color: Color::new(100, 50, 25, 80),
            ..at(263)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::new(88, 88, 76, 5));
        // `:2577` - 213/260 derive the grey from scale/2.5.
        let d = Dust {
            scale: 2.5,
            ..at(213)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::WHITE);
        let d = Dust {
            scale: 1.25,
            ..at(260)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::new(127, 127, 127, 127));
        // `:2634` - 160/162/164/173 are 250*scale grey.
        let d = Dust {
            scale: 0.5,
            ..at(162)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::new(125, 125, 125, 0));
        // `:2645` - 127/187 pass the light colour through with alpha 25.
        assert_eq!(get_alpha(&at(127), LIGHT), Color::new(128, 128, 128, 25));
        // `:2653`/`:2657` - 270/271 halve the light and add 127.
        assert_eq!(get_alpha(&at(270), LIGHT), Color::new(191, 191, 191, 25));
        assert_eq!(get_alpha(&at(271), LIGHT), Color::new(191, 191, 191, 127));
        // `:2673` - 219..=223 lerp the light halfway to white.
        assert_eq!(get_alpha(&at(219), LIGHT), Color::new(191, 191, 191, 25));
        // `:2678` - 226/272/228 lerp 0.8 of the way.
        assert_eq!(get_alpha(&at(228), LIGHT), Color::new(229, 229, 229, 25));
        // `:2694` - 229/269 lerp 0.6.
        assert_eq!(get_alpha(&at(269), LIGHT), Color::new(204, 204, 204, 25));
        // `:2686-2691` - 279 keeps the light's own alpha through the lerp, then
        // scales the whole colour by min(scale, 1).
        let d = Dust {
            scale: 0.5,
            ..at(279)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::new(114, 114, 114, 127));
        let d = Dust {
            scale: 1.0,
            ..at(279)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::new(229, 229, 229, 255));
        // `:2667`/`:2731` - the Vector3/Vector4 products, 278 vs 284's alpha.
        let d = Dust {
            color: Color::new(255, 128, 0, 16),
            ..at(278)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::new(128, 64, 0, 25));
        let d = Dust {
            color: Color::new(255, 128, 0, 16),
            ..at(284)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::new(128, 64, 0, 16));
        // `:2772`/`:2776` - 66 uses the light's rgb, 267 its own.
        assert_eq!(get_alpha(&at(66), LIGHT), Color::new(128, 128, 128, 0));
        let d = Dust {
            color: Color::new(1, 2, 3, 200),
            ..at(267)
        };
        assert_eq!(get_alpha(&d, LIGHT), Color::new(1, 2, 3, 0));
    }

    /// S1-E-2 - the default tail: the two slow-fade divisors and the
    /// `newColor * num`, `A - alpha` formula (`Dust.cs:2758-2801`).
    #[test]
    fn s1_e_2_get_alpha_default_tail() {
        let light = Color::new(200, 100, 50, 255);
        // `:2789-2801` - alpha 0 means num 1, so the light passes through.
        assert_eq!(get_alpha(&at(63), light), light);
        // `:2758` - the 16-type list fades at a quarter rate:
        // alpha 127 → num 0.50196 → (num+3)/4 = 0.8754.
        let d = Dust {
            alpha: 127,
            ..at(15)
        };
        assert_eq!(get_alpha(&d, light), Color::new(175, 87, 43, 128));
        // `:2762` - type 43 fades at a tenth rate: (0.50196+9)/10 = 0.95.
        let d = Dust {
            alpha: 127,
            ..at(43)
        };
        assert_eq!(get_alpha(&d, light), Color::new(190, 95, 47, 128));
        // `:2792` - the alpha channel is `newColor.A - alpha`, clamped.
        let d = Dust {
            alpha: 40,
            ..at(63)
        };
        assert_eq!(get_alpha(&d, Color::new(255, 255, 255, 20)).a, 0);
        let d = Dust {
            alpha: 40,
            ..at(63)
        };
        assert_eq!(get_alpha(&d, Color::new(255, 255, 255, 255)).a, 215);
    }

    /// S1-E-2 - `GetColor` (`Dust.cs:2806-2850`) and the two visual
    /// accessors (`:2852-2868`).
    #[test]
    fn s1_e_2_get_color_and_visual_accessors() {
        // `:2809-2812` - 284 is transparent on the overlay pass.
        assert_eq!(get_color(&at(284), Color::WHITE), Color::TRANSPARENT);
        // The default: `color - (255 - newColor)` per channel.
        let d = Dust {
            color: Color::new(200, 100, 50, 25),
            ..at(63)
        };
        assert_eq!(get_color(&d, Color::WHITE), d.color);
        assert_eq!(get_color(&d, Color::TRANSPARENT), Color::TRANSPARENT);
        // Half light: 200-127=73, 100-127<0→0, 50-127<0→0, 25-127<0→0.
        assert_eq!(
            get_color(&d, Color::new(128, 128, 128, 128)),
            Color::new(73, 0, 0, 0)
        );
        // `:2854`/`:2863` - 304 draws unrotated at scale 1; everyone else
        // reports its own record.
        let d = Dust {
            rotation: 0.75,
            scale: 0.25,
            ..at(304)
        };
        assert_eq!(get_visual_rotation(&d), 0.0);
        assert_eq!(get_visual_scale(&d), 1.0);
        let d = Dust {
            rotation: 0.75,
            scale: 0.25,
            ..at(63)
        };
        assert_eq!(get_visual_rotation(&d), 0.75);
        assert_eq!(get_visual_scale(&d), 0.25);
    }

    /// W4-d54 G3 — the type-157 arm (`Dust.cs:2704-2728`): the
    /// `mouseTextColor / 100f - 1.6f` scale, +50 clamp, alpha `100f * num7`.
    #[test]
    fn w4_d54_g3_get_alpha_157_mouse_text_pulse() {
        let g = |m: u8| DustDrawGlobals { mouse_text_color: m, day_time: true, disco_rgb: [0; 3] };
        let mut rng = crate::unified_random::UnifiedRandom::new(1);
        // m = 255 → num7 = 0.95f is 0.94999993 in f32 → 242 + 50 clamped
        // 255; a = (int)(100f * 0.94999993) = 94 (the f32 floor, not 95).
        assert_eq!(
            get_alpha_with_globals(&at(157), LIGHT, &g(255), &mut rng),
            Color::new(255, 255, 255, 94)
        );
        // m = 225 → num7 = 0.65 → 165 + 50 = 215; a 65.
        assert_eq!(
            get_alpha_with_globals(&at(157), LIGHT, &g(225), &mut rng),
            Color::new(215, 215, 215, 65)
        );
        // m = 190 (the pulse floor) → num7 f32 0.29999995 → 76 + 50 = 126;
        // a = (int)29.999995 = 29.
        assert_eq!(
            get_alpha_with_globals(&at(157), LIGHT, &g(190), &mut rng),
            Color::new(126, 126, 126, 29)
        );
        // No RNG draws in this arm.
        assert_eq!(rng.peek(), crate::unified_random::UnifiedRandom::new(1).peek());
        // fullBright still wins (`:2504`).
        let d = Dust { full_bright: true, ..at(157) };
        assert_eq!(get_alpha_with_globals(&d, LIGHT, &g(225), &mut rng), Color::WHITE);
    }

    /// A DustRng that counts NextFloat draws and replays fixed samples.
    /// (W4-g13 retire keep-one: d54's canonical witnesses use
    /// `UnifiedRandom::peek` instead; this rig stays for the g13 census
    /// witness below — it pins the draw count without a stream peek.)
    struct FloatLog {
        samples: Vec<f32>,
        draws: usize,
    }
    impl DustRng for FloatLog {
        fn next_max(&mut self, _: i32) -> i32 {
            panic!("the 327 arm draws NextFloat only");
        }
        fn next_range(&mut self, _: i32, _: i32) -> i32 {
            panic!("the 327 arm draws NextFloat only");
        }
        fn next_float(&mut self) -> f32 {
            let v = self.samples[self.draws.min(self.samples.len() - 1)];
            self.draws += 1;
            v
        }
    }

    /// W4-d54 G4 — the type-327 arm (`Dust.cs:2735-2753`): the night gate,
    /// THREE draw-pass NextFloat draws, and the verbatim `(int)(sum) * 255`
    /// quirk (the sum is always < 1, so the colour passes through unchanged
    /// while the stream still advances three steps).
    #[test]
    fn w4_d54_g4_get_alpha_327_night_draws_and_zero_quirk() {
        use crate::unified_random::UnifiedRandom;
        let night = DustDrawGlobals { mouse_text_color: 255, day_time: false, disco_rgb: [255, 128, 0] };
        let light = Color::new(30, 60, 90, 200);
        let mut rng = UnifiedRandom::new(9);
        let got = get_alpha_with_globals(&at(327), light, &night, &mut rng);
        assert_eq!(got, light, "the (int)(sum)*255 quirk keeps every channel");
        // The stream advanced exactly three NextFloat draws.
        let mut probe = UnifiedRandom::new(9);
        probe.next_float();
        probe.next_float();
        probe.next_float();
        assert_eq!(rng.peek(), probe.peek());
        // By day the gate fails → the default formula, NO draws.
        let day = DustDrawGlobals { day_time: true, ..night };
        let mut rng2 = UnifiedRandom::new(9);
        assert_eq!(
            get_alpha_with_globals(&at(327), light, &day, &mut rng2),
            get_alpha(&at(327), light)
        );
        assert_eq!(rng2.peek(), UnifiedRandom::new(9).peek());
    }

    /// W4-g13 census supplement (research/210 §6 keep-one) — the arms'
    /// NON-drawing gates over the canonical seam: non-157 / non-327 /
    /// fullBright delegate WITHOUT touching the stream, and zero disco
    /// still draws three at night (the count is disco-independent).
    #[test]
    fn w4_g13_globals_seam_gate_census() {
        let night = DustDrawGlobals { mouse_text_color: 225, day_time: false, disco_rgb: [255; 3] };
        let mut rng = FloatLog { samples: vec![0.5], draws: 0 };
        // Non-157 delegates to the pure table (the light passes at alpha 0).
        assert_eq!(get_alpha_with_globals(&at(63), LIGHT, &night, &mut rng), LIGHT);
        assert_eq!(rng.draws, 0, "non-327 at night draws nothing");
        // fullBright precedes both arms — zero draws even at night.
        let d = Dust { full_bright: true, ..at(327) };
        assert_eq!(get_alpha_with_globals(&d, LIGHT, &night, &mut rng), Color::WHITE);
        assert_eq!(rng.draws, 0);
        // Zero disco still draws three; the raise stays dead.
        let zero = DustDrawGlobals { disco_rgb: [0; 3], ..night };
        let mut rng = FloatLog { samples: vec![0.0], draws: 0 };
        assert_eq!(
            get_alpha_with_globals(&at(327), Color::new(10, 20, 30, 40), &zero, &mut rng),
            Color::new(10, 20, 30, 40)
        );
        assert_eq!(rng.draws, 3);
    }

    /// W4-g13 (research/210) — the draw-tint census pins: GetColor's 284
    /// transparent arm and the packed-zero overlay gate (`Main.cs:39006-
    /// 39013`) compose; the generic 6/15/59-64 white-light override
    /// (`:38969-38972`) feeds GetAlpha WHITE, not the sampled light.
    #[test]
    fn w4_g13_draw_tint_census_pins() {
        // `Main.cs:38969-38973` — the torch family reads WHITE: type 15's
        // slow-fade list at alpha 127 over WHITE → (255*0.8754)=223, a=128.
        let d = Dust {
            alpha: 127,
            ..at(15)
        };
        assert_eq!(get_alpha(&d, Color::WHITE), Color::new(223, 223, 223, 128));
        // `:39006` — a default-black spawn colour (packed 0) never draws the
        // overlay: GetColor(black-record, any light) stays packed 0.
        let d = at(63); // color default (0,0,0,0)
        assert_eq!(get_color(&d, Color::WHITE), Color::TRANSPARENT);
        // `:38927` — the 264 trail's second pass is GetColor(GetAlpha(light)
        // * 0.3): the alpha-scaled colour feeds the overlay's newColor.
        let d = Dust {
            color: Color::new(100, 50, 25, 80),
            ..at(264)
        };
        let base = scale_color(get_alpha(&d, LIGHT), 0.3);
        let overlay = get_color(&d, base);
        // base = (88,88,76,5)*0.3 = (26,26,22,1) — the a channel is f32
        // 5*0.3 = 1.4999999 → (int)1; overlay ch = 100−229<0→0, 50−229<0→0,
        // 25−233<0→0, 80−254<0→0 → packed 0, no second sprite.
        assert_eq!(base, Color::new(26, 26, 22, 1));
        assert_eq!(overlay, Color::TRANSPARENT);
        // `:38959` — the 331 trail tint is GetColor(GetAlpha(WHITE)) computed
        // ONCE outside the trail loop: alpha 0 → GetAlpha(WHITE)=WHITE →
        // GetColor(WHITE) = the record's own colour.
        let d = Dust {
            color: Color::new(120, 60, 30, 200),
            ..at(331)
        };
        assert_eq!(get_color(&d, get_alpha(&d, Color::WHITE)), d.color);
    }
}
