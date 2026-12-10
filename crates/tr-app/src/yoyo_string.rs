//! M4-PROJ-4c: the yoyo string + sprite rendering — the pure half of the
//! row (`Main.DrawProjDirect`'s aiStyle-99 string arm, `Main.cs:27941-28046`,
//! `Main.TryApplyingPlayerStringColor` `:35474-35519`, the `stringColor` item
//! table `Item.cs:30220-30255`).
//!
//! The module carries the colour math and the string-segment walk as pure
//! functions so they are testable without a `SpriteRenderer` (the house
//! pattern, `docs/code-standards.md:88-98`); the draw call itself lives in
//! `projectile.rs`'s `Projectile::draw`, which pushes one rotated
//! `FishingLine` slice per segment (`render/sprite.rs`'s
//! `push_sprite_origin_rot` — the `EntitySpriteDraw(origin:)` analogue).


/// The ids whose `Projectile_<id>` sheet the draw path loads: the aiStyle-99
/// yoyo rows (`ProjectileID.cs`'s 534/541-555/562-564/603/999 — the
/// `DefaultToYoyo` family `Projectile.cs:10764-10771`) and the counterweight
/// rows 556-561/1079 (`:6084-6093`).
pub fn is_yoyo_sprite(id: u16) -> bool {
    matches!(id, 534 | 541..=555 | 562..=564 | 603 | 999 | 556..=561 | 1079)
}

/// The `FishingLine` texture's width in pixels (`Main.cs:28042`'s
/// `TextureAssets.FishingLine.Width()` = 12) — the string is a chain of
/// 12-px slices anchored by the `origin = (W * 0.5, 0)` pair.
pub const FISHING_LINE_WIDTH: f32 = 12.0;
/// The hand-offset `- new Vector2(6f, 0f)` (`Main.cs:28044`) — half the
/// texture width, applied on the segment's X.
const HALF_LINE_WIDTH: f32 = FISHING_LINE_WIDTH * 0.5;

/// `Main.TryApplyingPlayerStringColor` (`Main.cs:35474-35519`): the yoyo
/// string's colour for a `player.stringColor` id, RGBA in 0..1. The id-0
/// (no string item) path is the C#'s untouched `Color.White` — the caller
/// applies the 0.4 alpha (`:35410`/`:28038`) and the light tint.
///
/// The rows are the C# verbatim: `WorldGen.paintColor` (`:35478`,
/// the port's `tr_core::tile_light::paint_color`) with the 75-per-channel
/// floor (`:35479-35490`), then the special ids 13 (20,20,20),
/// 0/14 (200,200,200), 28 (163,116,91), 30 (226,228,142) and 27 (the
/// animated `Main.DiscoR/G/B`, which this row reads as its per-frame value
/// the caller passes in). The rainbow 29 (`:35511-35516`) carries its own
/// jitter roll and — see [`skips_light_tint`] — no light tint.
pub fn string_color(string_color_id: i32, disco: [f32; 3], rainbow: [f32; 3]) -> [f32; 4] {
    if string_color_id <= 0 {
        return [1.0, 1.0, 1.0, 1.0];
    }
    // `:35478-35490` — the paint is floored to 75 per channel BEFORE the
    // `:35491-35509` switch, which then overwrites the special ids. The
    // floor therefore does NOT apply to 13 (20,20,20), 27/29 (raw) or the
    // >75 specials (D4-#6).
    let rgb: [f32; 3] = match string_color_id {
        13 => [20.0, 20.0, 20.0],
        0 | 14 => [200.0, 200.0, 200.0],
        28 => [163.0, 116.0, 91.0],
        // The DiscoR/G/B triple is 0..255 in the C# (`Main.cs:19596`+); the
        // caller's input is 0..1, so scale (no floor — the switch overwrites).
        27 => [disco[0] * 255.0, disco[1] * 255.0, disco[2] * 255.0],
        29 => [rainbow[0] * 255.0, rainbow[1] * 255.0, rainbow[2] * 255.0],
        30 => [226.0, 228.0, 142.0],
        id => {
            let paint = tr_core::tile_light::paint_color(id as u8);
            let mut rgb = [
                paint[0] * 255.0,
                paint[1] * 255.0,
                paint[2] * 255.0,
            ];
            // The 75 floor per channel (`:35479-35490`) — the dark paints
            // stay legible against the string's 0.4 alpha.
            for c in rgb.iter_mut() {
                if *c < 75.0 {
                    *c = 75.0;
                }
            }
            rgb
        }
    };
    // The 0.4 alpha (`:35410`). The rainbow branch then rebuilds the colour
    // as `new Color(r, g, b, 0)` (`:35515`), so its A is 0, not 102.
    let alpha = if string_color_id == 29 { 0.0 } else { 255.0 * 0.4 };
    [rgb[0] / 255.0, rgb[1] / 255.0, rgb[2] / 255.0, alpha / 255.0]
}

/// The rainbow-29 formula (`Main.cs:35513-35515`): the `Utils.Clamp` lerp
/// term between the two extremes plus an independent `rand.Next(-100,101) *
/// 0.005f` on `num` and three separate `rand.Next(-40,41)` channel jitters.
/// The caller supplies the raw draws so the `Main.rand` stream order stays
/// the draw site's (`num`'s roll first, then R/G/B). D4-#6.
pub fn rainbow_string_color(
    mouse_text_color: i32,
    num_roll: f32,
    jitter_r: f32,
    jitter_g: f32,
    jitter_b: f32,
) -> [f32; 3] {
    let num =
        (((mouse_text_color as f32 - 190.0) / 65.0) + num_roll).clamp(0.0, 1.0);
    let num2 = 1.0 - num;
    // `(byte)((byte)(base) + Next(-40,41))`: the float truncates toward
    // zero to a byte, then the jittered int wraps mod 256.
    let ch = |base: f32, jitter: f32| -> f32 {
        let inner = (base as i64) as u8 as i32;
        let v = inner + jitter as i32;
        ((v as u8) as f32) / 255.0
    };
    [
        ch(184.0 * num + 255.0 * num2, jitter_r),
        ch(116.0 * num + 184.0 * num2, jitter_g),
        ch(255.0 * num + 116.0 * num2, jitter_b),
    ]
}

/// Whether the light tint is skipped (`Main.cs:28041`): only the rainbow
/// 29 draws its own colour.
pub fn skips_light_tint(string_color_id: i32) -> bool {
    string_color_id == 29
}

/// The `stringColor` an item sets (`Item.cs:30220-30255`): the string
/// items 3293-3308 and `Item.cs:43716`'s 30. `None` = the item has no
/// string colour (the plain white path).
pub fn string_color_for_item(kind: u16) -> Option<i32> {
    match kind {
        3305 => Some(28),
        3306 => Some(14),
        3307 => Some(27),
        3308 => Some(13),
        3293..=3304 => Some(1 + kind as i32 - 3293),
        43716 => Some(30),
        _ => None,
    }
}

/// One `FishingLine` segment (`Main.cs:28037-28045`'s per-segment draw
/// state): the world position the slice's top-centre anchors at, the
/// rotation (`Atan2(dy, dx) - π/2`) and the slice's length (`num5`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StringSegment {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub len: f32,
}

/// The string walk (`Main.cs:27966-28046`): from `hand` toward `target`,
/// the 12-px steps, the final partial step, and the slack sag when the
/// distance exceeds the step. The C# walks in a `while` whose per-step
/// `num`/`num2` are the direction toward the target scaled to the
/// remaining length (with the sag `num8` curvature term at `:27995-28035`
/// — the port carries the sag-scale inputs so the caller can pass the C#'s
/// `num7/80` speed factor).
///
/// The hand position already carries the `+ gfxOffY` and the mount offset
/// the C# applies at `:27944-27945`.
pub fn string_segments(
    hand: (f32, f32),
    proj_pos: (f32, f32),
    w: f32,
    h: f32,
    vel: (f32, f32),
) -> Vec<StringSegment> {
    let (mut px, mut py) = hand;
    let (sx, sy) = proj_pos;
    let mut dx = sx + w * 0.5 - px;
    let mut dy = sy + h * 0.5 - py;
    if dx == 0.0 && dy == 0.0 {
        return Vec::new();
    }
    // `:27958-27962` — the initial 12-px normalisation, then the 0.1 step
    // back from the yoyo: the first segment starts 1.2 px short of the hand.
    let n4 = 12.0 / (dx * dx + dy * dy).sqrt();
    dx *= n4;
    dy *= n4;
    px -= dx * 0.1;
    py -= dy * 0.1;
    dx = sx + w * 0.5 - px;
    dy = sy + h * 0.5 - py;
    let mut segments = Vec::new();
    let mut flag2 = true;
    let mut flag3 = true;
    while flag2 {
        let mut num5 = 12.0f32; // `:27968`
        let mut num6 = (dx * dx + dy * dy).sqrt();
        let num7 = num6;
        if num6.is_nan() || num7.is_nan() {
            break;
        }
        if num6 < 20.0 {
            // `:27976-27980` — the final partial step stops 8 px short.
            num5 = num6 - 8.0;
            flag2 = false;
        }
        num6 = 12.0 / num6;
        dx *= num6;
        dy *= num6;
        if flag3 {
            // `:27984-27992` — the first segment is drawn at the shifted
            // hand, without advancing.
            flag3 = false;
        } else {
            px += dx;
            py += dy;
        }
        // `:27993-27994` — the per-step target uses `height * 0.1f`.
        dx = sx + w * 0.5 - px;
        dy = sy + h * 0.1 - py;
        if num7 > 12.0 {
            // `:27995-28034` — the sag, scaled by the speed and the
            // remaining distance.
            let mut num8 = 0.3f32;
            let mut num9 = vel.0.abs() + vel.1.abs();
            if num9 > 16.0 {
                num9 = 16.0;
            }
            num8 *= 1.0 - num9 / 16.0;
            num9 = num7 / 80.0;
            if num9 > 1.0 {
                num9 = 1.0;
            }
            num8 *= num9;
            if num8 < 0.0 {
                num8 = 0.0;
            }
            num8 = num8 * num9 * 0.5;
            if dy > 0.0 {
                dy *= 1.0 + num8;
                dx *= 1.0 - num8;
            } else {
                num9 = vel.0.abs() / 3.0;
                if num9 > 1.0 {
                    num9 = 1.0;
                }
                num8 *= num9 - 0.5;
                if num8 > 0.0 {
                    num8 *= 2.0;
                }
                dy *= 1.0 + num8;
                dx *= 1.0 - num8;
            }
        }
        // `:28036` — the rotation toward the (sagged) target.
        let rot = dy.atan2(dx) - std::f32::consts::FRAC_PI_2;
        segments.push(StringSegment {
            x: px,
            y: py,
            rot,
            len: num5,
        });
        if !flag2 {
            break;
        }
    }
    segments
}

/// The segment's draw colour (`Main.cs:28038-28045`): the 0.4 alpha over
/// the string colour, the light tint (except the rainbow 29) and the
/// final half-dim `num10`. The light input is the `Lighting.GetColor`
/// triple the caller sampled at the segment.
pub fn segment_color(
    string_color_id: i32,
    disco: [f32; 3],
    rainbow: [f32; 3],
    light: [f32; 3],
) -> [f32; 4] {
    let mut c = string_color(string_color_id, disco, rainbow);
    // The id-0 path's alpha comes from `:28038` (the white's 0.4) — the
    // painted path already carries it from `:35410`; both are 102/255 here.
    if string_color_id <= 0 {
        c[3] *= 0.4;
    }
    if !skips_light_tint(string_color_id) {
        for i in 0..3 {
            c[i] *= light[i];
        }
        // `Lighting.GetColor` rebuilds the colour as `new Color(Vector3)`
        // (`Lighting.cs:204`), whose constructor takes RGB only — A becomes
        // 255, discarding the 102 above.
        c[3] = 1.0;
    }
    // `num10 = 0.5` (`:28045`) — every channel halves.
    let out = [c[0] * 0.5, c[1] * 0.5, c[2] * 0.5, c[3] * 0.5];
    out
}

/// The slice's source rectangle inside `FishingLine`: the 12-px wide sheet
/// with the segment's height taken from the top (`Main.cs:28044`'s
/// `new Rectangle(0, 0, Width, (int)num5)`).
pub const fn segment_source_len() -> f32 {
    FISHING_LINE_WIDTH
}

/// The X offset the C# subtracts at the draw call (`:28044`).
pub const fn line_x_offset() -> f32 {
    HALF_LINE_WIDTH
}

/// The `FishingLine` texture's height (12 px, matching the 12-px width chain;
/// `Main.cs:28044` adds `Height() * 0.5` to the Y draw anchor).
pub const FISHING_LINE_HEIGHT: f32 = 12.0;

/// The Y offset the C# adds at the draw call (`:28044`'s
/// `pos.Y + Height() * 0.5`): every segment is drawn half a line lower.
pub const fn line_y_offset() -> f32 {
    FISHING_LINE_HEIGHT * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `stringColor` table is the C# verbatim (`Item.cs:30251`).
    #[test]
    fn the_string_color_items_are_verbatim() {
        assert_eq!(string_color_for_item(3293), Some(1));
        assert_eq!(string_color_for_item(3304), Some(12));
        assert_eq!(string_color_for_item(3305), Some(28));
        assert_eq!(string_color_for_item(3306), Some(14));
        assert_eq!(string_color_for_item(3307), Some(27));
        assert_eq!(string_color_for_item(3308), Some(13));
        assert_eq!(string_color_for_item(43716), Some(30));
        assert_eq!(string_color_for_item(3292), None);
    }

    /// `TryApplyingPlayerStringColor`'s rows (`:35474-35519`): the plain
    /// white for id 0, the special colours, the 75 floor on the dark
    /// paints and the 0.4 alpha.
    #[test]
    fn the_string_colour_matches_the_reference() {
        let plain = string_color(0, [0.0; 3], [0.0; 3]);
        assert_eq!(plain, [1.0, 1.0, 1.0, 1.0]);
        let dark = string_color(13, [0.0; 3], [0.0; 3]);
        // `:35491-35495` — the switch overwrites the floored paint, so the
        // 13 reads (20,20,20), NOT the 75 floor (D4-#6).
        assert_eq!(dark, [20.0 / 255.0, 20.0 / 255.0, 20.0 / 255.0, 0.4]);
        let grey = string_color(14, [0.0; 3], [0.0; 3]);
        assert_eq!(grey, [200.0 / 255.0, 200.0 / 255.0, 200.0 / 255.0, 0.4]);
        let tan = string_color(30, [0.0; 3], [0.0; 3]);
        assert_eq!(tan, [226.0 / 255.0, 228.0 / 255.0, 142.0 / 255.0, 0.4]);
        // The 75 floor: paint 1's deep red lifts to 75/255.
        let floored = string_color(1, [0.0; 3], [0.0; 3]);
        assert!(floored[0] >= 75.0 / 255.0 - 1.0e-6, "the floor");
        // The 27 switch overwrites the floor with the raw Disco triple (no
        // floor on the animation channels, `:35503-35505`).
        let disco = string_color(27, [1.0, 0.5, 0.25], [0.0; 3]);
        assert_eq!(disco, [1.0, 0.5, 0.25, 0.4]);
    }

    /// Only the rainbow 29 skips the light tint (`:28041`).
    #[test]
    fn only_the_rainbow_skips_the_light_tint() {
        assert!(skips_light_tint(29));
        assert!(!skips_light_tint(13));
        assert!(!skips_light_tint(0));
    }

    /// The rainbow's lerp + the independent rolls (`:35513-35515`).
    #[test]
    fn the_rainbow_lerp_and_jitter_land() {
        let mid = rainbow_string_color(190, 0.0, 0.0, 0.0, 0.0);
        // num = 0 at mouseTextColor 190 → num2 = 1 → the 255/184/116 end.
        assert_eq!(mid, [1.0, 184.0 / 255.0, 116.0 / 255.0]);
        let top = rainbow_string_color(255, 0.0, 0.0, 0.0, 0.0);
        assert_eq!(top, [184.0 / 255.0, 116.0 / 255.0, 1.0]);
        // The `Next(-100,101) * 0.005f` roll moves `num` (R up, G/B down).
        let rolled = rainbow_string_color(190, 0.1, 0.0, 0.0, 0.0);
        assert_eq!(rolled, [247.0 / 255.0, 177.0 / 255.0, 129.0 / 255.0]);
        // The three channel jitters are independent and wrap mod 256.
        let jittered = rainbow_string_color(190, 0.0, 10.0, -10.0, 0.0);
        assert_eq!(jittered, [9.0 / 255.0, 174.0 / 255.0, 116.0 / 255.0]);
    }

    /// The C# string walk (`Main.cs:27961-28046`): the 0.1 back step, the
    /// 12-px steps, the `height*0.1f` target and the final `-8f` stop.
    #[test]
    fn the_string_segments_walk_in_twelve_px_steps() {
        // 36 px: the shifted hand plus the 12-px advances; the last segment
        // is the `num6 - 8f` tail.
        let segs = string_segments((0.0, 0.0), (36.0, 0.0), 0.0, 0.0, (0.0, 0.0));
        assert_eq!(segs.len(), 4, "the shifted hand + the 12-px steps");
        assert!((segs[0].x + 1.2).abs() < 1.0e-3, "the 0.1 back step");
        assert_eq!(segs[0].len, 12.0);
        assert!(segs[3].len < 12.0 && segs[3].len > 0.0, "the -8f tail");
        for s in &segs {
            assert!((s.rot + std::f32::consts::FRAC_PI_2).abs() < 0.2);
        }
        // 30 px: three points, the final length is `num6 - 8`.
        let partial = string_segments((0.0, 0.0), (30.0, 0.0), 0.0, 0.0, (0.0, 0.0));
        assert_eq!(partial.len(), 3);
        assert!(partial[2].len < 12.0 && partial[2].len > 0.0);
        // Under one step: a single, short tail (also `num6 - 8`).
        let near = string_segments((0.0, 0.0), (8.0, 0.0), 0.0, 0.0, (0.0, 0.0));
        assert_eq!(near.len(), 1);
        assert!((near[0].len - 1.2).abs() < 1.0e-3);
        // Degenerate: the hand is on the yoyo.
        assert!(string_segments((5.0, 5.0), (5.0, 5.0), 0.0, 0.0, (0.0, 0.0)).is_empty());
    }

    /// The diagonal walk's rotation follows the direction (`:28036`).
    #[test]
    fn the_diagonal_string_rotates_with_the_direction() {
        let segs = string_segments((0.0, 0.0), (30.0, 30.0), 0.0, 0.0, (0.0, 0.0));
        assert!(!segs.is_empty());
        let want = std::f32::consts::FRAC_PI_4 - std::f32::consts::FRAC_PI_2;
        for s in &segs {
            assert!(s.rot.is_finite());
        }
        assert!((segs[0].rot - want).abs() < 0.2);
    }

    /// The speed scales the sag (`:27995-28034`).
    #[test]
    fn the_velocity_drives_the_sag() {
        let slow = string_segments((0.0, 0.0), (20.0, 60.0), 0.0, 0.0, (0.0, 0.0));
        let fast = string_segments((0.0, 0.0), (20.0, 60.0), 0.0, 0.0, (16.0, 16.0));
        assert!(!slow.is_empty() && !fast.is_empty());
        // A clamped-16 speed zeroes the sag multiplier, so the walks differ.
        assert_ne!(slow, fast);
    }

    /// The segment colour: 0.4 alpha, the light tint and the final half
    /// dim (`:28038`/`:28043`/`:28045`).
    #[test]
    fn the_segment_colour_applies_alpha_light_and_the_half_dim() {
        // White string: the 0.4 alpha (`:28038`) is DISCARDED by
        // `Lighting.GetColor(x, y, color)` (`Lighting.cs:198-204`), whose
        // `new Color(Vector3)` sets A = 255; only the final 0.5 half-dim
        // (`:28045`) bites, so A = 0.5, not 0.2.
        let plain = segment_color(0, [0.0; 3], [0.0; 3], [1.0, 1.0, 1.0]);
        assert_eq!(plain, [0.5, 0.5, 0.5, 0.5], "GetColor resets A to 255, then ×0.5");
        let lit = segment_color(13, [0.0; 3], [0.0; 3], [0.5, 0.5, 0.5]);
        // 13's switch colour is 20/255 (post-floor, D4-#6), then the 0.5
        // light, then the half dim; GetColor also resets A to 255 → 0.5.
        assert_eq!(lit, [20.0 / 255.0 * 0.25, 20.0 / 255.0 * 0.25, 20.0 / 255.0 * 0.25, 0.5]);
        // The rainbow ignores the light; its RGB is the raw ring (no floor).
        // The 29 branch rebuilds the colour with A = 0 (`:35515`) and skips
        // `GetColor` (`:28041`), so the half dim leaves A at 0.
        let rb = segment_color(29, [0.0; 3], [1.0, 0.0, 0.0], [0.1, 0.1, 0.1]);
        assert_eq!(rb, [255.0 / 255.0 * 0.5, 0.0, 0.0, 0.0]);
    }
}
