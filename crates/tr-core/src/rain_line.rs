//! `WorldGen.IsSafeFromRain` (`WorldGen.cs:73767-73788`) and the
//! `Utils.PlotTileLine` / `Utils.PlotLine` / `Utils.SafeNormalize` helpers it
//! rides. Two consumers read the same C# static: the storm-lightning safe-spot
//! gate (`tr-app::storm_lightning`) and the Don't-Starve watering tail of the
//! overground growth tick (`growth::dont_starve_try_watering_tile`), so the
//! cast lives here once — X-C2-3.

use glam::Vec2;

use crate::tiledata as td;
use crate::world::World;

/// `WorldGen.IsSafeFromRain` (`WorldGen.cs:73767-73788`): cast a width-4
/// tile line from the tile centre up the rain fall velocity for 85 tiles;
/// a solid tile on the line shelters the spot.
pub fn is_safe_from_rain(world: &World, start_x: i32, start_y: i32, wind: f32) -> bool {
    // `Rain.GetRainFallVelocity()` (`Rain.cs:94-97`): (wind*18, 14) — the
    // float velocity, normalized in FLOAT (`Utils.cs:1928-1935`), THEN
    // widened to the Vector2D line (`WorldGen.cs:73782`'s `.ToVector2D()`).
    let fall = Vec2::new(wind * 18.0, 14.0);
    // `-fall.SafeNormalize((0,1))` — the up-rain direction.
    let dir = -safe_normalize(fall, Vec2::Y);
    // `WorldGen.cs:73783`: `new Vector2D(startX, startY) * 16.0 + Vector2D.One * 8.0`
    // — the line runs in DOUBLE (the `WorldGen.cs:73786` Vector2D PlotTileLine).
    let start = (start_x as f64 * 16.0 + 8.0, start_y as f64 * 16.0 + 8.0);
    let end = (
        start.0 + dir.x as f64 * 16.0 * 85.0,
        start.1 + dir.y as f64 * 16.0 * 85.0,
    );
    // `Utils.PlotTileLine(start, end, 4, CheckStopForSolids)` — the result
    // is `DelegateMethods.CheckResultOut`, set true when a solid is hit.
    let mut hit = false;
    plot_tile_line(start, end, 4.0, &mut |x, y| {
        // `DelegateMethods.CheckStopForSolids` (`DelegateMethods.cs:746-762`):
        // out-of-world/null → false (abort); a solid → set the flag, false;
        // else true (keep plotting).
        if x < 0 || x >= world.width || y < 0 || y >= world.height {
            return false;
        }
        let Some(t) = world.tile(x, y) else {
            return false;
        };
        if t.active()
            && !t.inactive()
            && !td::TILE_SOLID_TOP.has(t.kind)
            && td::TILE_SOLID.has(t.kind)
        {
            hit = true;
            return false;
        }
        true
    });
    hit
}

/// `Utils.PlotTileLine` (`Utils.cs:2452-2485`): the Bresenham centre line
/// with the half-width perpendicular offset band — the C# overload is
/// `Vector2D` (double) throughout: the unit vector, the perpendicular
/// offset and the four `ToTileCoordinates` truncations all run in f64.
/// `plot` returns false to abort (the C# `TileActionAttempt` convention).
fn plot_tile_line(
    start: (f64, f64),
    end: (f64, f64),
    width: f64,
    plot: &mut dyn FnMut(i32, i32) -> bool,
) -> bool {
    let half = width / 2.0;
    let delta = (end.0 - start.0, end.1 - start.1);
    let len = (delta.0 * delta.0 + delta.1 * delta.1).sqrt();
    let unit = (delta.0 / len, delta.1 / len);
    // The perpendicular offset (−unit.Y, unit.X) * half (`Utils.cs:2477`).
    let perp = (-unit.1 * half, unit.0 * half);
    // `Vector2D.ToTileCoordinates` (`Utils.cs:1896-1901`): `(int)v >> 4`.
    let to_tile_d = |v: (f64, f64)| ((v.0 as i32) >> 4, (v.1 as i32) >> 4);
    let p_min = to_tile_d((start.0 - perp.0, start.1 - perp.1));
    let p_max = to_tile_d((start.0 + perp.0, start.1 + perp.1));
    let p_start = to_tile_d(start);
    let p_end = to_tile_d(end);
    let min_off = (p_min.0 - p_start.0, p_min.1 - p_start.1);
    let max_off = (p_max.0 - p_start.0, p_max.1 - p_start.1);
    plot_line(p_start.0, p_start.1, p_end.0, p_end.1, true, &mut |x, y| {
        plot_line(
            x + min_off.0,
            y + min_off.1,
            x + max_off.0,
            y + max_off.1,
            false,
            plot,
        )
    })
}

/// `Utils.PlotLine` (`Utils.cs:2351-2405`) — the Bresenham walk with the
/// `jump: false` double-plot on the minor-axis step (the `npc_ai_town`
/// shape). `plot` returns false to abort.
fn plot_line(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    jump: bool,
    plot: &mut dyn FnMut(i32, i32) -> bool,
) -> bool {
    if x0 == x1 && y0 == y1 {
        return plot(x0, y0);
    }
    let (mut x0, mut y0, mut x1, mut y1) = (x0, y0, x1, y1);
    let flag = (y1 - y0).abs() > (x1 - x0).abs();
    if flag {
        std::mem::swap(&mut x0, &mut y0);
        std::mem::swap(&mut x1, &mut y1);
    }
    let num = (x1 - x0).abs();
    let num2 = (y1 - y0).abs();
    let mut num3 = num / 2;
    let mut num4 = y0;
    let num5 = if x0 < x1 { 1 } else { -1 };
    let num6 = if y0 < y1 { 1 } else { -1 };
    let mut i = x0;
    while i != x1 {
        if flag {
            if !plot(num4, i) {
                return false;
            }
        } else if !plot(i, num4) {
            return false;
        }
        num3 -= num2;
        if num3 < 0 {
            num4 += num6;
            if !jump {
                if flag {
                    if !plot(num4, i) {
                        return false;
                    }
                } else if !plot(i, num4) {
                    return false;
                }
            }
            num3 += num;
        }
        i += num5;
    }
    true
}

/// `Utils.SafeNormalize` (`Utils.cs:1928-1935`): the zero/NaN fallback.
fn safe_normalize(v: Vec2, default: Vec2) -> Vec2 {
    if v == Vec2::ZERO || v.x.is_nan() || v.y.is_nan() {
        default
    } else {
        // A05-0187 / `Utils.cs:1928-1935`: `Vector2.Normalize` is `X*X + Y*Y`
        // in f32, `Math.Sqrt` in double, then `1f /` and the two multiplies.
        let inv = 1.0 / ((v.x * v.x + v.y * v.y) as f64).sqrt() as f32;
        Vec2::new(v.x * inv, v.y * inv)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};

    fn air() -> World {
        World::new("rain-line".into(), 400, 400)
    }

    #[test]
    fn a_roof_shelters_the_spot() {
        let mut w = air();
        assert!(!is_safe_from_rain(&w, 200, 200, 0.0), "no roof = exposed");
        // A solid roof above the cast.
        let i = w.index(200, 150);
        w.tiles[i] = Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert!(is_safe_from_rain(&w, 200, 200, 0.0), "the roof shelters");
    }
}
