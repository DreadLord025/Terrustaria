//! `Main.DrawDust`'s generic pass (`Main.cs:38828-39027`) — J8-3.
//!
//! Before this module only the four special families had a draw arm in the
//! port: the type-268 flying sand (`sand::draw`), the rain splashes
//! (`rain::draw_splashes`), the minecart sparks 213/260/211/107
//! (`minecart::draw`) and the type-76 snowflakes (`snow::draw`). Every other
//! dust type was spawned and simulated but never rendered. This is the shared
//! pass those four were carved out of: it walks the pool in slot order, culls,
//! draws the per-type trail arms, then the base sprite plus the `GetColor`
//! overlay, and kills the fully-dark dusts.
//!
//! Layout of the C# body, verbatim:
//! * `:38831-38832` — the cull rectangle. The first `(-500, -50, +1000,
//!   +100)` box is overwritten before the loop by the wide
//!   `(-1000, -1050, +2000, +2100)` box; the trail types' `rectangle =
//!   rectangle2` restore at `:38845` copies the SAME wide rect, so one rect
//!   covers the whole family ([`crate::rain::splash_cull_rect`]). A miss
//!   deactivates the dust (`:39020-39022`), exactly like the other passes.
//! * `:38849` — `scale = dust.GetVisualScale()` (`Dust.cs:2783-2790`; 304 is
//!   pinned to 1).
//! * `:38859-38966` — the trail arms: 130-134, 278, 219-223 (`fadeIn == 0`),
//!   264 (`fadeIn == 0`), 226/272 (`fadeIn == 0`) and 331 (`fadeIn == 0`).
//!   Each draws `(abs(vx)+abs(vy))*k` copies back along the velocity, the
//!   copy scale shrinking by `j/10`; the main sprite is drawn afterwards.
//! * `:38968-38977` — the light at `(pos + 4)/16`; 6/15/59-64 force white;
//!   `GetAlpha` then the 213 scale pin (excluded here — `minecart::draw`).
//! * `:38978-38990` — 331's five-quad halo; else the base quad plus the
//!   `GetColor` overlay when the spawn colour is non-zero.
//! * `:39015-39017` — `newColor == Color.Black` deactivates.
//!
//! Ahead of the port's other four passes this one EXCLUDES the types they
//! already own ([`handled_elsewhere`]), so no dust is drawn twice; the
//! relative z-order between the split passes is the only deviation (the C#
//! is one slot-ordered loop). The `customData` test in the 226/272 arm
//! (`:38931`) cannot fire: `Dust` carries no `customData` field.
//!
//! The draw is pure w.r.t. the RNG (no `Main.rand` in the C# body), so the
//! frame stream is untouched.

use glam::Vec2;
use tr_core::lighting::LightMap;
use tr_core::particles::{Color, Dust, DustPool, DUST_SENTINEL};
use tr_render::sprite::SpriteRenderer;

use crate::assets;
use crate::rain::light_at;

/// One resolved `SpriteBatch.Draw`: the screen-space top-left already has the
/// rotated `(4, 4)` origin baked in, so the push is a plain rotated quad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DustQuad {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub uv: [f32; 4],
    pub color: [f32; 4],
    pub rotation: f32,
}

/// The types the port's four specialised passes already render. Every other
/// type goes through [`plan`]. Keep this in sync with
/// `rain::is_splash_type` / `sand::draw` (268) / `minecart::draw`
/// (213/260/211/107) / `snow::draw` (76) — the unit test below pins the set.
pub(crate) fn handled_elsewhere(dust_type: i32) -> bool {
    // `rain::draw_splashes` (`rain.rs::is_splash_type`), then `sand::draw`,
    // `minecart::draw` and `snow::draw`'s single types.
    (98..=105).contains(&dust_type)
        || matches!(dust_type, 33 | 123 | 288 | 268 | 213 | 260 | 211 | 107 | 76)
}

/// `Main.DrawDust`'s light byte colour (`:38968`): `Lighting.GetColor` sampled
/// at `(int)((pos + 4) / 16)` per axis, the byte truncation the rain/snow
/// passes use, alpha 255.
fn light_bytes(light: &LightMap, p: Vec2) -> Color {
    let c = light_at(light, p + Vec2::splat(4.0));
    Color::new(
        ((c[0] * 255.0) as i32).min(255) as u8,
        ((c[1] * 255.0) as i32).min(255) as u8,
        ((c[2] * 255.0) as i32).min(255) as u8,
        255,
    )
}

/// The XNA `SpriteBatch.Draw(..., origin, rotation, scale)` top-left: the
/// instance pipeline rotates about the top-left, so the pivot shift is
/// `anchor - R(rot) * (origin * scale * zoom)` (the `rain`/`gore` emulation).
fn quad_at(
    anchor: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    color: Color,
    rotation: f32,
    origin_px: f32,
) -> DustQuad {
    let (s, c) = rotation.sin_cos();
    let pos = [
        anchor[0] - (origin_px * c - origin_px * s),
        anchor[1] - (origin_px * s + origin_px * c),
    ];
    DustQuad {
        pos,
        size,
        uv,
        color: [
            color.r as f32 / 255.0,
            color.g as f32 / 255.0,
            color.b as f32 / 255.0,
            color.a as f32 / 255.0,
        ],
        rotation,
    }
}

/// The `GetAlpha(Lighting.GetColor((int)(pos + 4) / 16))` trail tint shared by
/// the 130-134/278/219-223/226/272/264 arms.
fn trail_tint(d: &Dust, light: &LightMap) -> Color {
    tr_core::dust_table::get_alpha(d, light_bytes(light, d.position))
}

/// One trail arm (`:38859-38966`): `j` copies stepped back along the dust
/// velocity, the copy scale shrinking by `j/10`.
fn push_trail(
    out: &mut Vec<DustQuad>,
    to_screen: &dyn Fn(Vec2) -> [f32; 2],
    d: &Dust,
    uv: [f32; 4],
    tint: Color,
    speed_factor: f32,
    origin_px: f32,
    zoom: f32,
) {
    // `num = (|vx| + |vy|) * 0.3f * 10f` (the 264 arm drops the 0.3);
    // capped at 10 and looped with the int counter `j`.
    let num = ((d.velocity.x.abs() + d.velocity.y.abs()) * speed_factor * 10.0).min(10.0);
    let mut j = 0i32;
    while (j as f32) < num {
        let p = d.position - d.velocity * j as f32;
        let scale = d.scale * (1.0 - j as f32 / 10.0);
        let size = [
            d.frame_w as f32 * scale * zoom,
            d.frame_h as f32 * scale * zoom,
        ];
        out.push(quad_at(
            to_screen(p),
            size,
            uv,
            tint,
            d.rotation,
            origin_px * scale * zoom,
        ));
        j += 1;
    }
}

/// The resolved generic-dust quads for one frame. Mutates the pool exactly
/// like the C#: a dust outside the cull rect and a fully dark one are
/// deactivated.
pub(crate) fn plan(
    pool: &mut DustPool,
    lookups: &assets::Lookups,
    light: &LightMap,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> Vec<DustQuad> {
    let to_screen = |p: Vec2| {
        [
            (p.x - camera.x) * zoom + screen.x * 0.5,
            (p.y - camera.y) * zoom + screen.y * 0.5,
        ]
    };
    // `:38832`: the wide cull rect off `Main.screenPosition`.
    let cull = crate::rain::splash_cull_rect(camera - screen * 0.5 / zoom, screen);
    let mut out = Vec::new();
    for i in 0..DUST_SENTINEL {
        let d = *pool.slot(i);
        if !d.active || handled_elsewhere(d.dust_type) {
            continue;
        }
        // `:38847` + `:39020-39022`: outside the rect → deactivate, no draw.
        if !crate::rain::dust_in_cull_rect(d.position, cull) {
            pool.slot_mut(i).active = false;
            continue;
        }
        let Some(uv) = lookups.dust_uv(d.frame_x, d.frame_y, d.frame_w as u32, d.frame_h as u32)
        else {
            continue;
        };
        let t = d.dust_type;
        // `:38859-38966` — the trail arms, before the main sprite.
        if (130..=134).contains(&t) {
            let tint = trail_tint(&d, light);
            push_trail(&mut out, &to_screen, &d, uv, tint, 0.3, 4.0, zoom);
        } else if t == 278 {
            let tint = trail_tint(&d, light);
            push_trail(&mut out, &to_screen, &d, uv, tint, 0.3, 4.0, zoom);
        } else if (219..=223).contains(&t) && d.fade_in == 0.0 {
            let tint = trail_tint(&d, light);
            push_trail(&mut out, &to_screen, &d, uv, tint, 0.3, 4.0, zoom);
        } else if t == 264 && d.fade_in == 0.0 {
            // `:38901-38921`: the tint is dimmed by 0.3 and the overlay pass
            // re-derives from that dimmed colour.
            let base = trail_tint(&d, light);
            let dimmed = crate::render::special_tiles::xna_scale_color(
                [base.r, base.g, base.b, base.a],
                0.3,
            );
            let tint = Color::new(dimmed[0], dimmed[1], dimmed[2], dimmed[3]);
            let num = ((d.velocity.x.abs() + d.velocity.y.abs()) * 10.0).min(10.0);
            let second = tr_core::dust_table::get_color(&d, tint);
            let mut j = 0i32;
            while (j as f32) < num {
                let p = d.position - d.velocity * j as f32;
                let scale = d.scale * (1.0 - j as f32 / 10.0);
                let size = [
                    d.frame_w as f32 * scale * zoom,
                    d.frame_h as f32 * scale * zoom,
                ];
                let anchor = to_screen(p);
                out.push(quad_at(
                    anchor,
                    size,
                    uv,
                    tint,
                    d.rotation,
                    5.0 * scale * zoom,
                ));
                if second != Color::default() {
                    out.push(quad_at(
                        anchor,
                        size,
                        uv,
                        second,
                        d.rotation,
                        5.0 * scale * zoom,
                    ));
                }
                j += 1;
            }
        } else if (t == 226 || t == 272) && d.fade_in == 0.0 {
            let tint = trail_tint(&d, light);
            push_trail(&mut out, &to_screen, &d, uv, tint, 0.3, 4.0, zoom);
        } else if t == 331 && d.fade_in == 0.0 {
            // `:38947-38966`: `color3 = GetColor(GetAlpha(White))`.
            let white = Color::WHITE;
            let tint =
                tr_core::dust_table::get_color(&d, tr_core::dust_table::get_alpha(&d, white));
            push_trail(&mut out, &to_screen, &d, uv, tint, 0.3, 4.0, zoom);
        }

        // `:38968-38977` — the light, the white overrides, `GetAlpha`.
        let mut new_color = light_bytes(light, d.position);
        if matches!(t, 6 | 15 | 59..=64) {
            new_color = Color::WHITE;
        }
        let alpha = tr_core::dust_table::get_alpha(&d, new_color);
        let scale = tr_core::dust_table::get_visual_scale(&d);
        let rot = tr_core::dust_table::get_visual_rotation(&d);
        let size = [
            d.frame_w as f32 * scale * zoom,
            d.frame_h as f32 * scale * zoom,
        ];
        let anchor = to_screen(d.position);
        if t == 331 {
            // `:38978-38990`: the four `±2` halo copies take
            // `GetAlpha(dust.color)`, then the white centre copy.
            let halo = tr_core::dust_table::get_alpha(&d, d.color);
            for off in [[2.0f32, 0.0], [-2.0, 0.0], [0.0, 2.0], [0.0, -2.0]] {
                out.push(quad_at(
                    [anchor[0] + off[0], anchor[1] + off[1]],
                    size,
                    uv,
                    halo,
                    rot,
                    4.0 * scale * zoom,
                ));
            }
            out.push(quad_at(
                anchor,
                size,
                uv,
                Color::WHITE,
                rot,
                4.0 * scale * zoom,
            ));
        } else {
            // `:39005-39013`: the base quad plus the `GetColor` overlay when
            // the spawn colour is non-zero and the overlay survives.
            out.push(quad_at(anchor, size, uv, alpha, rot, 4.0 * scale * zoom));
            if d.color != Color::default() {
                let overlay = tr_core::dust_table::get_color(&d, alpha);
                if overlay != Color::default() {
                    out.push(quad_at(anchor, size, uv, overlay, rot, 4.0 * scale * zoom));
                }
            }
        }
        // `:39015-39017`: `newColor == Color.Black` deactivates.
        if alpha == Color::new(0, 0, 0, 255) {
            pool.slot_mut(i).active = false;
        }
    }
    out
}

/// The pass: plan then push. Same signature shape as the other dust draws.
pub(crate) fn draw(
    pool: &mut DustPool,
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    light: &LightMap,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) {
    for q in plan(pool, lookups, light, camera, zoom, screen) {
        r.push_fx_sprite_rot(q.pos, q.size, q.uv, q.color, q.rotation);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minecart::live_type;
    use tr_render::SheetRect;

    const SCREEN: Vec2 = Vec2::new(1600.0, 900.0);
    const CAMERA: Vec2 = Vec2::new(100.0 * 16.0, 95.0 * 16.0);

    /// A stand-in `Dust.png`: 10-px cells over a 1600x400 sheet.
    fn lookups() -> assets::Lookups {
        let mut l = assets::Lookups::default();
        l.dust = Some(SheetRect {
            x: 0,
            y: 0,
            width: 1600,
            height: 400,
            plain_frame: (0, 0),
        });
        l.atlas_size = (2048, 512);
        l
    }

    /// One dust at the view centre, its `Dust.frame` the 10*type cell.
    fn pool_with(t: i32) -> DustPool {
        let mut pool = DustPool::new();
        let d = pool.slot_mut(0);
        d.active = true;
        d.dust_type = t;
        d.position = CAMERA;
        d.scale = 1.0;
        d.frame_x = 10 * t;
        d.frame_y = 0;
        d.frame_w = 8;
        d.frame_h = 8;
        pool
    }

    #[test]
    fn a_previously_undrawn_type_draws_a_sprite_quad() {
        // Types 1/2/3 had no draw arm before this pass.
        for t in [1, 2, 3] {
            let mut pool = pool_with(t);
            let q = plan(
                &mut pool,
                &lookups(),
                &LightMap::default(),
                CAMERA,
                1.0,
                SCREEN,
            );
            assert_eq!(q.len(), 1, "type {t}");
            // The 8x8 cell at (10*t, 0) normalised over the 2048x512 atlas.
            let uv = &q[0].uv;
            assert!((uv[0] - 10.0 * t as f32 / 2048.0).abs() < 1e-6);
            assert!((uv[2] - (10.0 * t as f32 + 8.0) / 2048.0).abs() < 1e-6);
            assert!((q[0].size[0] - 8.0).abs() < 1e-6);
            // Centre of the view: the (4,4) origin shifts the top-left.
            assert!((q[0].pos[0] - (SCREEN.x * 0.5 - 4.0)).abs() < 1e-4);
            assert!((q[0].pos[1] - (SCREEN.y * 0.5 - 4.0)).abs() < 1e-4);
        }
    }

    #[test]
    fn the_handled_elsewhere_set_is_exactly_the_four_special_passes() {
        // The union of rain/sand/minecart/snow — nothing drawn twice.
        for t in [33, 98, 99, 100, 101, 102, 103, 104, 105, 123, 288] {
            assert!(handled_elsewhere(t), "rain splash {t}");
            assert!(!crate::rain::is_splash_type(t) || handled_elsewhere(t));
        }
        for t in [268, 76, 213, 260, 211, 107] {
            assert!(handled_elsewhere(t));
        }
        for t in [1, 2, 3, 6, 130, 219, 331, 304, 278] {
            assert!(!handled_elsewhere(t), "generic type {t}");
        }
    }

    #[test]
    fn the_special_types_draw_nothing_here() {
        for t in [268, 76, 213, 260, 211, 107, 33, 100, 123, 288] {
            let mut pool = pool_with(t);
            let q = plan(
                &mut pool,
                &lookups(),
                &LightMap::default(),
                CAMERA,
                1.0,
                SCREEN,
            );
            assert!(q.is_empty(), "type {t} belongs to another pass");
            assert!(pool.slot(0).active, "the other pass still owns it");
        }
    }

    #[test]
    fn the_wide_cull_rect_deactivates_and_draws_nothing() {
        let mut pool = pool_with(1);
        // The cull rect is off the view top-left (`camera - screen/2`), not
        // the camera centre: at (800, 1070) the box is x ∈ [-200, 3400). A
        // dust 2000 px right of the camera is past the right edge.
        pool.slot_mut(0).position = Vec2::new(CAMERA.x + 2000.0, CAMERA.y);
        let q = plan(
            &mut pool,
            &lookups(),
            &LightMap::default(),
            CAMERA,
            1.0,
            SCREEN,
        );
        assert!(q.is_empty());
        assert!(!pool.slot(0).active, "the else arm deactivates (`:39020`)");
        // 500 px left of the camera is inside the slack box and still draws.
        let mut pool = pool_with(1);
        pool.slot_mut(0).position = Vec2::new(CAMERA.x - 500.0, CAMERA.y);
        assert_eq!(
            plan(
                &mut pool,
                &lookups(),
                &LightMap::default(),
                CAMERA,
                1.0,
                SCREEN
            )
            .len(),
            1
        );
    }

    #[test]
    fn the_spawn_colour_adds_the_overlay_quad() {
        let mut pool = pool_with(1);
        // A transparent spawn colour: one quad.
        let one = plan(
            &mut pool,
            &lookups(),
            &LightMap::default(),
            CAMERA,
            1.0,
            SCREEN,
        );
        assert_eq!(one.len(), 1);
        // A bright spawn colour: the `GetColor` overlay rides on top.
        let mut pool = pool_with(1);
        pool.slot_mut(0).color = Color::new(255, 0, 0, 255);
        let two = plan(
            &mut pool,
            &lookups(),
            &LightMap::default(),
            CAMERA,
            1.0,
            SCREEN,
        );
        assert_eq!(two.len(), 2);
        assert_ne!(two[0].color, two[1].color);
    }

    #[test]
    fn the_trail_arm_draws_before_the_main_sprite() {
        // Type 130: abs(vx)+abs(vy) = 2 → 0.6*10 = 6 trail copies, then the
        // main quad. The copies step back along the velocity.
        let mut pool = pool_with(130);
        pool.slot_mut(0).velocity = Vec2::new(1.0, 1.0);
        let q = plan(
            &mut pool,
            &lookups(),
            &LightMap::default(),
            CAMERA,
            1.0,
            SCREEN,
        );
        assert_eq!(q.len(), 7);
        // The last quad is the main sprite at the dust position.
        assert!((q[6].pos[0] - (SCREEN.x * 0.5 - 4.0)).abs() < 1e-4);
        // The first trail copy sits at position - velocity*0 = the same anchor
        // with the same scale, so it matches the main quad's geometry.
        assert!((q[0].pos[0] - q[6].pos[0]).abs() < 1e-4);
        // Copy 5 (j=5) is pulled back 5 velocity units and drawn at half
        // scale, so its `(4, 4)` origin is halved: top-left = main - 5 + 2.
        assert!((q[5].pos[0] - (q[6].pos[0] - 3.0)).abs() < 1e-4);
        assert!((q[5].size[0] - 4.0).abs() < 1e-4);
    }

    #[test]
    fn the_331_halo_draws_five_quads() {
        let mut pool = pool_with(331);
        pool.slot_mut(0).fade_in = 0.0;
        pool.slot_mut(0).velocity = Vec2::ZERO;
        let q = plan(
            &mut pool,
            &lookups(),
            &LightMap::default(),
            CAMERA,
            1.0,
            SCREEN,
        );
        // 4 halo copies + the white centre (no trail: velocity zero).
        assert_eq!(q.len(), 5);
        assert_eq!(q[4].color, [1.0, 1.0, 1.0, 1.0]);
        // The four copies are the ±2 offsets.
        let cx = SCREEN.x * 0.5 - 4.0;
        assert!((q[0].pos[0] - (cx + 2.0)).abs() < 1e-4);
        assert!((q[1].pos[0] - (cx - 2.0)).abs() < 1e-4);
    }

    #[test]
    fn a_bright_dust_survives_the_black_kill() {
        // The `:39015-39017` arm only deactivates `Color.Black` (alpha 255);
        // the default `GetAlpha` at alpha 0 under full light keeps alpha 255
        // and stays alive. (A genuinely dark sample cannot be set up here:
        // `rain::light_at` clamps into the map and an empty map reads white.)
        let mut pool = pool_with(1);
        let q = plan(
            &mut pool,
            &lookups(),
            &LightMap::default(),
            CAMERA,
            1.0,
            SCREEN,
        );
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].color, [1.0, 1.0, 1.0, 1.0]);
        assert!(pool.slot(0).active);
        assert_eq!(live_type(&pool, 1), 1);
    }
}
