//! `Terraria.Graphics.Light.TileLightScanner` — the per-tile seed light.
//!
//! The original seeds each visible tile with `GetTileLight`
//! (`TileLightScanner.cs:89`), which combines surface sunlight, the underworld glow,
//! glowing walls, self-lit tile types and liquids. The self-lit dispatch lives in
//! [`scanner`]; the colour tables and the per-tile `FastRandom` live in [`palette`].
//!
//! All 147 `ApplyTileLight` cases live in [`scanner`] (W4-d66 census); the
//! generated `tiledata::EMISSIVE` table only feeds the debug emissive-camera
//! heuristic, not the light seeds.

mod palette;
mod scanner;

pub use palette::{
    hsl_to_rgb, paint_color, paint_color_bytes, shimmer_base_color, torch_color, FastRandom,
    CAGE_FRAMES, TORCH_LIGHT,
};
pub use scanner::apply_tile_light;

use crate::lighting::LightParams;
use crate::tile::*;
use crate::unified_random::UnifiedRandom;
use crate::world::World;

/// `TileLightScanner.ApplyWallLight` (`TileLightScanner.cs:167`) — glowing walls
/// (crystal, gem, living fire...). `wall_paint` is the sparse
/// `Tile.wallColor()` stand-in (`World::wall_paint`); a painted glowing wall
/// takes the paint colour at the /765 scaling of `TileLightScanner.cs:323-329`.
pub fn apply_wall_light(
    tile: &Tile,
    wall_paint: u8,
    inv: InvisibleBits,
    rng: &mut FastRandom,
    p: &LightParams,
    c: &mut [f32; 3],
) {
    let blocked = light_blocked(tile, inv.block, p.draw_invisible_walls, p.day_time);
    let mut l = [0.0f32; 3];
    // The C# `flag` (`TileLightScanner.cs:172`): only walls 357 (`:181`) and
    // 175 (`:217`, painted arm) ever set it — every other glowing wall keeps
    // its own colour even when painted (W4-d66).
    let mut flag = false;
    match tile.wall {
        357 if !blocked => {
            l = [0.15, 0.27, 0.3];
            flag = true;
        }
        // The 0.089999996f / 0.052500002f literals are distinct f32 values
        // from 0.09 / 0.0525 (`TileLightScanner.cs:189/195-196`, W4-d66).
        182 if !blocked => l = [0.24, 0.12, 0.089999996],
        33 if !blocked => l = [0.089999996, 0.052500002, 0.24],
        174 if !blocked => l = [0.2975, 0.0, 0.0],
        175 if !blocked => {
            // `TileLightScanner.cs:206-219`: unpainted takes the blue base,
            // painted defers to the /765 override below.
            if wall_paint == 0 {
                l = [0.075, 0.15, 0.4];
            } else {
                flag = true;
            }
        }
        176 if !blocked => l = [0.1, 0.1, 0.1],
        137 if !blocked => {
            // `0.4 + (270 - mouseTextColor) / 1500 + random * 0.0005`
            let n = 0.4
                + (270.0 - p.mouse_text_color as f32) / 1500.0
                + rng.next_range(0, 50) as f32 * 0.0005;
            l = [n, 0.5 * n, 0.1 * n];
        }
        44 if !blocked => {
            l = [
                p.disco[0] as f32 / 255.0 * 0.15,
                p.disco[1] as f32 / 255.0 * 0.15,
                p.disco[2] as f32 / 255.0 * 0.15,
            ]
        }
        154 => l = [0.6, 0.0, 0.6],
        166 => l = [0.6, 0.6, 0.0],
        165 => l = [0.0, 0.0, 0.6],
        156 => l = [0.0, 0.6, 0.0],
        164 => l = [0.6, 0.0, 0.0],
        155 => l = [0.6, 0.6, 0.6],
        153 => l = [0.6, 0.3, 0.0],
        341 if !blocked => l = [0.25, 0.1, 0.0],
        343 if !blocked => l = [0.0, 0.25, 0.0],
        344 if !blocked => l = [0.0, 0.16, 0.34],
        342 if !blocked => l = [0.3, 0.0, 0.17],
        345 if !blocked => l = [0.3, 0.0, 0.35],
        346 if !blocked => {
            l = [
                p.disco[0] as f32 / 255.0 * 0.25,
                p.disco[1] as f32 / 255.0 * 0.25,
                p.disco[2] as f32 / 255.0 * 0.25,
            ]
        }
        _ => {}
    }
    // `TileLightScanner.cs:323-329`: `if (flag && tile.wallColor() != 0)` —
    // ONLY the flag arms (357/175) take the paint colour, at the /765 scaling
    // (3x dimmer than the painted-tile override). W4-d66: the previous
    // `l != 0` proxy painted every glowing wall, which the C# never does.
    if flag && wall_paint != 0 {
        let pc = crate::tile_light::paint_color(wall_paint);
        l = [pc[0] / 3.0, pc[1] / 3.0, pc[2] / 3.0];
    }
    for i in 0..3 {
        if c[i] < l[i] {
            c[i] = l[i];
        }
    }
}

/// The Echo-coating bits the light pass consumes (`Tile.invisibleBlock()` /
/// `Tile.invisibleWall()`, `Tile.cs:528/545`). Vanilla reads them off the tile
/// headers; the port stores them sparsely in `World.extras`, so the per-tile
/// scan threads them down as one value.
#[derive(Clone, Copy, Default)]
pub struct InvisibleBits {
    pub block: bool,
    pub wall: bool,
}

/// `TileLightScanner.LightIsBlocked` (`TileLightScanner.cs:154-165`): a
/// light-blocking tile blocks, except an `invisibleBlock` one — that blocks
/// only while invisible blocks are being shown (`DrawInvisibleWalls`); hidden,
/// light passes through it like air.
///
/// `Main.tileBlockLight` is live, not just the generated table: `UpdateTime`
/// toggles `tileBlockLight[718]` (StarCloud) every tick — `false` by day,
/// `true` by night (`Main.cs:66996-67003`, A06-0044). The generator's
/// `TILE_BLOCK_LIGHT` snapshot picks up the `= true` branch, so 718 is set
/// there; the day branch must override it back to clear (A05-0102).
pub fn light_blocked(
    tile: &Tile,
    invisible_block: bool,
    draw_invisible: bool,
    day_time: bool,
) -> bool {
    let blocks = if tile.kind == 718 {
        !day_time
    } else {
        crate::tiledata::TILE_BLOCK_LIGHT.has(tile.kind)
    };
    tile.active() && blocks && (!invisible_block || draw_invisible)
}

/// Effective `Main.tileNoSunLight[kind]` after the static init
/// (`Main.cs:8673-8697`). The generated `TILE_NO_SUN_LIGHT` carries the full
/// final set: the explicit assignment lines plus the sweep
/// `for (l = 0; l < TileID.Count; l++) if (Main.tileSolid[l]) Main.tileNoSunLight[l] = true;`
/// (`:8673-8681`) minus the post-sweep clears at `:8682-8697`. That sweep lives
/// in `Initialize_TileAndNPCData2`, which is called AFTER
/// `Initialize_TileAndNPCData1` (`Main.cs:6894-6895`), so it sees the *final*
/// `tileSolid` table — every solid kind is no-sun except the post-sweep clears
/// (the `SUN_TRANSPARENT_SOLID` list below). The `tileNoSunLight[427] = false`
/// / `[435..439] = false` lines at `:10270,10272-10280` run in
/// `Initialize_TileAndNPCData1`, i.e. BEFORE the sweep, and are therefore
/// overwritten. `ApplySurfaceLight`/`ApplyHellLight`/`UpdateLightToSkyColor`
/// all read this array (`TileLightScanner.cs:3170, :3190, :3267, :3273`;
/// `LegacyLighting.cs:457`), so they use this predicate (identical to the
/// generated table).
pub fn tile_no_sun_light(kind: u16) -> bool {
    /// `Main.tileNoSunLight[...] = false` at `Main.cs:8682-8697`, applied after
    /// the solid sweep: solid kinds that still transmit direct sun light.
    const SUN_TRANSPARENT_SOLID: &[u16] = &[
        546, 379, 54, 328, 459, 19, 189, 196, 48, 232, 460, 541, 388, 748, 750,
    ];
    if SUN_TRANSPARENT_SOLID.contains(&kind) {
        return false;
    }
    crate::tiledata::TILE_NO_SUN_LIGHT.has(kind) || crate::tiledata::TILE_SOLID.has(kind)
}

/// `TileLightScanner.ApplySurfaceLight` (`TileLightScanner.cs:3152`) — daylight
/// through walls and gem walls. `inv` carries the tile's Echo bits.
///
/// The C# shimmer boost draws `Main.rand.NextFloat()` — the *global* `UnifiedRandom`
/// (`TileLightScanner.cs:3181-3188`: gate `:3181`, lazy `new UnifiedRandom()`
/// `:3183-3185`, formula `:3187`) — not the per-tile `FastRandom` that
/// `ApplyWallLight`/`ApplyTileLight` share. Vanilla scans with `FastParallel.For`
/// over that one unsynchronised global stream (`TileLightScanner.cs:22-43`), so the
/// exact per-cell sequence is a data race no deterministic port can replay. The port
/// therefore derives a stable per-tile [`UnifiedRandom`] (same Knuth algorithm and
/// `NextFloat` mapping) from the scanner seed for this one draw, and deliberately
/// does NOT advance the per-tile `FastRandom`: `ApplySurfaceLight` has no FastRandom
/// parameter in C#, so the wall/tile draws that follow must keep vanilla's position.
///
/// a17-tlm-01-4 (cross-file, still open): a true shared `Main.rand` stand-in needs a
/// `UnifiedRandom` carried by `LightParams` (`lighting/params.rs`) or a new
/// `&mut UnifiedRandom` argument on `scanner::apply_tile_light`
/// (`tile_light/scanner.rs`) plus its callers — both outside this drain pass — so
/// the derived per-tile stream stays. Two facts make that acceptable: the seeding
/// pass runs row-parallel on Rayon (`lighting/mod.rs:506-523`), so one shared
/// stream would be racy and nondeterministic, and the C# stream is lazily
/// tick-seeded (`new UnifiedRandom()` -> `Environment.TickCount`,
/// `UnifiedRandom.cs:18-21`), i.e. vanilla's per-cell values cannot be replayed
/// even single-threaded. Only the formula, distribution and channel placement are
/// pinned.
pub fn apply_surface_light(
    world: &World,
    tile: &Tile,
    x: i32,
    y: i32,
    rng: &mut FastRandom,
    p: &LightParams,
    inv: InvisibleBits,
    c: &mut [f32; 3],
) {
    let mut l = [0.0f32; 3];
    let avg = (p.sky[0] + p.sky[1] + p.sky[2]) / 3.0;
    // `TileLightScanner.cs:3163/3170`: the wall gate also accepts a hidden
    // invisibleWall, and the sun exemption also covers a hidden invisibleBlock.
    let wall_light =
        wall_is_light(tile.wall) || (inv.wall && !p.draw_invisible_walls);
    let hidden_block = inv.block && !p.draw_invisible_walls;

    if tile.active() && crate::tiledata::SET_ALLOW_LIGHT_IN_WATER.has(tile.kind) {
        if c[0] < avg && wall_light {
            l = p.sky;
        }
    } else if (!tile.active()
        || !tile_no_sun_light(tile.kind)
        || ((tile.slope() != 0 || tile.half_brick() || hidden_block)
            && world.tile(x, y - 1).map_or(true, |t| t.liquid == 0)
            && world.tile(x, y + 1).map_or(true, |t| t.liquid == 0)
            && world.tile(x - 1, y).map_or(true, |t| t.liquid == 0)
            && world.tile(x + 1, y).map_or(true, |t| t.liquid == 0)))
        && c[0] < avg
        && wall_light
    {
        if tile.liquid < 200 {
            if !tile.half_brick() || world.tile(x, y - 1).map_or(true, |t| t.liquid < 200) {
                l = p.sky;
            }
        } else if p.shimmer_alpha > 0.0 {
            // `Main.liquidAlpha[13]` — shimmer brightens the blue channel with
            // `Main.rand.NextFloat()` (`TileLightScanner.cs:3187`). Draw it
            // from a dedicated per-tile `UnifiedRandom` (the C# algorithm) instead
            // of the shared per-tile `FastRandom`, whose next draw belongs to the
            // wall/tile passes: `ApplySurfaceLight` takes no FastRandom in C#.
            let mut main_rand = UnifiedRandom::new(rng.seed as i32);
            l[2] = p.sky[2] * 0.175 * (1.0 + main_rand.next_float() * 0.13) * p.shimmer_alpha;
        }
    }

    if (!tile.active() || tile.half_brick() || !tile_no_sun_light(tile.kind))
        && ((88..=93).contains(&tile.wall) || tile.wall == 241)
        && tile.liquid < 255
    {
        let mut gem = p.sky;
        let which = if tile.wall == 241 {
            6
        } else {
            tile.wall as i32 - 88
        };
        match which {
            0 => gem = [gem[0] * 0.9, gem[1] * 0.15, gem[2] * 0.9],
            1 => gem = [gem[0] * 0.9, gem[1] * 0.9, gem[2] * 0.15],
            2 => gem = [gem[0] * 0.15, gem[1] * 0.15, gem[2] * 0.9],
            3 => gem = [gem[0] * 0.15, gem[1] * 0.9, gem[2] * 0.15],
            4 => gem = [gem[0] * 0.9, gem[1] * 0.15, gem[2] * 0.15],
            5 => {
                let n = 0.2;
                let m = 0.7 - n;
                gem = [
                    gem[0] * (m + p.disco[0] as f32 / 255.0 * n),
                    gem[1] * (m + p.disco[1] as f32 / 255.0 * n),
                    gem[2] * (m + p.disco[2] as f32 / 255.0 * n),
                ];
            }
            6 => gem = [gem[0] * 0.9, gem[1] * 0.5, 0.0],
            _ => {}
        }
        l = gem;
    }

    // `float num11 = 1f - Main.shimmerDarken`.
    let dark = 1.0 - p.shimmer_darken;
    for v in l.iter_mut() {
        *v *= dark;
    }
    for i in 0..3 {
        if c[i] < l[i] {
            c[i] = l[i];
        }
    }
}

/// `TileLightScanner.ApplyHellLight` (`TileLightScanner.cs:3261`): the wall
/// gate accepts a hidden invisibleWall (`:3267`); unlike the surface pass there
/// is no invisibleBlock transmit exemption here.
pub fn apply_hell_light(
    world: &World,
    tile: &Tile,
    x: i32,
    y: i32,
    p: &LightParams,
    inv: InvisibleBits,
    c: &mut [f32; 3],
) {
    let glow = p.hell_glow;
    let mut l = [0.0f32; 3];
    let wall_light =
        wall_is_light(tile.wall) || (inv.wall && !p.draw_invisible_walls);
    let open_sides = |dx: i32, dy: i32| world.tile(x + dx, y + dy).map_or(true, |t| t.liquid == 0);
    let transmits = !tile.active()
        || !tile_no_sun_light(tile.kind)
        || ((tile.slope() != 0 || tile.half_brick())
            && open_sides(-1, 0)
            && open_sides(1, 0)
            && open_sides(0, -1)
            && open_sides(0, 1));
    if transmits
        && c[0] < glow
        && wall_light
        && tile.liquid < 200
        && (!tile.half_brick() || world.tile(x, y - 1).map_or(true, |t| t.liquid < 200))
    {
        l = [glow, glow * 0.6, glow * 0.2];
    }

    if (!tile.active() || tile.half_brick() || !tile_no_sun_light(tile.kind))
        && ((88..=93).contains(&tile.wall) || tile.wall == 241)
        && tile.liquid < 255
    {
        l = [glow, glow * 0.6, glow * 0.2];
        let which = if tile.wall == 241 {
            6
        } else {
            tile.wall as i32 - 88
        };
        match which {
            0 => l = [l[0] * 0.9, l[1] * 0.15, l[2] * 0.9],
            1 => l = [l[0] * 0.9, l[1] * 0.9, l[2] * 0.15],
            2 => l = [l[0] * 0.15, l[1] * 0.15, l[2] * 0.9],
            3 => l = [l[0] * 0.15, l[1] * 0.9, l[2] * 0.15],
            4 => l = [l[0] * 0.9, l[1] * 0.15, l[2] * 0.15],
            5 => {
                let n = 0.2;
                let m = 0.7 - n;
                l = [
                    l[0] * (m + p.disco[0] as f32 / 255.0 * n),
                    l[1] * (m + p.disco[1] as f32 / 255.0 * n),
                    l[2] * (m + p.disco[2] as f32 / 255.0 * n),
                ];
            }
            6 => l = [l[0] * 0.9, l[1] * 0.5, 0.0],
            _ => {}
        }
    }
    for i in 0..3 {
        if c[i] < l[i] {
            c[i] = l[i];
        }
    }
}

/// `Main.wallLight[wall] || wall == 73 || wall == 227`
/// (`TileLightScanner.cs:3163`/`:3170`/`:3267`).
pub fn wall_is_light(wall: u16) -> bool {
    (wall as usize) < crate::tiledata::WALL_COUNT && crate::tiledata::WALL_LIGHT[wall as usize]
        || wall == 73
        || wall == 227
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

    #[test]
    fn shimmer_and_crystal_walls_flicker_with_mouse_text_color() {
        let mut p = LightParams::default();
        p.mouse_text_color = 180; // (270 - 180) / 1500 = 0.06
        let mut c = [0.0f32; 3];
        let mut rng = FastRandom::new(0).with_modifier(1, 1);
        let t = tile(0, 0, 0);
        apply_wall_light(&t, 0, InvisibleBits::default(), &mut rng, &p, &mut c);
        assert_eq!(c, [0.0; 3]);

        let mut wall = Tile::default();
        wall.wall = 137;
        let mut c = [0.0f32; 3];
        apply_wall_light(&wall, 0, InvisibleBits::default(), &mut rng, &p, &mut c);
        // `0.4 + (270 - mouse_text_color) / 1500 + random * 0.0005`, times (1, 0.5, 0.1).
        assert!((c[0] - 0.46).abs() < 0.03, "crystal wall {c:?}");
        assert!((c[1] - c[0] * 0.5).abs() < 1e-4, "crystal wall {c:?}");
    }

    /// W4-d66 witness: `TileLightScanner.cs:323` gates the /765 paint override
    /// on `flag`, set ONLY by wall 357 (`:181`) and painted wall 175 (`:217`).
    /// The old `l != 0` proxy painted every glowing wall.
    #[test]
    fn wall_paint_only_overrides_the_flag_arms() {
        let p = LightParams::default();
        let inv = InvisibleBits::default();
        let seed = |wall: u16, paint: u8| -> [f32; 3] {
            let mut t = Tile::default();
            t.wall = wall;
            let mut c = [0.0f32; 3];
            let mut rng = FastRandom::new(0).with_modifier(1, 1);
            apply_wall_light(&t, paint, inv, &mut rng, &p, &mut c);
            c
        };
        // Wall 357 (flag arm): red paint at /765 = (1/3, 0, 0).
        let c = seed(357, 1);
        assert!((c[0] - 1.0 / 3.0).abs() < 1e-6 && c[1] == 0.0, "357 {c:?}");
        // Wall 175 unpainted: the blue base (`:211-213`).
        assert_eq!(seed(175, 0), [0.075, 0.15, 0.4]);
        // Wall 175 painted: flag → /765 override.
        let c = seed(175, 1);
        assert!((c[0] - 1.0 / 3.0).abs() < 1e-6 && c[1] == 0.0, "175 {c:?}");
        // Wall 154 (gem wall, NO flag, NO blocked gate): paint is ignored,
        // the magenta base survives (`:248-251`).
        assert_eq!(seed(154, 1), [0.6, 0.0, 0.6]);
        // Wall 182 (glow arm without flag): paint is ignored too (`:184-191`).
        assert_eq!(seed(182, 1), [0.24, 0.12, 0.089999996]);
    }

    /// W4-d66 re-census witness: walls 182/33 keep the ULP literals
    /// `0.089999996f` / `0.052500002f` (`TileLightScanner.cs:189/195-196`) —
    /// distinct f32 values from the folded 0.09 / 0.0525.
    #[test]
    fn glowing_wall_bases_keep_the_ulp_literals() {
        let p = LightParams::default();
        let inv = InvisibleBits::default();
        let seed = |wall: u16| -> [f32; 3] {
            let mut t = Tile::default();
            t.wall = wall;
            let mut c = [0.0f32; 3];
            let mut rng = FastRandom::new(0).with_modifier(1, 1);
            apply_wall_light(&t, 0, inv, &mut rng, &p, &mut c);
            c
        };
        let c = seed(182);
        assert_eq!(c[2].to_bits(), 0.089999996f32.to_bits());
        assert_ne!(c[2].to_bits(), 0.09f32.to_bits());
        assert_eq!(c, [0.24, 0.12, 0.089999996]);
        let c = seed(33);
        assert_eq!(c[0].to_bits(), 0.089999996f32.to_bits());
        assert_eq!(c[1].to_bits(), 0.052500002f32.to_bits());
        assert_ne!(c[1].to_bits(), 0.0525f32.to_bits());
        assert_eq!(c, [0.089999996, 0.052500002, 0.24]);
    }

    /// W4-d66 re-census witness: the surface gem-wall themes
    /// (`TileLightScanner.cs:3190-3242`): walls 88-93 map to switch arms 0-5,
    /// wall 241 maps to arm 6 (`:3196-3199`), and the gate needs
    /// `liquid < byte.MaxValue` plus the no-sun exemption.
    #[test]
    fn surface_gem_wall_themes_match_the_switch() {
        let mut w = World::new("t".into(), 8, 64);
        w.world_surface = 30.0;
        let p = LightParams::default(); // sky = [1, 1, 1], disco = [255, 0, 0]
        let seed = |wall: u16| -> [f32; 3] {
            let mut t = Tile::default();
            t.wall = wall;
            let mut c = [0.0f32; 3];
            let mut rng = FastRandom::new(0).with_modifier(4, 20);
            apply_surface_light(&w, &t, 4, 20, &mut rng, &p, InvisibleBits::default(), &mut c);
            c
        };
        assert_eq!(seed(88), [0.9, 0.15, 0.9]);
        assert_eq!(seed(89), [0.9, 0.9, 0.15]);
        assert_eq!(seed(90), [0.15, 0.15, 0.9]);
        assert_eq!(seed(91), [0.15, 0.9, 0.15]);
        assert_eq!(seed(92), [0.9, 0.15, 0.15]);
        // Arm 5 (disco): num10 = 0.7 - 0.2 = 0.5; per-channel
        // `num10 + Disco/255 * 0.2` → [0.7, 0.5, 0.5] at disco [255, 0, 0].
        let c = seed(93);
        assert!((c[0] - 0.7).abs() < 1e-6 && c[1] == 0.5 && c[2] == 0.5, "{c:?}");
        // Arm 6 (amber, wall 241): [0.9, 0.5, 0].
        assert_eq!(seed(241), [0.9, 0.5, 0.0]);
        // A full liquid cell (255) fails the `< byte.MaxValue` gate.
        let mut t = Tile::default();
        t.wall = 88;
        t.liquid = 255;
        let mut c = [0.0f32; 3];
        let mut rng = FastRandom::new(0).with_modifier(4, 20);
        apply_surface_light(&w, &t, 4, 20, &mut rng, &p, InvisibleBits::default(), &mut c);
        assert_eq!(c, [0.0; 3], "full liquid blocks the gem theme");
    }

    /// W4-d66 re-census witness: the hell gem-wall themes
    /// (`TileLightScanner.cs:3273-3323`) scale the pulsing glow base
    /// `[g, g*0.6, g*0.2]` by the same 0-6 switch; at the static 0.55 base
    /// wall 88 is `[0.495, 0.0495, 0.099]` and wall 241 `[0.495, 0.165, 0]`.
    #[test]
    fn hell_gem_wall_themes_scale_the_glow() {
        let mut w = World::new("t".into(), 8, 400);
        w.world_surface = 0.0;
        let p = LightParams::default(); // hell_glow = 0.55
        let seed = |wall: u16| -> [f32; 3] {
            let mut t = Tile::default();
            t.wall = wall;
            let mut c = [0.0f32; 3];
            apply_hell_light(&w, &t, 4, 300, &p, InvisibleBits::default(), &mut c);
            c
        };
        let g = 0.55f32;
        assert_eq!(seed(88), [g * 0.9, g * 0.6 * 0.15, g * 0.2 * 0.9]);
        assert_eq!(seed(241), [g * 0.9, g * 0.6 * 0.5, 0.0]);
        assert_eq!(seed(90), [g * 0.15, g * 0.6 * 0.15, g * 0.2 * 0.9]);
        // No qualifying wall: the base glow transmit arm needs wallLight or
        // an Echo wall; a plain dirt wall in the open still gets the base.
        let mut t = Tile::default();
        t.wall = 1;
        let mut c = [0.0f32; 3];
        apply_hell_light(&w, &t, 4, 300, &p, InvisibleBits::default(), &mut c);
        assert_eq!(c, [0.0; 3], "non-light wall gets no hell seed");
    }

    /// E1-7: `Main.tileNoSunLight` (`Main.cs:8673-8697`). The solid sweep
    /// lives at the end of `Initialize_TileAndNPCData2` (`:8673-8681`), which
    /// runs AFTER `Initialize_TileAndNPCData1` (`:6894-6895`), so it sees the
    /// final `tileSolid` table. Every solid kind is therefore no-sun except the
    /// post-sweep clears; the `tileNoSunLight[427]/[435..439] = false` lines at
    /// `:10270,10272-10280` are in Data1 (before the sweep) and get
    /// overwritten. The generated `TILE_NO_SUN_LIGHT` now carries the final
    /// post-sweep set itself.
    #[test]
    fn e1_7_effective_no_sun_restores_the_solid_sweep() {
        // The generated table includes the sweep's solid base: team blocks
        // 727-732 are part of TILE_SOLID (B2-1 closed the loop gap) and the
        // sweep (`:8677`) sets their no-sun bit.
        for k in [0u16, 1, 53, 284, 427, 446] {
            assert!(
                crate::tiledata::TILE_NO_SUN_LIGHT.has(k),
                "generated table includes the solid sweep for {k}"
            );
            assert!(tile_no_sun_light(k), "effective no-sun must include {k}");
        }
        // The 15 post-sweep clears (`:8682-8697`) transmit direct sun.
        for k in [
            546u16, 379, 54, 328, 459, 19, 189, 196, 48, 232, 460, 541, 388, 748, 750,
        ] {
            assert!(
                !crate::tiledata::TILE_NO_SUN_LIGHT.has(k),
                "generated table clears {k}"
            );
            assert!(!tile_no_sun_light(k), "cleared kind {k} transmits the sun");
        }
        // Explicit `= true` rows outside the sweep stay true.
        for k in [11u16, 197, 386, 389, 630, 631] {
            assert!(tile_no_sun_light(k), "explicit true {k}");
        }
    }

    /// E1-N1 witness: the `Main.liquidAlpha[13]` deep-water blue boost
    /// (`TileLightScanner.cs:3181-3188`) is LIVE, not the dead code the W4-e19
    /// census claimed. `DrawWaters` ramps slot 13 for the ocean style
    /// (`Main.cs:57476-57489`; `IsLiquidStyleWater(13)` is true — only 1/11/14
    /// are excluded; `CalculateWaterStyle` case 4 returns 13 at `:57424`), and
    /// the caller now feeds that live value as `LightParams::shimmer_alpha`
    /// (`frame/draw.rs`). A deep (>=200) sun-lit cell therefore takes a blue
    /// seed where the old hardcoded 0 feed left it black.
    #[test]
    fn e1_n1_deep_water_blue_boost_reads_shimmer_alpha() {
        let mut w = World::new("t".into(), 8, 64);
        w.world_surface = 0.0;
        // Inactive (sun-transmitting) cell below 200-free liquid; wall 73 is an
        // explicit `wall_is_light` so the transmit gate passes; 255 puts us in
        // the `else if liquidAlpha[13] > 0` arm.
        let mut t = Tile::default();
        t.wall = 73;
        t.liquid = 255;
        let run = |shimmer_alpha: f32| -> [f32; 3] {
            let mut p = LightParams::default();
            p.sky = [1.0; 3];
            p.shimmer_alpha = shimmer_alpha;
            let mut c = [0.0f32; 3];
            let mut rng = FastRandom::new(0).with_modifier(4, 20);
            apply_surface_light(&w, &t, 4, 20, &mut rng, &p, InvisibleBits::default(), &mut c);
            c
        };
        // The old 0 feed is the dead arm: no blue seed at all.
        assert_eq!(run(0.0), [0.0; 3], "alpha 0 leaves the deep cell unlit");
        // alpha 1: blue = sky[2] * 0.175 * (1 + rng * 0.13) * 1, in
        // [0.175, 0.19775); red/green stay 0 (`l[2]` is the only write).
        let c = run(1.0);
        assert_eq!(c[0], 0.0);
        assert_eq!(c[1], 0.0);
        assert!(
            (0.175..=0.175 * 1.13).contains(&c[2]),
            "deep-water blue outside the C# range: {c:?}"
        );
        // Linear in the live alpha — the ramp's 0.2 step scales the seed.
        let c2 = run(0.5);
        assert!(
            (c2[2] - c[2] * 0.5).abs() < 1e-6,
            "boost must scale with shimmer_alpha: {c2:?} vs {c:?}"
        );
    }

    /// A06-0044: `Main.UpdateTime` toggles `tileBlockLight[718]` (StarCloud)
    /// every tick — `false` by day, `true` by night (`Main.cs:66996-67003`) —
    /// and `LightIsBlocked` (`TileLightScanner.cs:156`) reads that live value.
    #[test]
    fn a06_0044_star_cloud_blocks_light_only_at_night() {
        let star_cloud = tile(718, 0, 0);
        assert!(
            !light_blocked(&star_cloud, false, false, true),
            "StarCloud must not block light by day"
        );
        assert!(
            light_blocked(&star_cloud, false, false, false),
            "StarCloud must block light at night"
        );
        // Ordinary block-light tiles ignore the day/night flag.
        let dirt = tile(1, 0, 0);
        assert!(light_blocked(&dirt, false, false, true));
        assert!(light_blocked(&dirt, false, false, false));
        // An inactive StarCloud is air either way.
        let mut inactive = tile(718, 0, 0);
        inactive.flags &= !FLAG_ACTIVE;
        assert!(!light_blocked(&inactive, false, false, false));

        // `ApplyWallLight`'s `LightIsBlocked` gate (`TileLightScanner.cs:176`):
        // a crystal wall (357) glows through a day StarCloud, while a night
        // StarCloud blocks the wall glow behind it.
        let run = |day_time: bool| -> [f32; 3] {
            let mut t = tile(718, 0, 0);
            t.wall = 357;
            let mut p = LightParams::default();
            p.day_time = day_time;
            let mut c = [0.0f32; 3];
            let mut rng = FastRandom::new(0).with_modifier(1, 1);
            apply_wall_light(&t, 0, InvisibleBits::default(), &mut rng, &p, &mut c);
            c
        };
        assert_eq!(run(true), [0.15, 0.27, 0.3]);
        assert_eq!(run(false), [0.0; 3]);
    }
}
