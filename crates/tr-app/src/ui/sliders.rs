//! The settings slider chrome: `IngameOptions.DrawValueBar`
//! (`IngameOptions.cs:1564-1606`) and the `Main.DrawMenu` HSL colour-slider block
//! (`Main.cs:52489-52668`) — the shared controls of the volume / parallax screens
//! and the cursor / border colour screens.
//!
//! Like the rest of `ui/`, every draw reads the sheets from `Lookups` `Option`s: a
//! missing sheet draws nothing, so `Lookups::default()` renders a blank frame.
//! The drag state is mutated inside the same pass that draws (Review Focus 1):
//! [`draw_color_sliders`] draws each row (gradient/blips/highlight/knob) from
//! the stored bar values and only then applies that row's drag update, matching
//! `Main.cs:52520-52656` (the knob trails the drag by one frame like vanilla).

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::color;
use super::{in_rect, in_rect_strict};
use crate::assets;

/// `TextureAssets.ColorBar` (`IngameOptions.cs:1570`), decoded 178x16 — the
/// value-bar track and the sat/lum/alpha rows of the colour menus.
pub const BAR_W: f32 = 178.0;
pub const BAR_H: f32 = 16.0;
/// `TextureAssets.ColorBlip` (`IngameOptions.cs:1582`), decoded 2x8 — one
/// gradient segment.
pub const BLIP_W: f32 = 2.0;
pub const BLIP_H: f32 = 8.0;
/// `TextureAssets.ColorSlider` (`IngameOptions.cs:1594`), decoded 11x25 — the knob.
pub const KNOB_W: f32 = 11.0;
pub const KNOB_H: f32 = 25.0;
/// `IngameOptions.cs:1576` (`int num = 167`) and `Main.cs:52500` (`num55 = 167`).
/// The consumers loop it differently: the value bar runs
/// `for (num4 = 0f; num4 < (float)num; num4++)` (`IngameOptions.cs:1579`) — 167
/// blips — while the HSL rows run `num <= num55` (`Main.cs:52549`, `:52588`,
/// `:52627`) — 168 blips.
pub const BLIPS: i32 = 167;
/// `Main.cs:52525` — the knob rides `(Hue.Width() - 2) * bar` on the HSL sliders.
pub const HUE_TRAVEL: f32 = 176.0; // Hue.Width() - 2

/// `Main.OurFavoriteColor = new Color(255, 231, 69)` (`Main.cs:892`): the
/// hover-highlight tint.
const OUR_FAVORITE_COLOR: [u8; 4] = [255, 231, 69, 255];

/// XNA `Color.Lerp(Color.Black, Color.White, percent)` (`Utils.cs:102-105`):
/// every channel `(byte)(255f * percent)` **truncated**, alpha 255.
pub fn color_lerp_black_to_white(percent: f32) -> [u8; 4] {
    // C#'s `(byte)` of a float wraps modulo 256 (ECMA-335 `conv.u1`), so the
    // emulation casts through a signed integer like `color::mul`.
    let c = ((255.0f32 * percent) as i64) as u8;
    [c, c, c, 255]
}

/// `IngameOptions.DrawValueBar` geometry (`IngameOptions.cs:1571-1573`): the
/// bar's right edge sits on `right_x`, vertically centred on `center_y`.
/// Returns `(rect, hit)` — `hit` is `rectangle.Inflate((int)(-5f*scale), 0)`
/// (`IngameOptions.cs:1584`). The menu screens draw at scale 1
/// (`Main.cs:52921`); the in-game window draws at 0.75
/// (`IngameOptions.cs:126`'s `float scale = 0.75f`) — use
/// [`value_bar_rects_at`] for that one.
pub fn value_bar_rects(right_x: f32, center_y: f32) -> ([f32; 4], [f32; 4]) {
    value_bar_rects_at(right_x, center_y, 1.0)
}

/// [`value_bar_rects`] at the C#'s `scale` (`DrawValueBar`'s second argument):
/// `vector = (Width, Height) * scale` (`IngameOptions.cs:1571`). After
/// `valuePosition.X -= (int)vector.X` (`:1572`), the rect is
/// `((int)valuePosition.X, (int)valuePosition.Y - (int)vector.Y / 2,
/// (int)vector.X, (int)vector.Y)` (`:1573`) — the Y term truncates the centre
/// first and then int-divides the truncated height by 2 — and the hit rect is
/// `Inflate((int)(-5f * scale), 0)` (`:1584`).
pub fn value_bar_rects_at(right_x: f32, center_y: f32, scale: f32) -> ([f32; 4], [f32; 4]) {
    let w = (BAR_W * scale) as i32 as f32;
    let h = (BAR_H * scale) as i32 as f32;
    let x = (right_x - w) as i32 as f32;
    let y = ((center_y as i32) - (h as i32) / 2) as f32;
    let rect = [x, y, w, h];
    let inflate = (5.0 * scale) as i32 as f32;
    let hit = [rect[0] + inflate, rect[1], rect[2] - inflate * 2.0, rect[3]];
    (rect, hit)
}

/// `IngameOptions.cs:1595-1605` over the *post-Inflate* rectangle: `:1584`
/// mutates the bar rect with `Inflate((int)(-5f*scale), 0)` (X + 5, W - 10)
/// before the read, so the caller passes the drawn (uninflated) `rect` and this
/// divides over the hit geometry — `(mouseX - rect.X) / rect.Width` while the
/// mouse is inside it (both edges inclusive per `Main.mouseX >= rectangle.X &&
/// Main.mouseX <= rectangle.X + rectangle.Width`), 0 left of it, 1 right of it.
/// The scale-1 menu form; the in-game window's 0.75 bars use
/// [`value_bar_value_at`].
pub fn value_bar_value(rect: [f32; 4], mouse_x: f32) -> f32 {
    value_bar_value_at(rect, mouse_x, 1.0)
}

/// [`value_bar_value`] at the bar's draw scale — the divisor is the inflated
/// hit rect (`IngameOptions.cs:1584`), not the drawn one.
pub fn value_bar_value_at(rect: [f32; 4], mouse_x: f32, scale: f32) -> f32 {
    // `rectangle.Inflate((int)(-5f * scale), 0)` (`IngameOptions.cs:1584`).
    let inflate = (5.0 * scale) as i32 as f32;
    let x = rect[0] + inflate;
    let w = rect[2] - inflate * 2.0;
    // The clamp reproduces the C# branch chain exactly: inside [x, x + w] the
    // ratio already lies in [0, 1]; left of x it is negative (C# returns 0f),
    // right of x + w it exceeds 1 (C# returns 1f).
    ((mouse_x - x) / w).clamp(0.0, 1.0)
}

/// Knob centre (`IngameOptions.cs:1594`, drawn with the sheet's centre as
/// origin): `(rect.x + 5 + 167*value, rect.y + 8)` at scale 1.
pub fn value_bar_knob(rect: [f32; 4], value: f32) -> [f32; 2] {
    value_bar_knob_at(rect, value, 1.0)
}

/// [`value_bar_knob`] at the draw scale: `num2 = rect.X + 5f*scale`,
/// `num3 = rect.Y + 4f*scale` (`:1577-1578`), the knob at
/// `(num2 + 167f*scale*perc, num3 + 4f*scale)` (`:1594`).
pub fn value_bar_knob_at(rect: [f32; 4], value: f32, scale: f32) -> [f32; 2] {
    let num2 = rect[0] + 5.0 * scale;
    let num3 = rect[1] + 4.0 * scale;
    [num2 + BLIPS as f32 * scale * value, num3 + 4.0 * scale]
}

/// Draws one value bar: the ColorBar sheet, `BLIPS` ColorBlips in
/// `color_lerp_black_to_white(i/167)` — the C# loop `for (num4 = 0f; num4 <
/// (float)num; num4++)` with `num = 167` (`IngameOptions.cs:1576-1582`) draws 167
/// blips, not 168 — the `Slider_Highlight` overlay tinted `OurFavoriteColor`
/// while the mouse is inside the hit box (`IngameOptions.cs:1585-1593`), then
/// the ColorSlider knob. The menu screens' scale-1 form
/// (`Main.cs:52921` passes `1f`); the in-game window uses
/// [`draw_value_bar_at`] with its 0.75 scale.
// Drawn by the volume (26) and parallax (28) screens (`menu.rs`).
pub fn draw_value_bar(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    right_x: f32,
    center_y: f32,
    value: f32,
    mouse: Vec2,
) {
    draw_value_bar_at(r, lookups, right_x, center_y, value, mouse, 1.0, color_lerp_black_to_white);
}

/// [`draw_value_bar`] at the C#'s `scale` with its `colorMethod`
/// (`DrawValueBar(sb, scale, perc, lockState, colorMethod)`,
/// `IngameOptions.cs:1564-1594`): the blips ride `colorMethod(num4 / 167)`
/// (`:1581-1582`), the sheets scale with `scale`, and the knob's origin is the
/// scaled sheet centre. `lockState` stays 0 here; the keybind slider rows use
/// [`draw_value_bar_with_lock`] for the locked/dim highlight overrides.
#[allow(clippy::too_many_arguments)]
pub fn draw_value_bar_at(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    right_x: f32,
    center_y: f32,
    value: f32,
    mouse: Vec2,
    scale: f32,
    color_method: impl Fn(f32) -> [u8; 4],
) {
    draw_value_bar_with_lock(
        r,
        lookups,
        right_x,
        center_y,
        value,
        mouse,
        scale,
        color_method,
        0,
    );
}

/// [`draw_value_bar_at`] with `DrawValueBar`'s `lockState` (`:1564`,
/// `:1586-1593`): `2` suppresses the hover highlight, `1` forces it on. The
/// keybind slider rows pass their `num2` (`UIKeybindingSliderItem.cs:83`); every
/// other caller leaves it 0.
#[allow(clippy::too_many_arguments)]
pub fn draw_value_bar_with_lock(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    right_x: f32,
    center_y: f32,
    value: f32,
    mouse: Vec2,
    scale: f32,
    color_method: impl Fn(f32) -> [u8; 4],
    lock_state: i32,
) {
    let (rect, hit) = value_bar_rects_at(right_x, center_y, scale);
    // `sb.Draw(value, rectangle, Color.White)` (`IngameOptions.cs:1575`).
    if let Some(uv) = lookups.hud_uv(lookups.ui_color_bar.as_ref()) {
        r.push_ui_sprite([rect[0], rect[1]], [rect[2], rect[3]], uv, [1.0; 4]);
    }
    // The gradient blips (`IngameOptions.cs:1576-1583`): one per step, starting
    // `5f*scale` in and `4f*scale` down, each `BLIP * scale` in size.
    if let Some(uv) = lookups.hud_uv(lookups.ui_color_blip.as_ref()) {
        for i in 0..BLIPS {
            let c = color_method(i as f32 / BLIPS as f32);
            r.push_ui_sprite(
                [rect[0] + 5.0 * scale + i as f32 * scale, rect[1] + 4.0 * scale],
                [BLIP_W * scale, BLIP_H * scale],
                uv,
                color::tint(c),
            );
        }
    }
    // `TextureAssets.ColorHighlight` over the whole bar while hovered
    // (`IngameOptions.cs:1585-1593`) — the inclusive-`Rectangle.Contains` test,
    // with `lockState`'s two overrides.
    let mut flag = in_rect(mouse, hit);
    if lock_state == 2 {
        flag = false;
    }
    if flag || lock_state == 1 {
        if let Some(uv) = lookups.hud_uv(lookups.ui_slider_highlight.as_ref()) {
            r.push_ui_sprite(
                [rect[0], rect[1]],
                [rect[2], rect[3]],
                uv,
                color::tint(OUR_FAVORITE_COLOR),
            );
        }
    }
    // `TextureAssets.ColorSlider`, centre origin (`IngameOptions.cs:1594`).
    if let Some(uv) = lookups.hud_uv(lookups.ui_color_slider.as_ref()) {
        let centre = value_bar_knob_at(rect, value, scale);
        r.push_ui_sprite(
            [centre[0] - KNOB_W * scale / 2.0, centre[1] - KNOB_H * scale / 2.0],
            [KNOB_W * scale, KNOB_H * scale],
            uv,
            [1.0; 4],
        );
    }
}

/// The four HSL sliders of the colour menus (`Main.DrawMenu`, `Main.cs:52489-52668`).
/// `h`/`s`/`l`/`a` mirror `Main.hBar`/`sBar`/`lBar`/`aBar`; the `-1f` "unseeded"
/// sentinel and the `rgbToHsl(selColor)` seeding live with the menu state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HslBars {
    pub h: f32,
    pub s: f32,
    pub l: f32,
    pub a: f32,
}

/// Bar tops: `num9`, `num9+26`, `num9+52`, `num9+78` (`Main.cs:52498`, `:52547`,
/// `:52581`, `:52623`). Index 3 is the alpha bar (menuMode 252 only).
pub fn color_slider_tops(top: f32) -> [f32; 4] {
    [top, top + 26.0, top + 52.0, top + 78.0]
}

/// Bar left edge: `screenWidth / 2 - TextureAssets.Hue.Width() / 2`
/// (`Main.cs:52499`) — both operands are ints, so the divisions truncate
/// before the float cast (`int num54 = screenWidth / 2 - TextureAssets.Hue.Width() / 2;`).
pub fn color_slider_left(screen_w: f32) -> f32 {
    ((screen_w as i32) / 2 - (BAR_W as i32) / 2) as f32
}

/// Hit box: the bar rect inflated by 4 px on every side (`Main.cs:52521` and the
/// row twins `:52555`, `:52594`, `:52633`:
/// `mouseX > num53 - 4 && mouseX < num53 + Hue.Width() + 4 && ...`).
pub fn color_slider_hit(left: f32, top: f32) -> [f32; 4] {
    [left - 4.0, top - 4.0, BAR_W + 8.0, BAR_H + 8.0]
}

/// Knob top-left (`Main.cs:52525` and the sBar/lBar/aBar twins `:52559`,
/// `:52598`, `:52637`): the 3-arg
/// `SpriteBatch.Draw` has a zero origin and the C# int-divides the sheet sizes
/// *before* the float cast — `ColorSlider.Width()/2 = 5`,
/// `ColorSlider.Height()/2 = 12`, `Hue.Height()/2 = 8` — so the offset is
/// `(left + HUE_TRAVEL*t - 5.0, top - 12.0 + 8.0)`, not the float halves.
pub fn color_slider_knob(left: f32, top: f32, t: f32) -> [f32; 2] {
    // `(float)(TextureAssets.ColorSlider.Width() / 2)` and friends
    // (`Main.cs:52525`): integer division (5, 12, 8), then the cast.
    [
        left + HUE_TRAVEL * t - (KNOB_W as i32 / 2) as f32,
        top - (KNOB_H as i32 / 2) as f32 + (BAR_H as i32 / 2) as f32,
    ]
}

/// Whether one colour-slider row takes the mouse: it strictly hovers the row's
/// hit box while no grab is held, or it holds the grab ((hover && grab == 0) ||
/// grab == id — `Main.cs:52521`, `:52555`, `:52594`, `:52633`). The strict
/// four-side comparison is `ui::in_rect_strict` (`Main.cs:52521`'s open-on-
/// every-edge test), unlike the value bar's inclusive `Rectangle.Contains`.
fn bar_active(left: f32, top: f32, id: u8, mouse: Vec2, grab: u8) -> bool {
    (in_rect_strict(mouse, color_slider_hit(left, top)) && grab == 0) || grab == id
}

/// The dragged 0..1 value of a row: `(mouseX - num53) / Hue.Width()`, clamped
/// (`Main.cs:52533-52543` and the row twins).
fn bar_value(left: f32, mouse_x: f32) -> f32 {
    ((mouse_x - left) / BAR_W).clamp(0.0, 1.0)
}

/// The drag half of the HSL block (`Main.cs:52489-52668`) as one pure pass,
/// kept standalone so the grab semantics stay testable without a GPU (the draw
/// wrapper [`draw_color_sliders`] runs the same per-row logic while drawing).
/// Also drives the `menu.rs` colour-screen tests, which compose it with the
/// seeding and recompose steps around this function.
///
/// Releasing the button clears the sticky grab (`Main.cs:52491-52495`); while it
/// is down, an active row takes the grab (1 hue, 2 sat, 3 lum, 4 alpha) and
/// follows the mouse. Hue/sat/lum require `flag7 && !blockMouse` (flag7 =
/// mouseLeft && !UsingGamepad, `Main.cs:52480`, `:52530`/`:52564`/`:52603`),
/// alpha requires `mouseLeft && !blockMouse` (`:52642`). The luminosity grab
/// re-floors the stored value with `lum_floor` — 0.15 for menuMode 25, 0.0 for
/// 252 (`Main.cs:52583-52587`): `l = t * (1 - floor) + floor`
/// (`Main.cs:52606-52616`). Returns the four `Slider_Highlight` flags.
#[allow(clippy::too_many_arguments)]
#[allow(dead_code)] // pure state half kept for the tests; `draw_color_sliders` inlines the per-row order
pub(crate) fn color_sliders_update(
    screen_w: f32,
    top: f32,
    bars: &mut HslBars,
    lum_floor: f32,
    alpha_bar: bool,
    mouse: Vec2,
    mouse_down: bool,
    using_gamepad: bool,
    block_mouse: bool,
    grab: &mut u8,
) -> [bool; 4] {
    let left = color_slider_left(screen_w);
    let tops = color_slider_tops(top);
    if !mouse_down {
        // `if (!Main.mouseLeft) { grabColorSlider = 0; blockMouse = false; }`
        // (`Main.cs:52491-52495`).
        *grab = 0;
    }
    // `flag7 = mouseLeft && !PlayerInput.UsingGamepad` (`Main.cs:52480`);
    // hue/sat/lum grab under `flag7 && !blockMouse` (`:52530`/`:52564`/`:52603`),
    // alpha under `mouseLeft && !blockMouse` (`:52642`).
    let rows_down = mouse_down && !using_gamepad && !block_mouse;
    let alpha_down = mouse_down && !block_mouse;
    let mut highlight = [false; 4];

    // Hue — grab 1 (`Main.cs:52521-52545`).
    highlight[0] = bar_active(left, tops[0], 1, mouse, *grab);
    if highlight[0] && rows_down {
        *grab = 1;
        bars.h = bar_value(left, mouse.x);
    }
    // Saturation — grab 2 (`Main.cs:52555-52579`).
    highlight[1] = bar_active(left, tops[1], 2, mouse, *grab);
    if highlight[1] && rows_down {
        *grab = 2;
        bars.s = bar_value(left, mouse.x);
    }
    // Luminosity — grab 3, re-floored (`Main.cs:52594-52618`).
    highlight[2] = bar_active(left, tops[2], 3, mouse, *grab);
    if highlight[2] && rows_down {
        *grab = 3;
        bars.l = bar_value(left, mouse.x) * (1.0 - lum_floor) + lum_floor;
    }
    // Alpha — grab 4, only while the alpha bar shows (`Main.cs:52633-52657`).
    if alpha_bar {
        highlight[3] = bar_active(left, tops[3], 4, mouse, *grab);
        if highlight[3] && alpha_down {
            *grab = 4;
            bars.a = bar_value(left, mouse.x);
        }
    }
    highlight
}

/// Draws the hue bar, the saturation and luminosity blip bars and (when
/// `alpha_bar`) the alpha bar whose blips are `hsl_to_rgb(h,s,l,255) * (i/167)`
/// (`Main.cs:52626-52631`, XNA `Color * float` truncation -> `color::mul`).
/// Hover/grab mirror `grabColorSlider` (`Main.cs:52489-52668`): `grab` holds
/// 1 hue, 2 sat, 3 lum, 4 alpha while the button is down; 0 otherwise.
/// `lum_floor` is 0.15 for menuMode 25 and 0.0 for 252 (`Main.cs:52583-52587`):
/// the knob maps `(l - floor) / (1 - floor)` and a grab stores
/// `l = t * (1 - floor) + floor`. Grabs follow C#'s gates: hue/sat/lum under
/// `flag7 && !blockMouse` (flag7 = mouseLeft && !UsingGamepad, `Main.cs:52480`,
/// `:52530`/`:52564`/`:52603`), alpha under `mouseLeft && !blockMouse`
/// (`:52642`); `block_mouse` is the caller's `Main.blockMouse` latch (armed on
/// the page change, cleared by the caller on release inside the colour screen).
// Consumed by the cursor / border colour screens (`menu.rs`). Returns the
// four highlight flags (W4-g23: the menu's `focusColor` wiring reads them —
// the flags ARE the `Main.focusColor = 1/2/3/4` conditions, `Main.cs:52528`
// /`:52562`/`:52601`/`:52640`), so the caller never re-runs the update pass.
// Each row is drawn from the current bar value and its drag update applied
// afterwards (`Main.cs:52520-52545` hue, `:52548-52579` sat, `:52582-52618`
// lum, `:52621-52657` alpha), so the knob lags the drag by one frame like C#.
#[allow(clippy::too_many_arguments)]
pub fn draw_color_sliders(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen_w: f32,
    top: f32,
    bars: &mut HslBars,
    lum_floor: f32,
    alpha_bar: bool,
    mouse: Vec2,
    mouse_down: bool,
    using_gamepad: bool,
    block_mouse: bool,
    grab: &mut u8,
) -> [bool; 4] {
    let left = color_slider_left(screen_w);
    let tops = color_slider_tops(top);
    let hl = color::tint(OUR_FAVORITE_COLOR);
    let knob_uv = lookups.hud_uv(lookups.ui_color_slider.as_ref());
    let bar_uv = lookups.hud_uv(lookups.ui_color_bar.as_ref());
    let blip_uv = lookups.hud_uv(lookups.ui_color_blip.as_ref());
    let highlight_uv = lookups.hud_uv(lookups.ui_slider_highlight.as_ref());

    if !mouse_down {
        // `if (!Main.mouseLeft) { grabColorSlider = 0; blockMouse = false; }`
        // (`Main.cs:52491-52495`).
        *grab = 0;
    }
    // `flag7 = mouseLeft && !PlayerInput.UsingGamepad` (`Main.cs:52480`);
    // hue/sat/lum grab under `flag7 && !blockMouse` (`:52530`/`:52564`/`:52603`),
    // alpha under `mouseLeft && !blockMouse` (`:52642`).
    let rows_down = mouse_down && !using_gamepad && !block_mouse;
    let alpha_down = mouse_down && !block_mouse;
    let mut highlight = [false; 4];

    // Hue row (`Main.cs:52520-52545`): the `Hue` gradient and the knob from
    // the stored `hBar`, then the hover/grab update that writes `hBar`.
    highlight[0] = bar_active(left, tops[0], 1, mouse, *grab);
    if let Some(uv) = lookups.hud_uv(lookups.ui_hue.as_ref()) {
        r.push_ui_sprite([left, tops[0]], [BAR_W, BAR_H], uv, [1.0; 4]);
    }
    if highlight[0] {
        if let Some(uv) = highlight_uv {
            r.push_ui_sprite([left, tops[0]], [BAR_W, BAR_H], uv, hl);
        }
    }
    if let Some(uv) = knob_uv {
        let k = color_slider_knob(left, tops[0], bars.h);
        r.push_ui_sprite([k[0], k[1]], [KNOB_W, KNOB_H], uv, [1.0; 4]);
    }
    if highlight[0] && rows_down {
        *grab = 1;
        bars.h = bar_value(left, mouse.x);
    }

    // Saturation row (`Main.cs:52548-52579`): blips use the updated hue with
    // the stored saturation/luminosity; the knob uses the stored `sBar`, then
    // the row's drag update writes `sBar`.
    highlight[1] = bar_active(left, tops[1], 2, mouse, *grab);
    draw_blip_bar(
        r,
        bar_uv,
        blip_uv,
        highlight_uv,
        hl,
        left,
        tops[1],
        highlight[1],
        bars.s,
        knob_uv,
        |i| color::hsl_to_rgb(bars.h as f64, blip_step(i), bars.l as f64, 255),
    );
    if highlight[1] && rows_down {
        *grab = 2;
        bars.s = bar_value(left, mouse.x);
    }

    // Luminosity row (`Main.cs:52582-52618`): blips use the updated h/s, the
    // knob maps the stored (floored) `lBar`, then the drag update re-floors it.
    highlight[2] = bar_active(left, tops[2], 3, mouse, *grab);
    let knob_t = (bars.l - lum_floor) / (1.0 - lum_floor);
    draw_blip_bar(
        r,
        bar_uv,
        blip_uv,
        highlight_uv,
        hl,
        left,
        tops[2],
        highlight[2],
        knob_t,
        knob_uv,
        |i| color::hsl_to_rgb(bars.h as f64, bars.s as f64, blip_step(i), 255),
    );
    if highlight[2] && rows_down {
        *grab = 3;
        bars.l = bar_value(left, mouse.x) * (1.0 - lum_floor) + lum_floor;
    }

    // Alpha row (`Main.cs:52621-52657`, menuMode 252 only): blips use the
    // updated h/s/l, the knob the stored `aBar`, then the drag update.
    if alpha_bar {
        highlight[3] = bar_active(left, tops[3], 4, mouse, *grab);
        draw_blip_bar(
            r,
            bar_uv,
            blip_uv,
            highlight_uv,
            hl,
            left,
            tops[3],
            highlight[3],
            bars.a,
            knob_uv,
            |i| {
                color::mul(
                    color::hsl_to_rgb(bars.h as f64, bars.s as f64, bars.l as f64, 255),
                    blip_step(i) as f32,
                )
            },
        );
        if highlight[3] && alpha_down {
            *grab = 4;
            bars.a = bar_value(left, mouse.x);
        }
    }
    highlight
}

/// `(float)num / (float)num54` of the C# blip loops (`Main.cs:52551` and the row
/// twins). C# `hslToRgb` takes `float` parameters (`Main.cs:49226`), so the
/// ratio is computed in `f32` exactly as upstream and only widened to the `f64`
/// parameters of the Rust `color::hsl_to_rgb` port at the call sites.
fn blip_step(i: i32) -> f64 {
    (i as f32 / BLIPS as f32) as f64
}

/// One blip-bar row (`Main.cs:52548-52579` and the twins): the ColorBar sheet,
/// the `0..=167` gradient blips 5 px in / 4 px down, the highlight overlay while
/// active, then the knob. `blip_color` colors the i-th blip.
#[allow(clippy::too_many_arguments)]
fn draw_blip_bar(
    r: &mut SpriteRenderer,
    bar_uv: Option<[f32; 4]>,
    blip_uv: Option<[f32; 4]>,
    highlight_uv: Option<[f32; 4]>,
    hl: [f32; 4],
    left: f32,
    top: f32,
    highlight: bool,
    knob_t: f32,
    knob_uv: Option<[f32; 4]>,
    blip_color: impl Fn(i32) -> [u8; 4],
) {
    if let Some(uv) = bar_uv {
        r.push_ui_sprite([left, top], [BAR_W, BAR_H], uv, [1.0; 4]);
    }
    if let Some(uv) = blip_uv {
        for i in 0..=BLIPS {
            r.push_ui_sprite(
                [left + 5.0 + i as f32, top + 4.0],
                [BLIP_W, BLIP_H],
                uv,
                color::tint(blip_color(i)),
            );
        }
    }
    if highlight {
        if let Some(uv) = highlight_uv {
            r.push_ui_sprite([left, top], [BAR_W, BAR_H], uv, hl);
        }
    }
    if let Some(uv) = knob_uv {
        let k = color_slider_knob(left, top, knob_t);
        r.push_ui_sprite([k[0], k[1]], [KNOB_W, KNOB_H], uv, [1.0; 4]);
    }
}

/// `UISliderBase` (`GameContent/UI/Elements/UISliderBase.cs:5-36`),
/// research/18b row 52 (W4-d83): the shared lock/aim statics every slider
/// reads. The C# keeps two `static UIElement` pointers; the port keys them
/// by the caller's slider id (`Option<usize>`, `None` = null). The
/// `char_creation.rs` HSL bars already mirror the same pair for their three
/// bars (`CurrentLockedSlider` at `:172`, the `!Main.mouseLeft` release at
/// `:1183`); this is the element-level form the vertical sliders (row 57)
/// and any future slider share.
///
/// A08-0383: standalone census/test port, NOT called by production code — the
/// live Journey slider (`app/journey_clicks.rs::journey_tick`, the one mounted
/// bar + a boolean `slider_lock`) and the char-creation HSL bars
/// (`ui/char_creation.rs`, `hsl_grab` 1..=3) run the same GetUsageLevel /
/// lock machine inline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SliderLocks {
    /// `CurrentLockedSlider` (`UISliderBase.cs:13`).
    pub locked: Option<usize>,
    /// `CurrentAimedSlider` (`:15`).
    pub aimed: Option<usize>,
}

/// `GetUsageLevel`'s three states (`UISliderBase.cs:7-11`).
pub const USAGE_NOT_SELECTED: i32 = 0;
pub const USAGE_SELECTED_AND_LOCKED: i32 = 1;
pub const USAGE_OTHER_ELEMENT_IS_LOCKED: i32 = 2;

impl SliderLocks {
    /// `GetUsageLevel` (`:17-29`): this slider locked → 1; another locked →
    /// 2; none → 0.
    pub fn usage_level(&self, id: usize) -> i32 {
        if self.locked == Some(id) {
            USAGE_SELECTED_AND_LOCKED
        } else if self.locked.is_some() {
            USAGE_OTHER_ELEMENT_IS_LOCKED
        } else {
            USAGE_NOT_SELECTED
        }
    }

    /// `EscapeElements` (`:31-35`): both statics null — the Escape key's
    /// release (`UIColoredSlider`/`UIVerticalSlider` call it).
    pub fn escape_elements(&mut self) {
        self.locked = None;
        self.aimed = None;
    }
}

/// `UIVerticalSlider` (`GameContent/UI/Elements/UIVerticalSlider.cs:9-142`),
/// research/18b row 57 (W4-d83): the vertical volume-style slider — a
/// spliced `ColorBar` frame (5/4/4/4 depths) around a `MagicPixel` column
/// that fills bottom-up, with a white knob line at the fill's top edge.
/// The lock/aim machine rides [`SliderLocks`] (row 52); the two hover sound
/// latches (`_soundedUsage`, `_alreadyHovered`) are independent one-shots.
///
/// A08-0383: standalone census/test port, NOT wired — `app/journey_clicks.rs`
/// inlines this state machine for the single mounted bar. The returned
/// `really_mouse_overed` is the C#'s `_slideGamepadAction` trigger (`:75-78`),
/// which is a no-op in the port: that action reads only
/// `PlayerInput.GamepadThumbstickLeft` (`UILinksInitializer.HandleSliderVerticalInput`,
/// `CreativePowers.cs:291-299`) and the port has no gamepad input layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VerticalSlider {
    /// `FillPercent` (`:11`) — refreshed from the getter every draw (`:47`).
    pub fill_percent: f32,
    /// `FilledColor = Main.OurFavoriteColor` (`:13`) — (255, 231, 69).
    pub filled_color: [u8; 4],
    /// `EmptyColor = Color.Black` (`:15`).
    pub empty_color: [u8; 4],
    /// `_isReallyMouseOvered` (`:23`) — the raw hit, refreshed by the bar
    /// pass (`:109`); the gamepad action reads it (`:75-78`).
    pub really_mouse_overed: bool,
    /// `_soundedUsage` (`:25`) — the keyboard-slide one-shot (`:60-69`).
    sounded_usage: bool,
    /// `_alreadyHovered` (`:27`) — the bar-hover one-shot (`:123-134`).
    already_hovered: bool,
}

impl Default for VerticalSlider {
    fn default() -> Self {
        Self {
            fill_percent: 0.0,
            filled_color: OUR_FAVORITE_COLOR,
            empty_color: [0, 0, 0, 255],
            really_mouse_overed: false,
            sounded_usage: false,
            already_hovered: false,
        }
    }
}

/// The bar's geometry (`UIVerticalSlider.cs:85-108`), all int rects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VerticalBarRects {
    /// The spliced `ColorBar` frame — the element rect, depths
    /// left=5 right=4 top=4 bottom=4 (`:86-87`, the `Rectangle(5,4,4,4)`
    /// reads X/Width/Y/Height).
    pub frame: [i32; 4],
    /// The inner column (`:88-92`): X += 5, Width -= 9 (rectangle2.Right),
    /// Y += 4, Height -= 8 (rectangle2.Bottom) — the Right/Bottom are the
    /// *edges*, not the widths, so the insets are asymmetric.
    pub inner: [i32; 4],
    /// The filled part (`:96-99`): height = `(int)(inner.H * FillPercent)`,
    /// y pushed down by the empty remainder — the fill grows **upward**.
    pub filled: [i32; 4],
    /// The knob line (`:100-104`): `CenteredRectangle((filled.Center.X + 1,
    /// filled.Top), (filled.W + 16, 4))` (`Utils.cs:961-964` float form),
    /// then a Black copy inflated (2, 2) under the White one.
    pub knob: [i32; 4],
    /// The hit rect (`:107-108`): the inner column inflated (4, 0).
    pub hit: [i32; 4],
}

impl VerticalSlider {
    /// `DrawValueBarDynamicWidth`'s geometry (`:85-108`). `rect` is the
    /// element's `ToRectangle()` (already truncated).
    pub fn bar_rects(&self, rect: [i32; 4]) -> VerticalBarRects {
        let inner = [
            rect[0] + 5,          // `:89` rectangle2.Left = 5
            rect[1] + 4,          // `:91` rectangle2.Top = 4
            rect[2] - 9,          // `:90` rectangle2.Right = 5 + 4
            rect[3] - 8,          // `:92` rectangle2.Bottom = 4 + 4
        ];
        let fill_h = (inner[3] as f32 * self.fill_percent) as i32; // `:97`
        let filled = [inner[0], inner[1] + inner[3] - fill_h, inner[2], fill_h]; // `:98`
        // `:100` — `Rectangle.Center` is `X + Width / 2` in **integer**
        // division (XNA), then +1; CenteredRectangle's float form
        // (`Utils.cs:961-964`) truncates each part after the halving.
        let center_x = (filled[0] + filled[2] / 2 + 1) as f32;
        let knob_w = filled[2] + 16;
        let knob = [
            (center_x - knob_w as f32 / 2.0) as i32,
            (filled[1] as f32 - 4.0 / 2.0) as i32,
            knob_w,
            4,
        ];
        VerticalBarRects {
            frame: rect,
            inner,
            filled,
            knob,
            hit: [inner[0] - 4, inner[1], inner[2] + 8, inner[3]], // `:108` Inflate(4, 0)
        }
    }

    /// One `DrawSelf` pass (`:39-79` + `:107-140`). `id` is this slider's
    /// key in the shared [`SliderLocks`]; `mouse` the screen pointer;
    /// `mouse_left` = `Main.mouseLeft`, `mouse_left_trigger` =
    /// `PlayerInput.Triggers.Current.MouseLeft`, `ignore_mouse` =
    /// `PlayerInput.IgnoreMouseInterface`, `ignores_interaction` = the
    /// element's `IgnoresMouseInteraction`. Returns
    /// `(slide_value, hover_sound, usage_sound, gamepad_action)`:
    /// `slide_value` is the keyboard action's argument (`Some` fires it),
    /// the two bools are the one-shot `PlaySound(12)` requests, and
    /// `gamepad_action` fires `_slideGamepadAction` (`:75-78`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_frame(
        &mut self,
        id: usize,
        locks: &mut SliderLocks,
        rect: [i32; 4],
        mouse: [f32; 2],
        mouse_left: bool,
        mouse_left_trigger: bool,
        using_gamepad: bool,
        ignore_mouse: bool,
        ignores_interaction: bool,
        fill_value: f32,
    ) -> (Option<f32>, bool, bool, bool) {
        locks.aimed = None; // `:41`
        if !mouse_left || ignore_mouse {
            locks.locked = None; // `:42-45`
        }
        self.fill_percent = fill_value; // `:47`
        let rects = self.bar_rects(rect);
        // `:109` — the raw hit: Rectangle.Contains on the truncated point.
        let mx = mouse[0] as i32;
        let my = mouse[1] as i32;
        let h = rects.hit;
        self.really_mouse_overed =
            mx >= h[0] && mx < h[0] + h[2] && my >= h[1] && my < h[1] + h[3] && !ignore_mouse;
        let mut flag = self.really_mouse_overed;
        if ignores_interaction {
            flag = false; // `:110-113`
        }
        let usage = locks.usage_level(id);
        if usage == USAGE_OTHER_ELEMENT_IS_LOCKED {
            flag = false; // `:115-118`
        }
        if usage == USAGE_SELECTED_AND_LOCKED {
            flag = true; // `:119-122`
        }
        // The bar-hover one-shot (`:123-134`).
        let mut hover_sound = false;
        if flag || usage == USAGE_SELECTED_AND_LOCKED {
            if !self.already_hovered {
                hover_sound = true; // `:125-128`
            }
            self.already_hovered = true;
        } else {
            self.already_hovered = false;
        }
        // The value (`:135-139`): GetLerpValue(bottom, top, mouseY, clamped)
        // — bottom-up, so the top of the column reads 1; `Main.mouseY` is the
        // int pointer (`my`), not the fractional f32.
        let mut slide_value = None;
        let bar_set = if flag {
            let from = (rects.inner[1] + rects.inner[3]) as f32; // Bottom
            let to = rects.inner[1] as f32; // Top
            let t = ((my as f32 - from) / (to - from)).clamp(0.0, 1.0);
            slide_value = Some(t);
            true
        } else {
            false
        };
        // `:54-70` — the aim/lock + keyboard action with its own one-shot.
        let mut usage_sound = false;
        if locks.locked == Some(id) || bar_set {
            locks.aimed = Some(id); // `:56`
            if mouse_left_trigger && !using_gamepad && locks.locked == Some(id) {
                if !self.sounded_usage {
                    usage_sound = true; // `:60-63`
                }
                self.sounded_usage = true;
            } else {
                self.sounded_usage = false; // `:66-69`
                slide_value = None; // the action only fires in that arm (`:57-59`)
            }
        }
        if locks.aimed.is_some() && locks.locked.is_none() {
            locks.locked = locks.aimed; // `:71-74`
        }
        (
            slide_value,
            hover_sound,
            usage_sound,
            self.really_mouse_overed, // `:75-78`
        )
    }
}

// --- UIColoredSlider's missing halves (W4-d81 census row 20) --------------------
//
// The bar/knob/value geometry + the CurrentAimed/CurrentLocked latch are
// pre-landed in `char_creation` (`hsl_slider_rects`/`hsl_slider_knob`/
// `hsl_sliders_update`, `UIColoredSlider.cs:46-171` over the HSL menu); these
// port the element's own drawPosition offset, the usage-level gates and the
// two sound latches. The `IngameOptions.DrawValueBar` chrome above is the
// settings-screen twin, not this element.
//
// A08-0383: standalone census/test helpers, NOT wired — the production HSL
// bars and pitch bar live in `ui/char_creation.rs` (`draw_hsl_menu`,
// `hsl_slider_row_update`, `voice_pitch_update`), which already model
// GetUsageLevel 0/1/2 and the lock-1 hover override inline. The C#
// `_slideGamepadAction` (`UIColoredSlider.cs:108-111`) reads only
// `PlayerInput.GamepadThumbstickLeft` (`HandleSliderHorizontalInput`) and is
// a no-op without the gamepad input layer the port does not have.

/// `DrawSelf`'s drawPosition (`UIColoredSlider.cs:54`, `:85`): the bar's
/// right edge sits at `dimensions.X + dimensions.Width - 10`, its centre at
/// `dimensions.Y + 10 + 8` (`num = 8f`, `:54`).
pub fn colored_slider_bar_anchor(dims: [f32; 4]) -> [f32; 2] {
    [dims[0] + dims[2] - 10.0, dims[1] + 10.0 + 8.0] // `:85`
}

/// `GetUsageLevel`'s hover override (`UIColoredSlider.cs:60-68`): usage 2
/// (gamepad-locked elsewhere) forces the hover off, usage 1 (this slider is
/// the gamepad aim) forces it on, usage 0 keeps `IsMouseHovering`.
pub fn colored_slider_hover(usage_level: i32, is_mouse_hovering: bool) -> bool {
    match usage_level {
        2 => false, // `:61-64`
        1 => true,  // `:65-68`
        _ => is_mouse_hovering,
    }
}

/// `DrawValueBar`'s in-bar hit rectangle (`UIColoredSlider.cs:119-133`):
/// the bar is built as an int `Rectangle` (`(int)drawPosition`, `(int)vector`),
/// then `num = rect.X + 5*scale`, `num2 = rect.Y + 4*scale`, and
/// `(num - 2, num2, rect.W - 4, rect.H - 8)` — the scale-1 form the HSL rows
/// draw at (`char_creation::hsl_slider_rects` pins the same pair).
pub fn colored_slider_hit_rect(rect: [f32; 4]) -> [f32; 4] {
    let r = [
        rect[0] as i32 as f32,
        rect[1] as i32 as f32,
        rect[2] as i32 as f32,
        rect[3] as i32 as f32,
    ]; // `:119` — the int `Rectangle`
    [r[0] + 5.0 - 2.0, r[1] + 4.0, r[2] - 4.0, r[3] - 8.0] // `:130-133`
}

/// `DrawValueBar`'s highlight gate (`UIColoredSlider.cs:134-143`): the
/// `ColorHighlight` overlay (and the `_alreadyHovered` sound-12 edge) fires
/// when the mouse is in the hit rect OR `lockMode == 1` — but never under
/// `IgnoresMouseInteraction` or `lockMode == 2` (`:135-142` clear the hover
/// first; the lock-1 arm still draws, `:143`).
pub fn colored_slider_highlight(
    mouse_in_bar: bool,
    ignores_mouse: bool,
    lock_mode: i32,
) -> bool {
    let mut flag = mouse_in_bar; // `:134`
    if ignores_mouse {
        flag = false; // `:135-138`
    }
    if lock_mode == 2 {
        flag = false; // `:139-142`
    }
    flag || lock_mode == 1 // `:143`
}

/// `DrawValueBar`'s `wasInBar` + returned value (`UIColoredSlider.cs:156-170`):
/// under `IgnoresMouseInteraction` no knob draws and `wasInBar` stays false;
/// inside the hit rect's x-range the value is `(mouseX - rect.X) / rect.Width`
/// and `wasInBar` mirrors the (gated) hover flag; outside, 0 left / 1 right.
/// `mouse_x` is truncated like C#'s int `Main.mouseX`.
/// Returns `(value, was_in_bar)`.
pub fn colored_slider_read(
    hit: [f32; 4],
    mouse_x: f32,
    hover_flag: bool,
    ignores_mouse: bool,
) -> (f32, bool) {
    let mouse_x = mouse_x as i32 as f32; // `Main.mouseX` is an int
    if ignores_mouse {
        // `:157` skips the knob + in-bar arm; `:166-170` still clamps.
        return (if hit[0] >= mouse_x { 0.0 } else { 1.0 }, false);
    }
    if mouse_x >= hit[0] && mouse_x <= hit[0] + hit[2] {
        // `:160-164` — both edges inclusive.
        return ((mouse_x - hit[0]) / hit[2], hover_flag);
    }
    if hit[0] >= mouse_x {
        return (0.0, false); // `:166-169`
    }
    (1.0, false) // `:170`
}

/// `DrawSelf`'s usage-sound latch (`UIColoredSlider.cs:87-103`): while the
/// mouse trigger is held (no gamepad) on the locked slider, the keyboard
/// action fires every frame but sound 12 only on the first (`_soundedUsage`);
/// any other frame clears the latch. Returns whether to play.
pub fn colored_slider_usage_sound(
    trigger_held: bool,
    using_gamepad: bool,
    is_locked: bool,
    sounded_usage: &mut bool,
) -> bool {
    if trigger_held && !using_gamepad && is_locked {
        let play = !*sounded_usage; // `:93-97`
        *sounded_usage = true; // `:97`
        play
    } else {
        *sounded_usage = false; // `:99-102`
        false
    }
}

// --- UIColoredSliderSimple (W4-d81 census row 21) --------------------------------
//
// The bestiary completion bar is its one consumer (`bestiary::progress_bar_rect`
// + the draw's flat fill — the spliced frame + insets stay the documented
// stand-in until adoption).

/// The ctor's default colours (`UIColoredSliderSimple.cs:11-13`):
/// `FilledColor = Main.OurFavoriteColor`, `EmptyColor = Color.Black`.
pub const SIMPLE_SLIDER_FILLED_DEFAULT: [u8; 4] = OUR_FAVORITE_COLOR; // `:11`
pub const SIMPLE_SLIDER_EMPTY_DEFAULT: [u8; 4] = [0, 0, 0, 255]; // `:13`

/// `DrawValueBarDynamicWidth`'s inner fill rects (`UIColoredSliderSimple.cs:
/// 20-37`): `GetDimensions().ToRectangle()` (`:23`) truncates the layout
/// dims to ints; the spliced frame's corner box is `(5, 4, 4, 4)` (`:24`), and the
/// fill rect insets by its Left/Right/Top/Bottom — `X += 5, Width -= 9,
/// Y += 4, Height -= 8` (`:26-30`, `rectangle2.Right = 9`, `Bottom = 8`).
/// The filled rect is the same with `Width = (int)(Width * FillPercent)`
/// (`:34-35`, truncating). Returns `(empty_rect, filled_rect)`.
pub fn simple_slider_fill_rects(dims: [f32; 4], fill_percent: f32) -> ([f32; 4], [f32; 4]) {
    let d = [
        dims[0] as i32 as f32,
        dims[1] as i32 as f32,
        dims[2] as i32 as f32,
        dims[3] as i32 as f32,
    ]; // `:23` — `ToRectangle()` truncates X/Y/W/H
    let inner = [d[0] + 5.0, d[1] + 4.0, d[2] - 9.0, d[3] - 8.0]; // `:26-30`
    let filled = [inner[0], inner[1], (inner[2] * fill_percent) as i32 as f32, inner[3]]; // `:35`
    (inner, filled)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bar geometry (`UIVerticalSlider.cs:85-108`): a 20×100 rect at
    /// (100, 50) insets to (105, 54, 11, 92) — the Right/Bottom edge reads
    /// make it -9/-8, not -8/-8; a 0.5 fill takes the bottom 46 px; the
    /// knob centres on the fill top +1 with the float truncation.
    #[test]
    fn the_vertical_bar_insets_by_edges_and_fills_upward() {
        let mut s = VerticalSlider::default();
        assert_eq!(s.filled_color, [255, 231, 69, 255]);
        s.fill_percent = 0.5;
        let r = s.bar_rects([100, 50, 20, 100]);
        assert_eq!(r.inner, [105, 54, 11, 92]);
        assert_eq!(r.filled, [105, 54 + 46, 11, 46], "the fill sits at the bottom");
        // Center.X = 105 + 11/2 = 110 (int halves) + 1 = 111; knob w = 27,
        // x = (int)(111 - 13.5) = 97; y = fillTop - 2 = 98.
        assert_eq!(r.knob, [97, 98, 27, 4]);
        assert_eq!(r.hit, [101, 54, 19, 92]);
        s.fill_percent = 1.0;
        assert_eq!(s.bar_rects([100, 50, 20, 100]).filled, [105, 54, 11, 92]);
        s.fill_percent = 0.0;
        assert_eq!(s.bar_rects([100, 50, 20, 100]).filled[3], 0);
    }

    /// The lock machine + one-shots (`UIVerticalSlider.cs:39-79`,
    /// `:107-140`): a fresh in-hit hover sounds once and grabs the lock;
    /// the locked slider fires the keyboard action (with its own one-shot)
    /// even outside the hit; the value reads bottom-up clamped.
    #[test]
    fn the_vertical_slider_grabs_locks_and_sounds_once() {
        let mut s = VerticalSlider::default();
        let mut locks = SliderLocks::default();
        let rect = [100, 50, 20, 100];
        // Hover mid-column (y=100), mouse held: hover sound, lock grab, no
        // keyboard action yet (the lock did not exist at the arm's check).
        let (v, hover, usage, gp) =
            s.draw_frame(0, &mut locks, rect, [110.0, 100.0], true, true, false, false, false, 0.25);
        assert!(hover, "the first hover sounds (`:125-128`)");
        assert!(!usage);
        assert!(v.is_none());
        assert!(gp);
        assert_eq!(locks.locked, Some(0));
        assert_eq!(s.fill_percent, 0.25, "the getter refresh (`:47`)");
        // Second frame, still held: no hover sound; the keyboard action
        // fires with its own one-shot. Value = (146-100)/(146-54) = 0.5.
        let (v, hover, usage, _) =
            s.draw_frame(0, &mut locks, rect, [110.0, 100.0], true, true, false, false, false, 0.25);
        assert!(!hover);
        assert!(usage, "the first sliding frame sounds (`:60-63`)");
        assert_eq!(v, Some(0.5));
        // Fractional pointer: C#'s int `Main.mouseY` truncates 100.9 to 100,
        // so the lerp still reads 0.5 (not 0.5107).
        let (v, _, _, _) =
            s.draw_frame(0, &mut locks, rect, [110.0, 100.9], true, true, false, false, false, 0.25);
        assert_eq!(v, Some(0.5));
        let (v, _, usage, _) =
            s.draw_frame(0, &mut locks, rect, [110.0, 100.0], true, true, false, false, false, 0.25);
        assert!(!usage, "the usage latch holds");
        assert_eq!(v, Some(0.5));
        // Locked but pointer far away: flag forced true by usage 1, the
        // value clamps to the top (1.0 above the column).
        let (v, _, _, gp) =
            s.draw_frame(0, &mut locks, rect, [500.0, 0.0], true, true, false, false, false, 0.25);
        assert_eq!(v, Some(1.0), "clamped GetLerpValue (`:135`)");
        assert!(!gp, "the raw hit is false out there");
        // Release: the lock drops, everything re-arms.
        let (v, _, _, _) =
            s.draw_frame(0, &mut locks, rect, [500.0, 0.0], false, false, false, false, false, 0.25);
        assert!(v.is_none());
        assert_eq!(locks.locked, None);
    }

    /// `GetUsageLevel`/`EscapeElements` (`UISliderBase.cs:17-35`): own lock
    /// → 1, other lock → 2, free → 0; escape clears both statics.
    #[test]
    fn the_slider_locks_report_the_three_usage_levels() {
        let mut locks = SliderLocks::default();
        assert_eq!(locks.usage_level(0), USAGE_NOT_SELECTED);
        locks.locked = Some(0);
        locks.aimed = Some(1);
        assert_eq!(locks.usage_level(0), USAGE_SELECTED_AND_LOCKED);
        assert_eq!(locks.usage_level(1), USAGE_OTHER_ELEMENT_IS_LOCKED);
        locks.escape_elements();
        assert_eq!(locks.locked, None);
        assert_eq!(locks.aimed, None);
        assert_eq!(locks.usage_level(0), USAGE_NOT_SELECTED);
    }

    // Expected values derived from `IngameOptions.cs:1564-1606` /
    // `Main.cs:52489-52668` / `Utils.cs:102-105` — never from this code.

    #[test]
    fn color_lerp_black_to_white_truncates_every_channel() {
        assert_eq!(color_lerp_black_to_white(0.0), [0, 0, 0, 255]);
        // 255 * (84/167) = 128.26 -> (byte) 128: truncated, not rounded.
        assert_eq!(color_lerp_black_to_white(84.0 / 167.0), [128, 128, 128, 255]);
        assert_eq!(color_lerp_black_to_white(1.0), [255, 255, 255, 255]);
    }

    #[test]
    fn value_bar_rects_match_the_ingame_options_geometry() {
        // valuePosition.X -= width, Y - height/2 (`IngameOptions.cs:1571-1573`);
        // hit = Inflate(-5, 0) (`:1584`).
        let (rect, hit) = value_bar_rects(797.0, 332.0);
        assert_eq!(rect, [619.0, 324.0, 178.0, 16.0]);
        assert_eq!(hit, [624.0, 324.0, 168.0, 16.0]);
        // Odd truncated height: `(int)valuePosition.Y - (int)vector.Y / 2`
        // (`IngameOptions.cs:1573`) truncates the centre first, then
        // int-divides the truncated height by 2. Scale 0.7: h = (int)11.2 = 11,
        // y = 332 - 11/2 = 327 (not trunc(332 - 5.5) = 326).
        let (rect, hit) = value_bar_rects_at(797.0, 332.0, 0.7);
        assert_eq!(rect, [673.0, 327.0, 124.0, 11.0]);
        assert_eq!(hit, [676.0, 327.0, 118.0, 11.0]);
    }

    #[test]
    fn value_bar_value_divides_over_the_inflated_hit_rect() {
        let (rect, _) = value_bar_rects(797.0, 332.0);
        // `IngameOptions.cs:1584` inflates the drawn rect to X = 624, W = 168
        // before `:1595-1605` divide, so the hit geometry is the divisor.
        // Centre: (708 - 624) / 168 = 0.5.
        assert_eq!(value_bar_value(rect, 708.0), 0.5, "708 = 624 + 84");
        // The inflated slope, not the drawn one: 666 is 42 px into the hit box
        // (0.25), not 47 px into the drawn bar ((666-619)/178 ~= 0.264).
        assert_eq!(value_bar_value(rect, 666.0), 0.25);
        // Both hit edges are inclusive (`Main.mouseX >= rectangle.X &&
        // Main.mouseX <= rectangle.X + rectangle.Width`).
        assert_eq!(value_bar_value(rect, 624.0), 0.0);
        assert_eq!(value_bar_value(rect, 792.0), 1.0);
        // Positional clamp outside the hit box (`IngameOptions.cs:1595-1605`):
        // left of X reads 0 (619 is the drawn left edge), right of X + W reads 1.
        assert_eq!(value_bar_value(rect, 619.0), 0.0);
        assert_eq!(value_bar_value(rect, 797.0), 1.0);
        assert_eq!(value_bar_value(rect, 100.0), 0.0);
        assert_eq!(value_bar_value(rect, 1000.0), 1.0);
    }

    #[test]
    fn value_bar_knob_rides_the_167_blip_travel() {
        let (rect, _) = value_bar_rects(797.0, 332.0);
        // Centre = (rect.x + 5 + 167*0.5, rect.y + 8) = 619 + 5 + 83.5.
        // (The plan table's literal "[703.0, 332.0]" contradicts its own
        // "619+5+83.5" arithmetic and the cited Draw call; 707.5 is the value
        // both agree on.)
        assert_eq!(value_bar_knob(rect, 0.5), [707.5, 332.0]);
    }

    #[test]
    fn color_slider_geometry_matches_the_hsl_block() {
        // `Main.cs:52498` (`num53 = num9`) and the `+= 26` steps (`:52547`,
        // `:52581`, `:52623`).
        assert_eq!(color_slider_tops(320.0), [320.0, 346.0, 372.0, 398.0]);
        // `Main.cs:52499`: screenWidth/2 - Hue.Width()/2 = 800 - 89.
        assert_eq!(color_slider_left(1600.0), 711.0);
        // Odd width: `int num54 = screenWidth / 2 - TextureAssets.Hue.Width() / 2;`
        // (`Main.cs:52499`) int-divides: 1601 / 2 = 800, 800 - 89 = 711 (not 711.5).
        assert_eq!(color_slider_left(1601.0), 711.0);
        // `Main.cs:52525`: the C# int-divides the sheet sizes before the float
        // cast (11/2 = 5, 25/2 = 12, 16/2 = 8), so
        // x = 711 + 176*0.5 - 5 = 794 and y = 320 - 12 + 8 = 316.
        assert_eq!(color_slider_knob(711.0, 320.0, 0.5), [794.0, 316.0]);
        // `Main.cs:52521`: the hit box inflates by 4 on every side.
        assert_eq!(color_slider_hit(711.0, 320.0), [707.0, 316.0, 186.0, 24.0]);
    }

    #[test]
    fn slider_constants_mirror_the_sheets() {
        assert_eq!((BAR_W, BAR_H), (178.0, 16.0));
        assert_eq!((BLIP_W, BLIP_H), (2.0, 8.0));
        assert_eq!((KNOB_W, KNOB_H), (11.0, 25.0));
        assert_eq!(BLIPS, 167);
        assert_eq!(HUE_TRAVEL, 176.0, "Hue.Width() - 2");
    }

    #[test]
    fn luminosity_grab_refloors_and_the_knob_maps_back() {
        let mut bars = HslBars { h: 0.3, s: 0.6, l: 0.2, a: 1.0 };
        let before = bars;
        let mut grab: u8 = 0;
        let left = color_slider_left(1600.0);
        let tops = color_slider_tops(320.0);
        // Mouse at t = 0.5 inside the luminosity row's hit box, button down.
        let mouse = Vec2::new(left + 0.5 * BAR_W, tops[2] + BAR_H / 2.0);
        let hl = color_sliders_update(
            1600.0, 320.0, &mut bars, 0.15, false, mouse, true, false, false, &mut grab,
        );
        assert_eq!(grab, 3);
        assert!(hl[2]);
        // `l = 0.5 * (1 - 0.15) + 0.15 = 0.575` (`Main.cs:52616`).
        assert!((bars.l - 0.575).abs() < 1e-6, "l = {}", bars.l);
        // The knob maps (0.575 - 0.15) / 0.85 back to t = 0.5.
        let t = (bars.l - 0.15) / (1.0 - 0.15);
        assert!((t - 0.5).abs() < 1e-6);
        assert_eq!(
            color_slider_knob(left, tops[2], t),
            color_slider_knob(left, tops[2], 0.5)
        );
        // The other bars were not touched.
        assert_eq!((bars.h, bars.s, bars.a), (before.h, before.s, before.a));
    }

    #[test]
    fn hue_grab_stores_the_clamped_mouse_value() {
        let mut bars = HslBars { h: 0.0, s: 0.0, l: 0.0, a: 0.0 };
        let mut grab: u8 = 0;
        let left = color_slider_left(1600.0);
        let tops = color_slider_tops(320.0);
        // Grab from inside the row, at t = 0.5.
        let mouse = Vec2::new(left + 89.0, tops[0] + BAR_H / 2.0);
        color_sliders_update(
            1600.0, 320.0, &mut bars, 0.15, false, mouse, true, false, false, &mut grab,
        );
        assert_eq!(grab, 1);
        assert_eq!(bars.h, 0.5);
        // Sliding past the right edge while held clamps to 1
        // (`Main.cs:52533-52543`, the grab sticks outside the hit box).
        let mouse = Vec2::new(left + BAR_W + 50.0, tops[0] + BAR_H / 2.0);
        color_sliders_update(
            1600.0, 320.0, &mut bars, 0.15, false, mouse, true, false, false, &mut grab,
        );
        assert_eq!(bars.h, 1.0);
        // The alpha row is out of reach without its bar (menuMode 25): the
        // sticky hue grab keeps holding.
        let mouse = Vec2::new(left + 89.0, tops[3] + BAR_H / 2.0);
        color_sliders_update(
            1600.0, 320.0, &mut bars, 0.15, false, mouse, true, false, false, &mut grab,
        );
        assert_eq!(grab, 1, "grab stays on the hue row");
        assert_eq!(bars.a, 0.0);
        // Released, then pressed again with the alpha bar shown (menuMode 252):
        // the same spot grabs row 4.
        color_sliders_update(
            1600.0, 320.0, &mut bars, 0.15, false, mouse, false, false, false, &mut grab,
        );
        assert_eq!(grab, 0);
        color_sliders_update(
            1600.0, 320.0, &mut bars, 0.0, true, mouse, true, false, false, &mut grab,
        );
        assert_eq!(grab, 4);
        assert_eq!(bars.a, 0.5);
    }

    /// The C# grab gates (`Main.cs:52480`, `:52530`/`:52564`/`:52603`, `:52642`):
    /// hue/sat/lum need `mouseLeft && !UsingGamepad && !blockMouse`, alpha needs
    /// `mouseLeft && !blockMouse` — so a legacy `blockMouse` latch blocks all
    /// four rows while a gamepad profile blocks only the first three.
    #[test]
    fn colour_slider_grabs_honour_block_mouse_and_gamepad() {
        let left = color_slider_left(1600.0);
        let tops = color_slider_tops(320.0);
        let on_hue = Vec2::new(left + 89.0, tops[0] + BAR_H / 2.0);
        let on_alpha = Vec2::new(left + 89.0, tops[3] + BAR_H / 2.0);
        // block_mouse (the menuMode-change latch) blocks every row.
        for mouse in [on_hue, on_alpha] {
            let mut bars = HslBars { h: 0.25, s: 0.5, l: 0.75, a: 0.5 };
            let before = bars;
            let mut grab: u8 = 0;
            color_sliders_update(
                1600.0, 320.0, &mut bars, 0.0, true, mouse, true, false, true, &mut grab,
            );
            assert_eq!(grab, 0);
            assert_eq!(bars, before);
        }
        // using_gamepad blocks hue/sat/lum but not alpha (`:52642`).
        let mut bars = HslBars { h: 0.25, s: 0.5, l: 0.75, a: 0.5 };
        let mut grab: u8 = 0;
        color_sliders_update(
            1600.0, 320.0, &mut bars, 0.0, true, on_hue, true, true, false, &mut grab,
        );
        assert_eq!(grab, 0);
        assert_eq!(bars.h, 0.25);
        color_sliders_update(
            1600.0, 320.0, &mut bars, 0.0, true, on_alpha, true, true, false, &mut grab,
        );
        assert_eq!(grab, 4);
        assert!((bars.a - 0.5).abs() < 1e-6);
    }

    #[test]
    fn colour_sliders_leave_the_bars_alone_when_the_mouse_is_outside() {
        let mut bars = HslBars { h: 0.25, s: 0.5, l: 0.75, a: 0.5 };
        let before = bars;
        let outside = Vec2::new(10.0, 10.0);
        // Button down but over nothing: nothing moves and no grab starts.
        let mut grab: u8 = 0;
        let hl = color_sliders_update(
            1600.0, 320.0, &mut bars, 0.15, true, outside, true, false, false, &mut grab,
        );
        assert_eq!(bars, before);
        assert_eq!(grab, 0);
        assert!(!hl.iter().any(|h| *h));
        // Releasing the button clears a stale grab (`Main.cs:52491-52495`).
        let mut grab: u8 = 2;
        color_sliders_update(
            1600.0, 320.0, &mut bars, 0.15, true, outside, false, false, false, &mut grab,
        );
        assert_eq!(grab, 0);
        assert_eq!(bars, before);
    }

    #[test]
    fn alpha_blips_use_the_xna_color_mul_truncation() {
        // `Main.cs:52626-52631`: `color6 * (num62/num55)`, where `color6` is
        // `hslToRgb(h, s, l)` with alpha 255. 84/167 = 0.502994..:
        // 200 -> 100.59, 100 -> 50.29, 50 -> 25.14, 255 -> 128.26, all truncated.
        // (The plan table's "127" alpha contradicts its own truncation rule.)
        assert_eq!(color::mul([200, 100, 50, 255], 84.0 / 167.0), [100, 50, 25, 128]);
    }

    // --- W4-d81 batch 8: UIColoredSlider (row 20) + UIColoredSliderSimple (21) --
    // Written in code-only mode — NOT RUN here. Hand-derived from
    // `UIColoredSlider.cs:46-171`, `UIColoredSliderSimple.cs:11-36`.

    #[test]
    fn the_colored_slider_anchors_gates_and_reads() {
        // drawPosition (`:54`, `:85`): (X + W - 10, Y + 18). The HSL panel's
        // first row element (690, 342, 220, 30) -> (900, 360)... the actual
        // layout passes (890, 360) because the row is Width (-10, 1); over a
        // plain (690, 342, 210, 30) rect the anchor is (890, 360).
        assert_eq!(colored_slider_bar_anchor([690.0, 342.0, 210.0, 30.0]), [890.0, 360.0]);
        // The usage override (`:60-68`): 2 forces off, 1 forces on, 0 keeps.
        assert!(!colored_slider_hover(2, true));
        assert!(colored_slider_hover(1, false));
        assert!(colored_slider_hover(0, true));
        assert!(!colored_slider_hover(0, false));
        // The hit rect (`:130-133`) over the (712, 352, 178, 16) bar:
        // (715, 356, 174, 8) — the pair `hsl_slider_rects` pins. Fractional
        // dims truncate first, like the int `Rectangle` at `:119`.
        assert_eq!(colored_slider_hit_rect([712.0, 352.0, 178.0, 16.0]), [715.0, 356.0, 174.0, 8.0]);
        assert_eq!(colored_slider_hit_rect([712.9, 352.9, 178.9, 16.9]), [715.0, 356.0, 174.0, 8.0]);
        // The highlight gate (`:134-143`): hover, lock-1 forced, lock-2 and
        // IgnoresMouseInteraction clear the hover but lock-1 still draws.
        assert!(colored_slider_highlight(true, false, 0));
        assert!(!colored_slider_highlight(true, true, 0));
        assert!(!colored_slider_highlight(true, false, 2));
        assert!(colored_slider_highlight(false, true, 1));
        assert!(!colored_slider_highlight(false, false, 0));
        // The read (`:156-170`): mid-bar ratio + wasInBar mirrors the flag;
        // outside clamps 0/1 with wasInBar false; ignores-mouse never in-bar.
        let hit = [715.0, 356.0, 174.0, 8.0];
        assert_eq!(colored_slider_read(hit, 802.0, true, false), (0.5, true));
        assert_eq!(colored_slider_read(hit, 700.0, true, false), (0.0, false));
        assert_eq!(colored_slider_read(hit, 950.0, true, false), (1.0, false));
        assert_eq!(colored_slider_read(hit, 802.0, true, true), (1.0, false));
        // Both x-edges inclusive (`:160`); `Main.mouseX` is an int, so a
        // fractional 715.9 truncates to 715 and stays on the left edge.
        assert_eq!(colored_slider_read(hit, 715.0, true, false), (0.0, true));
        assert_eq!(colored_slider_read(hit, 715.9, true, false), (0.0, true));
        assert_eq!(colored_slider_read(hit, 889.0, true, false), (1.0, true));
    }

    #[test]
    fn the_usage_sound_latches_once_per_hold() {
        // `:87-103`: sound 12 on the first held frame of the locked slider,
        // silent while held, re-armed on release; gamepad never sounds.
        let mut sounded = false;
        assert!(colored_slider_usage_sound(true, false, true, &mut sounded));
        assert!(!colored_slider_usage_sound(true, false, true, &mut sounded));
        assert!(!colored_slider_usage_sound(false, false, true, &mut sounded)); // release clears
        assert!(colored_slider_usage_sound(true, false, true, &mut sounded)); // re-armed
        assert!(!colored_slider_usage_sound(true, true, true, &mut sounded)); // gamepad
        assert!(!colored_slider_usage_sound(true, false, false, &mut sounded)); // not locked
    }

    #[test]
    fn the_simple_slider_insets_and_truncates_the_fill() {
        // The defaults (`:11-13`): OurFavoriteColor fill, Black empty.
        assert_eq!(SIMPLE_SLIDER_FILLED_DEFAULT, [255, 231, 69, 255]);
        assert_eq!(SIMPLE_SLIDER_EMPTY_DEFAULT, [0, 0, 0, 255]);
        // The (5,4,4,4) corner box insets X+5/W-9/Y+4/H-8 (`:24-30`). The
        // bestiary bar is 15 tall: inner height 7.
        let (empty, filled) = simple_slider_fill_rects([100.0, 200.0, 400.0, 15.0], 0.5);
        assert_eq!(empty, [105.0, 204.0, 391.0, 7.0]);
        assert_eq!(filled, [105.0, 204.0, 195.0, 7.0]); // (int)(391*0.5) = 195
        // Fractional dims truncate via `ToRectangle()` (`:23`) first:
        // 400.9 -> 400 -> inner 391 -> fill (int)(391*0.999) = 390 (not 391).
        let (empty, filled) = simple_slider_fill_rects([100.9, 200.9, 400.9, 15.9], 0.999);
        assert_eq!(empty, [105.0, 204.0, 391.0, 7.0]);
        assert_eq!(filled, [105.0, 204.0, 390.0, 7.0]);
        // Full/empty fills; the truncation floors (`:35`).
        assert_eq!(simple_slider_fill_rects([0.0, 0.0, 109.0, 15.0], 1.0).1[2], 100.0);
        assert_eq!(simple_slider_fill_rects([0.0, 0.0, 109.0, 15.0], 0.0).1[2], 0.0);
        assert_eq!(simple_slider_fill_rects([0.0, 0.0, 109.0, 15.0], 0.999).1[2], 99.0);
    }
}
