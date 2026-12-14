//! Light modes, styles and the ambient parameter set.
//!
//! `LightMode`/`LightStyle` describe *how* light is rendered (the Rust-side analogue
//! of switching `Lighting.Mode` between the colour engine and the legacy renderer);
//! `LightParams` is the `Main`-state snapshot that `TileLightScanner` consumes.

/// `Lighting.GlobalBrightness` in the original.
pub const GLOBAL_BRIGHTNESS: f32 = 1.2;

/// `Terraria.Graphics.Light.LightMode`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LightMode {
    Color,
    White,
    Retro,
    Trippy,
}

impl LightMode {
    pub const ALL: [LightMode; 4] = [
        LightMode::Color,
        LightMode::White,
        LightMode::Retro,
        LightMode::Trippy,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LightMode::Color => "Color",
            LightMode::White => "White",
            LightMode::Retro => "Retro",
            LightMode::Trippy => "Trippy",
        }
    }

    /// `F2` in the app uses this: `Lighting.NextLightMode` does `Mode++` and
    /// maps the resulting undefined value `4` back to `White`
    /// (`Lighting.cs:165-173`). The C# enum is `White=0, Retro=1, Trippy=2,
    /// Color=3` (`Graphics/Light/LightMode.cs:3-9`), so the cycle is
    /// `White -> Retro -> Trippy -> Color -> White`: `Trippy` bumps to `Color`,
    /// and only `Color`'s successor (`4`) wraps back to `White`.
    pub fn next(self) -> Self {
        match self {
            LightMode::Color => LightMode::White,
            LightMode::White => LightMode::Retro,
            LightMode::Retro => LightMode::Trippy,
            LightMode::Trippy => LightMode::Color,
        }
    }
}

/// Rendering behaviour of one light mode. The tile pass reads this description only,
/// so a new mode (Sepia, Monochrome, Aberration...) is a new style plus, when needed,
/// a new shader flag — not a new draw path. Mirrors how `Lighting.Mode` switches the
/// original between its color engine and the legacy renderer.
#[derive(Clone, Copy, Debug)]
pub struct LightStyle {
    pub mode: LightMode,
    /// `Lighting.NotRetro`: solid blocks are drawn as 3x3 light-sliced quads
    /// (`DrawSingleTile_SlicedBlock`), which produces the smooth block edges.
    pub sliced_blocks: bool,
    /// Collapse the light colour to luminance ("White").
    pub grayscale: bool,
    /// Quantise light into this many steps (0/1 = off). There is **no**
    /// quantisation in C# (`Lighting.cs:49-56` only selects the legacy
    /// engine); kept at 0 for every mode so `LightStyle::shade` is a
    /// pass-through for the legacy engines' subtractive banding.
    pub levels: u8,
    /// Position/time-dependent channel mixing. C# Trippy is exactly
    /// `LegacyLighting.Mode = 3` (per-channel subtractive decay,
    /// `LegacyLighting.cs:1331-1435`); the engine already produces the
    /// effect, so this stays 0 instead of inventing an RGB rotation.
    pub perturb: f32,
    /// Screen-space RGB split in pixels ("Trippy"); consumed by the shader.
    pub aberration_px: f32,
    /// Applied after the light map, matching `Lighting.GlobalBrightness`.
    pub brightness: f32,
}

impl LightStyle {
    pub fn for_mode(mode: LightMode) -> Self {
        match mode {
            LightMode::Color => Self {
                mode,
                sliced_blocks: true,
                grayscale: false,
                levels: 0,
                perturb: 0.0,
                aberration_px: 0.0,
                brightness: GLOBAL_BRIGHTNESS,
            },
            LightMode::White => Self {
                mode,
                sliced_blocks: true,
                grayscale: true,
                levels: 0,
                perturb: 0.0,
                aberration_px: 0.0,
                brightness: GLOBAL_BRIGHTNESS,
            },
            LightMode::Retro => Self {
                mode,
                sliced_blocks: false,
                grayscale: false,
                // `Lighting.cs:49-52` selects `LegacyLighting.Mode = 2`; the
                // 0.04/0.16/0.08 subtractive falloff is the whole effect.
                // There is no light quantisation anywhere in C# (E1-4).
                levels: 0,
                perturb: 0.0,
                aberration_px: 0.0,
                brightness: GLOBAL_BRIGHTNESS,
            },
            LightMode::Trippy => Self {
                mode,
                sliced_blocks: false,
                grayscale: false,
                levels: 0,
                // `Lighting.cs:53-56` selects `LegacyLighting.Mode = 3`
                // (per-channel subtractive decay, `LegacyLighting.cs:1331-
                // 1435`); no RGB rotation/sine term exists in C# (E1-5).
                perturb: 0.0,
                // The shader hook exists (`Globals::aberration`), but applying it to
                // full-screen sky quads would sample past their atlas sheet. Enable
                // it only once instances carry a per-sprite flag.
                aberration_px: 0.0,
                brightness: GLOBAL_BRIGHTNESS,
            },
        }
    }

    /// Transforms one light sample into the tint written to the instance buffer.
    #[inline]
    pub fn shade(&self, light: [f32; 3], x: i32, y: i32, time: f32) -> [f32; 3] {
        self.shade_impl(light, x, y, time, true)
    }

    /// `Lighting.GetColorClamped` (`Lighting.cs:207-214`): the same engine
    /// transforms as [`Self::shade`] but WITHOUT the `GlobalBrightness` ×1.2
    /// (`GetColor` applies it, `Lighting.cs:216-242`). The player body/armour
    /// and mount tint paths use this form (F6-24).
    #[inline]
    pub fn shade_plain(&self, light: [f32; 3], x: i32, y: i32, time: f32) -> [f32; 3] {
        self.shade_impl(light, x, y, time, false)
    }

    #[inline]
    fn shade_impl(&self, light: [f32; 3], x: i32, y: i32, time: f32, bright: bool) -> [f32; 3] {
        let mut c = [light[0], light[1], light[2]];
        if self.perturb > 0.0 {
            let a =
                ((x as f32 * 0.11 + y as f32 * 0.17 + time * 2.3).sin() * 0.5 + 0.5) * self.perturb;
            let b =
                ((x as f32 * 0.07 - y as f32 * 0.13 + time * 1.1).sin() * 0.5 + 0.5) * self.perturb;
            let (r, g, bl) = (c[0], c[1], c[2]);
            c = [
                r * (1.0 - a) + bl * a,
                g * (1.0 - b) + r * b,
                bl * (1.0 - a) + g * a,
            ];
        }
        if bright {
            for v in c.iter_mut() {
                *v *= self.brightness;
            }
        }
        if self.grayscale {
            let l = c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114;
            c = [l, l, l];
        }
        if self.levels > 1 {
            let n = (self.levels - 1) as f32;
            for v in c.iter_mut() {
                *v = (*v * n).round() / n;
            }
        }
        [
            c[0].clamp(0.0, 1.0),
            c[1].clamp(0.0, 1.0),
            c[2].clamp(0.0, 1.0),
        ]
    }
}

/// Ambient parameters for one computation. Everything here comes from `Main` and
/// feeds `TileLightScanner`; the per-type light code in `tile_light` reads it.
#[derive(Clone, Copy, Debug)]
pub struct LightParams {
    /// `Main.tileColor`: surface sunlight (derived from the sky colour).
    pub sky: [f32; 3],
    /// `0.55 + sin(t * 2) * 0.08`: the underworld glow.
    pub hell_glow: f32,
    /// `Main.mouseTextColor` (190..=255): drives the torch/lamp flicker terms.
    pub mouse_text_color: u8,
    /// `Main.demonTorch` (0..=1): the demon torch colour ramp.
    pub demon_torch: f32,
    /// `Main.DiscoR/G/B`: the rainbow cycle shared with waterfalls and gemspark.
    pub disco: [u8; 3],
    /// `Main.GlobalTimeWrappedHourly` (wall-clock seconds mod 3600).
    pub global_time: f32,
    /// `Main.timeForVisualEffects` (ticks since start). C# declares it
    /// `public static double` (`Main.cs:1280`), so the scanner input keeps the
    /// full double resolution (a17-tls-03-3).
    pub time_for_visuals: f64,
    /// `Main.time` (0..=54000 within a day).
    pub time: f32,
    /// `Main.dayTime`.
    pub day_time: bool,
    /// `Main.raining`.
    pub raining: bool,
    /// `Main.shimmerDarken` (0..=1).
    pub shimmer_darken: f32,
    /// `Main.liquidAlpha[13]`: the shimmer liquid's opacity.
    pub shimmer_alpha: f32,
    /// `Main.sundialCooldown`.
    pub sundial_cooldown: i32,
    /// `Main.moondialCooldown`.
    pub moondial_cooldown: i32,
    /// `Main.jellyfishCageMode` — `[type - 316][frame]`.
    pub cage_mode: [[u8; crate::tile_light::CAGE_FRAMES]; 3],
    /// Seed for the per-tile `FastRandom` (`TileLightScanner._random`).
    pub rng_seed: u64,
    /// `TileLightScannerOptions.DrawInvisibleWalls` — `Main.
    /// ShouldShowInvisibleBlocksAndWalls()` (`Main.cs:59650-59657`, fed at
    /// `LightingEngine.cs:124`/`LegacyLighting.cs:726`): echo-coated
    /// (invisible) blocks and walls keep blocking/qualifying for light only
    /// while the player can see them; hidden, light passes through. W4-g78
    /// wired the seeing systems (the EchoMonolith scene scan + the
    /// `Player.CanSeeInvisibleBlocks` grants, 4409/5345) — the frame feeds
    /// `scene::should_show_invisible_blocks_and_walls`;
    /// `TR_SHOW_INVISIBLE=1` still pins it for A/B shots.
    pub draw_invisible_walls: bool,
    /// `Main.waterStyle` (`LightingEngine.cs:147-182`): the new engine's
    /// water attenuation depends on the style. The frame feeds the current
    /// `DrawWaters`/`RenderWater` value (`Main.cs:57378`), read by
    /// `LightTiles` at `:62145`.
    pub water_style: u8,
    /// `Main.SceneState.airLightDecay` (`SceneState.cs:16`, set to `1f` by
    /// `Reset` at `:51`, ramped by `UpdateLightDecay` at `:325-326`): the
    /// post-shimmer/FTW multiplier applied to the air decay.
    pub air_light_decay: f32,
    /// `Main.SceneState.solidLightDecay` (`SceneState.cs:18`, reset to `1f`
    /// at `:52`, ramped at `:326`).
    pub solid_light_decay: f32,
    /// `Main.SceneMetrics.PerspectivePlayer.nightVision`
    /// (`LightingEngine.cs:183-188`): the Night Owl per-frame x1.03.
    pub night_vision: bool,
    /// `...blind` (`LightingEngine.cs:189-193`): Darkness x0.95.
    pub blind: bool,
    /// `...blackout` (`LightingEngine.cs:194-198`): x0.85.
    pub blackout: bool,
    /// `...headcovered` (`LightingEngine.cs:199-203`): x0.85.
    pub headcovered: bool,
}

/// Deliberate Rust test fixtures, **not** a mirror of the `Main` static
/// initialisers: C# starts at `Main.time = 13500.0` (`Main.cs:1278`),
/// `Main.tileColor` at the zero `Color` (`Main.cs:1264`) and
/// `Main.mouseTextColor` at byte 0 (`Main.cs:1784`, it only ramps 190..=255
/// in `Update`). The live frame path fills every field from the world
/// snapshot (`app/frame/draw.rs:1057`), so only tests see these values; they
/// stay at the brighter `[1, 1, 1]`/225/54000 defaults so the existing
/// witnesses can keep asserting non-zero ambient light without restating
/// each field.
impl Default for LightParams {
    fn default() -> Self {
        Self {
            sky: [1.0, 1.0, 1.0],
            hell_glow: 0.55,
            mouse_text_color: 225,
            demon_torch: 1.0,
            disco: [255, 0, 0],
            global_time: 0.0,
            time_for_visuals: 0.0,
            time: 54000.0,
            day_time: true,
            raining: false,
            shimmer_darken: 0.0,
            shimmer_alpha: 0.0,
            sundial_cooldown: 0,
            moondial_cooldown: 0,
            cage_mode: [[0; crate::tile_light::CAGE_FRAMES]; 3],
            rng_seed: 0,
            draw_invisible_walls: false,
            water_style: 0,
            air_light_decay: 1.0,
            solid_light_decay: 1.0,
            night_vision: false,
            blind: false,
            blackout: false,
            headcovered: false,
        }
    }
}

impl LightParams {
    /// Everything that can change a light sample. The map cache compares this
    /// bit-exactly, so a new field here cannot silently go stale.
    pub(super) fn key(&self, world_revision: u64) -> LightKey {
        LightKey {
            lights: 0,
            sky: [
                self.sky[0].to_bits(),
                self.sky[1].to_bits(),
                self.sky[2].to_bits(),
            ],
            hell_glow: self.hell_glow.to_bits(),
            mouse_text_color: self.mouse_text_color,
            demon_torch: self.demon_torch.to_bits(),
            disco: self.disco,
            global_time: self.global_time.to_bits(),
            // The key narrows the double clock to its f32 image so the
            // frame key stays byte-identical to the pre-a17 hash (determinism
            // contract: `WorldFrameKey` contents must not change).
            time_for_visuals: (self.time_for_visuals as f32).to_bits(),
            time: self.time.to_bits(),
            day_time: self.day_time,
            raining: self.raining,
            shimmer_darken: self.shimmer_darken.to_bits(),
            shimmer_alpha: self.shimmer_alpha.to_bits(),
            sundial_cooldown: self.sundial_cooldown,
            moondial_cooldown: self.moondial_cooldown,
            cage_mode: self.cage_mode,
            rng_seed: self.rng_seed,
            draw_invisible_walls: self.draw_invisible_walls,
            water_style: self.water_style,
            air_light_decay: self.air_light_decay.to_bits(),
            solid_light_decay: self.solid_light_decay.to_bits(),
            night_vision: self.night_vision,
            blind: self.blind,
            blackout: self.blackout,
            headcovered: self.headcovered,
            world_revision,
        }
    }

    /// A cheap identity of every parameter that can change a light sample, for the
    /// app's world-instance cache. The light map keeps its own exact key; this only
    /// has to change whenever the map's contents would.
    pub fn identity(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.key(0).hash(&mut h);
        h.finish()
    }
}

/// D2: identity of one light computation, compared bit-exactly (no hashing). A hit
/// means the map's `colors` already hold the correct result. `world_revision` makes
/// any future tile edit invalidate the cache.
#[derive(Clone, Copy, PartialEq, Hash)]
pub(super) struct LightKey {
    sky: [u32; 3],
    /// The `AddLight` source-set hash (`LightMap::compute_into_with_lights`).
    pub(super) lights: u64,
    hell_glow: u32,
    mouse_text_color: u8,
    demon_torch: u32,
    disco: [u8; 3],
    global_time: u32,
    time_for_visuals: u32,
    time: u32,
    day_time: bool,
    raining: bool,
    shimmer_darken: u32,
    shimmer_alpha: u32,
    sundial_cooldown: i32,
    moondial_cooldown: i32,
    cage_mode: [[u8; crate::tile_light::CAGE_FRAMES]; 3],
    rng_seed: u64,
    draw_invisible_walls: bool,
    water_style: u8,
    air_light_decay: u32,
    solid_light_decay: u32,
    night_vision: bool,
    blind: bool,
    blackout: bool,
    headcovered: bool,
    world_revision: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_styles_transform_samples() {
        let color = LightStyle::for_mode(LightMode::Color);
        let white = LightStyle::for_mode(LightMode::White);
        let c = [0.8, 0.4, 0.2];
        let col = color.shade(c, 0, 0, 0.0);
        let wht = white.shade(c, 0, 0, 0.0);
        assert!(wht[0] == wht[1] && wht[1] == wht[2], "white {wht:?}");
        assert!(col[0] > col[1] && col[1] > col[2], "color {col:?}");
    }

    #[test]
    fn e1_4_retro_has_no_light_quantisation() {
        // C# has no light quantisation anywhere (`Lighting.cs:49-52` just
        // selects the legacy engine); Retro's banding is the subtractive
        // 0.04/0.16/0.08 falloff in `LegacyLighting`. The port must not add
        // a 1/15-step round on top (`E1-4`).
        let retro = LightStyle::for_mode(LightMode::Retro);
        assert_eq!(retro.levels, 0);
        let raw = 0.13 * GLOBAL_BRIGHTNESS;
        let r = retro.shade([0.13, 0.13, 0.13], 0, 0, 0.0);
        assert!((r[0] - raw).abs() < 1e-6, "retro must pass through: {r:?}");
    }

    #[test]
    fn e1_5_trippy_has_no_invented_rgb_rotation() {
        // C# Trippy is `LegacyLighting.Mode = 3`: per-channel subtractive
        // decay. No position/time RGB mixing exists (`E1-5`).
        let trippy = LightStyle::for_mode(LightMode::Trippy);
        assert_eq!(trippy.perturb, 0.0);
        let a = trippy.shade([0.7, 0.4, 0.2], 0, 0, 0.0);
        let b = trippy.shade([0.7, 0.4, 0.2], 1234, 567, 91.0);
        assert_eq!(a, b, "shade must be position/time independent");
        let raw = [0.7 * GLOBAL_BRIGHTNESS, 0.4 * GLOBAL_BRIGHTNESS, 0.2 * GLOBAL_BRIGHTNESS];
        for i in 0..3 {
            assert!((a[i] - raw[i]).abs() < 1e-6, "trippy pass-through {a:?}");
        }
    }
}
