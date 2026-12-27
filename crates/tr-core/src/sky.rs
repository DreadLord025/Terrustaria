//! `Main.DrawSunAndMoon` (`Terraria/Main.cs:64562`) and `Main.SetBackColor`
//! (`Terraria/Main.cs:65170`) — the pure maths behind the sun and moon.
//!
//! Everything here is in *screen* pixels (the `SpriteBatch` space the original
//! uses): `x`/`y` are the sprite centres because `DrawSunAndMoon` draws with
//! `origin = value.Size() / 2`. The renderer turns these into world positions.

/// `Main.time` length of the day: `0..54000`.
pub const DAY_LENGTH: f64 = 54000.0;
/// `Main.time` length of the night: `0..32400`.
pub const NIGHT_LENGTH: f64 = 32400.0;

/// `DrawSunAndMoon` placement of one celestial body. The original computes the
/// sun and the moon with the *same* expressions, differing only in the period
/// (`54000` sun / `32400` moon) and in the day branch's `scale *= 1.1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelestialBody {
    /// `num3`/`num6`: centre x in screen pixels.
    pub x: f32,
    /// `num4`/`num7`: centre y in screen pixels (before `Main.sunModY`/`moonModY`,
    /// which is always 0 outside the title screen).
    pub y: f32,
    /// `num5`/`num8`: sprite scale.
    pub scale: f32,
    /// `rotation`/`num9`: clockwise radians around the centre.
    pub rotation: f32,
}

/// `DrawSunAndMoon` geometry for one body. `bg_top_y` is `(int)sceneArea.bgTopY`,
/// `tex_w` the source texture width and `total_width` the window width
/// (`SceneArea.totalWidth = Main.screenWidth`).
pub fn celestial_body(
    time: f64,
    period: f64,
    bg_top_y: i32,
    tex_w: f32,
    total_width: f32,
) -> CelestialBody {
    let t = time / period;
    // `(int)(Main.time / period * (totalWidth + width * 2)) - width`
    let span = (total_width + tex_w * 2.0) as f64;
    let x = (t * span) as i32 as f32 - tex_w;
    // `Math.Pow(Math.Abs(Main.time / period * 2.0 - 1.0), 2.0)`
    let d = (t * 2.0 - 1.0).abs().powi(2);
    let y = (bg_top_y as f64 + d * 250.0 + 180.0) as i32 as f32;
    CelestialBody {
        x,
        y,
        scale: (1.2 - d * 0.4) as f32,
        rotation: t as f32 * 2.0 - 7.3,
    }
}

pub fn celestial_mod_y_decay(v: i16) -> i16 {
    // `Main.cs:64698-64699`: `sunModY = (short)((double)sunModY * 0.999)`
    // (truncates toward zero each draw frame).
    ((v as f64) * 0.999) as i16
}

/// `Main.bgTopY` for the in-game sky pass (`Main.cs:63745`), an `int`:
/// `(-screenPosition.Y) / (worldSurface * 16 - 600) * 200`. `view_top` is
/// `Main.screenPosition.Y`. This is the raw formula; `Main.cs:63746-63749`
/// additionally pins `bgTopY` to 0 when `gameMenu || netMode == 2`, which the
/// sky pass applies in `render::sky::sky_plane_top_y` (A06-0040).
pub fn sky_bg_top_y(view_top: f32, world_surface: f64) -> i32 {
    ((-view_top) / (world_surface as f32 * 16.0 - 600.0) * 200.0) as i32
}

/// `Main.UpdateAtmosphereTransparencyToSkyColor` (`Main.cs:64901-64917`): the
/// atmosphere density `Main.atmo` — 1 at the surface, fading to 0 as the view
/// descends. `y` is the pixel height the caller passes (`Main.cs:63687`:
/// `screenPosition.Y + screenHeight / 2`); `world_surface` is
/// `Main.worldSurface` and `max_tiles_x` is `Main.maxTilesX`. The menu /
/// dedicated-server override (`:64914-64917`, force 1) has no in-world caller
/// in the port and is not reproduced.
pub fn atmosphere_transparency(y: f32, world_surface: f64, max_tiles_x: i32) -> f32 {
    // `num = Main.maxTilesX / 4200f` (`:64903`); the numerator computes in
    // f32, the division by `worldSurface / 5.0` in f64 (`:64905`), and the
    // result casts back to f32 before the clamps.
    let num = max_tiles_x as f32 / 4200.0;
    let num = num * num;
    let numer = y / 16.0 - (65.0 + 10.0 * num);
    let atmo = (numer as f64 / (world_surface / 5.0)) as f32;
    atmo.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sun_peaks_centred_at_noon() {
        // Noon (time = 27000) is the vertex of the arc: centred, highest, full size.
        let b = celestial_body(27000.0, DAY_LENGTH, 0, 114.0, 1706.0);
        assert_eq!(b.x, 853.0); // window centre; `(0.5 * (1706 + 228)) - 114`
        assert_eq!(b.y, 180.0); // d = 0 -> bgTopY + 180
        assert_eq!(b.scale, 1.2);
        assert!((b.rotation - -6.3).abs() < 1e-6);
    }

    #[test]
    fn sun_rises_at_left_edge_offscreen() {
        // Sunrise (time = 0): one texture width left of the screen, at the arc base.
        let b = celestial_body(0.0, DAY_LENGTH, 0, 114.0, 1706.0);
        assert_eq!(b.x, -114.0);
        assert_eq!(b.y, 430.0); // d = 1 -> 0 + 250 + 180
        assert_eq!(b.scale, 0.8);
        assert!((b.rotation - -7.3).abs() < 1e-6);
    }

    #[test]
    fn moon_uses_the_night_period() {
        // Midnight (time = 16200 of 32400) mirrors noon for the moon.
        let b = celestial_body(16200.0, NIGHT_LENGTH, 0, 50.0, 1706.0);
        assert_eq!(b.x, 853.0); // (0.5 * (1706 + 100)) - 50
        assert_eq!(b.y, 180.0);
        assert_eq!(b.scale, 1.2);
    }

    #[test]
    fn bg_top_y_tracks_the_camera() {
        // At screenPosition.Y = 0 the sky anchor is 0; it drops 200 px as the
        // camera reaches the surface (worldSurface * 16 - 600).
        assert_eq!(sky_bg_top_y(0.0, 400.0), 0);
        assert_eq!(sky_bg_top_y(400.0 * 16.0 - 600.0, 400.0), -200);
    }

    #[test]
    fn colours_are_white_at_midday_and_blue_at_midnight() {
        // The ramps now live in `sky_color::set_back_color` (W4-g70 lane 8);
        // these pin the same expectations through the full chain.
        let mut i = crate::sky_color::BackColorInputs {
            time: 27000.0,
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
        assert_eq!(crate::sky_color::set_back_color(&i).sun, [255, 255, 255]);
        // Night past 16200: the moon ramp straightens towards white — but
        // the `:65636-65639` reset makes it plain white outside a blood moon.
        i.day = false;
        i.time = 32400.0;
        assert_eq!(crate::sky_color::set_back_color(&i).moon, [255, 255, 255]);
        // Early night under a blood moon keeps the red tint (215,225,255).
        i.time = 0.0;
        i.blood_moon = true;
        assert_eq!(crate::sky_color::set_back_color(&i).moon, [215, 225, 255]);
    }

    // --- UpdateAtmosphereTransparencyToSkyColor (Main.cs:64901-64917) ---

    #[test]
    fn atmo_is_one_at_the_surface() {
        // Small world (4200x1200): num = 1, surface = 300; at the surface row
        // `y/16 = 300`: `(300 - 75) / 60 = 3.75` -> clamped to 1.
        assert_eq!(atmosphere_transparency(4800.0, 300.0, 4200), 1.0);
    }

    #[test]
    fn atmo_fades_with_depth_and_clamps() {
        // Zero point: `y/16 = 65 + 10*num^2` = 75 tiles = 1200 px.
        assert_eq!(atmosphere_transparency(1200.0, 300.0, 4200), 0.0);
        // Below it the raw value is negative -> clamped to 0.
        assert_eq!(atmosphere_transparency(800.0, 300.0, 4200), 0.0);
        // Surface 500 ramps to 1 at `y/16 = 75 + 100` = 2800 px; the midpoint
        // is `y/16 = 125` = 2000 px.
        let half = atmosphere_transparency(2000.0, 500.0, 4200);
        assert!((half - 0.5).abs() < 1e-4, "{half}");
        assert_eq!(atmosphere_transparency(0.0, 500.0, 4200), 0.0);
    }

}
