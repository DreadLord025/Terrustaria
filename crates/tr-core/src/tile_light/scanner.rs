//! `Terraria.Graphics.Light.TileLightScanner.ApplyTileLight` — the self-lit tile
//! types.
//!
//! The original seeds each visible tile with `GetTileLight`
//! (`TileLightScanner.cs:89`), which combines surface sunlight, the underworld glow,
//! glowing walls, self-lit tile types and liquids. The big `ApplyTileLight` switch
//! (`TileLightScanner.cs:344`) is a 1:1 port here: every case is translated in the
//! order of the C# source, so frame-dependent colours (torch variants, chandeliers,
//! lamps, gemspark, painted lamps) match the original exactly.
//!
//! All 147 top-level cases are ported here (W4-d66 census: 110 bodies, zero
//! missing kinds). The generated `tiledata::EMISSIVE` table is NOT read by this
//! module — it only feeds the debug emissive-camera heuristic
//! (`tr-app/src/app/mod.rs` `scan_light`); every constant arm lives in the
//! matches below so conditions, animation, per-tile random jitter and paint
//! overrides stay in one place.
//!
//! The original switch is one flat match over ~110 top-level cases. The arms are
//! mutually exclusive tile-kind literals, so this module partitions them into
//! per-theme private matches — `torch_lights`, `cage_lights`, `gemspark_lights`,
//! `paintable_lights`, `misc_lights` — called in a fixed chain. Every kind is
//! handled by exactly one group and each group keeps the arms in the original
//! relative order, so the observable behaviour (including the `FastRandom` draw
//! sequence, which only the firing group consumes) is identical to the flat match.

use super::palette::{
    CAGE_FRAMES, FastRandom, hsl_to_rgb, paint_color, shimmer_base_color, torch_color,
};
use crate::lighting::LightParams;
use crate::tile::*;
use crate::world::World;

/// `TileLightScanner.ApplyTileLight` (`TileLightScanner.cs:344`) — self-lit tile
/// types.
///
/// The C# keeps `R`/`G`/`B` locals and a `flag` that means "the colour came from a
/// lamp, so a paint coat overrides it". Both are reproduced here; the final
/// `max(lightColor, R/G/B)` happens in the caller's accumulator.
pub fn apply_tile_light(
    world: &World,
    tile: &Tile,
    x: i32,
    y: i32,
    rng: &mut FastRandom,
    p: &LightParams,
    c: &mut [f32; 3],
) {
    if (tile.kind as usize) >= crate::tiledata::TILE_COUNT
        || !crate::tiledata::TILE_LIGHTED.has(tile.kind)
    {
        return;
    }
    let fx = tile.frame_x as i32;
    let fy = tile.frame_y as i32;
    let kind = tile.kind as i32;
    let mut l = [0.0f32; 3];
    let mut paint = false;
    // `tile.invisibleBlock()` (`TileLightScanner.cs:355`) is read ONLY inside
    // `case 658`, never for every self-lit tile. The bit lives in the sparse
    // `World.extras` HashMap, so probe it lazily in the 658 arm (A5 C0146).

    // The dispatch chain over the partitioned cases; see the module doc.
    torch_lights(world, kind, x, y, fx, fy, rng, p, &mut l);
    cage_lights(kind, x, y, fx, fy, p, &mut l);
    gemspark_lights(kind, world, x, y, fx, fy, &mut l);
    paintable_lights(tile, x, y, fx, fy, kind, rng, p, &mut l, &mut paint);
    misc_lights(world, tile, kind, x, y, fx, fy, rng, p, c, &mut l);

    // `if (flag && tile.color() != 0)`: a painted lamp takes the paint colour.
    if paint && tile.paint() != 0 {
        l = paint_color(tile.paint());
    }
    for i in 0..3 {
        if c[i] < l[i] {
            c[i] = l[i];
        }
    }
}

/// `PortalHelper.GetPortalColor(Main.myPlayer, portal)` (`PortalHelper.cs:380-394`):
/// the `netMode == 0` fixed hues, else the per-player hue.
fn portal_color(p: &LightParams, portal: i32) -> [f32; 3] {
    if p.net_mode == 0 {
        if portal != 0 {
            hsl_to_rgb(0.52, 1.0, 0.6)
        } else {
            hsl_to_rgb(0.12, 1.0, 0.5)
        }
    } else {
        let hue =
            (0.5f32 + p.my_player as f32 * (0.08f32 * 2.0) + portal as f32 * 0.08f32) % 1.0;
        hsl_to_rgb(hue, 1.0, 0.5)
    }
}

/// The flame sources: the shimmer torch tiles (`TileLightScanner.cs:354`, `:943`),
/// the torch (`:1536`), the campfires (`:1031`, `:1074`), the fireplace (`:1173`)
/// and the furnace (`:2500`). Their colours come from `TorchID.TorchColor` or the
/// shared flicker recipes.
#[allow(clippy::too_many_arguments)]
fn torch_lights(
    world: &World,
    kind: i32,
    x: i32,
    y: i32,
    fx: i32,
    fy: i32,
    rng: &mut FastRandom,
    p: &LightParams,
    l: &mut [f32; 3],
) {
    match kind {
        658 => {
            // `TileLightScanner.cs:355`: `if (!tile.invisibleBlock())` — the
            // only arm that reads the Echo bit (O(1) tile-header bit in C#,
            // one sparse `World.extras` probe here).
            if !world.invisible_block(x, y) {
                *l = torch_color(23, p);
                let k = match fy / 54 {
                    1 => 0.3,
                    2 => 0.1,
                    _ => 0.2,
                };
                *l = [l[0] * k, l[1] * k, l[2] * k];
            }
        }
        660 => *l = torch_color(23, p),
        405 => {
            if fx < 54 {
                let n = rng.next_range(28, 42) as f32 * 0.005
                    + (270.0 - p.mouse_text_color as f32) / 700.0;
                *l = match fx / 54 {
                    1 => [0.7, 1.0, 0.5],
                    2 => {
                        let d = p.demon_torch;
                        [0.5 * d + 1.0 * (1.0 - d), 0.3, 1.0 * d + 0.5 * (1.0 - d)]
                    }
                    3 => [0.45, 0.75, 1.0],
                    4 => [1.15, 1.15, 0.5],
                    5 => [
                        p.disco[0] as f32 / 255.0,
                        p.disco[1] as f32 / 255.0,
                        p.disco[2] as f32 / 255.0,
                    ],
                    _ => [0.9, 0.3, 0.1],
                };
                *l = [l[0] + n, l[1] + n, l[2] + n];
            }
        }
        215 => {
            if fy < 36 {
                let n = rng.next_range(28, 42) as f32 * 0.005
                    + (270.0 - p.mouse_text_color as f32) / 700.0;
                *l = match fx / 54 {
                    1 => [0.7, 1.0, 0.5],
                    2 => {
                        let d = p.demon_torch;
                        [0.5 * d + 1.0 * (1.0 - d), 0.3, 1.0 * d + 0.5 * (1.0 - d)]
                    }
                    3 => [0.45, 0.75, 1.0],
                    4 => [1.15, 1.15, 0.5],
                    5 => [
                        p.disco[0] as f32 / 255.0,
                        p.disco[1] as f32 / 255.0,
                        p.disco[2] as f32 / 255.0,
                    ],
                    // `:1095` — `G = 1.2824999f` VERBATIM (W4-f33c: the
                    // rounded 1.2825 is a DIFFERENT f32 — 0x3fa428f6 vs the
                    // C#'s 0x3fa428f5, one ULP; the Ultra Bright campfire's
                    // green channel must not drift).
                    6 => [0.75, 1.2824999, 1.2],
                    7 => [0.95, 0.65, 1.3],
                    8 => [1.4, 0.85, 0.55],
                    9 => [0.25, 1.3, 0.8],
                    10 => [0.95, 0.4, 1.4],
                    11 => [1.4, 0.7, 0.5],
                    12 => [1.25, 0.6, 1.2],
                    13 => [0.75, 1.45, 0.9],
                    14 => [0.25, 0.65, 1.0],
                    15 => torch_color(23, p),
                    _ => [0.9, 0.3, 0.1],
                };
                *l = [l[0] + n, l[1] + n, l[2] + n];
            }
        }
        592 => {
            if fy > 0 {
                let n = rng.next_range(28, 42) as f32 * 0.005
                    + (270.0 - p.mouse_text_color as f32) / 700.0;
                *l = [1.35 + n, 0.45 + n, 0.15 + n];
            }
        }
        4 => {
            if fx < 66 {
                *l = torch_color(fy / 22, p);
            }
        }
        37 => {
            let n = rng.next_range(95, 106) as f32 * 0.01;
            *l = [0.56 * n, 0.43 * n, 0.15 * n];
        }
        _ => {}
    }
}

/// The jellyfish cages (`TileLightScanner.cs:721`): the light follows the cage's
/// animation frame.
fn cage_lights(kind: i32, x: i32, y: i32, fx: i32, fy: i32, p: &LightParams, l: &mut [f32; 3]) {
    match kind {
        316 | 317 | 318 => {
            // Jellyfish cages: the light follows the cage's animation frame.
            let num18 = x - fx / 18;
            let num19 = y - fy / 18;
            let num20 = (num18 / 3 * (num19 / 3)).rem_euclid(CAGE_FRAMES as i32) as usize;
            let num21 = (kind - 316) as usize;
            let flag6 = p.cage_mode[num21][num20] == 2;
            *l = match (kind, flag6) {
                (316, true) => [0.2, 0.3, 0.8],
                (316, false) => [0.1, 0.2, 0.5],
                (317, true) => [0.2, 0.7, 0.3],
                (317, false) => [0.05, 0.45, 0.1],
                (318, true) => [0.7, 0.2, 0.5],
                (318, false) => [0.4, 0.1, 0.25],
                _ => [0.0; 3],
            };
        }
        _ => {}
    }
}

/// The gemspark family (`TileLightScanner.cs:881`, `:2517`): the block's frame index
/// encodes the four colour bits, and the gem colour lives in the parent tile's
/// packed frameY bits.
fn gemspark_lights(kind: i32, world: &World, x: i32, y: i32, fx: i32, fy: i32, l: &mut [f32; 3]) {
    match kind {
        429 => {
            // Gemspark blocks: the frame index encodes the four colour bits.
            let n = fx / 18;
            let f2 = n % 2 >= 1;
            let f3 = n % 4 >= 2;
            let f4 = n % 8 >= 4;
            let f5 = n % 16 >= 8;
            if f2 {
                l[0] += 0.5;
            }
            if f3 {
                l[1] += 0.5;
            }
            if f4 {
                l[2] += 0.5;
            }
            if f5 {
                l[0] += 0.2;
                l[1] += 0.2;
            }
        }
        171 => {
            // The gem colour lives in the parent tile's packed frameY bits.
            let (tx, ty) = if fx < 10 { (x - fx, y - fy) } else { (x, y) };
            let bits = world
                .tile(tx, ty)
                .map_or(0, |t| (t.frame_y as i32 & 0x3C00) >> 10);
            *l = match bits {
                1 => [0.1, 0.1, 0.1],
                2 => [0.2, 0.0, 0.0],
                3 => [0.0, 0.2, 0.0],
                4 => [0.0, 0.0, 0.2],
                5 => [0.125, 0.125, 0.0],
                6 => [0.2, 0.1, 0.0],
                7 => [0.125, 0.125, 0.0],
                8 => [0.08, 0.175, 0.0],
                9 => [0.0, 0.125, 0.125],
                10 => [0.125, 0.0, 0.125],
                11 => [0.1, 0.1, 0.2],
                _ => [0.0; 3],
            };
            *l = [l[0] * 0.5, l[1] * 0.5, l[2] * 0.5];
        }
        _ => {}
    }
}

/// The paintable fixtures — lamp (`TileLightScanner.cs:1216`), candle (`:1558`),
/// chandelier (`:2165`), hanging lamp (`:1860`), lantern (`:2583`) and the glowing
/// mushroom family (`:2921`, `:2938`, `:2962`). Their cases set the C# `flag`, so a
/// paint coat overrides the frame colour.
#[allow(clippy::too_many_arguments)]
fn paintable_lights(
    tile: &Tile,
    x: i32,
    y: i32,
    fx: i32,
    fy: i32,
    kind: i32,
    rng: &mut FastRandom,
    p: &LightParams,
    l: &mut [f32; 3],
    paint: &mut bool,
) {
    match kind {
        93 => {
            if fx == 0 {
                *l = match fy / 54 {
                    1 => [0.95, 0.95, 0.5],
                    2 => [0.85, 0.6, 1.0],
                    3 => [0.75, 1.0, 0.6],
                    4 => [0.75, 0.85, 1.0],
                    5 => [0.75, 0.85, 1.0],
                    6 => [1.0, 0.95, 0.65],
                    7 => [1.0, 0.97, 0.85],
                    9 => [1.0, 1.0, 0.7],
                    10 => [1.0, 0.95, 0.65],
                    12 => [1.0, 0.95, 0.65],
                    13 => [1.0, 1.0, 0.6],
                    14 => [1.0, 0.95, 0.65],
                    18 => [1.0, 0.95, 0.65],
                    19 => {
                        if tile.paint() == 0 {
                            [0.37, 0.8, 1.0]
                        } else {
                            *paint = true;
                            [0.0; 3]
                        }
                    }
                    20 => [0.0, 0.9, 1.0],
                    21 => [0.25, 0.7, 1.0],
                    23 => torch_color(7, p),
                    24 => [0.35, 0.5, 0.3],
                    25 => [0.34, 0.4, 0.31],
                    26 => [0.25, 0.32, 0.5],
                    29 => [0.9, 0.75, 1.0],
                    30 => [1.0, 0.95, 0.65],
                    31 => {
                        let v = hsl_to_rgb(p.demon_torch * 0.12 + 0.69, 1.0, 0.75);
                        [v[0] * 1.2, v[1] * 1.2, v[2] * 1.2]
                    }
                    32 => [1.0, 0.97, 0.85],
                    33 => [0.55, 0.45, 0.95],
                    34 => [1.0, 0.6, 0.1],
                    35 => [0.3, 0.75, 0.55],
                    36 => [0.9, 0.55, 0.7],
                    37 => [0.55, 0.85, 1.0],
                    38 => [1.0, 0.95, 0.65],
                    39 => [1.0, 0.95, 0.65],
                    40 => [0.4, 0.8, 0.9],
                    41 => [1.0, 1.0, 1.0],
                    42 => [0.95, 0.5, 0.4],
                    43 => {
                        let v = shimmer_base_color(x, y, p.time_for_visuals);
                        [
                            (v[0] * 1.5).clamp(0.0, 1.0),
                            (v[1] * 1.5).clamp(0.0, 1.0),
                            (v[2] * 1.5).clamp(0.0, 1.0),
                        ]
                    }
                    44 => [1.0, 0.95, 0.65],
                    45 => [1.0, 0.66666667, 0.77647059],
                    46 => [1.0, 0.95, 0.65],
                    47 => [0.95294118, 0.90588235, 0.36078431],
                    48 => [0.63529412, 0.50196081, 1.0],
                    49 => [1.0, 0.39215686, 0.39215686],
                    50 => [0.74509804, 0.74509804, 1.0],
                    51 => [0.66666667, 0.70588235, 1.0],
                    52 => [1.0, 0.95, 0.65],
                    53 => [1.0, 0.95, 0.75],
                    54 => [1.0, 0.85499996, 0.585],
                    55 => {
                        *paint = true;
                        [0.5, 0.9, 1.0]
                    }
                    56 => [1.0, 0.9, 0.9],
                    57 => [0.70588235, 0.90196078, 1.0],
                    58 => [0.58823529, 0.92156863, 0.96078431],
                    59 => [0.66666667, 0.96078431, 1.0],
                    60 => [1.0, 0.95, 0.65],
                    61 => [1.0, 0.95, 0.65],
                    62 => [0.92156863, 0.41176471, 1.0],
                    63 => [0.74509804, 0.74509804, 1.0],
                    64 => [0.84313725, 0.68627451, 0.96078431],
                    _ => [1.0, 0.97, 0.85],
                };
            }
        }

        33 => {
            if fx == 0 {
                *l = match fy / 22 {
                    0 => [1.0, 0.95, 0.65],
                    1 => [0.55, 0.85, 0.35],
                    2 => [0.65, 0.95, 0.5],
                    3 => [0.2, 0.75, 1.0],
                    5 => [0.85, 0.6, 1.0],
                    7 => [0.75, 0.85, 1.0],
                    8 => [0.75, 0.85, 1.0],
                    9 => [1.0, 0.95, 0.65],
                    10 => [1.0, 0.97, 0.85],
                    14 => [1.0, 1.0, 0.6],
                    15 => [1.0, 0.95, 0.65],
                    18 => [1.0, 0.95, 0.65],
                    19 => {
                        if tile.paint() == 0 {
                            [0.37, 0.8, 1.0]
                        } else {
                            *paint = true;
                            [0.0; 3]
                        }
                    }
                    20 => [0.0, 0.9, 1.0],
                    21 => [0.25, 0.7, 1.0],
                    23 => [1.0, 0.95, 0.65],
                    24 => [1.0, 0.95, 0.65],
                    25 => torch_color(7, p),
                    28 => [0.9, 0.75, 1.0],
                    29 => [1.0, 0.95, 0.65],
                    30 => {
                        let v = hsl_to_rgb(p.demon_torch * 0.12 + 0.69, 1.0, 0.75);
                        [v[0] * 1.2, v[1] * 1.2, v[2] * 1.2]
                    }
                    31 => [1.0, 0.97, 0.85],
                    32 => [0.55, 0.45, 0.95],
                    33 => [1.0, 0.6, 0.1],
                    34 => [0.3, 0.75, 0.55],
                    35 => [0.9, 0.55, 0.7],
                    36 => [0.55, 0.85, 1.0],
                    37 => [1.0, 0.95, 0.65],
                    38 => [1.0, 0.95, 0.65],
                    39 => [0.4, 0.8, 0.9],
                    40 => [1.0, 1.0, 1.0],
                    41 => [0.95, 0.5, 0.4],
                    42 => {
                        let v = shimmer_base_color(x, y, p.time_for_visuals);
                        [
                            (v[0] * 1.5).clamp(0.0, 1.0),
                            (v[1] * 1.5).clamp(0.0, 1.0),
                            (v[2] * 1.5).clamp(0.0, 1.0),
                        ]
                    }
                    43 => [1.0, 0.95, 0.65],
                    44 => [1.0, 0.66666667, 0.77647059],
                    45 => [1.0, 0.95, 0.65],
                    46 => [0.95294118, 0.90588235, 0.36078431],
                    47 => [0.63529412, 0.50196081, 1.0],
                    48 => [1.0, 0.39215686, 0.39215686],
                    49 => [0.74509804, 0.74509804, 1.0],
                    50 => [0.66666667, 0.70588235, 1.0],
                    51 => [1.0, 0.95, 0.65],
                    52 => [1.0, 0.95, 0.75],
                    53 => [1.0, 0.85499996, 0.585],
                    54 => {
                        *paint = true;
                        [0.5, 0.9, 1.0]
                    }
                    55 => [1.0, 0.9, 0.9],
                    56 => [0.70588235, 0.90196078, 1.0],
                    57 => [0.58823529, 0.92156863, 0.96078431],
                    58 => [0.66666667, 0.96078431, 1.0],
                    59 => [1.0, 0.95, 0.65],
                    60 => [1.0, 0.95, 0.65],
                    61 => [0.92156863, 0.41176471, 1.0],
                    62 => [0.74509804, 0.74509804, 1.0],
                    63 => [0.84313725, 0.68627451, 0.96078431],
                    _ => [1.0, 0.95, 0.65],
                };
            }
        }

        34 => {
            if fx % 108 < 54 {
                *l = match fy / 54 + 37 * (fx / 108) {
                    7 => [0.95, 0.95, 0.5],
                    8 => [0.85, 0.6, 1.0],
                    9 => [1.0, 0.6, 0.6],
                    12 => [1.0, 0.95, 0.65],
                    13 => [1.0, 0.97, 0.85],
                    11 => [0.75, 0.85, 1.0],
                    17 => [0.75, 0.85, 1.0],
                    15 => [1.0, 1.0, 0.7],
                    16 => [1.0, 0.95, 0.65],
                    18 => [1.0, 1.0, 0.6],
                    19 => [1.0, 0.95, 0.65],
                    23 => [1.0, 0.95, 0.65],
                    24 => {
                        if tile.paint() == 0 {
                            [0.37, 0.8, 1.0]
                        } else {
                            *paint = true;
                            [0.0; 3]
                        }
                    }
                    25 => [0.0, 0.9, 1.0],
                    26 => [0.25, 0.7, 1.0],
                    27 => [0.55, 0.85, 0.35],
                    28 => [0.65, 0.95, 0.5],
                    29 => [0.2, 0.75, 1.0],
                    30 => [1.0, 0.95, 0.65],
                    32 => torch_color(7, p),
                    35 => [0.9, 0.75, 1.0],
                    36 => [1.0, 0.95, 0.65],
                    37 => {
                        let v = hsl_to_rgb(p.demon_torch * 0.12 + 0.69, 1.0, 0.75);
                        [v[0] * 1.2, v[1] * 1.2, v[2] * 1.2]
                    }
                    38 => [1.0, 0.97, 0.85],
                    39 => [0.55, 0.45, 0.95],
                    40 => [1.0, 0.6, 0.1],
                    41 => [0.3, 0.75, 0.55],
                    42 => [0.9, 0.55, 0.7],
                    43 => [0.55, 0.85, 1.0],
                    44 => [1.0, 0.95, 0.65],
                    45 => [1.0, 0.95, 0.65],
                    46 => [0.4, 0.8, 0.9],
                    47 => [1.0, 1.0, 1.0],
                    48 => [0.95, 0.5, 0.4],
                    49 => {
                        let v = shimmer_base_color(x, y, p.time_for_visuals);
                        [
                            (v[0] * 1.5).clamp(0.0, 1.0),
                            (v[1] * 1.5).clamp(0.0, 1.0),
                            (v[2] * 1.5).clamp(0.0, 1.0),
                        ]
                    }
                    50 => [1.0, 0.95, 0.65],
                    51 => [1.0, 0.66666667, 0.77647059],
                    52 => [1.0, 0.95, 0.65],
                    53 => [0.95294118, 0.90588235, 0.36078431],
                    54 => [0.63529412, 0.50196081, 1.0],
                    55 => [1.0, 0.39215686, 0.39215686],
                    56 => [0.74509804, 0.74509804, 1.0],
                    57 => [0.66666667, 0.70588235, 1.0],
                    58 => [1.0, 0.95, 0.65],
                    59 => [1.0, 0.95, 0.75],
                    60 => [1.0, 0.85499996, 0.585],
                    61 => {
                        *paint = true;
                        [0.5, 0.9, 1.0]
                    }
                    62 => [1.0, 0.9, 0.9],
                    63 => [0.70588235, 0.90196078, 1.0],
                    64 => [0.58823529, 0.92156863, 0.96078431],
                    65 => [0.66666667, 0.96078431, 1.0],
                    66 => [1.0, 0.95, 0.65],
                    67 => [1.0, 0.95, 0.65],
                    68 => [0.92156863, 0.41176471, 1.0],
                    69 => [0.74509804, 0.74509804, 1.0],
                    70 => [0.84313725, 0.68627451, 0.96078431],
                    _ => [1.0, 0.95, 0.8],
                };
            }
        }

        100 | 173 => {
            if fx < 36 {
                *l = match fy / 36 {
                    1 => [0.95, 0.95, 0.5],
                    2 => [0.85, 0.6, 1.0],
                    3 => [1.0, 0.6, 0.6],
                    5 => [1.0, 0.95, 0.65],
                    6 => [1.0, 0.95, 0.65],
                    7 => [1.0, 0.95, 0.65],
                    8 => [1.0, 0.97, 0.85],
                    9 => [0.75, 0.85, 1.0],
                    11 => [1.0, 1.0, 0.7],
                    12 => [1.0, 0.95, 0.65],
                    13 => [1.0, 1.0, 0.6],
                    14 => [1.0, 0.95, 0.65],
                    18 => [1.0, 0.95, 0.65],
                    19 => {
                        if tile.paint() == 0 {
                            [0.37, 0.8, 1.0]
                        } else {
                            *paint = true;
                            [0.0; 3]
                        }
                    }
                    20 => [0.0, 0.9, 1.0],
                    21 => [0.25, 0.7, 1.0],
                    25 => torch_color(7, p),
                    22 => [0.35, 0.5, 0.3],
                    23 => [0.34, 0.4, 0.31],
                    24 => [0.25, 0.32, 0.5],
                    29 => [0.9, 0.75, 1.0],
                    30 => [1.0, 0.95, 0.65],
                    31 => {
                        let v = hsl_to_rgb(p.demon_torch * 0.12 + 0.69, 1.0, 0.75);
                        [v[0] * 1.2, v[1] * 1.2, v[2] * 1.2]
                    }
                    32 => [1.0, 0.97, 0.85],
                    33 => [0.55, 0.45, 0.95],
                    34 => [1.0, 0.6, 0.1],
                    35 => [0.3, 0.75, 0.55],
                    36 => [0.9, 0.55, 0.7],
                    37 => [0.55, 0.85, 1.0],
                    38 => [1.0, 0.95, 0.65],
                    39 => [1.0, 0.95, 0.65],
                    40 => [0.4, 0.8, 0.9],
                    41 => [1.0, 1.0, 1.0],
                    42 => [0.95, 0.5, 0.4],
                    43 => {
                        let v = shimmer_base_color(x, y, p.time_for_visuals);
                        [
                            (v[0] * 1.5).clamp(0.0, 1.0),
                            (v[1] * 1.5).clamp(0.0, 1.0),
                            (v[2] * 1.5).clamp(0.0, 1.0),
                        ]
                    }
                    44 => [1.0, 0.95, 0.65],
                    45 => [1.0, 0.66666667, 0.77647059],
                    46 => [1.0, 0.95, 0.65],
                    47 => [0.95294118, 0.90588235, 0.36078431],
                    48 => [0.63529412, 0.50196081, 1.0],
                    49 => [1.0, 0.39215686, 0.39215686],
                    50 => [0.74509804, 0.74509804, 1.0],
                    51 => [0.66666667, 0.70588235, 1.0],
                    52 => [1.0, 0.95, 0.65],
                    53 => [1.0, 0.95, 0.75],
                    54 => [1.0, 0.85499996, 0.585],
                    55 => {
                        *paint = true;
                        [0.5, 0.9, 1.0]
                    }
                    56 => [1.0, 0.9, 0.9],
                    57 => [0.70588235, 0.90196078, 1.0],
                    58 => [0.58823529, 0.92156863, 0.96078431],
                    59 => [0.66666667, 0.96078431, 1.0],
                    60 => [1.0, 0.95, 0.65],
                    61 => [1.0, 0.95, 0.65],
                    62 => [0.92156863, 0.41176471, 1.0],
                    63 => [0.74509804, 0.74509804, 1.0],
                    64 => [0.84313725, 0.68627451, 0.96078431],
                    _ => [1.0, 0.95, 0.65],
                };
            }
        }

        42 => {
            if fx == 0 {
                *l = match fy / 36 {
                    0 => [0.7, 0.65, 0.55],
                    1 => [0.9, 0.75, 0.6],
                    2 => [0.8, 0.6, 0.6],
                    3 => [0.65, 0.5, 0.2],
                    4 => [0.5, 0.7, 0.4],
                    5 => [0.9, 0.4, 0.2],
                    6 => [0.7, 0.75, 0.3],
                    // `TileLightScanner.cs:2625-2632`: NOT the demon-torch
                    // recipe — a `demonTorch * 0.2` shift off 0.9/0.9/0.7.
                    7 => {
                        let n = p.demon_torch * 0.2;
                        [0.9 - n, 0.9 - n, 0.7 + n]
                    }
                    8 => [0.75, 0.6, 0.3],
                    // `TileLightScanner.cs:2638-2645`: base 1/0.3/0.5 with the
                    // demon-torch shifts, also not `TorchColor(7)`. C# order:
                    // B += first, then R -=, then G -= (f32 rounding order).
                    9 => {
                        let b = 0.5 + p.demon_torch * 0.2;
                        let r = 1.0 - p.demon_torch * 0.1;
                        let g = 0.3 - p.demon_torch * 0.2;
                        [r, g, b]
                    }
                    11 => [0.85, 0.6, 1.0],
                    14 => [1.0, 0.95, 0.65],
                    15 => [1.0, 0.95, 0.65],
                    16 => [1.0, 0.95, 0.65],
                    17 => [1.0, 0.97, 0.85],
                    18 => [0.75, 0.85, 1.0],
                    21 => [1.0, 0.95, 0.65],
                    22 => [1.0, 1.0, 0.6],
                    23 => [1.0, 0.95, 0.65],
                    27 => [1.0, 0.95, 0.65],
                    28 => {
                        if tile.paint() == 0 {
                            [0.37, 0.8, 1.0]
                        } else {
                            *paint = true;
                            [0.0; 3]
                        }
                    }
                    29 => [0.0, 0.9, 1.0],
                    30 => [0.25, 0.7, 1.0],
                    32 => torch_color(7, p),
                    35 => [0.7, 0.6, 0.9],
                    36 => [1.0, 0.95, 0.65],
                    37 => {
                        let v = hsl_to_rgb(p.demon_torch * 0.12 + 0.69, 1.0, 0.75);
                        [v[0] * 1.2, v[1] * 1.2, v[2] * 1.2]
                    }
                    38 => [1.0, 0.97, 0.85],
                    39 => [0.55, 0.45, 0.95],
                    40 => [1.0, 0.6, 0.1],
                    41 => [0.3, 0.75, 0.55],
                    42 => [0.9, 0.55, 0.7],
                    43 => [0.55, 0.85, 1.0],
                    44 => [1.0, 0.95, 0.65],
                    45 => [1.0, 0.95, 0.65],
                    46 => [0.4, 0.8, 0.9],
                    47 => [1.0, 1.0, 1.0],
                    48 => [0.95, 0.5, 0.4],
                    49 => {
                        let v = shimmer_base_color(x, y, p.time_for_visuals);
                        [
                            (v[0] * 1.5).clamp(0.0, 1.0),
                            (v[1] * 1.5).clamp(0.0, 1.0),
                            (v[2] * 1.5).clamp(0.0, 1.0),
                        ]
                    }
                    50 => [1.0, 0.95, 0.65],
                    51 => [1.0, 0.66666667, 0.77647059],
                    52 => [1.0, 0.95, 0.65],
                    53 => [0.95294118, 0.90588235, 0.36078431],
                    54 => [0.63529412, 0.50196081, 1.0],
                    55 => [1.0, 0.39215686, 0.39215686],
                    56 => [0.74509804, 0.74509804, 1.0],
                    57 => [0.66666667, 0.70588235, 1.0],
                    58 => [1.0, 0.95, 0.65],
                    59 => [1.0, 0.95, 0.75],
                    60 => [1.0, 0.85499996, 0.585],
                    61 => {
                        *paint = true;
                        [0.5, 0.9, 1.0]
                    }
                    62 => [1.0, 0.9, 0.9],
                    63 => [0.70588235, 0.90196078, 1.0],
                    64 => [0.58823529, 0.92156863, 0.96078431],
                    65 => [0.66666667, 0.96078431, 1.0],
                    66 => [1.0, 0.95, 0.65],
                    67 => [1.0, 0.95, 0.65],
                    68 => [0.92156863, 0.41176471, 1.0],
                    69 => [0.74509804, 0.74509804, 1.0],
                    70 => [0.84313725, 0.68627451, 0.96078431],
                    _ => [1.0, 1.0, 1.0],
                };
            }
        }

        519 => {
            if fy == 90 {
                if tile.paint() == 0 {
                    let n = rng.next_range(28, 42) as f32 * 0.005
                        + (270.0 - p.mouse_text_color as f32) / 1000.0;
                    *l = [0.1, 0.2 + n / 2.0, 0.7 + n];
                } else {
                    *paint = true;
                }
            }
        }
        70 | 71 | 72 | 190 | 348 | 349 | 528 | 578 => {
            if kind != 349 || fx >= 36 {
                let n = rng.next_range(28, 42) as f32 * 0.005
                    + (270.0 - p.mouse_text_color as f32) / 1000.0;
                if tile.paint() == 0 {
                    *l = [0.0, 0.2 + n / 2.0, 1.0];
                } else {
                    *paint = true;
                }
            }
        }
        739 => {
            *l = [0.35, 0.63, 0.7];
            *paint = true;
        }
        _ => {}
    }
}

/// Everything else: the constant emitters, the frame tables and the one-off recipes
/// (`TileLightScanner.cs:354` … `:3124`).
#[allow(clippy::too_many_arguments)]
fn misc_lights(
    world: &World,
    tile: &Tile,
    kind: i32,
    x: i32,
    y: i32,
    fx: i32,
    fy: i32,
    rng: &mut FastRandom,
    p: &LightParams,
    c: &mut [f32; 3],
    l: &mut [f32; 3],
) {
    match kind {
        356 => {
            if p.sundial_cooldown == 0 {
                *l = [0.45, 0.25, 0.0];
            }
        }
        663 => {
            if p.moondial_cooldown == 0 {
                *l = [0.0, 0.25, 0.45];
            }
        }
        656 => *l = [0.2, 0.55, 0.5],
        20 => {
            let n = fx / 18;
            if (30..=32).contains(&n) {
                *l = [0.325, 0.15, 0.05];
            }
        }
        634 => *l = [0.65, 0.3, 0.1],
        633 | 637 | 638 => *l = [0.325, 0.15, 0.05],
        463 => *l = [0.2, 0.4, 0.8],
        491 => *l = [0.5, 0.4, 0.7],
        209 => {
            // `TileLightScanner.cs:432-447` -> `PortalHelper.GetPortalColor`
            // (`PortalHelper.cs:380-394`): single player keeps the two fixed
            // hues; a net game rotates the hue by player slot and portal.
            if fx == 234 || fx == 252 {
                let v = portal_color(p, 0);
                *l = [v[0] * 0.65, v[1] * 0.65, v[2] * 0.65];
            } else if fx == 306 || fx == 324 {
                let v = portal_color(p, 1);
                *l = [v[0] * 0.65, v[1] * 0.65, v[2] * 0.65];
            }
        }
        415 => *l = [0.7, 0.5, 0.1],
        500 => *l = [0.525, 0.375, 0.075],
        416 => *l = [0.0, 0.6, 0.7],
        501 => *l = [0.0, 0.45, 0.525],
        417 => *l = [0.6, 0.2, 0.6],
        502 => *l = [0.45, 0.15, 0.45],
        418 => *l = [0.6, 0.6, 0.9],
        503 => *l = [0.45, 0.45, 0.675],
        390 => *l = [0.4, 0.2, 0.1],
        597 => {
            *l = match fx / 54 {
                0 => [0.05, 0.8, 0.3],
                1 => [0.7, 0.8, 0.05],
                2 => [0.7, 0.5, 0.9],
                3 => [0.6, 0.6, 0.8],
                4 => [0.4, 0.4, 1.15],
                5 => [0.85, 0.45, 0.1],
                6 => [0.8, 0.8, 1.0],
                7 => [0.5, 0.8, 1.2],
                _ => [0.0; 3],
            };
            *l = [l[0] * 0.75, l[1] * 0.75, l[2] * 0.75];
        }
        564 => {
            if fx < 36 {
                *l = [0.05, 0.3, 0.55];
            }
        }
        568 => *l = [1.0, 0.61, 0.65],
        569 => *l = [0.12, 1.0, 0.66],
        570 => *l = [0.57, 0.57, 1.0],
        580 => *l = [0.7, 0.3, 0.2],
        391 => *l = [0.3, 0.1, 0.25],
        381 | 517 | 687 => *l = [0.25, 0.1, 0.0],
        534 | 535 | 689 => *l = [0.0, 0.25, 0.0],
        536 | 537 | 690 => *l = [0.0, 0.16, 0.34],
        539 | 540 | 688 => *l = [0.3, 0.0, 0.17],
        625 | 626 | 691 => *l = [0.3, 0.0, 0.35],
        627 | 628 | 692 => {
            *l = [
                p.disco[0] as f32 / 255.0 * 0.25,
                p.disco[1] as f32 / 255.0 * 0.25,
                p.disco[2] as f32 / 255.0 * 0.25,
            ]
        }
        184 => {
            if fx == 110 {
                *l = [0.25, 0.1, 0.0];
            }
            if fx == 132 {
                *l = [0.0, 0.25, 0.0];
            }
            if fx == 154 {
                *l = [0.0, 0.16, 0.34];
            }
            if fx == 176 {
                *l = [0.3, 0.0, 0.17];
            }
            if fx == 198 {
                *l = [0.3, 0.0, 0.35];
            }
            if fx == 220 {
                *l = [
                    p.disco[0] as f32 / 255.0 * 0.25,
                    p.disco[1] as f32 / 255.0 * 0.25,
                    p.disco[2] as f32 / 255.0 * 0.25,
                ];
            }
        }
        370 => *l = [0.32, 0.16, 0.12],
        659 | 667 | 708 => *l = shimmer_base_color(x, y, p.time_for_visuals),
        711 => *l = [0.01, 0.01, 0.01],
        27 => {
            if fy < 36 {
                *l = [0.3, 0.27, 0.0];
            }
        }
        336 => *l = [0.85, 0.5, 0.3],
        340 => *l = [0.45, 1.0, 0.45],
        341 => {
            *l = [
                0.4 * p.demon_torch + 0.6 * (1.0 - p.demon_torch),
                0.35,
                1.0 * p.demon_torch + 0.6 * (1.0 - p.demon_torch),
            ]
        }
        342 => *l = [0.5, 0.5, 1.1],
        343 => *l = [0.85, 0.85, 0.3],
        344 => *l = [0.6, 1.026, 0.960_000_04],
        327 => {
            // `0.5 + (270 - mouseTextColor) / 1500 + random * 0.0005`.
            let n = 0.5
                + (270.0 - p.mouse_text_color as f32) / 1500.0
                + rng.next_range(0, 50) as f32 * 0.0005;
            *l = [n, 0.5 * n, 0.1 * n];
        }
        719 => {
            // Rainbow brick: a 14-step hue wheel indexed by position and time.
            let n = (x + y + (p.global_time * 15.0) as i32) % 14;
            let (r, g, b) = match n {
                0 => (255, 171, 183),
                1 => (255, 170, 220),
                2 => (252, 171, 255),
                3 => (224, 171, 255),
                4 => (192, 171, 255),
                5 => (174, 178, 255),
                6 => (168, 195, 255),
                7 => (167, 224, 255),
                8 => (168, 255, 252),
                9 => (162, 255, 233),
                10 => (158, 255, 198),
                11 => (207, 255, 173),
                12 => (255, 213, 186),
                13 => (255, 192, 182),
                _ => (0, 0, 0),
            };
            *l = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0];
        }
        718 => {
            // Night-only dim glow, only when nothing solid sits on top.
            if !p.day_time && !solid_tile3(world, x, y - 1) {
                *l = [
                    rng.next_float() * 0.04 + 0.1 + p.disco[0] as f32 / 800.0,
                    rng.next_float() * 0.04 + 0.1 + p.disco[1] as f32 / 800.0,
                    rng.next_float() * 0.04 + 0.1 + p.disco[2] as f32 / 800.0,
                ];
            }
        }
        717 => {
            let n = (0.55 + (270.0 - p.mouse_text_color as f32) / 800.0 + rng.next_float() * 0.03)
                * 0.5;
            *l = [n * 1.1, n * 0.4, n * 0.1];
        }
        286 | 619 => *l = [0.1, 0.2, 0.7],
        620 => {
            // `new Color(230,230,230,0).MultiplyRGBA(hsl) * 0.4f` — `MultiplyRGBA`
            // is the `Terraria.Utils` extension (`Utils.cs:2108-2111`), so each
            // channel is `(byte)((float)(a * b) / 255f)` — a `/255`, not a `>> 8`.
            // The `* 0.4f` then truncates back to a byte (`(int)color.R`, :917).
            let h = hsl_to_rgb((p.global_time * 0.5) % 1.0, 1.0, 0.5);
            let q = |a: f32, b: f32| -> f32 {
                let byte = ((a * 255.0) as i32 * (b * 255.0) as i32) / 255;
                let scaled = (byte as f32 * 0.4) as i32;
                scaled as f32 / 255.0
            };
            *l = [
                q(230.0 / 255.0, h[0]),
                q(230.0 / 255.0, h[1]),
                q(230.0 / 255.0, h[2]),
            ];
        }
        582 | 598 => *l = [0.7, 0.2, 0.1],
        270 => *l = [0.73, 1.0, 0.41],
        271 => *l = [0.45, 0.95, 1.0],
        581 => *l = [1.0, 0.75, 0.5],
        572 => {
            *l = match fy / 36 {
                0 => [0.9, 0.5, 0.7],
                1 => [0.7, 0.55, 0.96],
                2 => [0.45, 0.96, 0.95],
                3 => [0.5, 0.96, 0.62],
                4 => [0.47, 0.69, 0.95],
                5 => [0.92, 0.57, 0.51],
                _ => [0.0; 3],
            }
        }
        262 => *l = [0.75, 0.0, 0.75],
        263 => *l = [0.75, 0.75, 0.0],
        264 => *l = [0.0, 0.0, 0.75],
        265 => *l = [0.0, 0.75, 0.0],
        266 => *l = [0.75, 0.0, 0.0],
        267 => *l = [0.75, 0.75, 0.75],
        268 => *l = [0.75, 0.375, 0.0],
        237 => *l = [0.1, 0.1, 0.0],
        238 => {
            // These two write the accumulated colour directly instead of R/G/B.
            if c[0] < 0.5 {
                c[0] = 0.5;
            }
            if c[2] < 0.5 {
                c[2] = 0.5;
            }
        }
        235 => {
            if c[0] < 0.6 {
                c[0] = 0.6;
            }
            if c[1] < 0.6 {
                c[1] = 0.6;
            }
        }
        92 => {
            if fy <= 18 && fx == 0 {
                *l = [1.0, 1.0, 1.0];
            }
        }
        593 => {
            if fx < 18 {
                *l = [0.8, 0.3, 0.1];
            }
        }
        594 => {
            if fx < 36 {
                *l = [0.8, 0.3, 0.1];
            }
        }
        548 => {
            if fx / 54 >= 7 {
                *l = [0.7, 0.3, 0.2];
            }
        }
        613 | 614 => *l = [0.7, 0.3, 0.2],
        96 => {
            if fx >= 36 {
                *l = [0.5, 0.35, 0.1];
            }
        }
        98 => {
            if fy == 0 {
                *l = [1.0, 0.97, 0.85];
            }
        }
        372 => {
            if fx == 0 {
                *l = [0.9, 0.1, 0.75];
            }
        }
        646 => {
            if fx == 0 {
                *l = [0.2, 0.3, 0.32];
            }
        }
        174 => {
            if fx == 0 {
                *l = [1.0, 0.95, 0.65];
            }
        }
        35 => {
            if fx < 36 {
                *l = [0.75, 0.6, 0.3];
            }
        }
        95 => {
            if fx < 36 {
                *l = [1.0, 0.95, 0.8];
            }
        }
        17 | 133 | 302 => *l = [0.83, 0.6, 0.5],
        77 => *l = [0.75, 0.45, 0.25],
        22 | 140 => {
            if tile.paint() != 27 && tile.paint() != 26 {
                l[0] = 0.12;
            }
            l[1] = 0.07;
            l[2] = 0.32;
        }
        204 | 347 => {
            if tile.paint() != 27 && tile.paint() != 26 {
                l[0] = 0.35;
            }
        }
        49 => {
            if fx == 0 {
                *l = [0.0, 0.35, 0.8];
            }
        }
        350 => {
            // `(int)(t / 6.283) % 3 == 1 ? t : 0` inside a cosine pulse.
            let n = p.time_for_visuals * 0.08;
            let phase = if (n / 6.283) as i32 % 3 == 1 { n } else { 0.0 };
            let v = (0.0 - phase.cos() * 0.1 + 0.1) as f32;
            *l = [v, v, v];
        }
        61 | 703 => {
            if fx == 144 {
                let a = 1.0 + (270.0 - p.mouse_text_color as f32) / 400.0;
                let b = 0.8 - (270.0 - p.mouse_text_color as f32) / 400.0;
                *l = [0.42 * b, 0.81 * a, 0.52 * b];
            }
        }
        26 | 31 | 695 | 696 => {
            let is_lamp = ((kind == 31 || kind == 696) && fx >= 36)
                || ((kind == 26 || kind == 695) && fx >= 54);
            if is_lamp {
                let n = rng.next_range(-5, 6) as f32 * 0.0025;
                *l = [0.5 + n * 2.0, 0.2 + n, 0.1];
            } else {
                let n = rng.next_range(-5, 6) as f32 * 0.0025;
                *l = [0.31 + n, 0.1, 0.44 + n * 2.0];
            }
        }
        699 => *l = [0.4, 0.2, 0.15],
        84 => match fx / 18 {
            2 => {
                let n = ((270.0 - p.mouse_text_color as f32) / 400.0).clamp(0.0, 1.0);
                *l = [n * 1.4, n * 1.2, n / 2.0];
            }
            // `TileLightScanner.cs:3029-3033`: `num3 = 0.9f` then `G = num3*0.8`,
            // `B = num3*0.2` — keep the products; folded 0.72/0.18 are one f32
            // ULP away (W4-d66).
            5 => {
                let n = 0.9f32;
                *l = [n, n * 0.8, n * 0.2];
            }
            6 => *l = [0.0, 0.08 * 0.8, 0.08],
            _ => {}
        },
        83 => {
            if fx == 18 && !p.day_time {
                *l = [0.1, 0.4, 0.6];
            }
            if fx == 90 && !p.raining && p.time > 40500.0 {
                *l = [0.9, 0.72, 0.18];
            }
        }
        126 => {
            if fx < 36 {
                *l = [
                    p.disco[0] as f32 / 255.0,
                    p.disco[1] as f32 / 255.0,
                    p.disco[2] as f32 / 255.0,
                ];
            }
        }
        125 => {
            let n =
                rng.next_range(28, 42) as f32 * 0.01 + (270.0 - p.mouse_text_color as f32) / 800.0;
            l[1] = 0.3 * n;
            l[2] = 0.6 * n;
            // The C# assigns `lightColor.Y/Z` directly here, not through R/G/B.
            c[1] = l[1];
            c[2] = l[2];
        }
        129 => {
            *l = match (fx / 18) % 3 {
                0 => [0.0, 0.05, 0.25],
                1 => [0.2, 0.0, 0.15],
                2 => [0.1, 0.0, 0.2],
                _ => [0.0; 3],
            }
        }
        149 => {
            if fx <= 36 {
                *l = match fx / 18 {
                    0 => [0.1, 0.2, 0.5],
                    1 => [0.5, 0.1, 0.1],
                    2 => [0.2, 0.5, 0.1],
                    _ => [0.0; 3],
                };
                // Three independent draws, in channel order.
                let a = rng.next_range(970, 1031) as f32 * 0.001;
                let b = rng.next_range(970, 1031) as f32 * 0.001;
                let d = rng.next_range(970, 1031) as f32 * 0.001;
                *l = [l[0] * a, l[1] * b, l[2] * d];
            }
        }
        160 => {
            *l = [
                p.disco[0] as f32 / 255.0 * 0.25,
                p.disco[1] as f32 / 255.0 * 0.25,
                p.disco[2] as f32 / 255.0 * 0.25,
            ]
        }
        354 => *l = [0.65, 0.35, 0.15],
        _ => {}
    }
}

/// `WorldGen.SolidTile3(int, int)` (`WorldGen.cs:71226-71233`): the
/// `InWorld(i, j, 1)` gate refuses the 1-tile world border BEFORE the tile
/// read (`:71228`, `:9640-9647`) — the same border refusal the ExportTo
/// null gate uses (`TileLightScanner.cs:45`). Then `SolidTile3(Tile)`
/// (`WorldGen.cs:71235-71246`): `t.nactive() && tileSolid[type] && !tileSolidTop[type]`.
fn solid_tile3(world: &World, x: i32, y: i32) -> bool {
    if x < 1 || x >= world.width - 1 || y < 1 || y >= world.height - 1 {
        return false;
    }
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    // `Tile.nactive()` (`Tile.cs:240-247`): active AND not framed-off.
    t.active()
        && t.flags & FLAG_INACTIVE == 0
        && crate::tiledata::TILE_SOLID.has(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::FLAG_ACTIVE;

    fn tile(kind: u16, fx: i16, fy: i16) -> Tile {
        let mut t = Tile::default();
        t.kind = kind;
        t.frame_x = fx;
        t.frame_y = fy;
        t.flags |= FLAG_ACTIVE;
        t
    }

    /// Light produced by one tile, before the blur.
    fn lit(t: &Tile, x: i32, y: i32, p: &LightParams) -> [f32; 3] {
        let w = World::new("t".into(), 64, 64);
        let mut c = [0.0f32; 3];
        let mut rng = FastRandom::new(p.rng_seed).with_modifier(x, y);
        apply_tile_light(&w, t, x, y, &mut rng, p, &mut c);
        c
    }

    fn close(a: [f32; 3], b: [f32; 3]) {
        for i in 0..3 {
            assert!((a[i] - b[i]).abs() < 1e-5, "channel {i}: {a:?} != {b:?}");
        }
    }

    #[test]
    fn torch_variants_use_the_frame_row() {
        let p = LightParams::default();
        // `TorchID.Torch` (frameY 0) and `TorchID.Blue` (frameY 22).
        close(lit(&tile(4, 0, 0), 5, 5, &p), [1.0, 0.95, 0.8]);
        close(lit(&tile(4, 0, 22), 5, 5, &p), [0.0, 0.1, 1.3]);
        // frameX >= 66 is the tall torch sprite and emits nothing.
        close(lit(&tile(4, 66, 0), 5, 5, &p), [0.0; 3]);
    }

    #[test]
    fn demon_and_disco_torches_are_animated() {
        let mut p = LightParams::default();
        p.demon_torch = 1.0;
        close(lit(&tile(4, 0, 7 * 22), 5, 5, &p), [0.5, 0.3, 1.0]);
        p.demon_torch = 0.0;
        close(lit(&tile(4, 0, 7 * 22), 5, 5, &p), [1.0, 0.3, 0.5]);
        // Disco torch: the light is exactly `Main.DiscoR/G/B / 255`.
        p.disco = [255, 128, 0];
        close(
            lit(&tile(4, 0, 14 * 22), 5, 5, &p),
            [1.0, 128.0 / 255.0, 0.0],
        );
    }

    #[test]
    fn candles_and_lamps_follow_their_frame_tables() {
        let p = LightParams::default();
        // Candle, green (frameY / 22 == 1).
        close(lit(&tile(33, 0, 22), 5, 5, &p), [0.55, 0.85, 0.35]);
        // Lamp on (frameY / 54 == 1), unpainted.
        close(lit(&tile(93, 0, 54), 5, 5, &p), [0.95, 0.95, 0.5]);
        // Blue lamp (case 19) with no paint.
        close(lit(&tile(93, 0, 54 * 19), 5, 5, &p), [0.37, 0.8, 1.0]);
        // A painted lamp takes the paint colour instead of the frame colour.
        let mut painted = tile(93, 0, 54 * 19);
        painted.set_paint(1);
        close(lit(&painted, 5, 5, &p), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn gemspark_encodes_colour_in_the_frame_column() {
        let p = LightParams::default();
        // frameX / 18 == 15: red + green + blue bits and the extra red/green pair.
        close(lit(&tile(429, 18 * 15, 0), 5, 5, &p), [0.7, 0.7, 0.5]);
        close(lit(&tile(429, 0, 0), 5, 5, &p), [0.0; 3]);
    }

    #[test]
    fn lantern_frame_sets_the_colour() {
        let p = LightParams::default();
        // Lantern (42), frameY / 36 == 1.
        close(lit(&tile(42, 0, 36), 5, 5, &p), [0.9, 0.75, 0.6]);
        // frameX != 0 is a multi-tile part that must not glow on its own.
        close(lit(&tile(42, 18, 36), 5, 5, &p), [0.0; 3]);
    }

    /// W4-d66 witness: lantern (42) frames 7/9 are NOT `TorchColor(7)` —
    /// `TileLightScanner.cs:2625-2632` shifts 0.9/0.9/0.7 by `demonTorch*0.2`
    /// and `:2638-2645` shifts 1/0.3/0.5 by -0.1/-0.2/+0.2. The old port fed
    /// both through `torch_color(7)` (0.5d+(1-d) / 0.3 / d+0.5(1-d)).
    #[test]
    fn lantern_frames_7_and_9_use_their_own_demon_shifts() {
        let mut p = LightParams::default();
        p.demon_torch = 1.0;
        // case 7 @ d=1: (0.9-0.2, 0.9-0.2, 0.7+0.2); torch_color(7) = (0.5, 0.3, 1.0).
        close(lit(&tile(42, 0, 36 * 7), 5, 5, &p), [0.7, 0.7, 0.9]);
        // case 9 @ d=1: (1-0.1, 0.3-0.2, 0.5+0.2).
        close(lit(&tile(42, 0, 36 * 9), 5, 5, &p), [0.9, 0.1, 0.7]);
        p.demon_torch = 0.0;
        // case 7 @ d=0 keeps the base; case 9 @ d=0 is (1, 0.3, 0.5) while
        // torch_color(7) @ d=0 would be (1.0, 0.3, 0.5) — same at d=0, so the
        // d=1 pins above are the discriminating witnesses.
        close(lit(&tile(42, 0, 36 * 7), 5, 5, &p), [0.9, 0.9, 0.7]);
        close(lit(&tile(42, 0, 36 * 9), 5, 5, &p), [1.0, 0.3, 0.5]);
        // case 32 really is the demon recipe (`:2714-2718`).
        p.demon_torch = 1.0;
        close(lit(&tile(42, 0, 36 * 32), 5, 5, &p), [0.5, 0.3, 1.0]);
    }

    #[test]
    fn campfire_only_lights_its_lit_frames() {
        let p = LightParams::default();
        // Default frame: `0.9, 0.3, 0.1` plus the 28..42 random flicker term.
        let c = lit(&tile(215, 0, 0), 5, 5, &p);
        assert!(c[0] > 0.9 && c[1] > 0.3 && c[1] < 0.6, "campfire {c:?}");
        // Green campfire (frameX / 54 == 1).
        let c = lit(&tile(215, 54, 0), 5, 5, &p);
        assert!(c[1] > c[0] && c[2] < c[1], "green campfire {c:?}");
        close(lit(&tile(215, 0, 36), 5, 5, &p), [0.0; 3]);
    }

    /// W4-d66 witness: gemspark blocks 262-268 are lighted by the LOOP write
    /// `Main.cs:10620-10626` (`if (num3 > 261) tileLighted[num3] = true`),
    /// which the generator's literal-index regex could not see — the scanner
    /// gate (`TileLightScanner.cs:350`) muted all seven arms (`:981-1006`).
    /// GenTileData now replays the loop for tileLighted; these pins fail if
    /// the table regresses.
    #[test]
    fn gemspark_blocks_pass_the_lighted_gate() {
        let p = LightParams::default();
        close(lit(&tile(262, 0, 0), 5, 5, &p), [0.75, 0.0, 0.75]);
        close(lit(&tile(263, 0, 0), 5, 5, &p), [0.75, 0.75, 0.0]);
        close(lit(&tile(264, 0, 0), 5, 5, &p), [0.0, 0.0, 0.75]);
        close(lit(&tile(265, 0, 0), 5, 5, &p), [0.0, 0.75, 0.0]);
        close(lit(&tile(266, 0, 0), 5, 5, &p), [0.75, 0.0, 0.0]);
        close(lit(&tile(267, 0, 0), 5, 5, &p), [0.75, 0.75, 0.75]);
        close(lit(&tile(268, 0, 0), 5, 5, &p), [0.75, 0.375, 0.0]);
        // 235 (Teleporter) is NOT lighted in C# (no tileLighted[235] write);
        // its `case 235` (`:1021-1030`) is dead code in vanilla too — keep it dark.
        close(lit(&tile(235, 0, 0), 5, 5, &p), [0.0; 3]);
    }

    /// W4-f33c — the campfire biome-variant light census
    /// (`TileLightScanner.cs:1074-1164`): every `frameX / 54` column's RGB,
    /// the flicker term `Next(28, 42) * 0.005 + (270 - mouseTextColor)/700`
    /// added to ALL channels, and the frameY < 36 lit gate. The columns are
    /// what `BiomeCampfirePlaceStyle`'s conversion picks (W4-f33c's
    /// placement half). WRITTEN NOT RUN (code-only mode).
    #[test]
    fn w4_f33c_the_campfire_biome_columns_light_their_verbatim_rgbs() {
        // Freeze the two animated inputs so the columns are exact:
        // mouseTextColor is a u8 — 255 is its cap, so δ = (270-255)/700 ≈
        // 0.0214286 rides EVERY flicker term; the draw is in [28, 42) →
        // n in [0.1614, 0.2265). demon_torch 0 pins column 2's red/blue.
        let mut p = LightParams::default();
        p.mouse_text_color = 255;
        p.demon_torch = 0.0;
        p.disco = [51, 102, 153];
        // (style, base RGB) — the C# switch verbatim; column 15 rides
        // TorchColor(23) and column 2 the demon blend, checked separately.
        let columns: [(i16, [f32; 3]); 13] = [
            (0, [0.9, 0.3, 0.1]),    // default (`:1154-1158`)
            (1, [0.7, 1.0, 0.5]),    // `:1081-1085`
            (3, [0.45, 0.75, 1.0]),  // `:1091-1095`
            (4, [1.15, 1.15, 0.5]),  // `:1096-1100`
            (5, [51.0 / 255.0, 102.0 / 255.0, 153.0 / 255.0]), // `:1101-1105`
            (6, [0.75, 1.2824999, 1.2]), // `:1106-1110` — the ULP pin
            (7, [0.95, 0.65, 1.3]),  // `:1111-1115`
            (8, [1.4, 0.85, 0.55]),  // `:1116-1120`
            (9, [0.25, 1.3, 0.8]),   // `:1121-1125`
            (10, [0.95, 0.4, 1.4]),  // `:1126-1130`
            (11, [1.4, 0.7, 0.5]),   // `:1131-1135`
            (12, [1.25, 0.6, 1.2]),  // `:1136-1140`
            (13, [0.75, 1.45, 0.9]), // `:1141-1145`
        ];
        for (style, base) in columns {
            let c = lit(&tile(215, style * 54, 0), 5, 5, &p);
            for i in 0..3 {
                let d = c[i] - base[i];
                // The flicker band [0.1614, 0.2265) widened to
                // [0.160, 0.228]: the base + n add rounds per channel
                // (large bases quantise coarser than the flicker's f32
                // steps). Verified over every base × draw 28..41.
                assert!(
                    (0.160..0.228).contains(&d),
                    "style {style} channel {i}: {c:?} vs {base:?} (flicker {d})"
                );
            }
        }
        // Column 14 (`:1146-1150`): [0.25, 0.65, 1.0].
        let c = lit(&tile(215, 14 * 54, 0), 5, 5, &p);
        for (i, b) in [0.25, 0.65, 1.0].iter().enumerate() {
            assert!((0.160..0.228).contains(&(c[i] - b)), "style 14 {c:?}");
        }
        // Column 2 (`:1086-1090`): demon blend at demon_torch 0 → [1, .3, .5].
        let c = lit(&tile(215, 2 * 54, 0), 5, 5, &p);
        for (i, b) in [1.0, 0.3, 0.5].iter().enumerate() {
            assert!((0.160..0.228).contains(&(c[i] - b)), "style 2 {c:?}");
        }
        // Column 15 (`:1151-1153`): TorchColor(23) — the shimmer provider
        // at mouseTextColor 255: num = 0.9 + 15/900 ≈ 0.91667, num2 clamps
        // to 1.0 → [0.825, 0.55, 1.1].
        let c = lit(&tile(215, 15 * 54, 0), 5, 5, &p);
        for (i, b) in [0.825, 0.55, 1.1].iter().enumerate() {
            assert!((0.160..0.228).contains(&(c[i] - b)), "style 15 {c:?}");
        }
        // The 1.2824999f ULP pin: the port's literal must BE the C#'s f32
        // (0x3fa428f5), not the rounded 1.2825 (0x3fa428f6).
        assert_eq!(1.2824999f32.to_bits(), 0x3fa428f5);
        // The lit gate (`:1075`): frameY >= 36 is the extinguished pair —
        // NO light, and no flicker draw either (the whole arm is gated).
        close(lit(&tile(215, 6 * 54, 36), 5, 5, &p), [0.0; 3]);
    }

    #[test]
    fn dw_1_5_dial_light_needs_zero_cooldown() {
        // DW-1.5 (`TileLightScanner.cs:378-393` via `misc_lights`): the dial
        // seeds only fire at cooldown 0; while one ticks the tile is dark.
        let p = LightParams::default();
        close(lit(&tile(356, 0, 0), 5, 5, &p), [0.45, 0.25, 0.0]);
        close(lit(&tile(663, 0, 0), 5, 5, &p), [0.0, 0.25, 0.45]);
        let mut p = LightParams::default();
        p.sundial_cooldown = 8;
        p.moondial_cooldown = 8;
        close(lit(&tile(356, 0, 0), 5, 5, &p), [0.0; 3]);
        close(lit(&tile(663, 0, 0), 5, 5, &p), [0.0; 3]);
    }

    /// W4-d66 re-census witness: sundial 84 frame 5 keeps the `num3 = 0.9f`
    /// products (`TileLightScanner.cs:3029-3034`) — folded 0.72/0.18 are one
    /// f32 ULP away. Frame 6 keeps `0.08f * 0.8f` (`:3035-3039`); frame 2 is
    /// the clamped mouseTextColor ramp (`:3015-3028`).
    #[test]
    fn sundial_frames_keep_the_f32_products() {
        let p = LightParams::default(); // mouse_text_color = 225
        let c = lit(&tile(84, 5 * 18, 0), 5, 5, &p);
        assert_eq!(c[0].to_bits(), 0.9f32.to_bits());
        assert_eq!(c[1].to_bits(), (0.9f32 * 0.8).to_bits());
        assert_ne!(c[1].to_bits(), 0.72f32.to_bits(), "folded 0.72 is 1 ULP off");
        assert_eq!(c[2].to_bits(), (0.9f32 * 0.2).to_bits());
        assert_ne!(c[2].to_bits(), 0.18f32.to_bits(), "folded 0.18 is 1 ULP off");
        let c = lit(&tile(84, 6 * 18, 0), 5, 5, &p);
        assert_eq!(c, [0.0, 0.08f32 * 0.8, 0.08]);
        // Frame 2: n = (270 - 225) / 400 = 0.1125; R = n*1.4, G = n*1.2, B = n/2.
        let c = lit(&tile(84, 2 * 18, 0), 5, 5, &p);
        let n = 45.0f32 / 400.0;
        assert_eq!(c, [n * 1.4, n * 1.2, n / 2.0]);
        // Any other frame column stays dark (no default arm, `:3009-3042`).
        close(lit(&tile(84, 0, 0), 5, 5, &p), [0.0; 3]);
    }

    /// W4-d66 re-census witness: campfire 215 frame 6 keeps `G = 1.2824999f`
    /// (`TileLightScanner.cs:1106-1110`) — one f32 ULP below 1.2825, and the
    /// flicker add keeps the gap for every possible `Next(28, 42)` draw.
    #[test]
    fn campfire_frame_6_green_keeps_the_ulp() {
        let p = LightParams::default();
        let c = lit(&tile(215, 6 * 54, 0), 5, 5, &p);
        // Replay the one draw the arm makes (`:1077`) to rebuild the flicker.
        let mut rng = FastRandom::new(p.rng_seed).with_modifier(5, 5);
        let n = rng.next_range(28, 42) as f32 * 0.005
            + (270.0 - p.mouse_text_color as f32) / 700.0;
        assert_eq!(c[1].to_bits(), (1.2824999f32 + n).to_bits());
        assert_ne!(c[1].to_bits(), (1.2825f32 + n).to_bits());
        assert_eq!(c[0].to_bits(), (0.75f32 + n).to_bits());
        assert_eq!(c[2].to_bits(), (1.2f32 + n).to_bits());
    }

    /// W4-d66 re-census witness: the painted-lamp arms keep `G = 128f / 255f`
    /// (`TileLightScanner.cs:1429` and the sibling lamp tables `:1761`, `:2074`,
    /// `:2380`, `:2822`) —
    /// 0.50196081, one f32 ULP above the folded 0.50196078.
    #[test]
    fn lamp_green_keeps_the_128_over_255_ulp() {
        let p = LightParams::default();
        for (kind, fy) in [(93u16, 48 * 54), (33, 47 * 22), (34, 54 * 54), (100, 48 * 36), (42, 54 * 36)] {
            let c = lit(&tile(kind, 0, fy as i16), 5, 5, &p);
            assert_eq!(
                c[1].to_bits(),
                (128.0f32 / 255.0).to_bits(),
                "kind {kind} frame row green"
            );
            assert_ne!(c[1].to_bits(), 0.50196078f32.to_bits());
        }
    }

    /// W4-d66 re-census witness: portal 209 uses the netMode-0 hue pair
    /// (`PortalHelper.cs:381-384`): hsl(0.12, 1, 0.5) = bytes (255, 184, 0)
    /// and hsl(0.52, 1, 0.6) = (51, 231, 255), each scaled by 0.65
    /// (`TileLightScanner.cs:432-447`). The byte quantisation is the point.
    #[test]
    fn portal_hues_are_the_single_player_pair() {
        let p = LightParams::default();
        let orange = [255.0f32 / 255.0 * 0.65, 184.0 / 255.0 * 0.65, 0.0];
        let cyan = [51.0f32 / 255.0 * 0.65, 231.0 / 255.0 * 0.65, 255.0 / 255.0 * 0.65];
        close(lit(&tile(209, 234, 0), 5, 5, &p), orange);
        close(lit(&tile(209, 252, 0), 5, 5, &p), orange);
        close(lit(&tile(209, 306, 0), 5, 5, &p), cyan);
        close(lit(&tile(209, 324, 0), 5, 5, &p), cyan);
        // Any other frame column is dark.
        close(lit(&tile(209, 0, 0), 5, 5, &p), [0.0; 3]);
        // Net game (`PortalHelper.cs:389-390`): hue rotates by slot and portal.
        let mut p = LightParams::default();
        p.net_mode = 1;
        p.my_player = 2;
        let mp = |portal: i32| {
            let v = hsl_to_rgb((0.5f32 + 2.0 * 0.16 + portal as f32 * 0.08) % 1.0, 1.0, 0.5);
            [v[0] * 0.65, v[1] * 0.65, v[2] * 0.65]
        };
        close(lit(&tile(209, 234, 0), 5, 5, &p), mp(0));
        close(lit(&tile(209, 306, 0), 5, 5, &p), mp(1));
    }

    /// W4-d66 re-census witness: rainbow brick 719 walks the 14-step wheel
    /// indexed by `(x + y + (int)(GlobalTimeWrappedHourly * 15f)) % 14`
    /// (`TileLightScanner.cs:778-861`).
    #[test]
    fn rainbow_brick_walks_the_14_step_wheel() {
        let mut p = LightParams::default();
        // x+y = 10, t = 0 → step 10 = (158, 255, 198).
        close(
            lit(&tile(719, 0, 0), 5, 5, &p),
            [158.0 / 255.0, 1.0, 198.0 / 255.0],
        );
        // t = 0.27 → (int)(0.27 * 15) = 4 → step (10 + 4) % 14 = 0 = (255, 171, 183).
        p.global_time = 0.27;
        close(
            lit(&tile(719, 0, 0), 5, 5, &p),
            [1.0, 171.0 / 255.0, 183.0 / 255.0],
        );
    }

    /// W4-d66 re-census witness: the disco-quarter arms (160 `:3119-3123`,
    /// 627/628/692 `:609-615`, 184 frameX 220 `:647-652`) all read
    /// `DiscoR/G/B / 255f * 0.25f` in that order.
    #[test]
    fn disco_quarter_arms_share_the_recipe() {
        let mut p = LightParams::default();
        p.disco = [255, 128, 0];
        let want = [
            255.0f32 / 255.0 * 0.25,
            128.0 / 255.0 * 0.25,
            0.0 / 255.0 * 0.25,
        ];
        close(lit(&tile(160, 0, 0), 5, 5, &p), want);
        close(lit(&tile(627, 0, 0), 5, 5, &p), want);
        close(lit(&tile(628, 0, 0), 5, 5, &p), want);
        close(lit(&tile(692, 0, 0), 5, 5, &p), want);
        close(lit(&tile(184, 220, 0), 5, 5, &p), want);
        // 184's other columns are the fixed gem hues, not disco (`:616-646`).
        close(lit(&tile(184, 110, 0), 5, 5, &p), [0.25, 0.1, 0.0]);
        close(lit(&tile(184, 0, 0), 5, 5, &p), [0.0; 3]);
    }

    /// W4-d66 re-census witness: the jellyfish cages (316/317/318,
    /// `TileLightScanner.cs:721-777`) index `jellyfishCageMode[type-316,
    /// (x-fx/18)/3 * ((y-fy/18)/3) % cageFrames]`; mode 2 is the bright arm.
    #[test]
    fn jellyfish_cages_follow_the_cage_mode() {
        let mut p = LightParams::default();
        // At (5, 5) with frame 0: (5/3) * (5/3) = 1 → cage index 1.
        close(lit(&tile(316, 0, 0), 5, 5, &p), [0.1, 0.2, 0.5]);
        close(lit(&tile(317, 0, 0), 5, 5, &p), [0.05, 0.45, 0.1]);
        close(lit(&tile(318, 0, 0), 5, 5, &p), [0.4, 0.1, 0.25]);
        p.cage_mode[0][1] = 2;
        p.cage_mode[1][1] = 2;
        p.cage_mode[2][1] = 2;
        close(lit(&tile(316, 0, 0), 5, 5, &p), [0.2, 0.3, 0.8]);
        close(lit(&tile(317, 0, 0), 5, 5, &p), [0.2, 0.7, 0.3]);
        close(lit(&tile(318, 0, 0), 5, 5, &p), [0.7, 0.2, 0.5]);
        // A different cage index stays in mode 0.
        p.cage_mode[0][1] = 0;
        close(lit(&tile(316, 0, 0), 5, 5, &p), [0.1, 0.2, 0.5]);
    }

    /// W4-d66 re-census witness: gem torch 171 reads the PARENT tile's packed
    /// frameY bits (`TileLightScanner.cs:2517-2575`): frameX < 10 steps back
    /// to (x - frameX, y - frameY); the colour is halved after the switch.
    #[test]
    fn gem_torch_reads_the_parent_frame_bits() {
        let p = LightParams::default();
        let mut w = World::new("t".into(), 64, 64);
        // Offset arm: the torch part at (5, 5) with frame (4, 2) reads (1, 3).
        let parent = w.index(1, 3);
        w.tiles[parent].frame_y = 5 << 10; // bits 5 = amber (0.125, 0.125, 0)
        let mut t = tile(171, 4, 2);
        let mut c = [0.0f32; 3];
        let mut rng = FastRandom::new(p.rng_seed).with_modifier(5, 5);
        apply_tile_light(&w, &t, 5, 5, &mut rng, &p, &mut c);
        close(c, [0.0625, 0.0625, 0.0]);
        // frameX >= 10 reads the tile's own position (`:2518-2523` else arm).
        t = tile(171, 18, 0);
        let i = w.index(5, 5);
        w.tiles[i].frame_y = 2 << 10; // bits 2 = red (0.2, 0, 0)
        let mut c = [0.0f32; 3];
        apply_tile_light(&w, &t, 5, 5, &mut rng, &p, &mut c);
        close(c, [0.1, 0.0, 0.0]);
        // Bits 0 (no gem) is dark (`:2568-2570` default).
        w.tiles[i].frame_y = 0;
        let mut c = [0.0f32; 3];
        apply_tile_light(&w, &t, 5, 5, &mut rng, &p, &mut c);
        close(c, [0.0; 3]);
    }

    /// W4-d66 re-census witness: the 350 cosine pulse
    /// (`TileLightScanner.cs:2968-2973`) only fires while
    /// `(int)(num9 / 6.283) % 3 == 1`; elsewhere the phase is 0 and
    /// `0 - cos(0)*0.1 + 0.1` collapses to exactly 0.
    #[test]
    fn cosine_pulse_350_gates_on_the_third() {
        let mut p = LightParams::default();
        // t = 0: num9 = 0, index 0 → dark.
        close(lit(&tile(350, 0, 0), 5, 5, &p), [0.0; 3]);
        // t = 100: num9 = 8, 8/6.283 = 1.27 → index 1 → 0.1 - cos(8)*0.1.
        p.time_for_visuals = 100.0;
        let v = (0.0f64 - (8.0f64).cos() * 0.1 + 0.1) as f32;
        let c = lit(&tile(350, 0, 0), 5, 5, &p);
        assert_eq!(c, [v, v, v]);
        assert!((c[0] - 0.11455).abs() < 1e-6, "pulse {c:?}");
        // t = 250: num9 = 20, index 3 % 3 = 0 → dark again.
        p.time_for_visuals = 250.0;
        close(lit(&tile(350, 0, 0), 5, 5, &p), [0.0; 3]);
    }

    /// W4-d66 re-census witness: geyser 125 writes `lightColor.Y/Z` DIRECTLY
    /// (`TileLightScanner.cs:3065-3070`: `G = (lightColor.Y = 0.3f * num)`),
    /// so a brighter pre-existing accumulator channel is LOWERED to the
    /// geyser value — unlike every max-merge arm.
    #[test]
    fn geyser_125_writes_the_accumulator_directly() {
        let p = LightParams::default();
        let w = World::new("t".into(), 64, 64);
        // Probe the draw on a SEPARATE stream copy — the scanner makes its own.
        let mut probe = FastRandom::new(p.rng_seed).with_modifier(5, 5);
        let n = probe.next_range(28, 42) as f32 * 0.01
            + (270.0 - p.mouse_text_color as f32) / 800.0;
        let mut rng = FastRandom::new(p.rng_seed).with_modifier(5, 5);
        let mut c = [0.9f32; 3];
        apply_tile_light(&w, &tile(125, 0, 0), 5, 5, &mut rng, &p, &mut c);
        // R keeps the pre-seed (the arm never touches it); G/Z are overwritten.
        assert_eq!(c[0], 0.9);
        assert_eq!(c[1].to_bits(), (0.3f32 * n).to_bits());
        assert_eq!(c[2].to_bits(), (0.6f32 * n).to_bits());
        assert!(c[1] < 0.9 && c[2] < 0.9, "direct write must lower: {c:?}");
    }

    /// W4-d66 re-census witness: 238 raises X/Z to 0.5 and 235 raises X/Y to
    /// 0.6 with per-channel `<` guards (`TileLightScanner.cs:1011-1030`) —
    /// they never lower a brighter channel. (235 itself is dead in vanilla,
    /// pinned by `gemspark_blocks_pass_the_lighted_gate`; this pins 238.)
    #[test]
    fn tile_238_raises_only_the_dark_channels() {
        let p = LightParams::default();
        let w = World::new("t".into(), 64, 64);
        let mut rng = FastRandom::new(p.rng_seed).with_modifier(5, 5);
        let mut c = [0.0f32, 0.7, 0.0];
        apply_tile_light(&w, &tile(238, 0, 0), 5, 5, &mut rng, &p, &mut c);
        assert_eq!(c, [0.5, 0.7, 0.5]);
        let mut c = [0.8f32, 0.2, 0.2];
        apply_tile_light(&w, &tile(238, 0, 0), 5, 5, &mut rng, &p, &mut c);
        assert_eq!(c, [0.8, 0.2, 0.5], "brighter X must survive");
    }

    /// W4-d66 re-census witness: the shimmer-torch fixture 658 scales
    /// `TorchColor(23)` by the frameY/54 row (`TileLightScanner.cs:354-376`:
    /// default ×0.2, row 1 ×0.3, row 2 ×0.1) and an invisible (Echo) block
    /// does not emit at all (`:355`).
    #[test]
    fn fixture_658_scales_the_shimmer_torch_by_row() {
        let p = LightParams::default(); // mouse_text_color = 225
        let base = torch_color(23, &p);
        for (fy, k) in [(0i16, 0.2f32), (54, 0.3), (108, 0.1)] {
            let c = lit(&tile(658, 0, fy), 5, 5, &p);
            close(c, [base[0] * k, base[1] * k, base[2] * k]);
        }
        // Echo-coated: dark (`!tile.invisibleBlock()` gate).
        let mut w = World::new("t".into(), 64, 64);
        w.set_invisible_block(5, 5, true);
        let mut c = [0.0f32; 3];
        let mut rng = FastRandom::new(p.rng_seed).with_modifier(5, 5);
        apply_tile_light(&w, &tile(658, 0, 0), 5, 5, &mut rng, &p, &mut c);
        assert_eq!(c, [0.0; 3]);
    }

    /// A5 C0146: C# reads `tile.invisibleBlock()` only inside `case 658`
    /// (`TileLightScanner.cs:355`). `World::invisible_block` is a sparse
    /// `World.extras` HashMap probe, so `apply_tile_light` must NOT probe it
    /// for every self-lit tile — only the 658 arm may. Functional output is
    /// identical (the bit is only consulted for 658), so this is a source pin.
    #[test]
    fn a5_c0146_invisible_probe_is_lazy_and_only_in_case_658() {
        let src = include_str!("scanner.rs");
        // Drop line comments so prose mentioning names cannot trip the scan.
        let code: String = src
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        let apply_start = code
            .find("pub fn apply_tile_light(")
            .expect("apply_tile_light definition");
        let torch_start = code
            .find("fn torch_lights(")
            .expect("torch_lights definition");
        let cage_start = code.find("fn cage_lights(").expect("cage_lights definition");
        let apply_body = &code[apply_start..torch_start];
        assert!(
            !apply_body.contains("invisible_block"),
            "apply_tile_light probes invisible_block for every lit tile (A5 C0146)"
        );
        let torch_body = &code[torch_start..cage_start];
        assert_eq!(
            torch_body.matches("invisible_block").count(),
            1,
            "only the 658 arm may read invisible_block"
        );
        let arm658 = torch_body.find("658 =>").expect("658 arm");
        let arm660 = torch_body.find("660 =>").expect("660 arm");
        assert!(
            torch_body[arm658..arm660].contains("invisible_block"),
            "the 658 arm must still honor tile.invisibleBlock()"
        );
    }

    /// W4-d66 re-census witness: the glowing-mushroom family's paint gates —
    /// 519 only at frameY 90 (`TileLightScanner.cs:2921-2937`), the 70-family
    /// skips 349 below frameX 36 (`:2938-2961`), painted tiles defer to the paint
    /// colour (`flag`), and 739 ALWAYS sets the flag (`:2962-2967`).
    #[test]
    fn mushroom_paint_gates_follow_the_csharp_arms() {
        let p = LightParams::default();
        let n_lo = 0.2f32; // the flicker term is positive; bounds-check below
        let c = lit(&tile(519, 0, 90), 5, 5, &p);
        assert!(c[0] == 0.1 && c[1] > n_lo && c[2] > 0.7, "519 lit {c:?}");
        close(lit(&tile(519, 0, 0), 5, 5, &p), [0.0; 3]);
        // 349 below frameX 36 is dark; at/above it glows like the family.
        close(lit(&tile(349, 0, 0), 5, 5, &p), [0.0; 3]);
        let c = lit(&tile(349, 36, 0), 5, 5, &p);
        assert!(c[0] == 0.0 && c[2] == 1.0, "349 fx>=36 {c:?}");
        // Painted family tile: the paint colour replaces the frame colour.
        let mut painted = tile(70, 0, 0);
        painted.set_paint(1);
        close(lit(&painted, 5, 5, &p), [1.0, 0.0, 0.0]);
        // 739: unpainted keeps its base, painted takes the paint colour.
        close(lit(&tile(739, 0, 0), 5, 5, &p), [0.35, 0.63, 0.7]);
        let mut painted = tile(739, 0, 0);
        painted.set_paint(1);
        close(lit(&painted, 5, 5, &p), [1.0, 0.0, 0.0]);
    }

    /// W4-d66 re-census witness (residual 10): `WorldGen.SolidTile3(i, j)`
    /// refuses the 1-tile world border via `InWorld(i, j, 1)`
    /// (`WorldGen.cs:71228`, `:9640-9647`) BEFORE reading the tile. The 718
    /// night-glow gate (`TileLightScanner.cs:862-869`) therefore treats a solid
    /// border tile above it as NOT solid — the old port read the border tile
    /// and muted the glow.
    #[test]
    fn solid_tile3_refuses_the_world_border() {
        let mut p = LightParams::default();
        p.day_time = false;
        let mut w = World::new("t".into(), 8, 8);
        // 718 at (1, 1); the tile above it (1, 0) is solid but ON the border.
        let i = w.index(1, 1);
        w.tiles[i].kind = 718;
        w.tiles[i].flags |= FLAG_ACTIVE;
        let above = w.index(1, 0);
        w.tiles[above].kind = 1; // stone: TILE_SOLID, not SOLID_TOP
        w.tiles[above].flags |= FLAG_ACTIVE;
        let mut c = [0.0f32; 3];
        let mut rng = FastRandom::new(p.rng_seed).with_modifier(1, 1);
        apply_tile_light(&w, &w.tiles[i], 1, 1, &mut rng, &p, &mut c);
        assert!(c[0] > 0.3, "border solid must not mute the glow: {c:?}");
        // Interior control: a solid tile above an interior 718 mutes it.
        let i = w.index(3, 3);
        w.tiles[i].kind = 718;
        w.tiles[i].flags |= FLAG_ACTIVE;
        let above = w.index(3, 2);
        w.tiles[above].kind = 1;
        w.tiles[above].flags |= FLAG_ACTIVE;
        let mut c = [0.0f32; 3];
        apply_tile_light(&w, &w.tiles[i], 3, 3, &mut rng, &p, &mut c);
        assert_eq!(c, [0.0; 3], "interior solid keeps the glow muted");
        // Daytime keeps it dark regardless (`!Main.dayTime`).
        p.day_time = true;
        let mut c = [0.0f32; 3];
        apply_tile_light(&w, &w.tiles[w.index(1, 1)], 1, 1, &mut rng, &p, &mut c);
        assert_eq!(c, [0.0; 3]);

    }

    /// W4-g84: the Plantera bulb's pink glow floor
    /// (`TileLightScanner.cs:1011-1020`): case 238 writes the ACCUMULATED
    /// colour directly — R and B are floored at 0.5, G is untouched (the
    /// magenta cast). A dark cell gains the floor; an already-brighter
    /// channel keeps its value; the green channel never moves.
    #[test]
    fn w4_g84_plantera_bulb_pink_glow_floor() {
        let p = LightParams::default();
        let w = World::new("t".into(), 64, 64);
        let mut rng = FastRandom::new(p.rng_seed).with_modifier(5, 5);
        // Dark accumulator: R/B lift to 0.5, G stays 0.
        let mut c = [0.0f32; 3];
        apply_tile_light(&w, &tile(238, 0, 0), 5, 5, &mut rng, &p, &mut c);
        close(c, [0.5, 0.0, 0.5]);
        // Brighter R keeps its value; dim B lifts; G untouched.
        let mut c = [0.8f32, 0.2, 0.1];
        apply_tile_light(&w, &tile(238, 18, 18), 5, 5, &mut rng, &p, &mut c);
        close(c, [0.8, 0.2, 0.5]);
        // The floor is per-cell and frame-independent (no fx/fy gate).
        let mut c = [0.49f32, 0.9, 0.49];
        apply_tile_light(&w, &tile(238, 0, 18), 5, 5, &mut rng, &p, &mut c);
        close(c, [0.5, 0.9, 0.5]);
    }

    /// W4-g85 glow-pulse witnesses (WRITTEN NOT RUN, code-only): the orb
    /// family's `26 | 31 | 695 | 696` arm (`TileLightScanner.cs:2985-3003`)
    /// — the break stage is `frameX >= 36` for 31/696 and `frameX >= 54` for
    /// 26/695 (`:2989`); it flips the purple orb glow to the orange
    /// crimson-heart glow, each with ONE `Next(-5, 6) * 0.0025f` per-tile
    /// jitter draw. The stage/dust counterparts live in `tr-app
    /// render/orb_draw.rs` (the census doc `docs/research/W4-g85-orb-draw.md`).
    #[test]
    fn w4_g85_orb_glow_stage_flip_matches_the_jitter_recipe() {
        let p = LightParams::default();
        // The exact per-tile stream the scanner builds (lit()'s shape).
        let jitter = |x: i32, y: i32| {
            let mut r = FastRandom::new(p.rng_seed).with_modifier(x, y);
            r.next_range(-5, 6) as f32 * 0.0025
        };
        // Orb stage (31/696 fx < 36; 26/695 fx < 54): purple
        // (0.31+n, 0.1, 0.44+2n), :2998-3001.
        for &(kind, fx) in &[(31u16, 0i16), (31, 18), (696, 0), (696, 18)] {
            let n = jitter(5, 5);
            close(lit(&tile(kind, fx, 0), 5, 5, &p), [0.31 + n, 0.1, 0.44 + n * 2.0]);
        }
        // 26/695 keep the orb stage at fx 36..53 (threshold 54, :2989).
        for &(kind, fx) in &[
            (26u16, 0i16), (26, 36), (26, 53), (695, 0), (695, 36), (695, 53),
        ] {
            let n = jitter(5, 5);
            close(lit(&tile(kind, fx, 0), 5, 5, &p), [0.31 + n, 0.1, 0.44 + n * 2.0]);
        }
        // Heart stage (31/696 fx >= 36; 26/695 fx >= 54): orange
        // (0.5+2n, 0.2+n, 0.1), :2991-2994.
        for &(kind, fx) in &[(31u16, 36i16), (31, 54), (696, 36), (696, 54)] {
            let n = jitter(5, 5);
            close(lit(&tile(kind, fx, 0), 5, 5, &p), [0.5 + n * 2.0, 0.2 + n, 0.1]);
        }
        for &(kind, fx) in &[(26u16, 54i16), (26, 72), (695, 54), (695, 72)] {
            let n = jitter(5, 5);
            close(lit(&tile(kind, fx, 0), 5, 5, &p), [0.5 + n * 2.0, 0.2 + n, 0.1]);
        }
    }

    /// W4-g85: the jitter is PER-TILE (the `WithModifier(x, y)` re-seed) —
    /// each orb cell's glow equals the recipe at ITS OWN seed, and the
    /// band is exactly ±5·0.0025 around the base (one draw, `:2991/:2998`).
    #[test]
    fn w4_g85_orb_glow_jitter_is_per_tile_and_bounded() {
        let p = LightParams::default();
        let recipe = |x: i32, y: i32| {
            let mut r = FastRandom::new(p.rng_seed).with_modifier(x, y);
            let n = r.next_range(-5, 6) as f32 * 0.0025;
            (n, [0.31 + n, 0.1, 0.44 + n * 2.0])
        };
        let a = lit(&tile(31, 0, 0), 5, 5, &p);
        let b = lit(&tile(31, 0, 0), 9, 12, &p);
        let (na, want_a) = recipe(5, 5);
        let (nb, want_b) = recipe(9, 12);
        close(a, want_a);
        close(b, want_b);
        // The WithModifier re-seed makes the pulse per-tile: distinct
        // jitter draws give distinct glows (an 11-value draw can collide
        // by chance, so the inequality is asserted only when it must hold).
        if na != nb {
            assert_ne!(a, b, "distinct jitter draws must give distinct glows");
        }
        for c in [a, b] {
            // n ∈ [-0.0125, 0.0125] → R ∈ [0.2975, 0.3225], B ∈ [0.415, 0.465].
            assert!((0.2975..=0.3225).contains(&c[0]), "R band {c:?}");
            assert_eq!(c[1], 0.1, "G is constant on the orb stage");
            assert!((0.415..=0.465).contains(&c[2]), "B band {c:?}");
        }
        // The heart stage's constant channel is B = 0.1 (:2994).
        let h = lit(&tile(31, 36, 0), 5, 5, &p);
        assert_eq!(h[2], 0.1);
        assert!((0.475..=0.525).contains(&h[0]), "heart R band {h:?}");
    }
    /// W4-g34 cage-light witness (WRITTEN NOT RUN — code-only mode): the
    /// jellyfish cages' light follows `Main.jellyfishCageMode`
    /// (`TileLightScanner.cs:721-777`) — mode 2 is the bright phase, every
    /// other mode the dim one. The frame index is
    /// `(x - frameX/18)/3 * ((y - frameY/18)/3) % cageFrames`; at the origin
    /// cell (0,0) of a style-0 cage that is slot 0 of row `kind - 316`.
    #[test]
    fn jellyfish_cage_light_follows_the_mode_byte() {
        let mut p = LightParams::default();
        // Mode 0 (the fresh allocation): the dim colours, one per bowl kind.
        close(lit(&tile(316, 0, 0), 0, 0, &p), [0.1, 0.2, 0.5]);
        close(lit(&tile(317, 0, 0), 0, 0, &p), [0.05, 0.45, 0.1]);
        close(lit(&tile(318, 0, 0), 0, 0, &p), [0.4, 0.1, 0.25]);
        // Mode 2 on slot 0 of each row: the bright colours.
        p.cage_mode[0][0] = 2;
        p.cage_mode[1][0] = 2;
        p.cage_mode[2][0] = 2;
        close(lit(&tile(316, 0, 0), 0, 0, &p), [0.2, 0.3, 0.8]);
        close(lit(&tile(317, 0, 0), 0, 0, &p), [0.2, 0.7, 0.3]);
        close(lit(&tile(318, 0, 0), 0, 0, &p), [0.7, 0.2, 0.5]);
        // Mode 1 / 3 are NOT the bright phase — they stay dim.
        p.cage_mode[0][0] = 1;
        close(lit(&tile(316, 0, 0), 0, 0, &p), [0.1, 0.2, 0.5]);
        p.cage_mode[0][0] = 3;
        close(lit(&tile(316, 0, 0), 0, 0, &p), [0.1, 0.2, 0.5]);
    }

    /// W4-g34 cage-light witness (WRITTEN NOT RUN): the mode slot is read at
    /// the cage's ORIGIN-derived index, not the drawn cell — a non-origin
    /// cell of the same cage reads the same slot (`TileLightScanner.cs:725-730`).
    #[test]
    fn jellyfish_cage_mode_slot_is_origin_derived() {
        let mut p = LightParams::default();
        p.cage_mode[0][0] = 2;
        // Cell (1,1) of the origin-(0,0) cage: frameX/frameY 18, so
        // num18 = 1-1 = 0, num19 = 1-1 = 0 → slot 0 (bright).
        close(lit(&tile(316, 18, 18), 1, 1, &p), [0.2, 0.3, 0.8]);
        // Slot 1 needs num18/3 * num19/3 == 1: origin (3,3) read at cell (6,6)
        // has frameX/frameY 54 → num18 = 6-3 = 3, num19 = 6-3 = 3 → 1. Mode 2
        // on slot 1 brightens only that cage; slot 0 stays dim.
        p.cage_mode[0][0] = 0;
        p.cage_mode[0][1] = 2;
        close(lit(&tile(316, 54, 54), 6, 6, &p), [0.2, 0.3, 0.8]);
        close(lit(&tile(316, 0, 0), 0, 0, &p), [0.1, 0.2, 0.5]);
    }
}

