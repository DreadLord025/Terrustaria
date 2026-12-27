//! `Main.SetBackColor` (`Main.cs:65170-65643`) — the whole sky-colour chain in
//! XNA byte space: the day/night ramps, the blood-moon night, the rain and
//! graveyard dims, the four biome influences, the moon-phase light floor, the
//! solar-eclipse tint, the remix override and the lightning flash, ending in
//! `ModifyHorizonLight`. The pure outputs are [`BackColors`]; the caller
//! (`app/frame/draw.rs`) applies `ApplyColorOfTheSkiesToTiles` and
//! `UpdateAtmosphereTransparencyToSkyColor` after it, exactly like `Main.Draw`
//! (`Main.cs:63675-63687`).
//!
//! Deliberate remainders (documented in `docs/research/79-doc-sweep-sky.md`):
//! the aurora tint (`AuroraSky.ModifyTileColor`, `Main.cs:65641`) is ported
//! as [`aurora_modify_tile_color`], but tr-app has no Aurora sky state
//! (`_opacity` / `_lastSkyColor`) to feed it yet. The Don't Starve arms are
//! coded behind the world's seed flag. The menu/server flat-35 night
//! (`Main.cs:65278-65283`) is live through
//! [`BackColorInputs::in_game_menu_or_server`].

use crate::World;

/// `Main.SetBackColor`'s three outputs (`out sunColor, out moonColor` +
/// `Main.ColorOfTheSkies`), as sRGB bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackColors {
    pub bg: [u8; 3],
    pub sun: [u8; 3],
    pub moon: [u8; 3],
    /// `Main.eclipseLight` after the step (`Main.cs:65563-65578`) — the caller
    /// stores it back (it decays across frames).
    pub eclipse_light: f32,
}

/// `InfoToSetBackColor` (`Main.cs:63675-63685`): the scene influences the draw
/// pass snapshots. The ratios are the raw `count / TileMax` floats — NOT the
/// zone thresholds (`SceneMetrics.cs:923-939`: Corruption/Crimson max 1000,
/// Jungle 700, Mushroom 160).
#[derive(Clone, Copy, Debug)]
pub struct BackColorInputs {
    pub time: f64,
    pub day: bool,
    /// `Main.moonPhase` (0 = full, `Enums/MoonPhase.cs`); the C# field is an
    /// `int` (`WorldFile.cs:2100`), so the snapshot carries the raw int.
    pub moon_phase: i32,
    /// `info.BloodMoonActive` = `Main.bloodMoon || SceneMetrics.BloodMoonMonolith
    /// || LocalPlayer.bloodMoonMonolithShader` (`Main.cs:63683`).
    /// `DontStarveSeed.ModifyMinimumLightColorAtNight` reads the bare
    /// `Main.bloodMoon` instead (`DontStarveSeed.cs:47`), so the live snapshot is
    /// built as a [`WorldBackColorInputs`] that carries both. The player-shader
    /// term is `Player.ApplyShader`'s item-4054 arm (`Player.cs:14335-14356`,
    /// called at `:14308`/`:14879` and reset at `:18568`): that player field
    /// is unported, so [`inputs_from`] ORs only the first two terms.
    pub blood_moon: bool,
    pub eclipse: bool,
    /// The previous frame's `Main.eclipseLight`.
    pub eclipse_light: f32,
    /// `Main.cloudAlpha`.
    pub cloud_alpha: f32,
    /// `Main.atmo` (`UpdateAtmosphereTransparencyToSkyColor`).
    pub atmo: f32,
    /// `Main.GraveyardVisualIntensity`.
    pub graveyard: f32,
    /// `EvilTileCount / CorruptionTileMax` (1000).
    pub corruption: f32,
    /// `BloodTileCount / CrimsonTileMax` (1000).
    pub crimson: f32,
    /// `JungleTileCount / JungleTileMax` (700).
    pub jungle: f32,
    /// `Main.SmoothedMushroomLightInfluence`.
    pub mushroom: f32,
    /// `Main.lightning`.
    pub lightning: f32,
    /// `Main.remixWorld` (the in-game flag; `remixWorldGen` only matters while
    /// generating, which the port completes before the frame loop).
    pub remix: bool,
    /// `Main.dontStarveWorld`.
    pub dont_starve: bool,
    /// `Lighting.NotRetro` (`Lighting.cs:63-73`): mode is neither Retro nor
    /// Trippy.
    pub not_retro: bool,
    /// `info.isInGameMenuOrIsServer` = `gameMenu || netMode == 2`
    /// (`Main.cs:63677`): gates the flat-35 night sky (`:65278-65283`) and the
    /// menu/server `EvilTileCount` overwrite (`:63642-63646`).
    pub in_game_menu_or_server: bool,
    /// Bare `Main.gameMenu` (without the `netMode == 2` term): the remix
    /// flatten (`Main.cs:65618`, `remixWorld && !gameMenu`) tests this, not
    /// `isInGameMenuOrIsServer`.
    pub game_menu: bool,
}

/// The live snapshot: [`BackColorInputs`] plus `Main.bloodMoon`'s raw value.
///
/// `SetBackColor` receives the composite `info.BloodMoonActive`
/// (`Main.cs:63683`) in [`BackColorInputs::blood_moon`], but
/// `DontStarveSeed.ModifyMinimumLightColorAtNight` reads the bare
/// `Main.bloodMoon` field (`DontStarveSeed.cs:47`), which is NOT ORed with
/// `SceneMetrics.BloodMoonMonolith`. Carrying both keeps the two reads apart.
#[derive(Clone, Copy, Debug)]
pub struct WorldBackColorInputs {
    /// The `InfoToSetBackColor` fields (`Main.cs:63675-63685`).
    pub inputs: BackColorInputs,
    /// `Main.bloodMoon` — the event itself, without the monolith term.
    pub main_blood_moon: bool,
}

/// What [`set_back_color`] needs from a snapshot: the composite inputs and the
/// raw `Main.bloodMoon` used by the Don't Starve floor.
pub trait BackColorSource {
    /// The `InfoToSetBackColor` snapshot (`Main.cs:63675-63685`).
    fn back_color_inputs(&self) -> &BackColorInputs;
    /// `Main.bloodMoon` (`DontStarveSeed.cs:47`).
    fn main_blood_moon(&self) -> bool;
}

impl BackColorSource for BackColorInputs {
    fn back_color_inputs(&self) -> &BackColorInputs {
        self
    }

    /// A bare [`BackColorInputs`] has no separate raw value, so the composite
    /// field is the best available stand-in (only the live
    /// [`WorldBackColorInputs`] path can distinguish the monolith case).
    fn main_blood_moon(&self) -> bool {
        self.blood_moon
    }
}

impl BackColorSource for WorldBackColorInputs {
    fn back_color_inputs(&self) -> &BackColorInputs {
        &self.inputs
    }

    fn main_blood_moon(&self) -> bool {
        self.main_blood_moon
    }
}

/// The `(byte)` cast of a float expression: C# converts via `(int)` first
/// (truncate toward zero) and the byte cast wraps mod 256. Every ramp below
/// stays inside 0..255 by construction, so the wrap never fires.
#[inline]
fn b(v: f32) -> u8 {
    (v as i32) as u8
}

/// `Main.GetMoonPhase()`'s minimal-light grade (`Main.cs:65510-65531`):
/// Full 19, three-quarters 17, half 15, quarter 13, new 11. The C# seeds
/// `minimalLight = 15` before the `switch` and has no `default` arm, so any
/// out-of-range phase keeps 15 (the port must NOT mask with `& 7`, which would
/// fold e.g. 8 onto Full's 19).
fn minimal_light(moon_phase: i32) -> u8 {
    match moon_phase {
        0 => 19,
        1 | 7 => 17,
        2 | 6 => 15,
        3 | 5 => 13,
        4 => 11,
        _ => 15,
    }
}

/// `DontStarveSeed.ModifyMinimumLightColorAtNight` (`DontStarveSeed.cs:24-51`):
/// every phase but full floors at 1, full at 45; an out-of-range phase keeps
/// the caller's seed 15 (the `switch` has no `default`, `Main.cs:65510`), and
/// `Main.bloodMoon` lifts to 35. The phase test is the raw
/// `Main.GetMoonPhase() == MoonPhase.Full` (0), not a masked value.
fn dont_starve_minimal_light(moon_phase: i32, main_blood_moon: bool) -> u8 {
    let m = match moon_phase {
        0 => 45,
        1..=7 => 1,
        _ => 15,
    };
    if main_blood_moon { m.max(35) } else { m }
}

/// `DontStarveSeed.ModifyNightColor` (`DontStarveSeed.cs:9-22`): off the full
/// moon the night darkens to black at midnight and back — a double
/// `Utils.Remap` lerp over the night fraction.
fn dont_starve_night(bg: [u8; 3], moon_phase: i32, time: f64) -> [u8; 3] {
    // `Main.GetMoonPhase() != MoonPhase.Full` (`DontStarveSeed.cs:11`): the raw
    // cast, so only phase 0 skips the darkening.
    if moon_phase == 0 {
        return bg;
    }
    let remap = |v: f32, lo: f32, hi: f32| ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
    let f = (time / 32400.0) as f32;
    let to_black = remap(f, 0.0, 0.5);
    let back = remap(f, 0.5, 1.0);
    std::array::from_fn(|c| {
        // `DontStarveSeed.cs:19`: `Color.Lerp(Color.Lerp(bg, black, amount),
        // bg, amount2)` — XNA `Color.Lerp` truncates each channel to a byte,
        // so the inner lerp is quantised before the outer one
        // (`(int)MathHelper.Lerp(R, 0, amount)` -> `R + (0 - R) * amount`).
        let from = bg[c] as f32;
        let darkened = b(from + (0.0 - from) * to_black) as f32;
        b(darkened + (from - darkened) * back)
    })
}

/// `DontStarveSeed.FixBiomeDarkness` (`DontStarveSeed.cs:53-61`): the biome
/// tint can never BRIGHTEN a channel on the seed — each result clamps to the
/// pre-tint byte.
fn fix_biome_darkness(orig: [u8; 3], rgb: [i32; 3], dont_starve: bool) -> [u8; 3] {
    std::array::from_fn(|c| {
        let v = rgb[c];
        if dont_starve {
            (v.min(orig[c] as i32)) as u8
        } else {
            v as u8
        }
    })
}

/// `Main.SetBackColor` (`Main.cs:65170-65643`), verbatim in order. The horizon
/// blend (`:65640`) runs AFTER this in the caller — it needs the gradient
/// tables that live in `render::sky`.
pub fn set_back_color<S: BackColorSource>(source: &S) -> BackColors {
    let main_blood_moon = source.main_blood_moon();
    let i = source.back_color_inputs();
    let num = i.time;
    let mut bg = [255u8; 3];
    let mut sun = [255u8; 3];
    let mut moon = [255u8; 3];
    // --- the day ramps (`:65178-65210`). The first `if` is NOT chained to the
    // second pair, so a time inside both windows would take both (unreachable
    // on the 0..54000 day).
    if i.day {
        if num < 13500.0 {
            let t = (num / 13500.0) as f32;
            sun = [b(t * 200.0 + 55.0), b(t * 180.0 + 75.0), b(t * 250.0 + 5.0)];
            bg = [b(t * 230.0 + 25.0), b(t * 220.0 + 35.0), b(t * 220.0 + 35.0)];
        }
        if num > 45900.0 {
            let t = (1.0 - (num / 54000.0 - 0.85) * 6.666_666_666_666_667) as f32;
            sun = [b(t * 120.0 + 55.0), b(t * 100.0 + 25.0), b(t * 120.0 + 55.0)];
            bg = [b(t * 200.0 + 35.0), b(t * 85.0 + 35.0), b(t * 135.0 + 35.0)];
        } else if num > 37800.0 {
            let t = (1.0 - (num / 54000.0 - 0.7) * 6.666_666_666_666_667) as f32;
            sun = [b(t * 80.0 + 175.0), b(t * 130.0 + 125.0), b(t * 100.0 + 155.0)];
            bg = [b(t * 20.0 + 235.0), b(t * 135.0 + 120.0), b(t * 85.0 + 170.0)];
        }
    }
    // --- the night ramps (`:65211-65263`).
    if !i.day {
        if i.blood_moon {
            if num < 16200.0 {
                let t = (1.0 - num / 16200.0) as f32;
                moon = [b(t * 10.0 + 205.0), b(t * 170.0 + 55.0), b(t * 200.0 + 55.0)];
                bg = [b(40.0 - t * 40.0 + 35.0), b(t * 20.0 + 15.0), b(t * 20.0 + 15.0)];
            } else {
                let t = ((num / 32400.0 - 0.5) * 2.0) as f32;
                // `:65228-65233`: the C# writes the pale ramp and then
                // OVERWRITES it with the red one — the second triple wins.
                moon = [b(t * 50.0 + 205.0), b(t * 100.0 + 155.0), b(t * 100.0 + 155.0)];
                moon = [b(t * 10.0 + 205.0), b(t * 170.0 + 55.0), b(t * 200.0 + 55.0)];
                bg = [b(40.0 - t * 40.0 + 35.0), b(t * 20.0 + 15.0), b(t * 20.0 + 15.0)];
            }
        } else if num < 16200.0 {
            let t = (1.0 - num / 16200.0) as f32;
            moon = [b(t * 10.0 + 205.0), b(t * 70.0 + 155.0), b(t * 100.0 + 155.0)];
            bg = [b(t * 30.0 + 5.0), b(t * 30.0 + 5.0), b(t * 30.0 + 5.0)];
        } else {
            let t = ((num / 32400.0 - 0.5) * 2.0) as f32;
            moon = [b(t * 50.0 + 205.0), b(t * 100.0 + 155.0), b(t * 100.0 + 155.0)];
            bg = [b(t * 20.0 + 5.0), b(t * 30.0 + 5.0), b(t * 30.0 + 5.0)];
        }
        if i.dont_starve {
            bg = dont_starve_night(bg, i.moon_phase, num);
        }
    }
    // --- rain dim (`:65264-65270`), graveyard dim (`:65271-65277`).
    if i.cloud_alpha > 0.0 && !i.remix {
        let n = 1.0 - i.cloud_alpha * 0.9 * i.atmo;
        bg = bg.map(|c| b(c as f32 * n));
    }
    if i.graveyard > 0.0 && !i.remix {
        let n = 1.0 - i.graveyard * 0.6;
        bg = bg.map(|c| b(c as f32 * n));
    }
    // `:65278-65283`: `if (isInGameMenuOrIsServer && !dayTime)` forces a flat
    // 35 grey so the title/front screen and a server keep a visible night sky
    // instead of falling to the ramp's near-black.
    if i.in_game_menu_or_server && !i.day {
        bg = [35, 35, 35];
    }
    // --- corruption (`:65284-65334`).
    if i.corruption > 0.0 {
        let n = i.corruption.min(1.0);
        let rgb = [
            bg[0] as i32 - (90.0 * n * (bg[0] as f32 / 255.0)) as i32,
            bg[1] as i32 - (140.0 * n * (bg[1] as f32 / 255.0)) as i32,
            bg[2] as i32 - (70.0 * n * (bg[2] as f32 / 255.0)) as i32,
        ]
        .map(|v| v.max(15));
        bg = fix_biome_darkness(bg, rgb, i.dont_starve);
        let rgb = [
            sun[0] as i32 - (100.0 * n * (sun[0] as f32 / 255.0)) as i32,
            sun[1] as i32 - (100.0 * n * (sun[1] as f32 / 255.0)) as i32,
            // `:65318`: the B term multiplies by 0f — a no-op subtraction.
            sun[2] as i32 - (0.0 * n * (sun[2] as f32 / 255.0)) as i32,
        ]
        .map(|v| v.max(15));
        sun = rgb.map(|v| v as u8);
    }
    // --- crimson (`:65335-65384`). `:65345`'s R term reads the G byte —
    // verbatim.
    if i.crimson > 0.0 {
        let n = i.crimson.min(1.0);
        let rgb = [
            bg[0] as i32 - (40.0 * n * (bg[1] as f32 / 255.0)) as i32,
            bg[1] as i32 - (110.0 * n * (bg[1] as f32 / 255.0)) as i32,
            bg[2] as i32 - (140.0 * n * (bg[2] as f32 / 255.0)) as i32,
        ]
        .map(|v| v.max(15));
        bg = fix_biome_darkness(bg, rgb, i.dont_starve);
        // `:65367-65368`: only G and B drop; R keeps its value.
        let rgb = [
            sun[0] as i32,
            sun[1] as i32 - (90.0 * n * (sun[1] as f32 / 255.0)) as i32,
            sun[2] as i32 - (110.0 * n * (sun[2] as f32 / 255.0)) as i32,
        ]
        .map(|v| v.max(15));
        sun = rgb.map(|v| v as u8);
    }
    // --- jungle (`:65385-65441`): R and B drop, G untouched (the >255 clamp
    // at `:65397` is dead on a byte input).
    if i.jungle > 0.0 {
        let n = i.jungle.min(1.0);
        let rgb = [
            (bg[0] as i32 - (40.0 * n * (bg[0] as f32 / 255.0)) as i32).clamp(15, 255),
            (bg[1] as i32).clamp(15, 255),
            (bg[2] as i32 - (70.0 * n * (bg[2] as f32 / 255.0)) as i32).max(15),
        ];
        bg = fix_biome_darkness(bg, rgb, i.dont_starve);
        let rgb = [
            sun[0] as i32 - (30.0 * n * (sun[0] as f32 / 255.0)) as i32,
            sun[1] as i32,
            sun[2] as i32 - (10.0 * n * (sun[2] as f32 / 255.0)) as i32,
        ]
        .map(|v| v.max(15));
        sun = rgb.map(|v| v as u8);
    }
    // --- mushroom (`:65442-65509`): NO 1.0 cap on the influence (the smoothed
    // value is already clamped upstream). The moon's G term reads moon.R and
    // the R term reads moon.G (`:65491-65492`) — verbatim cross-reads.
    if i.mushroom > 0.0 {
        let n = i.mushroom;
        let rgb = [
            bg[0] as i32 - (250.0 * n * (bg[0] as f32 / 255.0)) as i32,
            bg[1] as i32 - (250.0 * n * (bg[1] as f32 / 255.0)) as i32,
            bg[2] as i32 - (250.0 * n * (bg[2] as f32 / 255.0)) as i32,
        ]
        .map(|v| v.max(15));
        bg = fix_biome_darkness(bg, rgb, i.dont_starve);
        let rgb = [
            sun[0] as i32 - (30.0 * n * (sun[0] as f32 / 255.0)) as i32,
            sun[1] as i32 - (10.0 * n * (sun[1] as f32 / 255.0)) as i32,
            sun[2] as i32 - (10.0 * n * (sun[2] as f32 / 255.0)) as i32,
        ]
        .map(|v| v.max(15));
        sun = rgb.map(|v| v as u8);
        let rgb = [
            moon[0] as i32 - (170.0 * n * (moon[1] as f32 / 255.0)) as i32,
            moon[1] as i32 - (140.0 * n * (moon[0] as f32 / 255.0)) as i32,
            moon[2] as i32 - (190.0 * n * (moon[2] as f32 / 255.0)) as i32,
        ]
        .map(|v| v.max(15));
        moon = rgb.map(|v| v as u8);
    }
    // --- the moon-phase floor (`:65510-65547`), then the blood-moon floor 25
    // (`:65548-65562`).
    let floor = if i.dont_starve {
        // `DontStarveSeed.cs:47` reads the bare `Main.bloodMoon`, not the
        // composite `info.BloodMoonActive` used by the ramps above.
        dont_starve_minimal_light(i.moon_phase, main_blood_moon)
    } else {
        minimal_light(i.moon_phase)
    };
    bg = bg.map(|c| c.max(floor));
    if i.blood_moon {
        bg = bg.map(|c| c.max(25));
    }
    // --- the eclipse step (`:65563-65616`): the light rides the day clock
    // (time / 1242, capped at 1) and decays 0.01 per call otherwise.
    let mut eclipse_light = i.eclipse_light;
    if i.eclipse && i.day {
        eclipse_light = ((num / 1242.0) as f32).min(1.0);
    } else if eclipse_light > 0.0 {
        eclipse_light -= 0.01;
        if eclipse_light < 0.0 {
            eclipse_light = 0.0;
        }
    }
    if eclipse_light > 0.0 {
        let (nr, ng, nb) = (
            1.0 - 0.925 * eclipse_light,
            1.0 - 0.96 * eclipse_light,
            1.0 - eclipse_light,
        );
        bg = [
            b(bg[0] as f32 * nr).max(20),
            b(bg[1] as f32 * ng).max(10),
            b(bg[2] as f32 * nb),
        ];
        sun = [255, 127, 67];
        if !i.not_retro {
            bg = [bg[0].max(20), bg[1].max(14), bg[2].max(6)];
        }
    }
    // --- remix override (`:65618-65623`) and the lightning flash
    // (`:65624-65635`, `MathHelper.Lerp` toward white).
    // C#: `if ((remixWorld && !gameMenu) || WorldGen.remixWorldGen)` — the
    // generation-time `remixWorldGen` term is already over by the frame loop
    // (`Main.remixWorld` only, see [`BackColorInputs::remix`]), so the gate is
    // the `!gameMenu` half against the bare `Main.gameMenu` (`:63677`'s
    // `isInGameMenuOrIsServer` also folds in `netMode == 2`, which must NOT
    // suppress this flatten).
    if i.remix && !i.game_menu {
        bg = [1, 1, 1];
    }
    if i.lightning > 0.0 {
        bg = bg.map(|c| {
            let v = c as f32 / 255.0;
            b((v + (1.0 - v) * i.lightning) * 255.0)
        });
    }
    // `:65636-65639`: the moon is white unless the blood moon is up — the
    // night ramps above only survive through the blood-moon arm.
    if !i.blood_moon {
        moon = [255, 255, 255];
    }
    BackColors { bg, sun, moon, eclipse_light }
}

/// `AuroraSky.ModifyTileColor` (`AuroraSky.cs:410-422`): the final tint of
/// `Main.SetBackColor` (`Main.cs:65641`, intensity `0.08f`), applied after
/// `ModifyHorizonLight` (`:65640`) and before `ColorOfTheSkies` is stored
/// (`:65642`). With an active Aurora sky (`SkyManager["Aurora"]`) and
/// `_opacity > 0`, every phase except `MoonPhase.QuarterAtLeft` (3) lerps the
/// colour toward the aurora's `_lastSkyColor` by `opacity * intensity`
/// (`Color.Lerp`; `lastSkyColor.A = 255` only fixes alpha, which the RGB
/// [`BackColors`] does not carry). `opacity <= 0` (no active sky) leaves the
/// colour unchanged. The port has no Aurora sky state yet, so nothing calls
/// this from the frame loop; the horizon-cloud caller uses intensity `1f`
/// (`NextHorizonRenderer.cs:343`).
pub fn aurora_modify_tile_color(
    tile: [u8; 3],
    last_sky_color: [u8; 3],
    opacity: f32,
    moon_phase: i32,
    intensity: f32,
) -> [u8; 3] {
    if opacity <= 0.0 || moon_phase == 3 {
        return tile;
    }
    // XNA `Color.Lerp`: clamp the amount, per-channel float lerp, then the
    // truncating byte cast (`b`).
    let t = (opacity * intensity).clamp(0.0, 1.0);
    std::array::from_fn(|c| {
        let from = tile[c] as f32;
        let to = last_sky_color[c] as f32;
        b(from + (to - from) * t)
    })
}

/// `Main.SmoothedMushroomLightInfluence`'s per-draw walk
/// (`Main.cs:63649-63674`): toward `MushroomTileCount / MushroomTileMax` (160)
/// at ±0.01 while any mushroom tile is in the scan, −0.02 otherwise, clamped
/// to 0..1.
pub fn smooth_mushroom_influence(current: f32, mushroom_tile_count: i32) -> f32 {
    let target = mushroom_tile_count as f32 / 160.0;
    let mut v = current;
    if target > 0.0 {
        if target > v {
            v += 0.01;
        }
        if target < v {
            v -= 0.01;
        }
    } else {
        v -= 0.02;
    }
    v.clamp(0.0, 1.0)
}

/// `Main.ApplyColorOfTheSkiesToTiles` (`Main.cs:64891-64899`): the integer
/// `(R + G + B + 7·channel) / 10` per channel, followed by
/// `SkyManager.Instance.ProcessTileColor` (`:64898`) — the active skies'
/// `OnTileColor` pass lives in [`process_tile_color`].
pub fn apply_sky_to_tiles(bg: [u8; 3]) -> [u8; 3] {
    let sum = bg[0] as u32 + bg[1] as u32 + bg[2] as u32;
    std::array::from_fn(|c| ((sum + 7 * bg[c] as u32) / 10) as u8)
}

/// The active-sky inputs of `SkyManager.ProcessTileColor`
/// (`SkyManager.cs:92-99`, called from `Main.ApplyColorOfTheSkiesToTiles`,
/// `Main.cs:64898`). Of the registered skies only the four lunar-pillar skies
/// (`NebulaSky.cs:59-62`, `SolarSky.cs:69-72`, `StardustSky.cs:64-67`,
/// `VortexSky.cs:86-89` — their monolith instances are the same classes,
/// `ScreenEffectInitializer.cs:58-70`) and the two `MoonLordSky` instances
/// (`MoonLordSky.cs:57-61`) override `CustomSky.OnTileColor`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TileColorSkies {
    /// `_fadeOpacity` of each active pillar / monolith-pillar sky (0 when not
    /// in `_activeSkies`): each lerps toward white by `fade * 0.5`.
    pub pillar_fades: [f32; 8],
    /// The for-player `MoonLordSky` ("MonolithMoonLord", `SceneState.cs:115`)
    /// `_fadeOpacity`, which is its `GetIntensity()`; `None` when inactive.
    pub moon_lord_monolith: Option<f32>,
    /// The boss `MoonLordSky` ("MoonLord", `SceneState.cs:109`) intensity
    /// (`SceneMetrics.MoonLordSkyIntensity`); `None` when inactive.
    pub moon_lord_boss: Option<f32>,
}

/// `MoonLordSky.OnTileColor` (`MoonLordSky.cs:57-61`): `new Color(
/// Vector4.Lerp(new Vector4(0.5f, 0.8f, 1f, 1f), inColor.ToVector4(), 1f - intensity))`
/// — the `Color(Vector4)` ctor clamps to 0..1 and truncates to a byte.
fn moon_lord_tile_color(color: [u8; 3], intensity: f32) -> [u8; 3] {
    let t = 1.0 - intensity;
    let base = [0.5f32, 0.8, 1.0];
    std::array::from_fn(|c| {
        let to = color[c] as f32 / 255.0;
        let v = base[c] + (to - base[c]) * t;
        (v.clamp(0.0, 1.0) * 255.0) as u8
    })
}

/// `SkyManager.ProcessTileColor` (`SkyManager.cs:92-99`): every active sky's
/// `OnTileColor` in turn, after the 7/10 blend of [`apply_sky_to_tiles`].
/// The pillar / monolith-pillar skies lerp `inColor` toward white by
/// `_fadeOpacity * 0.5f` (`NebulaSky.cs:59-62` and the Solar/Stardust/Vortex
/// twins), then each `MoonLordSky` lerps toward `(0.5, 0.8, 1)` by its
/// intensity. The port applies the fixed `EventSkies` order (pillars 0..=7,
/// then MonolithMoonLord, then boss MoonLord); C# uses `_activeSkies`
/// activation order, which only matters if two of these overlap.
pub fn process_tile_color(tile: [u8; 3], skies: &TileColorSkies) -> [u8; 3] {
    let mut color = tile;
    for &fade in &skies.pillar_fades {
        if fade > 0.0 {
            // `NebulaSky.cs:61`: `new Color(Vector4.Lerp(inColor.ToVector4(),
            // Vector4.One, _fadeOpacity * 0.5f))`.
            let t = fade * 0.5;
            let prev = color;
            color = std::array::from_fn(|c| {
                let from = prev[c] as f32 / 255.0;
                let v = from + (1.0 - from) * t;
                (v.clamp(0.0, 1.0) * 255.0) as u8
            });
        }
    }
    if let Some(intensity) = skies.moon_lord_monolith {
        color = moon_lord_tile_color(color, intensity);
    }
    if let Some(intensity) = skies.moon_lord_boss {
        color = moon_lord_tile_color(color, intensity);
    }
    color
}

/// The colour half of `Main.UpdateAtmosphereTransparencyToSkyColor`
/// (`Main.cs:64918-64926`): `ColorOfTheSkies *= atmo` per byte, black at
/// `atmo <= 0.01`. Runs AFTER the tile colour is taken (`Main.cs:63686-63687`),
/// so the underground tiles keep the undimmed light while the sky gradient
/// fades out with depth.
pub fn atmo_dim_sky(bg: [u8; 3], atmo: f32) -> [u8; 3] {
    if atmo as f64 <= 0.01 {
        return [0, 0, 0];
    }
    bg.map(|c| b(c as f32 * atmo))
}

/// `Main.cs:63642-63646`: in the menu / dedicated-server frame
/// (`gameMenu || netMode == 2`) `Main.Draw` pins `bgDelay = 1000` and
/// overwrites `SceneMetrics.EvilTileCount` with
/// `(int)(bgAlphaFrontLayer[1] * (float)SceneMetrics.CorruptionTileMax)`
/// before `SetBackColor` reads
/// `CorruptionBiomeInfluence = EvilTileCount / CorruptionTileMax`
/// (`Main.cs:63678`; `CorruptionTileMax = 1000`, `SceneMetrics.cs:28`).
/// The C# `(int)` cast truncates the product toward zero.
pub fn menu_server_corruption(bg_alpha_front_1: f32) -> f32 {
    (bg_alpha_front_1 * 1000.0) as i32 as f32 / 1000.0
}

/// Apply the `Main.cs:63642-63646` menu/server `EvilTileCount` overwrite to
/// a snapshot built by [`inputs_from`]: when `in_game_menu_or_server` is set,
/// `corruption` is re-derived from `bgAlphaFrontLayer[1]` via
/// [`menu_server_corruption`]. The matching `bgDelay = 1000` pin
/// (`Main.cs:63644`) is app-side (`App::bg_delay`).
pub fn apply_menu_server_corruption(inputs: &mut WorldBackColorInputs, bg_alpha_front_1: f32) {
    if inputs.inputs.in_game_menu_or_server {
        inputs.inputs.corruption = menu_server_corruption(bg_alpha_front_1);
    }
}

/// The `InfoToSetBackColor` snapshot from the live world/scene state
/// (`Main.cs:63675-63685`). `time` is the caller's (quantised) clock.
/// `blood_moon` is the composite `info.BloodMoonActive`
/// (`Main.bloodMoon || SceneMetrics.BloodMoonMonolith ||
/// LocalPlayer.bloodMoonMonolithShader`, `Main.cs:63683`; the player term is
/// the `blood_moon_monolith_shader` argument); `main_blood_moon` keeps
/// `Main.bloodMoon` for the Don't Starve floor (`DontStarveSeed.cs:47`).
///
/// The menu/server `EvilTileCount` overwrite (`Main.cs:63642-63646`) reads
/// `Main.bgAlphaFrontLayer[1]`, which is app-side: a caller holding it runs
/// [`apply_menu_server_corruption`] on the returned snapshot (and pins its
/// `bg_delay` to 1000).
pub fn inputs_from(
    world: &World,
    metrics: &crate::scene::SceneMetrics,
    graveyard: f32,
    mushroom_influence: f32,
    eclipse_light: f32,
    cloud_alpha: f32,
    atmo: f32,
    lightning: f32,
    time: f64,
    day: bool,
    not_retro: bool,
    in_game_menu_or_server: bool,
    game_menu: bool,
    blood_moon_monolith_shader: bool,
) -> WorldBackColorInputs {
    WorldBackColorInputs {
        main_blood_moon: world.blood_moon,
        inputs: BackColorInputs {
            time,
            day,
            moon_phase: world.moon_phase,
            // `Player.cs:14335-14356` (`ApplyShader` case 4054) /
            // `Player.cs:18568` (reset): `LocalPlayer.bloodMoonMonolithShader`
            // (`Main.cs:63683`), carried from the local player by the caller.
            blood_moon: world.blood_moon
                || metrics.blood_moon_monolith
                || blood_moon_monolith_shader,
            eclipse: world.eclipse,
            eclipse_light,
            cloud_alpha,
            atmo,
            graveyard,
            corruption: metrics.evil_tile_count as f32 / 1000.0,
            crimson: metrics.blood_tile_count as f32 / 1000.0,
            jungle: metrics.jungle_tile_count as f32 / 700.0,
            mushroom: mushroom_influence,
            lightning,
            remix: world.seeds.contains(crate::seeds::SeedFlags::REMIX),
            dont_starve: world.seeds.contains(crate::seeds::SeedFlags::DONT_STARVE),
            not_retro,
            in_game_menu_or_server,
            game_menu,
        },
    }
}

// ---------------------------------------------------------------------------
// Witnesses — WRITTEN NOT RUN (code-only lane). Each expectation is hand-
// derived from the cited C# lines; run with `cargo test -p tr-core sky_color`.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> BackColorInputs {
        BackColorInputs {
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
        }
    }

    #[test]
    fn menu_and_server_night_sky_is_flat_35() {
        // `Main.cs:65278-65283`: `isInGameMenuOrIsServer && !dayTime` forces a
        // flat 35 grey AFTER the night ramp and BEFORE the moon-phase floor.
        let mut i = base();
        i.day = false;
        i.time = 16200.0; // first night tick: the ramp yields (5,5,5)
        i.in_game_menu_or_server = true;
        assert_eq!(set_back_color(&i).bg, [35, 35, 35]);
        // In-world the same tick keeps the ramp floored by the full moon's 19.
        i.in_game_menu_or_server = false;
        assert_eq!(set_back_color(&i).bg, [19, 19, 19]);
        // A day menu keeps the normal day colour.
        i.day = true;
        i.time = 27000.0;
        i.in_game_menu_or_server = true;
        assert_eq!(set_back_color(&i).bg, [255, 255, 255]);
    }

    #[test]
    fn menu_server_corruption_reads_the_front_layer_alpha() {
        // `Main.cs:63642-63646`: in the menu / dedicated server
        // `SceneMetrics.EvilTileCount = (int)(bgAlphaFrontLayer[1] * 1000)`,
        // and `:63678` divides it back by `CorruptionTileMax` (1000,
        // `SceneMetrics.cs:28`) — the `(int)` cast truncates to 1/1000 steps.
        assert_eq!(menu_server_corruption(0.4567), 0.456);
        assert_eq!(menu_server_corruption(1.0), 1.0);
        assert_eq!(menu_server_corruption(0.0), 0.0);
        // The overwrite only fires in the menu/server state; in-world the
        // scanned evil-tile influence stands.
        let mut inputs = WorldBackColorInputs {
            inputs: base(),
            main_blood_moon: false,
        };
        inputs.inputs.in_game_menu_or_server = true;
        inputs.inputs.corruption = 0.9;
        apply_menu_server_corruption(&mut inputs, 0.25);
        assert_eq!(inputs.inputs.corruption, 0.25);
        inputs.inputs.in_game_menu_or_server = false;
        inputs.inputs.corruption = 0.9;
        apply_menu_server_corruption(&mut inputs, 0.25);
        assert_eq!(inputs.inputs.corruption, 0.9);
    }

    #[test]
    fn noon_is_white_everywhere() {
        let c = set_back_color(&base());
        assert_eq!(c.bg, [255, 255, 255]);
        assert_eq!(c.sun, [255, 255, 255]);
        assert_eq!(c.moon, [255, 255, 255]);
    }

    #[test]
    fn dawn_ramp_truncates_like_the_byte_cast() {
        // t = 0 (`:65180-65188`): bg (25,35,35), sun (55,75,5).
        let mut i = base();
        i.time = 0.0;
        let c = set_back_color(&i);
        assert_eq!(c.bg, [25, 35, 35]);
        assert_eq!(c.sun, [55, 75, 5]);
        // t = 0.5 (time 6750): bg (140,145,145) — 0.5*230+25 = 140 exactly.
        i.time = 6750.0;
        assert_eq!(set_back_color(&i).bg, [140, 145, 145]);
    }

    #[test]
    fn midnight_plain_night_floors_at_the_phase_minimum() {
        // time 16200, plain night (`:65249-65257`): t = 0 → (5,5,5), lifted
        // to the full-moon floor 19 (`:65528-65529`).
        let mut i = base();
        i.day = false;
        i.time = 16200.0;
        let c = set_back_color(&i);
        assert_eq!(c.bg, [19, 19, 19]);
        // The moon is WHITE outside a blood moon (`:65636-65639`).
        assert_eq!(c.moon, [255, 255, 255]);
        // New moon (phase 4) floors at 11.
        i.moon_phase = 4;
        assert_eq!(set_back_color(&i).bg, [11, 11, 11]);
    }

    #[test]
    fn blood_moon_midnight_keeps_the_red_ramp_and_floor_25() {
        // `:65225-65237` at t = 0: bg (75,15,15) — R = 40-0+35; the floor 25
        // (`:65548-65562`) lifts G/B to 25. The moon keeps the red ramp
        // (205,55,55) — the second write wins (`:65231-65233`).
        let mut i = base();
        i.day = false;
        i.time = 16200.0;
        i.blood_moon = true;
        let c = set_back_color(&i);
        assert_eq!(c.bg, [75, 25, 25]);
        assert_eq!(c.moon, [205, 55, 55]);
    }

    #[test]
    fn blood_moon_late_night_overwrite_is_the_red_triple() {
        // time 32400 → t = 1 (`:65227`): the pale triple (255,255,255) is
        // overwritten by (215,225,255); bg R = 40-40+35 = 35, G/B 35.
        let mut i = base();
        i.day = false;
        i.time = 32400.0;
        i.blood_moon = true;
        let c = set_back_color(&i);
        assert_eq!(c.moon, [215, 225, 255]);
        assert_eq!(c.bg, [35, 35, 35]);
    }

    #[test]
    fn rain_dim_multiplies_the_byte_then_truncates() {
        // Noon white, cloudAlpha 0.5, atmo 1 (`:65264-65270`):
        // n = 1 - 0.45 = 0.55 → (byte)(255 * 0.55) = 140.
        let mut i = base();
        i.cloud_alpha = 0.5;
        assert_eq!(set_back_color(&i).bg, [140, 140, 140]);
        // atmo 0.5 halves the dim term: n = 1 - 0.225 = 0.775 → 197.
        i.atmo = 0.5;
        assert_eq!(set_back_color(&i).bg, [197, 197, 197]);
    }

    #[test]
    fn graveyard_dim_stacks_after_the_rain() {
        // cloudAlpha 0 (no rain), graveyard 0.5 (`:65271-65277`):
        // n = 1 - 0.3 = 0.7 → 178.
        let mut i = base();
        i.graveyard = 0.5;
        assert_eq!(set_back_color(&i).bg, [178, 178, 178]);
    }

    #[test]
    fn corruption_tint_hits_bg_and_sun_with_the_15_floor() {
        // Noon, influence 1 (`:65284-65334`): bg 255 - (int)(90/140/70) =
        // (165,115,185); sun (155,155,255) — the B term multiplies by 0.
        let mut i = base();
        i.corruption = 1.0;
        let c = set_back_color(&i);
        assert_eq!(c.bg, [165, 115, 185]);
        assert_eq!(c.sun, [155, 155, 255]);
        // Influence > 1 caps at 1 (`:65287-65290`).
        i.corruption = 2.0;
        assert_eq!(set_back_color(&i).bg, [165, 115, 185]);
    }

    #[test]
    fn crimson_r_term_reads_the_green_byte() {
        // `:65345`: R -= 40 * n * G/255. On a (100,200,255) sky at n = 1:
        // R = 100 - 31 = 69, G = 200 - 86 = 114, B = 255 - 140 = 115.
        let mut i = base();
        i.time = 0.0; // bg (25,35,35) — too dark to show the cross-read
        i.crimson = 1.0;
        let dark = set_back_color(&i);
        // R = 25 - (int)(40*35/255) = 25 - 5 = 20; G = 35 - (int)(110*35/255)
        // = 35 - 15 = 20; B = 35 - (int)(140*35/255) = 35 - 19 = 16 — then
        // the unconditional full-moon floor 19 (`:65536-65547`) lifts B.
        assert_eq!(dark.bg, [20, 20, 19]);
    }

    #[test]
    fn jungle_leaves_green_alone() {
        // `:65395-65396`: only R and B drop. Dawn bg (25,35,35) at n = 1:
        // R = 25 - 3 = 22, G = 35, B = 35 - 9 = 26.
        let mut i = base();
        i.time = 0.0;
        i.jungle = 1.0;
        assert_eq!(set_back_color(&i).bg, [22, 35, 26]);
    }

    #[test]
    fn mushroom_cross_reads_the_moon_channels() {
        // Blood-moon midnight, influence 1 (`:65488-65493`): moon (205,55,55)
        // → G -= 140*205/255 = 112 → floor 15; R -= 170*55/255 = 36 → 169;
        // B -= 190*55/255 = 40 → 15. bg (75,25,25) → all floor 15, then the
        // blood floor lifts to 25.
        let mut i = base();
        i.day = false;
        i.time = 16200.0;
        i.blood_moon = true;
        i.mushroom = 1.0;
        let c = set_back_color(&i);
        assert_eq!(c.moon, [169, 15, 15]);
        assert_eq!(c.bg, [25, 25, 25]);
    }

    #[test]
    fn eclipse_rides_the_clock_and_decays() {
        // `:65563-65569`: time 621.0001 → light 0.50000008 (f32). The DAWN
        // ramp also runs (`:65180-65188`): t = 621.0001/13500 → bg (35,45,45).
        // The eclipse factors 0.5375/0.52/0.5 give (int) 18/23/22; R floors
        // at 20. sun (255,127,67).
        let mut i = base();
        i.eclipse = true;
        i.time = 621.0001;
        let c = set_back_color(&i);
        assert!((c.eclipse_light - 0.5).abs() < 1e-6);
        assert_eq!(c.bg, [20, 23, 22]);
        assert_eq!(c.sun, [255, 127, 67]);
        // Not retro (`:65602-65615`): G floors at 14, B at 6 — on the dawn
        // ramp. The stored light decays 0.5 → 0.49 (`:65572-65578`); factors
        // 0.54675/0.5296/0.51 on bg (25,35,35) give (int) 13/18/17 → R floors
        // at 20 (both the `:65594` and the retro `:65604` arms).
        let mut j = base();
        j.eclipse_light = 0.5;
        j.not_retro = false;
        j.time = 0.0;
        let d = set_back_color(&j);
        assert!((d.eclipse_light - 0.49).abs() < 1e-6);
        assert_eq!(d.bg, [20, 18, 17]);
    }

    #[test]
    fn remix_flattens_to_one_and_lightning_lerps_to_white() {
        let mut i = base();
        i.remix = true;
        assert_eq!(set_back_color(&i).bg, [1, 1, 1]);
        // Lightning 1.0 on the remix 1 (`:65624-65635`): the lerp lands
        // exactly on white.
        i.lightning = 1.0;
        assert_eq!(set_back_color(&i).bg, [255, 255, 255]);
        // Lightning 0.33 on the dawn ramp bg (25,35,35) (`:65624-65635`):
        // R: 25/255 = 0.098039 → lerp → 0.395686 → ×255 = 100.9 → 100;
        // G/B: 35/255 = 0.137255 → 0.421961 → 107.6 → 107.
        i.remix = false;
        i.time = 0.0;
        i.lightning = 0.33;
        assert_eq!(set_back_color(&i).bg, [100, 107, 107]);
    }

    #[test]
    fn dont_starve_floor_and_night_black() {
        // Full moon floors at 45 (`DontStarveSeed.cs:43-45`); midnight bg
        // (5,5,5) → 45 before the night-black lerp (full moon skips it).
        let mut i = base();
        i.day = false;
        i.time = 16200.0;
        i.dont_starve = true;
        assert_eq!(set_back_color(&i).bg, [45, 45, 45]);
        // New moon: floor 1, and the midnight lerp is fully black
        // (`ModifyNightColor` amount 1 at f = 0.5, back 0).
        i.moon_phase = 4;
        assert_eq!(set_back_color(&i).bg, [1, 1, 1]);
        // Out-of-range phase: C# seeds `minimalLight = 15` (`Main.cs:65510`)
        // and the Don't Starve switch has no `default` (`DontStarveSeed.cs:26-46`),
        // so the floor stays 15; the raw `Main.bloodMoon` still lifts to 35.
        i.moon_phase = 8;
        assert_eq!(set_back_color(&i).bg, [15, 15, 15]);
        let w = WorldBackColorInputs {
            inputs: i,
            main_blood_moon: true,
        };
        assert_eq!(set_back_color(&w).bg, [35, 35, 35]);
    }

    /// A06-0097 — `DontStarveSeed.cs:19` is
    /// `Color.Lerp(Color.Lerp(bg, black, amount), bg, amount2)`; XNA
    /// `Color.Lerp` truncates each channel to a byte, so the inner lerp is
    /// quantised as `(int)(bg + (0 - bg) * amount)` before the outer one.
    #[test]
    fn a06_0097_dont_starve_night_quantises_the_inner_lerp() {
        // time 5400 → f = 5400/32400 = 1/6 (f32), amount = f / 0.5 = 1/3:
        // inner = 24 + (0 - 24)*(1/3) = 16.0 (C#) not 24*(1 - 1/3) = 15.999999.
        assert_eq!(dont_starve_night([24, 48, 96], 4, 5400.0), [16, 32, 64]);
        // time 9720 → f = 0.3, amount = 0.6: 35 + (-35)*0.6 = 14.0.
        assert_eq!(dont_starve_night([35, 35, 35], 4, 9720.0), [14, 14, 14]);
        // Second half (back > 0, to_black = 1) keeps the outer lerp: midnight
        // 16200 forces black.
        assert_eq!(dont_starve_night([100, 50, 25], 4, 16200.0), [0, 0, 0]);
        // Full moon (phase 0) skips ModifyNightColor entirely.
        assert_eq!(dont_starve_night([24, 48, 96], 0, 5400.0), [24, 48, 96]);
    }

    #[test]
    fn dont_starve_out_of_range_phase_keeps_the_15_seed() {
        // `DontStarveSeed.cs:26-46`: the switch enumerates the eight
        // `MoonPhase` values with no `default`; `Main.cs:65510` seeds 15.
        for p in 1i32..=7 {
            assert_eq!(dont_starve_minimal_light(p, false), 1);
            assert_eq!(dont_starve_minimal_light(p, true), 35);
        }
        assert_eq!(dont_starve_minimal_light(0, false), 45);
        assert_eq!(dont_starve_minimal_light(0, true), 45);
        // Out-of-range raw `(MoonPhase)moonPhase` falls through both arms:
        // 15, then the blood-moon max(35) (`DontStarveSeed.cs:47-50`).
        assert_eq!(dont_starve_minimal_light(8, false), 15);
        assert_eq!(dont_starve_minimal_light(255, false), 15);
        assert_eq!(dont_starve_minimal_light(8, true), 35);
    }

    #[test]
    fn remix_flatten_is_skipped_in_the_game_menu() {
        // `Main.cs:65618-65623`: `(remixWorld && !gameMenu) || remixWorldGen`.
        // The gate is the bare `Main.gameMenu` (`:63677` isInGameMenuOrIsServer
        // is `gameMenu || netMode == 2` and only keys the flat-35 night
        // `:65278-65283`). On the title/front screen `gameMenu` is true, so
        // the normal ramp stands; in-world the remix world flattens to (1,1,1).
        let mut i = base();
        i.remix = true;
        assert_eq!(set_back_color(&i).bg, [1, 1, 1]);
        i.game_menu = true;
        i.in_game_menu_or_server = true;
        assert_eq!(set_back_color(&i).bg, [255, 255, 255]);
        // Front-screen night keeps the flat 35 (`:65278-65283`), not remix 1.
        i.day = false;
        i.time = 16200.0;
        assert_eq!(set_back_color(&i).bg, [35, 35, 35]);
        // In-world remix night still flattens (the override runs after the
        // moon-phase floor, `:65510-65623`).
        i.game_menu = false;
        i.in_game_menu_or_server = false;
        assert_eq!(set_back_color(&i).bg, [1, 1, 1]);
        // A hosted remix world in-game (`netMode == 2`, `Main.gameMenu` false):
        // `isInGameMenuOrIsServer` is true but the remix flatten still fires
        // (`:65618` tests `!gameMenu` only).
        i.in_game_menu_or_server = true;
        assert_eq!(set_back_color(&i).bg, [1, 1, 1]);
    }

    #[test]
    fn aurora_tint_lerps_after_the_horizon_and_skips_quarter_left() {
        // `AuroraSky.cs:410-422`: `opacity <= 0` (no active sky) leaves the
        // tile colour; `MoonPhase.QuarterAtLeft` (3) skips the tint; every
        // other phase lerps toward `_lastSkyColor` by `opacity * intensity`.
        let tile = [100, 150, 201];
        let sky = [2, 10, 250];
        assert_eq!(aurora_modify_tile_color(tile, sky, 0.0, 0, 0.08), tile);
        assert_eq!(aurora_modify_tile_color(tile, sky, -0.5, 4, 0.08), tile);
        assert_eq!(aurora_modify_tile_color(tile, sky, 1.0, 3, 0.08), tile);
        // `Main.cs:65641` intensity 0.08 at opacity 1: t = 0.08.
        // R: 100 + (2 - 100) * 0.08 = 92.16 -> 92
        // G: 150 + (10 - 150) * 0.08 = 138.8 -> 138
        // B: 201 + (250 - 201) * 0.08 = 204.92 -> 204
        assert_eq!(
            aurora_modify_tile_color(tile, sky, 1.0, 0, 0.08),
            [92, 138, 204]
        );
        // Half opacity: t = 0.04 -> R 96.08 -> 96, G 144.4 -> 144, B 202.96 -> 202.
        assert_eq!(
            aurora_modify_tile_color(tile, sky, 0.5, 7, 0.08),
            [96, 144, 202]
        );
        // The horizon-cloud caller passes intensity 1.0
        // (`NextHorizonRenderer.cs:343`); t = 0.5 -> R 51, G 80, B 225.5 -> 225.
        assert_eq!(
            aurora_modify_tile_color(tile, sky, 0.5, 0, 1.0),
            [51, 80, 225]
        );
        // `Color.Lerp` clamps the amount: opacity 2 * 1.0 lands on sky.
        assert_eq!(aurora_modify_tile_color(tile, sky, 2.0, 0, 1.0), sky);
    }

    #[test]
    fn tile_colour_is_the_integer_seven_tenths_blend() {
        // `:64895-64897`: (R+G+B+7R)/10 integer division.
        assert_eq!(apply_sky_to_tiles([255, 255, 255]), [255, 255, 255]);
        assert_eq!(apply_sky_to_tiles([19, 19, 19]), [19, 19, 19]);
        // (100,50,25): sum 175 → R (175+700)/10 = 87, G 52, B 35.
        assert_eq!(apply_sky_to_tiles([100, 50, 25]), [87, 52, 35]);
    }

    /// A06-0041 — `SkyManager.ProcessTileColor` (`SkyManager.cs:92-99`,
    /// `Main.cs:64898`) applies `CustomSky.OnTileColor` after the 7/10 blend:
    /// the pillar skies lerp toward white by `fade * 0.5`
    /// (`NebulaSky.cs:59-62`, Solar/Stardust/Vortex twins) and `MoonLordSky`
    /// lerps toward `(0.5, 0.8, 1)` by its intensity (`MoonLordSky.cs:57-61`),
    /// each through the byte-truncating `Color(Vector4)` ctor.
    #[test]
    fn a06_0041_process_tile_color_applies_pillar_and_moon_lord_skies() {
        let base = apply_sky_to_tiles([100, 50, 25]); // [87, 52, 35]
        let none = TileColorSkies::default();
        assert_eq!(process_tile_color(base, &none), base, "no active sky: no tint");

        // One pillar sky at half fade: t = 0.25 toward white.
        // R: 87*0.75 + 63.75 = 129; G: 52*0.75 + 63.75 = 102.75 → 102;
        // B: 35*0.75 + 63.75 = 90.
        let mut pillar = none;
        pillar.pillar_fades[3] = 0.5;
        assert_eq!(process_tile_color(base, &pillar), [129, 102, 90]);

        // Full fade: t = 0.5 toward white (43.5 + 127.5 → 171, 26 + 127.5 =
        // 153.5 → 153, 17.5 + 127.5 = 145).
        pillar.pillar_fades = [0.0; 8];
        pillar.pillar_fades[3] = 1.0;
        assert_eq!(process_tile_color(base, &pillar), [171, 153, 145]);
        // Two pillar skies compose sequentially (slot 0 at 0.5, then slot 3 at
        // 1.0: 128.25 + 63.75 = 192, 114.75 + 63.75 = 178.5 → 178,
        // 108.75 + 63.75 = 172.5 → 172).
        pillar.pillar_fades[0] = 0.5;
        assert_eq!(process_tile_color(base, &pillar), [192, 178, 172]);

        // Moon Lord monolith (`forPlayer: true`) at intensity 1 forces
        // (0.5, 0.8, 1) → bytes (127, 204, 255).
        let mut monolith = none;
        monolith.moon_lord_monolith = Some(1.0);
        assert_eq!(process_tile_color(base, &monolith), [127, 204, 255]);
        // At intensity 0.5 the lerp amount is 0.5 toward that same triple:
        // R: 0.5 + (87/255 - 0.5)*0.5 = 0.4206 → 107.25 → 107;
        // G: 0.8 + (52/255 - 0.8)*0.5 = 0.50196 → f32 127.99999 → 127;
        // B: 1.0 + (35/255 - 1.0)*0.5 = 0.5686 → 145.0 → 145.
        monolith.moon_lord_monolith = Some(0.5);
        assert_eq!(process_tile_color(base, &monolith), [107, 127, 145]);
        // Monolith and boss values keep the same formula on the same input.
        let mut boss = none;
        boss.moon_lord_boss = Some(1.0);
        assert_eq!(process_tile_color(base, &boss), [127, 204, 255]);
    }

    #[test]
    fn atmo_dim_blacks_out_below_the_threshold() {
        assert_eq!(atmo_dim_sky([100, 100, 100], 0.01), [0, 0, 0]);
        assert_eq!(atmo_dim_sky([100, 100, 100], 0.0), [0, 0, 0]);
        assert_eq!(atmo_dim_sky([100, 200, 255], 0.5), [50, 100, 127]);
        assert_eq!(atmo_dim_sky([100, 200, 255], 1.0), [100, 200, 255]);
    }

    #[test]
    fn mushroom_influence_walks_at_the_cadence() {
        // `:63651-63665`: +0.01 toward a positive target, −0.02 to zero.
        assert!((smooth_mushroom_influence(0.0, 160) - 0.01).abs() < 1e-6);
        assert!((smooth_mushroom_influence(0.5, 0) - 0.48).abs() < 1e-6);
        // `:63651-63660`: the two `if`s are NOT else-if, so a step that
        // crosses the target is taken back in the same tick — target 1.0
        // from 0.999 adds then subtracts (`+0.01` → 1.009, `-0.01` →
        // 0.9990001 in f32), never landing ON 1.0.
        assert!((smooth_mushroom_influence(0.999, 160) - 0.999).abs() < 1e-6);
        // The clamp at 1 (`:63670-63673`) still caps a value above it.
        assert_eq!(smooth_mushroom_influence(1.2, 160), 1.0);
        // Below zero clamps (`:63666-63669`).
        assert_eq!(smooth_mushroom_influence(0.01, 0), 0.0);
    }
}
