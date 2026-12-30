//! Light modes, styles and the ambient parameter set.
//!
//! `LightMode`/`LightStyle` describe *how* light is rendered (the Rust-side analogue
//! of switching `Lighting.Mode` between the colour engine and the legacy renderer);
//! `LightParams` is the `Main`-state snapshot that `TileLightScanner` consumes.

/// The non-blind `Lighting.GlobalBrightness` value: `Lighting.Initialize`
/// sets `1.2f` (`Lighting.cs:91`) and `UpdateGlobalBrightness` writes `1.2f`
/// every frame, dropping to `1f` while `Main.player[Main.myPlayer].blind`
/// (`Lighting.cs:109-116`). This constant is only that default — consumers
/// that read the *live* property (map byte conversion, `Lighting.Brightness`)
/// must use [`LightStyle::global_brightness`] with the player's `blind` flag.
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
    /// (`Lighting.cs:169-177`). The C# enum is `White=0, Retro=1, Trippy=2,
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
    /// Collapse the light colour to its scalar mean `(r + g + b) / 3`
    /// (`LegacyLighting.cs:288`, `:297`, `:749`: the `_rgb == false`
    /// White/Retro export), never a Rec.601 luma. `LightMode::White` enables
    /// it for consumers that shade a colour-engine map (the capture path,
    /// which computes the modern map for every mode); the live frame/sim
    /// paths clear it for legacy modes because the legacy engine already
    /// exported the scalar mean (`draw.rs:2178-2183`, `npcs.rs:10313-10317`).
    pub grayscale: bool,
    /// Quantise light into this many steps (0/1 = off). There is **no**
    /// quantisation in C# (`Lighting.cs:49-56` only selects the legacy
    /// engine); kept at 0 for every mode so `LightStyle::shade` is a
    /// pass-through for the legacy engines' subtractive banding.
    pub levels: u8,
    /// Position/time-dependent channel mixing. C# Trippy is exactly
    /// `LegacyLighting.Mode = 3` (per-channel subtractive decay,
    /// `LegacyLighting.cs:1398-1516`); the engine already produces the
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
                // `Lighting.cs:45-48` selects `LegacyLighting.Mode = 1`: its
                // scalar channel is the mean `(X + Y + Z) / 3f`
                // (`LegacyLighting.cs:297`, `:749`, then the multiplicative
                // Mode1 swipe `:1248-1327`). `grayscale` now collapses by that
                // same mean, so a colour-engine consumer (capture) gets the
                // White scalar while the legacy frame path clears it.
                grayscale: true,
                levels: 0,
                perturb: 0.0,
                aberration_px: 0.0,
                brightness: GLOBAL_BRIGHTNESS,
            },
            LightMode::Retro => Self {
                mode,
                sliced_blocks: false,
                // `Lighting.cs:49-52` selects `LegacyLighting.Mode = 2`;
                // `_rgb = Mode == 0 || Mode == 3` (`LegacyLighting.cs:662`)
                // is false, so the export collapses to the same scalar mean
                // `(X + Y + Z) / 3f` as White (`:288`, `:297`, `:749`). The
                // 0.04/0.16/0.08 subtractive falloff is the legacy engine's
                // sole Retro effect besides that mean.
                grayscale: true,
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
                // (per-channel subtractive decay, `LegacyLighting.cs:1398-
                // 1516`); no RGB rotation/sine term exists in C# (E1-5).
                perturb: 0.0,
                // The shader hook exists (`Globals::aberration`), but applying it to
                // full-screen sky quads would sample past their atlas sheet. Enable
                // it only once instances carry a per-sprite flag.
                aberration_px: 0.0,
                brightness: GLOBAL_BRIGHTNESS,
            },
        }
    }

    /// `Lighting.UpdateGlobalBrightness` (`Lighting.cs:109-116`): the effective
    /// `Lighting.GlobalBrightness` property — `1.2f`, or `1f` while
    /// `Main.player[Main.myPlayer].blind` (the Darkness debuff). Unlike
    /// [`GLOBAL_BRIGHTNESS`] (the `Lighting.Initialize` default, `:91`) this
    /// is the live value that `GetColor`, `GetColor9Slice` and
    /// `Lighting.Brightness` multiply by.
    #[inline]
    pub fn global_brightness(blind: bool) -> f32 {
        if blind { 1.0 } else { GLOBAL_BRIGHTNESS }
    }

    /// The style the live frame and sim paths use for the active light mode
    /// and local player: [`Self::for_mode`] with the `legacy_active`
    /// pass-through (the block duplicated at `draw.rs:2178-2183` and
    /// `npcs.rs:10313-10317`) and the `Lighting.UpdateGlobalBrightness`
    /// blind drop applied in one place.
    ///
    /// White/Retro/Trippy select `LegacyLighting` (`Lighting.cs:45-56`), whose
    /// own pass already produces the mode's light (White/Retro scalar mean,
    /// Trippy per-channel subtractive decay), so the colour-engine transforms
    /// stay off; `blind` drops `GlobalBrightness` 1.2 -> 1.0
    /// (`Lighting.cs:109-116`).
    ///
    /// The capture path computes the modern colour map in every mode
    /// (`capture_render.rs:290`), so it still needs [`Self::for_mode`]'s White
    /// mean collapse rather than this legacy pass-through.
    pub fn for_mode_with_blind(mode: LightMode, blind: bool) -> Self {
        let mut style = Self::for_mode(mode);
        if mode != LightMode::Color {
            style.grayscale = false;
            style.levels = 0;
            style.perturb = 0.0;
        }
        style.brightness = Self::global_brightness(blind);
        style
    }

    /// Transforms one light sample into the tint written to the instance buffer.
    #[inline]
    pub fn shade(&self, light: [f32; 3], x: i32, y: i32, time: f32) -> [f32; 3] {
        self.shade_impl(light, x, y, time, true)
    }

    /// `Lighting.GetColorClamped` (`Lighting.cs:211-220`): the same engine
    /// transforms as [`Self::shade`] but WITHOUT the `GlobalBrightness` ×1.2
    /// (`GetColor` applies it, `Lighting.cs:222-250`). The player body/armour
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
            // `LegacyLighting.cs:749`: the non-RGB export collapses the
            // triplet to `(X + Y + Z) / 3f` (`:288`, `:297`), not Rec.601 luma.
            let l = (c[0] + c[1] + c[2]) / 3.0;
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
    /// `Main.masterColor` (0..=1): the master-rarity pulse oscillator
    /// (`Main.cs:1334`, stepped in `Main.cs:18505-18515`; the `App.master_color`
    /// field). Read by the 698 dead-cells jar lid colour (`TileDrawing.cs:9757`);
    /// not part of the light cache key.
    pub master_color: f32,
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
    /// `LightingEngine.cs:127`/`LegacyLighting.cs:726`): echo-coated
    /// (invisible) blocks and walls keep blocking/qualifying for light only
    /// while the player can see them; hidden, light passes through. W4-g78
    /// wired the seeing systems (the EchoMonolith scene scan + the
    /// `Player.CanSeeInvisibleBlocks` grants, 4409/5345) — the frame feeds
    /// `scene::should_show_invisible_blocks_and_walls`;
    /// `TR_SHOW_INVISIBLE=1` still pins it for A/B shots.
    pub draw_invisible_walls: bool,
    /// `Main.waterStyle` (`LightingEngine.cs:150-185`): the new engine's
    /// water attenuation depends on the style. The frame feeds the current
    /// `DrawWaters`/`RenderWater` value (`Main.cs:59084`, inside `DrawWaters`
    /// at `:59074`), read by `Lighting.LightTiles` at `:63850`.
    pub water_style: u8,
    /// `Main.SceneState.airLightDecay` (`SceneState.cs:16`, set to `1f` by
    /// `Reset` at `:51`, ramped by `UpdateLightDecay` at `:325-326`): the
    /// post-shimmer/FTW multiplier applied to the air decay.
    pub air_light_decay: f32,
    /// `Main.SceneState.solidLightDecay` (`SceneState.cs:18`, reset to `1f`
    /// at `:52`, ramped at `:326`).
    pub solid_light_decay: f32,
    /// `Main.SceneMetrics.PerspectivePlayer.nightVision`
    /// (`LightingEngine.cs:187-191`): the Night Owl per-frame x1.03.
    pub night_vision: bool,
    /// `...blind` (`LightingEngine.cs:192-196`): Darkness x0.95.
    pub blind: bool,
    /// `...blackout` (`LightingEngine.cs:197-201`): x0.85.
    pub blackout: bool,
    /// `...headcovered` (`LightingEngine.cs:202-206`): x0.85.
    pub headcovered: bool,
    /// `Main.netMode` (`0` single player, `1` client, `2` host): selects the
    /// `PortalHelper.GetPortalColor` hue arm for tile 209.
    pub net_mode: u8,
    /// `Main.myPlayer`: the local player slot used in the net-game portal hue.
    pub my_player: i32,
}

/// Deliberate Rust test fixtures, **not** a mirror of the `Main` static
/// initialisers: C# starts at `Main.time = 13500.0` (`Main.cs:1278`),
/// `Main.tileColor` at the zero `Color` (`Main.cs:1264`) and
/// `Main.mouseTextColor` at byte 0 (`Main.cs:1784`, it only ramps 190..=255
/// in `Update`). The live frame path fills every field from the world
/// snapshot (`app/frame/draw.rs:1530`), so only tests see these values; they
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
            master_color: 1.0, // `Main.cs:1334`: `masterColor = 1f`.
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
            net_mode: 0,
            my_player: 0,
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
            net_mode: self.net_mode,
            my_player: self.my_player,
            world_revision,
        }
    }

    /// A cheap identity of the stable ambient parameters that belong in the
    /// app's world-instance (G6) cache key. The light map keeps its own exact
    /// key (`key()`); this only has to change when a *non-clock* ambient
    /// input changes.
    ///
    /// C0005: the per-tick oscillators/clocks (`mouse_text_color`,
    /// `demon_torch`, `disco`, `global_time`, `time_for_visuals`, `time`,
    /// `rng_seed`) and `hell_glow` (a sine of `anim_time`) step on every
    /// rendered frame, so hashing them here made `WorldFrameKey.light_params`
    /// differ every frame and the G6 world range never reused. They stay in
    /// `key()` (the exact light-map cache key), while the frame key
    /// tracks light-map changes through `LightMap::generation()`. Only the
    /// stable state flags below can invalidate cached tile pixels without a
    /// clock step. `master_color` is deliberately absent from both keys (the
    /// 698 jar lid reads it; the G6 `anim` slot carries its pulse).
    pub fn identity(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        [
            self.sky[0].to_bits(),
            self.sky[1].to_bits(),
            self.sky[2].to_bits(),
        ]
        .hash(&mut h);
        self.day_time.hash(&mut h);
        self.raining.hash(&mut h);
        self.shimmer_darken.to_bits().hash(&mut h);
        self.shimmer_alpha.to_bits().hash(&mut h);
        self.sundial_cooldown.hash(&mut h);
        self.moondial_cooldown.hash(&mut h);
        self.cage_mode.hash(&mut h);
        self.draw_invisible_walls.hash(&mut h);
        self.water_style.hash(&mut h);
        self.air_light_decay.to_bits().hash(&mut h);
        self.solid_light_decay.to_bits().hash(&mut h);
        self.night_vision.hash(&mut h);
        self.blind.hash(&mut h);
        self.blackout.hash(&mut h);
        self.headcovered.hash(&mut h);
        self.net_mode.hash(&mut h);
        self.my_player.hash(&mut h);
        h.finish()
    }
}

/// D2: identity of one light computation, compared bit-exactly (no hashing). A hit
/// means the map's `colors` already hold the correct result. `world_revision` makes
/// any future tile edit invalidate the cache.
#[derive(Clone, Copy, PartialEq, Hash, Debug)]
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
    net_mode: u8,
    my_player: i32,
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
        // C# White is `LegacyLighting.Mode = 1` (`Lighting.cs:45-48`): the
        // scalar channel is the mean collapse `(X + Y + Z) / 3f`
        // (`LegacyLighting.cs:297`, `:749`), not a Rec.601 luma.
        assert!(white.grayscale);
        assert!(wht[0] == wht[1] && wht[1] == wht[2], "white {wht:?}");
        let (r, g, b) = (
            c[0] * GLOBAL_BRIGHTNESS,
            c[1] * GLOBAL_BRIGHTNESS,
            c[2] * GLOBAL_BRIGHTNESS,
        );
        let mean = (r + g + b) / 3.0;
        assert!((wht[0] - mean).abs() < 1e-6, "white mean {wht:?} vs {mean}");
        let rec601 = r * 0.299 + g * 0.587 + b * 0.114;
        assert!((wht[0] - rec601).abs() > 1e-3, "must not be Rec.601: {wht:?}");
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
    fn c28373_c28374_retro_exports_the_legacy_scalar_mean() {
        // `Lighting.cs:49-52` selects `LegacyLighting.Mode = 2`;
        // `_rgb = Mode == 0 || Mode == 3` (`LegacyLighting.cs:662`) is false,
        // so the export is the scalar mean `(X + Y + Z) / 3f` (`:297`, `:749`)
        // exactly like White. The live legacy path clears it via
        // `for_mode_with_blind`; the capture path uses `for_mode` directly.
        let retro = LightStyle::for_mode(LightMode::Retro);
        assert!(retro.grayscale);
        let c = [0.8, 0.4, 0.2];
        let out = retro.shade(c, 0, 0, 0.0);
        let mean = (c[0] + c[1] + c[2]) * GLOBAL_BRIGHTNESS / 3.0;
        assert_eq!(out[0], out[1]);
        assert_eq!(out[1], out[2]);
        assert!((out[0] - mean).abs() < 1e-6, "retro mean {out:?} vs {mean}");
        assert!(!LightStyle::for_mode_with_blind(LightMode::Retro, false).grayscale);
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

    #[test]
    fn c3073_global_brightness_drops_to_one_while_blind() {
        // `Lighting.UpdateGlobalBrightness` (`Lighting.cs:109-116`):
        // `GlobalBrightness = 1.2f; if (Main.player[Main.myPlayer].blind)
        // GlobalBrightness = 1f;`.
        assert_eq!(LightStyle::global_brightness(false), GLOBAL_BRIGHTNESS);
        assert_eq!(LightStyle::global_brightness(true), 1.0);
        let blind = LightStyle::for_mode_with_blind(LightMode::Color, true);
        assert_eq!(blind.brightness, 1.0);
        let seeing = LightStyle::for_mode_with_blind(LightMode::White, false);
        assert_eq!(seeing.brightness, GLOBAL_BRIGHTNESS);
    }

    #[test]
    fn c3075_grayscale_uses_the_legacy_mean_not_rec601_luma() {
        // `LegacyLighting.cs:288`/`:297`/`:749`: the non-RGB (`_rgb == false`,
        // `:662`) White/Retro export collapses the triplet to
        // `(color.X + color.Y + color.Z) / 3f`, never Rec.601 luma.
        let mut style = LightStyle::for_mode(LightMode::Color);
        style.grayscale = true;
        let c = [0.8, 0.4, 0.2];
        let out = style.shade(c, 0, 0, 0.0);
        let (r, g, b) = (
            c[0] * GLOBAL_BRIGHTNESS,
            c[1] * GLOBAL_BRIGHTNESS,
            c[2] * GLOBAL_BRIGHTNESS,
        );
        let mean = (r + g + b) / 3.0;
        assert_eq!(out[0], out[1]);
        assert_eq!(out[1], out[2]);
        assert!((out[0] - mean).abs() < 1e-6, "mean {out:?} vs {mean}");
        let rec601 = r * 0.299 + g * 0.587 + b * 0.114;
        assert!((out[0] - rec601).abs() > 1e-3, "must not be Rec.601: {out:?}");
    }

    #[test]
    fn c3075_legacy_modes_clear_the_colour_engine_transforms() {
        // `Lighting.cs:45-56`: White/Retro/Trippy select `LegacyLighting`, so
        // the shared style constructor must clear the colour-engine
        // transforms (the write-up in draw.rs:2171-2183 / npcs.rs:10312-10317)
        // and apply only the `UpdateGlobalBrightness` blind drop.
        for mode in [LightMode::White, LightMode::Retro, LightMode::Trippy] {
            let s = LightStyle::for_mode_with_blind(mode, false);
            assert!(!s.grayscale, "{mode:?}");
            assert_eq!(s.levels, 0, "{mode:?}");
            assert_eq!(s.perturb, 0.0, "{mode:?}");
            assert_eq!(s.brightness, GLOBAL_BRIGHTNESS, "{mode:?}");
            assert_eq!(
                LightStyle::for_mode_with_blind(mode, true).brightness,
                1.0,
                "{mode:?}"
            );
        }
        let color = LightStyle::for_mode_with_blind(LightMode::Color, false);
        assert!(color.sliced_blocks);
        assert_eq!(color.brightness, GLOBAL_BRIGHTNESS);
        assert_eq!(LightStyle::for_mode_with_blind(LightMode::Color, true).brightness, 1.0);
    }

    /// c28366: the D2/D3 light-map cache (`LightMap::compute_into_impl`,
    /// `lighting/mod.rs`) returns early on an equal key, skipping the rescan and
    /// the blur RNG advance C# performs on every `ProcessScan`/`ProcessBlur`
    /// (`LightingEngine.cs:118-136`, no memo — documented deviation,
    /// `docs/ANALYSIS.md:801-807`). The key must flip on every volatile per-frame
    /// input so a same-frame hit can never serve stale colours.
    #[test]
    fn light_key_is_sensitive_to_every_volatile_input() {
        let base = LightParams::default();
        let key = base.key(7);
        let mut p = base;
        p.mouse_text_color = p.mouse_text_color.wrapping_add(1);
        assert_ne!(key, p.key(7), "mouse_text_color must invalidate the cache");
        let mut p = base;
        p.rng_seed = p.rng_seed.wrapping_add(1);
        assert_ne!(key, p.key(7), "rng_seed must invalidate the cache");
        let mut p = base;
        p.time_for_visuals += 1.0;
        assert_ne!(key, p.key(7), "time_for_visuals must invalidate the cache");
        let mut p = base;
        p.air_light_decay = 0.5;
        assert_ne!(key, p.key(7), "air_light_decay must invalidate the cache");
        assert_ne!(key, base.key(8), "world_revision must invalidate the cache");
    }

    /// C0005 (AUDIT-5): `LightParams::identity()` feeds the app's G6
    /// `WorldFrameKey.light_params`; hashing the per-tick oscillators/clocks
    /// made the world range miss on every drawn frame. The exact light-map
    /// key (`key()`) must keep seeing them, the G6 identity must not.
    #[test]
    fn a5_c0005_identity_ignores_per_frame_clocks() {
        let base = LightParams::default();
        let id = base.identity();
        assert_eq!(id, base.identity(), "identity must be deterministic");

        // Per-tick clocks/oscillators: the exact light-map key still flips
        // (same-frame map cache stays correct) but the G6 identity is stable.
        let mut p = base;
        p.mouse_text_color = p.mouse_text_color.wrapping_add(1);
        assert_ne!(base.key(0), p.key(0));
        assert_eq!(id, p.identity(), "mouse_text_color is a per-tick oscillator");
        let mut p = base;
        p.demon_torch = (p.demon_torch - 0.01).max(0.0);
        assert_ne!(base.key(0), p.key(0));
        assert_eq!(id, p.identity(), "demon_torch is a per-tick oscillator");
        let mut p = base;
        p.disco = [1, 2, 3];
        assert_eq!(id, p.identity(), "disco is a per-frame oscillator");
        let mut p = base;
        p.global_time = 12.5;
        assert_eq!(id, p.identity(), "global_time is a clock");
        let mut p = base;
        p.time_for_visuals += 1.0;
        assert_eq!(id, p.identity(), "time_for_visuals is a clock");
        let mut p = base;
        p.time = 1234.0;
        assert_eq!(id, p.identity(), "time is a clock");
        let mut p = base;
        p.rng_seed = p.rng_seed.wrapping_add(1);
        assert_eq!(id, p.identity(), "rng_seed is a per-frame seed");
        let mut p = base;
        p.hell_glow = (p.hell_glow + 0.01).min(1.0);
        assert_eq!(id, p.identity(), "hell_glow is a sine of the global clock");

        // Stable state flags still invalidate the cached world range.
        let mut p = base;
        p.water_style = p.water_style.wrapping_add(1);
        assert_ne!(id, p.identity(), "water_style must invalidate");
        let mut p = base;
        p.day_time = !p.day_time;
        assert_ne!(id, p.identity(), "day_time must invalidate");
        let mut p = base;
        p.raining = !p.raining;
        assert_ne!(id, p.identity(), "raining must invalidate");
        let mut p = base;
        p.draw_invisible_walls = !p.draw_invisible_walls;
        assert_ne!(id, p.identity(), "draw_invisible_walls must invalidate");
        let mut p = base;
        p.blind = !p.blind;
        assert_ne!(id, p.identity(), "blind must invalidate");
        let mut p = base;
        p.sky = [0.5, 0.5, 0.5];
        assert_ne!(id, p.identity(), "sky must invalidate");
        let mut p = base;
        p.shimmer_darken = 0.5;
        assert_ne!(id, p.identity(), "shimmer_darken must invalidate");
        let mut p = base;
        p.cage_mode[0][0] = 2;
        assert_ne!(id, p.identity(), "cage_mode must invalidate");
    }
}
