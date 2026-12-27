//! `Main.DrawDust`'s generic pass (`Main.cs:39877-40095`) - J8-3.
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
//! * `:39880-39882` — the cull rectangle. The first `(-500, -50, +1000,
//!   +100)` box (`:39880`) is overwritten before the loop by the wide
//!   `(-1000, -1050, +2000, +2100)` box (`:39881`); the trail types' `rectangle =
//!   rectangle2` restore at `:39892-39895` copies the SAME wide rect, so one rect
//!   covers the whole family ([`crate::rain::splash_cull_rect`]). A miss
//!   deactivates the dust (`:40087-40090`), exactly like the other passes.
//! * `:39898` — `scale = dust.GetVisualScale()` (`Dust.cs:2861-2868`; 304 is
//!   pinned to 1).
//! * `:39899-39912` — the `dust.shader` switch (`ArmorShaderData`): `End`, then
//!   `Begin` Deferred for null or `Begin` Immediate + `shader.Apply(null)` for a
//!   dye. A07-0046: every quad of a slot whose `Dust::shader` is non-zero
//!   carries `dye::shader_id_for(d.shader)` and is pushed through the fx dye
//!   channel (`push_fx_sprite_dye`, the per-instance `Apply` of the port);
//!   `shader == 0` keeps the plain `fx` sprite path. Spawn sites other than
//!   the Meowmere spark 2870 still leave `shader = 0` (`docs/ANALYSIS.md`
//!   J8-3).
//! * `:39913-40034` — the trail arms: 130-134, 278, 219-223 (`fadeIn == 0`),
//!   264 (`fadeIn == 0`), 226/272 (`fadeIn == 0`) and 331 (`fadeIn == 0`).
//!   Each draws `(abs(vx)+abs(vy))*k` copies back along the velocity, the
//!   copy scale shrinking by `j/10`; the main sprite is drawn afterwards.
//! * `:40035-40040` — the light at `(pos + 4)/16`; 6/15/59-64 force white;
//!   `GetAlpha` then the 213 scale pin (`:40041-40044`, excluded here —
//!   `minecart::draw`).
//! * `:40045-40069` — 331's five-quad halo; else the base quad plus the
//!   `GetColor` overlay when the spawn colour is non-zero (`:40070-40081`).
//! * `:40082-40085` — `newColor == Color.Black` deactivates.
//!
//! Ahead of the port's other four passes this one EXCLUDES the types they
//! already own ([`handled_elsewhere`]), so no dust is drawn twice. The cart
//! sparks (213/260/211/107) are culled by `minecart::draw_with_brightness`
//! (`dust_in_cull_rect`, the C# else-kill `:40087-40090`) BEFORE that pass
//! draws them, so an off-screen spark is deactivated without the extra
//! off-screen draw; this pass still applies the same else-kill to them for its
//! own direct callers. c1656/c1657: the live pass (`draw.rs`) now walks the
//! dust slots ONCE in index order (`Main.DrawDust` `Main.cs:39885-40090`) and
//! dispatches each slot to the specialised per-slot drawers (`sand::draw_slot`,
//! `rain::draw_splash_slot`, `minecart::draw_slot`, `snow::draw_slot`) or
//! [`plan_slot`] here, so the cross-family z-order is the C# slot order (the
//! `plan`/`draw` wrappers below stay for direct callers).
//! The `customData is Color` test in the 226/272 arm (`:40007-40011`) reads
//! the real marker in `Dust::custom_color`, set only where C# writes a
//! `Color` `customData` (`ParticleOrchestrator.cs:1175/1188/1203`,
//! `StormLightningParticle.cs:216`, `Projectile.cs:40513`).
//!
//! The draw is pure w.r.t. the RNG EXCEPT the two `GetAlpha` globals arms:
//! type 157 reads `Main.mouseTextColor` and type 327 rolls three
//! `Main.rand.NextFloat()` at the draw pass (`Dust.cs:2704-2753`), so the
//! caller threads the globals snapshot and `rngs.global()` through
//! `get_alpha_with_globals`.

use glam::Vec2;
use tr_core::dust_table::DustDrawGlobals;
use tr_core::lighting::LightMap;
use tr_core::particles::{Color, Dust, DustPool, DustRng, DUST_SENTINEL};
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
    /// A07-0046 / `Main.cs:39899-39912`: the fx dye slot (`0` = plain) for
    /// every quad the dust emits — the C# `dust.shader.Apply(null)` covers
    /// the whole slot's draws (trail arms, halo, base + `GetColor` overlay)
    /// until the next shader switch.
    pub dye: u32,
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

/// `Main.DrawDust`'s light byte colour (`:40035`): `Lighting.GetColor` sampled
/// at `(int)((pos + 4) / 16)` per axis, the byte truncation the rain/snow
/// passes use, alpha 255. `Lighting.GetColor` multiplies the raw engine
/// colour by `GlobalBrightness` before the `*255` (`Lighting.cs:216-242`:
/// `num = GlobalBrightness * 255`), so the brightness is applied here.
fn light_bytes(light: &LightMap, p: Vec2, brightness: f32) -> Color {
    let c = light_at(light, p + Vec2::splat(4.0));
    let num = brightness * 255.0;
    let byte = |v: f32| ((v * num) as i32).min(255).max(0) as u8;
    Color::new(byte(c[0]), byte(c[1]), byte(c[2]), 255)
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
        dye: 0,
    }
}

/// The `GetAlpha(Lighting.GetColor((int)(pos + 4) / 16))` trail tint shared by
/// the 130-134/278/219-223/226/272/264 arms. The globals-reading variant is
/// used for consistency; its 157/327 arms cannot fire for these types, so the
/// trail pass never touches the draw-pass RNG.
fn trail_tint(
    d: &Dust,
    light: &LightMap,
    brightness: f32,
    globals: &DustDrawGlobals,
    rng: &mut impl DustRng,
) -> Color {
    tr_core::dust_table::get_alpha_with_globals(
        d,
        light_bytes(light, d.position, brightness),
        globals,
        rng,
    )
}

/// One trail arm (`:39913-40034`): `j` copies stepped back along the dust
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
    // the C# clamp is `if (num > 10f) num = 10f;` (`:39918`), which leaves a
    // NaN `num` NaN so the loop never runs - `f32::min` would yield 10.
    let mut num = (d.velocity.x.abs() + d.velocity.y.abs()) * speed_factor * 10.0;
    if num > 10.0 {
        num = 10.0;
    }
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

/// The C# unchecked `(int)` cast for the cull rectangle (`:39896`): NaN and
/// any out-of-range value become `i32::MIN`, exactly like
/// `particles::csharp_int_cast` (private to `tr-core`). Delegates to the
/// shared `rain::cull_i32` that the shared `rain::dust_in_cull_rect` /
/// `rain::splash_cull_rect` use (a18-dd1-4, c21312).
fn cull_i32(x: f32) -> i32 {
    crate::rain::cull_i32(x)
}

/// `new Rectangle((int)pos.X, (int)pos.Y, 4, 4).Intersects(rect)`
/// (`Main.cs:39896`): the `rain` 4x4 test with the C# cast above. A NaN
/// position therefore lands at `i32::MIN` and never intersects.
pub(crate) fn dust_in_cull_rect(position: Vec2, rect: (i32, i32, i32, i32)) -> bool {
    let (rx, ry, rw, rh) = rect;
    let sx = cull_i32(position.x);
    let sy = cull_i32(position.y);
    rx < sx + 4 && sx < rx + rw && ry < sy + 4 && sy < ry + rh
}

/// The resolved generic-dust quads for one frame. Mutates the pool exactly
/// like the C#: a dust outside the cull rect and a fully dark one are
/// deactivated.
pub(crate) fn plan(
    pool: &mut DustPool,
    lookups: &assets::Lookups,
    light: &LightMap,
    brightness: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    globals: &DustDrawGlobals,
    rng: &mut impl DustRng,
) -> Vec<DustQuad> {
    plan_capped(
        pool,
        lookups,
        light,
        brightness,
        camera,
        zoom,
        screen,
        globals,
        rng,
        DUST_SENTINEL as i32,
    )
}

/// [`plan`] with the C# `Main.maxDustToDraw` slot cap (`:39885` — the
/// gfx-quality value, `Main.cs:17341-17348`).
#[allow(clippy::too_many_arguments)]
fn plan_capped(
    pool: &mut DustPool,
    lookups: &assets::Lookups,
    light: &LightMap,
    brightness: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    globals: &DustDrawGlobals,
    rng: &mut impl DustRng,
    max_dust_to_draw: i32,
) -> Vec<DustQuad> {
    // The live quad count is a few dozen in normal play; one allocation per
    // pass (not one per dust).
    let mut out = Vec::with_capacity(64);
    // `:39885`: the C# walks `i < Main.maxDustToDraw` (6000, scaled down by
    // gfx quality — `Main.cs:17341-17348`), the same cap `rain::draw_splashes`
    // takes (`rain.rs:1858-1859`, a18-dd1-1).
    let limit = (max_dust_to_draw.max(0) as usize).min(DUST_SENTINEL);
    for i in 0..limit {
        plan_slot(
            pool,
            i,
            lookups,
            light,
            brightness,
            camera,
            zoom,
            screen,
            globals,
            rng,
            &mut out,
        );
    }
    out
}

/// One slot of the generic pass (the `Main.DrawDust` loop body,
/// `Main.cs:39896-40090`): appends the slot's quads to `out` and applies the
/// C# pool mutations (cull kill, `Color.Black` kill). `draw.rs` calls this
/// from the single slot-ordered `DrawDust` walk so the generic dust shares the
/// C# slot order with the four specialised families; a slot those families own
/// ([`handled_elsewhere`]) is skipped here (the cart sparks keep their cull).
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_slot(
    pool: &mut DustPool,
    i: usize,
    lookups: &assets::Lookups,
    light: &LightMap,
    brightness: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    globals: &DustDrawGlobals,
    rng: &mut impl DustRng,
    out: &mut Vec<DustQuad>,
) {
    let to_screen = |p: Vec2| {
        [
            (p.x - camera.x) * zoom + screen.x * 0.5,
            (p.y - camera.y) * zoom + screen.y * 0.5,
        ]
    };
    // `:39881`: the wide cull rect off `Main.screenPosition` — the UNSCALED
    // view top-left (`Camera.cs:8-10`: `screenPosition = Center -
    // UnscaledSize * 0.5f`, no zoom term; `SpriteViewMatrix` zooms about the
    // screen centre), so the box is zoom-independent. `rain::draw_splashes`
    // uses the same `camera - screen * 0.5` (`rain.rs:1854`).
    let cull = crate::rain::splash_cull_rect(camera - screen * 0.5, screen);
    let d = *pool.slot(i);
    if !d.active {
        return;
    }
    if handled_elsewhere(d.dust_type) {
        // The four specialised passes own their drawing, but `minecart::draw`
        // has no cull rect of its own (`minecart.rs:1858-1957`), so the
        // C# else-kill (`Main.cs:40087-40090`) would never fire for the cart
        // sparks. `minecart::draw_with_brightness` now applies the same
        // cull BEFORE drawing them (`dust_in_cull_rect`), so an off-screen
        // spark is never drawn; this pass keeps the kill for direct callers.
        if matches!(d.dust_type, 213 | 260 | 211 | 107) && !dust_in_cull_rect(d.position, cull) {
            pool.slot_mut(i).active = false;
        }
        return;
    }
    // `:39896` + `:40087-40090`: outside the rect → deactivate, no draw.
    if !dust_in_cull_rect(d.position, cull) {
        pool.slot_mut(i).active = false;
        return;
    }
    let Some(uv) = lookups.dust_uv(d.frame_x, d.frame_y, d.frame_w as u32, d.frame_h as u32)
    else {
        return;
    };
    let start = out.len();
    // A07-0046 / `:39899-39912`: `dust.shader` -> the fx dye slot (`0` = null
    // shader or a non-dye item, `GameShaders.Armor.GetShaderFromItemId`).
    let dye = if d.shader != 0 {
        crate::dye::shader_id_for(d.shader)
    } else {
        0
    };
        let t = d.dust_type;
        // `:39913-40034` — the trail arms, before the main sprite.
        if (130..=134).contains(&t) {
            let tint = trail_tint(&d, light, brightness, globals, rng);
            push_trail(out, &to_screen, &d, uv, tint, 0.3, 4.0, zoom);
        } else if t == 278 {
            let tint = trail_tint(&d, light, brightness, globals, rng);
            push_trail(out, &to_screen, &d, uv, tint, 0.3, 4.0, zoom);
        } else if (219..=223).contains(&t) && d.fade_in == 0.0 {
            let tint = trail_tint(&d, light, brightness, globals, rng);
            push_trail(out, &to_screen, &d, uv, tint, 0.3, 4.0, zoom);
        } else if t == 264 && d.fade_in == 0.0 {
            // `:39979-39989`: the tint is dimmed by 0.3 and the overlay pass
            // re-derives from that dimmed colour.
            let base = trail_tint(&d, light, brightness, globals, rng);
            let dimmed = crate::render::special_tiles::xna_scale_color(
                [base.r, base.g, base.b, base.a],
                0.3,
            );
            let tint = Color::new(dimmed[0], dimmed[1], dimmed[2], dimmed[3]);
            // `:39973-39975`: the 264 clamp is the same `if (num4 > 10f)`
            // comparison, so a NaN count makes the loop run zero times.
            let mut num = (d.velocity.x.abs() + d.velocity.y.abs()) * 10.0;
            if num > 10.0 {
                num = 10.0;
            }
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
                // The C# draws the `GetColor` overlay unconditionally
                // (`:39987-39988`); a fully transparent result changes no
                // pixel under alpha blending.
                out.push(quad_at(
                    anchor,
                    size,
                    uv,
                    second,
                    d.rotation,
                    5.0 * scale * zoom,
                ));
                j += 1;
            }
        } else if (t == 226 || t == 272) && d.fade_in == 0.0 {
            // `:39991-40014`: `GetAlpha`, then the `customData is Color`
            // arm's `GetColor` overlay (`:40007-40011`).
            let mut tint = trail_tint(&d, light, brightness, globals, rng);
            // A05-0017 / Main.cs:40007: gate on the real `customData is Color`
            // marker, NOT the spawn colour (e.g. StormLightningParticle's 226
            // dust has `color` but no `Color` customData).
            if d.custom_color.is_some() {
                tint = tr_core::dust_table::get_color(&d, tint);
            }
            push_trail(out, &to_screen, &d, uv, tint, 0.3, 4.0, zoom);
        } else if t == 331 && d.fade_in == 0.0 {
            // `:40015-40034`: `color3 = GetColor(GetAlpha(White))`.
            let white = Color::WHITE;
            let tint = tr_core::dust_table::get_color(
                &d,
                tr_core::dust_table::get_alpha_with_globals(&d, white, globals, rng),
            );
            push_trail(out, &to_screen, &d, uv, tint, 0.3, 4.0, zoom);
        }

        // `:40035-40040` — the light, the white overrides, `GetAlpha`.
        let mut new_color = light_bytes(light, d.position, brightness);
        if matches!(t, 6 | 15 | 59..=64) {
            new_color = Color::WHITE;
        }
        // `Dust.cs:2704-2753`: 157 reads `Main.mouseTextColor`, 327 draws
        // THREE `Main.rand.NextFloat()` at the DRAW pass when `!dayTime`.
        // Both arms live in the globals entry, so the stream matches the C#.
        let alpha = tr_core::dust_table::get_alpha_with_globals(&d, new_color, globals, rng);
        let scale = tr_core::dust_table::get_visual_scale(&d);
        let rot = tr_core::dust_table::get_visual_rotation(&d);
        let size = [
            d.frame_w as f32 * scale * zoom,
            d.frame_h as f32 * scale * zoom,
        ];
        let anchor = to_screen(d.position);
        if t == 331 {
            // `:40045-40069`: the four `±2` halo copies take
            // `GetAlpha(dust.color)`, then the white centre copy. The C# adds
            // `zero` to the world position (`:40050-40068`) and scales it by
            // the sprite transform, so the offset is `±2 * zoom` screen px.
            let halo =
                tr_core::dust_table::get_alpha_with_globals(&d, d.color, globals, rng);
            for off in [[2.0f32, 0.0], [-2.0, 0.0], [0.0, 2.0], [0.0, -2.0]] {
                out.push(quad_at(
                    [anchor[0] + off[0] * zoom, anchor[1] + off[1] * zoom],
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
            // `:40070-40081`: the base quad plus the `GetColor` overlay when
            // the spawn colour is non-zero and the overlay survives.
            out.push(quad_at(anchor, size, uv, alpha, rot, 4.0 * scale * zoom));
            if d.color != Color::default() {
                let overlay = tr_core::dust_table::get_color(&d, alpha);
                if overlay != Color::default() {
                    out.push(quad_at(anchor, size, uv, overlay, rot, 4.0 * scale * zoom));
                }
            }
        }
        // `:40082-40085`: `newColor == Color.Black` deactivates.
        if alpha == Color::new(0, 0, 0, 255) {
            pool.slot_mut(i).active = false;
        }
        // A07-0046: the C# `dust.shader.Apply(null)` covers every draw of the
        // slot (trail arms, halo, base + `GetColor` overlay), so tag them all.
        if dye != 0 {
            for q in &mut out[start..] {
                q.dye = dye;
            }
        }
}

/// The pass: plan then push. Same signature shape as the other dust draws,
/// plus the `GetAlpha` globals (`mouseTextColor`/dayTime/disco), the draw
/// pass's `Main.rand` stream (types 157/327 read them) and the
/// `Main.maxDustToDraw` slot cap (`:39885`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    pool: &mut DustPool,
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    light: &LightMap,
    brightness: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    globals: &DustDrawGlobals,
    rng: &mut impl DustRng,
    max_dust_to_draw: i32,
) {
    for q in plan_capped(
        pool,
        lookups,
        light,
        brightness,
        camera,
        zoom,
        screen,
        globals,
        rng,
        max_dust_to_draw,
    ) {
        // A07-0046 / `Main.cs:39899-39912`: a shader-bearing dust goes through
        // the fx dye channel, everything else stays on the plain rotated quad.
        if q.dye != 0 {
            r.push_fx_sprite_dye(q.pos, q.size, q.uv, q.color, q.rotation, q.dye);
        } else {
            r.push_fx_sprite_rot(q.pos, q.size, q.uv, q.color, q.rotation);
        }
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

    /// The globals snapshot the C# draw pass reads (`Main.mouseTextColor`,
    /// `Main.dayTime`, `Main.Disco*`).
    fn globals() -> DustDrawGlobals {
        DustDrawGlobals {
            mouse_text_color: 225,
            day_time: true,
            disco_rgb: [255, 0, 0],
        }
    }

    /// A lit `LightMap`: an open-sky world (`world_surface` below the probe
    /// tile) so `Lighting.GetColor` reads full sky light at `CAMERA`'s tile
    /// `(100, 95)` — the C# seam replaced the old empty-map full-bright arm.
    fn lit_light() -> LightMap {
        let mut w = tr_core::World::new("dust".into(), 128, 128);
        w.world_surface = 120.0;
        LightMap::compute(
            &w,
            0,
            0,
            127,
            127,
            &tr_core::lighting::LightParams::default(),
        )
    }

    /// The default planning call: the stand-in sheet, lit map, zoom 1, a
    /// fresh draw-pass RNG.
    fn plan_at(pool: &mut DustPool) -> Vec<DustQuad> {
        plan(
            pool,
            &lookups(),
            &lit_light(),
            tr_core::lighting::GLOBAL_BRIGHTNESS,
            CAMERA,
            1.0,
            SCREEN,
            &globals(),
            &mut tr_core::unified_random::UnifiedRandom::new(1),
        )
    }

    /// A `DustRng` that counts `NextFloat` draws and replays fixed samples.
    struct CountRng {
        samples: Vec<f32>,
        draws: usize,
    }
    impl DustRng for CountRng {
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

    #[test]
    fn a_previously_undrawn_type_draws_a_sprite_quad() {
        // Types 1/2/3 had no draw arm before this pass.
        for t in [1, 2, 3] {
            let mut pool = pool_with(t);
            let q = plan_at(&mut pool);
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
            let q = plan_at(&mut pool);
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
        let q = plan_at(&mut pool);
        assert!(q.is_empty());
        assert!(!pool.slot(0).active, "the else arm deactivates (`:40089`)");
        // 500 px left of the camera is inside the slack box and still draws.
        let mut pool = pool_with(1);
        pool.slot_mut(0).position = Vec2::new(CAMERA.x - 500.0, CAMERA.y);
        assert_eq!(plan_at(&mut pool).len(), 1);
    }

    #[test]
    fn the_spawn_colour_adds_the_overlay_quad() {
        let mut pool = pool_with(1);
        // A transparent spawn colour: one quad.
        let one = plan_at(&mut pool);
        assert_eq!(one.len(), 1);
        // A bright spawn colour: the `GetColor` overlay rides on top.
        let mut pool = pool_with(1);
        pool.slot_mut(0).color = Color::new(255, 0, 0, 255);
        let two = plan_at(&mut pool);
        assert_eq!(two.len(), 2);
        assert_ne!(two[0].color, two[1].color);
    }

    #[test]
    fn the_trail_arm_draws_before_the_main_sprite() {
        // Type 130: abs(vx)+abs(vy) = 2 → 0.6*10 = 6 trail copies, then the
        // main quad. The copies step back along the velocity.
        let mut pool = pool_with(130);
        pool.slot_mut(0).velocity = Vec2::new(1.0, 1.0);
        let q = plan_at(&mut pool);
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
        let q = plan_at(&mut pool);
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
        // The `:40082-40085` arm only deactivates `Color.Black` (alpha 255);
        // the default `GetAlpha` at alpha 0 under a lit sample keeps alpha 255
        // and the white sky light, so the dust stays alive.
        let mut pool = pool_with(1);
        let q = plan_at(&mut pool);
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].color, [1.0, 1.0, 1.0, 1.0]);
        assert!(pool.slot(0).active);
        assert_eq!(live_type(&pool, 1), 1);
        // A sample outside the processed light area (an empty map) reads zero
        // (`LightingEngine.cs:68-77`): `Lighting.GetColor` packs `Color.Black`,
        // the quad is drawn and the black kill deactivates the slot.
        let mut dark = pool_with(1);
        let q = plan(
            &mut dark,
            &lookups(),
            &LightMap::default(),
            tr_core::lighting::GLOBAL_BRIGHTNESS,
            CAMERA,
            1.0,
            SCREEN,
            &globals(),
            &mut tr_core::unified_random::UnifiedRandom::new(1),
        );
        assert_eq!(q.len(), 1, "the quad is drawn before the kill");
        assert_eq!(q[0].color, [0.0, 0.0, 0.0, 1.0]);
        assert!(!dark.slot(0).active, "Color.Black deactivates (`:40082-40085`)");
        assert_eq!(live_type(&dark, 1), 0);
    }

    #[test]
    fn the_157_arm_reads_mouse_text_color() {
        // Dust.cs:2704-2728: type 157 takes the `mouseTextColor` pulse
        // (`mouseTextColor = 225 → num7 = 0.65 → 215 + 50 = 215`, alpha 65).
        let mut pool = pool_with(157);
        let g = DustDrawGlobals {
            mouse_text_color: 225,
            day_time: true,
            disco_rgb: [0; 3],
        };
        let mut rng = CountRng {
            samples: vec![0.0],
            draws: 0,
        };
        let q = plan(
            &mut pool,
            &lookups(),
            &LightMap::default(),
            1.0,
            CAMERA,
            1.0,
            SCREEN,
            &g,
            &mut rng,
        );
        assert_eq!(q.len(), 1);
        let expected = [
            215.0 / 255.0,
            215.0 / 255.0,
            215.0 / 255.0,
            65.0 / 255.0,
        ];
        assert_eq!(q[0].color, expected);
        assert_eq!(rng.draws, 0, "157 draws no Main.rand");
    }

    #[test]
    fn the_327_night_arm_draws_three_floats_and_keeps_one_quad() {
        // Dust.cs:2735-2753: at night the draw-pass arm takes THREE
        // `Main.rand.NextFloat()`; the drawn quad count is unchanged (the
        // verbatim `(int)(sum) * 255` quirk leaves the colour alone).
        let mut pool = pool_with(327);
        let g = DustDrawGlobals {
            mouse_text_color: 255,
            day_time: false,
            disco_rgb: [255, 128, 0],
        };
        let mut rng = CountRng {
            samples: vec![0.5, 0.25, 0.75],
            draws: 0,
        };
        let q = plan(
            &mut pool,
            &lookups(),
            &lit_light(),
            1.0,
            CAMERA,
            1.0,
            SCREEN,
            &g,
            &mut rng,
        );
        assert_eq!(rng.draws, 3, "three NextFloat draws");
        assert_eq!(q.len(), 1, "one sprite quad");
        assert_eq!(q[0].color, [1.0, 1.0, 1.0, 1.0]);
        // By day the same type must not touch the stream.
        let mut pool = pool_with(327);
        let mut rng = CountRng {
            samples: vec![0.5],
            draws: 0,
        };
        let day = DustDrawGlobals {
            day_time: true,
            ..g
        };
        let q = plan(
            &mut pool,
            &lookups(),
            &lit_light(),
            1.0,
            CAMERA,
            1.0,
            SCREEN,
            &day,
            &mut rng,
        );
        assert_eq!(rng.draws, 0, "dayTime falls to the pure formula");
        assert_eq!(q.len(), 1);
    }

    #[test]
    fn the_cull_rect_is_zoom_independent() {
        // `Camera.cs:8-10` (`screenPosition = Center - UnscaledSize * 0.5f`)
        // + `SpriteViewMatrix.Rebuild`: the world→screen map zooms about the
        // screen centre, so `screenPosition` carries NO zoom term and the
        // `:39881` box starts at `camera - screen/2` at every zoom. A dust
        // 1500 world px left of the camera is inside the true box and outside
        // the old `camera - screen * 0.5 / zoom` one (a18-dd1-1).
        let mut pool = pool_with(1);
        pool.slot_mut(0).position = Vec2::new(CAMERA.x - 1500.0, CAMERA.y);
        let q = plan(
            &mut pool,
            &lookups(),
            &lit_light(),
            tr_core::lighting::GLOBAL_BRIGHTNESS,
            CAMERA,
            2.0,
            SCREEN,
            &globals(),
            &mut tr_core::unified_random::UnifiedRandom::new(1),
        );
        assert_eq!(q.len(), 1, "the zoom-independent box still contains it");
        assert!(pool.slot(0).active);
        // The zoom-divided box (`camera - screen/4` at zoom 2) would have
        // culled it at `x = 100` and deactivated the slot.
        let mut pool = pool_with(1);
        pool.slot_mut(0).position = Vec2::new(CAMERA.x - 2500.0, CAMERA.y);
        let culled = plan(
            &mut pool,
            &lookups(),
            &lit_light(),
            tr_core::lighting::GLOBAL_BRIGHTNESS,
            CAMERA,
            2.0,
            SCREEN,
            &globals(),
            &mut tr_core::unified_random::UnifiedRandom::new(1),
        );
        assert!(culled.is_empty(), "past the left edge of the wide box");
        assert!(!pool.slot(0).active);
    }

    #[test]
    fn two_frames_do_not_double_the_cart_cull() {
        // The cart sparks are drawn by `minecart::draw`, but the C# else-kill
        // (`Main.cs:40087-40090`) still applies; this pass enforces it for
        // them. Two frames leave the off-screen slot inactive (not re-drawn).
        let mut pool = pool_with(213);
        pool.slot_mut(0).position = Vec2::new(CAMERA.x + 2000.0, CAMERA.y);
        let _ = plan_at(&mut pool);
        assert!(!pool.slot(0).active);
        let _ = plan_at(&mut pool);
        assert!(!pool.slot(0).active);
    }

    #[test]
    fn a05_0017_226_trail_overlay_follows_custom_color_marker() {
        // `Main.cs:40007-40011`: the 226 trail `GetColor` overlay is gated on
        // `customData is Color`, NOT on the spawn colour. A StormLightningParticle
        // 226 dust has a non-zero `color` but no `Color` customData, so its
        // trail keeps the plain `GetAlpha` tint (no extra overlay colour).
        let mut pool = pool_with(226);
        {
            let d = pool.slot_mut(0);
            d.fade_in = 0.0;
            d.velocity = Vec2::new(1.0, 0.0);
            d.color = Color::new(255, 0, 0, 255);
            d.custom_color = None;
        }
        let plain = plan_at(&mut pool);
        assert_eq!(plain.len(), 5, "3 trail copies + base + overlay");
        // Type 226/272/228 `GetAlpha` returns alpha 25 (`Dust.cs:2676-2685`).
        assert_eq!(
            plain[0].color,
            [1.0, 1.0, 1.0, 25.0 / 255.0],
            "no customData marker"
        );
        assert_eq!(plain[2].color, plain[0].color);

        // With the real `Color` customData marker the trail tint gets `GetColor`.
        pool.slot_mut(0).custom_color = Some(Color::new(255, 0, 0, 255));
        let marked = plan_at(&mut pool);
        assert_eq!(marked.len(), 5);
        assert_eq!(
            marked[0].color,
            [1.0, 0.0, 0.0, 25.0 / 255.0],
            "customData is Color"
        );
        assert_eq!(marked[2].color, marked[0].color);
    }

    /// A07-0046 / `Main.cs:39899-39912`: a dust whose `Dust::shader` carries a
    /// dye item id draws every quad of its slot (trail copies, base sprite and
    /// `GetColor` overlay) through the fx dye channel; a plain dust keeps
    /// `dye == 0`, a non-dye shader item stays plain, and both push sites
    /// (`dust_draw::draw`, the live slot loop in `draw.rs`) emit the dye push.
    #[test]
    fn a07_0046_shader_dye_rides_every_quad_and_both_push_sites() {
        let setup = |shader: u16| {
            let mut pool = pool_with(130);
            {
                let d = pool.slot_mut(0);
                d.velocity = Vec2::new(1.0, 1.0);
                d.color = Color::new(255, 0, 0, 255);
                d.shader = shader;
            }
            pool
        };
        // Plain dust: the trail copies, the base quad (and the overlay) are undyed.
        let plain = plan_at(&mut setup(0));
        assert!(plain.len() >= 7, "6 trail copies + base (+ overlay)");
        assert!(plain.iter().all(|q| q.dye == 0));

        // Red Dye (1007) resolves to a nonzero fx dye slot on every quad.
        let expected = crate::dye::shader_id_for(1007);
        assert_ne!(expected, 0, "1007 is a dye item");
        let dyed = plan_at(&mut setup(1007));
        assert_eq!(dyed.len(), plain.len());
        assert!(
            dyed.iter().all(|q| q.dye == expected),
            "trail + base + overlay all dyed"
        );

        // A non-dye item id (`GetShaderFromItemId` returns null in C#) is plain.
        assert_eq!(crate::dye::shader_id_for(89), 0);
        let not_a_dye = plan_at(&mut setup(89));
        assert!(not_a_dye.iter().all(|q| q.dye == 0));

        // A second, dyed slot in the same pass tags only its own quads.
        let mut mixed_pool = setup(0);
        {
            let d = mixed_pool.slot_mut(1);
            d.active = true;
            d.dust_type = 1;
            d.position = CAMERA;
            d.scale = 1.0;
            d.frame_x = 10;
            d.frame_y = 0;
            d.frame_w = 8;
            d.frame_h = 8;
            d.shader = 1007;
        }
        let mixed = plan_at(&mut mixed_pool);
        assert_eq!(mixed.len(), plain.len() + 1);
        assert!(mixed[..plain.len()].iter().all(|q| q.dye == 0), "plain slot untouched");
        assert!(
            mixed[plain.len()..].iter().all(|q| q.dye == expected),
            "only the dyed slot carries its dye"
        );

        // Both push sites branch on `q.dye` to `push_fx_sprite_dye`.
        let raw = include_str!("dust_draw.rs").replace("\r\n", "\n");
        let draw_fn = &raw[raw.find("pub(crate) fn draw(").unwrap()..];
        let draw_fn = &draw_fn[..draw_fn.find("#[cfg(test)]").unwrap()];
        assert!(draw_fn.contains("r.push_fx_sprite_dye("));
        let live = include_str!("app/frame/draw.rs").replace("\r\n", "\n");
        let push = &live[live.find("crate::dust_draw::plan_slot(").unwrap()..];
        let push = &push[..push.find("rain.draw_sparkles(").unwrap()];
        assert!(push.contains("renderer.push_fx_sprite_dye("));
    }
}
