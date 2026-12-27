//! `Main.snowing()` — the ambient snowfall (`Main.cs:13297-13385`, called
//! from `Main.Update` at `:17513`, right before `Sandstorm.EmitDust` at
//! `:17522`). W4-d130: this replaces the rain rig's biome-gated flake
//! approximation — vanilla snow is NOT a rain mode: it spawns `Dust` type 76
//! into the shared `Main.dust` pool wherever the scene metrics count snow
//! tiles at the surface, storm or no storm.
//!
//! Port notes:
//! * the RNG is the bare-`Main.rand` stand-in, `NamedRngs::global()` (g11
//!   research/83-addendum F1, adjudicated W4-d130): `:17513` sits in
//!   `Main.Update` BEFORE `DoUpdateInWorld` (`:17555`; the `SwapRandom`
//!   wrapper at `:18012`) — every swap scope in the game is nested inside
//!   that block, so no swap is live at the call and `RandomSwap.Dispose`
//!   (`Main.cs:117-120`) has restored the bare instance seeded at
//!   `Initialize` (`:6746`). The
//!   earlier private splitmix (the WEATHER-2 per-consumer convention) was
//!   WRONG for this site — snowing's draws must interleave with the global
//!   stream's other pre-swap consumers (the ambience scheduler, the
//!   chest-eat cues). The pool's `NewDust` rolls ride the same
//!   `UnifiedRandom` (`DustRng`);
//! * `Main.Camera.ScaledSize`/`ScaledPosition` are the world-space view
//!   (`screen / zoom`, the view's top-left) — the same fold the scene scan
//!   uses (`scene_scan.rs`'s `visual_area`);
//! * `Main.maxScreenW` is the HiDef 4096 (`Main.cs:3922` — the port runs
//!   HiDef, `app/frame/draw.rs`; g11 `13a1c48e`'s pin, folded). The earlier
//!   Reach-1920 pin (`:66715`/`:3715`) retired with the g11 census —
//!   `sand.rs`'s 1920 emit-budget pin stays its own recorded deviation;
//! * `NPC.IsADeerclopsNearScreen()` (`NPC.cs:44534-44537`) folds to the
//!   active-Deerclops scan (`npcsFoundForCheckActive[668]` — the per-frame
//!   found-active table, `NPC.cs:7229-7239`);
//! * `Main.snowDust` (`Main.cs:702`) is reset per `UpdateDust` head
//!   (`Dust.cs:436`) and incremented per live type-76 slot (`Dust.cs:1822`);
//!   the shared tick's arm maintains [`SnowDust`], the spawn budget reads it
//!   (`Main.cs:13326`);
//! * the flakes' AI is the type-76 arm of `Dust.UpdateDust`
//!   (`Dust.cs:1820-1838`) plus the shared standalone tails (the `!= 304`
//!   velocity drag `:2146-2149`, the rotation `:2154-2157`, the fadeIn ramp
//!   `:2158-2205`); the draw is `Main.DrawDust`'s generic path
//!   (`Main.cs:40035-40085`) with the 8×8 frame at `(4,4)` origin.

use glam::Vec2;
use tr_core::particles::{Color, DUST_SENTINEL, DustPool};
use tr_render::sprite::SpriteRenderer;

use crate::assets;
use crate::rain::light_at;
use tr_core::lighting::LightMap;

/// `Main.DrawDust`'s generic path (`Main.cs:39881-40095`) over the pool's
/// type-76 slots: the ±1000/±1050 cull rect + else-kill
/// (`:39881`/`:39896`/`:40087-40090` — g67b `2c452eddb`'s fix applies to
/// EVERY DrawDust type, 76 included; the geometry helpers live in
/// `crate::rain`), the `maxDustToDraw` loop bound (`:39885`; 6000 scaled by
/// gfx quality to 1000 at `:17341-17348`, passed by the callers as the live
/// `gfx_quality.max_dust_to_draw` — c21310/c21311), the light
/// sampled at `(pos + 4) / 16` (`:40035`), the `GetAlpha` default formula
/// (76 has no per-type arm — the light itself at alpha 0), the 8×8 frame at
/// `(4,4)` origin with `GetVisualRotation`/`GetVisualScale` (`:40012`), and
/// the full-dark byte test AFTER the draw (`:40082-40085`).
/// The `GetColor` overlay (`:40073-40079`) fires only for non-default spawn
/// colours (projectile-spawned coloured type-76 flakes); `Main.snowing`
/// spawns default-black so its flakes take the base pass only.
pub(crate) fn draw_capped(
    pool: &mut DustPool,
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    light: &LightMap,
    brightness: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    screen_pos: Vec2,
    max_dust_to_draw: i32,
) {
    // `:39896` + `:40087-40090`: the outside-the-rect else-kill (a pre-pass;
    // the kill is slot-local, so it is equivalent to the C# in-loop check).
    cull_pool(pool, screen_pos, screen, max_dust_to_draw);
    for i in 0..loop_limit(max_dust_to_draw) {
        draw_slot(
            pool, i, r, lookups, light, brightness, camera, zoom, screen, screen_pos,
        );
    }
}

/// One slot of the type-76 pass (the `Main.DrawDust` loop body,
/// `Main.cs:39896-40090`): `draw.rs` calls this from the single slot-ordered
/// `DrawDust` walk so the snowflakes share the C# slot order with the other
/// families. Inactive / non-76 slots are a no-op.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_slot(
    pool: &mut DustPool,
    i: usize,
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    light: &LightMap,
    brightness: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    screen_pos: Vec2,
) {
    let to_screen = |p: Vec2| {
        [
            (p.x - camera.x) * zoom + screen.x * 0.5,
            (p.y - camera.y) * zoom + screen.y * 0.5,
        ]
    };
    // `Main.cs:39881`: the cull rect off `Main.screenPosition` — the UNSCALED
    // view top-left (`Camera.cs:8-10`, `Main.cs:64280`: `Center - UnscaledSize *
    // 0.5f`), so the box is the same world rect at every zoom (a20-s19-2).
    // `screen_pos` is that integer `Main.screenPosition` itself, NOT the
    // zoom-adjusted `camera` (`draw_cam`): `trunc(draw_cam - screen/2)` carries
    // the translation's rounding residual and lands 1 px low at some snapped
    // zooms (c21314/c21315).
    let cull = cull_rect(screen_pos, screen);
    let d = *pool.slot(i);
    if !d.active || d.dust_type != 76 {
        return;
    }
    if !crate::rain::dust_in_cull_rect(d.position, cull) {
        pool.slot_mut(i).active = false;
        return;
    }
        // `:40035`: the light at `(int)(pos + 4.0) / 16` per axis.
        // `Lighting.GetColor` quantises each channel to a byte:
        // `(int)(color * (GlobalBrightness * 255))`, clamped to 255
        // (`Lighting.cs:224-240`); the tint is that colour after
        // `dust.GetAlpha` (`:40006`).
        let raw = light_at(light, d.position + Vec2::splat(4.0));
        let num = brightness * 255.0;
        let byte = |v: f32| ((v * num) as i32).min(255).max(0) as u8;
        let new_color = Color::new(byte(raw[0]), byte(raw[1]), byte(raw[2]), 255);
        let tint = tr_core::dust_table::get_alpha(&d, new_color);
        // The 76 sheet cell (`Dust.cs:181-195`): x = 760, y = 10*row, 8×8.
        let Some(uv) = lookups.dust_uv(d.frame_x, d.frame_y, d.frame_w as u32, d.frame_h as u32)
        else {
            return;
        };
        let scale = tr_core::dust_table::get_visual_scale(&d);
        let size = 8.0 * scale * zoom;
        // The `(4,4)` origin: the renderer rotates about the top-left, so
        // the draw position shifts by the rotated origin offset.
        let rot = tr_core::dust_table::get_visual_rotation(&d);
        let (sn, cs) = rot.sin_cos();
        let ox = 4.0 * scale * zoom;
        let origin = [ox * cs - ox * sn, ox * sn + ox * cs];
        let p = to_screen(d.position);
        r.push_fx_sprite_rot(
            [p[0] - origin[0], p[1] - origin[1]],
            [size, size],
            uv,
            [
                tint.r as f32 / 255.0,
                tint.g as f32 / 255.0,
                tint.b as f32 / 255.0,
                tint.a as f32 / 255.0,
            ],
            rot,
        );
        // `:40073-40079`: the `GetColor` overlay pass — only when `dust.color`
        // is packed non-zero (`Color.Transparent` is `(0,0,0,0)`) and the
        // result is packed non-zero. Coloured type-76 dust really is spawned
        // (`Projectile.cs:57159`, `:73984`), e.g. by projectile 587.
        if d.color != Color::TRANSPARENT {
            let overlay = tr_core::dust_table::get_color(&d, tint);
            if overlay != Color::TRANSPARENT {
                r.push_fx_sprite_rot(
                    [p[0] - origin[0], p[1] - origin[1]],
                    [size, size],
                    uv,
                    [
                        overlay.r as f32 / 255.0,
                        overlay.g as f32 / 255.0,
                        overlay.b as f32 / 255.0,
                        overlay.a as f32 / 255.0,
                    ],
                    rot,
                );
            }
        }
        // `:40082-40085`: the black test runs AFTER the draw, so a
        // full-dark flake paints one frame and then dies. XNA's Black is
        // `(0, 0, 0, 255)` (packed 0xFF000000), i.e. every quantised
        // channel zero and alpha full.
        if tint == Color::new(0, 0, 0, 255) {
            pool.slot_mut(i).active = false;
        }
}

/// `Main.cs:39885`: the loop bound `Main.maxDustToDraw` clamped to the pool
/// sentinel (the C# loops `i < maxDustToDraw`, `:17341-17348`).
fn loop_limit(max_dust_to_draw: i32) -> usize {
    (max_dust_to_draw.max(0) as usize).min(DUST_SENTINEL)
}

/// `Main.cs:39881` + `:39896` + `:40087-40090`: the DrawDust cull pass over
/// the pool's active type-76 slots — every flake whose `(int)pos, (int)pos`
/// 4×4 box misses the wide `screenPosition` rect is deactivated. `screen_pos`
/// is the integer `Main.screenPosition = (camera_center - screen/2).trunc()`
/// (`Main.cs:64357-64358`), so the box is the same world rect at every zoom
/// (a20-s19-2) and never drifts with `draw_cam`'s zoom residual
/// (c21314/c21315). Split out of the draw loop so the kill is testable
/// without a GPU renderer (c21318).
pub(crate) fn cull_pool(
    pool: &mut DustPool,
    screen_pos: Vec2,
    screen: Vec2,
    max_dust_to_draw: i32,
) {
    let cull = cull_rect(screen_pos, screen);
    for i in 0..loop_limit(max_dust_to_draw) {
        let d = *pool.slot(i);
        if !d.active || d.dust_type != 76 {
            continue;
        }
        if !crate::rain::dust_in_cull_rect(d.position, cull) {
            pool.slot_mut(i).active = false;
        }
    }
}

/// The `Main.cs:39881` cull rect for this pass: the ±1000/±1050 box off the
/// UNSCALED view top-left `screen_pos` (`Main.screenPosition`, the integer
/// `camera_center - screen/2`; `Camera.cs:8-10` / `Main.cs:64280`
/// `PlayerFocusedScreenPosition = … - Camera.UnscaledSize * 0.5f`). The box
/// is the same world rect whether the view is at zoom 1 or 2 — the earlier
/// `camera - screen * 0.5 / zoom` argument drifted with zoom (a20-s19-2).
fn cull_rect(screen_pos: Vec2, screen: Vec2) -> (i32, i32, i32, i32) {
    crate::rain::splash_cull_rect(screen_pos, screen)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// c21318/c21314/c21315: drive production cull pass (`cull_pool`,
    /// the `draw_capped` cull) with a dust pool at 1280x720 / zoom 33/32 —
    /// `SpriteViewMatrix` translation rounds 19.394 to 19, so the old
    /// `trunc(draw_cam - screen/2)` derivation lands 1 px low on x. The
    /// ±1000/±1050 rect (`Main.cs:39881`) is off the integer
    /// `Main.screenPosition` (x 4360..6640, y 1590..4410), not the drifted
    /// draw camera.
    #[test]
    fn the_draw_cull_pass_uses_the_integer_screen_position() {
        let screen = Vec2::new(1280.0, 720.0);
        let half = screen * 0.5;
        let camera_center = Vec2::new(5000.0, 3000.0);
        let screen_pos = (camera_center - half).trunc();
        assert_eq!(screen_pos, Vec2::new(4360.0, 2640.0));
        let zoom = 33.0 / 32.0;
        let translation = Vec2::new(
            (half.x - half.x / zoom).round_ties_even(),
            (half.y - half.y / zoom).round_ties_even(),
        );
        let draw_cam = screen_pos + translation + half / zoom;
        let drifted = (draw_cam - half).trunc();
        assert_eq!(
            drifted.x,
            screen_pos.x - 1.0,
            "the zoom residual drops 1 px on x"
        );
        // `(int)pos` 4x4 box, strict `<` (`:39896`) on each edge of the box,
        // plus a centre probe and a non-76 outside slot (not this pass's kill).
        let probes = [
            (Vec2::new(3357.0, 3000.0), true),
            (Vec2::new(3356.0, 3000.0), false),
            (Vec2::new(4360.0, 3000.0), true),
            (Vec2::new(6639.0, 3000.0), true),
            (Vec2::new(6640.0, 3000.0), false),
            (Vec2::new(4360.0, 1586.0), false),
            (Vec2::new(4360.0, 4410.0), false),
        ];
        let mut pool = DustPool::new();
        for (i, (p, _)) in probes.iter().enumerate() {
            let d = pool.slot_mut(i);
            d.active = true;
            d.dust_type = 76;
            d.position = *p;
        }
        let other = pool.slot_mut(probes.len());
        other.active = true;
        other.dust_type = 1;
        other.position = Vec2::new(0.0, 0.0);
        cull_pool(&mut pool, screen_pos, screen, 1000);
        for (i, (p, stays)) in probes.iter().enumerate() {
            assert_eq!(pool.slot(i).active, *stays, "probe {i} at {p:?}");
        }
        assert!(
            pool.slot(probes.len()).active,
            "another pass owns non-76 dust"
        );
        // The old derivation's rect starts at x 3359 and would wrongly keep
        // the x=3356 probe (`3359 < 3356 + 4`).
        let old = crate::rain::splash_cull_rect(drifted, screen);
        assert!(crate::rain::dust_in_cull_rect(Vec2::new(3356.0, 3000.0), old));
        // The old `camera - screen * 0.5 / zoom` argument at zoom 2 started
        // 400 px right of the unscaled top-left: a flake 1500 px left of the
        // camera is inside the true rect and outside that one.
        let cull = cull_rect(camera_center - half, screen);
        let zoom_two = crate::rain::splash_cull_rect(camera_center - screen * 0.5 / 2.0, screen);
        let probe = Vec2::new(camera_center.x - 1500.0, camera_center.y);
        assert!(crate::rain::dust_in_cull_rect(probe, cull));
        assert!(!crate::rain::dust_in_cull_rect(probe, zoom_two));
    }

    /// a17-034: `Main.DrawDust` walks `i < Main.maxDustToDraw` (`Main.cs:39885`,
    /// 6000 scaled by gfx quality to 1000 at `:17341-17348`), like the sibling
    /// `sand::draw`/`dust_draw::draw` passes; the loop is capped by it.
    /// c21310/c21311: the retired `snow::draw` hardcoded the 6000 sentinel;
    /// both callers now thread the live cap into `draw_capped` (main pass:
    /// `self.gfx_quality.max_dust_to_draw`; capture pass: `cw.max_dust_to_draw`).
    #[test]
    fn the_draw_loop_honours_max_dust_to_draw() {
        assert_eq!(loop_limit(1000), 1000);
        assert_eq!(loop_limit(6000), DUST_SENTINEL);
        assert_eq!(loop_limit(9000), DUST_SENTINEL);
        assert_eq!(loop_limit(-1), 0);
        let draw_src = include_str!("app/frame/draw.rs");
        // c1656/c1657: the flake draws through the per-slot `snow::draw_slot`
        // from the single slot-ordered `DrawDust` loop; the loop bound is the
        // live `self.gfx_quality.max_dust_to_draw`.
        let call = draw_src
            .find("crate::snow::draw_slot(")
            .expect("draw.rs calls snow::draw_slot");
        assert!(
            draw_src[..call].contains("self.gfx_quality.max_dust_to_draw"),
            "the main draw pass threads Main.maxDustToDraw"
        );
        let cap_src = include_str!("app/capture_entities.rs");
        let call = cap_src
            .find("crate::snow::draw_capped(")
            .expect("capture_entities.rs calls snow::draw_capped");
        assert!(
            cap_src[call..call + 400].contains("cw.max_dust_to_draw"),
            "the capture pass threads Main.maxDustToDraw"
        );
        assert!(
            !include_str!("snow.rs")
                .contains(["DUST_SENTINEL", " as i32"].concat().as_str()),
            "snow.rs no longer hardcodes the 6000 sentinel as the draw cap"
        );
    }

    /// A10-0032: `Main.DrawDust` draws the `GetColor` overlay pass after the
    /// base sprite when `dust.color` is packed non-zero and the overlay is
    /// packed non-zero (`Main.cs:40073-40079`). `draw_slot` needs a
    /// `SpriteRenderer`, so pin the `draw_slot` source order and check the
    /// overlay colour arithmetic on a coloured type-76 flake.
    #[test]
    fn a10_0032_snowflake_draws_get_color_overlay_for_colored_dust() {
        let src = include_str!("snow.rs");
        let body = &src[src.find("pub(crate) fn draw_slot(").expect("draw_slot")..];
        let base = body.find("r.push_fx_sprite_rot(").expect("base push");
        let gate = body
            .find("if d.color != Color::TRANSPARENT {")
            .expect("overlay gated on non-zero dust.color");
        let overlay = body[gate..]
            .find("let overlay = tr_core::dust_table::get_color(&d, tint);")
            .expect("overlay uses GetColor(newColor)");
        let push = body[gate + overlay..]
            .find("r.push_fx_sprite_rot(")
            .expect("overlay push");
        let black = body
            .find("if tint == Color::new(0, 0, 0, 255) {")
            .expect("black test");
        assert!(base < gate && gate < black, "overlay sits between base draw and black test");
        assert!(gate + overlay + push < black, "overlay drawn before the black test kills the slot");

        let mut d = tr_core::particles::Dust {
            dust_type: 76,
            ..tr_core::particles::Dust::default()
        };
        assert_eq!(d.color, Color::TRANSPARENT, "Main.snowing spawns default-black");
        let tint = Color::new(128, 128, 128, 255);
        d.color = Color::new(200, 120, 60, 255);
        // 200-127=73; 120-127 and 60-127 clamp to 0; alpha 255-0=255.
        assert_eq!(
            tr_core::dust_table::get_color(&d, tint),
            Color::new(73, 0, 0, 255)
        );
        // A spawn colour dimmer than the complement yields packed zero, which
        // the `color6.PackedValue != 0` guard drops.
        d.color = Color::new(50, 50, 50, 0);
        assert_eq!(
            tr_core::dust_table::get_color(&d, tint),
            Color::TRANSPARENT
        );
    }
}
