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
//!   (`Main.cs:40005-40085`) with the 8×8 frame at `(4,4)` origin.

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
/// sampled at `(pos + 4) / 16` (`:40005`), the `GetAlpha` default formula
/// (76 has no per-type arm — the light itself at alpha 0), the 8×8 frame at
/// `(4,4)` origin with `GetVisualRotation`/`GetVisualScale` (`:40012`), and
/// the full-dark byte test AFTER the draw (`:40082-40085`).
/// The `GetColor` overlay never fires (the spawn colour is default-black).
pub(crate) fn draw_capped(
    pool: &mut DustPool,
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    light: &LightMap,
    brightness: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    max_dust_to_draw: i32,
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
    let cull = cull_rect(camera, screen);
    for i in 0..loop_limit(max_dust_to_draw) {
        if !pool.slot(i).active || pool.slot(i).dust_type != 76 {
            continue;
        }
        let d = *pool.slot(i);
        // `:39896` + `:40087-40090`: outside the rect → deactivate, no draw.
        if !crate::rain::dust_in_cull_rect(d.position, cull) {
            pool.slot_mut(i).active = false;
            continue;
        }
        // `:40005`: the light at `(int)(pos + 4.0) / 16` per axis.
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
            continue;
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
        // `:39015-39018`: the black test runs AFTER the draw, so a
        // full-dark flake paints one frame and then dies. XNA's Black is
        // `(0, 0, 0, 255)` (packed 0xFF000000), i.e. every quantised
        // channel zero and alpha full.
        if tint == Color::new(0, 0, 0, 255) {
            pool.slot_mut(i).active = false;
        }
    }
}

/// `Main.cs:39885`: the loop bound `Main.maxDustToDraw` clamped to the pool
/// sentinel (the C# loops `i < maxDustToDraw`, `:17341-17348`).
fn loop_limit(max_dust_to_draw: i32) -> usize {
    (max_dust_to_draw.max(0) as usize).min(DUST_SENTINEL)
}

/// The `Main.cs:39881` cull rect for this pass: the ±1000/±1050 box off the
/// UNSCALED view top-left. `Camera.cs:8-10` / `Main.cs:64280`
/// (`PlayerFocusedScreenPosition = … - Camera.UnscaledSize * 0.5f`) put that
/// top-left at `camera - screen * 0.5` at every zoom, so the box is the same
/// world rect whether the view is at zoom 1 or 2 — the earlier
/// `camera - screen * 0.5 / zoom` argument drifted with zoom (a20-s19-2).
fn cull_rect(camera: Vec2, screen: Vec2) -> (i32, i32, i32, i32) {
    crate::rain::splash_cull_rect(camera - screen * 0.5, screen)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = Vec2::new(1600.0, 900.0);
    const CAMERA: Vec2 = Vec2::new(100.0 * 16.0, 95.0 * 16.0);

    /// a20-s19-2: the draw pass's cull rect starts at the UNSCALED view
    /// top-left — `Camera.cs:8-10`/`Main.cs:64280`
    /// (`PlayerFocusedScreenPosition = … - Camera.UnscaledSize * 0.5f`) — so
    /// it is the same box at every zoom and lands on the point the spawn path
    /// already uses (`screen_position = camera - screen * 0.5`). The old
    /// `camera - screen * 0.5 / zoom` argument drifted with zoom and culled
    /// live flakes away from the view edge.
    #[test]
    fn the_draw_cull_uses_the_unscaled_view_top_left() {
        let cull = cull_rect(CAMERA, SCREEN);
        assert_eq!(
            cull,
            crate::rain::splash_cull_rect(CAMERA - SCREEN * 0.5, SCREEN),
            "the draw cull must start where the spawn cull does"
        );
        // The old `camera - screen * 0.5 / zoom` argument at zoom 2 starts at
        // `camera - screen/4` = 1200, while the true unscaled top-left is 800:
        // the whole box sits 400 px RIGHT of the C# one, so its left edge is
        // 400 px short. A dust 1500 px LEFT of the camera (x 100) is inside
        // the unscaled rect and outside that one.
        let zoom_two = crate::rain::splash_cull_rect(CAMERA - SCREEN * 0.5 / 2.0, SCREEN);
        let probe = Vec2::new(CAMERA.x - 1500.0, CAMERA.y);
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
        let call = draw_src
            .find("crate::snow::draw_capped(")
            .expect("draw.rs calls snow::draw_capped");
        assert!(
            draw_src[call..call + 600].contains("self.gfx_quality.max_dust_to_draw"),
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
}
