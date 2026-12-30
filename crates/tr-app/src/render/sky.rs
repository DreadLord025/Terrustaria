//! The sky pass: `Main.SetBackColor`'s sky colours, the deterministic cloud/star
//! assets and `DrawSunAndMoon`/`DrawSurfaceBG` (`draw_sky`). The textured
//! underground backdrop it tails into lives in [`super::bg`].
//!
//! `Main.ColorOfTheSkies` has one consumer this module does NOT own: the final
//! post-process composite multiplies the whole screen by it —
//! `Main.spriteBatch.Draw(t, Vector2.Zero, value, Main.ColorOfTheSkies);`
//! (`Graphics/Effects/FilterManager.cs:172`, and the last pass at `:194`; the
//! same tint is re-applied after every intermediate filter). The port's post
//! chain (`tr_render::PostPipeline`, driven from `app/frame/draw.rs`) performs
//! that multiply through `FilterParams::tint` in `post.wgsl::fs_main` (one
//! gamma-space product per pass); the no-filter passthrough keeps the white
//! tint (`FilterManager.cs:198`). The live value is
//! `tr_core::sky_color::set_back_color(...).bg`, atmo-dimmed by
//! `tr_core::sky_color::atmo_dim_sky` (the same bytes
//! `UpdateAtmosphereTransparencyToSkyColor` stores back into
//! `Main.ColorOfTheSkies`, `Main.cs:64918-64926`); the multiply is per-pixel
//! in gamma space, so it belongs in the WGSL pass, not on any draw call here.
use super::BgTex;
use super::bg::{
    FrontLayer, bg_offsets, bg_scale_adjust, draw_background, draw_bg_layer, draw_bg_layer_shifted,
    draw_bg_layer_x,
    draw_front_trees, forest_173_frame_id, forest_layers, front_layers, ieee_remainder_f64,
    layer_y_offset, mushroom_tint, push_screen, push_screen_rot,
};
use crate::app::next_rand;
use crate::assets;
use glam::Vec2;
use tr_core::lighting::LightMap;
use tr_core::{TILE_PX, World};
use tr_render::{Atlas, SpriteRenderer};

/// The debug font is ASCII-only; transliterate Cyrillic names so they stay readable.
pub(crate) fn display_name(name: &str) -> String {
    const CYRILLIC: &str = "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя";
    const LATIN: &[&str] = &[
        "A", "B", "V", "G", "D", "E", "Yo", "Zh", "Z", "I", "Y", "K", "L", "M", "N", "O", "P", "R",
        "S", "T", "U", "F", "Kh", "Ts", "Ch", "Sh", "Shch", "", "Y", "", "E", "Yu", "Ya", "a", "b",
        "v", "g", "d", "e", "yo", "zh", "z", "i", "y", "k", "l", "m", "n", "o", "p", "r", "s", "t",
        "u", "f", "kh", "ts", "ch", "sh", "shch", "", "y", "", "e", "yu", "ya",
    ];
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if let Some(idx) = CYRILLIC.chars().position(|c| c == ch) {
            out.push_str(LATIN[idx]);
        } else if ch.is_ascii() {
            out.push(ch);
        } else {
            out.push('?');
        }
    }
    out
}

/// `Main.ApplyColorOfTheSkiesToTiles` / the sky ramps moved to
/// [`tr_core::sky_color`] (W4-g70 DOC-SWEEP lane 8): the full `SetBackColor`
/// chain now runs in XNA byte space there; this module keeps the draw-side
/// horizon blend and the celestial/parallax passes.
/// `Main.SetBackColor`: the colour the sky and surface background are tinted with
/// (`Main.ColorOfTheSkies`), as a function of world time.
///
/// Day runs `0..54000` (0 = sunrise, 27000 = noon), night runs `0..32400`
/// (16200 = midnight). Between 13500 and 37800 the colour is pure white, which is why
/// vanilla daytime tiles are lit at 100 %.
/// Legacy test-only reference: the live draw and the capture path both use
/// [`tr_core::sky_color::set_back_color`] (the full XNA-byte `SetBackColor`
/// chain). This f32 partial duplicate is kept only so the pre-J5 tests pin
/// the base ramps; it must not be called from production code.
#[cfg(test)]
pub(crate) fn color_of_the_skies(
    time: f64,
    day: bool,
    moon_phase: i32,
    blood_moon: bool,
) -> [f32; 3] {
    let byte = |v: f64| (v.clamp(0.0, 255.0) / 255.0) as f32;
    if day {
        if time < 13500.0 {
            let t = time / 13500.0;
            [
                byte(t * 230.0 + 25.0),
                byte(t * 220.0 + 35.0),
                byte(t * 220.0 + 35.0),
            ]
        } else if time > 45900.0 {
            let t = (1.0 - (time / 54000.0 - 0.85) * 6.666_666_666_666_667).clamp(0.0, 1.0);
            [
                byte(t * 200.0 + 35.0),
                byte(t * 85.0 + 35.0),
                byte(t * 135.0 + 35.0),
            ]
        } else if time > 37800.0 {
            let t = (1.0 - (time / 54000.0 - 0.7) * 6.666_666_666_666_667).clamp(0.0, 1.0);
            [
                byte(t * 20.0 + 235.0),
                byte(t * 135.0 + 120.0),
                byte(t * 85.0 + 170.0),
            ]
        } else {
            [1.0, 1.0, 1.0]
        }
    } else {
        // `Main.cs:65170-65562`: the two night ramps, then the moon-phase light
        // floor — `Main.cs:65510-65547` grades `minimalLight` 11 (new moon) up
        // to 19 (full moon), applied per channel at `:65536-65547`. The
        // blood-moon arm (`:65548-65562`) reads `tr_core::sky_color`'s
        // `bg` (the authoritative ramp) and its floor is 25
        // (`:65550-65561`), applied AFTER the moon-phase floor — the
        // `BloodMoonMonolith` half of the C# gate (`Main.cs:63683`) is
        // unported, the caller passes `World.blood_moon` (W4-g12 doc-sweep).
        let (r, g, b) = if blood_moon {
            // The SAME `SetBackColor` chain the live draw/capture path runs
            // (`crate::sky_color::set_back_color`), not a second ramp copy —
            // minimal influences so only the time/day/blood/phase terms fire.
            let c = tr_core::sky_color::set_back_color(&tr_core::sky_color::BackColorInputs {
                time,
                day: false,
                moon_phase,
                blood_moon: true,
                eclipse: false,
                eclipse_light: 0.0,
                cloud_alpha: 0.0,
                atmo: 1.0,
                graveyard: 0.0,
                corruption: 0.0,
                crimson: 0.0,
                jungle: 0.0,
                mushroom: 0.0,
                lightning: 0.0,
                remix: false,
                dont_starve: false,
                not_retro: true,
                in_game_menu_or_server: false,
                game_menu: false,
            })
            .bg;
            (c[0] as f64, c[1] as f64, c[2] as f64)
        } else if time < 16200.0 {
            let t = 1.0 - time / 16200.0;
            (t * 30.0 + 5.0, t * 30.0 + 5.0, t * 30.0 + 5.0)
        } else {
            let t = (time / 32400.0 - 0.5) * 2.0;
            (t * 20.0 + 5.0, t * 30.0 + 5.0, t * 30.0 + 5.0)
        };
        // `Enums/MoonPhase.cs`: Full=0, Empty=4, the right-half mirror behind.
        const FLOORS: [f64; 8] = [19.0, 17.0, 15.0, 13.0, 11.0, 13.0, 15.0, 17.0];
        let floor = (FLOORS[(moon_phase & 7) as usize] / 255.0) as f32;
        // `:65548-65562`: the blood-moon floor is a BYTE compare (< 25)
        // on the already-cast channels, after the moon-phase floor.
        let bm_floor = if blood_moon { 25.0 / 255.0 } else { 0.0 };
        [
            byte(r).max(floor).max(bm_floor),
            byte(g).max(floor).max(bm_floor),
            byte(b).max(floor).max(bm_floor),
        ]
    }
}

/// `SunGradients` (`GameContent/Drawing/SunGradients.cs:8-162`): the 15-entry
/// gradient tables are hardcoded colours; only the middle entry
/// (`gradient[gradient.Length / 2]`, `NextHorizonRenderer.cs:185`) feeds the
/// light tint, so the port stores just that per table, in the vanilla list
/// order (`:160-162`): Sunrises [Blue, Violet, Yellow, Aluminum], Sunsets
/// [Blue, Dark, Pink, Red].
mod sun_gradients {
    /// `(r, g, b)` 0..255.
    pub type Gradient = [f32; 3];

    pub const SUNRISES: [Gradient; 4] = [
        [68.0, 144.0, 149.0],  // _Sunrise_Blue[7]
        [106.0, 92.0, 142.0],  // _Sunrise_Violet[7]
        [69.0, 92.0, 102.0],   // _Sunrise_Yellow[7]
        [138.0, 95.0, 155.0],  // _Sunrise_Aluminum[7]
    ];
    pub const SUNSETS: [Gradient; 4] = [
        [171.0, 103.0, 125.0], // _Sunset_Blue[7]
        [47.0, 23.0, 45.0],    // _Sunset_Dark[7]
        [173.0, 93.0, 145.0],  // _Sunset_Pink[7]
        [64.0, 32.0, 45.0],    // _Sunset_Red[7]
    ];

    /// `gradient[0]` — the dark end `DrawSurfaceLayer(3)` tints its
    /// `colorgradient` wash with (`NextHorizonRenderer.cs:141-146`), in the
    /// same table order.
    pub const SUNRISES_FIRST: [Gradient; 4] = [
        [17.0, 35.0, 67.0],   // _Sunrise_Blue[0]
        [37.0, 42.0, 58.0],   // _Sunrise_Violet[0]
        [15.0, 18.0, 28.0],   // _Sunrise_Yellow[0]
        [42.0, 85.0, 135.0],  // _Sunrise_Aluminum[0]
    ];
    pub const SUNSETS_FIRST: [Gradient; 4] = [
        [67.0, 80.0, 117.0], // _Sunset_Blue[0]
        [16.0, 15.0, 33.0],  // _Sunset_Dark[0]
        [72.0, 48.0, 93.0],  // _Sunset_Pink[0]
        [27.0, 24.0, 39.0],  // _Sunset_Red[0]
    ];
}

/// `Main.HorizonPhase` (`Main.cs:3002-3017`): the moon phase, decremented
/// before mid-day so the morning half belongs to the previous phase's horizon.
pub(crate) fn horizon_phase(moon_phase: i32, day: bool, time: f64) -> usize {
    let mut phase = moon_phase;
    if day && time < 27000.0 {
        phase -= 1;
    }
    if phase < 0 {
        phase += 8;
    }
    phase as usize
}

/// `Main.UpdateAtmosphereTransparencyToSkyColor` (`Main.cs:64901-64917`): the
/// depth factor the horizon visibilities ride. The formula lives in
/// `tr_core::sky::atmosphere_transparency`; A07-0223 removed the local
/// `atmosphere_factor` copy (it regrouped `10*n*n` as `(10*n)*n` and skipped
/// the C# `if (gameMenu || netMode == 2) atmo = 1f;` override). Every caller
/// applies the override itself: `world_sim::weather::weather_atmo`, the
/// music-env `atmo` in `app/frame/world.rs::music_phase`, and the sky draw's
/// `App::atmo` (`app/frame/draw.rs`, which also uses `atmo_input_y`).

/// `NextHorizonRenderer.GetVisibilities` (`NextHorizonRenderer.cs:199-239`):
/// the sunrise/sunset light-tint strengths, verbatim in f32 (the C# floats).
/// The mushroom factor (`:203`) and the eclipse kill (`:219-223`) are live
/// inputs now (W4-g70 lane 8). The `gameMenu && drunkWorldGen` pair
/// (`:235-238`) is applied by every caller through [`menu_visibility_kill`]:
/// the drawing sites and `modify_horizon_light` (`ModifyHorizonLight` calls
/// the same `GetVisibilities`, `:160`).
pub(crate) fn horizon_visibilities(
    time: f64,
    day: bool,
    atmo: f32,
    cloud_alpha: f32,
    mushroom: f32,
    eclipse: bool,
) -> (f32, f32) {
    let mut sunrise = 1.0f32;
    let mut sunset = 1.0f32;
    // `:201-203`: `num = 1f * atmo; num2 = 1f - cloudAlpha;
    // num = num * (num2 * num2) * (1f - mushroom)`.
    let num2 = 1.0 - cloud_alpha;
    let num = atmo * (num2 * num2) * (1.0 - mushroom);
    sunrise *= num;
    sunset *= num;
    let remap32 = |v: f32, lo: f32, hi: f32, a: f32, z: f32| {
        a + (z - a) * ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
    };
    let t = time as f32;
    if day {
        // Dawn ramp in, morning ramp out; the sunset mirrors it around the
        // afternoon (all windows in game ticks, `:215-218`).
        sunrise *= remap32(t, 0.0, 2700.0, 0.0, 1.0) * remap32(t, 3600.0, 10800.0, 1.0, 0.0);
        let s = remap32(t, 43200.0, 50400.0, 0.0, 1.0);
        let e = remap32(t, 50400.0, 54000.0, 1.0, 0.0);
        sunset *= s * e * e;
        if eclipse {
            sunset = 0.0;
            sunrise = 0.0;
        }
    } else {
        sunrise = 0.0;
        sunset = 0.0;
    }
    (sunset, sunrise)
}

/// `NextHorizonRenderer.BlendColor` (`NextHorizonRenderer.cs:186-197`) +
/// `Main.instance.HorizonRenderer.ModifyHorizonLight` (`Main.cs:65640`; body
/// `NextHorizonRenderer.cs:156-169`): the
/// mid gradient entries blend into the sky colour at the visibility strengths
/// — the "HorizonClouds tint". Byte space: `Color.Lerp` truncates each channel
/// (`(byte)(a + (b - a) * amount)`), and the max-lift target is per channel.
/// The `ShouldDrawSurfaceBackground` gate (`NextHorizonRenderer.cs:158`,
/// `Main.cs:61306-61318`) is the caller's `background_enabled`
/// ([`should_draw_surface_background`]), and `GetVisibilities`' trailing
/// `gameMenu && drunkWorldGen` kill zeroes both visibilities (`:235-238`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn modify_horizon_light(
    color: &mut [u8; 3],
    moon_phase: i32,
    day: bool,
    time: f64,
    atmo: f32,
    cloud_alpha: f32,
    mushroom: f32,
    eclipse: bool,
    background_enabled: bool,
    game_menu: bool,
    drunk: bool,
) {
    if !background_enabled {
        return;
    }
    let (mut sunset, mut sunrise) =
        horizon_visibilities(time, day, atmo, cloud_alpha, mushroom, eclipse);
    menu_visibility_kill(&mut sunset, &mut sunrise, game_menu, drunk);
    let idx = horizon_phase(moon_phase, day, time) % 4;
    let blend = |c: &mut [u8; 3], grad: [f32; 3], amount: f32| {
        if amount <= 0.0 {
            return;
        }
        for (ch, g) in c.iter_mut().zip(grad) {
            let target = (*ch as f32).max(g);
            *ch = (*ch as f32 + (target - *ch as f32) * amount) as u8;
        }
    };
    blend(color, sun_gradients::SUNSETS[idx], sunset);
    blend(color, sun_gradients::SUNRISES[idx], sunrise);
}

/// `Utils.GetLerpValue` in its UNCLAMPED default form (`Utils.cs`
/// `GetLerpValue(from, to, t, clamped = false)`), the C# DOUBLE overload
/// (`GetGradientRect` passes the `40.0` double literal and double
/// `Main.worldSurface`, `NextHorizonRenderer.cs:69`).
fn lerp_value_unclamped(from: f64, to: f64, t: f64) -> f64 {
    (t - from) / (to - from)
}

/// `NextHorizonRenderer.GetGradientRect` (`NextHorizonRenderer.cs:66-72`): the
/// screen-space rect stretched over the sunrise/sunset sheets and the layer-3
/// colorgradient wash. `view_top` is `Main.screenPosition.Y`. The C# rect is in
/// the background's LOGICAL px (`screenWidth/Height = original / RenderZoom`) and
/// is drawn under `BackgroundViewMatrix` (`zoom = bg_zoom`); the logical `top`
/// and `400` are converted to the framebuffer the helper expects, while
/// `screen.x/y` are already framebuffer px.
fn horizon_gradient_rect(
    view_top: f32,
    world_surface: f64,
    screen: Vec2,
    zoom: f32,
) -> [f32; 4] {
    // `Utils.GetLerpValue(40.0, Main.worldSurface, Main.screenPosition.Y / 16f)`
    // — the default overload is UNCLAMPED (`Utils.cs:GetLerpValue(from, to, t,
    // clamped = false)`) and the double overload (`40.0`/`worldSurface` are
    // double; only `screenPosition.Y / 16f` is float, then widened), so a
    // high-altitude view top extrapolates past 1 and the rect slides off-screen
    // instead of pinning at the minimum (`a17-sky-01-1`).
    let lerp = lerp_value_unclamped(40.0, world_surface, f64::from(view_top / 16.0));
    let top = (((1.0 - lerp) * 400.0) as i32).max(0) - 400;
    let logical = logical_screen(screen, zoom);
    [
        0.0,
        top as f32 * zoom,
        logical.x * zoom,
        (logical.y + 400.0) * zoom,
    ]
}

/// `BackgroundGradientDrawer.GetGradientRect` (`BackgroundGradientDrawer.cs:51-56`):
/// the dither overlay's own rect (a slower vertical slide than the horizon); same
/// logical-to-framebuffer conversion as [`horizon_gradient_rect`].
fn drawer_gradient_rect(
    view_top: f32,
    world_surface: f64,
    screen: Vec2,
    zoom: f32,
) -> [f32; 4] {
    // The C# literal is `0.10000000149011612` (the f32 0.1 promoted to double).
    let val =
        ((world_surface * 16.0 - view_top as f64 - 2400.0) * 0.1f32 as f64) as i32;
    let top = val.max(0) - 400;
    let logical = logical_screen(screen, zoom);
    [
        0.0,
        top as f32 * zoom,
        logical.x * zoom,
        (logical.y + 400.0) * zoom,
    ]
}

/// `Color * float` (`Color.cs`): each channel truncates, alpha included. The
/// port's tint space is the byte value `/ 255`.
fn mul_byte(c: [u8; 4], scale: f32) -> [u8; 4] {
    [
        (c[0] as f32 * scale) as i32 as u8,
        (c[1] as f32 * scale) as i32 as u8,
        (c[2] as f32 * scale) as i32 as u8,
        (c[3] as f32 * scale) as i32 as u8,
    ]
}

fn to_tint(c: [u8; 4]) -> [f32; 4] {
    [
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        c[3] as f32 / 255.0,
    ]
}

/// The 13 `SunGradients.BackgroundDrawers` (`SunGradients.cs:204-219`): a dither
/// wash over the horizon when one of the biome's own sheet ids is active
/// (`BackgroundGradientDrawer.cs:58-78`). Rows are `(colour, alpha slot, ids)`.
fn background_gradient_drawers(world: &World) -> [([u8; 3], usize, [i32; 3]); 13] {
    let f1 = world.forest_bg(0).1;
    let f2 = world.forest_bg(1).1;
    let f3 = world.forest_bg(2).1;
    let f4 = world.forest_bg(3).1;
    let desert = world.desert_bg_set()[0];
    let snow = world.snow_bg();
    let jungle = world.jungle_bg();
    [
        ([116, 191, 255], 0, f1),  // forest set 1, 176
        ([157, 192, 255], 0, f1),  // forest set 1, 179
        ([116, 191, 255], 10, f2), // forest set 2, 176
        ([157, 192, 255], 10, f2), // forest set 2, 179
        ([116, 191, 255], 11, f3), // forest set 3, 176
        ([157, 192, 255], 11, f3), // forest set 3, 179
        ([116, 191, 255], 12, f4), // forest set 4, 176
        ([157, 192, 255], 12, f4), // forest set 4, 179
        ([184, 211, 245], 2, desert), // desert Pure, 248
        ([169, 241, 255], 7, snow),   // snowBG, 263/268/269
        ([220, 255, 109], 3, jungle), // jungleBG, 59
        ([141, 232, 131], 3, jungle), // jungleBG, 284
        ([157, 192, 255], 4, [world.ocean_bg(), -1, -1]), // oceanBG, 283
    ]
}

/// `BackgroundGradientDrawer.ShouldDrawForTextures` (`BackgroundGradientDrawer.cs:58-78`):
/// true when any of the style's sheet ids is in the drawer's check list.
fn drawer_hits(ids: &[i32], check: &[i32]) -> bool {
    ids.iter().any(|id| check.contains(id))
}

/// `Main.DrawSurfaceBG_GetFogPower` (`Main.cs:61399-61402`).
fn fog_power(cloud_alpha: f32, graveyard: f32) -> f32 {
    cloud_alpha.max(graveyard * 0.92)
}

/// `Background_0`'s sheet height (`Main.cs:63763`'s `val3.Height()`).
const SKY_SHEET_H: f32 = 1400.0;

/// `Background_0`'s sheet width (`Main.cs:63763`'s `val3.Width()`,
/// `atlas.rs`'s 48x1400 sheet): the sky gradient is a 48 px vertical strip
/// tiled across the screen (`Main.cs:63779-63783`).
const SKY_SHEET_W: f32 = 48.0;

/// `Main.screenWidth`/`screenHeight` in the background pass after
/// `PlayerInput.SetZoom_Background` (`Main.cs:63736`; `PlayerInput.cs:2542-2545`,
/// `:2579-2587`): `(int)((float)original * (1f / RenderZoom.X))`, where `zoom`
/// is the 1/128-quantized `BackgroundViewMatrix.RenderZoom`
/// (`SpriteViewMatrix.cs:98`, `:149`; `draw.rs`'s `bg_zoom`). C# truncates
/// both to int and those ints feed `SceneArea.totalWidth/totalHeight`
/// (`Main.cs:63750-63754`), `ComputeScAdj`'s `screenHeight` (`:65699`), the
/// cloud `screenHeight / 600` scale (`:61333`, `:61353`), the sky-gradient
/// `bgLoops` (`:63742`) and the fog `bgLoops` (`:61287`).
fn logical_screen(screen: Vec2, zoom: f32) -> Vec2 {
    let scale = 1.0 / zoom;
    Vec2::new(
        (screen.x * scale) as i32 as f32,
        (screen.y * scale) as i32 as f32,
    )
}

/// `Main.cs:63742`'s `bgLoops = screenWidth / backgroundWidth[background] + 2`
/// with `background = 0` and `backgroundWidth[0] = 48` (`Background_0`,
/// `AssetInitializer.cs:727`; `LoadBackground`, `Main.cs:60679-60685`).
fn sky_sheet_loops(logical_w: f32) -> i32 {
    (logical_w as i32) / SKY_SHEET_W as i32 + 2
}

/// `Main.cs:63740-63741`: `bgParallax = 0.1; bgStartX = (int)(0 -
/// IEEERemainder(screenPosition.X * bgParallax, backgroundWidth[0]) -
/// backgroundWidth[0] / 2)` — the phase of the tiled `Background_0` strips.
fn sky_sheet_bg_start_x(logical_left: f32) -> f32 {
    super::bg::tiled_start_x_f64(
        logical_left,
        0.1,
        SKY_SHEET_W,
        (SKY_SHEET_W as i32 / 2) as f64,
        0.0,
    )
}

/// `Main.cs:63762-63768`: the whole sheet hangs from `bgTopY` at its natural
/// height, stretched only on a screen taller than the sheet, then extended so
/// its BOTTOM is clamped to `y = asset.Height` (`Main.cs:63763-63768`:
/// `if (rect.Bottom < asset.Height) rect.Height += asset.Height - rect.Bottom`).
/// The rect grows by `-bgTopY` at a normal surface camera (bgTopY ≈ -203 →
/// height ≈ 1603), so the pale horizon end sits at screen y = 1400 in the
/// background space instead of being compressed.
pub(crate) fn sky_sheet_dest(bg_top_y: f32, virtual_screen_h: f32) -> (f32, f32) {
    let mut height = virtual_screen_h.max(SKY_SHEET_H);
    // `Main.cs:63763-63767`: `Math.Max(screenHeight, val3.Height())` plus the
    // bottom clamp — the asset's natural height is the clamp floor.
    if bg_top_y + height < SKY_SHEET_H {
        height += SKY_SHEET_H - (bg_top_y + height);
    }
    (bg_top_y, height)
}

/// The ids each drawer row checks for (`SunGradients.cs:204-219`); `None` means
/// the row's own `[a, b, c]` list IS the check set (the forest/desert rows).
fn drawer_check_ids(row: usize) -> &'static [i32] {
    match row {
        0 | 2 | 4 | 6 => &[176],
        1 | 3 | 5 | 7 => &[179],
        8 => &[248],
        9 => &[263, 268, 269],
        10 => &[59],
        11 => &[284],
        _ => &[283],
    }
}

/// `NextHorizonRenderer.GetVisibilities`' trailing front-end kill
/// (`NextHorizonRenderer.cs:235-238`): `if (Main.gameMenu && WorldGen.drunkWorldGen)`
/// zeroes BOTH visibilities, so a drunk world's menu draws no sunrise/sunset wash.
/// `horizon_visibilities` stays the pure window maths; every caller (the drawing
/// sites and `modify_horizon_light`) applies this kill.
fn menu_visibility_kill(sunset: &mut f32, sunrise: &mut f32, game_menu: bool, drunk: bool) {
    if game_menu && drunk {
        *sunset = 0.0;
        *sunrise = 0.0;
    }
}

/// `NextHorizonRenderer.DrawHorizon` (`NextHorizonRenderer.cs:74-99`): the
/// sunrise/sunset sheet pair over the sky gradient, after the 13 dither
/// overlays. `ShouldDrawSurfaceBackground` is the caller's gate.
/// `Main.DrawCapture`'s `captureBackground` head (`Main.cs:58425`) calls
/// `HorizonRenderer.DrawHorizon()` right after `DrawSimpleSurfaceBackground`
/// and before the stars/sun steps — hence `pub(crate)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_horizon(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    view_top: f32,
    tint: [f32; 3],
    background_enabled: bool,
    bg_alpha_front: &[f32; 16],
    time: f64,
    day: bool,
    atmo: f32,
    cloud_alpha: f32,
    mushroom: f32,
    eclipse: bool,
    game_menu: bool,
    drunk: bool,
) {
    let idx = horizon_phase(world.moon_phase, day, time) % 4;
    let (mut sunset, mut sunrise) =
        horizon_visibilities(time, day, atmo, cloud_alpha, mushroom, eclipse);
    menu_visibility_kill(&mut sunset, &mut sunrise, game_menu, drunk);
    let rect = horizon_gradient_rect(view_top, world.world_surface, screen, zoom);
    let rect_size = [rect[2], rect[3]];

    // `:93-96`: `foreach (BackgroundGradientDrawer drawer in SunGradients.BackgroundDrawers) drawer.Draw();`
    if background_enabled {
        if let Some(dither) = sky.colorgradient_dither {
            let draw_rect = drawer_gradient_rect(view_top, world.world_surface, screen, zoom);
            for (row, (color, slot, ids)) in background_gradient_drawers(world).iter().enumerate() {
                let weight = bg_alpha_front[*slot];
                if weight <= 0.0 {
                    continue;
                }
                if !drawer_hits(ids, drawer_check_ids(row)) {
                    continue;
                }
                let mut c = [0u8; 4];
                for ch in 0..3 {
                    let base = ((*color)[ch] as f32 * tint[ch]) as i32 as u8;
                    c[ch] = (base as f32 * weight) as i32 as u8;
                }
                c[3] = (255.0 * weight) as i32 as u8;
                if c[3] == 0 {
                    continue;
                }
                push_screen(
                    r,
                    camera,
                    zoom,
                    screen,
                    [draw_rect[0], draw_rect[1]],
                    [draw_rect[2], draw_rect[3]],
                    dither.uv,
                    to_tint(c),
                );
            }
        }
    }

    // `:91-98`: `Color.White * visibility` (all four channels scale, and the
    // result is XNA's BYTE-truncated colour — the tint convention is byte/255).
    if sunrise != 0.0 {
        if let Some(t) = sky.sunrise[idx] {
            push_screen(
                r,
                camera,
                zoom,
                screen,
                [rect[0], rect[1]],
                rect_size,
                t.uv,
                to_tint(mul_byte([255; 4], sunrise)),
            );
        }
    }
    if sunset != 0.0 {
        if let Some(t) = sky.sunset[idx] {
            push_screen(
                r,
                camera,
                zoom,
                screen,
                [rect[0], rect[1]],
                rect_size,
                t.uv,
                to_tint(mul_byte([255; 4], sunset)),
            );
        }
    }
}

/// `NextHorizonRenderer.DrawSurfaceLayer(layerIndex)` (`:108-151`). Only layer 3
/// draws: the `colorgradient` wash, flipped for the sunrise half and normal for
/// the sunset half. Layers 0..2 compute the visibilities and emit nothing.
#[allow(clippy::too_many_arguments)]
fn draw_surface_layer(
    layer_index: usize,
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    view_top: f32,
    time: f64,
    day: bool,
    atmo: f32,
    cloud_alpha: f32,
    mushroom: f32,
    eclipse: bool,
    game_menu: bool,
    drunk: bool,
) {
    if layer_index != 3 {
        return; // `:130-141`: `num` is computed but never drawn for 0..2
    }
    let Some(tex) = sky.colorgradient else {
        return;
    };
    let idx = horizon_phase(world.moon_phase, day, time) % 4;
    let (mut sunset, mut sunrise) =
        horizon_visibilities(time, day, atmo, cloud_alpha, mushroom, eclipse);
    menu_visibility_kill(&mut sunset, &mut sunrise, game_menu, drunk);
    let rect = horizon_gradient_rect(view_top, world.world_surface, screen, zoom);
    let size = [rect[2], rect[3]];
    // `:143-146`: `array[0] * num * visibility * 0.6f`, num = 1 at layer 3.
    let sunrise_first = sun_gradients::SUNRISES_FIRST[idx];
    let sunset_first = sun_gradients::SUNSETS_FIRST[idx];
    let sunrise_c = [
        sunrise_first[0] as u8,
        sunrise_first[1] as u8,
        sunrise_first[2] as u8,
        255,
    ];
    let sunset_c = [
        sunset_first[0] as u8,
        sunset_first[1] as u8,
        sunset_first[2] as u8,
        255,
    ];
    let sunrise_t = mul_byte(mul_byte(sunrise_c, sunrise), 0.6);
    let sunset_t = mul_byte(mul_byte(sunset_c, sunset), 0.6);
    // The sunrise pass is `SpriteEffects.FlipHorizontally` (`:143`).
    let flipped = [tex.uv[2], tex.uv[1], tex.uv[0], tex.uv[3]];
    if sunrise_t[3] != 0 {
        push_screen(
            r,
            camera,
            zoom,
            screen,
            [rect[0], rect[1]],
            size,
            flipped,
            to_tint(sunrise_t),
        );
    }
    if sunset_t[3] != 0 {
        push_screen(
            r,
            camera,
            zoom,
            screen,
            [rect[0], rect[1]],
            size,
            tex.uv,
            to_tint(sunset_t),
        );
    }
}

/// `Main.DrawUnderworldBackground` (`Main.cs:54123-54140`): the hell parallax
/// stack. `Main.DrawBG` calls it right after `DrawSurfaceBG` and before
/// `DoDraw`'s `DrawBackground`, only while `Main.BackgroundEnabled`. The layers
/// draw far→near (4..0); the geometry comes from
/// [`super::underworld_bg::underworld_layer_plan`] (witnessed line-for-line) and
/// the tiling loop from [`super::bg_target::push_underworld_layer`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_underworld_background(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    game_zoom: f32,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    global_time: f32,
    flash_power: f32,
    background_enabled: bool,
    map_fullscreen: bool,
    sky_color: [f32; 3],
    surface_px: f32,
    game_menu: bool,
    ambience: &[crate::ambience::SkyEntity],
    lookups: &crate::assets::Lookups,
    amb_ctx: &crate::ambience::SkyDrawCtx<'_>,
    event_skies: &crate::event_skies::EventSkies,
    slime_sky: Option<&crate::slime_sky::SlimeSky>,
    sandstorm_sky: Option<&crate::render::sandstorm_sky::SandstormSky>,
    sandstorm_severity: f32,
    lantern_sky: &crate::render::lantern_sky::LanternSky,
) {
    draw_underworld_background_inner(
        r,
        camera,
        zoom,
        game_zoom,
        screen,
        world,
        sky,
        global_time,
        flash_power,
        background_enabled,
        map_fullscreen,
        sky_color,
        surface_px,
        game_menu,
        ambience,
        lookups,
        amb_ctx,
        event_skies,
        slime_sky,
        sandstorm_sky,
        sandstorm_severity,
        lantern_sky,
    );
}

/// `Main.DrawUnderworldBackground` (`Main.cs:54123-54140`) body.
#[allow(clippy::too_many_arguments)]
fn draw_underworld_background_inner(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    game_zoom: f32,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    global_time: f32,
    // `WorldGen.BackgroundsCache.GetFlashPower(12)` — the underworld's style-change
    // flash (`DrawSurfaceBG_DrawChangeOverlay(12)`, `Main.cs:54138`).
    flash_power: f32,
    background_enabled: bool,
    // A07-0224 / `Main.cs:54129-54136`, `:54232`: the `SkyManager` band inputs
    // the C# `DrawUnderworldBackground` re-emits after `ResetDepthTracker`
    // (the same set `draw_surface_bg` threads) plus the `mapFullscreen` gate
    // of the trailing `DrawRemainingDepth`.
    map_fullscreen: bool,
    sky_color: [f32; 3],
    surface_px: f32,
    game_menu: bool,
    ambience: &[crate::ambience::SkyEntity],
    lookups: &crate::assets::Lookups,
    amb_ctx: &crate::ambience::SkyDrawCtx<'_>,
    event_skies: &crate::event_skies::EventSkies,
    slime_sky: Option<&crate::slime_sky::SlimeSky>,
    sandstorm_sky: Option<&crate::render::sandstorm_sky::SandstormSky>,
    sandstorm_severity: f32,
    lantern_sky: &crate::render::lantern_sky::LanternSky,
) {
    if !background_enabled {
        return; // `Main.cs:65774`
    }
    // `Main.cs:54127`: `screenOffset = screenPosition + (screenWidth>>1,
    // screenHeight>>1)` in the BACKGROUND pass' space (screen / bgZoom).
    // `Main.screenPosition` in the background pass: `focus - screen/(2*bgZoom)`
    // (`Main.cs:62032`, `SpriteViewMatrix.Rebuild`), NOT the raw framebuffer
    // half — the F2 zoom-space residue (J5).
    let screen_pos = [
        camera.x - screen.x * 0.5 / zoom,
        camera.y - screen.y * 0.5 / zoom,
    ];
    // `Main.cs:54125`: the stack runs only when the view bottom reaches
    // `(maxTilesY - 220) * 16`.
    if !super::underworld_bg::underworld_pass_visible(
        screen_pos[1],
        screen.y / zoom,
        world.height,
    ) {
        return;
    }
    // `Main.cs:54128`: `(GameZoomTarget - 1) * 0.5 * 200`.
    let push_up = super::underworld_bg::underworld_push_up(game_zoom);
    // `Main.cs:54127`: `screenOffset = screenPosition + (screenWidth>>1,
    // screenHeight>>1)` with the BACKGROUND pass' `screenWidth = screen/bgZoom`
    // (`PlayerInput.SetZoom_Background`), so the two terms cancel to `focus`
    // (`screen_pos` above is already the zoom-corrected top-left).
    let screen_offset = [
        screen_pos[0] + ((screen.x / zoom) as i32 >> 1) as f32,
        screen_pos[1] + ((screen.y / zoom) as i32 >> 1) as f32,
    ];
    // `Main.UnderworldLayer = maxTilesY - 200` (`Main.cs:3000`).
    let underworld_layer = world.height - 200;
    let ids = super::underworld_bg::underworld_bg_set(world.underworld_bg_style as i32);
    let black_uv = sky.black_tile.map_or([0.0; 4], |t| t.uv);
    // A07-0224 / `Main.cs:54129`, `:54136`, `:54232`: the C#
    // `DrawUnderworldBackground` resets the `SkyManager` depth tracker at
    // entry (`SkyManager.ResetDepthTracker`), every
    // `DrawUnderworldBackgroundLayer` emits `DrawToDepth(1f / vector.X)`
    // (`vector.X = 1 / (layer*2 + 3)` → minDepth 11, 9, 7, 5, 3) BEFORE pushing
    // the layer, and the trailing `if (!mapFullscreen) DrawRemainingDepth`
    // flushes the rest. Re-emit the same active-sky bands `draw_surface_bg`
    // dispatches (ambience, party balloons, slime sky, sandstorm tint, lantern
    // sky) on a fresh tracker.
    let origin = camera - screen * 0.5 / zoom;
    let screen_logical = logical_screen(screen, zoom);
    let mut amb_last = f32::INFINITY;
    let mut party_last = f32::INFINITY;
    let mut lantern_last = f32::INFINITY;
    let draw_bands = |r: &mut SpriteRenderer,
                      min_depth: f32,
                      amb_last: &mut f32,
                      party_last: &mut f32,
                      lantern_last: &mut f32| {
        let band_max = *amb_last;
        crate::ambience::draw_range_min(r, ambience, lookups, amb_ctx, min_depth, amb_last);
        if *party_last > min_depth {
            crate::event_skies::draw_balloons_band(
                r,
                event_skies,
                lookups,
                camera,
                zoom,
                screen,
                origin,
                screen_logical,
                game_menu,
                sky_color,
                surface_px,
                min_depth,
                *party_last,
            );
            *party_last = min_depth;
        }
        if let Some(ss) = slime_sky {
            ss.draw_band(
                r,
                &sky.slime_sky,
                camera,
                zoom,
                screen,
                origin,
                sky_color,
                min_depth,
                band_max,
                game_menu,
            );
        }
        if let Some(sand) = sandstorm_sky {
            let max_depth = if band_max == f32::INFINITY {
                f32::MAX
            } else {
                band_max
            };
            sand.draw(
                r,
                camera,
                zoom,
                [screen.x, screen.y],
                sky_color,
                sandstorm_severity,
                min_depth,
                max_depth,
            );
        }
        if *lantern_last > min_depth {
            lantern_sky.draw(
                r,
                lookups,
                camera,
                zoom,
                screen,
                origin,
                screen_logical,
                world.world_surface,
                global_time,
                min_depth,
                *lantern_last,
            );
            *lantern_last = min_depth;
        }
    };
    // `Main.cs:54130-54132`: `for (num = 4; num >= 0; num--)` — far to near.
    for layer in (0..5).rev() {
        // `Main.cs:54152`, `:54232`: `num2 = layer*2 + 3`, `vector.X = 1 / num2`,
        // `SkyManager.Instance.DrawToDepth(spriteBatch, 1f / vector.X)`.
        let min_depth = (layer * 2 + 3) as f32;
        draw_bands(r, min_depth, &mut amb_last, &mut party_last, &mut lantern_last);
        let Some(tex) = sky.underworld[layer] else {
            continue; // the sheet for this style/id did not decode
        };
        let plan = super::underworld_bg::underworld_layer_plan(
            layer as i32,
            ids[layer],
            tex.w as i32,
            tex.h as i32,
            screen_offset,
            screen_pos,
            // `Main.screenWidth/Height` in the background pass are the
            // zoom-scaled `screen / bgZoom` (`SetZoom_Background`).
            [screen.x / zoom, screen.y / zoom],
            push_up,
            global_time,
            underworld_layer,
        );
        super::bg_target::push_underworld_layer(
            r,
            camera,
            zoom,
            screen,
            &plan,
            Some(&tex),
            black_uv,
        );
    }
    // `Main.cs:54134-54136`: `if (!mapFullscreen) { SkyManager.Instance.DrawRemainingDepth(spriteBatch); }`
    if !map_fullscreen {
        draw_bands(
            r,
            f32::NEG_INFINITY,
            &mut amb_last,
            &mut party_last,
            &mut lantern_last,
        );
        // `SkyManager.DrawRemainingDepth` (`Main.cs:54136`, `SkyManager.cs:70-74`):
        // the remaining band `(float.MinValue, _lastDepth)` crosses depth 0, so
        // the active `MoonLordSky` full-screen black quad is painted by the
        // `event_skies::draw_balloons_band` dispatcher inside this flush
        // (`MoonLordSky.cs:63-70`), before the area-12 change overlay.
    }
    // `Main.cs:54138`: the underworld's style-change overlay is area 12, drawn
    // after the full far→near stack (J5-7).
    draw_change_overlay(r, camera, zoom, screen, flash_power);
}

// The live cloud field (`crate::cloud::CloudField`, W4-g69) replaced the
// retired `make_clouds`/`CloudSprite` stand-in: `Cloud.addCloud`'s spawn RNG,
// the wind drift, the rain-cloud darkening and the camera parallax now run as
// the C# does; the draw below consumes the 200-slot pool directly.

/// Default-derivable: every sheet is an `Option` guard (`None` draws nothing),
/// which is also what the headless flow tests construct.
#[derive(Default)]
pub(crate) struct SkyAssets {
    /// Snow biome: mountains `Main.snowMntBG` (default `Background_35/36`),
    /// pine line `Main.snowBG` (default `Background_37..39`), all resolved
    /// from the world's `setBG(3)` style (W4-g71). The old fixed forest
    /// `far`/`near`/`forest` fields retired onto the four-set
    /// `forest_mnt`/`forest_sets` tables below (W4-g70).
    pub(crate) snow_far: Option<BgTex>,
    pub(crate) snow_near: Option<BgTex>,
    pub(crate) snow_trees: [Option<BgTex>; 3],
    /// Ocean horizon (`Main.oceanBG`, default `Background_28`), resolved from
    /// the world's `setBG(7)` style.
    pub(crate) ocean: Option<BgTex>,
    /// Desert dunes: the Pure variant's far/middle rows (`Background_21/20`
    /// at style 0) plus the mountain layers behind them (`Background_23`
    /// far, `Background_22` near). The three evil/hallow variants live in
    /// `desert_variants`.
    pub(crate) desert_far: Option<BgTex>,
    pub(crate) desert_near: Option<BgTex>,
    /// The Pure variant's third row (`Background_250`, desert style 4 only).
    pub(crate) desert_third: Option<BgTex>,
    pub(crate) desert_far_mnt: Option<BgTex>,
    pub(crate) desert_near_mnt: Option<BgTex>,
    /// `Main.desertBackgroundSet.{Corrupt,Crimson,Hallow}` — the three rows
    /// `DrawSurfaceBG_GoodEvilDesert` swaps in for front styles 5/14/13
    /// (`Main.cs:60868-60884`). Index order matches `World::desert_bg_set`
    /// minus Pure: [Corrupt, Crimson, Hallow].
    pub(crate) desert_variants: [[Option<BgTex>; 3]; 3],
    /// The GoodEvilDesert fallback dunes (`Background_26/27`,
    /// `Main.cs:60885-60925`) — drawn when the style's variant set is empty.
    pub(crate) desert_fallback: [Option<BgTex>; 2],
    /// Storm cloud banks (`Background_112/113`), faded in by `cloudBGAlpha`.
    pub(crate) storm_far: Option<BgTex>,
    pub(crate) storm_near: Option<BgTex>,
    // Per-biome foreground layers, indexed by style variant then layer (0-2).
    // These are loaded on demand from the atlas by texture ID; each biome's
    // `*_bg` field on `World` holds the 3 active C# texture IDs.
    /// `DrawSurfaceBG_Corrupt` textures (`Background_12/13/14` style 0 default).
    pub(crate) corrupt_layers: [Option<BgTex>; 3],
    /// `DrawSurfaceBG_Jungle` (style 0: `Background_15/16/17`).
    pub(crate) jungle_layers: [Option<BgTex>; 3],
    /// `DrawSurfaceBG_Hallow` (style 0: `Background_29/30/31`).
    pub(crate) hallow_layers: [Option<BgTex>; 3],
    /// `DrawSurfaceBG_Crimson` (style 0: `Background_43/44/45`).
    pub(crate) crimson_layers: [Option<BgTex>; 3],
    /// `DrawSurfaceBG_Mushroom` (style 0: `Background_46/47/48`).
    pub(crate) mushroom_layers: [Option<BgTex>; 3],
    /// W4-g70: the four forest sets' tree lines (`Main.treeBGSet1..4`,
    /// resolved from `World.forest_bg_styles` through `SetForestBGSet`).
    /// Set 1 style 0 is the classic `Background_9/10/11` row.
    pub(crate) forest_sets: [[Option<BgTex>; 3]; 4],
    /// The four forest sets' hill pairs (`Main.treeMntBGSet1..4` at `setBG`
    /// time; the live animated ids ride `App.forest_hills` and resolve
    /// through `forest_mnt_anim` at draw).
    pub(crate) forest_mnt: [[Option<BgTex>; 2]; 4],
    /// The animated hill families' sheets, indexed by id: 94/114/115/116
    /// (near) + 93/168/169/170 (far) and 180..183 (near). `None` when the
    /// world's styles never reach them (the atlas packs them only then).
    pub(crate) forest_mnt_anim: std::collections::HashMap<i32, BgTex>,
    /// The 173 tree line's four draw-time frames (`Background_251..254`,
    /// `Main.cs:61373`), packed only when a set's row 0 is 173.
    pub(crate) forest_173_frames: [Option<BgTex>; 4],
    /// `Background_1`: the one-row surface transition into the underground backdrop.
    pub(crate) underground_transition: Option<BgTex>,
    /// `Background_2`: the tiled dirt backdrop (`_drawBackground_backTexture[1]`).
    pub(crate) underground: Option<BgTex>,
    /// `Background_3`: the rock-layer bands (`_drawBackground_backTexture[3]`, style 0).
    pub(crate) rock: Option<BgTex>,
    /// `Background_4`: the one-row band that closes the dirt sheet at the rock
    /// transition (`_drawBackground_backTexture[2]`, style 0).
    pub(crate) rock_band: Option<BgTex>,
    /// `Background_6`: the rock→magma transition band
    /// (`_drawBackground_backTexture[4]`, style 0).
    pub(crate) magma_transition: Option<BgTex>,
    /// The per-biome underground `Background_<id>` pages: every id the 22-case
    /// style table (`Main.cs:55274-55470`, `bg_styles::background_style_sheets`)
    /// can pick, packed in the world half (`assets::underground_bg_sheet_ids`).
    /// Looked up by real id in the underground `back_texture` (`LoadBackground`,
    /// `Main.cs:55471-55477`).
    pub(crate) underground_pages: std::collections::HashMap<usize, BgTex>,
    /// `Background_125..127` (`128px wide`, three 96 px frames): the animated magma
    /// field, picked by `Main.hellBackStyle` (`Main.cs:54000-54007`).
    pub(crate) magma: [Option<BgTex>; 3],
    /// `Background_185..187`: the hell floor row, picked by `Main.hellBackStyle`
    /// (`Main.cs:54008`).
    pub(crate) hell_bottom: [Option<BgTex>; 3],
    /// `Images/Black_Tile`: the solid black sheet of
    /// `DrawBackground_DrawUnderworldBlackBox`.
    pub(crate) black_tile: Option<BgTex>,
    pub(crate) sun: Option<BgTex>,
    /// `Images/Sun3`: the eclipse sun (`Main.cs:64645`).
    pub(crate) sun_eclipse: Option<BgTex>,
    /// `Images/Sun2`: the Sunglasses-head sun (`Main.cs:64650`, head == 12).
    pub(crate) sun_sunglasses: Option<BgTex>,
    /// `Images/Extra_280`: the sunglasses overlay drawn at alpha 100 over the
    /// Sun2 body (`Main.cs:64665-64667`).
    pub(crate) sunglasses_overlay: Option<BgTex>,
    /// `Images/Moon_0..8` (50x400: eight 50 px phase rows); `Main.moonType` picks
    /// the sheet, `Main.moonPhase` the row.
    pub(crate) moon: [Option<BgTex>; 9],
    /// `Images/Moon_Smiley`: the drunk seed's whole-frame moon
    /// (`Main.cs:64679-64682`, rotation `num9/2 + π`).
    pub(crate) moon_smiley: Option<BgTex>,
    /// `Images/Moon_Pumpkin` / `Moon_Snow`: the event moons' phase-row sheets
    /// (`Main.cs:64681-64693`), same 8-row layout as `Moon_0..8`.
    pub(crate) moon_pumpkin: Option<BgTex>,
    pub(crate) moon_snow: Option<BgTex>,
    /// `Images/Misc/Sunflare/flare1/flare2`: `NextHorizonRenderer.DrawSun`'s
    /// five flare quads (`NextHorizonRenderer.cs:171-184`).
    pub(crate) sunflare1: Option<BgTex>,
    pub(crate) sunflare2: Option<BgTex>,
    pub(crate) stars: Vec<Option<BgTex>>,
    /// W4-f39: `Images/Misc/Sky_Slime_1..4` — the SlimeSky's falling-slime
    /// sheets (`SlimeSky.cs:79-83`), each a 4-row animation strip.
    pub(crate) slime_sky: [Option<BgTex>; 4],
    /// `NextHorizonRenderer._sunriseTextures` (`NextHorizonRenderer.cs:41-47`):
    /// `Misc/Sunrise/Sunrise_{Blue,Violet,Yellow,Aluminum}`, indexed by
    /// `Main.HorizonPhase % 4` (`DrawHorizon`, `:99-101`).
    pub(crate) sunrise: [Option<BgTex>; 4],
    /// `NextHorizonRenderer._sunsetTextures` (`:48-54`):
    /// `Misc/Sunset/Sunset_{Blue,Dark,Pink,Red}`.
    pub(crate) sunset: [Option<BgTex>; 4],
    /// `NextHorizonRenderer._sunflareGradientTexture` (`:55`):
    /// `Misc/Sunflare/colorgradient`, the `DrawSurfaceLayer(3)` wash.
    pub(crate) colorgradient: Option<BgTex>,
    /// `BackgroundGradientDrawer._sunflareGradientDitherTexture`:
    /// `Misc/Sunflare/colorgradientdither`, the 13 `BackgroundDrawers`.
    pub(crate) colorgradient_dither: Option<BgTex>,
    /// `TextureAssets.Background[49]` (`Main.cs:61291`): the rain/graveyard
    /// fog sheet `DrawSurfaceBG` tiles over the horizon.
    pub(crate) fog: Option<BgTex>,
    /// `TextureAssets.Background[18]`/`[19]` (`Main.cs:61156-61161`): the
    /// hallow "holy tiles" distant pair drawn while `SceneMetrics.HolyTileCount`
    /// is positive, tinted by the count-derived `num18`.
    pub(crate) hallow_holy_far: Option<BgTex>,
    pub(crate) hallow_holy_near: Option<BgTex>,
    /// `DrawSurfaceBG_BackMountainsStep1/2`'s evil/crimson rows
    /// (`Main.cs:61534-61556`, `:61590-61617`): `Background_24` (far) /
    /// `Background_25` (near) for far slots 2, `Background_24`/`Background_42`
    /// for far slot 5 (crimson != 5), and `Background_246`/`247` for far
    /// slot 6 when `hallowBG == 3`.
    pub(crate) evil_far: Option<BgTex>,
    pub(crate) evil_near: Option<BgTex>,
    pub(crate) crimson_far: Option<BgTex>,
    pub(crate) crimson_near: Option<BgTex>,
    pub(crate) hallow3_far: Option<BgTex>,
    pub(crate) hallow3_near: Option<BgTex>,
    /// `Main.cloudBGX[2]` (`Main.cs:547`): the wind-driven horizontal phase of
    /// the two storm cloud banks, advanced inside `DrawSurfaceBG`
    /// (`Main.cs:61056`/`:61091`). Interior-mutable because the bank block runs
    /// on an immutable `&SkyAssets` (the C# keeps it in a static).
    pub(crate) cloud_bg_x: std::cell::Cell<[f32; 2]>,
    /// `TextureAssets.Underworld[Main.underworldBG[0..5]]`
    /// (`DrawUnderworldBackgroundLayer`, `Main.cs:54142`): the five hell
    /// parallax sheets of this world's rolled `setBG(9)` style.
    pub(crate) underworld: [Option<BgTex>; 5],
}

/// The live star pool's element is [`crate::star_field::Star`] (W4-g70
/// lane 8); the draw below reads its per-tick twinkle/rotation directly.

pub(crate) fn sky_tex(
    atlas: &Atlas,
    name: &str,
    sub: Option<(u32, u32, u32, u32)>,
) -> Option<BgTex> {
    let rect = atlas.sheet(name)?;
    let (sx, sy, w, h) = sub.unwrap_or((0, 0, rect.width, rect.height));
    if sx + w > rect.width || sy + h > rect.height {
        return None;
    }
    Some(BgTex {
        uv: [
            (rect.x + sx) as f32 / atlas.width as f32,
            (rect.y + sy) as f32 / atlas.height as f32,
            (rect.x + sx + w) as f32 / atlas.width as f32,
            (rect.y + sy + h) as f32 / atlas.height as f32,
        ],
        w: w as f32,
        h: h as f32,
    })
}

pub(crate) fn make_sky_assets(atlas: &Atlas, world: &World) -> SkyAssets {
    // The eight surface variants draw whatever `WorldGen.setBG` rolled for
    // this world (`Main.corruptBG` etc.); `-1` means the C# layer is skipped.
    let layers = |ids: [i32; 3]| {
        ids.map(|i| {
            if i >= 0 {
                sky_tex(atlas, &format!("Background_{i}"), None)
            } else {
                None
            }
        })
    };
    let one = |id: i32| {
        if id >= 0 {
            sky_tex(atlas, &format!("Background_{id}"), None)
        } else {
            None
        }
    };
    let snow_mnts = world.snow_mountains();
    let desert = world.desert_bg_set();
    SkyAssets {
        // W4-g71: the snow/ocean/desert sheets resolve from the world's
        // live `setBG(3/6/7)` styles (the fixed 35/36/37..39/28/21/20
        // stand-ins retired); the forest sets ride the g70 four-set tables
        // below (the old fixed far/near/forest fields dropped).
        snow_far: one(snow_mnts[0]),
        snow_near: one(snow_mnts[1]),
        snow_trees: layers(world.snow_bg()),
        ocean: one(world.ocean_bg()),
        desert_far: one(desert[0][0]),
        desert_near: one(desert[0][1]),
        desert_third: one(desert[0][2]),
        desert_far_mnt: sky_tex(atlas, "Background_23", None),
        desert_near_mnt: sky_tex(atlas, "Background_22", None),
        // [Corrupt, Crimson, Hallow] — `World::desert_bg_set`'s rows 1..3.
        desert_variants: [layers(desert[1]), layers(desert[2]), layers(desert[3])],
        desert_fallback: [26, 27].map(|i| sky_tex(atlas, &format!("Background_{i}"), None)),
        storm_far: sky_tex(atlas, "Background_112", None),
        storm_near: sky_tex(atlas, "Background_113", None),
        corrupt_layers: layers(world.corrupt_bg()),
        jungle_layers: layers(world.jungle_bg()),
        hallow_layers: layers(world.hallow_bg()),
        crimson_layers: layers(world.crimson_bg()),
        mushroom_layers: layers(world.mushroom_bg()),
        forest_sets: std::array::from_fn(|n| layers(world.forest_bg(n).1)),
        forest_mnt: std::array::from_fn(|n| {
            world
                .forest_bg(n)
                .0
                .map(|i| sky_tex(atlas, &format!("Background_{i}"), None))
        }),
        forest_mnt_anim: [93, 94, 114, 115, 116, 168, 169, 170, 180, 181, 182, 183]
            .into_iter()
            .filter_map(|i| sky_tex(atlas, &format!("Background_{i}"), None).map(|t| (i, t)))
            .collect(),
        forest_173_frames: [251, 252, 253, 254]
            .map(|i| sky_tex(atlas, &format!("Background_{i}"), None)),
        underground_transition: sky_tex(atlas, "Background_1", None),
        underground: sky_tex(atlas, "Background_2", None),
        rock: sky_tex(atlas, "Background_3", None),
        rock_band: sky_tex(atlas, "Background_4", None),
        magma_transition: sky_tex(atlas, "Background_6", None),
        // Every packed `Background_<id>` page (the per-biome underground sheets
        // live at ids up to 297; classic ids are also in the dedicated fields).
        underground_pages: (0..=297usize)
            .filter_map(|id| sky_tex(atlas, &format!("Background_{id}"), None).map(|t| (id, t)))
            .collect(),
        magma: [125, 126, 127].map(|i| sky_tex(atlas, &format!("Background_{i}"), None)),
        hell_bottom: [185, 186, 187].map(|i| sky_tex(atlas, &format!("Background_{i}"), None)),
        black_tile: sky_tex(atlas, "Black_Tile", None),
        sun: sky_tex(atlas, "Sun", None),
        sun_eclipse: sky_tex(atlas, "Sun3", None),
        sun_sunglasses: sky_tex(atlas, "Sun2", None),
        sunglasses_overlay: sky_tex(atlas, "Extra_280", None),
        moon: std::array::from_fn(|i| sky_tex(atlas, &format!("Moon_{i}"), None)),
        moon_smiley: sky_tex(atlas, "Moon_Smiley", None),
        moon_pumpkin: sky_tex(atlas, "Moon_Pumpkin", None),
        moon_snow: sky_tex(atlas, "Moon_Snow", None),
        sunflare1: sky_tex(atlas, "Misc/Sunflare/flare1", None),
        sunflare2: sky_tex(atlas, "Misc/Sunflare/flare2", None),
        stars: (0..4)
            .map(|i| sky_tex(atlas, &format!("Star_{i}"), None))
            .collect(),
        slime_sky: std::array::from_fn(|i| sky_tex(atlas, &format!("Misc/Sky_Slime_{}", i + 1), None)),
        // `NextHorizonRenderer.LoadTextures` (`NextHorizonRenderer.cs:37-64`):
        // the four sunrise and four sunset sheets, in the vanilla list order.
        sunrise: ["Blue", "Violet", "Yellow", "Aluminum"]
            .map(|n| sky_tex(atlas, &format!("Misc/Sunrise/Sunrise_{n}"), None)),
        sunset: ["Blue", "Dark", "Pink", "Red"]
            .map(|n| sky_tex(atlas, &format!("Misc/Sunset/Sunset_{n}"), None)),
        colorgradient: sky_tex(atlas, "Misc/Sunflare/colorgradient", None),
        colorgradient_dither: sky_tex(atlas, "Misc/Sunflare/colorgradientdither", None),
        // `TextureAssets.Background[49]` (48x1300): the fog sheet.
        fog: sky_tex(atlas, "Background_49", None),
        // J5-5: the hallow "holy tiles" pair (`Main.cs:61156-61161`).
        hallow_holy_far: sky_tex(atlas, "Background_18", None),
        hallow_holy_near: sky_tex(atlas, "Background_19", None),
        // J5-6: the evil/crimson/hallow far-mountain rows
        // (`Main.cs:61534-61556`, `:61590-61617`). Ids 24/25/42/246/247.
        evil_far: sky_tex(atlas, "Background_24", None),
        evil_near: sky_tex(atlas, "Background_25", None),
        crimson_far: sky_tex(atlas, "Background_24", None),
        crimson_near: sky_tex(atlas, "Background_42", None),
        hallow3_far: sky_tex(atlas, "Background_246", None),
        hallow3_near: sky_tex(atlas, "Background_247", None),
        cloud_bg_x: std::cell::Cell::new([0.0; 2]),
        // `WorldGen.setBG` case 9's five `Underworld` ids (`WorldGen.cs:7609-7635`);
        // the sheets live under `Images/Backgrounds/Underworld <id>`.
        underworld: super::underworld_bg::underworld_bg_set(world.underworld_bg_style as i32)
            .map(|id| sky_tex(atlas, &format!("Backgrounds/Underworld {id}"), None)),
    }
}

/// The static star field (`make_stars`/`StarSprite`) is retired (W4-g70
/// lane 8): the live pool lives in [`crate::star_field`] — `Star.Update`
/// steps the twinkle/rotation per tick, so the draw reads the live values
/// instead of re-deriving them from `anim_time`.

/// `NextHorizonRenderer.GetCelestialEffectPower`
/// (`NextHorizonRenderer.cs:315-325`): the flare strength ramps in over the
/// first 3600 ticks and out over the last 1800 of each half-day.
pub(crate) fn celestial_effect_power(time: f64, day: bool) -> f32 {
    let remap = |v: f32, lo: f32, hi: f32, a: f32, z: f32| {
        a + (z - a) * ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
    };
    let t = time as f32;
    if day {
        remap(t, 0.0, 3600.0, 0.0, 1.0) * remap(t, 52200.0, 54000.0, 1.0, 0.0)
    } else {
        remap(t, 0.0, 3600.0, 0.0, 1.0) * remap(t, 30600.0, 32400.0, 1.0, 0.0)
    }
}

/// `DrawClouds_Distant`'s cY (`Main.cs:61360-61378`): the UNSCALED cloud Y
/// over `num = backgroundTopMagicNumber * 750 + 830 + scAdj + pushBGTopHack`
/// (the distant call passes hack 0, `Main.cs:61002`).
pub(crate) fn cloud_distant_cy(y: f32, magic: f32, sc_adj: f32) -> f32 {
    y + (magic * 750.0 + 830.0 + sc_adj)
}

/// `DrawClouds_Closer`'s cY (`Main.cs:61340-61355`):
/// `Y * (screenHeight / 600) + num + 200`, `num = bgTopY - 50`.
pub(crate) fn cloud_closer_cy(y: f32, screen_h: f32, bg_top_y: f32) -> f32 {
    y * (screen_h / 600.0) + (bg_top_y - 50.0) + 200.0
}

/// `DrawClouds_Closest`'s cY (`Main.cs:61320-61338`):
/// `Y * (screenHeight / 600) - 100 + num`, `num = bgTopY * 1.01 - 150`.
pub(crate) fn cloud_closest_cy(y: f32, screen_h: f32, bg_top_y: f32) -> f32 {
    y * (screen_h / 600.0) - 100.0 + (bg_top_y * 1.01 - 150.0)
}

/// The `DrawCloud` colour chain (`NextHorizonRenderer.cs:246-257`), verbatim
/// byte math: `Cloud.cloudColor(ColorOfTheSkies)` (`Cloud.cs:231-243`, every
/// channel including alpha truncated through the byte cast), the distant
/// pass's red/green pull (`OriginalColorsForCloud`, `NextHorizonRenderer.cs:259-268`), the
/// `atmo < 1` dim (`:252-255`, XNA's float `Color * float` truncates each
/// channel through the byte cast) and the `globalCloudAlpha` multiply
/// (`:256`). Returns the tint normalised to `[0, 1]` — the `render/gore.rs`
/// byte convention.
pub(crate) fn draw_cloud_color(
    sky: [f32; 3],
    scale: f32,
    alpha: f32,
    pass: u8,
    atmo: f32,
    global_cloud_alpha: f32,
) -> [f32; 4] {
    // `Main.ColorOfTheSkies` as XNA bytes (alpha 255 — `SetBackColor` builds
    // it from `new Color(r, g, b)`).
    let bg = [
        (sky[0] * 255.0) as i32 as u8,
        (sky[1] * 255.0) as i32 as u8,
        (sky[2] * 255.0) as i32 as u8,
        255u8,
    ];
    let mut c = crate::cloud::cloud_color(scale, alpha, bg);
    crate::cloud::original_colors_for_cloud(&mut c, scale, pass);
    if atmo < 1.0 {
        // `Color operator *(Color, float)`: `(byte)((int)channel * value)` —
        // XNA truncates, it does not round (`Color.cs` multiply operator).
        for ch in c.iter_mut() {
            *ch = (*ch as f32 * atmo) as i32 as u8;
        }
    }
    let mut out = [0.0f32; 4];
    for (o, ch) in out.iter_mut().zip(c) {
        *o = (ch as f32 * global_cloud_alpha) as i32 as u8 as f32 / 255.0;
    }
    out
}

/// One `DrawClouds_*` pass (`Main.cs:61320-61382`) over the live 200-slot pool:
/// slot order 0..200, the verbatim bucket gate (`cloud_in_bucket` — scale
/// 1.15f passes BOTH 2 and 3, the C# double/float edge), `cY` from the caller
/// (each pass's own formula), the screen X straight off `Cloud.position.X`
/// (`UpdateCloudParallax` already moved it against the camera). `sky` is
/// `Main.ColorOfTheSkies` and `global_cloud_alpha` is
/// `ProcessCloudAlpha() * Main.atmo` (`Main.cs:60999`).
///
/// `EndDrawingClouds` → `NextHorizonRenderer.CloudsEnd`
/// (`NextHorizonRenderer.cs:327-361`) re-draws the buffered sprites through
/// the `GameShaders.Misc["HorizonClouds"]` shader — the sun/moon-tinted
/// cloud shading (the celestial colour + position, the visibility factor
/// scaled by `1 - cloudBGAlpha`). The port's misc-shader infrastructure is
/// unported (W4-g69, documented in ANALYSIS "Clouds and stars"), so the
/// pass draws the byte-chain colours directly — the documented deviation.
#[allow(clippy::too_many_arguments)]
fn draw_cloud_pass(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    field: &crate::cloud::CloudField,
    // `Main.cs:58432-58438`: the capture scales every cloud position by
    // `vector7 = (screenWidth, screenHeight) / (num6, num7)` for the head
    // (restored at `:58475`); the live frame passes `Vec2::ONE`.
    cloud_scale: Vec2,
    lookups: &assets::Lookups,
    sky: [f32; 3],
    pass: u8,
    // Receives the scaled `cloud.position.Y` (`Main.cs:61333`/`:61353`/`:61377`).
    cy_of: impl Fn(f32) -> f32,
    atmo: f32,
    global_cloud_alpha: f32,
) {
    for c in field.slots.iter() {
        if !c.active || !crate::cloud::cloud_in_bucket(c.scale, pass) {
            continue;
        }
        let Some(tex) = lookups.clouds.get(c.kind.max(0) as usize).and_then(|t| *t) else {
            continue;
        };
        let pos = c.position * cloud_scale;
        let cy = cy_of(pos.y);
        let color = draw_cloud_color(sky, c.scale, c.alpha, pass, atmo, global_cloud_alpha);
        if color[3] <= 0.0 {
            continue;
        }
        // `DrawData(…, position = (X, cY) + asset.Size()/2, origin =
        // asset.Size()/2, scale, spriteDir)` (`NextHorizonRenderer.cs:246-257`):
        // the UNSCALED half-size offset cancels the origin, so the sprite's
        // top-left lands at `(X, cY)` and its centre is the UNSCALED half-size
        // point regardless of `scale`.
        // C# cloud sprite sizes AND the centre are logical px; `push_screen_rot`
        // divides the size by `zoom` and takes `pos` in the framebuffer class
        // (it backs the half-size off in those units), so both are lifted here.
        let w = tex.w * c.scale * zoom;
        let h = tex.h * c.scale * zoom;
        let uv = if c.flip {
            [tex.uv[2], tex.uv[1], tex.uv[0], tex.uv[3]]
        } else {
            tex.uv
        };
        push_screen_rot(
            r,
            camera,
            zoom,
            screen,
            [
                (pos.x + tex.w * 0.5) * zoom,
                (cy + tex.h * 0.5) * zoom,
            ],
            [w, h],
            uv,
            color,
            c.rotation,
        );
    }
}

/// W4-g70: the far-alpha slot of forest set `n` — `UpdateBGVisibility_BackLayer`
/// maps styles 10/11/12 to their own slots (`Main.cs:64145-64209`), set 1 to 0.
fn forest_far_slot(n: usize) -> usize {
    match n {
        0 => 0,
        1 => 10,
        2 => 11,
        _ => 12,
    }
}

/// W4-g70: resolve one live hill id (`forest_hills[n][row]`) to its sheet:
/// the `setBG`-time pair first, then the animated families' packed sheets.
/// `-1` (a style's skipped layer) draws nothing.
fn forest_hill_tex(
    sky: &SkyAssets,
    n: usize,
    row: usize,
    hills: &[[i32; 2]; 4],
) -> Option<BgTex> {
    let id = hills[n][row];
    if id < 0 {
        return None;
    }
    sky.forest_mnt_anim.get(&id).copied().or_else(|| sky.forest_mnt[n][row])
}

/// `DrawSurfaceBG_DrawChangeOverlay` (`Main.cs:62780-62789`): a full-screen
/// `MagicPixel` quad at `Color.Black * flashPower` — the style-change flash.
/// The tint is the byte-quantised `Color * float` (`(byte)(255 * power)`), and
/// `Color.Transparent` (a zero ALPHA byte, i.e. `power < 1/255`) skips the draw.
fn draw_change_overlay(r: &mut SpriteRenderer, camera: Vec2, zoom: f32, screen: Vec2, power: f32) {
    let alpha = (255.0 * power) as i32 as u8;
    if alpha == 0 {
        return;
    }
    let white = r.white_uv();
    super::bg::push_screen(
        r,
        camera,
        zoom,
        screen,
        [0.0, 0.0],
        [screen.x, screen.y],
        white,
        [0.0, 0.0, 0.0, alpha as f32 / 255.0],
    );
}

/// `Main.cs:61141-61153`: `(holy - HallowTileThreshold) /
/// (HallowTileMax - HallowTileThreshold)`, capped at 0.5 (and floored at 0).
fn hallow_holy_tint_n18(holy_tile_count: i32) -> f32 {
    let n = (holy_tile_count as f32 - tr_core::scene::thresholds::HALLOW_TILE as f32)
        / (tr_core::scene::thresholds::HALLOW_TILE_MAX as f32
            - tr_core::scene::thresholds::HALLOW_TILE as f32);
    n.clamp(0.0, 0.5)
}

/// `Main.DrawSurfaceBG`'s hallow "holy tiles" pair (`Main.cs:61119-61163`):
/// while `SceneMetrics.HolyTileCount > 0 && Main.BackgroundEnabled`, two
/// distant sheets (`Background_18` tiled, `Background_19` offset +1900,+100 at
/// 0.9× scale) draw with the holy-count tint `num18` (threshold 125, max 600,
/// capped at 0.5; alpha also ×0.8). The C# walks `this.bgLoops` (last set by
/// `DrawSurfaceBG_BackMountainsStep1`), so the caller passes the same count.
#[allow(clippy::too_many_arguments)]
fn draw_hallow_holy_pair(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    magic: f32,
    sc_adj: f32,
    mountain_hack: f32,
    view_top: f32,
    world_surface_px: f32,
    bg_loops: i32,
    tint: [f32; 3],
    metrics: &tr_core::scene::SceneMetrics,
    game_menu: bool,
) {
    if view_top >= world_surface_px + TILE_PX {
        return; // `:61154`
    }
    let Some(far) = sky.hallow_holy_far else {
        return;
    };
    // `:61121-61132`: num11 0.17 (double), num12 = 1.1 * num4 (num4 = 2), num14
    // 900 (1100 when `hallowBG == 3`), num16 = (int)((double)(2100f * num12) * 1.05),
    // num17 = (int)(0.0 - Math.IEEERemainder((double)screenPosition.X * num11, num16)
    // - (double)(num16 / 2)) — the multiply and remainder run in f64.
    let num11 = 0.17f64;
    let num12 = 1.1f32 * 2.0;
    let num14 = if world.surface_bg_style(4) == 3 { 1100.0 } else { 900.0 };
    let mut num15 = magic * 1400.0 + num14 + sc_adj + mountain_hack;
    let num16 = ((2100.0f32 * num12) as f64 * 1.05) as i32;
    let screen_left = camera.x - screen.x * 0.5 / zoom;
    let mut num17 = (0.0
        - ieee_remainder_f64(screen_left as f64 * num11, num16 as f64)
        - (num16 / 2) as f64) as i32 as f32;
    // `:61134-61138`: `if (gameMenu) { num15 = 230 + pushBGTopHack; num17 -= 500; }`
    // — the front end pins the pair's top and shifts its phase half a stride.
    if game_menu {
        num15 = 230.0 + mountain_hack;
        num17 -= 500.0;
    }
    // `:61141-61153`: (holy - threshold)/(max - threshold), clamped 0..0.5;
    // each RGB channel is the base byte times num18, the alpha additionally
    // ×0.8 (the base alpha is 255).
    let num18 = hallow_holy_tint_n18(metrics.holy_tile_count);
    let base = [
        (tint[0] * 255.0) as i32 as u8,
        (tint[1] * 255.0) as i32 as u8,
        (tint[2] * 255.0) as i32 as u8,
    ];
    let color = to_tint([
        (base[0] as f32 * num18) as i32 as u8,
        (base[1] as f32 * num18) as i32 as u8,
        (base[2] as f32 * num18) as i32 as u8,
        (255.0 * num18 * 0.8) as i32 as u8,
    ]);
    if color[3] <= 0.0 {
        return;
    }
    // `:61158-61161`: 18 tiled, 19 offset (+1900, +100) at `num12 * 0.9`.
    // `num15`/`num16`/`num17` are C# logical px; `push_screen` divides by
    // `zoom`, so the tiling stride/offsets and sprite sizes are lifted to the
    // framebuffer class here (B2).
    for k in 0..bg_loops {
        let x = num17 + num16 as f32 * k as f32;
        push_screen(
            r,
            camera,
            zoom,
            screen,
            [x * zoom, num15 * zoom],
            [far.w * num12 * zoom, far.h * num12 * zoom],
            far.uv,
            color,
        );
        if let Some(near) = sky.hallow_holy_near {
            push_screen(
                r,
                camera,
                zoom,
                screen,
                [(x + 1900.0) * zoom, (num15 + 100.0) * zoom],
                [
                    near.w * num12 * 0.9 * zoom,
                    near.h * num12 * 0.9 * zoom,
                ],
                near.uv,
                color,
            );
        }
    }
}

/// `Main.bgTopY` for the sky/sun/moon plane (`Main.cs:63745-63749`):
/// `(-screenPosition.Y) / (worldSurface*16 - 600) * 200`, forced to 0 when
/// `Main.gameMenu || netMode == 2` (front end or listen-server host). B09;
/// A06-0040: `game_menu` stays the bare `Main.gameMenu` (it also drives the
/// front-end layout and the `:64624`/`:64648` checks), while `server_host`
/// carries only the `netMode == 2` term into the `bgTopY` pin.
pub(crate) fn sky_plane_top_y(
    view_top: f32,
    world_surface: f64,
    game_menu: bool,
    server_host: bool,
) -> i32 {
    if game_menu || server_host {
        0
    } else {
        tr_core::sky::sky_bg_top_y(view_top, world_surface)
    }
}

/// `new Rectangle(0, width * moonPhase, width, width)` (`Main.cs:64681-64693`):
/// the phase row inside a horizontally-stacked moon sheet, returned as the UV
/// rect. Extracted so the `a17-sky-09-3` witness exercises the production maths.
pub(crate) fn moon_phase_row_uv(m: &BgTex, moon_phase: i32) -> [f32; 4] {
    let phase = moon_phase.min(7) as f32;
    let dv = (m.uv[3] - m.uv[1]) / 8.0;
    let v0 = m.uv[1] + dv * phase;
    [m.uv[0], v0, m.uv[2], v0 + dv]
}

/// Cancels the frame's extra `GameZoomTarget` in the back-range projection for
/// one sprite laid out for the background pass.
///
/// C# draws the sky/background under `BackgroundViewMatrix`, whose zoom is
/// `ForcedMinimumZoom` only (`Main.cs:63703`); `GameViewMatrix.Zoom` is the
/// one that multiplies `Clamp(GameZoomTarget, 1, 2)` (`Main.cs:63704`). The
/// port's fused frame renders the `back` range with the world projection
/// `world_zoom = bg_zoom * GameZoomTarget` (`draw.rs`'s `world_zoom`;
/// `sprite.wgsl:118`), while every sky/bg producer lays its sprites out for
/// `bg_zoom` (device = logical * `bg_zoom`). Scaling this sprite's world rect
/// about the view centre by `1 / game_zoom` makes the shader's
/// `(w - cam) * world_zoom` evaluate to `(w - cam) * bg_zoom`:
/// `((pos - cam)/g + R*(c*size/g)) * bg_zoom * g = (pos + R*(c*size) - cam) * bg_zoom`.
fn compensate_back_projection(
    pos: [f32; 2],
    size: [f32; 2],
    camera: Vec2,
    game_zoom: f32,
) -> ([f32; 2], [f32; 2]) {
    let inv = 1.0 / game_zoom;
    (
        [
            camera.x + (pos[0] - camera.x) * inv,
            camera.y + (pos[1] - camera.y) * inv,
        ],
        [size[0] * inv, size[1] * inv],
    )
}

/// `DrawSunAndMoon` (`Main.cs:64562-64743`): the body is computed in the
/// background pass' LOGICAL px (`SceneArea.totalWidth/totalHeight = screen /
/// bg_zoom`, `Main.cs:63750-63754`; `PlayerInput.SetZoom_Background`,
/// `PlayerInput.cs:2542-2545`, `:2585-2586`) and the background matrix scales
/// it to device px by `bg_zoom` (`Main.cs:63703`). Returns the body with
/// `x`/`y` already multiplied by `zoom`, matching the device-px coordinates
/// the back-range push helpers take.
fn celestial_body_device(
    time: f64,
    period: f64,
    bg_top_y: i32,
    tex_w: f32,
    screen: Vec2,
    zoom: f32,
    // `Main.sunModY`/`Main.moonModY` (`Main.cs:64659`/`:64678`): added to the
    // body's logical Y before the background matrix scales it to device px.
    mod_y: f32,
) -> tr_core::sky::CelestialBody {
    // `Main.cs:63754` `SceneArea.totalWidth = Main.screenWidth`, which
    // `PlayerInput.SetZoom_Scaled` (`PlayerInput.cs:2585`) already truncated
    // to `(int)(screen * (1 / RenderZoom))` — use the same `logical_screen`.
    let mut body = tr_core::sky::celestial_body(
        time,
        period,
        bg_top_y,
        tex_w,
        logical_screen(screen, zoom).x,
    );
    body.x *= zoom;
    body.y = (body.y + mod_y) * zoom;
    body
}

/// `DrawStar`'s design-space position (`Main.cs:64828-64853`): the star maps
/// onto the background pass' LOGICAL `SceneArea.totalWidth/totalHeight`, the
/// wrap runs on those logical sizes, and the background matrix scales the
/// result to the device px `push_screen_rot` expects (`BackgroundViewMatrix`,
/// `Main.cs:63703`, `:63738-63739`). `star_top` is the logical
/// `sceneArea.bgTopY` (`:64829-64834`), unscaled until the same `zoom`.
fn star_screen_pos(
    pos: [f32; 2],
    star_top: f32,
    logical: Vec2,
    zoom: f32,
    falling: bool,
) -> [f32; 2] {
    let mut x = pos[0] / 1920.0 * logical.x;
    let mut y = pos[1] / 1200.0 * logical.y + star_top;
    if !falling {
        if x < 0.0 {
            x += logical.x;
        }
        if x > logical.x {
            x -= logical.x;
        }
        if y < 0.0 {
            y += logical.y;
        }
        if y > logical.y {
            y -= logical.y;
        }
    }
    [x * zoom, y * zoom]
}

/// `DrawStar`'s falling trail (`Main.cs:64867`, `:64872`):
/// `theStar.fallSpeed * j * 0.4f` is a LOGICAL offset under the background
/// matrix, so the device px it moves `star_screen_pos` by is `* zoom`.
fn star_trail_offset(fall_speed: [f32; 2], j: f32, zoom: f32) -> [f32; 2] {
    [
        fall_speed[0] * j * 0.4 * zoom,
        fall_speed[1] * j * 0.4 * zoom,
    ]
}

/// `Main.ShouldDrawSurfaceBackground` (`Main.cs:61306-61318`):
/// `(!remixWorld || (gameMenu && !WorldGen.remixWorldGen)) &&
/// (!WorldGen.remixWorldGen || !WorldGen.drunkWorldGen)`, then false while
/// the fullscreen map is open. A07-0225: `remix_world_gen`/`drunk_world_gen`
/// are the generation-only `WorldGen` statics (the running `WorldLoad` job's
/// REMIX/DRUNK bits, `app::generation_seed_flags`; false outside it).
/// `WorldGen.Reset` sets `Main.remixWorld = remixWorldGen`
/// (`WorldGen.cs:11147`), so the sentinel menu world takes the remix arm while
/// a remix generation runs; outside generation the predicate reduces to
/// `(!remix || game_menu) && !map_fullscreen` (a remix world's front end still
/// draws its surface background).
pub(crate) fn should_draw_surface_background(
    remix: bool,
    game_menu: bool,
    map_fullscreen: bool,
    remix_world_gen: bool,
    drunk_world_gen: bool,
) -> bool {
    let remix_world = remix || remix_world_gen;
    (!remix_world || (game_menu && !remix_world_gen))
        && (!remix_world_gen || !drunk_world_gen)
        && !map_fullscreen
}

/// The star-game hit branch's state (`Main.cs:64874-64886`): `Main.mouseX/Y`
/// under `PlayerInput.SetZoom_Background()` (`Main.cs:63736`) — the logical
/// `sceneArea` frame `vector2` lives in — `Main.starGame` (A07-0105: the
/// port's generation-only Everything/ZENITH signal, `app::star_game_active`),
/// `Main.starsHit`, and the handles the two `PlaySound`s
/// need (`Main.rand` stream + audio). `None` on the capture path (the capture
/// never owns the live RNG/audio and never plays the star game).
pub(crate) struct StarHitCtx<'a> {
    pub mouse: [f32; 2],
    pub star_game: bool,
    pub stars_hit: &'a mut i32,
    pub audio: &'a mut crate::audio::Audio,
    pub rng: &'a mut tr_core::unified_random::UnifiedRandom,
}

/// One falling star's star-game hit (`Main.cs:64874-64886`): the 70 px
/// `Vector2.Distance(mouse, starPos) < 70f` gate on the logical `sceneArea`
/// frame, then the reflect (`star_hit_reflect`). Returns the reflected
/// `fallSpeed` when the star is hit.
fn star_game_hit(
    star_pos: [f32; 2],
    mouse: [f32; 2],
    fall_speed_y: f32,
    star_game: bool,
) -> Option<[f32; 2]> {
    let dx = mouse[0] - star_pos[0];
    let dy = mouse[1] - star_pos[1];
    let within_70 = (dx * dx + dy * dy).sqrt() < 70.0;
    crate::main_sounds_batch3::star_hit_reflect(star_pos, mouse, fall_speed_y, within_70, star_game)
}

/// `Main.DrawStarsInBackground` (`Main.cs:64745-64773`) + `DrawStar`
/// (`:64775-64889`) — the shared star field for the live sky pass
/// (`draw_sky`, natural pass only) and `Main.DrawCapture`'s
/// `captureBackground` head (`Main.cs:58439-58442` natural, `:58514-58533`
/// artificial). `scene_logical` is the `SceneArea` `(totalWidth, totalHeight)`,
/// `bg_top_y` its `bgTopY`, and each sprite lands at
/// `fb = origin + scale * logical` (live: `origin = 0`, `scale = zoom`; the
/// capture: the re-framed `spriteBatchBeginner` transform, `Main.cs:58384-58421`).
/// `artificial` selects the shimmer pass's `color *= shimmerAlpha` dim
/// (`:64819-64822`) instead of the natural `color *= 1 - shimmerAlpha`
/// (`:64825`). The `shimmerAlpha != 1f` gate is the CALLER's (`:62086`,
/// `:58439`): the artificial pass runs at `shimmerAlpha == 1f`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_stars_in_background(
    r: &mut SpriteRenderer,
    camera: Vec2,
    screen: Vec2,
    // The matching `render_back` view zoom/screen: the push helpers map
    // `pos` straight to framebuffer px only when the two agree.
    push_zoom: f32,
    scale: f32,
    origin: Vec2,
    world: &World,
    stars: &mut [crate::star_field::Star],
    star_assets: &[Option<BgTex>],
    sky_color: [f32; 3],
    shimmer_alpha: f32,
    graveyard: f32,
    cloud_alpha: f32,
    atmo: f32,
    map_fullscreen: bool,
    scene_logical: Vec2,
    bg_top_y: f32,
    artificial: bool,
    mut hit: Option<StarHitCtx<'_>>,
) {
    if map_fullscreen {
        return;
    }
    // `:64751-64760`: the graveyard opacity (and it kills the field at
    // intensity >= 1/1.4).
    let remix_stars = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    let mut star_opacity = 1.0f32;
    if graveyard > 0.0 {
        let n2 = 1.0 - graveyard * 1.4;
        if n2 <= 0.0 {
            return;
        }
        star_opacity *= n2;
    }
    // `:64761-64765`: the shimmer dims the sky colour the brightness reads
    // — XNA's byte multiply (`(byte)(c * 255 * (1 - shimmerAlpha))`).
    let star_sky = if shimmer_alpha > 0.0 {
        sky_color.map(|c| ((c * 255.0) * (1.0 - shimmer_alpha)) as u8)
    } else {
        sky_color.map(|c| (c * 255.0) as u8)
    };
    let sky_r = star_sky[0] as i32;
    // `:64766`: visibility is driven by the sky colour alone —
    // `255 * (1 - cloudAlpha * atmo) - skyR - 25 <= 0` hides the field —
    // the remix world always draws (first arm).
    if !(remix_stars || 255.0 * (1.0 - cloud_alpha * atmo) - sky_r as f32 - 25.0 > 0.0) {
        return;
    }
    // `:64829-64833`: the tiny-surface worlds pin bgTopY to 0.
    let star_top = if world.world_surface <= 30.0 { 0.0 } else { bg_top_y };
    for (i, s) in stars.iter_mut().enumerate() {
        if s.hidden {
            continue;
        }
        let Some(st) = star_assets.get(s.tex).and_then(|t| *t) else {
            continue;
        };
        // `DrawStar`'s greyscale brightness (`Main.cs:64784-64796`):
        // `(255 - skyChannel - 100) * twinkle * (1 - fadeIn)` per
        // channel, averaged, ×1.4, capped at 255.
        let num2 = 1.0 - s.fade_in;
        let ch = |c: u8| ((255 - c as i32 - 100) as f32 * s.twinkle * num2) as i32;
        let n3 = ch(star_sky[0]);
        let n4 = ch(star_sky[1]);
        let n3 = (n3 + ch(star_sky[2]) + n4) / 3;
        if n3 <= 0 {
            continue;
        }
        let v = ((n3 as f64 * 1.4) as i32).min(255) as u8;
        // `:64802`: `color *= starOpacity` — XNA's byte multiply over the
        // `default` Color (R/G/B assigned, alpha stays 0: `:64782`, `:64799-64802`).
        let vb = ((v as f32 * star_opacity) as i32) as u8;
        let mut color = [vb, vb, vb, 0];
        // `:64803-64827`: the shimmer recolour — one channel per index
        // class scales by twinkle² (the `1 - num*0` factor is a no-op),
        // lerped by the shimmer alpha; the artificial pass then scales by
        // `shimmerAlpha`, the natural pass by `1 - shimmerAlpha`.
        if shimmer_alpha > 0.0 {
            let mut value = color;
            let t2 = s.twinkle * s.twinkle;
            match i % 3 {
                0 => value[1] = (color[1] as f32 * t2) as u8,
                1 => value[2] = (color[2] as f32 * t2) as u8,
                _ => value[0] = (color[0] as f32 * t2) as u8,
            }
            color = std::array::from_fn(|c| {
                (color[c] as f32 + (value[c] as f32 - color[c] as f32) * shimmer_alpha) as u8
            });
            let dim = if artificial {
                shimmer_alpha
            } else {
                1.0 - shimmer_alpha
            };
            color = color.map(|c| (c as f32 * dim) as u8);
        }
        // `DrawStar` `:64828-64853`: the design-space position mapped onto
        // the LOGICAL `sceneArea` and shifted by its `bgTopY`; the wrap
        // applies only to NON-falling stars (`:64835`); the background
        // matrix then maps `logical -> origin + scale * logical`.
        let [lx, ly] = star_screen_pos(
            [s.x, s.y],
            star_top,
            scene_logical,
            1.0,
            s.falling,
        );
        let px = origin.x + lx * scale;
        let py = origin.y + ly * scale;
        let colorf = color.map(|c| c as f32 / 255.0);
        // `:64856-64872`: the falling trail — up to 29 ghosts behind
        // the head at `fallSpeed * j * 0.4`, scale and colour fading
        // by `1 - j/30`.
        if s.falling {
            // `Main.cs:64858`: `theStar.fadeIn = 0f;` — cleared only on a
            // drawn falling frame, AFTER the brightness was derived from the
            // residual `fadeIn` (`:64783`) and after the `num3 <= 0` early
            // out (`:64788`). A star that starts falling with `fadeIn == 1`
            // (fresh noon respawn) therefore stays invisible while falling.
            s.fade_in = 0.0;
            let n = s.fall_time.min(30);
            for j in 1..n {
                let jf = j as f32;
                let fade = 1.0 - jf / 30.0;
                let k = s.scale * fade;
                let ghost = color.map(|c| (c as f32 * fade) as u8);
                // `:64867`/`:64872`: `fallSpeed * j * 0.4f` is logical,
                // so the trail offset is lifted by `scale` to device px.
                let [ox, oy] = star_trail_offset([s.fall_speed_x, s.fall_speed_y], jf, scale);
                push_screen_rot(
                    r,
                    camera,
                    push_zoom,
                    screen,
                    [px - ox, py - oy],
                    [st.w * k * s.twinkle * scale, st.h * k * s.twinkle * scale],
                    st.uv,
                    ghost.map(|c| c as f32 / 255.0),
                    s.rotation,
                );
            }
            // `Main.cs:64874-64886`: the star-game hit — `fallSpeed.Y > 0`
            // and the pointer within 70 px of the LOGICAL `vector2` reflect
            // the fall speed, bump `starsHit`, then play the 38/37 pair on
            // `Main.rand` (two PlaySound calls, RNG order pinned by
            // `star_hit_sound_pair`).
            if let Some(h) = hit.as_mut() {
                if let Some(v) =
                    star_game_hit([lx, ly], h.mouse, s.fall_speed_y, h.star_game)
                {
                    *h.stars_hit += 1; // `:64876`
                    s.fall_speed_x = v[0]; // `:64877-64883`
                    s.fall_speed_y = v[1];
                    let _ = h.audio.play_star_hit_pair(h.rng); // `:64884-64885`
                }
            }
        }
        // `Main.cs:64888`: `tex.Size() * scale * twinkle`, rotated about
        // the centre. The decompile builds the colour from `default` and
        // assigns only R/G/B (`:64799-64802`), so alpha stays 0: under the
        // premultiplied `AlphaBlend` (One, OneMinusSrcAlpha) a zero-alpha
        // tint leaves the destination untouched and ADDS the tinted star
        // rgb, exactly like XNA's `BlendState.AlphaBlend`.
        let k = s.scale * s.twinkle;
        push_screen_rot(
            r,
            camera,
            push_zoom,
            screen,
            [px, py],
            // C# star size is logical px; the background matrix scales it by
            // `scale` to framebuffer px.
            [st.w * k * scale, st.h * k * scale],
            st.uv,
            colorf,
            s.rotation,
        );
    }
}

pub(crate) fn draw_sky(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    // `Main.GameZoomTarget` (`Clamp(1, 2)`) — `GameViewMatrix.Zoom /
    // BackgroundViewMatrix.Zoom`; the hell stack's `pushUp`
    // (`DrawUnderworldBackground`, `Main.cs:54123-54140`) reads it.
    game_zoom: f32,
    screen: Vec2,
    // A07-0155: `&mut` — `DrawSunAndMoon` decays `sunModY`/`moonModY`
    // (`Main.cs:64698-64699`) inside this pass under its own gates.
    world: &mut World,
    cloud_field: &crate::cloud::CloudField,
    sky: &SkyAssets,
    // W4-g70 lane 8: the LIVE star pool (`Star.cs`) — the per-tick twinkle/
    // rotation/fadeIn/falling state the draw reads; mutable because DrawStar
    // clears `fadeIn` on a drawn falling frame (`Main.cs:64858`).
    stars: &mut [crate::star_field::Star],
    surface_px: f32,
    is_day: bool,
    clock_time: f64,
    anim_time: f32,
    sky_uv: Option<[f32; 4]>,
    tint: [f32; 3],
    storm: f32,
    background_enabled: bool,
    // `Main.mapFullscreen` — `ShouldDrawSurfaceBackground` returns false while
    // the fullscreen map is open (`Main.cs:61313-61316`).
    map_fullscreen: bool,
    // `Main.caveParallax` (`Main.cs:53059`, `this.bgParallax = caveParallax`):
    // the "Parallax" slider's scroll factor for the underground backdrop.
    cave_parallax: f32,
    // `Main.bgAlphaFrontLayer` / `Main.bgAlphaFarBackLayer`: per-layer cross-fade
    // alphas; two biome layers blend while `Main.bgStyle` transitions.
    bg_alpha_front: &[f32; 16],
    bg_alpha_far: &[f32; 16],
    light: &LightMap,
    // `Lighting.NotRetro` (`Lighting.cs:63-73`) — the rock/magma 9-/4-slice gate (J5-11).
    not_retro: bool,
    // `Main.hellBlackBoxBottom` (`Main.cs:2463`), threaded to `DrawBackground` —
    // the underworld black box consumes the previous frame's hell floor line.
    hell_black_box_bottom: &mut f32,
    // `Main.shimmerAlpha` (`Main.cs:52800`/`:62086`): the SceneState ramp —
    // 1 skips the underground backdrop AND the natural star field; >0 dims
    // the stars by `1 - alpha` (the artificial pass is g69d's claim).
    shimmer_alpha: f32,
    // The ambient-sky creatures (`AmbientSky`): the live entities and the
    // lookups/context their sheets need. Drawn between the passes at the C#
    // `DrawToDepth` boundaries — see the `DRAW_TO_DEPTH` table below.
    ambience: &[crate::ambience::SkyEntity],
    lookups: &crate::assets::Lookups,
    // W4-f39: the SlimeSky (`SlimeSky : CustomSky`) — the event's own
    // falling-slime background, drawn at the same depth boundaries as the
    // ambient entities (the c39 balloon-band shape). `None` draws nothing.
    slime_sky: Option<&crate::slime_sky::SlimeSky>,
    // `Main.ColorOfTheSkies` (the rain-dimmed sky tint, `Main.cs:63209`) and
    // `Main.atmo` — the entity colour chain (`AmbientSky.cs:63`).
    sky_color: [f32; 3],
    atmo: f32,
    // `Main.GameUpdateCount` (`GetBackgroundCounter`, `Main.cs:62946`) — the
    // animated background sheets' frame counter.
    counter: u32,
    // `Main.mouseTextColor` (`Main.cs:1683`): the Mushroom glow's pulse.
    mouse_text_color: u8,
    // W4-c39 exec (research/114 §1e): the `PartySky` balloon field, drawn at
    // the same `SkyManager` depth boundaries as the ambience
    // (`PartySky.cs:171-245`). The f40 `lantern_sky` shape.
    event_skies: &crate::event_skies::EventSkies,
    // `Main.GraveyardVisualIntensity` (`Main.cs:1327`, the SceneState copy)
    // and `Main.shimmerAlpha` (`:917`) — the `DrawStarsInBackground` head
    // (`Main.cs:64751-64766`): the graveyard dims the star opacity (and
    // kills the field at intensity ≥ 1/1.4), the shimmer dims the star
    // colour. W4-g69 retire sweep (g69d-star-visual).
    graveyard_intensity: f32,
    // `Main.cloudAlpha` RAW (`Main.cs:64766`'s star gate reads
    // `cloudAlpha * atmo`, NOT the storm deck's cloudBGAlpha). W4-g69
    // retire sweep; g70's tip adds the SAME param for the celestial dims —
    // ONE param at the merge (same name, same semantics).
    cloud_alpha: f32,
    // W4-g70: `Main.treeMntBGSet1..4` as `DoUpdate_AnimateBackgrounds` left
    // them this update — the live hill ids of the four forest sets.
    forest_hills: &[[i32; 2]; 4],
    // `WorldGen.BackgroundsCache.GetFlashPower` for every style-change overlay
    // (`DrawSurfaceBG_DrawChangeOverlay(0..12)`, `Main.cs:61206-61272`).
    flash_power: [f32; 13],
    // W4-g70 lane 8: `SetBackColor`'s `out sunColor`/`out moonColor`
    // (`Main.cs:61971`), threaded to `DrawSunAndMoon` (`:62092`). The moon is
    // white outside a blood moon (`:63917-63920`).
    sun_color: [u8; 3],
    moon_color: [u8; 3],
    // `Main.cloudAlpha` (the raw event alpha, NOT `cloudBGAlpha`) — the
    // celestial dim terms (`Main.cs:64629`/`:64672`) and the star gate.
    // `Main.eclipse` (`Main.cs:1209`) — the Sun3 swap + the horizon kill.
    eclipse: bool,
    // `Main.SmoothedMushroomLightInfluence` (`Main.cs:1283`) — the sun's
    // num12 term and the horizon visibilities.
    mushroom_influence: f32,
    // `Main.player[Main.myPlayer].head` (`Player.cs`): the effective head
    // armour texture id — 12 (Sunglasses) swaps Sun2 in (`Main.cs:64650`).
    player_head_slot: i16,
    // `Main.GraveyardVisualIntensity` — the star-field opacity
    // (`Main.cs:64752-64760`) and the sky's graveyard dim.
    graveyard: f32,
    // `Main.SceneMetrics` + the underground style latch (W4-g72): threaded
    // to `draw_background`'s live style pick (`Main.cs:52823-52841`).
    metrics: &tr_core::scene::SceneMetrics,
    ug_back: &mut super::bg_styles::UgBackState,
    // `Main.shimmerAlpha` — the star dim/recolour (`Main.cs:64762-64765`,
    // `:64803-64827`).
    // W4-c40: the `SkyManager` "Sandstorm" sky (`SandstormSky.cs`) — drawn
    // at the `DrawRemainingDepth` flush slot (`Main.cs:61302`), the same
    // boundary the shallowest ambience entities use. `None` when the sky
    // is inactive (the manager only walks `_activeSkies`).
    sandstorm_sky: Option<&crate::render::sandstorm_sky::SandstormSky>,
    // `Sandstorm.Severity` — the tint quad's `min(1, Severity * 1.5)` term.
    sandstorm_severity: f32,
    // S1-G-13 consumers: skip the underground backdrop tail
    // (`DrawBackground`, `Main.cs:52798`) — the gated layer path renders it
    // into the backgroundTarget via the `RenderBackground` callback
    // (`Main.cs:55200-55218`) instead. The fused default passes `false`.
    skip_underground_background: bool,
    // W4-f40: the `LanternSky` background lantern field, drawn at the same
    // `SkyManager` depth boundaries as the ambience (`LanternSky.cs:154-240`).
    lantern_sky: &crate::render::lantern_sky::LanternSky,
    // `Main.GlobalTimeWrappedHourly` — the lantern glow's hourly bob.
    global_time: f32,
    // `Main.windSpeedCurrent` / `Main.dayRate`: the storm banks' `cloudBGX`
    // drift (`Main.cs:61056`/`:61091`). Threaded from the live wind state.
    wind_speed_current: f32,
    day_rate: i32,
    // `FocusHelper.AllowSkyMovement` (`FocusHelper.cs:11-25`): the cloud-bank
    // drift only advances while the window is selected and the game unpaused.
    allow_sky_movement: bool,
    // B09: `Main.gameMenu` (`Main.cs:62041-62044`, `:60971-60973`, `:61017-61020`): the
    // front-end layout (scAdj 0, the 180/0 pushBGTopHack pair, the fixed
    // forest/mountain tops) and `bgTopY = 0` for the sky plane.
    game_menu: bool,
    // A06-0040: `Main.netMode == 2` (the listen-server host, `NetRole::Host`).
    // Only the `Main.bgTopY` pin (`Main.cs:63746-63748`: `gameMenu || netMode == 2`)
    // reads it; every other `gameMenu` check in this pass stays the bare
    // `Main.gameMenu` (`:64624`, `:64648`, the horizon kill).
    server_host: bool,
    // `Lighting.GlobalBrightness` (`Lighting.cs:109-116`) — threaded to the
    // underground backdrop's brightness ramp (1.2, or 1.0 while blinded).
    global_brightness: f32,
    // `Main.cs:64874-64886` star-game hit context (`DrawStar`'s falling arm):
    // the background-zoomed mouse, `starGame`, `starsHit`, the audio handle
    // and the `Main.rand` stream. `None` when no live hit may fire.
    star_hit: Option<StarHitCtx<'_>>,
    // A07-0106 / `WorldGen.cs:11123`, `:11141`: `WorldGen.drunkWorldGen` —
    // the generation-only flag (the running `WorldLoad` job's DRUNK bit),
    // never the persisted `world.seeds` bit. Feeds the menu visibility kill
    // (`NextHorizonRenderer.cs:235-238`) and the SmileyMoon swap
    // (`Main.cs:64679`).
    drunk_world_gen: bool,
    // A07-0225 / `WorldGen.cs:11129`, `:11147`: `WorldGen.remixWorldGen` —
    // the generation-only flag (the running `WorldLoad` job's REMIX bit),
    // never the persisted `world.seeds` bit. Skips the day sun
    // (`Main.cs:64624`) and `ShouldDrawSurfaceBackground` (`:61309`) while a
    // remix world generates.
    remix_world_gen: bool,
) {
    // Back-range sprites pushed by this pass are compensated at the tail
    // (`compensate_back_projection`); remember where this pass starts.
    let back_start = r.back.len();
    // `Background_0` is the game's own 48x1400 sky sheet: deep blue at the top,
    // pale near the horizon. `Main.cs:63740-63743`, `:63762-63784` tiles the
    // strip at `(bgStartX + 48 * k, bgTopY)` — `bgLoops = screenWidth / 48 + 2`
    // copies — each at the sheet's own width and height `max(screenHeight,
    // sheetHeight)` clamped to the sheet bottom. It is NOT anchored to the
    // world-space surface line; the sheet slides with `bgTopY` (≈ -200 px at
    // the surface), so the blue upper half is on screen.
    let half = screen * 0.5 / zoom;
    let origin = camera - half;
    let white = r.white_uv();
    let width = screen.x / zoom;
    // `PlayerInput.SetZoom_Background`'s logical screen
    // (`Main.cs:63734-63736`, `PlayerInput.cs:2542-2545`, `:2579-2587`).
    let screen_logical = logical_screen(screen, zoom);

    // The vertical anchor of the sky/star/sun plane (`Main.cs:62040-62041`):
    // `bgTopY = (-screenPosition.Y) / (worldSurface*16 - 600) * 200`. It slides
    // the whole sky up as the camera descends. `Main.screenPosition` is the
    // *unzoomed* view top-left, so the surface background is laid out in that
    // space (`DrawSurfaceBG` uses `screenPosition` directly).
    let world_surface_px = (world.world_surface as f32 * TILE_PX).max(1.0);
    let view_top = camera.y - screen.y * 0.5 / zoom;
    let bg_top_y =
        sky_plane_top_y(view_top, world.world_surface, game_menu, server_host) as f32;
    // `Main.cs:62045-62051`: the gradient + horizon run only while the view is
    // at/above the surface (`screenPosition.Y < worldSurface*16 + 16`) and not
    // on the fullscreen map.
    let sky_pass = !map_fullscreen && view_top < world_surface_px + TILE_PX;

    if let Some(uv) = sky_uv {
        if sky_pass {
            // `Main.cs:63741-63768`, `:63779-63784`: the 48 px strip tiled in
            // LOGICAL px from the `bgStartX` phase (`bgParallax = 0.1`, the
            // double `IEEERemainder`, int half-stride), each copy
            // `val3.Width()` wide and `max(screenHeight, val3.Height())` tall
            // with the bottom clamped to the 1400 px sheet. The background
            // matrix scales the logical layout by `zoom` (`:63703`,
            // `:63738-63739`); `push_back_sprite` takes logical px.
            let (top_off, dest_h) = sky_sheet_dest(bg_top_y, screen_logical.y);
            let start_x = sky_sheet_bg_start_x(origin.x);
            for k in 0..sky_sheet_loops(screen_logical.x) {
                r.push_back_sprite(
                    [
                        origin.x + start_x + SKY_SHEET_W * k as f32,
                        origin.y + top_off,
                    ],
                    [SKY_SHEET_W, dest_h],
                    uv,
                    [tint[0], tint[1], tint[2], 1.0],
                );
            }
        }
    } else {
        r.push_back_sprite(
            [origin.x, origin.y],
            [width, screen.y / zoom],
            white,
            [tint[0], tint[1], tint[2], 1.0],
        );
    }
    // `NextHorizonRenderer.cs:74`: `DrawHorizon` returns early unless
    // `Main.ShouldDrawSurfaceBackground()` — the same remix/gameMenu/map gate
    // `draw_surface_layer` uses (the gradient itself is NOT gated on remix).
    if sky_pass
        && should_draw_surface_background(
            world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
            game_menu,
            false,
            remix_world_gen,
            drunk_world_gen,
        )
    {
        // `:62080`: `HorizonRenderer.DrawHorizon()` right after the sheet (it
        // draws its own sheets, so it does not depend on `Background_0`).
        draw_horizon(
            r,
            camera,
            zoom,
            screen,
            world,
            sky,
            view_top,
            tint,
            background_enabled,
            bg_alpha_front,
            clock_time,
            is_day,
            atmo,
            cloud_alpha,
            mushroom_influence,
            eclipse,
            game_menu,
            // A07-0106: `WorldGen.drunkWorldGen`, generation-only.
            drunk_world_gen,
        );
    }

    // Celestial bodies, stars and the parallax surface background. These are drawn
    // in screen space (compensated for zoom) like `DrawSunAndMoon`/`DrawSurfaceBG`.

    // `DrawStarsInBackground` (`Main.cs:64745-64772`) + `DrawStar`
    // (`:64775-64889`), W4-g70 lane 8: the LIVE pool (`crate::star_field`)
    // with the graveyard opacity, the shimmer dim, the fadeIn fade and the
    // falling-star trail. `Main.cs:62086`: the natural pass skips at
    // `shimmerAlpha == 1`.
    if shimmer_alpha != 1.0 {
        draw_stars_in_background(
            r,
            camera,
            screen,
            zoom,
            zoom,
            Vec2::ZERO,
            world,
            stars,
            &sky.stars,
            sky_color,
            shimmer_alpha,
            graveyard,
            cloud_alpha,
            atmo,
            map_fullscreen,
            screen_logical,
            bg_top_y,
            false,
            star_hit,
        );
    }

    // `DrawSunAndMoon` (`Main.cs:64562-64743`): the sun and the moon ride the
    // same arc, anchored to `Main.bgTopY` (`Main.cs:62040`) and drawn only
    // while the camera is near the surface (`Main.cs:62090`). The original
    // computes both bodies every frame but draws only the one matching
    // `Main.dayTime`. W4-g70 lane 8: the event bodies (eclipse Sun3, the
    // Sunglasses Sun2 + Extra_280 overlay, the Smiley/Pumpkin/Snow moons),
    // the byte-exact colour chain and the `DrawSun` flare quads.
    if !map_fullscreen && view_top / TILE_PX < world.world_surface as f32 + 2.0 {
        let bg_top_y = sky_plane_top_y(view_top, world.world_surface, game_menu, server_host);
        let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
        // A07-0106 / `Main.cs:64679`, `NextHorizonRenderer.cs:235-238`:
        // `WorldGen.drunkWorldGen` is generation-only (`WorldGen.cs:11123`,
        // `:11141`); the persisted DRUNK bit must not drive the SmileyMoon or
        // the menu visibility kill.
        let drunk = drunk_world_gen;
        // A07-0225 / `:64624-64627`: `if ((remixWorld && !gameMenu) ||
        // WorldGen.remixWorldGen) return;` — a remix world's FRONT END still
        // runs the day-sun branch, but a RUNNING remix generation skips it.
        if is_day && !((remix && !game_menu) || remix_world_gen) {
            if let Some(sun_tex) = sky.sun {
                let mut body = celestial_body_device(
                    clock_time,
                    tr_core::sky::DAY_LENGTH,
                    bg_top_y,
                    sun_tex.w,
                    screen,
                    zoom,
                    world.sun_mod_y as f32,
                );
                // `num5 *= 1.1f` in the day branch (`Main.cs:64628`).
                body.scale *= 1.1;
                // `num12 = 1f - tempMushroomInfluence - cloudAlpha * 1.5f *
                // atmo`, floored at 0 (`:64629-64634`).
                let num12 = (1.0 - mushroom_influence - cloud_alpha * 1.5 * atmo).max(0.0);
                let byte = |v: f32| (v as i32) as u8;
                // `:64635-64636`: the two colour passes. `color`'s R is the
                // flat 255*num12; `color2` rides sunColor with alpha = B.
                let mut color = [
                    byte(255.0 * num12),
                    byte(sun_color[1] as f32 * num12),
                    byte(sun_color[2] as f32 * num12),
                    byte(255.0 * num12),
                ];
                let mut color2 = [
                    byte(sun_color[0] as f32 * num12),
                    byte(sun_color[1] as f32 * num12),
                    byte(sun_color[2] as f32 * num12),
                    byte(sun_color[2] as f32 * num12),
                ];
                // `:64637-64653`: the plain sun is white; the eclipse swaps
                // Sun3 in, the Sunglasses head (head == 12) swaps Sun2 +
                // the Extra_280 overlay. `flag` (either swap) drops the
                // second pass's alpha to (B-60)*num12 (`:64654-64657`).
                let mut tex = sun_tex;
                let mut flag = false;
                let mut sunglasses = false;
                if eclipse {
                    if let Some(t) = sky.sun_eclipse {
                        tex = t;
                    }
                    flag = true;
                } else {
                    color = [255, 255, 255, 255];
                    // `:64648`: `else if (!gameMenu && player[myPlayer].head == 12)`
                    // — the Sunglasses swap never fires on the front end.
                    if !game_menu && player_head_slot == 12 {
                        if let Some(t) = sky.sun_sunglasses {
                            tex = t;
                        }
                        sunglasses = true;
                        flag = true;
                    }
                }
                if flag {
                    color2[3] = byte((sun_color[2] as f32 - 60.0) * num12);
                }
                // `DrawSunAndMoon`'s `vector` (`Main.cs:64659`) is logical px
                // (`sceneArea` = the background pass' `screenWidth/Height`,
                // `screen / bg_zoom`, `:63750-63754`) and the background matrix
                // scales it by `bg_zoom` (`:63703`); `celestial_body_device`
                // already returns `body.x`/`body.y` in those device px, and the
                // logical sprite size is `tex.w * body.scale` (logical) times
                // `zoom` (device).
                let size = [tex.w * body.scale * zoom, tex.h * body.scale * zoom];
                let to_f = |c: [u8; 4]| c.map(|v| v as f32 / 255.0);
                push_screen_rot(
                    r, camera, zoom, screen,
                    [body.x, body.y], size, tex.uv, to_f(color), body.rotation,
                );
                push_screen_rot(
                    r, camera, zoom, screen,
                    [body.x, body.y], size, tex.uv, to_f(color2), body.rotation,
                );
                // `HorizonRenderer.DrawSun` (`Main.cs:64662`,
                // `NextHorizonRenderer.cs:171-184`): five flare quads at the
                // sun position — flare1 ×3/×2 at the sunset strength, flare2
                // ×2/×1.5/×1 at the sunrise strength, all scaled by the
                // celestial power. The colour is (255,255,255,0) × strength:
                // under the premultiplied One/OneMinusSrcAlpha blend the
                // alpha-0 tint leaves the destination alpha untouched while
                // the tinted texture rgb ADDS — an additive glow, exactly
                // what the port's shader does with the same factors
                // (sprite.wgsl's documented convention).
                let (mut sunset, mut sunrise) = horizon_visibilities(
                    clock_time, true, atmo, cloud_alpha, mushroom_influence, eclipse,
                );
                menu_visibility_kill(&mut sunset, &mut sunrise, game_menu, drunk);
                let celestial = celestial_effect_power(clock_time, true);
                sunset *= celestial;
                sunrise *= celestial;
                // `NextHorizonRenderer.cs:177-183`: `Color color = new
                // Color(255,255,255,0)` then `color * sunsetVisibility * 0.75f`
                // etc. XNA's `Color * float` truncates each channel to a byte
                // after EVERY multiply, so the tint is
                // `byte(byte(255 * vis) * k) / 255` (and the sunrise quads
                // `byte(byte(byte(255 * vis) * k) * 0.5) / 255`).
                let flare_tint = |vis: f32, k: f32| {
                    to_tint(mul_byte(mul_byte([255, 255, 255, 0], vis), k))
                };
                if let Some(f1) = sky.sunflare1 {
                    for (scale, k) in [(3.0f32, 0.75f32), (2.0, 0.35)] {
                        push_screen_rot(
                            r, camera, zoom, screen,
                            [body.x, body.y],
                            [f1.w * scale * zoom, f1.h * scale * zoom],
                            f1.uv,
                            flare_tint(sunset, k),
                            0.0,
                        );
                    }
                }
                if let Some(f2) = sky.sunflare2 {
                    for (scale, k) in [(2.0f32, 0.7f32), (1.5, 0.3), (1.0, 0.2)] {
                        let tint = to_tint(mul_byte(
                            mul_byte(mul_byte([255, 255, 255, 0], sunrise), k),
                            0.5,
                        ));
                        push_screen_rot(
                            r, camera, zoom, screen,
                            [body.x, body.y],
                            [f2.w * scale * zoom, f2.h * scale * zoom],
                            f2.uv,
                            tint,
                            0.0,
                        );
                    }
                }
                // `:64663-64668`: the sunglasses overlay at alpha 100.
                if sunglasses {
                    if let Some(ov) = sky.sunglasses_overlay {
                        push_screen_rot(
                            r, camera, zoom, screen,
                            [body.x, body.y], size, ov.uv,
                            [
                                color[0] as f32 / 255.0,
                                color[1] as f32 / 255.0,
                                color[2] as f32 / 255.0,
                                100.0 / 255.0,
                            ],
                            body.rotation,
                        );
                    }
                }
            }
        }
        if !is_day {
            // `num13 = 1f - cloudAlpha * 1.5f * atmo` (`:64672-64676`);
            // `moonColor *= num13` is XNA's byte multiply (`:64677`). The
            // moon colour is white outside a blood moon (`SetBackColor`'s
            // `:63917-63920` reset, threaded in as `moon_color`).
            let num13 = (1.0 - cloud_alpha * 1.5 * atmo).max(0.0);
            let mc = moon_color.map(|c| ((c as f32 * num13) as i32) as u8);
            // `moonColor *= num13` scales the ALPHA too (XNA's Color*float
            // multiplies all four channels; the input alpha is 255).
            let mc4 = [
                mc[0] as f32 / 255.0,
                mc[1] as f32 / 255.0,
                mc[2] as f32 / 255.0,
                ((255.0 * num13) as i32) as f32 / 255.0,
            ];
            // The body geometry always uses `Moon[moonType]`'s width
            // (`num6`, `:64576`) - the event sheets share the 50 px row.
            let moon_w = sky.moon[world.moon_type.min(8) as usize].map_or(50.0, |m| m.w);
            // Logical `sceneArea.totalWidth = screen.x / zoom` and logical
            // `bgTopY` (`Main.cs:64571-64590`, `:64678`), device-scaled by
            // `celestial_body_device` (`BackgroundViewMatrix.Zoom`, `:63703`).
            let body = celestial_body_device(
                clock_time,
                tr_core::sky::NIGHT_LENGTH,
                bg_top_y,
                moon_w,
                screen,
                zoom,
                world.moon_mod_y as f32,
            );
            // `new Rectangle(0, width * moonPhase, width, width)`: one phase
            // row (`:64681-64693`). The Smiley is a single whole frame at
            // rotation `num9/2 + π` (`:64679-64682`).
            let phase_row = |m: BgTex| moon_phase_row_uv(&m, world.moon_phase);
            let size = [moon_w * body.scale * zoom, moon_w * body.scale * zoom];
            if drunk {
                if let Some(m) = sky.moon_smiley {
                    push_screen_rot(
                        r, camera, zoom, screen,
                        [body.x, body.y],
                        [m.w * body.scale * zoom, m.h * body.scale * zoom],
                        m.uv,
                        mc4,
                        body.rotation / 2.0 + std::f32::consts::PI,
                    );
                }
            } else if world.pumpkin_moon {
                if let Some(m) = sky.moon_pumpkin {
                    push_screen_rot(
                        r, camera, zoom, screen,
                        [body.x, body.y], size, phase_row(m), mc4, body.rotation,
                    );
                }
            } else if world.snow_moon {
                if let Some(m) = sky.moon_snow {
                    push_screen_rot(
                        r, camera, zoom, screen,
                        [body.x, body.y], size, phase_row(m), mc4, body.rotation,
                    );
                }
            } else if let Some(m) = sky.moon[world.moon_type.min(8) as usize] {
                push_screen_rot(
                    r, camera, zoom, screen,
                    [body.x, body.y], size, phase_row(m), mc4, body.rotation,
                );
            }
        }
        // A07-0155 / `Main.cs:64698-64699`: `DrawSunAndMoon` decays both drag
        // offsets (* 0.999) after the body/hit-rect reads, and only after its
        // remix-day early return (`:64624-64627`). The enclosing gate is the
        // C# call site (`:63756` !mapFullscreen, `:63795` view top above
        // `worldSurface + 2`), so a map frame, a deep-underground view or a
        // daytime remix world in-game leaves the offsets untouched. A07-0225:
        // the `remixWorldGen` early return (`:64624`) also skips the decay.
        if !(is_day && ((remix && !game_menu) || remix_world_gen)) {
            world.sun_mod_y = tr_core::sky::celestial_mod_y_decay(world.sun_mod_y);
            world.moon_mod_y = tr_core::sky::celestial_mod_y_decay(world.moon_mod_y);
        }
    }

    // `DrawSurfaceBG_BackMountainsStep1/2` + the front biome chains —
    // extracted so the capture's background pass renders the SAME chains
    // at the chunk camera with the capture-only bg-alpha arrays
    // (`Main.DrawCapture`'s `UpdateBGVisibility_*` override,
    // `Main.cs:56675-56680`; S1-G-13 consumers). The `SkyManager` depth
    // tracker threads through the call so the `DrawRemainingDepth` flush
    // below sees the last boundary the chains emitted.
    let mut amb_last = f32::INFINITY;
    let amb_ctx = crate::ambience::SkyDrawCtx {
        camera,
        zoom,
        screen,
        color_of_the_skies: sky_color,
        atmo,
        bg_alpha_front,
        background_enabled,
        world_surface: world.world_surface,
        ocean_line: std::cell::Cell::new((0.0, 0.0)),
    };
    draw_surface_bg(
        r,
        camera,
        zoom,
        screen,
        world,
        sky,
        cloud_field,
        surface_px,
        sky_color,
        atmo,
        map_fullscreen,
        slime_sky,
        event_skies,
        forest_hills,
        flash_power,
        sandstorm_sky,
        sandstorm_severity,
        light,
        cave_parallax,
        hell_black_box_bottom,
        metrics,
        ug_back,
        shimmer_alpha,
        lantern_sky,
        global_time,
        bg_alpha_front,
        bg_alpha_far,
        tint,
        storm,
        background_enabled,
        anim_time,
        counter,
        mouse_text_color,
        ambience,
        lookups,
        &amb_ctx,
        &mut amb_last,
        game_zoom,
        clock_time,
        is_day,
        cloud_alpha,
        mushroom_influence,
        eclipse,
        graveyard,
        wind_speed_current,
        day_rate,
        allow_sky_movement,
        game_menu,
        None,
        Vec2::ONE,
        // A07-0225: `WorldGen.remixWorldGen` / `WorldGen.drunkWorldGen`.
        remix_world_gen,
        drunk_world_gen,
    );

    // `Main.cs:61300-61303`: `if (!mapFullscreen) { SkyManager.Instance.DrawRemainingDepth(...); }`
    // — no flush while the fullscreen map is open.
    if !map_fullscreen {
        crate::ambience::draw_range_remaining(r, ambience, lookups, &amb_ctx, &mut amb_last);
    }
    // `Main.DrawBG` (`Main.cs:64049-64053`): after `DrawSurfaceBG` returns,
    // `if (Main.BackgroundEnabled) DrawUnderworldBackground(GameZoomTarget)` —
    // the hell parallax stack, drawn BEFORE `DoDraw`'s `DrawBackground`.
    draw_underworld_background_inner(
        r,
        camera,
        zoom,
        game_zoom,
        screen,
        world,
        sky,
        global_time,
        flash_power[12],
        background_enabled,
        // A07-0224: the `SkyManager` bands + the `mapFullscreen` flush gate.
        map_fullscreen,
        sky_color,
        surface_px,
        game_menu,
        ambience,
        lookups,
        &amb_ctx,
        event_skies,
        slime_sky,
        sandstorm_sky,
        sandstorm_severity,
        lantern_sky,
    );
    // `Main.DrawBackground_SurfaceTransitionBackground`,
    // `Main.DrawBackground_DirtBackground`, `DrawBackground_DrawUnderworldBlackBox`,
    // `DrawBackground_DrawRockLayer` and `DrawBackground_DrawMagmaLayer`: the textured
    // underground backdrop, anchored to `worldSurface` across the whole screen, with
    // the rock bands, the animated magma and the underworld black box below it. (A
    // per-column gradient used to hang a dark "wall" underneath every player-placed
    // row of blocks.)
    if !crate::env::no_bg() && !skip_underground_background {
        // `Main.offScreenRange` / `drawOffset` (`Main.cs:54279`): the live pad
        // follows `drawToScreen` (`ReleaseTargets` zeroes it) and the
        // `InitTargets` clamp against `_renderTargetMaxSize`.
        let off_screen_range =
            crate::render::bg::live_offscreen_range(screen, r.draw_to_screen());
        // A07-0051: `Main.drawToScreen`, live from the renderer (Retro/Trippy
        // lighting at 1x zoom).
        let draw_to_screen = r.draw_to_screen();
        draw_background(
            r,
            camera,
            zoom,
            screen,
            world,
            sky,
            light,
            not_retro,
            cave_parallax,
            anim_time,
            hell_black_box_bottom,
            // `Main.ShouldShowInvisibleBlocksAndWalls` (`Main.cs:58023`): the
            // port's `TR_SHOW_INVISIBLE` A/B pin (false in normal play).
            crate::env::show_invisible(),
            metrics,
            ug_back,
            shimmer_alpha,
            background_enabled,
            global_brightness,
            off_screen_range,
            draw_to_screen,
        );
    }

    // `BackgroundViewMatrix.Zoom = ForcedMinimumZoom` (`Main.cs:63703-63704`):
    // the background pass does NOT scale with `GameZoomTarget`. The fused frame
    // renders the `back` range with the world projection `bg_zoom * game_zoom`
    // (`draw.rs`'s `world_zoom`; `sprite.wgsl:118`), while every producer in
    // this pass lays its sprites out for the background projection `bg_zoom`
    // (device = logical * `bg_zoom`). Cancel the extra `game_zoom` on the
    // sprites this pass pushed so the whole back range keeps
    // `BackgroundViewMatrix` semantics. The layer-target path renders `back`
    // at `sky_zoom = bg_zoom` (`layer_targets.rs::render_sky_target`), so it
    // needs no compensation.
    if !crate::env::layer_targets() && game_zoom != 1.0 {
        for s in &mut r.back[back_start..] {
            let (pos, size) = compensate_back_projection(s.pos, s.size, camera, game_zoom);
            s.pos = pos;
            s.size = size;
        }
    }
}

/// `Main.DrawSurfaceBG` (`Main.cs:60965-61304` + the per-biome chains
/// `:61483-63204`): the storm banks, the far/near mountain steps, the three
/// cloud passes and the front biome tree lines. Extracted verbatim from
/// [`draw_sky`] so the capture's background pass (`Main.DrawCapture`'s
/// `DrawSurfaceBG` call, `Main.cs:56837`) renders the SAME chains at the
/// chunk camera with the capture-only bg-alpha arrays (S1-G-13 consumers).
/// `amb_ctx`/`amb_last` are the `SkyManager` depth tracker the caller
/// threads (the flush stays at the caller's `DrawRemainingDepth` site).
/// `Main.DrawSurfaceBG`'s `pushBGTopHack` head (`Main.cs:60970-61022`,
/// `:61014`, `:61194`, `:61280`): returns `(mountain_hack, front_hack)`.
/// B09: in the front end `num = 0` (`:60970-60974`) and
/// `num8 = -num7 = 180` (`:61014-61022`), so the head hack is
/// `180 + (seed override)` and the front loop is `num` (the `-180` cancels).
fn surface_background_top_hack(
    game_menu: bool,
    drunk: bool,
    only_shimmer: bool,
    vampire: bool,
    not_the_bees: bool,
) -> (f32, f32) {
    let mut num = 30.0f32;
    if game_menu {
        num = 0.0;
    }
    if drunk {
        if only_shimmer {
            num = -240.0;
        } else if vampire {
            num = -100.0;
        } else if !not_the_bees {
            num = -180.0;
        }
    }
    // `:61021-61022`: `pushBGTopHack = num8 + num`; `num8 = 180` in the menu.
    let head = num + if game_menu { 180.0 } else { 0.0 };
    // `:61194`: the front loop adds `num7 = -180` (`:61280` subtracts it).
    (head, head - 180.0)
}

/// `if (gameMenu) { bgTopY = 320/400/480 + pushBGTopHack; bgStartX -= 80/120; }`
/// — the front-end row rewrite every non-forest surface chain applies after its
/// `SetBackgroundOffsets` (Snow `Main.cs:61997-62053`, Crimson `:61896-61962`,
/// Hallow `:62472-62534`, Jungle `:62622-62684`, Desert `:62714-62768`,
/// Corrupt `:62806-62879`, Mushroom `:61726-61854`). `tops`/`shifts` are the
/// row-0/1/2 values (Desert and the GoodEvilDesert fallback use 320/480/480).
/// The `bgTopY` write is a direct override that discards the
/// `backgroundTopMagicNumber * k` term the row carried in, so `row.k` is
/// zeroed too (c2070; `forest_layers` does the same for the forest chains).
fn menu_front_rows(
    rows: &mut [FrontLayer; 3],
    game_menu: bool,
    hack: f32,
    tops: [f32; 3],
    shifts: [f32; 3],
) {
    if !game_menu {
        return;
    }
    for (i, row) in rows.iter_mut().enumerate() {
        // C# keeps each row's front-end rewrite INSIDE that row's texture gate
        // (`if (bgTexIndexes[i] > 0)`; `DrawSurfaceBG_Desert` returns early on
        // `bgTexIndexes[2] <= 0`, `Main.cs:62752-62755`): an absent row (id < 0
        // → `tex == None`) keeps its caller values untouched (c20603).
        if row.tex.is_none() {
            continue;
        }
        row.top = tops[i] + hack;
        row.k = 0.0;
        row.x_shift = shifts[i];
    }
}

/// `Main.cs:62613-62616`: the JUNGLE is the only surface chain that multiplies
/// `bgScale` by `bgGlobalScaleMultiplier` BEFORE `SetBackgroundOffsets`, so a
/// tabled id's scale ends UN-multiplied (id 302 → 2.25, not 4.5). `front_layers`
/// applies the table first and doubles afterwards (`bg.rs:1961-1975`); this
/// restores the C# value for the overridden rows.
fn jungle_row_scale(id: i32, scale: f32) -> f32 {
    match bg_offsets(id) {
        Some((Some(table), _, _, _)) => table,
        _ => scale,
    }
}

/// `DrawSurfaceBG_GoodEvilDesert`'s variant-or-fallback arm (`Main.cs:62550-62608`,
/// dispatched from the front loop `:61245-61249`): the Corrupt/Crimson/Hallow
/// set delegates to `DrawSurfaceBG_Desert` verbatim (`:62554`/`:62559`/`:62564`),
/// so the variant rows inherit the desert front-end layout
/// (`:62714`/`:62738`/`:62765`) AND row 0's FLOAT stride/phase
/// (`:62711-62713`, `:62723`); the `26/27` fallback keeps the classic magic
/// numbers, the 320/480 menu layout (`:62575-62599`) and the int
/// `bgWidthScaled` stride (`:62570`).
fn good_evil_desert_layers(
    rows: [i32; 3],
    has_variant: bool,
    variant_texs: [Option<BgTex>; 3],
    fallback_texs: [Option<BgTex>; 2],
    hack: f32,
    game_menu: bool,
) -> [FrontLayer; 3] {
    let (ids, texs) = if has_variant {
        (rows, variant_texs)
    } else {
        ([26, 27, -1], [fallback_texs[0], fallback_texs[1], None])
    };
    let mut d = front_layers(
        ids,
        [
            (1.25, 0.37, 1800.0, 1750.0),
            (1.34, 0.49, 2100.0, 2150.0),
            (1.34, 0.49, 2100.0, 2150.0),
        ],
        texs,
        hack,
    );
    // `DrawSurfaceBG_Desert` row 0: `num = (float)backgroundWidth[id] *
    // bgScale` stays FLOAT for the phase, half-stride and step
    // (`Main.cs:62711-62713`, `:62723`); rows 1/2 truncate via `bgWidthScaled`
    // (`:62735`, `:62762`).
    if has_variant {
        d[0].float_stride = true;
    }
    // The variant arm inherits `:62714`/`:62738`/`:62765` (320/480/480);
    // the 26/27 fallback uses `:62575-62599` (row 0 at 320, row 1 at 480 −120).
    menu_front_rows(
        &mut d,
        game_menu,
        hack,
        [320.0, 480.0, 480.0],
        [0.0, -120.0, -120.0],
    );
    d
}

/// `Main.DrawCapture`'s `captureBackground` head re-frame (`Main.cs:58384-58421`):
/// the surface background renders in the capture's LOGICAL space (`view_top` =
/// final `screenPosition.Y`, `screen_logical` = worldRect size) under a
/// framebuffer mapping `fb = origin + scale * local`, with the non-CSE
/// `verticalParallaxOverride` (`:58403`) and the capture `scAdj` (`:58411`).
#[derive(Clone, Copy)]
pub(crate) struct CaptureBgOverride {
    pub view_top: f32,
    pub screen_logical: Vec2,
    pub scale: f32,
    /// The framebuffer translation of the capture transform (`Main.cs:58391`/
    /// `:58412`/`:58418`): the batch maps `logical -> origin + scale * logical`.
    pub origin: Vec2,
    /// The logical `Main.screenPosition` = `worldRect.TopLeft()` (`:58419`),
    /// i.e. the head's screen-relative logical origin.
    pub screen_tl: Vec2,
    pub vertical_parallax_override: Option<f32>,
    pub sc_adj: Option<f32>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_surface_bg(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    world: &World,
    sky: &SkyAssets,
    // Union: the full W4 g39/f39/c39/f40/c40/g69/g70/g72 surface-bg body
    // needs the draw-sky inputs the extraction splice dropped.
    cloud_field: &crate::cloud::CloudField,
    surface_px: f32,
    sky_color: [f32; 3],
    atmo: f32,
    map_fullscreen: bool,
    slime_sky: Option<&crate::slime_sky::SlimeSky>,
    event_skies: &crate::event_skies::EventSkies,
    forest_hills: &[[i32; 2]; 4],
    flash_power: [f32; 13],
    sandstorm_sky: Option<&crate::render::sandstorm_sky::SandstormSky>,
    sandstorm_severity: f32,
    // The underground-backdrop inputs (`light`/`cave_parallax`/`metrics`/
    // `ug_back`/`shimmer_alpha`/`hell_black_box_bottom`) moved to the callers:
    // `draw_surface_bg` no longer draws `draw_background` (J5-1 — the C#
    // `DrawSurfaceBG` never did; `DoDraw` calls `DrawBackground` once). Kept in
    // the signature so the capture path's positional call stays stable.
    _light: &LightMap,
    _cave_parallax: f32,
    _hell_black_box_bottom: &mut f32,
    metrics: &tr_core::scene::SceneMetrics,
    _ug_back: &mut super::bg_styles::UgBackState,
    _shimmer_alpha: f32,
    lantern_sky: &crate::render::lantern_sky::LanternSky,
    global_time: f32,
    bg_alpha_front: &[f32; 16],
    bg_alpha_far: &[f32; 16],
    tint: [f32; 3],
    storm: f32,
    background_enabled: bool,
    // Formerly fed the removed `draw_background` tail (J5-1); kept for the
    // capture path's positional call.
    _anim_time: f32,
    counter: u32,
    mouse_text_color: u8,
    ambience: &[crate::ambience::SkyEntity],
    lookups: &crate::assets::Lookups,
    amb_ctx: &crate::ambience::SkyDrawCtx<'_>,
    amb_last: &mut f32,
    // `Main.GameZoomTarget` (the hell stack's `pushUp`).
    game_zoom: f32,
    // `NextHorizonRenderer`'s visibility inputs (`DrawSurfaceLayer`/`DrawHorizon`).
    clock_time: f64,
    is_day: bool,
    cloud_alpha: f32,
    mushroom_influence: f32,
    eclipse: bool,
    // `Main.GraveyardVisualIntensity` — the `DrawSurfaceBG_GetFogPower` term.
    graveyard: f32,
    // `Main.windSpeedCurrent` / `Main.dayRate`: the storm banks' `cloudBGX`
    // drift (`Main.cs:61056`/`:61091`).
    wind_speed_current: f32,
    day_rate: i32,
    // `FocusHelper.AllowSkyMovement`.
    allow_sky_movement: bool,
    // B09: `Main.gameMenu` — the front-end surface-bg layout.
    game_menu: bool,
    // `Main.DrawCapture`'s captureBackground head re-frame (`None` = live frame).
    capture: Option<CaptureBgOverride>,
    // `Main.cs:58432-58438`: `vector7 = (screenWidth, screenHeight) / (num6, num7)`
    // — the cloud-position multiplier the capture head applies (`Vec2::ONE` live).
    cloud_scale: Vec2,
    // A07-0225 / `WorldGen.cs:11129`, `:11147`: the generation-only
    // `WorldGen.remixWorldGen`/`WorldGen.drunkWorldGen` statics of the running
    // `WorldLoad` job (false outside generation; capture never generates).
    // Feed `should_draw_surface_background` (`Main.cs:61309`).
    remix_world_gen: bool,
    drunk_world_gen: bool,
) {
    // `Main.DrawCapture` (`Main.cs:58384-58421`): under the capture transform
    // the pushes map `local` to `origin + scale * local` (the logical layout
    // stays in `view_top` / `screen_logical`), so the push triple is derived
    // from the override; the live frame keeps the passed camera/zoom/screen.
    // `Main.GetBackgroundCounter` (`Main.cs:62946-62953`): the main menu drives
    // every animated sheet and the 173 frame from `GlobalTimeWrappedHourly * 40`
    // instead of the (static) `GameUpdateCount`.
    let counter = crate::render::bg::background_counter(game_menu, global_time, counter);
    let screen_logical = logical_screen(screen, zoom);
    let view_top = camera.y - screen.y * 0.5 / zoom;
    let origin = camera - screen * 0.5 / zoom;
    let (camera, zoom, screen, view_top, origin, screen_logical, vpo, sc_adj_ov) =
        match capture {
            Some(ov) => {
                let logical = ov.screen_logical;
                (
                    // The capture transform maps the logical layout `p`
                    // (screen-relative px under `screen_tl`) to
                    // `fb = origin + scale * p` (`Main.cs:58391`/`:58412`/
                    // `:58418`). The batch keeps the plain logical view triple
                    // (`screen_tl`, zoom 1, `logical`) and the caller renders it
                    // with `render_back(cam = screen_tl - (origin - FB/2)/scale,
                    // zoom = scale)`, which turns each pushed logical `p` into
                    // exactly `origin + scale * p`.
                    ov.screen_tl + logical * 0.5,
                    1.0,
                    logical,
                    ov.view_top,
                    ov.screen_tl,
                    logical,
                    ov.vertical_parallax_override,
                    ov.sc_adj,
                )
            }
            None => (camera, zoom, screen, view_top, origin, screen_logical, None, None),
        };
    let world_surface_px = (world.world_surface as f32 * TILE_PX).max(1.0);
    // `PlayerInput.SetZoom_Background`'s logical `screenWidth/screenHeight`
    // (`Main.cs:63736`; `PlayerInput.cs:2542-2545`, `:2579-2587`): the ints
    // `ComputeScAdj`, the cloud `screenHeight / 600` scale and the fog
    // `bgLoops` read — not the physical `screen`.
    // `Main.bgAlphaFrontLayer`/`bgAlphaFarBackLayer`: each biome layer is drawn with
    // `ColorOfSurfaceBackgroundsBase * alpha`, so two biomes blend while the style
    // cross-fades (`backgroundLayerTransitionSpeed = 0.05`). Index tables:
    //   front: forest 0, desert 2, ocean 4, snow 7
    //   far  : forest 0, desert 1, ocean 3, snow 4     (`UpdateBGVisibility_BackLayer`)
    let front_forest = bg_alpha_front[0];
    let front_desert = bg_alpha_front[2];
    let front_snow = bg_alpha_front[7];
    let far_forest = bg_alpha_far[0];
    // `UpdateBGVisibility_BackLayer`: desert far = 1, ocean = 3, snow = 4.
    let far_desert = bg_alpha_far[1];
    let far_snow = bg_alpha_far[4];
    let far_ocean = bg_alpha_far[3];
    // `Main.cs:60995-60996`: `num3 = (0 - (screenPosition.Y - 300)) / (worldSurface * 16)`
    // — C# clamps the DIVISOR's tile count to 1 (`num2 = 1f`), i.e. 16 px, not
    // the `world_surface_px.max(1.0)` 1 px the gates use (`a17-sky-06-4`).
    let magic_denom = (world.world_surface as f32).max(1.0) * TILE_PX;
    // `Main.cs:60995-60996`: `num3 = verticalParallaxOverride ?? ((0 - (screenPosition.Y - 300)) / (num2 * 16))`
    // — the capture's non-CSE arm always passes the override (`:58403`/`:58447`).
    let magic = vpo.unwrap_or((300.0 - view_top) / magic_denom);
    // `Main.ComputeScAdj` is forced to 0 in the front end (`Main.cs:63976-63979`).
    let sc_adj = if game_menu {
        0.0
    } else {
        // `Main.cs:65699`: `ComputeScAdj(screenPosition.Y, screenHeight)` with
        // the logical (zoom-scaled, int-truncated) `screenHeight`; the capture
        // non-CSE arm overrides it with `Utils.Remap(Area.Height*16,
        // MaxWorldViewSize.Y, 2048, toMin, toMax)` (`:58404-58411`).
        sc_adj_ov.unwrap_or_else(|| bg_scale_adjust(world, view_top, screen_logical.y))
    };
    // `Main.DrawSurfaceBG`'s `pushBGTopHack` (`Main.cs:60970-61022`,
    // `:61014`, `:61194`, `:61280`): start 30, then the drunk-family seed
    // overrides (`onlyShimmerOceanWorldsGeneration` / `vampireSeed` /
    // `!notTheBeesWorld`). `gameMenu` (0 at the head, `+180` via `num8`) has
    // no in-game caller in the port, so `num8` stays 0. The front loop then
    // adds `num7 = -180` (`:61194`), hence `front_hack = top_hack - 180`.
    let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    // `Main.cs:60975`/`:61023` read `WorldGen.drunkWorldGen`, the
    // generation-only static of the running `WorldLoad` job: `drunk_world_gen`
    // is already threaded here for `should_draw_surface_background` (A07-0225)
    // and must drive the top-hack override + the `!drunkWorldGen` mountains
    // gate as well (the persisted `world.seeds` DRUNK bit must NOT: `WorldGen`
    // resets the static to false in `GenerateWorld`'s `finally`,
    // `WorldGen.cs:11123`). `vampireSeed` / `notTheBeesWorld` (`Main.cs:340`,
    // `:350`) are the runtime flags and stay seeded.
    // A5-C0461: `onlyShimmerOceanWorldsGeneration` (`Main.cs:2885-2895`) is a
    // getter over the generation-only `tenthAnniversaryWorldGen` /
    // `remixWorldGen` / `everythingWorldGen` / `notTheBees` statics; only
    // `remix_world_gen` is threaded into `draw_surface_bg`, so the remaining
    // two bits (TENTH_ANNIVERSARY / ZENITH, plus generation-only NOT_THE_BEES)
    // stay unreachable here and `only_shimmer` remains false until the
    // `draw.rs` call threads them (cross-file follow-up).
    let drunk = drunk_world_gen;
    let not_the_bees = world
        .seeds
        .contains(tr_core::seeds::SeedFlags::NOT_THE_BEES);
    let only_shimmer = false;
    let vampire = world
        .micro_seeds
        .contains(tr_core::seeds::MicroSeedFlags::VAMPIRISM);
    let (mountain_hack, front_hack) =
        surface_background_top_hack(game_menu, drunk, only_shimmer, vampire, not_the_bees);
    // `Main.ShouldDrawSurfaceBackground` (`Main.cs:61306-61318`): false on a
    // remix world in-game (true on its front end, `game_menu`) and while the
    // fullscreen map is open.
    // A07-0225: the generation-only `remixWorldGen`/`drunkWorldGen` terms feed
    // the same predicate (`Main.cs:61309`).
    let should_draw_surface = should_draw_surface_background(
        remix,
        game_menu,
        map_fullscreen,
        remix_world_gen,
        drunk_world_gen,
    );
    // The block from `Main.cs:61023` (`!drunkWorldGen && flag &&
    // screenPosition.Y/16 <= worldSurface + 10`), inside `BackgroundEnabled`,
    // carries the storm banks, the mountain steps and the closer clouds.
    let bg_block = view_top <= world_surface_px + 10.0 * TILE_PX;
    let mountains_block = background_enabled && should_draw_surface && !drunk && bg_block;
    // Front layers: the C# loop is `if (flag)` with `BackgroundEnabled` per
    // row (`Main.cs:61196-61275`); each chain emits its `DrawToDepth`
    // boundary and the `DrawChangeOverlay` flash regardless of the view Y,
    // and only the row IMAGE draws gate on `< worldSurface*16 + 16`
    // (`Main.cs:63046`, `:61570`).
    let front_flag = background_enabled && should_draw_surface;
    let front_rows_visible = view_top < world_surface_px + TILE_PX;
    // W4-f40: the `LanternSky` rides the SAME `SkyManager` depth tracker as
    // the ambience — every `DrawToDepth(minDepth)` boundary draws its
    // `[minDepth, last)` band (`LanternSky.cs:169-187`'s own cull). The
    // tracker mirrors `amb_last`; the final flush draws the remainder.
    let mut lantern_last = f32::INFINITY;
    let draw_lantern_band = |r: &mut SpriteRenderer, min_depth: f32, last: &mut f32| {
        if *last <= min_depth {
            return;
        }
        lantern_sky.draw(
            r,
            lookups,
            camera,
            zoom,
            screen,
            origin,
            screen_logical,
            world.world_surface,
            global_time,
            min_depth,
            *last,
        );
        *last = min_depth;
    };
    // W4-c39 exec (research/114 §1e): the `PartySky` rides the SAME
    // `SkyManager` depth tracker as the ambience — every `DrawToDepth(min)`
    // boundary draws its `[min, last)` band (`PartySky.cs:185-198`'s own
    // cull). The tracker mirrors `amb_last`; the final flush draws the
    // remainder. The f40 `lantern_sky` shape.
    let mut party_last = f32::INFINITY;
    let draw_party_band = |r: &mut SpriteRenderer, min_depth: f32, last: &mut f32| {
        if *last <= min_depth {
            return;
        }
        crate::event_skies::draw_balloons_band(
            r,
            event_skies,
            lookups,
            camera,
            zoom,
            screen,
            origin,
            screen_logical,
            game_menu,
            sky_color,
            surface_px,
            min_depth,
            *last,
        );
        *last = min_depth;
    };
    // W4-c40: the `SandstormSky` rides the SAME depth tracker — every
    // `DrawToDepth(min)` boundary calls its `Draw(min, last)` with the tracker's
    // current value. Its gate (`SandstormSky.cs:51`) paints only in the reset
    // band (`maxDepth == float.MaxValue`, the Rust tracker's `f32::INFINITY`
    // sentinel) and at the final flush (`minDepth < 1`).
    let draw_sandstorm_band = |r: &mut SpriteRenderer, min_depth: f32, band_max: f32| {
        if let Some(sand) = sandstorm_sky {
            let max_depth = if band_max == f32::INFINITY {
                f32::MAX
            } else {
                band_max
            };
            sand.draw(
                r,
                camera,
                zoom,
                [screen.x, screen.y],
                sky_color,
                sandstorm_severity,
                min_depth,
                max_depth,
            );
        }
    };
    // `DrawSurfaceBG`'s three cloud passes, in the original order: distant
    // (`Main.cs:61002`, before the storm banks), closer (`Main.cs:61118`,
    // between the mountain steps) and closest (`Main.cs:61189`, before the front
    // layers). The live pool's screen X is `Cloud.position.X` itself —
    // `Cloud.UpdateCloudParallax` (`Cloud.cs:295-316`, called per draw at
    // `Main.cs:61833`) already shifted it against the camera pan and
    // `Cloud.Update` integrates the wind drift (`Cloud.cs:391`).
    // `num5 = ProcessCloudAlpha() * Main.atmo` (`Main.cs:60999`):
    // `ProcessCloudAlpha` multiplies every ACTIVE sky's `GetCloudAlpha()` and
    // clamps to `[0,1]` (`SkyManager.cs:101-108`). Every other ported sky
    // keeps the base 1 (`CustomSky.cs:21-24`); the lunar-pillar skies
    // (`SolarSky.cs:119-121` and the Nebula/Vortex/Stardust twins, including
    // their monolith instances), the in-world `MoonLord` sky (pinned 0 while
    // NPC 398 is present, `MoonLordSky.cs:76-87`) and the for-player
    // `MonolithMoonLord` fade (`1 - _fadeOpacity`, `:28-41`, `:72-75`) are
    // tracked per tick by `EventSkies::manage_cloud_skies` /
    // `update_cloud_skies` (`event_skies.rs`).
    let cloud_sky_alpha = event_skies.process_cloud_alpha();
    let global_cloud_alpha = atmo * cloud_sky_alpha;
    // The closer/closest block's own gate (`Main.cs:61023`): `!drunkWorldGen &&
    // flag && screenPosition.Y / 16 <= worldSurface + 10`; each pass then
    // re-checks the tighter `screenPosition.Y < worldSurface * 16 + 16`
    // (`Main.cs:61323`, `:61343`).
    let cloud_block = should_draw_surface
        && !drunk
        && bg_block
        && view_top < world_surface_px + TILE_PX;
    // `Main.cs:61001-61003`: the `HorizonRenderer.DrawSurfaceLayer(0..3)` calls
    // interleave the sunrise/sunset washes with the cloud passes. Only layer 3
    // paints (the colorgradient); the C# calls all four unconditionally and lets
    // each check `ShouldDrawSurfaceBackground`.
    let horizon_layer = |r: &mut SpriteRenderer, idx: usize| {
        if !should_draw_surface {
            return;
        }
        draw_surface_layer(
            idx,
            r,
            camera,
            zoom,
            screen,
            world,
            sky,
            view_top,
            clock_time,
            is_day,
            atmo,
            cloud_alpha,
            mushroom_influence,
            eclipse,
            game_menu,
            drunk,
        );
    };
    horizon_layer(r, 0); // `:61001` — before `DrawClouds_Distant`
    if should_draw_surface && view_top < world_surface_px + TILE_PX {
        // `DrawClouds_Distant` (`Main.cs:61360-61378`): unscaled Y, hack 0.
        draw_cloud_pass(
            r,
            camera,
            zoom,
            screen,
            cloud_field,
            cloud_scale,
            lookups,
            sky_color,
            1,
            |y| cloud_distant_cy(y, magic, sc_adj),
            atmo,
            global_cloud_alpha,
        );
    }
    horizon_layer(r, 1); // `:61003` — after `DrawClouds_Distant`
    // A07-0107 / `Main.cs:61004-61011`: the `SkyManager.Instance["Martian"]`
    // activate/deactivate edge on `invasionType == 4` is not ported — the
    // `MartianSky` effect (UFO `Extra_5`/`Extra_6` + glow masks 90/91, its own
    // update/draw and RNG) and its assets are absent. Documented skip.
    // `DrawSurfaceBG` positions every layer from `screenPosition.Y` alone; anchoring
    // them to the surface of the camera's own column made the whole skyline jump
    // whenever the camera crossed a hill, so the horizon follows the world's average
    // surface (a constant) and moves only with the camera.
    if mountains_block && storm > 0.0 {
        // `cloudBG` layers: two storm cloud banks behind the mountains, fading in
        // with cloudAlpha. They keep the sky busy between the horizon and the zenith.
        //
        // `Main.cs:61044-61114`: each bank's colour is
        // `colorOfSurfaceBackgroundsBase * num9 * num5` (num9 = the clamped
        // `cloudBGAlpha`, num5 = `ProcessCloudAlpha()*atmo` = the port's
        // `global_cloud_alpha`), and the tiled phase carries the wind-driven
        // static `Main.cloudBGX[i]` (`:61056`/`:61091`, wrap against
        // `backgroundWidth * bgScale`).
        let mut bgx = sky.cloud_bg_x.get();
        let day_rate = day_rate as f32;
        // `Main.cs:61076` / `:61110`: each bank's start runs
        // `SkyManager.DrawToDepth(spriteBatch, 1f / bgParallax)` (parallax 0.09
        // → 11.111, then 0.12 → 8.333) for EVERY active sky, so the ambience,
        // party balloons, slimes, sandstorm tint and lantern bands draw BEFORE
        // the bank that follows the boundary.
        let mut draw_storm_band = |r: &mut SpriteRenderer, min_depth: f32| {
            let band_max = *amb_last;
            crate::ambience::draw_range_min(r, ambience, lookups, &amb_ctx, min_depth, amb_last);
            draw_party_band(r, min_depth, &mut party_last);
            if let Some(ss) = slime_sky {
                ss.draw_band(
                    r,
                    &sky.slime_sky,
                    camera,
                    zoom,
                    screen,
                    origin,
                    sky_color,
                    min_depth,
                    band_max,
                    game_menu,
                );
            }
            draw_sandstorm_band(r, min_depth, band_max);
            draw_lantern_band(r, min_depth, &mut lantern_last);
        };
        draw_storm_band(r, 1.0 / 0.09);
        if let Some(t) = sky.storm_far {
            let num10 = t.w * 1.65;
            // `:61054-61057`: the advance is gated on AllowSkyMovement; the
            // wrap below runs every frame.
            if allow_sky_movement {
                bgx[0] += wind_speed_current * 0.09 * 9.0 * day_rate;
            }
            if bgx[0] > num10 {
                bgx[0] -= num10;
            }
            if bgx[0] < -num10 {
                bgx[0] += num10;
            }
            // `:61067-61071`: `bgTopY = num3*900 + 600 + scAdj + hack`, then the
            // front end overrides it with `-150 + pushBGTopHack`.
            let far_top = if game_menu {
                -150.0 + mountain_hack
            } else {
                magic * 900.0 + 600.0 + sc_adj + mountain_hack
            };
            draw_bg_layer_shifted(
                r,
                camera,
                zoom,
                screen,
                &t,
                1.65,
                // A07-0188 / `Main.cs:61053`: `bgParallax = 0.09000000357627869`
                // (the C# `0.09f` literal widened to double).
                0.09000000357627869,
                far_top,
                false,
                tint,
                storm * global_cloud_alpha,
                bgx[0] as i32 as f32,
            );
        }
        draw_storm_band(r, 1.0 / 0.12);
        if let Some(t) = sky.storm_near {
            let num10 = t.w * 1.85;
            // `:61089-61092`: same AllowSkyMovement gate.
            if allow_sky_movement {
                bgx[1] += wind_speed_current * 0.12 * 9.0 * day_rate;
            }
            if bgx[1] > num10 {
                bgx[1] -= num10;
            }
            if bgx[1] < -num10 {
                bgx[1] += num10;
            }
            // `:61102-61106`: `bgTopY = num3*1100 + 750 + scAdj + hack`, then the
            // front end overrides it with `-50 + pushBGTopHack`.
            let near_top = if game_menu {
                -50.0 + mountain_hack
            } else {
                magic * 1100.0 + 750.0 + sc_adj + mountain_hack
            };
            draw_bg_layer_shifted(
                r,
                camera,
                zoom,
                screen,
                &t,
                1.85,
                0.12,
                near_top,
                false,
                tint,
                (storm * 1.5).min(1.0) * global_cloud_alpha,
                bgx[1] as i32 as f32,
            );
        }
        sky.cloud_bg_x.set(bgx);
    }
    // Layers are positioned like `DrawSurfaceBG` but drawn in screen pixels (the
    // original applies the zoom in its sprite-batch transform). Keep the bottom of
    // every layer below the local horizon so no sky leaks between it and the terrain.
    //
    // `DrawSurfaceBG_BackMountainsStep1`: far mountains, parallax 0.15, scale 2.0,
    // each biome at its `bgAlphaFarBackLayer` value. Vanilla order is 0, 1 (desert),
    // then 4 (snow). `Background_22/23` are skipped for `desertBG == 4` (the
    // oasis style, `Main.cs:61529`/`:61585`); the snow mountains come from the
    // world's `setBG(3)` style and carry their `GetLayerYOffset`.
    // Step1's first act is `DrawToDepth(1f/0.15)` (`Main.cs:61491`): the
    // closest entities (EOC slices above depth 6.667) draw behind the
    // mountains. The boundary lives INSIDE `DrawSurfaceBG_BackMountainsStep1`
    // (`:61483-61558`), which only runs under `!drunkWorldGen && flag &&
    // screenPosition.Y/16 <= worldSurface + 10` and `BackgroundEnabled`
    // (`:61023-61116`), so a skipped step leaves the whole range to
    // `DrawRemainingDepth` (`:61302`) — it is NOT emitted unconditionally
    // (`a17-sky-03-2`).
    // W4-f39: the SlimeSky's slimes ride the same boundary (the C#
    // `SkyManager.DrawDepthRange` walks every active sky; the band is
    // (min, last] BEFORE the tracker moves — the activation order draws
    // Ambience first, Slime second).
    if mountains_block {
        let band_max = *amb_last;
        crate::ambience::draw_range_min(
            r,
            ambience,
            lookups,
            amb_ctx,
            1.0 / 0.15,
            amb_last,
        );
        // W4-c39: the party balloons' far band rides the same boundary.
        draw_party_band(r, 1.0 / 0.15, &mut party_last);
        if let Some(ss) = slime_sky {
            ss.draw_band(
                r,
                &sky.slime_sky,
                camera,
                zoom,
                screen,
                origin,
                sky_color,
                1.0 / 0.15,
                band_max,
                game_menu,
            );
        }
        draw_sandstorm_band(r, 1.0 / 0.15, band_max);
        draw_lantern_band(r, 1.0 / 0.15, &mut lantern_last);
    }
    // `DrawSurfaceBG_BackMountainsStep1`'s `bgTopY` (`Main.cs:61487`, the
    // front-end override `:61498-61501` = `100 + pushBGTopHack`). B09. Shared
    // by the far hills and the closer-cloud `bgTopY` leftover (`:61342`).
    let step1_top = if game_menu {
        100.0 + mountain_hack
    } else {
        magic * 1300.0 + 1090.0 + sc_adj + mountain_hack
    };
    if mountains_block {
        // W4-g70: the four forest far hills (`Main.cs:61506-61525`), in the
        // C#'s order 0, 10, 11, 12 — each at its own `bgAlphaFarBackLayer`
        // slot, id from the live animated set, `GetLayerYOffset` nudged.
        // Step1's own `screenPosition.Y < worldSurface*16 + 16` gate
        // (`:61502-61505`) is tighter than the enclosing +10-tile block.
        let hills_visible = view_top < world_surface_px + TILE_PX;
        for n in 0..4 {
            let alpha = bg_alpha_far[forest_far_slot(n)];
            if hills_visible && alpha > 0.0 {
                if let Some(far) = forest_hill_tex(sky, n, 0, forest_hills) {
                    draw_bg_layer(
                        r,
                        camera,
                        zoom,
                        screen,
                        &far,
                        2.0,
                        0.15,
                        step1_top
                            + layer_y_offset(forest_hills[n][0]),
                        false,
                        tint,
                        alpha,
                    );
                }
            }
        }
        // `DrawSurfaceBG_BackMountainsStep1` desert row (`Main.cs:61526-61533`):
        // `Background_23` is skipped when `WorldGen.desertBG == 4` (the oasis
        // style brings its own far rows).
        if hills_visible && far_desert > 0.0 && world.surface_bg_style(6) != 4 {
            if let Some(far) = sky.desert_far_mnt {
                draw_bg_layer(
                    r,
                    camera,
                    zoom,
                    screen,
                    &far,
                    2.0,
                    0.15,
                    step1_top,
                    false,
                    tint,
                    far_desert,
                );
            }
        }
        // `Main.cs:61534-61538`: far slot 2 (corruption) draws `Background_24`
        // between the desert and snow rows.
        if hills_visible && bg_alpha_far[2] > 0.0 {
            if let Some(far) = sky.evil_far {
                draw_bg_layer(
                    r,
                    camera,
                    zoom,
                    screen,
                    &far,
                    2.0,
                    0.15,
                    step1_top
                        + layer_y_offset(24),
                    false,
                    tint,
                    bg_alpha_far[2],
                );
            }
        }
        if hills_visible && far_snow > 0.0 {
            if let Some(far) = sky.snow_far {
                draw_bg_layer(
                    r,
                    camera,
                    zoom,
                    screen,
                    &far,
                    2.0,
                    0.15,
                    step1_top
                        + layer_y_offset(world.snow_mountains()[0]),
                    false,
                    tint,
                    far_snow,
                );
            }
        }
        // `Main.cs:61544-61556`: far slot 5 (crimson) draws `Background_24`
        // unless `crimsonBG == 5`; far slot 6 draws `Background_246` when
        // `hallowBG == 3`.
        if hills_visible && bg_alpha_far[5] > 0.0 && world.surface_bg_style(5) != 5 {
            if let Some(far) = sky.crimson_far {
                draw_bg_layer(
                    r,
                    camera,
                    zoom,
                    screen,
                    &far,
                    2.0,
                    0.15,
                    step1_top
                        + layer_y_offset(24),
                    false,
                    tint,
                    bg_alpha_far[5],
                );
            }
        }
        if hills_visible && bg_alpha_far[6] > 0.0 && world.surface_bg_style(4) == 3 {
            if let Some(far) = sky.hallow3_far {
                draw_bg_layer(
                    r,
                    camera,
                    zoom,
                    screen,
                    &far,
                    2.0,
                    0.15,
                    step1_top
                        + layer_y_offset(246),
                    false,
                    tint,
                    bg_alpha_far[6],
                );
            }
        }
    }

    // `DrawClouds_Closer` (`Main.cs:61340-61358`): `cY = y * (screenHeight / 600)
    // + bgTopY + 150`. `bgTopY` here is whichever value the last writer left: the
    // mountain Step1 when parallax is on (`Main.cs:61487`), else the plain
    // `bgTopY` of `Main.cs:60996` — the storm banks' own `bgTopY`
    // (`Main.cs:61067`) is overwritten by Step1 before this pass runs.
    // Step1's closing `DrawToDepth(5f)` (`Main.cs:61557`) runs before this
    // pass: the mid-depth entities draw between the mountain rows and the
    // closer clouds. It is the LAST statement of Step1 and sits after the
    // function's own `screenPosition.Y < worldSurface*16 + 16` early return
    // (`:61502-61505`), so it needs BOTH the step gate and that +16 px gate
    // (`a17-sky-07-4`).
    if mountains_block && view_top < world_surface_px + TILE_PX {
        let band_max = *amb_last;
        crate::ambience::draw_range_min(r, ambience, lookups, &amb_ctx, 5.0, amb_last);
        // W4-c39: the party balloons' mid band rides the same boundary.
        draw_party_band(r, 5.0, &mut party_last);
        if let Some(ss) = slime_sky {
            ss.draw_band(
                r,
                &sky.slime_sky,
                camera,
                zoom,
                screen,
                origin,
                sky_color,
                5.0,
                band_max,
                game_menu,
            );
        }
        // The C# `DrawToDepth(5f)` walks every active sky (`SkyManager.cs:62-68`),
        // including `LanternSky` (depth up to 6.0): its (5.0, 6.667] band draws
        // here, between the Step1 mountains and the closer clouds.
        draw_lantern_band(r, 5.0, &mut lantern_last);
    }
    if cloud_block {
        // `bgTopY` as Step1 (`Main.cs:61487`) or the plain head (`:60996`)
        // leaves it; the pass adds its own `-50 + 200`.
        let closer_bg_top = if background_enabled {
            step1_top
        } else {
            magic * 1200.0 + 1190.0 + sc_adj
        };
        draw_cloud_pass(
            r,
            camera,
            zoom,
            screen,
            cloud_field,
            cloud_scale,
            lookups,
            sky_color,
            2,
            |y| cloud_closer_cy(y, screen_logical.y, closer_bg_top),
            atmo,
            global_cloud_alpha,
        );
    }

    // `Main.cs:61119-61163`: the hallow "holy tiles" pair, drawn after
    // `DrawClouds_Closer` and before Step2 (inside the outer `!drunk && flag &&
    // +10-tiles` block and `BackgroundEnabled`). `bgLoops` is the value
    // `BackMountainsStep1` left (`screenWidth / (1024*2) + 2`).
    if mountains_block && metrics.holy_tile_count > 0 {
        // `Main.screenWidth` (logical) / `bgWidthScaled` (2048) + 2
        // (`Main.cs:61497`); `screen.x` is the backbuffer width.
        let step1_loops = ((screen_logical.x as i32) / 2048) + 2;
        draw_hallow_holy_pair(
            r,
            camera,
            zoom,
            screen,
            world,
            sky,
            magic,
            sc_adj,
            mountain_hack,
            view_top,
            world_surface_px,
            step1_loops,
            tint,
            metrics,
            game_menu,
        );
    }

    // `DrawSurfaceBG_BackMountainsStep2`: near mountains. The sprite scale and
    // parallax are the shared leftovers from the near-hill setup: `2.3/0.20`
    // only when forest set 1 has a live near sheet (`treeMntBGSet1[1] > -1`),
    // otherwise `BackMountainsStep1`'s `2.0/0.15` (`Main.cs:61165-61184`).
    // Vanilla order: forest set 1 (0), desert (1), ocean (`Main.oceanBG`
    // from `setBG(7)`, 3), snow (4, `Main.snowMntBG[1]`), then forest sets
    // 2-4 (10/11/12) — the C# walks 0..6 first and the three extra forest
    // slots last (`Main.cs:61574-61641`).
    let near_hill_set1 = forest_hills[0][1] > -1;
    // `Main.cs:61171-61178` / `:61490`: Step2 reads the static `bgWidthScaled`
    // the near-forest gate computed from `backgroundWidth[treeMntBGSet1[1]]`
    // (at `1.15f * num4` == `step2_scale`), else Step1's `(int)(1024f * 2)`.
    let step2_phase_width = if near_hill_set1 {
        forest_hill_tex(sky, 0, 1, forest_hills).map_or(1024.0, |t| t.w)
    } else {
        1024.0
    };
    // `Main.cs:61179-61182`: the near-forest gate bumps `bgLoops` by one when
    // the set-1 near sheet is `Background_172`.
    let step2_extra = u8::from(near_hill_set1 && forest_hills[0][1] == 172);
    let (step2_scale, step2_parallax, step2_top) = if game_menu && background_enabled {
        // `Main.cs:61562-61566`: Step2 overwrites `bgTopY` with
        // `230 + pushBGTopHack` in the front end; the scale/parallax keep the
        // Step1 / `treeMntBGSet1` gate leftovers. B09.
        let (scale, parallax) = if near_hill_set1 { (2.3, 0.20) } else { (2.0, 0.15) };
        (scale, parallax, 230.0 + mountain_hack)
    } else if near_hill_set1 {
        // `Main.cs:61165-61184`: the gate installs these shared values before
        // the `BackgroundEnabled` check (`:61185`), so it wins over Step1.
        (2.3, 0.20, magic * 1400.0 + 1260.0 + sc_adj + mountain_hack)
    } else if background_enabled {
        // `Main.cs:61487-61490`: Step1's leftovers when the gate is skipped.
        (2.0, 0.15, magic * 1300.0 + 1090.0 + sc_adj + mountain_hack)
    } else {
        // Step1 never ran either; the closest-cloud pass sees the plain head
        // `bgTopY` (`Main.cs:60996`).
        (2.0, 0.15, magic * 1200.0 + 1190.0 + sc_adj)
    };
    // A07-0226 / `Main.cs:61568` (`DrawSurfaceBG_BackMountainsStep2`) calls
    // `UpdateOceanWaterLineForAmbience` (`Main.cs:61644-61663`), setting
    // `AmbientSkyDrawCache.OceanLineInfo = (bgTopY + GetLayerYOffset(oceanBG)
    // + num2 * bgScale, bgAlphaFarBackLayer[3])`; the fading ambience
    // entities read it in `GetColor` (`AmbientSky.cs:76-85`, `:165-168`).
    // Step2 is reached only through `if (BackgroundEnabled)` (`:61185-61187`)
    // inside the `!drunkWorldGen && flag && +10-tile` block
    // (`mountains_block`), so the update stays inside that gate: with
    // backgrounds off C# never runs Step2 and leaves the cache untouched (the
    // port's per-draw `amb_ctx` keeps its initial `(0.0, 0.0)`, no ocean fade,
    // rather than recomputing from the plain head `step2_top`).
    let ocean_bg = world.ocean_bg();
    if mountains_block {
        amb_ctx.ocean_line.set((
            step2_top
                + layer_y_offset(ocean_bg)
                + crate::render::bg::ocean_water_line_offset(ocean_bg) * step2_scale,
            bg_alpha_far[3],
        ));
        // Step2's own `+16 px` gate (`Main.cs:61570-61573`), like Step1's.
        let hills_visible = view_top < world_surface_px + TILE_PX;
        // `Main.cs:61562-61566`: the front end sets `bgStartX -= 500` once for
        // every Step2 row (`DrawSurfaceBG_DrawBackMountainsLayer` reads the
        // shared static at `:61413`).
        let step2_x_shift = if game_menu { -500.0 } else { 0.0 };
        if hills_visible && far_forest > 0.0 {
            if let Some(near) = forest_hill_tex(sky, 0, 1, forest_hills) {
                draw_bg_layer_x(
                    r,
                    camera,
                    zoom,
                    screen,
                    &near,
                    step2_scale,
                    step2_parallax,
                    step2_top
                        + layer_y_offset(forest_hills[0][1]),
                    false,
                    tint,
                    far_forest,
                    step2_x_shift,
                    step2_phase_width,
                    step2_extra,
                );
            }
        }
        // Step2's desert row skips `Background_22` for desertBG == 4
        // (`Main.cs:61585-61588`), like Step1's 23.
        if hills_visible && far_desert > 0.0 && world.surface_bg_style(6) != 4 {
            if let Some(near) = sky.desert_near_mnt {
                draw_bg_layer_x(
                    r,
                    camera,
                    zoom,
                    screen,
                    &near,
                    step2_scale,
                    step2_parallax,
                    step2_top,
                    false,
                    tint,
                    far_desert,
                    step2_x_shift,
                    step2_phase_width,
                    step2_extra,
                );
            }
        }
        // `Main.cs:61590-61593`: far slot 2 (corruption) draws `Background_25`
        // between the desert and ocean rows.
        if hills_visible && bg_alpha_far[2] > 0.0 {
            if let Some(near) = sky.evil_near {
                draw_bg_layer_x(
                    r,
                    camera,
                    zoom,
                    screen,
                    &near,
                    step2_scale,
                    step2_parallax,
                    step2_top
                        + layer_y_offset(25),
                    false,
                    tint,
                    bg_alpha_far[2],
                    step2_x_shift,
                    step2_phase_width,
                    step2_extra,
                );
            }
        }
        if hills_visible && far_ocean > 0.0 {
            if let Some(sea) = sky.ocean {
                // `DrawSurfaceBG_DrawBackMountainsLayer(Main.oceanBG)`
                // (`Main.cs:61595-61598`): the ocean sheet's `GetLayerYOffset`
                // (283: -800, 332/340: -25) shifts its top like every other
                // Step2 row.
                draw_bg_layer_x(
                    r,
                    camera,
                    zoom,
                    screen,
                    &sea,
                    step2_scale,
                    step2_parallax,
                    step2_top
                        + layer_y_offset(world.ocean_bg()),
                    false,
                    tint,
                    far_ocean,
                    step2_x_shift,
                    step2_phase_width,
                    step2_extra,
                );
            }
        }
        if hills_visible && far_snow > 0.0 {
            if let Some(near) = sky.snow_near {
                draw_bg_layer_x(
                    r,
                    camera,
                    zoom,
                    screen,
                    &near,
                    step2_scale,
                    step2_parallax,
                    step2_top
                        + layer_y_offset(world.snow_mountains()[1]),
                    false,
                    tint,
                    far_snow,
                    step2_x_shift,
                    step2_phase_width,
                    step2_extra,
                );
            }
        }
        // `Main.cs:61605-61612`: far slot 5 (crimson) draws `Background_42`
        // unless `crimsonBG == 5`; far slot 6 draws `Background_247` when
        // `hallowBG == 3`.
        if hills_visible && bg_alpha_far[5] > 0.0 && world.surface_bg_style(5) != 5 {
            if let Some(near) = sky.crimson_near {
                draw_bg_layer_x(
                    r,
                    camera,
                    zoom,
                    screen,
                    &near,
                    step2_scale,
                    step2_parallax,
                    step2_top
                        + layer_y_offset(42),
                    false,
                    tint,
                    bg_alpha_far[5],
                    step2_x_shift,
                    step2_phase_width,
                    step2_extra,
                );
            }
        }
        if hills_visible && bg_alpha_far[6] > 0.0 && world.surface_bg_style(4) == 3 {
            if let Some(near) = sky.hallow3_near {
                draw_bg_layer_x(
                    r,
                    camera,
                    zoom,
                    screen,
                    &near,
                    step2_scale,
                    step2_parallax,
                    step2_top
                        + layer_y_offset(247),
                    false,
                    tint,
                    bg_alpha_far[6],
                    step2_x_shift,
                    step2_phase_width,
                    step2_extra,
                );
            }
        }
        // W4-g70: forest sets 2-4's near hills (`Main.cs:61618-61641`), each
        // gated on its own far alpha and `treeMntBGSetN[1] > -1`.
        for n in 1..4 {
            let alpha = bg_alpha_far[forest_far_slot(n)];
            if hills_visible && alpha > 0.0 && forest_hills[n][1] > -1 {
                if let Some(near) = forest_hill_tex(sky, n, 1, forest_hills) {
                    draw_bg_layer_x(
                        r,
                        camera,
                        zoom,
                        screen,
                        &near,
                        step2_scale,
                        step2_parallax,
                        step2_top
                            + layer_y_offset(forest_hills[n][1]),
                        false,
                        tint,
                        alpha,
                        step2_x_shift,
                        step2_phase_width,
                        step2_extra,
                    );
                }
            }
        }
    }

    // `DrawClouds_Closest` (`Main.cs:61320-61337`): `cY = y * (screenHeight /
    // 600) - 100 + bgTopY * 1.01 - 150`, with `bgTopY` the shared leftover from
    // the near-hill setup (`Main.cs:61183`, only when forest set 1 is live) or,
    // otherwise, Step1's (`:61487`) or the plain head's (`:60996`) value.
    if cloud_block {
        // `Main.cs:61183`/`:61322`: the closest clouds read the shared `bgTopY`
        // the near-hill setup left (or Step1's / the plain head's) — the same
        // value `step2_top` already resolves.
        let closest_bg_top = step2_top;
        draw_cloud_pass(
            r,
            camera,
            zoom,
            screen,
            cloud_field,
            cloud_scale,
            lookups,
            sky_color,
            3,
            |y| cloud_closest_cy(y, screen_logical.y, closest_bg_top),
            atmo,
            global_cloud_alpha,
        );
    }
    horizon_layer(r, 2); // `:61191` — after `DrawClouds_Closest`

    // Front layer loop (`Main.DrawSurfaceBG` 61198): forest (0), desert (2), snow (7).
    // Each layer draws with `ColorOfSurfaceBackgroundsBase * bgAlphaFrontLayer[i]`.
    // Each active biome's row chain emits its own `DrawToDepth(1f/parallax)`
    // boundaries (`Main.cs:61304+`); the pass threads the tracker so a second
    // cross-fading biome's boundaries no-op like the original's.
    //
    // W4-g72 closeout SURFACE-OWNERSHIP cross-note (g71 owns the surface
    // draw-tables): the five v16-owned variants below (corrupt/jungle/hallow/
    // crimson/mushroom) read `world.*_bg()` → `surface_bg_texture_ids`
    // (`WorldGen.setBG` slots 1/2/4/5/8) — the g71-shape style→ids expansion,
    // already live. The forest/desert/snow/ocean chains are STYLE-0 PINNED
    // here (`[50,51,52]` / `[21,20,-1]` / `[37,38,39]` / `Background_28`):
    // their style tables (`SetForestBGSet` slots 0/10/11/12, `setBG` 3/6/7)
    // are g70/g71's to port — g71's draw-side reads `world.forest_bg(n)` /
    // `desert_bg_set()[0]` / `snow_bg()` / `ocean_bg()` (its sky.rs), so this
    // lane does NOT re-port them; the pins lift to those reads at the merge.
    // See docs/research/64c + ANALYSIS "The surface-bg draw ownership".
    let mut amb_pass = front_flag.then_some(crate::render::bg::AmbiencePass {
        entities: ambience,
        lookups,
        ctx: &amb_ctx,
        last: amb_last,
        // W4-c39: the party sky's band state threads the front-row chain
        // (the f40 `lantern_sky`/`lantern_last` shape).
        event_skies,
        party_last: &mut party_last,
        party_surface_px: surface_px,
        party_game_menu: game_menu,
        slime_sky,
        lantern_sky,
        lantern_last: &mut lantern_last,
        global_time,
    });
    if front_flag {
        // `pushBGTopHack` for the front loop is `top_hack - 180`
        // (`Main.cs:60970-61022`, `:61014`, `:61194`); the seed overrides ride it.
        let hack = front_hack;
        // Dispatch order is the C# `l` loop's (`Main.cs:61198-61274`).

        // `DrawSurfaceBG_Forest` (`Main.cs:62955`) for tree set 1
        // (`Main.treeBGSet1`, `World.forest_bg_styles[0]`): the row bases,
        // per-id overrides, top rewrites/nudges and the 51/54 mirror ride
        // `forest_layers`; the 173 row swaps its drawn sheet to the
        // `251 + counter/10 % 4` frame (`:61373`).
        let forest_ids = world.forest_bg(0).1;
        let frame_173 = sky.forest_173_frames[(forest_173_frame_id(counter) - 251) as usize];
        let forest = forest_layers(forest_ids, sky.forest_sets[0], hack, frame_173, game_menu);
        draw_front_trees(
            r,
            camera,
            zoom,
            screen,
            &forest,
            front_forest,
            magic,
            sc_adj,
            tint,
            counter,
            amb_pass.as_mut(),
            false,
            front_rows_visible,
        );
        // `DrawSurfaceBG_DrawChangeOverlay(0)` (`Main.cs:61206`), gated like the
        // row on `bgAlphaFrontLayer[l] > 0`.
        if front_forest > 0.0 {
            draw_change_overlay(r, camera, zoom, screen, flash_power[0]);
        }

        // `DrawSurfaceBG_Corrupt` (`Main.cs:62791-62900`). Row 1 is mirrored; the
        // `ids[0] == 56` nudge (`:62810`, `:62881`) applies to every row and reads
        // row 0's id, not the row's own. The front-end rewrite sits BETWEEN the
        // offsets and the 56 nudge (`:62806`).
        let corrupt_ids = world.corrupt_bg();
        let mut corrupt = front_layers(
            corrupt_ids,
            [
                (1.25, 0.40, 1800.0, 1500.0),
                (1.31, 0.43, 1950.0, 1750.0),
                (1.34, 0.49, 2100.0, 2000.0),
            ],
            sky.corrupt_layers,
            hack,
        );
        menu_front_rows(
            &mut corrupt,
            game_menu,
            hack,
            [320.0, 400.0, 480.0],
            [0.0, -80.0, -120.0],
        );
        let nudge = if corrupt_ids[0] == 56 { -100.0 } else { 0.0 };
        let corrupt: [FrontLayer; 3] = std::array::from_fn(|i| FrontLayer {
            top: corrupt[i].top + nudge,
            flip: i == 1,
            ..corrupt[i]
        });
        draw_front_trees(
            r,
            camera,
            zoom,
            screen,
            &corrupt,
            bg_alpha_front[1],
            magic,
            sc_adj,
            tint,
            counter,
            amb_pass.as_mut(),
            false,
            front_rows_visible,
        );
        // `DrawSurfaceBG_DrawChangeOverlay(4)` (`Main.cs:61227`).
        if bg_alpha_front[1] > 0.0 {
            draw_change_overlay(r, camera, zoom, screen, flash_power[4]);
        }

        // `DrawSurfaceBG_Desert` (`Main.cs:62701-62780`) on
        // `Main.desertBackgroundSet.Pure.Backgrounds`: rows gated on `id > 0`,
        // parallax 0.37/0.49, scale 1.25/1.34, tops 1750/2150 — the oasis
        // style 4 adds a third row (250) and `SetBackgroundOffsets` replaces
        // all three rows' magic numbers (`:62066-62116`).
        //
        // `a17-sky-08-2`: row 0 phases and strides on the FLOAT
        // `num = (float)backgroundWidth[id] * bgScale` (`Main.cs:62711-62713`,
        // `:62723`), while every other `front_layers` row goes through
        // `bg::draw_tiled`, which truncates `stride` (`sw as i32 as f32`) and
        // `half` (`stride as i32 / 2`) to int; the C# truncates only rows 1/2
        // via `bgWidthScaled` (`:62735`, `:62762`). `FrontLayer::float_stride`
        // (set below) opts row 0 into the float path.
        let desert_ids = world.desert_bg_set()[0];
        let mut desert = front_layers(
            desert_ids,
            [
                (1.25, 0.37, 1800.0, 1750.0),
                (1.34, 0.49, 2100.0, 2150.0),
                (1.34, 0.49, 2100.0, 2150.0),
            ],
            [sky.desert_far, sky.desert_near, sky.desert_third],
            hack,
        );
        // `Main.cs:62711-62713`: desert row 0 keeps the FLOAT
        // `num = (float)backgroundWidth[id] * bgScale` for its phase and
        // half-stride (`:62723` steps by `num` too); rows 1/2 truncate via
        // `bgWidthScaled` (`:62735`, `:62762`). a17-sky-08-2.
        desert[0].float_stride = true;
        // `:62714`/`:62738`/`:62765`: the front-end layout is 320/480/480 with
        // `bgStartX -= 120` on rows 1/2.
        menu_front_rows(
            &mut desert,
            game_menu,
            hack,
            [320.0, 480.0, 480.0],
            [0.0, -120.0, -120.0],
        );
        draw_front_trees(
            r,
            camera,
            zoom,
            screen,
            &desert,
            front_desert,
            magic,
            sc_adj,
            tint,
            counter,
            amb_pass.as_mut(),
            false,
            front_rows_visible,
        );
        // `DrawSurfaceBG_DrawChangeOverlay(9)` (`Main.cs:61233`).
        if front_desert > 0.0 {
            draw_change_overlay(r, camera, zoom, screen, flash_power[9]);
        }

        // `DrawSurfaceBG_Jungle` (`Main.cs:62610-62693`): `GetLayerYOffset`
        // (`:61419`) applies to every row, plus the per-row `59/60/61` nudges;
        // the front-end rewrite (`:62622`, `:62653`, `:62681`) sits between the
        // offsets and those nudges. Row 1 is mirrored.
        let jungle_ids = world.jungle_bg();
        let mut jungle = front_layers(
            jungle_ids,
            [
                (1.25, 0.40, 1800.0, 1660.0),
                (1.31, 0.43, 1950.0, 1840.0),
                (1.34, 0.49, 2100.0, 2060.0),
            ],
            sky.jungle_layers,
            hack,
        );
        menu_front_rows(
            &mut jungle,
            game_menu,
            hack,
            [320.0, 400.0, 480.0],
            [0.0, -80.0, -120.0],
        );
        let jungle: [FrontLayer; 3] = std::array::from_fn(|i| {
            let nudge = match (i, jungle_ids[i]) {
                (0, 59) => -200.0,
                (1, 60) => -175.0,
                (2, 61) => -150.0,
                _ => 0.0,
            };
            FrontLayer {
                // `:62613-62616`: the ×2 runs before `SetBackgroundOffsets`, so
                // a tabled id's scale ends un-multiplied (`a17-sky-08-1`).
                scale: jungle_row_scale(jungle_ids[i], jungle[i].scale),
                top: jungle[i].top + nudge + layer_y_offset(jungle_ids[i]),
                flip: i == 1,
                ..jungle[i]
            }
        });
        draw_front_trees(
            r,
            camera,
            zoom,
            screen,
            &jungle,
            bg_alpha_front[3],
            magic,
            sc_adj,
            tint,
            counter,
            amb_pass.as_mut(),
            false,
            front_rows_visible,
        );
        // `DrawSurfaceBG_DrawChangeOverlay(5)` (`Main.cs:61239`), then the
        // `l == 4` only-overlay arm (`Main.cs:61241-61244`, area 10).
        if bg_alpha_front[3] > 0.0 {
            draw_change_overlay(r, camera, zoom, screen, flash_power[5]);
        }
        if bg_alpha_front[4] > 0.0 {
            draw_change_overlay(r, camera, zoom, screen, flash_power[10]);
        }

        // `DrawSurfaceBG_GoodEvilDesert` (`Main.cs:62550-62608`, dispatch
        // `:61245-61249`): front styles 5/14/13 draw the Corrupt/Crimson/
        // Hallow desert variant when its set `HasAny`, else the 26/27
        // fallback dunes. The variant arm reuses `DrawSurfaceBG_Desert`
        // verbatim; the fallback is the same two-row shape with the classic
        // magic numbers (no `SetBackgroundOffsets` call — 26/27 are not in
        // the table).
        let desert_set = world.desert_bg_set();
        // The C# walks `l` ascending (`Main.cs:61198`), so style 5 draws here
        // (before hallow/forest) while the 13/14 desert arms draw after the
        // forest sets 2-4 (see the second loop below). Only one alpha is
        // non-zero at a time in practice, but the order is kept verbatim.
        for (style, variant) in [(5usize, 1usize)] {
            let alpha = bg_alpha_front[style];
            if alpha <= 0.0 {
                continue;
            }
            let rows = desert_set[variant];
            let d = good_evil_desert_layers(
                rows,
                tr_core::world::desert_variant_has_any(rows),
                [
                    sky.desert_variants[variant - 1][0],
                    sky.desert_variants[variant - 1][1],
                    sky.desert_variants[variant - 1][2],
                ],
                [sky.desert_fallback[0], sky.desert_fallback[1]],
                hack,
                game_menu,
            );
            draw_front_trees(
                r,
                camera,
                zoom,
                screen,
                &d,
                alpha,
                magic,
                sc_adj,
                tint,
                counter,
                amb_pass.as_mut(),
                false,
                front_rows_visible,
            );
            // `DrawSurfaceBG_DrawChangeOverlay(9)` (`Main.cs:61248`, and the
            // same call for the l == 13/14 arms).
            draw_change_overlay(r, camera, zoom, screen, flash_power[9]);
        }

        // `DrawSurfaceBG_Hallow` (`Main.cs:62459-62548`): the rows are gated on
        // `id > 0` (`:62461`, `:62489`, `:62518`) — no style table yields 0, so
        // the `Option` guard is equivalent; the first row's `SkyManager`
        // boundary is `1.2f / parallax` (`:62470`).
        let mut hallow = front_layers(
            world.hallow_bg(),
            [
                (1.25, 0.40, 1800.0, 1500.0),
                (1.31, 0.43, 1950.0, 1750.0),
                (1.34, 0.49, 2100.0, 2000.0),
            ],
            sky.hallow_layers,
            hack,
        );
        // `:62472-62534`: the front-end layout 320/400/480 (+ the -80/-120
        // `bgStartX` shifts on rows 1/2).
        menu_front_rows(
            &mut hallow,
            game_menu,
            hack,
            [320.0, 400.0, 480.0],
            [0.0, -80.0, -120.0],
        );
        let hallow = [
            FrontLayer {
                // `1.2f / this.bgParallax` runs *after* `SetBackgroundOffsets`, so
                // the divisor is the overridden parallax.
                depth: 1.2 / hallow[0].parallax as f32,
                ..hallow[0]
            },
            hallow[1],
            hallow[2],
        ];
        draw_front_trees(
            r,
            camera,
            zoom,
            screen,
            &hallow,
            bg_alpha_front[6],
            magic,
            sc_adj,
            tint,
            counter,
            amb_pass.as_mut(),
            false,
            front_rows_visible,
        );
        // `DrawSurfaceBG_DrawChangeOverlay(7)` (`Main.cs:61254`).
        if bg_alpha_front[6] > 0.0 {
            draw_change_overlay(r, camera, zoom, screen, flash_power[7]);
        }

        // `DrawSurfaceBG_Snow` (`Main.cs:61984-62053`) on `Main.snowBG`: rows
        // gated on `id >= 0` (styles 2/3/4 are all -1 — the mountains carry
        // the biome alone), same parallax/scale/top as the forest, no layer
        // mirrored, `GetLayerYOffset` on every row (263: -700). The C# body
        // has NO trailing `DrawToDepth(1f)` (that close is Mushroom's,
        // `:61868`); the stratum waits for the `DrawRemainingDepth` flush
        // (`Main.cs:61302`).
        let snow_ids = world.snow_bg();
        let mut snow = front_layers(
            snow_ids,
            [
                (1.25, 0.40, 1800.0, 1500.0),
                (1.31, 0.43, 1950.0, 1750.0),
                (1.34, 0.49, 2100.0, 2000.0),
            ],
            sky.snow_trees,
            hack,
        );
        // `:61997-62053`: the front-end rewrite lands BEFORE the per-row
        // `GetLayerYOffset` (`:62001`/`:62027`/`:62055`) — `a17-sky-07-2`.
        menu_front_rows(
            &mut snow,
            game_menu,
            hack,
            [320.0, 400.0, 480.0],
            [0.0, -80.0, -120.0],
        );
        let snow: [FrontLayer; 3] = std::array::from_fn(|i| FrontLayer {
            top: snow[i].top + layer_y_offset(snow_ids[i]),
            ..snow[i]
        });
        draw_front_trees(
            r,
            camera,
            zoom,
            screen,
            &snow,
            front_snow,
            magic,
            sc_adj,
            tint,
            counter,
            amb_pass.as_mut(),
            false,
            front_rows_visible,
        );
        // `DrawSurfaceBG_DrawChangeOverlay(6)` (`Main.cs:61260`).
        if front_snow > 0.0 {
            draw_change_overlay(r, camera, zoom, screen, flash_power[6]);
        }

        // `DrawSurfaceBG_Crimson` (`Main.cs:61871-61982`): rows gated on
        // `id > -1`. Row 0 nudges for 105/174; row 2 shifts `175` left by 1000,
        // up by 400 and adds one tile (`:61969-61974`).
        let crimson_ids = world.crimson_bg();
        let crimson = front_layers(
            crimson_ids,
            [
                (1.25, 0.40, 1800.0, 1500.0),
                (1.31, 0.43, 1950.0, 1750.0),
                (1.34, 0.49, 2100.0, 2000.0),
            ],
            sky.crimson_layers,
            hack,
        );
        let crimson: [FrontLayer; 3] = std::array::from_fn(|i| {
            let (mut top, mut k, mut x_shift, mut extra) =
                (crimson[i].top, crimson[i].k, 0.0, 0);
            // `:61888-61895`: the `105`/`174` nudges run BEFORE the front-end
            // rewrite, which then REPLACES `bgTopY` wholesale.
            match (i, crimson_ids[i]) {
                (0, 105) => top += 50.0,
                (0, 174) => top -= 350.0,
                _ => {}
            }
            // `:61896-61899`, `:61928-61932`, `:61959-61963`: `if (gameMenu)`
            // sets `bgTopY = 320/400/480 + pushBGTopHack` (discarding the
            // `backgroundTopMagicNumber * k` term, so `k` is zeroed: c2070)
            // and shifts `bgStartX` by 0/-80/-120 (`a17-sky-07-1`).
            if game_menu {
                const TOPS: [f32; 3] = [320.0, 400.0, 480.0];
                const SHIFTS: [f32; 3] = [0.0, -80.0, -120.0];
                top = TOPS[i] + hack;
                k = 0.0;
                x_shift = SHIFTS[i];
            }
            // `:61969-61974`: the `175` row's `-1000`/`-400`/`bgLoops++` lands
            // AFTER the menu rewrite (`bgStartX -= …` accumulates).
            if i == 2 && crimson_ids[i] == 175 {
                x_shift -= 1000.0;
                top -= 400.0;
                extra = 1;
            }
            FrontLayer {
                top,
                k,
                x_shift,
                extra,
                ..crimson[i]
            }
        });
        draw_front_trees(
            r,
            camera,
            zoom,
            screen,
            &crimson,
            bg_alpha_front[8],
            magic,
            sc_adj,
            tint,
            counter,
            amb_pass.as_mut(),
            false,
            front_rows_visible,
        );
        // `DrawSurfaceBG_DrawChangeOverlay(8)` (`Main.cs:61266`).
        if bg_alpha_front[8] > 0.0 {
            draw_change_overlay(r, camera, zoom, screen, flash_power[8]);
        }

        // `DrawSurfaceBG_Mushroom` (`Main.cs:61665-61869`): the only chain that
        // recolours each row. `num5` is a fresh `Main.rand.Next(28, 42)` per row
        // (`:61681`, `:61746`, `:61809`); the port derives it from the frame
        // counter instead of consuming `Main.rand`, so the draw path stays out of
        // the sim's RNG streams (documented in `docs/ANALYSIS.md`; A07-0108
        // keeps that documented deviation).
        let mushroom_alpha = bg_alpha_front[9];
        let mut mushroom = front_layers(
            world.mushroom_bg(),
            [
                (1.25, 0.40, 1800.0, 1400.0),
                (1.32, 0.43, 1950.0, 1675.0),
                (1.36, 0.49, 2100.0, 1950.0),
            ],
            sky.mushroom_layers,
            hack,
        );
        // `:61726-61854`: the front end rewrites each row's top to
        // 320/400/480 (+hack) and shifts rows 1/2 by -80/-120
        // (`a17-sky-06-2` / `a17-sky-08-3`).
        menu_front_rows(
            &mut mushroom,
            game_menu,
            hack,
            [320.0, 400.0, 480.0],
            [0.0, -80.0, -120.0],
        );
        // (row tint `Vector3 * 3f`, row `num`, the `num5` divisor)
        let glow = [
            ([0.1, 0.15, 0.3], 0.5, 5000.0),
            ([0.1, 0.175, 0.3], 0.625, 5000.0),
            ([0.125, 0.2, 0.3], 0.75, 3000.0),
        ];
        for (i, (rgb, mul, divisor)) in glow.into_iter().enumerate() {
            // One `Main.rand.Next(28, 42)` per row; the port derives it from the
            // frame counter and the row index so the draw stays deterministic.
            let mut seed = (counter as u64).wrapping_mul(3).wrapping_add(i as u64);
            let rand = 28 + (next_rand(&mut seed) % 14) as i32;
            let num5 = rand as f32 * 0.001 + (270.0 - mouse_text_color as f32) / divisor;
            let rgb = [rgb[0] * 3.0, rgb[1] * 3.0, rgb[2] * 3.0];
            mushroom[i].tint = Some(mushroom_tint(tint, mushroom_alpha, mul, rgb, num5));
        }
        draw_front_trees(
            r,
            camera,
            zoom,
            screen,
            &mushroom,
            mushroom_alpha,
            magic,
            sc_adj,
            tint,
            counter,
            amb_pass.as_mut(),
            true,
            front_rows_visible,
        );
        // `DrawSurfaceBG_DrawChangeOverlay(11)` (`Main.cs:61272`).
        if bg_alpha_front[9] > 0.0 {
            draw_change_overlay(r, camera, zoom, screen, flash_power[11]);
        }

        // W4-g70: `DrawSurfaceBG_Forest` for tree sets 2-4 — the `l` loop's
        // 10/11/12 arms (`Main.cs:61208-61222`), which run AFTER mushroom
        // (`l == 9`) in the 0..15 walk, each followed by its
        // `DrawChangeOverlay(1..3)`. Same chain as set 1.
        for n in 1..4 {
            let ids = world.forest_bg(n).1;
            let rows = forest_layers(ids, sky.forest_sets[n], hack, frame_173, game_menu);
            let alpha = bg_alpha_front[forest_far_slot(n)];
            draw_front_trees(
                r,
                camera,
                zoom,
                screen,
                &rows,
                alpha,
                magic,
                sc_adj,
                tint,
                counter,
                amb_pass.as_mut(),
                false,
                front_rows_visible,
            );
            if alpha > 0.0 {
                draw_change_overlay(r, camera, zoom, screen, flash_power[n]);
            }
        }

        // `DrawSurfaceBG_GoodEvilDesert`'s `l == 13/14` arms (`Main.cs:61245-
        // 61249`) sit AFTER the forest sets 2-4 in the ascending walk, not
        // next to style 5. Same body as the style-5 loop above.
        for (style, variant) in [(13usize, 3usize), (14, 2)] {
            let alpha = bg_alpha_front[style];
            if alpha <= 0.0 {
                continue;
            }
            let rows = desert_set[variant];
            let d = good_evil_desert_layers(
                rows,
                tr_core::world::desert_variant_has_any(rows),
                [
                    sky.desert_variants[variant - 1][0],
                    sky.desert_variants[variant - 1][1],
                    sky.desert_variants[variant - 1][2],
                ],
                [sky.desert_fallback[0], sky.desert_fallback[1]],
                hack,
                game_menu,
            );
            draw_front_trees(
                r,
                camera,
                zoom,
                screen,
                &d,
                alpha,
                magic,
                sc_adj,
                tint,
                counter,
                amb_pass.as_mut(),
                false,
                front_rows_visible,
            );
            draw_change_overlay(r, camera, zoom, screen, flash_power[9]);
        }
    }
    horizon_layer(r, 3); // `:61277` — after the front-layer loop

    // `Main.cs:61282-61299`: `DrawSurfaceBG_GetFogPower()` = `max(cloudAlpha,
    // GraveyardVisualIntensity * 0.92)`. When it is positive and the view is
    // near the surface, `TextureAssets.Background[49]` tiles over the horizon
    // with `ColorOfTheSkies * power * atmo`.
    //
    // NOTE (do not "simplify"): `tint` here is the `atmo`-dimmed sky colour
    // (`draw.rs`'s `atmo_dim_sky`, = `Main.ColorOfTheSkies` AFTER
    // `UpdateAtmosphereTransparencyToSkyColor`, `Main.cs:63687/64901-64926`).
    // C# then multiplies that already-dimmed colour by `atmo` again at
    // `:61295`, so this is a faithful atmo² on the fog, not a double-apply bug.
    let fog_power = fog_power(cloud_alpha, graveyard);
    // `Main.cs:61283` — the fog pass is `!Main.gameMenu`-guarded; the
    // port drew it on front screens too (`a17-sky-03-1`).
    if !game_menu && should_draw_surface && fog_power > 0.0 && view_top < world_surface_px + TILE_PX {
        if let Some(fog) = sky.fog {
            // `Main.cs:61296` `Math.Max(screenHeight + 210, value.Height)`:
            // both operands are logical px (int `screenHeight`, the sheet
            // height), lifted to the framebuffer class `push_screen` expects (B2).
            let height = (screen_logical.y + 210.0).max(fog.h) * zoom;
            // `:61290`: the fog re-derives `bgTopY` with the raw formula — it
            // has no `gameMenu || netMode == 2` pin there (only the DoDraw
            // head `:63746-63749` pins it; this block is already `!game_menu`),
            // so a host's fog stays camera-anchored while the head is 0
            // (A06-0040).
            let fog_top = tr_core::sky::sky_bg_top_y(view_top, world.world_surface) as f32;
            let sky_bytes = [
                (tint[0] * 255.0) as i32 as u8,
                (tint[1] * 255.0) as i32 as u8,
                (tint[2] * 255.0) as i32 as u8,
                255,
            ];
            let fog_tint = to_tint(mul_byte(mul_byte(sky_bytes, fog_power), atmo));
            // `Main.cs:61287`: `bgLoops = screenWidth / backgroundWidth[background] + 2`.
            // `background` is declared default 0 and reset `background = 0`
            // (`:49598`) with no other write, so this reads `backgroundWidth[0]`
            // = `Background_0`'s 48 px (`AssetInitializer.cs:727`,
            // `LoadBackground` `:60679-60685`), NOT the last biome sheet's
            // width (`a17-sky-08-7`); the per-copy stride stays the fog sheet's
            // own width (`:61297`).
            let loops = sky_sheet_loops(screen_logical.x);
            for m in 0..loops {
                let x = fog.w * m as f32 * zoom;
                push_screen(
                    r,
                    camera,
                    zoom,
                    screen,
                    [x, fog_top * zoom],
                    [fog.w * zoom, height],
                    fog.uv,
                    fog_tint,
                );
            }
        }
    }

    // `Main.cs:61300-61303`: `if (!mapFullscreen) { SkyManager.Instance.DrawRemainingDepth(...); }`.
    // The flush is the last thing `DrawSurfaceBG` does, so skip it (and the
    // party/slime/sandstorm/lantern remainder bands) under the fullscreen map.
    if map_fullscreen {
        return;
    }

    // `Main.cs:61302` `DrawRemainingDepth`: the shallowest entities (below the
    // last front-row boundary) draw after every surface layer, before the
    // underground backdrop.
    let band_max = *amb_last;
    crate::ambience::draw_range_remaining(r, ambience, lookups, &amb_ctx, amb_last);
    // W4-c39: the party sky's remainder (the nearest balloons, below the
    // last front-row boundary) flush here too (`Main.cs:61302`).
    draw_party_band(r, f32::NEG_INFINITY, &mut party_last);
    // W4-f39: the SlimeSky's remaining strata flush with the ambience's
    // (the near slimes draw in front of the near trees — the c39 balloon
    // band's layering).
    if let Some(ss) = slime_sky {
        ss.draw_band(
            r,
            &sky.slime_sky,
            camera,
            zoom,
            screen,
            origin,
            sky_color,
            f32::NEG_INFINITY,
            band_max,
            game_menu,
        );
    }
    // W4-c40: the SandstormSky tint quad rides the SAME flush
    // (`SkyManager.DrawDepthRange(float.MinValue, _lastDepth)`,
    // `SkyManager.cs:70-74`): its `Draw` gate (`SandstormSky.cs:51`) passes
    // for any band reaching below depth 1, so the quad paints here — after
    // every surface layer, before the underground backdrop. The tracker
    // value at the flush is the C#'s `_lastDepth` — the `band_max` captured at
    // `:61302` BEFORE the ambience flush consumes the tracker; `float.MinValue`
    // is the C# minDepth. The ambience remainder was already flushed above, so
    // C# performs a SINGLE `DrawRemainingDepth` (`a17-sky-08-5`).
    let sky_flush_max = band_max;
    if let Some(sky) = sandstorm_sky {
        sky.draw(
            r,
            camera,
            zoom,
            [screen.x, screen.y],
            sky_color,
            sandstorm_severity,
            f32::MIN,
            sky_flush_max,
        );
    }
    // W4-f40: the lantern sky's remainder (the shallowest lanterns, below
    // the last front-row boundary) flush here too (`Main.cs:61302`).
    draw_lantern_band(r, f32::NEG_INFINITY, &mut lantern_last);
    // `SkyManager.DrawRemainingDepth` (`Main.cs:61302`): the remaining band
    // `(float.MinValue, _lastDepth)` crosses depth 0 (`maxDepth >= 0f &&
    // minDepth < 0f`), so `MoonLordSky.Draw` (`MoonLordSky.cs:63-70`) emits its
    // full-screen `BlackTile * intensity` quad for the boss `MoonLord` and the
    // for-player `MonolithMoonLord` — painted by the
    // `event_skies::draw_balloons_band` dispatcher inside the party remainder
    // flush above (one implementation, no duplicate quad).
    // J5-1: `Main.DrawSurfaceBG` ends here. `DrawBackground` is a SEPARATE
    // `DoDraw` call (`Main.cs:63914`) and stays with the callers
    // (`draw_sky` / `capture_render`), so the underground backdrop is submitted
    // exactly once per frame.
}

#[cfg(test)]
mod w4_g71_surface_variant_tests {
    use super::*;
    use crate::render::bg::{bg_offsets, front_layers, layer_y_offset};

    fn sheet() -> BgTex {
        BgTex {
            uv: [0.0, 0.0, 0.5, 0.5],
            w: 100.0,
            h: 200.0,
        }
    }

    #[test]
    fn snow_style_rows_resolve_the_worlds_set_bg_ids() {
        // `DrawSurfaceBG_Snow` (`Main.cs:61984-62053`) reads `Main.snowBG`;
        // the port resolves the same triple through `World::snow_bg`. Style
        // 7's rows are [267, 266, 268] — NOT the classic [37, 38, 39] order.
        let mut w = World::new("t".into(), 40, 40);
        w.set_surface_bg_style(3, 7);
        let ids = w.snow_bg();
        assert_eq!(ids, [267, 266, 268]);
        let rows = front_layers(
            ids,
            [
                (1.25, 0.40, 1800.0, 1500.0),
                (1.31, 0.43, 1950.0, 1750.0),
                (1.34, 0.49, 2100.0, 2000.0),
            ],
            [Some(sheet()); 3],
            -150.0,
        );
        // Style 7's `SetBackgroundOffsets` replaces every row's magic numbers
        // (`Main.cs:62108-62125`) and the scales/parallaxes.
        assert_eq!((rows[0].scale, rows[0].parallax), (1.25 * 2.0, 0.23));
        assert_eq!((rows[0].k, rows[0].top), (1700.0, 1300.0 - 150.0));
        assert_eq!((rows[1].k, rows[1].top), (1950.0, 1600.0 - 150.0));
        assert_eq!((rows[2].scale, rows[2].parallax), (1.34 * 2.0, 0.41));
        assert_eq!((rows[2].k, rows[2].top), (2100.0, 1850.0 - 150.0));
        // Style 6's row 0 (263) carries the -700 GetLayerYOffset on top of
        // the replaced bgTopY (`Main.cs:62090-62095`).
        w.set_surface_bg_style(3, 6);
        let ids6 = w.snow_bg();
        let rows6 = front_layers(
            ids6,
            [
                (1.25, 0.40, 1800.0, 1500.0),
                (1.31, 0.43, 1950.0, 1750.0),
                (1.34, 0.49, 2100.0, 2000.0),
            ],
            [Some(sheet()); 3],
            -150.0,
        );
        let top0 = rows6[0].top + layer_y_offset(ids6[0]);
        assert_eq!(top0, 1450.0 - 150.0 - 700.0);
        // Styles 2/3/4: all rows -1, nothing draws (the mountains carry it).
        for style in [2, 3, 4] {
            w.set_surface_bg_style(3, style);
            assert_eq!(w.snow_bg(), [-1, -1, -1], "snow style {style}");
            assert_eq!(w.snow_mountains()[0], 98);
        }
        // Style 8: two rows, third -1; the mountains stay 35/36.
        w.set_surface_bg_style(3, 8);
        assert_eq!(w.snow_bg(), [299, 298, -1]);
        assert_eq!(w.snow_mountains(), [35, 36]);
    }

    #[test]
    fn desert_pure_rows_follow_the_style_including_the_oasis_third_row() {
        // `DrawSurfaceBG_Desert` (`Main.cs:62701-62780`) on Pure.Backgrounds.
        let mut w = World::new("t".into(), 40, 40);
        // Style 0: [21, 20, -1], no offsets — the caller's rows win.
        let ids = w.desert_bg_set()[0];
        assert_eq!(ids, [21, 20, -1]);
        let rows = front_layers(
            ids,
            [
                (1.25, 0.37, 1800.0, 1750.0),
                (1.34, 0.49, 2100.0, 2150.0),
                (1.34, 0.49, 2100.0, 2150.0),
            ],
            [Some(sheet()), Some(sheet()), None],
            -150.0,
        );
        assert_eq!((rows[0].scale, rows[0].parallax), (2.5, 0.37));
        assert_eq!((rows[0].k, rows[0].top), (1800.0, 1600.0));
        assert!(rows[2].tex.is_none());
        // Style 4 (oasis): [248, 249, 250], all three rows replaced
        // (`Main.cs:62126-62143`); the third row draws at scale 1.7*2.
        w.set_surface_bg_style(6, 4);
        let ids4 = w.desert_bg_set()[0];
        assert_eq!(ids4, [248, 249, 250]);
        let rows4 = front_layers(
            ids4,
            [
                (1.25, 0.37, 1800.0, 1750.0),
                (1.34, 0.49, 2100.0, 2150.0),
                (1.34, 0.49, 2100.0, 2150.0),
            ],
            [Some(sheet()); 3],
            -150.0,
        );
        assert_eq!((rows4[0].k, rows4[0].top), (1800.0, 1100.0 - 150.0));
        assert_eq!((rows4[1].k, rows4[1].top), (1950.0, 1200.0 - 150.0));
        assert_eq!((rows4[2].scale, rows4[2].parallax), (1.70 * 2.0, 0.49));
        assert_eq!((rows4[2].k, rows4[2].top), (2000.0, 1000.0 - 150.0));
        // Style 2: 207's parallax-only override (0.32), tops kept.
        w.set_surface_bg_style(6, 2);
        let ids2 = w.desert_bg_set()[0];
        assert_eq!(ids2, [207, 208, -1]);
        assert_eq!(bg_offsets(207), Some((None, Some(0.32), 0, 0)));
        // Style 52: the four variants' middle rows differ, far rows shared.
        w.set_surface_bg_style(6, 52);
        let set = w.desert_bg_set();
        assert_eq!(set[0], [306, 304, -1]);
        assert_eq!(set[1], [310, 308, -1]); // Corrupt
        assert_eq!(set[2], [318, 316, -1]); // Crimson
        assert_eq!(set[3], [314, 312, -1]); // Hallow
        // The 51-family middle rows share the (2400, 1900, 0.35) arm.
        let m = front_layers(
            set[1],
            [
                (1.25, 0.37, 1800.0, 1750.0),
                (1.34, 0.49, 2100.0, 2150.0),
                (1.34, 0.49, 2100.0, 2150.0),
            ],
            [Some(sheet()); 3],
            -150.0,
        );
        // A07-0188: the C# literals are `0.26f`/`0.35f` widened to double.
        assert_eq!(
            (m[0].k, m[0].top, m[0].parallax),
            (1800.0, 1550.0, 0.25999999046325684)
        );
        assert_eq!(
            (m[1].k, m[1].top, m[1].parallax),
            (2400.0, 1750.0, 0.3499999940395355)
        );
    }

    #[test]
    fn good_evil_desert_picks_the_variant_or_the_26_27_fallback() {
        // `DrawSurfaceBG_GoodEvilDesert` (`Main.cs:62550-62608`): style 5 ->
        // Corrupt, 14 -> Crimson, 13 -> Hallow, each gated on HasAny; the
        // fallback is 26/27 with the classic magic numbers.
        let mut w = World::new("t".into(), 40, 40);
        // Style 0: only Pure has rows — every variant falls back.
        let set = w.desert_bg_set();
        for v in 1..4 {
            assert!(!tr_core::world::desert_variant_has_any(set[v]));
        }
        // Style 51: all four sets populated.
        w.set_surface_bg_style(6, 51);
        let set = w.desert_bg_set();
        assert_eq!(set[1], [310, 307, -1]);
        assert_eq!(set[2], [318, 315, -1]);
        assert_eq!(set[3], [314, 311, -1]);
        for v in 1..4 {
            assert!(tr_core::world::desert_variant_has_any(set[v]));
        }
        // The fallback rows keep the caller's scale/parallax/tops (26/27 are
        // not in SetBackgroundOffsets).
        let f = front_layers(
            [26, 27, -1],
            [
                (1.25, 0.37, 1800.0, 1750.0),
                (1.34, 0.49, 2100.0, 2150.0),
                (1.34, 0.49, 2100.0, 2150.0),
            ],
            [Some(sheet()); 3],
            -150.0,
        );
        assert_eq!((f[0].scale, f[0].parallax), (2.5, 0.37));
        assert_eq!((f[0].k, f[0].top), (1800.0, 1600.0));
        assert_eq!((f[1].k, f[1].top), (2100.0, 2000.0));
    }

    #[test]
    fn ocean_style_resolves_the_single_far_layer_id() {
        // `DrawSurfaceBG_BackMountainsStep2` draws `Main.oceanBG` at far slot
        // 3 (`Main.cs:61595-61598`); the id comes from `setBG(7)`.
        let mut w = World::new("t".into(), 40, 40);
        assert_eq!(w.ocean_bg(), 28);
        w.set_surface_bg_style(7, 5);
        assert_eq!(w.ocean_bg(), 283);
        // The shimmer ocean sits 800 px higher (`GetLayerYOffset` 283).
        assert_eq!(layer_y_offset(w.ocean_bg()), -800.0);
        w.set_surface_bg_style(7, 6);
        assert_eq!(w.ocean_bg(), 332);
        assert_eq!(layer_y_offset(332), -25.0);
        w.set_surface_bg_style(7, 7);
        assert_eq!(w.ocean_bg(), 340);
        assert_eq!(layer_y_offset(340), -25.0);
    }

    #[test]
    fn jungle_style_six_rows_are_already_ported_verbatim() {
        // The jungle variant lane (g70's neighbour) is landed: style 6 =
        // [302, 301, 300] with the 2.25/2.36/2.41 scales and the reversed
        // row order; this witness pins the seam the g71 tables must not
        // disturb (`WorldGen.cs:7258-7262`, `Main.cs:62610-62699`; the jungle
        // offset/scale table is `Main.cs:62313-62330`).
        let mut w = World::new("t".into(), 40, 40);
        w.set_surface_bg_style(2, 6);
        let ids = w.jungle_bg();
        assert_eq!(ids, [302, 301, 300]);
        let rows = front_layers(
            ids,
            [
                (1.25, 0.40, 1800.0, 1660.0),
                (1.31, 0.43, 1950.0, 1840.0),
                (1.34, 0.49, 2100.0, 2060.0),
            ],
            [Some(sheet()); 3],
            -150.0,
        );
        // `Main.cs:62613-62616`: `bgScale *= bgGlobalScaleMultiplier` runs
        // BEFORE `SetBackgroundOffsets`, so a tabled id's scale ends
        // UN-multiplied — 2.25/2.36/2.41 (the caller's `jungle_row_scale`
        // restores that order over `front_layers`' offsets-then-×2,
        // `a17-sky-08-1`/`a17-sky-09-1`).
        let scale = |i: usize| jungle_row_scale(ids[i], rows[i].scale);
        assert_eq!(scale(0), 2.25);
        assert_eq!((rows[0].k, rows[0].top), (1400.0, 950.0 - 150.0));
        assert_eq!(scale(1), 2.36);
        assert_eq!((rows[2].k, rows[2].top), (3000.0, 2050.0 - 150.0));
        assert_eq!(scale(2), 2.41);
        // Row 0 (302) is a 2x2 animated sheet at 15 ticks.
        assert_eq!(rows[0].frame_step, 15);
    }

    #[test]
    fn good_evil_desert_variant_rows_keep_float_stride_and_menu_zeroes_k() {
        // `DrawSurfaceBG_GoodEvilDesert` calls `DrawSurfaceBG_Desert` verbatim
        // for the Corrupt/Crimson/Hallow set (`Main.cs:62554`/`:62559`/`:62564`),
        // whose row 0 keeps the FLOAT `num = backgroundWidth * bgScale`
        // (`:62711-62713`); the 26/27 fallback uses the int `bgWidthScaled`
        // (`:62570`) — c2198.
        let variant = good_evil_desert_layers(
            [310, 307, -1],
            true,
            [Some(sheet()), Some(sheet()), None],
            [Some(sheet()), Some(sheet())],
            -150.0,
            false,
        );
        assert!(variant[0].float_stride);
        assert!(!variant[1].float_stride && !variant[2].float_stride);
        assert!(variant[2].tex.is_none() && !variant[2].emits_boundary);
        // `SetBackgroundOffsets` 310: k 1800/top 1700; 307: k 2400/top 1900.
        assert_eq!((variant[0].k, variant[0].top), (1800.0, 1550.0));
        assert_eq!((variant[1].k, variant[1].top), (2400.0, 1750.0));
        let fallback = good_evil_desert_layers(
            [310, 307, -1],
            false,
            [Some(sheet()), Some(sheet()), None],
            [Some(sheet()), Some(sheet())],
            -150.0,
            false,
        );
        assert!(!fallback[0].float_stride);
        assert_eq!((fallback[0].k, fallback[0].top), (1800.0, 1600.0));
        assert!(fallback[2].tex.is_none());
        // `gameMenu` rewrites the desert rows (`:62714`/`:62738`/`:62765`) and
        // discards the `backgroundTopMagicNumber * k` term (c2070).
        let menu = good_evil_desert_layers(
            [310, 307, -1],
            true,
            [Some(sheet()), Some(sheet()), None],
            [Some(sheet()), Some(sheet())],
            0.0,
            true,
        );
        assert_eq!((menu[0].k, menu[0].top, menu[0].x_shift), (0.0, 320.0, 0.0));
        assert_eq!(
            (menu[1].k, menu[1].top, menu[1].x_shift),
            (0.0, 480.0, -120.0)
        );
        // ids[2] = -1: `DrawSurfaceBG_Desert` returns on `bgTexIndexes[2] <= 0`
        // (`Main.cs:62752-62755`) before its menu rewrite, so the absent third
        // row keeps its pre-menu values and never emits a boundary (c20603).
        assert_eq!(
            (menu[2].k, menu[2].top, menu[2].x_shift),
            (2100.0, 2150.0, 0.0)
        );
        assert!(menu[2].tex.is_none() && !menu[2].emits_boundary);
        assert!(menu[0].float_stride);
    }

    #[test]
    fn menu_front_rows_zeroes_k_for_non_forest_chains() {
        let mut rows = front_layers(
            [26, 27, -1],
            [
                (1.25, 0.37, 1800.0, 1750.0),
                (1.34, 0.49, 2100.0, 2150.0),
                (1.34, 0.49, 2100.0, 2150.0),
            ],
            [Some(sheet()), Some(sheet()), None],
            -150.0,
        );
        // Not the front end: the rows keep their magic k.
        menu_front_rows(
            &mut rows,
            false,
            -150.0,
            [320.0, 400.0, 480.0],
            [0.0, -80.0, -120.0],
        );
        assert_eq!((rows[0].k, rows[0].top), (1800.0, 1600.0));
        // Front end: direct bgTopY override, magic k discarded (c2070).
        menu_front_rows(
            &mut rows,
            true,
            0.0,
            [320.0, 400.0, 480.0],
            [0.0, -80.0, -120.0],
        );
        assert_eq!((rows[0].k, rows[0].top, rows[0].x_shift), (0.0, 320.0, 0.0));
        assert_eq!(
            (rows[1].k, rows[1].top, rows[1].x_shift),
            (0.0, 400.0, -80.0)
        );
        // ids[2] = -1 (tex None): the row's menu rewrite is gated on its texture
        // in C# (`bgTexIndexes[i] > 0`), so the absent row stays untouched and
        // does not emit a boundary (c20603).
        assert!(rows[2].tex.is_none() && !rows[2].emits_boundary);
        assert_eq!(
            (rows[2].k, rows[2].top, rows[2].x_shift),
            (2100.0, 2000.0, 0.0)
        );
    }
}

#[cfg(test)]
mod cloud_star_tests {
    use super::*;

    #[test]
    fn cloud_parallax_matches_the_three_scale_buckets() {
        // `Cloud.GetParallax` (`Cloud.cs:326-348`): 0.07/0.19/0.23 over the
        // squared factor; the nudged bucket edges (`Cloud.cs:393-400`) land in
        // the low buckets.
        let small = crate::cloud::cloud_parallax(0.9999);
        let mid = crate::cloud::cloud_parallax(1.1499);
        let big = crate::cloud::cloud_parallax(1.3);
        assert!((small - 0.07 * (1.074_95 * 1.074_95)).abs() < 1e-5);
        assert!((mid - 0.19 * (1.074_9 * 1.074_9)).abs() < 1e-5);
        assert!((big - 0.23 * (1.075 * 1.075)).abs() < 1e-5);
        assert!(small < mid && mid < big);
    }

    #[test]
    fn night_light_floor_follows_the_moon_phase() {
        // `Main.cs:65170-65562` (moon-phase floor `:65510-65547`) via the
        // byte-space chain (`tr_core::sky_color`):
        // midnight (t = 16200) with the ramp floor of 5 lifted to the phase
        // minimum — 19 at the full moon, 11 at the new one.
        let mut i = tr_core::sky_color::BackColorInputs {
            time: 16200.0,
            day: false,
            moon_phase: 0,
            blood_moon: false,
            eclipse: false,
            eclipse_light: 0.0,
            cloud_alpha: 0.0,
            atmo: 1.0,
            graveyard: 0.0,
            corruption: 0.0,
            crimson: 0.0,
            jungle: 0.0,
            mushroom: 0.0,
            lightning: 0.0,
            remix: false,
            dont_starve: false,
            not_retro: true,
            in_game_menu_or_server: false,
            game_menu: false,
        };
        assert_eq!(tr_core::sky_color::set_back_color(&i).bg, [19, 19, 19]);
        i.moon_phase = 4;
        assert_eq!(tr_core::sky_color::set_back_color(&i).bg, [11, 11, 11]);
        // The right-half mirror: phase 5 quarter floors at 13.
        i.moon_phase = 5;
        assert_eq!(tr_core::sky_color::set_back_color(&i).bg, [13, 13, 13]);
        // Daylight ignores the floor.
        i.day = true;
        i.time = 13500.0;
        assert!(tr_core::sky_color::set_back_color(&i).bg[0] > 23);
        // `Main.cs:65170-65562` (floor `:65510-65547`): midnight (t = 16200)
        // with the ramp floor of 5
        // lifted to the phase minimum — 19 at the full moon, 11 at the new one.
        let full = color_of_the_skies(16200.0, false, 0, false);
        let empty = color_of_the_skies(16200.0, false, 4, false);
        let full_byte = full[0] * 255.0;
        let empty_byte = empty[0] * 255.0;
        assert!((full_byte - 19.0).abs() < 1e-4, "full moon {full:?}");
        assert!((empty_byte - 11.0).abs() < 1e-4, "new moon {empty:?}");
        // The right-half mirror: phase 5 quarter floors at 13.
        let quarter = color_of_the_skies(16200.0, false, 5, false)[0] * 255.0;
        assert!((quarter - 13.0).abs() < 1e-4, "quarter {quarter}");
        // Daylight ignores the floor.
        let day = color_of_the_skies(13500.0, true, 4, false);
        assert!(day[0] > 0.09, "dawn stays dawn: {day:?}");
    }

    #[test]
    fn horizon_phase_shifts_the_morning_half() {
        // `Main.cs:3002-3017`: before mid-day the phase belongs to the
        // previous moon phase (mod 8).
        assert_eq!(horizon_phase(3, true, 20000.0), 2);
        assert_eq!(horizon_phase(3, true, 30000.0), 3);
        assert_eq!(horizon_phase(0, true, 10000.0), 7);
        assert_eq!(horizon_phase(0, false, 10000.0), 0);
    }

    #[test]
    fn horizon_visibilities_follow_the_day_windows() {
        // Night: both closed (`NextHorizonRenderer.cs:230-234`).
        let (sunset, sunrise) = horizon_visibilities(10000.0, false, 1.0, 0.0, 0.0, false);
        assert_eq!((sunset, sunrise), (0.0, 0.0));
        // Noon: the dawn window (0..10800) has closed, the dusk one (43200+)
        // has not opened.
        let (sunset, sunrise) = horizon_visibilities(27000.0, true, 1.0, 0.0, 0.0, false);
        assert_eq!((sunset, sunrise), (0.0, 0.0));
        // Dawn peak (t=1350): the sunrise at half strength, the sunset closed.
        let (sunset, sunrise) = horizon_visibilities(1350.0, true, 1.0, 0.0, 0.0, false);
        assert!(sunset < 1e-6, "sunset={sunset}");
        assert!((sunrise - 0.5).abs() < 1e-6, "sunrise={sunrise}");
        // Dusk peak (t=50400): the sunset at full strength.
        let (sunset, sunrise) = horizon_visibilities(50400.0, true, 1.0, 0.0, 0.0, false);
        assert!((sunset - 1.0).abs() < 1e-6, "sunset={sunset}");
        assert!(sunrise < 1e-6, "sunrise={sunrise}");
        // Cloud cover squares into the factor.
        let (sunset_clear, _) = horizon_visibilities(50400.0, true, 1.0, 0.0, 0.0, false);
        let (sunset_cloudy, _) = horizon_visibilities(50400.0, true, 1.0, 0.5, 0.0, false);
        assert!((sunset_cloudy - sunset_clear * 0.25).abs() < 1e-6);
        // The mushroom factor (`:208`) scales linearly; the eclipse
        // (`:224-228`) kills both.
        let (sunset_shroom, _) = horizon_visibilities(50400.0, true, 1.0, 0.0, 0.5, false);
        assert!((sunset_shroom - sunset_clear * 0.5).abs() < 1e-6);
        assert_eq!(
            horizon_visibilities(50400.0, true, 1.0, 0.0, 0.0, true),
            (0.0, 0.0)
        );
    }

    #[test]
    fn modify_horizon_light_lifts_dark_dawn_toward_the_gradient() {
        // A dawn-dark sky (25,35,35) with the sunrise at half strength lifts
        // toward Sunrise_Blue[7] (68,144,149) — the max-channel byte blend
        // (`NextHorizonRenderer.cs:191-197`): R = 25 + (68-25)*0.5 = 46.5 → 46,
        // G = 35 + 54.5 = 89.5 → 89, B = 35 + 57 = 92.
        let mut c = [25u8, 35, 35];
        modify_horizon_light(&mut c, 1, true, 1350.0, 1.0, 0.0, 0.0, false, true, false, false);
        assert_eq!(c, [46, 89, 92]);
        // The white noon colour cannot rise (the max blend + zero visibility).
        let mut noon = [255u8, 255, 255];
        modify_horizon_light(&mut noon, 1, true, 27000.0, 1.0, 0.0, 0.0, false, true, false, false);
        assert_eq!(noon, [255, 255, 255]);
    }

    /// A07-0223 / `Main.cs:64903-64917`: the duplicate `atmosphere_factor`
    /// helper is deleted; callers use `tr_core::sky::atmosphere_transparency`
    /// (C# `num *= num` then `10f * num`) and apply the `gameMenu` force-1
    /// override (the port has no dedicated-server process; Host & Play is the
    /// C# `netMode == 1` client, A09-0068).
    #[test]
    fn a07_0223_atmo_uses_core_formula_and_menu_override() {
        // Non-4200 world: `(10*n)*n` vs `10*(n*n)` is free to round differently;
        // the shared core computes the C# order.
        let ws = 200.0f64;
        let y = 1800.0f32;
        let mut num = 6400i32 as f32 / 4200.0;
        num *= num;
        let expect = (((y / 16.0) - (65.0 + 10.0 * num)) as f64 / (ws / 5.0)) as f32;
        assert!(expect > 0.0 && expect < 1.0, "{expect}");
        assert_eq!(
            tr_core::sky::atmosphere_transparency(y, ws, 6400),
            expect.clamp(0.0, 1.0)
        );

        let sky_src = include_str!("sky.rs");
        assert!(
            // Split so this witness cannot match its own literal.
            !sky_src.contains(&["fn atmosphere", "_factor("].concat()),
            "the duplicate atmo helper must stay deleted"
        );
        let weather_src = include_str!("../world_sim/weather.rs").replace("\r\n", "\n");
        let atmo_fn = &weather_src[weather_src.find("fn weather_atmo(").unwrap()..];
        let atmo_fn = &atmo_fn[..atmo_fn.find("\n}\n").unwrap()];
        assert!(atmo_fn.contains("tr_core::sky::atmosphere_transparency("));
        assert!(atmo_fn.contains("if game_menu || is_host {"));
        let world_src = include_str!("../app/frame/world.rs").replace("\r\n", "\n");
        let music_start = world_src.find("pub(super) fn music_phase(").unwrap();
        let music = &world_src[music_start..];
        let music = &music[..music.find("fn npcs_phase(").unwrap()];
        assert!(
            music.contains("tr_core::sky::atmosphere_transparency("),
            "the music env reads the shared core formula"
        );
        assert!(
            music.contains("let atmo = if game_menu {"),
            "the music env applies the gameMenu force-1 override"
        );
        assert!(music.contains("atmo,\n"), "the music env takes the local atmo");
    }

    /// A07-0226 / `Main.cs:61185-61187`, `:61568`: `UpdateOceanWaterLineForAmbience`
    /// runs only inside `DrawSurfaceBG_BackMountainsStep2`, which is reached only
    /// under `if (BackgroundEnabled)` inside the `!drunkWorldGen && flag &&
    /// +10-tile` block (`mountains_block` in the port). With backgrounds off the
    /// port must not recompute `amb_ctx.ocean_line` from the plain-head `step2_top`.
    #[test]
    fn a07_0226_ocean_line_updated_only_inside_step2_gate() {
        let src = include_str!("sky.rs").replace("\r\n", "\n");
        let step2 = src
            .find("let (step2_scale, step2_parallax, step2_top) =")
            .expect("step2 table");
        let rest = &src[step2..];
        let set_at = rest.find("amb_ctx.ocean_line.set(").expect("ocean_line.set");
        let gate_at = rest[..set_at]
            .rfind("if mountains_block {")
            .expect("mountains_block gate");
        assert!(
            !rest[gate_at..set_at].contains("\n    }\n"),
            "ocean_line.set must sit inside the mountains_block gate \
             (background_enabled && should_draw_surface && !drunk && bg_block)"
        );
        // Still runs before the first Step2 row (C# `:61568` before `:61574+`).
        let after = &rest[set_at..];
        let first_row = after
            .find("if hills_visible && far_forest > 0.0 {")
            .expect("first Step2 row");
        assert!(
            !after[..first_row].contains("\n    }\n"),
            "ocean_line.set must precede the Step2 layer rows, inside the gate"
        );
    }

    /// A07-0225 / `Main.cs:61306-61318`, `:64624`, `WorldGen.cs:11147`:
    /// `ShouldDrawSurfaceBackground`'s generation-only `remixWorldGen`/
    /// `drunkWorldGen` terms and the day-sun/decay `remixWorldGen` early return
    /// are live while the running `WorldLoad` job generates a remix world
    /// (`WorldGen.Reset` sets `Main.remixWorld = remixWorldGen`, so the
    /// sentinel menu world still takes the remix arm).
    #[test]
    fn a07_0225_remix_world_gen_gates_sun_and_surface_background() {
        // (remix, game_menu, map_fullscreen, remix_world_gen, drunk_world_gen)
        let sd = should_draw_surface_background;
        assert!(sd(false, false, false, false, false), "ordinary in-game draw");
        assert!(!sd(false, false, true, false, false), "fullscreen map veto");
        assert!(!sd(true, false, false, false, false), "remix world in-game");
        assert!(sd(true, true, false, false, false), "remix front end still draws");
        // Remix generation in the menu: sentinel world has no REMIX seed, but
        // `remixWorldGen` makes `Main.remixWorld` true in C# → false.
        assert!(!sd(false, true, false, true, false), "remix worldgen in menu");
        assert!(!sd(true, true, false, true, false), "remix worldgen on a remix world");
        // `(!remixWorldGen || !drunkWorldGen)`: remix+drunk generation is off.
        assert!(!sd(false, true, false, true, true), "remix+drunk worldgen");
        // Drunk-only generation leaves ShouldDrawSurfaceBackground true (the
        // `!drunkWorldGen` term belongs to the callers, e.g. `Main.cs:61023`).
        assert!(sd(false, true, false, false, true), "drunk-only generation");

        let sky_src = include_str!("sky.rs").replace("\r\n", "\n");
        let sky_at = sky_src.find("pub(crate) fn draw_sky(").unwrap();
        let sky_body = &sky_src[sky_at..];
        // Split literals so the scan cannot match this test's own text.
        let sun_gate = ["is_day && !((remix && !game_menu) ", "|| remix_world_gen)"].concat();
        let decay_gate = ["is_day && ((remix && !game_menu) ", "|| remix_world_gen)"].concat();
        assert!(
            sky_body.contains(&sun_gate),
            "day sun skips during remix worldgen (`Main.cs:64624`)"
        );
        assert!(
            sky_body.contains(&decay_gate),
            "drag decay skips during the same early return (`Main.cs:64698`)"
        );
        let surface_at = sky_src.find("pub(crate) fn draw_surface_bg(").unwrap();
        let surface_body = &sky_src[surface_at..];
        assert!(surface_body.contains(&["remix_world", "_gen,"].concat()));
        assert!(surface_body.contains(&["drunk_world", "_gen,"].concat()));

        let draw_src = include_str!("../app/frame/draw.rs").replace("\r\n", "\n");
        let call_at = draw_src.find("draw_sky(").unwrap();
        let call_end = draw_src[call_at..]
            .find("\n                    );\n")
            .expect("end of draw_sky call")
            + call_at;
        let call = &draw_src[call_at..call_end];
        assert!(
            call.contains("generation_flags.contains(tr_core::seeds::SeedFlags::REMIX),"),
            "draw_sky receives the running job's REMIX bit"
        );
        let ramp_at = draw_src.find("let gen_remix =").expect("cloud ramp gate");
        let ramp = &draw_src[ramp_at..ramp_at + 900.min(draw_src.len() - ramp_at)];
        assert!(ramp.contains("should_draw_surface_background("));
        assert!(ramp.contains("gen_remix,") && ramp.contains("gen_drunk,"));
    }

    /// A07-0224 / `Main.cs:54129-54136`, `:54232`: `DrawUnderworldBackground`
    /// resets the `SkyManager` depth tracker, emits `DrawToDepth(1f / vector.X)`
    /// (`vector.X = 1 / (layer*2 + 3)` → 11, 9, 7, 5, 3) before each hell
    /// layer, and flushes the rest (`DrawRemainingDepth`) only when
    /// `!mapFullscreen`.
    #[test]
    fn a07_0224_underworld_background_emits_sky_bands() {
        let src = include_str!("sky.rs").replace("\r\n", "\n");
        let at = src.find("fn draw_underworld_background_inner(").unwrap();
        let rest = &src[at..];
        let body = &rest[..rest.find("\n}\n").expect("function end")];
        // Fresh tracker + every active-sky band the surface pass dispatches.
        assert!(body.contains("let mut amb_last = f32::INFINITY;"));
        assert!(body.contains("let mut party_last = f32::INFINITY;"));
        assert!(body.contains("let mut lantern_last = f32::INFINITY;"));
        for band in [
            "crate::ambience::draw_range_min(",
            "crate::event_skies::draw_balloons_band(",
            "ss.draw_band(",
            "sand.draw(",
            "lantern_sky.draw(",
        ] {
            assert!(body.contains(band), "missing band {band}");
        }
        // `DrawUnderworldBackgroundLayer`: `num2 = layer*2 + 3`, `1f / (1/num2)`.
        assert!(body.contains("let min_depth = (layer * 2 + 3) as f32;"));
        let bands_at = body
            .find("draw_bands(r, min_depth, &mut amb_last, &mut party_last, &mut lantern_last);")
            .expect("per-layer band dispatch");
        let push_at = body.find("super::bg_target::push_underworld_layer(").unwrap();
        assert!(
            bands_at < push_at,
            "DrawToDepth runs before the layer's sprites (`Main.cs:54232` then `:54248`)"
        );
        // Trailing `if (!mapFullscreen) DrawRemainingDepth` (`Main.cs:54134-54136`).
        let flush_at = body
            .find("if !map_fullscreen {\n        draw_bands(")
            .expect("trailing DrawRemainingDepth under !mapFullscreen");
        let overlay_at = body.find("draw_change_overlay(").unwrap();
        assert!(flush_at < overlay_at, "flush precedes the area-12 overlay");
        assert!(body[flush_at..overlay_at].contains("f32::NEG_INFINITY,"));
        // Depth thresholds for the five hell layers (4..=0): 11, 9, 7, 5, 3.
        let depths: Vec<f32> = (0..5).rev().map(|l| (l * 2 + 3) as f32).collect();
        assert_eq!(depths, vec![11.0, 9.0, 7.0, 5.0, 3.0]);
    }

    #[test]
    fn celestial_power_ramps_at_the_half_day_edges() {
        // `NextHorizonRenderer.cs:315-325`: in over 0..3600, out over the
        // last 1800 ticks. Noon/midnight sit at full strength.
        assert_eq!(celestial_effect_power(27000.0, true), 1.0);
        assert_eq!(celestial_effect_power(16200.0, false), 1.0);
        assert_eq!(celestial_effect_power(0.0, true), 0.0);
        assert!((celestial_effect_power(1800.0, true) - 0.5).abs() < 1e-6);
        // The day's out-ramp: 53100 is the midpoint of 52200..54000.
        assert!((celestial_effect_power(53100.0, true) - 0.5).abs() < 1e-6);
        assert_eq!(celestial_effect_power(54000.0, true), 0.0);
        // The night mirrors it on 30600..32400.
        assert!((celestial_effect_power(31500.0, false) - 0.5).abs() < 1e-6);
        assert_eq!(celestial_effect_power(32400.0, false), 0.0);
    }

    #[test]
    fn event_moon_sheets_share_the_phase_row_layout() {
        // `Main.cs:64681-64693`: the event moons draw
        // `Rectangle(0, width * moonPhase, width, width)` — the same 8-row
        // slice as Moon_0..8. A synthetic 50x400 sheet exercises the row
        // math the draw block uses (phase 3 → v spans rows 3..4 of 8).
        let m = BgTex { uv: [0.0, 0.0, 0.1, 0.8], w: 50.0, h: 400.0 };
        let uv = moon_phase_row_uv(&m, 3);
        let dv = uv[3] - uv[1];
        assert!((dv - 0.1).abs() < 1e-6);
        assert!((uv[1] - 0.3).abs() < 1e-6);
    }

    #[test]
    fn stars_follow_the_spawn_recipe() {
        // `Star.SpawnStars` (`Star.cs:89`): 200..400 stars, reproducible per
        // seed — the live pool (`crate::star_field`, W4-g70 lane 8).
        let a = crate::star_field::StarField::new(0xDEAD_BEEF);
        let b = crate::star_field::StarField::new(0xDEAD_BEEF);
        assert_eq!(a.stars.len(), b.stars.len());
        assert!((200..400).contains(&a.stars.len()));
        for (sa, sb) in a.stars.iter().zip(b.stars.iter()) {
            assert_eq!(sa.x, sb.x);
            assert_eq!(sa.tex, sb.tex);
            assert!(sa.scale > 0.0);
        }
    }

    #[test]
    fn c6380_the_star_game_hit_gates_on_game_fall_and_70_px() {
        // `Main.cs:64874`: `starGame && fallSpeed.Y > 0f && Distance < 70f`.
        // A star at (100,100) with the mouse at (100,170) is exactly 70 px
        // away — NOT `< 70` -> no hit. 69 px passes and reflects the fall
        // speed away from the pointer up at |v| = 10 (`:64877-64883`).
        assert!(star_game_hit([100.0, 100.0], [100.0, 170.0], 1.0, true).is_none());
        let v = star_game_hit([100.0, 100.0], [100.0, 169.0], 1.0, true).unwrap();
        assert!(v[0].abs() < 1e-5, "x {v:?}");
        assert!((v[1] + 10.0).abs() < 1e-4, "y {v:?}");
        // Not starGame, or not falling (`fallSpeed.Y <= 0`) -> no hit.
        assert!(star_game_hit([100.0, 100.0], [100.0, 169.0], 1.0, false).is_none());
        assert!(star_game_hit([100.0, 100.0], [100.0, 169.0], 0.0, true).is_none());
        // The hit branch lives in DrawStar's falling arm, after the trail.
        let src = include_str!("sky.rs");
        assert!(src.contains("*h.stars_hit += 1"));
        assert!(src.contains("h.audio.play_star_hit_pair(h.rng)"));
    }

    #[test]
    fn cloud_pass_cy_formulas_are_verbatim() {
        // `DrawClouds_Distant` (`Main.cs:61360-61368`): UNSCALED Y + the
        // magic*750+830+scAdj head (hack 0). At 720p the closer/closest
        // passes scale Y by 720/600 = 1.2 (`:61340`, `:61320`).
        assert_eq!(cloud_distant_cy(-90.0, 0.5, 20.0), -90.0 + 1225.0);
        // Closer: `Y * (h/600) + (bgTopY - 50) + 200` — the +150 net.
        let closer = cloud_closer_cy(-100.0, 720.0, 1000.0);
        assert!((closer - (-120.0 + 1150.0)).abs() < 1e-2, "closer {closer}");
        // Closest: `Y * (h/600) - 100 + bgTopY * 1.01 - 150`.
        let closest = cloud_closest_cy(-100.0, 720.0, 1000.0);
        let want = -120.0 - 100.0 + (1000.0 * 1.01 - 150.0);
        assert!((closest - want).abs() < 1e-2, "closest {closest} vs {want}");
        // At the 600 px reference screen the scale term is identity.
        assert_eq!(cloud_closer_cy(-100.0, 600.0, 1000.0), -100.0 + 1150.0);
    }

    /// a17-091/a17-023/a17-024 witnesses (c2194/c2196/c2197): the star field,
    /// the falling-star trail and the cloud cY scale use the LOGICAL
    /// `sceneArea`/`screenHeight` from `PlayerInput.SetZoom_Background`
    /// (`Main.cs:63736`; `PlayerInput.cs:2542-2545`, `:2579-2587`), not the
    /// physical backbuffer, and the background matrix lifts the logical stars
    /// by `zoom` (`Main.cs:64828-64872`).
    #[test]
    fn a17_star_and_cloud_use_logical_scene_area() {
        let screen = Vec2::new(2560.0, 1440.0);
        let zoom = 171.0f32 / 128.0;
        let logical = logical_screen(screen, zoom);
        assert_eq!(logical, Vec2::new(1916.0, 1077.0));
        assert_eq!(
            logical_screen(Vec2::new(1920.0, 1080.0), 1.0),
            Vec2::new(1920.0, 1080.0)
        );
        assert_eq!(
            logical_screen(Vec2::new(3840.0, 2160.0), 2.0),
            Vec2::new(1920.0, 1080.0)
        );
        // `DrawStar` (`Main.cs:64828-64834`): design-space map onto the logical
        // `sceneArea` + logical `bgTopY`, then the matrix scales by `zoom`.
        let p = star_screen_pos([960.0, 600.0], -203.0, logical, zoom, true);
        let want = [
            960.0 / 1920.0 * 1916.0 * zoom,
            (600.0 / 1200.0 * 1077.0 - 203.0) * zoom,
        ];
        assert!(
            (p[0] - want[0]).abs() < 1e-2 && (p[1] - want[1]).abs() < 1e-2,
            "star {p:?} vs {want:?}"
        );
        // The pre-fix form added the logical anchor to device y unscaled.
        let old_y = 600.0 / 1200.0 * screen.y - 203.0;
        assert!((p[1] - old_y).abs() > 50.0, "anchor scales by zoom: {p:?}");
        // The non-falling wrap runs in logical px against totalWidth/Height.
        let wrapped = star_screen_pos([0.0, 0.0], -200.0, logical, zoom, false);
        assert!(
            (wrapped[1] - (-200.0 + 1077.0) * zoom).abs() < 1e-2,
            "wrapped {wrapped:?}"
        );
        // Trail `fallSpeed * j * 0.4f` is logical → device `* zoom`.
        let off = star_trail_offset([-12.0, 30.0], 5.0, zoom);
        assert!((off[0] - (-12.0 * 5.0 * 0.4 * zoom)).abs() < 1e-4);
        assert!((off[1] - (30.0 * 5.0 * 0.4 * zoom)).abs() < 1e-4);
        // `DrawClouds_Closer/Closest` (`Main.cs:61333`, `:61353`): logical
        // `screenHeight / 600`.
        let closer = cloud_closer_cy(-100.0, logical.y, 1000.0);
        let closer_want = -100.0 * (1077.0 / 600.0) + (1000.0 - 50.0) + 200.0;
        assert!((closer - closer_want).abs() < 1e-3, "closer {closer}");
        let closest = cloud_closest_cy(-100.0, logical.y, 1000.0);
        let closest_want = -100.0 * (1077.0 / 600.0) - 100.0 + (1000.0 * 1.01 - 150.0);
        assert!((closest - closest_want).abs() < 1e-3, "closest {closest}");
    }

    #[test]
    fn draw_cloud_color_replays_the_byte_chain() {
        // `NextHorizonRenderer.DrawCloud` (`:246-257`): cloudColor scales the
        // sky bytes by min(scale*Alpha, 1) with the byte truncation, pass 1
        // pulls R/G, atmo < 1 dims, then globalCloudAlpha multiplies.
        let white = [1.0, 1.0, 1.0];
        // scale 0.8, Alpha 1: every channel (byte)(255 * 0.8) = 204; the
        // distant pull: R = (byte)(204 * 0.64) = 130, G = (byte)(204 * 0.81)
        // = 165 (0.9 * (0.8+1)/2 = 0.81).
        let c = draw_cloud_color(white, 0.8, 1.0, 1, 1.0, 1.0);
        assert_eq!(c[0], 130.0 / 255.0);
        assert_eq!(c[1], 165.0 / 255.0);
        assert_eq!(c[2], 204.0 / 255.0);
        assert_eq!(c[3], 204.0 / 255.0);
        // Pass 2 leaves R/G at the cloudColor value.
        let c2 = draw_cloud_color(white, 0.8, 1.0, 2, 1.0, 1.0);
        assert_eq!(c2, [204.0 / 255.0; 4]);
        // Alpha 0.5 halves the factor: (byte)(255 * 0.4) = 102.
        let faded = draw_cloud_color(white, 0.8, 0.5, 2, 1.0, 1.0);
        assert_eq!(faded, [102.0 / 255.0; 4]);
        // atmo 0.5 truncates (byte)(204 * 0.5) = 102, then globalCloudAlpha
        // 0.5: (byte)(102 * 0.5) = 51.
        let dim = draw_cloud_color(white, 0.8, 1.0, 2, 0.5, 0.5);
        assert_eq!(dim, [51.0 / 255.0; 4]);
        // globalCloudAlpha 0 (atmo 0 deep underground) blacks the sprite out.
        let gone = draw_cloud_color(white, 1.0, 1.0, 3, 0.0, 0.0);
        assert_eq!(gone, [0.0; 4]);
    }

    #[test]
    fn live_pool_feeds_the_passes_after_reset() {
        // W4-g69: the draw consumes the live 200-slot pool — after the
        // `DrawBG` reset latch (`Main.cs:65704-65708`, `Cloud.resetClouds`
        // `Cloud.cs:39-58`) exactly `numClouds`
        // slots are active with Alpha 1 (0x0 sheets: no overlap rejection,
        // the `cloud.rs` reset-witness convention), and the clamps hold.
        let mut field = crate::cloud::CloudField::new(7);
        let mut w = World::new("t".into(), 4200, 1200);
        w.seed = 7;
        let env = crate::cloud::CloudEnv::gather(
            &w,
            Vec2::new(1280.0, 720.0),
            0.3,
            0.0,
            false,
            1,
            0.0,
            0.0,
        );
        field.num_clouds = 100;
        field.reset_clouds(&env, &assets::Lookups::default());
        field.reset_pending = false;
        assert_eq!(field.slots.iter().filter(|c| c.active).count(), 100);
        for c in field.slots.iter().filter(|c| c.active) {
            assert!((0.7..=1.3).contains(&c.scale));
            assert!(c.rotation.abs() <= 0.1 + 1e-6);
            assert_eq!(c.alpha, 1.0);
        }
    }

    #[test]
    fn day_cycle_sky_color_lerps_per_csharp() {
        // `Main.cs:65170-65209` (`SetBackColor`): the day is pure white from
        // 13500 to 37800 (noon is `Color.White`), the 37800..45900 sunset ramp
        // pulls it to (235,120,170) and past 45900 to the (35,35,35) dusk
        // floor. The 0..13500 sunrise ramp runs 25..255 on the red channel.
        // W4-g70 merger re-pin: the f32 `color_of_the_skies` approximation
        // retired onto `tr_core::sky_color::set_back_color`'s byte space —
        // the same expectations read off `BackColors.bg` (the byte cast
        // truncates, so the ramp values are exact integers).
        let at = |time: f64| {
            let mut i = tr_core::sky_color::BackColorInputs {
                time,
                day: true,
                moon_phase: 0,
                blood_moon: false,
                eclipse: false,
                eclipse_light: 0.0,
                cloud_alpha: 0.0,
                atmo: 1.0,
                graveyard: 0.0,
                corruption: 0.0,
                crimson: 0.0,
                jungle: 0.0,
                mushroom: 0.0,
                lightning: 0.0,
                remix: false,
                dont_starve: false,
                not_retro: true,
                in_game_menu_or_server: false,
                game_menu: false,
            };
            i.time = time;
            tr_core::sky_color::set_back_color(&i).bg
        };
        let noon = at(27000.0);
        assert_eq!(noon, [255, 255, 255], "noon is pure white");
        let morning = at(6750.0);
        assert_eq!(morning[0], 140, "sunrise red");
        assert_eq!(morning[1], 145, "sunrise green");
        let sunset = at(45900.0);
        assert_eq!(sunset[0], 235, "sunset red");
        assert_eq!(sunset[1], 120, "sunset green");
        assert_eq!(sunset[2], 170, "sunset blue");
        let dusk = at(53999.0);
        assert!(dusk[0] <= 36, "the dusk floor: {dusk:?}");
        let noon = color_of_the_skies(27000.0, true, 0, false);
        assert_eq!(noon, [1.0, 1.0, 1.0], "noon is pure white");
        let morning = color_of_the_skies(6750.0, true, 0, false);
        let byte = |v: f32| v * 255.0;
        assert!((byte(morning[0]) - 140.0).abs() < 1e-3, "sunrise red");
        assert!((byte(morning[1]) - 145.0).abs() < 1e-3, "sunrise green");
        let sunset = color_of_the_skies(45900.0, true, 0, false);
        assert!((byte(sunset[0]) - 235.0).abs() < 1e-3, "sunset red");
        assert!((byte(sunset[1]) - 120.0).abs() < 1e-3, "sunset green");
        assert!((byte(sunset[2]) - 170.0).abs() < 1e-3, "sunset blue");
        let dusk = color_of_the_skies(53999.0, true, 0, false);
        assert!((byte(dusk[0]) - 35.0).abs() < 0.1, "the dusk floor: {dusk:?}");
        assert!(dusk[0] < sunset[0] && sunset[0] < noon[0], "the day darkens");
    }

    /// W4-g12 doc-sweep: the blood-moon night sky (`Main.cs:65211-65238` +
    /// the `:65548-65562` floor of 25). The red sky replaces both forest
    /// ramps; the 25 floor is a byte compare AFTER the moon-phase floor.
    #[test]
    fn w4_g12_blood_moon_sky_and_the_25_floor() {
        // Midnight: the raw ramp is (75, 15, 15); the moon-phase floor
        // (full moon 19) leaves R alone, then the blood floor lifts G/B
        // to 25 (`:65548-65562`).
        let mid = color_of_the_skies(16200.0, false, 0, true);
        let b = |v: f32| (v * 255.0).round() as i32;
        assert_eq!([b(mid[0]), b(mid[1]), b(mid[2])], [75, 25, 25]);
        // New moon: the phase floor 11 never beats the blood floor 25.
        let mid_new = color_of_the_skies(16200.0, false, 4, true);
        assert_eq!(mid_new, mid, "the 25 floor dominates every phase floor");
        // Early night t=1: the ramp is (35, 35, 35) — all above 25.
        let early = color_of_the_skies(0.0, false, 0, true);
        assert_eq!([b(early[0]), b(early[1]), b(early[2])], [35, 35, 35]);
        // Daylight stays white: only the red ramp is gated on `!Main.dayTime`
        // (`:65211`); the 25 floor runs on `info.BloodMoonActive` at any time
        // (`:65548-65562`), but day colours are already >= 35.
        let noon = color_of_the_skies(27000.0, true, 0, true);
        assert_eq!(noon, [1.0, 1.0, 1.0]);
        // Without the blood moon the forest ramps are untouched.
        let forest = color_of_the_skies(16200.0, false, 4, false);
        assert!((forest[0] * 255.0 - 11.0).abs() < 1e-4);
    }
}

/// J5-1..4/13 witnesses: the double-submit guard, the bgTopY-anchored sheet,
/// the fog power, the horizon-drawer table and the missing-sheet fallback.
#[cfg(test)]
mod j5_sky_fix_tests {
    use super::*;

    fn call_body<'a>(src: &'a str, needle: &str) -> &'a str {
        let at = src.find(needle).expect("call present");
        let rest = &src[at..];
        let open = needle.rfind('(').expect("call paren");
        let mut depth = 0i32;
        let mut end = rest.len();
        for (i, &b) in rest.as_bytes().iter().enumerate().skip(open) {
            match b {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = i;
                        break;
                    }
                }
                _ => {}
            }
        }
        &rest[..end]
    }

    /// A06-0040: `Main.cs:63745-63749` — `Main.bgTopY` is pinned to 0 when
    /// `gameMenu || netMode == 2` (front end OR the listen-server host), while
    /// single-player (netMode 0) and clients (netMode 1) keep the
    /// camera-derived value. `draw_sky` keeps the host term separate from
    /// `game_menu` (the `:64624`/`:64648` checks read bare `gameMenu`).
    #[test]
    fn a06_0040_host_pins_bg_top_y_to_zero() {
        let world_surface = 400.0f64;
        let view_top = world_surface as f32 * 16.0 - 600.0; // raw bgTopY = -200
        assert_eq!(sky_plane_top_y(view_top, world_surface, false, false), -200);
        assert_eq!(sky_plane_top_y(view_top, world_surface, true, false), 0);
        // Host & Play: gameMenu false, netMode == 2.
        assert_eq!(sky_plane_top_y(view_top, world_surface, false, true), 0);
        // The fog block re-derives the raw formula (`:61290`, no pin).
        assert_eq!(tr_core::sky::sky_bg_top_y(view_top, world_surface), -200);
        let sky_src = include_str!("sky.rs").replace("\r\n", "\n");
        let sig = sky_src.find("pub(crate) fn draw_sky(").expect("draw_sky");
        let sig_tail = &sky_src[sig..];
        let sig_end = sig_tail.find(") {").expect("signature end");
        assert!(sig_tail[..sig_end].contains("server_host: bool,"));
        let body_start = sig + sig_end;
        let body_end = sky_src[body_start..]
            .find("\n}\n")
            .map_or(sky_src.len(), |n| body_start + n);
        let body = &sky_src[body_start..body_end];
        assert_eq!(
            body.matches("sky_plane_top_y(view_top, world.world_surface, game_menu, server_host)")
                .count(),
            2,
            "the sky-sheet and sun/moon bgTopY reads both thread the host pin"
        );
        assert!(
            sky_src.contains(concat!(
                "let fog_top = tr_core::sky::",
                "sky_bg_top_y(view_top, world.world_surface) as f32;"
            )),
            "the fog re-derives the raw formula (:61290, no host pin)"
        );
        let fx_src = include_str!("screen_fx.rs").replace("\r\n", "\n");
        assert!(
            fx_src.contains("crate::render::sky::sky_plane_top_y("),
            "the lens flare anchors to LastCelestialBodyPosition's pinned bgTopY"
        );
        let draw_src = include_str!("../app/frame/draw.rs").replace("\r\n", "\n");
        let call = call_body(&draw_src, "draw_sky(");
        assert!(
            call.contains("matches!(self.net, crate::app::NetRole::Host(_))"),
            "the live draw_sky call threads the netMode == 2 host term"
        );
    }

    /// J5-2: the 1400 px `Background_0` sheet hangs from `bgTopY` at natural
    /// height (`Main.cs:63762-63768`), so the WHOLE sheet is visible from a
    /// normal surface camera — not just the pale bottom band anchored to the
    /// world-surface line.
    #[test]
    fn the_sky_sheet_covers_the_whole_screen_from_bg_top_y() {
        // A 2560x1440 backbuffer (`GameZoomTarget = 1`):
        // `ForcedMinimumZoom = max(1, 2560/1920, 1440/1200) = 4/3`
        // (`Main.cs:63694-63696`, `:63703`) and `SpriteViewMatrix.Rebuild`
        // snaps `RenderZoom` to 1/128 steps (`SpriteViewMatrix.cs:149`), so
        // `bg_zoom = round(128 * 4/3) / 128 = 171/128 = 1.3359375`.
        // `PlayerInput.SetZoom_Background` (`Main.cs:63736`;
        // `PlayerInput.cs:2542-2545`, `:2579-2587`) truncates the logical
        // screen to `(int)(1440 / 1.3359375) = 1077`, NOT 1080 — the
        // `logical_screen` height the real draw path feeds `sky_sheet_dest`
        // (`sky.rs:1660`).
        let screen = Vec2::new(2560.0, 1440.0);
        let bg_zoom = 171.0f32 / 128.0;
        let logical = logical_screen(screen, bg_zoom);
        assert_eq!(logical, Vec2::new(1916.0, 1077.0));
        // A normal surface camera on a 300-tile-surface world.
        let world_surface = 300.0f64;
        let surface_px = world_surface as f32 * 16.0;
        let screen_h = logical.y;
        let view_top = surface_px - screen.y * 0.5 / bg_zoom;
        let bg_top_y = tr_core::sky::sky_bg_top_y(view_top, world_surface) as f32;
        let (top, height) = sky_sheet_dest(bg_top_y, screen_h);
        // The sheet is anchored to bgTopY (≈ -200), NOT to worldSurface.
        assert!((top - bg_top_y).abs() < 1e-6, "anchored to bgTopY");
        assert!(top <= 0.0 && top > -400.0, "sheet top ≈ -200: {top}");
        assert!(top + height >= screen_h, "sheet covers the screen bottom");
        // `Main.cs:63763-63768`: the rect bottom is clamped to the 1400 px
        // sheet, so the height grows by `-bgTopY` (≈ 1603), not a flat 1400.
        assert!(
            (top + height - 1400.0).abs() < 1e-3,
            "sheet bottom == asset.Height: top {top} + height {height}"
        );
        assert!(
            (height - (1400.0 - top)).abs() < 1e-3,
            "height = asset.Height - bgTopY"
        );
        // The upper (deep blue) half is on screen: the visible bottom band is
        // no longer the only part drawn (the pre-fix v0 ≈ 0.65 crop).
        assert!(screen_h - top > 1000.0, "more than a bottom band is visible");
        // Review N3: a real 3840x2160 display has `ForcedMinimumZoom = 2`
        // (`Main.cs:63694-63696`, snapped to 2.0 at `SpriteViewMatrix.cs:149`),
        // so the LOGICAL screen the background pass sees is
        // `logical_screen([3840, 2160], 2.0) = [1920, 1080]` — not 2160. The
        // stretch arm does NOT fire and the bottom clamp still applies.
        let (top4k, h4k) =
            sky_sheet_dest(bg_top_y, logical_screen(Vec2::new(3840.0, 2160.0), 2.0).y);
        assert_eq!(h4k, height, "4K logical 1080 == the 1077 case");
        assert!((top4k + h4k - 1400.0).abs() < 1e-3);
        // The `max(screenHeight, 1400)` stretch arm is UNREACHABLE in-game:
        // `ForcedMinimumZoom = max(max(1, screenWidth/1920),
        // screenHeight/1200)` (`Main.cs:63694-63696`, `:63703`) keeps the
        // logical screenHeight `(int)(screenHeight / bg_zoom) <= 1200`,
        // always below the 1400 px sheet (1077 here, 1080 at 4K). Pinned only
        // as a helper guard, not as an in-game layout.
        assert_eq!(sky_sheet_dest(bg_top_y, 2000.0).1, 2000.0);
    }

    /// a17-090 witness: the S01 regression guard. The J5-2 test above only
    /// exercises `sky_sheet_dest` with synthetic logical input, so it stayed
    /// green while a17-022 (S01) drew the `DrawSurfaceBG` layers in logical
    /// pixels 1:1 at 2560x1440. `tr-app` has no headless `SpriteRenderer`, so
    /// the real `draw_surface_bg`/`draw_sky` path is pinned structurally
    /// (source scan) plus the device-space endpoint it must reach.
    #[test]
    fn surface_bg_layers_scale_by_bg_zoom_at_2560x1440() {
        fn body<'a>(src: &'a str, name: &str) -> &'a str {
            let start = src.find(name).expect("function present");
            let rest = &src[start..];
            let end = rest.find("\n}\n").expect("function end");
            &rest[..end]
        }
        // The S01 root cause was `draw_tiled` (`bg.rs`) passing the logical
        // `top` and `[tex.w*scale, tex.h*scale]` to `push_screen` without the
        // background matrix's `* bg_zoom` (`Main.cs:63703`, `:63738-63739`).
        // Every surface layer (`draw_front_trees`, `draw_bg_layer*`) funnels
        // through `draw_tiled`, whose quad layout is the pure
        // `tiled_device_quads` helper asserted behaviourally below.
        let bg_src = include_str!("bg.rs").replace("\r\n", "\n");
        let tiled = body(&bg_src, "fn draw_tiled(");
        assert_eq!(
            tiled.matches("tiled_device_quads(").count(),
            1,
            "draw_tiled lays out its bgLoops copies through tiled_device_quads"
        );
        assert_eq!(
            tiled.matches("push_screen(").count(),
            1,
            "draw_tiled has one fixed-count bgLoops push_screen loop"
        );
        assert!(
            body(&bg_src, "pub(crate) fn draw_front_trees(").contains("draw_tiled(")
        );
        assert!(body(&bg_src, "fn draw_bg_layer_impl(").contains("draw_tiled("));
        // Structural: `draw_sky`/`draw_surface_bg` derive their logical screen
        // from `logical_screen(screen, zoom)` (`Main.cs:63736`;
        // `PlayerInput.cs:2542-2545`, `:2579-2587`), feed the logical height
        // to `sky_sheet_dest`, and compensate the back range for the fused
        // frame's `bg_zoom * game_zoom` projection (`draw.rs`'s `world_zoom`).
        let sky_src = include_str!("sky.rs").replace("\r\n", "\n");
        let sky_body = body(&sky_src, "pub(crate) fn draw_sky(");
        assert!(sky_body.contains("let screen_logical = logical_screen(screen, zoom);"));
        assert!(sky_body.contains("sky_sheet_dest(bg_top_y, screen_logical.y)"));
        assert!(sky_body.contains("for s in &mut r.back[back_start..]"));
        let surface_body = body(&sky_src, "pub(crate) fn draw_surface_bg(");
        assert!(surface_body.contains("let screen_logical = logical_screen(screen, zoom);"));
        assert!(surface_body.contains("draw_front_trees("));
        // Behavioural: at 2560x1440 the background pass sees bg_zoom =
        // 171/128 and logical screen [1916, 1077]; the 1400 px `Background_0`
        // sheet maps its logical bottom to `1400 * bg_zoom` device px, past
        // the 1440 px framebuffer bottom (no S01 gap).
        let screen = Vec2::new(2560.0, 1440.0);
        let bg_zoom = 171.0f32 / 128.0;
        let logical = logical_screen(screen, bg_zoom);
        assert_eq!(logical, Vec2::new(1916.0, 1077.0));
        let world_surface = 300.0f64;
        let view_top = world_surface as f32 * 16.0 - screen.y * 0.5 / bg_zoom;
        let bg_top_y = tr_core::sky::sky_bg_top_y(view_top, world_surface) as f32;
        let (top, height) = sky_sheet_dest(bg_top_y, logical.y);
        let sheet_bottom = (top + height) * bg_zoom;
        assert!(
            sheet_bottom >= screen.y,
            "sheet device bottom {sheet_bottom} must reach the framebuffer bottom {}",
            screen.y
        );
        assert!((sheet_bottom - 1400.0 * bg_zoom).abs() < 1e-2);
        // Behavioural: `tiled_device_quads` at 2560x1440 / bg_zoom 171/128
        // maps a 48x300 logical sheet to device-space quads (position and
        // size both `* bg_zoom`): start x = -48/2 = -24 logical, logical width
        // 1916 -> 1916/48 + 2 = 41 copies covering the 2560 px framebuffer.
        let camera = Vec2::new(1000.0, 0.0);
        let quads = crate::render::bg::tiled_device_quads(
            camera, bg_zoom, screen, 48.0, 300.0, 1.0, 0.0, 50.0, 0.0, 0, false, None,
        );
        assert_eq!(quads.len(), 41);
        let (pos0, size) = quads[0];
        assert!(
            (pos0[0] - (-24.0 * bg_zoom)).abs() < 1e-3,
            "first device x {}",
            pos0[0]
        );
        assert!(
            (pos0[1] - 50.0 * bg_zoom).abs() < 1e-3,
            "top device y {}",
            pos0[1]
        );
        assert!((size[0] - 48.0 * bg_zoom).abs() < 1e-3, "device w {}", size[0]);
        assert!((size[1] - 300.0 * bg_zoom).abs() < 1e-3, "device h {}", size[1]);
        let (last_pos, last_size) = quads[quads.len() - 1];
        assert!(
            (last_pos[0] - 1896.0 * bg_zoom).abs() < 1e-3,
            "last device x {}",
            last_pos[0]
        );
        assert!(
            last_pos[0] + last_size[0] >= screen.x,
            "tiled copies cover the framebuffer right edge: {}",
            last_pos[0] + last_size[0]
        );
    }

    /// J5-4: `DrawSurfaceBG_GetFogPower` = `max(cloudAlpha, graveyard*0.92)`.
    #[test]
    fn fog_power_matches_the_max_of_rain_and_graveyard() {
        assert_eq!(fog_power(0.0, 0.0), 0.0);
        assert_eq!(fog_power(0.5, 0.0), 0.5);
        assert!((fog_power(0.0, 0.5) - 0.46).abs() < 1e-6);
        assert_eq!(fog_power(0.3, 0.9), 0.9 * 0.92);
        assert_eq!(fog_power(0.95, 0.9), 0.95);
    }

    /// c2193/c2199 witnesses: `Background_0` is the 48x1400 strip tiled in
    /// logical px (`Main.cs:63741-63742`, `:63762-63784`) — `bgLoops =
    /// screenWidth / backgroundWidth[0] + 2` copies from the `bgStartX`
    /// phase — and the fog `bgLoops` (`:61287`) reads the same
    /// `backgroundWidth[0]` (`background` is always 0), not the last biome
    /// sheet's width.
    #[test]
    fn sky_gradient_and_fog_tile_counts_follow_background_0() {
        assert_eq!(SKY_SHEET_W, 48.0);
        assert_eq!(sky_sheet_loops(1920.0), 42);
        // 2560x1440 has logical width 1916 (bg_zoom 171/128).
        assert_eq!(sky_sheet_loops(1916.0), 41);
        // bgStartX: `(int)(0 - IEEERemainder(screenPosition.X * 0.1, 48) - 24)`.
        assert_eq!(sky_sheet_bg_start_x(0.0), -24.0);
        assert_eq!(sky_sheet_bg_start_x(100.0), -34.0);
        // The copies cover the logical screen from the left edge.
        let logical_w = 1916.0f32;
        let loops = sky_sheet_loops(logical_w);
        let start = sky_sheet_bg_start_x(-37.0);
        assert!(start <= 0.0, "left edge uncovered: {start}");
        assert!(
            start + SKY_SHEET_W * loops as f32 >= logical_w,
            "right edge uncovered: start {start} loops {loops}"
        );
    }

    /// c2196 witness: `ComputeScAdj` (`Main.cs:65699`) receives the LOGICAL
    /// `screenHeight` (int-truncated by `PlayerInput.SetZoom_Background`),
    /// not the physical backbuffer height.
    #[test]
    fn background_sc_adj_uses_logical_screen_height() {
        let mut w = World::new("t".into(), 4200, 1200);
        w.world_surface = 300.0;
        // y = 0, screenHeight = 1077: num = 4800/1077, alt = 2880*0.00025 =
        // 0.72, scAdj = num * (0.45 - 0.72^2) * -500 ≈ 152.4234 (maxTilesY ≤ 1200).
        let logical_h = logical_screen(Vec2::new(2560.0, 1440.0), 171.0 / 128.0).y;
        assert_eq!(logical_h, 1077.0);
        let got = bg_scale_adjust(&w, 0.0, logical_h);
        assert!((got - 152.4234).abs() < 0.01, "scAdj {got}");
        // The pre-fix physical height (1440) lands at ≈ 114.0.
        let physical = bg_scale_adjust(&w, 0.0, 1440.0);
        assert!(
            (got - physical).abs() > 30.0,
            "logical {got} vs physical {physical}"
        );
    }

    /// J5-3: the 13 `SunGradients.BackgroundDrawers` and their sheet-id checks.
    #[test]
    fn the_horizon_drawers_are_the_vanilla_thirteen() {
        let w = World::new("t".into(), 80, 80);
        let drawers = background_gradient_drawers(&w);
        assert_eq!(drawers.len(), 13);
        // `SunGradients.cs:204-219`: the complete 13-row table — each drawer's
        // `(colour, bgAlphaFrontLayer slot)` in order, and every row's
        // check-id list (`BackgroundGradientDrawer.ShouldDrawForTextures`).
        let want_color_slot: [([u8; 3], usize); 13] = [
            ([116, 191, 255], 0),
            ([157, 192, 255], 0),
            ([116, 191, 255], 10),
            ([157, 192, 255], 10),
            ([116, 191, 255], 11),
            ([157, 192, 255], 11),
            ([116, 191, 255], 12),
            ([157, 192, 255], 12),
            ([184, 211, 245], 2),
            ([169, 241, 255], 7),
            ([220, 255, 109], 3),
            ([141, 232, 131], 3),
            ([157, 192, 255], 4),
        ];
        for (row, want) in want_color_slot.iter().enumerate() {
            assert_eq!((drawers[row].0, drawers[row].1), *want, "row {row}");
        }
        let want_check_ids: [&[i32]; 13] = [
            &[176],
            &[179],
            &[176],
            &[179],
            &[176],
            &[179],
            &[176],
            &[179],
            &[248],
            &[263, 268, 269],
            &[59],
            &[284],
            &[283],
        ];
        for (row, want) in want_check_ids.iter().enumerate() {
            assert_eq!(drawer_check_ids(row), *want, "check ids row {row}");
        }
        assert!(drawer_hits(&[176, 10, 11], &[176]));
        assert!(!drawer_hits(&[50, 51, 52], &[176]));
        assert!(drawer_hits(&[268, 1, 2], &[263, 268, 269]));
    }

    /// J5-10 P1: `Main.DrawSurfaceBG`'s cloud-bank `bgStartX` includes the
    /// extra `- num10` (`Main.cs:61072/61107`; `cloudBGX` wrap `:61058-61065`),
    /// so the first tile is never
    /// right of `x=0` even when `cloudBGX` is at its positive wrap edge
    /// (`FocusHelper`-driven wind). The pre-fix formula (no `- num10`) could
    /// start at `+num10`, leaving a hole at the left edge; this pins the fix.
    #[test]
    fn storm_cloud_start_never_uncovers_the_left_edge() {
        let num10 = 169.0f32;
        let mut old_can_start_positive = false;
        // `IEEERemainder` phase spans [-num10/2, num10/2]; `cloudBGX` wraps
        // to [-num10, num10] and is int-truncated before the add.
        for i in -8..=8 {
            let phase = i as f32 / 8.0 * (num10 * 0.5);
            for shift in [
                -num10,
                -num10 * 0.5,
                -1.0,
                0.0,
                1.0,
                num10 * 0.5,
                num10,
            ] {
                let shift = shift as i32 as f32;
                let start = crate::render::bg::cloud_bg_start(phase, num10, shift);
                assert!(
                    start <= 0.0,
                    "left edge uncovered: start={start} phase={phase} shift={shift}"
                );
                assert!(
                    start + 4.0 * num10 > 0.0,
                    "no tile reaches x=0: start={start} phase={phase} shift={shift}"
                );
                // The pre-fix expression (missing the extra `- num10`) is the
                // bug the reviewer flagged.
                let old = (-crate::render::bg::ieee_remainder(phase, num10) - num10 / 2.0) as i32 as f32 + shift;
                if old > 0.0 {
                    old_can_start_positive = true;
                }
            }
        }
        assert!(
            old_can_start_positive,
            "the pre-fix formula must be able to start right of x=0"
        );
    }

    /// The honest fallback: with none of the new sheets packed, every optional
    /// handle is `None`, so `draw_horizon`/`draw_surface_layer`/`fog`/the hell
    /// stack draw nothing instead of inventing a texture.
    #[test]
    fn missing_sky_sheets_degrade_to_none() {
        let atlas = Atlas::build_ref(&[], 1024);
        let w = World::new("t".into(), 80, 80);
        let sky = make_sky_assets(&atlas, &w);
        assert!(sky.fog.is_none(), "no Background_49 -> no fog");
        assert!(sky.colorgradient.is_none());
        assert!(sky.colorgradient_dither.is_none());
        assert!(sky.sunrise.iter().all(Option::is_none));
        assert!(sky.sunset.iter().all(Option::is_none));
        assert!(sky.underworld.iter().all(Option::is_none));
        // J5-5/6: the hallow pair and the evil/crimson/hallow-3 rows degrade
        // too; the atlas supply is an independent blocker.
        assert!(sky.hallow_holy_far.is_none());
        assert!(sky.hallow_holy_near.is_none());
        assert!(sky.evil_far.is_none());
        assert!(sky.evil_near.is_none());
        assert!(sky.crimson_far.is_none());
        assert!(sky.crimson_near.is_none());
        assert!(sky.hallow3_far.is_none());
        assert!(sky.hallow3_near.is_none());
        assert_eq!(sky.cloud_bg_x.get(), [0.0, 0.0]);
    }

    /// J5-8: `Main.DrawSurfaceBG`'s `pushBGTopHack` head and the front loop's
    /// `num7 = -180` (`Main.cs:60970-61022`, `:61014`, `:61194`, `:61280`).
    #[test]
    fn push_bg_top_hack_follows_the_seed_overrides() {
        // Normal world: 30 / -150 (the old hardcoded HACK pair).
        assert_eq!(
            surface_background_top_hack(false, false, false, false, false),
            (30.0, -150.0)
        );
        // Drunk + onlyShimmerOceanWorldsGeneration: -240 / -420.
        assert_eq!(
            surface_background_top_hack(false, true, true, false, false),
            (-240.0, -420.0)
        );
        // Drunk + vampireSeed: -100 / -280.
        assert_eq!(
            surface_background_top_hack(false, true, false, true, false),
            (-100.0, -280.0)
        );
        // Drunk, plain: -180 / -360.
        assert_eq!(
            surface_background_top_hack(false, true, false, false, false),
            (-180.0, -360.0)
        );
        // Drunk + notTheBeesWorld: the `else if (!notTheBeesWorld)` arm is
        // false, so the 30 head survives.
        assert_eq!(
            surface_background_top_hack(false, true, false, false, true),
            (30.0, -150.0)
        );
        // B09 — the front-end arm (`Main.cs:60970-61022`, `:61194`): head
        // 180 + num(=0) and the front loop's pushBGTopHack = 0.
        assert_eq!(
            surface_background_top_hack(true, false, false, false, false),
            (180.0, 0.0)
        );
    }

    /// J5-5: the hallow `Background_18/19` tint (`Main.cs:61141-61153`) —
    /// `(holy - 125) / (600 - 125)`, capped at 0.5 and floored at 0.
    #[test]
    fn hallow_holy_tint_caps_at_half_and_floors_at_zero() {
        assert_eq!(hallow_holy_tint_n18(0), 0.0);
        assert_eq!(hallow_holy_tint_n18(124), 0.0);
        assert_eq!(hallow_holy_tint_n18(125), 0.0);
        // 362 -> 237/475 = 0.498947...; 363 flips past the cap.
        assert!((hallow_holy_tint_n18(362) - 237.0 / 475.0).abs() < 1e-6);
        assert_eq!(hallow_holy_tint_n18(363), 0.5);
        assert_eq!(hallow_holy_tint_n18(600), 0.5);
        assert_eq!(hallow_holy_tint_n18(5000), 0.5);
    }

    /// J5-1: `Main.DrawSurfaceBG` never draws the underground backdrop (the C#
    /// `DoDraw` calls `DrawBackground()` exactly once, `Main.cs:63914`).
    /// Every frame path submits it exactly once: the fused `draw_sky`, the
    /// S1-G-13 `layer_targets` callback and `capture_render`.
    ///
    /// NOTE: this is a STRUCTURAL guard (source scan), not a behavioural one —
    /// `tr-app` has no headless `SpriteRenderer`, so a real frame cannot be
    /// executed in a unit test. It strips comments and string literals before
    /// counting real `draw_background(` call tokens in these three files.
    #[test]
    fn the_underground_backdrop_is_submitted_once_per_frame() {
        // Strip `//` comments and string literals so a prose mention, a doc
        // comment or a renamed local helper cannot be counted as a call.
        fn code_only(src: &str) -> String {
            let mut out = String::with_capacity(src.len());
            let mut chars = src.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '/' && chars.peek() == Some(&'/') {
                    for n in chars.by_ref() {
                        if n == '\n' {
                            out.push('\n');
                            break;
                        }
                    }
                } else if c == '"' {
                    out.push(' ');
                    while let Some(n) = chars.next() {
                        if n == '\\' {
                            chars.next();
                        } else if n == '"' {
                            break;
                        }
                    }
                } else {
                    out.push(c);
                }
            }
            out
        }
        // Normalise the checkout's CRLF so the function-end search is portable.
        let src = code_only(&include_str!("sky.rs").replace("\r\n", "\n"));
        let body_of = |name: &str| {
            let start = src.find(name).expect("function present");
            let rest = &src[start..];
            let end = rest.find("\n}\n").expect("function end");
            &rest[..end]
        };
        let surface_bg = body_of("pub(crate) fn draw_surface_bg(");
        assert!(
            !surface_bg.contains("draw_background("),
            "J5-1: draw_surface_bg must not submit the underground backdrop"
        );
        let sky = body_of("pub(crate) fn draw_sky(");
        assert_eq!(
            sky.matches("draw_background(").count(),
            1,
            "J5-1: draw_sky submits the underground backdrop exactly once"
        );
        // The reverse check the review asked for: the two non-fused paths own
        // exactly one submit each (after the J5-1 tail removal).
        let capture = code_only(&include_str!("../app/capture_render.rs").replace("\r\n", "\n"));
        assert_eq!(
            capture.matches("draw_background(").count(),
            1,
            "J5-1: capture_render owns exactly one underground-backdrop submit"
        );
        let layer_targets =
            code_only(&include_str!("../app/layer_targets.rs").replace("\r\n", "\n"));
        assert_eq!(
            layer_targets.matches("draw_background(").count(),
            1,
            "J5-1: layer_targets owns exactly one underground-backdrop submit"
        );
    }

    /// a17-086 witness — the back-range projection cancellation: with the
    /// fused frame's world projection `bg_zoom * game_zoom` (`draw.rs`'s
    /// `world_zoom`; `sprite.wgsl:118`), a sprite laid out for the C#
    /// `BackgroundViewMatrix` (`zoom = ForcedMinimumZoom`, `Main.cs:63703`)
    /// lands on the same device pixels as the `bg_zoom` projection once
    /// `compensate_back_projection` divides it by `GameZoomTarget`.
    #[test]
    fn a17_sky_back_projection_cancels_game_zoom() {
        let camera = Vec2::new(1000.0, 2000.0);
        let bg_zoom = 2560.0f32 / 1920.0;
        let game_zoom = 1.5f32;
        let world_zoom = bg_zoom * game_zoom;
        let screen = Vec2::new(2560.0, 1440.0);
        // A full-view world rect under the background pass.
        let w = [
            camera.x - screen.x * 0.5 / bg_zoom,
            camera.y - screen.y * 0.5 / bg_zoom,
        ];
        let sz = [screen.x / bg_zoom, screen.y / bg_zoom];
        let (pos, size) = compensate_back_projection(w, sz, camera, game_zoom);
        let map = |p: [f32; 2]| {
            [
                (p[0] - camera.x) * world_zoom + screen.x * 0.5,
                (p[1] - camera.y) * world_zoom + screen.y * 0.5,
            ]
        };
        let tl = map(pos);
        assert!(tl[0].abs() < 0.05 && tl[1].abs() < 0.05, "top-left {tl:?}");
        let br = map([pos[0] + size[0], pos[1] + size[1]]);
        assert!(
            (br[0] - screen.x).abs() < 0.05 && (br[1] - screen.y).abs() < 0.05,
            "bottom-right {br:?}"
        );
        // A rotated sprite keeps its shape under the compensation.
        let rot = 0.4f32;
        let corner = |p: [f32; 2], s: [f32; 2], r: f32| {
            let (sn, cs) = r.sin_cos();
            [p[0] + s[0] * cs - s[1] * sn, p[1] + s[0] * sn + s[1] * cs]
        };
        let got = map(corner(pos, size, rot));
        let cw = corner(w, sz, rot);
        let want = [
            (cw[0] - camera.x) * bg_zoom + screen.x * 0.5,
            (cw[1] - camera.y) * bg_zoom + screen.y * 0.5,
        ];
        assert!(
            (got[0] - want[0]).abs() < 0.05 && (got[1] - want[1]).abs() < 0.05,
            "rotated corner {got:?} vs {want:?}"
        );
        // GameZoomTarget == 1 leaves the sprite untouched.
        let (p1, s1) = compensate_back_projection(w, sz, camera, 1.0);
        assert!(
            (p1[0] - w[0]).abs() < 1e-3
                && (p1[1] - w[1]).abs() < 1e-3
                && (s1[0] - sz[0]).abs() < 1e-3
                && (s1[1] - sz[1]).abs() < 1e-3
        );
    }

    /// a17-083 witness — `DrawSunAndMoon` (`Main.cs:64571-64590`) uses the
    /// LOGICAL `sceneArea.totalWidth = screen / bg_zoom` (`Main.cs:63750-63754`)
    /// and maps the logical body position to device px by `bg_zoom`
    /// (`BackgroundViewMatrix.Zoom`, `:63703`). At 2560x1440 the live
    /// `SpriteViewMatrix.Rebuild` (`SpriteViewMatrix.cs:149`) quantizes the 4/3
    /// `ForcedMinimumZoom` to `bg_zoom = round(128 * 4/3) / 128 = 171/128 =
    /// 1.3359375` (logical screen 1916x1077, `PlayerInput.cs:2542-2545`,
    /// `:2579-2587`): sunrise y = 430 logical -> 574.45 device (not 430),
    /// noon x = 958 logical -> 1279.83 device (screen centre, not the 2560
    /// physical span).
    #[test]
    fn a17_celestial_body_uses_logical_total_width_and_scales_to_device() {
        let screen = Vec2::new(2560.0, 1440.0);
        // Live 2560x1440 bg_zoom: 4/3 quantized to 171/128 (`SpriteViewMatrix.cs:149`).
        let zoom = 171.0f32 / 128.0;
        let sunrise =
            celestial_body_device(0.0, tr_core::sky::DAY_LENGTH, 0, 114.0, screen, zoom, 0.0);
        assert!(
            (sunrise.x - (-114.0 * zoom)).abs() < 1e-3,
            "sunrise x {}",
            sunrise.x
        );
        assert!(
            (sunrise.y - 430.0 * zoom).abs() < 1e-2,
            "sunrise y {} (C# 430 logical -> 574.45 device)",
            sunrise.y
        );
        let noon =
            celestial_body_device(27000.0, tr_core::sky::DAY_LENGTH, 0, 114.0, screen, zoom, 0.0);
        assert!((noon.x - 1279.83).abs() < 1e-2, "noon x {}", noon.x);
        assert!((noon.y - 180.0 * zoom).abs() < 1e-2, "noon y {}", noon.y);
        // bg_zoom 1.5 truncates 2560/1.5 = 1706.667 to 1706 (`SetZoom_Scaled`,
        // `PlayerInput.cs:2585`): at 40505.4 (t = 0.7501) 1706 → 1450.69 →
        // 1450 → (1450 - 114) * 1.5 = 2004, vs 1451.19 → 1451 → 2005.5 raw.
        let dusk = celestial_body_device(
            40505.4,
            tr_core::sky::DAY_LENGTH,
            0,
            114.0,
            screen,
            1.5,
            0.0,
        );
        assert!((dusk.x - 2004.0).abs() < 1e-2, "dusk x {}", dusk.x);
    }

    /// c20545/c20546 — the hallow holy-tile pair's phase (`Main.cs:61121-61132`)
    /// computes `(double)screenPosition.X * 0.17` and `Math.IEEERemainder` in
    /// f64 with `num16 = (int)((double)(2100f * num12) * 1.05)` = 4851. At the
    /// large world X 100002.9609375 both forms truncate to -21; at X 99976.46875
    /// the f32 product rounds to 16996.0 and the remainder to a whole -2408
    /// (phase -17) while the C# f64 form gives -2408.0003 (phase -16): the
    /// pre-fix f32 phase drifts 1 px.
    #[test]
    fn hallow_phase_uses_double_ieee_remainder() {
        let num16 = 4851i32;
        let screen_left = 100002.9609375f32;
        let phase = (0.0
            - ieee_remainder_f64(screen_left as f64 * 0.17, num16 as f64)
            - (num16 / 2) as f64) as i32 as f32;
        assert_eq!(phase, -21.0);
        let drift_x = 99976.46875f32;
        let c_sharp = (0.0
            - ieee_remainder_f64(drift_x as f64 * 0.17, num16 as f64)
            - (num16 / 2) as f64) as i32 as f32;
        assert_eq!(c_sharp, -16.0);
        let old = (0.0
            - crate::render::bg::ieee_remainder(drift_x * 0.17f32, num16 as f32)
            - (num16 / 2) as f32) as i32 as f32;
        assert_eq!(old, -17.0, "the pre-fix f32 phase drifts 1 px");
    }
}

/// A07 M331 (audit-07 MED wave): the generation-only `WorldGen` statics
/// (`drunkWorldGen`, `Main.starGame`) and the documented deviations that
/// stay unported (HorizonClouds misc shader, MartianSky, mushroom glow RNG).
#[cfg(test)]
mod a07_m331_tests {
    use super::*;

    fn body_of<'a>(src: &'a str, name: &str) -> &'a str {
        let start = src.find(name).expect("function present");
        let rest = &src[start..];
        let end = rest.find("\n}\n").expect("function end");
        &rest[..end]
    }

    fn call_body<'a>(src: &'a str, needle: &str) -> &'a str {
        let at = src.find(needle).expect("call present");
        let rest = &src[at..];
        let open = needle.rfind('(').expect("call paren");
        let mut depth = 0i32;
        let mut end = rest.len();
        for (i, &b) in rest.as_bytes().iter().enumerate().skip(open) {
            match b {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = i;
                        break;
                    }
                }
                _ => {}
            }
        }
        &rest[..end]
    }

    /// A07-0104 — `NextHorizonRenderer.cs:327-361`: `CloudsEnd`'s
    /// `GameShaders.Misc["HorizonClouds"]` shading is not ported (no
    /// misc-shader infrastructure; documented deviation in ANALYSIS "Clouds
    /// and stars"). The cloud passes still draw the byte-chain colours.
    #[test]
    fn a07_0104_horizon_clouds_shader_stays_documented_deviation() {
        let src = include_str!("sky.rs").replace("\r\n", "\n");
        assert!(src.contains("GameShaders.Misc[\"HorizonClouds\"]"));
        assert!(src.contains("the documented deviation"));
        let pass = body_of(&src, "fn draw_cloud_pass(");
        assert!(pass.contains("draw_cloud_color("));
        assert!(!pass.contains("miscShaderData"));
    }

    /// A07-0105 — `WorldGen.cs:11238-11241`, `Main.cs:64613-64616`:
    /// `Main.starGame` is set only for the Everything seed while generation
    /// runs and is cleared on the first non-generating draw, so it must
    /// come from the running `WorldLoad` job's ZENITH bit, never from the
    /// persisted `world.seeds` flag.
    #[test]
    fn a07_0105_star_game_is_generation_only() {
        use crate::app::flow::FrontScreen;
        use crate::ui::world_load::WorldLoadState;
        use tr_core::seeds::SeedFlags;

        assert!(!crate::app::star_game_active(None, None));
        assert!(!crate::app::star_game_active(
            None,
            Some(SeedFlags::from(SeedFlags::ZENITH)),
        ));
        let plain = FrontScreen::WorldLoad(Box::new(WorldLoadState::new()));
        assert!(!crate::app::star_game_active(Some(&plain), None));
        let mut state = WorldLoadState::new();
        state.flags.zenith_world = true;
        let zenith = FrontScreen::WorldLoad(Box::new(state));
        assert!(crate::app::star_game_active(Some(&zenith), None));
        assert!(crate::app::star_game_active(
            Some(&plain),
            Some(SeedFlags::from(SeedFlags::ZENITH)),
        ));
        assert!(!crate::app::star_game_active(
            Some(&plain),
            Some(SeedFlags::from(SeedFlags::DRUNK | SeedFlags::REMIX)),
        ));

        let draw = include_str!("../app/frame/draw.rs").replace("\r\n", "\n");
        assert!(!draw.contains("star_game: world"));
        assert!(!draw.contains("let star_game = seeds.contains("));
        assert!(draw.contains("let generation_flags = crate::app::generation_seed_flags("));
        assert!(draw.contains("star_game: generation_flags"));
        assert!(draw.contains("gen_flags.contains(tr_core::seeds::SeedFlags::ZENITH)"));
        let weather = include_str!("../world_sim/weather.rs").replace("\r\n", "\n");
        assert!(!weather.contains("world.seeds.contains(tr_core::seeds::SeedFlags::ZENITH)"));
        assert!(weather.contains("gen_flags.contains(tr_core::seeds::SeedFlags::ZENITH)"));
        let projectiles = include_str!("../world_sim/projectiles.rs").replace("\r\n", "\n");
        assert!(projectiles.contains("crate::app::star_game_active("));
        let frame = include_str!("../app/frame.rs").replace("\r\n", "\n");
        assert!(frame.contains("crate::app::star_game_active("));
        assert!(!frame.contains("set_star_game(self.world.seeds.contains("));
        let scan = include_str!("../world_sim/scene_scan.rs").replace("\r\n", "\n");
        assert!(scan.contains(
            "star_game: generation_flags.contains(tr_core::seeds::SeedFlags::ZENITH)"
        ));
    }

    /// A07-0106 — `NextHorizonRenderer.cs:235-238`, `WorldGen.cs:11123`,
    /// `:11141`: `GetVisibilities`' `gameMenu && drunkWorldGen` kill reads
    /// the generation-only flag (never the persisted DRUNK seed).
    #[test]
    fn a07_0106_drunk_world_gen_is_generation_only() {
        // Pure kill gate: only `game_menu && drunk` zeroes the pair.
        let (mut sunset, mut sunrise) =
            horizon_visibilities(50400.0, true, 1.0, 0.0, 0.0, false);
        let base = (sunset, sunrise);
        assert!(base.0 > 0.0);
        menu_visibility_kill(&mut sunset, &mut sunrise, true, false);
        assert_eq!((sunset, sunrise), base, "persisted DRUNK must not kill");
        menu_visibility_kill(&mut sunset, &mut sunrise, true, true);
        assert_eq!((sunset, sunrise), (0.0, 0.0));
        let (mut night_sunset, mut night_sunrise) = (1.0f32, 1.0f32);
        menu_visibility_kill(&mut night_sunset, &mut night_sunrise, false, true);
        assert_eq!((night_sunset, night_sunrise), (1.0, 1.0), "in-game keeps drawing");

        let src = include_str!("sky.rs").replace("\r\n", "\n");
        let sky = body_of(&src, "pub(crate) fn draw_sky(");
        assert!(!sky.contains("world.seeds.contains(tr_core::seeds::SeedFlags::DRUNK)"));
        assert!(sky.contains("drunk_world_gen: bool,"));
        assert!(sky.contains("let drunk = drunk_world_gen;"));
        let horizon = body_of(&src, "pub(crate) fn draw_horizon(");
        assert!(!horizon.contains("world.seeds.contains(tr_core::seeds::SeedFlags::DRUNK)"));

        let draw = include_str!("../app/frame/draw.rs").replace("\r\n", "\n");
        assert!(
            draw.matches("generation_flags.contains(tr_core::seeds::SeedFlags::DRUNK)")
                .count()
                >= 2,
            "draw.rs modify_horizon_light + draw_sky pass the generation-only flag"
        );
        let horizon_light = call_body(&draw, "crate::render::sky::modify_horizon_light(");
        assert!(!horizon_light.contains("world.seeds"));
        assert!(horizon_light.contains("generation_flags.contains(tr_core::seeds::SeedFlags::DRUNK)"));
        let sky_call = call_body(&draw, "draw_sky(");
        assert!(sky_call.contains("generation_flags.contains(tr_core::seeds::SeedFlags::DRUNK)"));
        let scan = include_str!("../world_sim/scene_scan.rs").replace("\r\n", "\n");
        assert!(!call_body(&scan, "crate::render::sky::modify_horizon_light(")
            .contains("world.seeds"));
        assert!(scan.contains("generation_flags.contains(tr_core::seeds::SeedFlags::DRUNK)"));
        let capture = include_str!("../app/capture_render.rs").replace("\r\n", "\n");
        assert!(!call_body(&capture, "crate::render::sky::draw_horizon(")
            .contains("SeedFlags::DRUNK"));
    }

    /// A5-C0461 / `Main.cs:60975-60989`, `:61023`: `draw_surface_bg` must feed
    /// the generation-only `WorldGen.drunkWorldGen` into the `pushBGTopHack`
    /// head and the `!drunkWorldGen` mountains/storm block gate (not a
    /// hardcoded `false`).
    #[test]
    fn a5_c0461_draw_surface_bg_uses_drunk_world_gen() {
        // Pure head-hack truth table (drunk arm already tested, pin the
        // C#-exact `num` mapping once more with `game_menu` off).
        assert_eq!(
            surface_background_top_hack(false, true, false, false, false),
            (-180.0, -360.0),
            "drunk world: num = -180"
        );
        assert_eq!(
            surface_background_top_hack(false, false, false, false, false),
            (30.0, -150.0),
            "non-drunk world: num = 30"
        );

        let src = include_str!("sky.rs").replace("\r\n", "\n");
        let surface = body_of(&src, "pub(crate) fn draw_surface_bg(");
        assert!(
            surface.contains(&["let drunk = ", "drunk_world_gen;"].concat()),
            "draw_surface_bg must bind drunk to the generation-only flag"
        );
        // Split so this witness cannot match its own text.
        let hardcoded = ["let drunk = ", "false;"].concat();
        assert!(
            !surface.contains(&hardcoded),
            "hardcoded `let drunk = false` must stay deleted"
        );
        assert!(surface.contains(
            &["let mountains_block = background_enabled && should_draw_surface && !drunk && bg_block;"].concat()
        ));
        assert!(surface.contains(
            &["surface_background_top_hack(game_menu, drunk, only_shimmer, vampire, not_the_bees)"].concat()
        ));
    }

    /// A07-0107 — `Main.cs:61004-61011`: the `Martian` sky activation edge
    /// stays unported: `MartianSky` (UFO `Extra_5`/`Extra_6` + glow masks
    /// 90/91, its own update/draw/RNG) and its assets are absent.
    #[test]
    fn a07_0107_martian_sky_activation_remains_unported() {
        let src = include_str!("sky.rs").replace("\r\n", "\n");
        let surface = body_of(&src, "pub(crate) fn draw_surface_bg(");
        assert!(surface.contains("A07-0107"));
        // (split so this witness does not match its own test name)
        assert!(!src.contains(["mod ", "martian", "_sky"].concat().as_str()));
        let assets = include_str!("../assets.rs").replace("\r\n", "\n");
        assert!(!assets.contains(["\"Extra", "_5\""].concat().as_str()));
        assert!(!assets.contains(["\"Extra", "_6\""].concat().as_str()));
    }

    /// A07-0108 — `Main.cs:61681`: the mushroom glow's `Main.rand.Next(28, 42)`
    /// stays the documented deviation (the draw path never advances the
    /// simulation RNG stream; ANALYSIS "Deviation (Mushroom glow RNG)").
    #[test]
    fn a07_0108_mushroom_glow_rng_stays_documented_deviation() {
        let src = include_str!("sky.rs").replace("\r\n", "\n");
        let surface = body_of(&src, "pub(crate) fn draw_surface_bg(");
        assert!(surface.contains("next_rand(&mut seed)"));
        assert!(surface.contains("A07-0108"));
    }

}
