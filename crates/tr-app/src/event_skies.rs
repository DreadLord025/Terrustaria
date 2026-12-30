//! The birthday-party sky: `PartySky` (`GameContent/Skies/PartySky.cs`), the
//! floating balloons. It is a `CustomSky` effect the `SkyManager`
//! activates/deactivates on the scheduler's `UpdateTime` edge
//! (`BirthdayParty.cs:185-197`) and updates `max(1, dayRate)` times per tick
//! (`SkyManager.cs:24-46`).
//!
//! It owns a `new UnifiedRandom()` (`PartySky.cs:79`) — the C# parameterless
//! ctor is clock-seeded (`UnifiedRandom.cs:18-21`), so the port seeds it
//! deterministically from the world seed (a recorded deviation: the visual
//! scatter is reproducible, the stream shape is the exact C# one).
//!
//! The draw is a depth-sandwich member (`SkyManager.DrawToDepth`): balloons
//! span depths 1.6..3.35 and ride the sky pass's per-depth boundaries
//! (`draw_balloons_band`, threaded through `draw_sky`/`AmbiencePass` — the
//! f40 `lantern_sky` shape, W4-c39 exec per research/114 §1e). The same band
//! dispatcher carries `MoonLordSky.Draw`'s full-screen black overlay
//! (`draw_moon_lord_band`, C0023/C0024): the boss intensity from
//! `SceneMetrics.MoonLordSkyIntensity` and the `MonolithMoonLord` fade. The lantern
//! half was folded into f40's `render/lantern_sky.rs` at the merge
//! (research/114 §1b), which is the port's single LanternSky; only its
//! tint helpers remain here because the c39 witnesses pin them.

use glam::Vec2;
use tr_core::UnifiedRandom;

/// One party balloon (`PartySky.Balloon`, `PartySky.cs:11-67`).
#[derive(Clone, Debug)]
pub(crate) struct Balloon {
    pub active: bool,
    pub position: Vec2,
    pub depth: f32,
    pub speed: f32,
    /// The sheet index 0..2 (`Extra_69..71`); 2 is the rare 1/30 variant.
    pub texture: u32,
    pub variant: u32,
    /// `_frameCounter` (the `Frame` setter wraps at 42, `:59`).
    pub frame_counter: i32,
}

impl Balloon {
    /// `GetSourceRectangle` (`:63-66`): column `Variant`, row
    /// `_frameCounter / 14` of the 3x3 grid.
    pub fn frame_cell(&self) -> (u32, u32) {
        (self.variant, (self.frame_counter / 14) as u32)
    }
}

/// The event sky's live state (the party half; the lantern sky lives in
/// `render/lantern_sky.rs`).
pub(crate) struct EventSkies {
    // --- PartySky ---
    party_active: bool,
    party_leaving: bool,
    /// `GameEffect.Opacity` — `SceneState.cs:130-131` ramps it toward 1 while a
    /// town NPC (or party monolith) is present, else toward 0, 0.01/tick.
    pub party_opacity: f32,
    balloons: Vec<Balloon>,
    balloons_drawing: i32,
    party_rng: UnifiedRandom,
    /// `PartySky.MultipleSkyWorkaroundFix` (`:69`): the dayRate-0 skip latch.
    party_workaround: bool,
    // --- `SkyManager.ProcessCloudAlpha` (`SkyManager.cs:101-108`) ---
    /// The nine fading skies whose `GetCloudAlpha` overrides the base 1:
    /// 0..=3 the lunar-pillar skies ("Stardust"/"Nebula"/"Vortex"/"Solar",
    /// `SceneState.cs:105-108`), 4..=7 the monolith pillar skies
    /// ("MonolithVortex"/"MonolithNebula"/"MonolithStardust"/"MonolithSolar",
    /// `:111-114`), 8 the for-player `MonolithMoonLord`
    /// (`MoonLordSky(forPlayer: true)`, `:115`).
    cloud_active: [bool; 9],
    /// `_fadeOpacity` of each (`SolarSky.cs:40-48`, `MoonLordSky.cs:28-41`).
    cloud_fade: [f32; 9],
    /// The non-for-player `MoonLordSky` ("MoonLord", `SceneState.cs:109`):
    /// `Activate` pins `_fadeOpacity = 1` and `Deactivate` zeroes it
    /// (`MoonLordSky.cs:77-97`), so its cloud factor is a hard 0 while active.
    boss_moon_lord_active: bool,
    /// `SceneMetrics.MoonLordSkyIntensity` (`SceneMetrics.cs:299-310`) of the
    /// latest [`Self::manage_cloud_skies`] scan: the boss `MoonLordSky`'s
    /// `GetIntensity()` (`MoonLordSky.cs:43-55`) at draw time, where the
    /// `SceneMetrics` is not threaded (`draw_moon_lord_band`).
    boss_moon_lord_intensity: f32,
}

impl Default for EventSkies {
    fn default() -> Self {
        Self::new(0)
    }
}

impl EventSkies {
    /// Seed both skies' private streams from the world seed (the C#
    /// parameterless `UnifiedRandom()` is clock-seeded; the port pins it).
    pub(crate) fn new(world_seed: u64) -> Self {
        Self {
            party_active: false,
            party_leaving: false,
            party_opacity: 0.0,
            balloons: Vec::new(),
            balloons_drawing: 0,
            party_rng: UnifiedRandom::new((world_seed ^ 0x5E6F_7A8B) as i32),
            party_workaround: false,
            cloud_active: [false; 9],
            cloud_fade: [0.0; 9],
            boss_moon_lord_active: false,
            boss_moon_lord_intensity: 0.0,
        }
    }

    /// `PartySky.Activate` (`:247-260`).
    pub(crate) fn activate_party(&mut self, ctx: &SkyCtx) {
        if self.party_active {
            self.party_leaving = false;
            self.generate_balloons(true, ctx);
        } else {
            self.generate_balloons(false, ctx);
            self.party_active = true;
            self.party_leaving = false;
        }
    }

    /// `PartySky.Deactivate` (`:262-265`).
    pub(crate) fn deactivate_party(&mut self) {
        self.party_leaving = true;
    }

    /// `PartySky.GenerateBalloons` (`:93-111`).
    fn generate_balloons(&mut self, only_missing: bool, ctx: &SkyCtx) {
        let count = (ctx.max_tiles_y / 4) as usize;
        if !only_missing {
            self.balloons = vec![
                Balloon {
                    active: false,
                    position: Vec2::ZERO,
                    depth: 0.0,
                    speed: 0.0,
                    texture: 0,
                    variant: 0,
                    frame_counter: 0,
                };
                count
            ];
        }
        // `PartySky.cs:103-104`: both truncations run in `double`
        // (`(int)((double)Main.screenPosition.Y * 0.7 - (double)Main.screenHeight)`,
        // then `(int)((double)num - Main.worldSurface * 16.0)`), not f32 (B6).
        let num = (ctx.screen_position_y as f64 * 0.7 - ctx.screen_height as f64) as i32;
        let min_value = (num as f64 - ctx.world_surface * 16.0) as i32;
        for i in 0..self.balloons.len() {
            if !only_missing || !self.balloons[i].active {
                let x = self.party_rng.next_range(0, ctx.max_tiles_x) * 16;
                let y = self.party_rng.next_range(min_value, num);
                self.balloons[i].position = Vec2::new(x as f32, y as f32);
                self.reset_balloon(i);
                self.balloons[i].active = true;
            }
        }
        self.balloons_drawing = self.balloons.len() as i32;
    }

    /// `PartySky.ResetBalloon` (`:113-123`): the depth ladder (near first),
    /// the speed, the 2-sheet pick + the 1/30 rare third sheet, the 3-variant.
    fn reset_balloon(&mut self, i: usize) {
        let len = self.balloons.len() as f32;
        self.balloons[i].depth = i as f32 / len * 1.75 + 1.6;
        self.balloons[i].speed = -1.5 - 2.5 * self.party_rng.next_double() as f32;
        self.balloons[i].texture = self.party_rng.next_range(0, 2) as u32;
        self.balloons[i].variant = self.party_rng.next_range(0, 3) as u32;
        if self.party_rng.next_range(0, 30) == 0 {
            self.balloons[i].texture = 2;
        }
    }

    /// `PartySky.Update` (`:125-169`), one iteration. The dayRate-0 skip
    /// (`MultipleSkyWorkaroundFix`), the 42-wrap frame counter, the rise +
    /// wind drift, and the reset/deactivate above Y 300.
    pub(crate) fn update_party(&mut self, day_rate: i32, wind: f32, ctx: &SkyCtx) {
        // `SkyManager.Update` only walks `_activeSkies` (`SkyManager.cs:31-45`),
        // so `PartySky.Update` never runs before the first `Activate`. Mirror
        // that membership: letting the pre-activation ticks reach the
        // `_active = true` tail (`:168`) over the empty Vec made every
        // `Activate` take the `only_missing` branch and generate nothing
        // (B1/F1). With this gate the first `Activate` sees `_active == false`,
        // takes the else branch and fills the field (`PartySky.cs:247-260`).
        if !self.party_active {
            return;
        }
        if !self.party_workaround && day_rate == 0 {
            return;
        }
        // `PartySky.cs:131` clears `MultipleSkyWorkaroundFix`, but
        // `Main.DoUpdate` re-arms it at the top of every 60 Hz tick
        // (`Main.cs:17116`) before `SkyManager.Update` (`Main.cs:17414`,
        // `SkyManager.cs:24-46`), so every tick's update sees it set. The
        // port arms once per rendered frame (`app/frame/world.rs:1198`) and
        // calls this once per banked 60 Hz step at `dayRate == 0`; clearing
        // the latch here made the second step of a multi-step frame return
        // early (`c0633`). Keeping it armed matches the per-step re-arm.
        for i in 0..self.balloons.len() {
            if !self.balloons[i].active {
                continue;
            }
            self.balloons[i].frame_counter = (self.balloons[i].frame_counter + 1) % 42;
            self.balloons[i].position.y += self.balloons[i].speed;
            self.balloons[i].position.x += wind * (3.0 - self.balloons[i].speed);
            if self.balloons[i].position.y < 300.0 {
                if !self.party_leaving {
                    self.reset_balloon(i);
                    let x = self.party_rng.next_range(0, ctx.max_tiles_x) * 16;
                    self.balloons[i].position =
                        Vec2::new(x as f32, ctx.world_surface as f32 * 16.0 + 1600.0);
                    if self.party_rng.next_range(0, 30) == 0 {
                        self.balloons[i].texture = 2;
                    }
                } else {
                    self.balloons[i].active = false;
                    self.balloons_drawing -= 1;
                }
            }
        }
        if self.balloons_drawing == 0 {
            self.party_active = false;
        }
        self.party_active = true;
    }

    /// `Main.cs:17116`: `PartySky.MultipleSkyWorkaroundFix = true` is assigned
    /// at the top of every 60 Hz `DoUpdate`, before `SkyManager.Update`
    /// (`Main.cs:17414`). `PartySky.Update` (`PartySky.cs:127-131`) only skips
    /// on `dayRate == 0` when the flag is already `false`; the latch stays
    /// armed across the port's banked fixed steps (see `update_party`), so a
    /// `dayRate == 0` tick (creative FreezeTime / `TR_DAY`) still advances
    /// the sky once per step. Without arming the flag the port froze the
    /// balloons on every frozen-time tick (B8/F6). Call this at the
    /// `SkyManager.Update` slot, before the update loop.
    pub(crate) fn arm_party_workaround(&mut self) {
        self.party_workaround = true;
    }

    /// `SceneState.cs:130-131`'s `MoveTowards` (`:519-538`) on the party sky's
    /// `Opacity`: toward 1 while a town NPC (or party monolith) is present, else 0.
    pub(crate) fn ramp_party_opacity(&mut self, town_present: bool) {
        let target = if town_present { 1.0 } else { 0.0 };
        if self.party_opacity < target {
            self.party_opacity = (self.party_opacity + 0.01).min(target);
        } else if self.party_opacity > target {
            self.party_opacity = (self.party_opacity - 0.01).max(target);
        }
    }

    /// The balloon draw gate (`PartySky.cs:182`).
    pub(crate) fn party_draw_visible(
        &self,
        screen_y: f32,
        world_surface_px: f32,
        game_menu: bool,
    ) -> bool {
        !game_menu && screen_y <= world_surface_px && self.party_opacity > 0.0
    }

    /// `SceneState.cs:105-115`'s `ManageSpecialBiomeVisuals` edges for the
    /// cloud-alpha skies: activate when the in-zone flag differs from the
    /// sky's `IsActive()` (active, or its fade still above 0.001). `Activate`
    /// resets the fade to 0.002 (`MoonLordSky.cs:80-83`, `SolarSky.cs:125`);
    /// the boss `MoonLord` instance pins it at 1 instead (`:84-87`).
    /// `player_monolith_shader` carries the perspective player's
    /// `[vortex, nebula, stardust, solar, moon_lord]` worn-monolith shader
    /// flags (A05-0019 / `SceneState.cs:111-115` `|| perspectivePlayer.*`).
    pub(crate) fn manage_cloud_skies(
        &mut self,
        metrics: &tr_core::scene::SceneMetrics,
        player_monolith_shader: [bool; 5],
    ) {
        let tower_close = metrics.close_enough_to_solar_tower()
            || metrics.close_enough_to_vortex_tower()
            || metrics.close_enough_to_nebula_tower()
            || metrics.close_enough_to_stardust_tower();
        let monolith = |n: usize| {
            (!tower_close && metrics.active_monolith_type == n as i32)
                || player_monolith_shader[n]
        };
        let zones = [
            metrics.close_enough_to_stardust_tower(),
            metrics.close_enough_to_nebula_tower(),
            metrics.close_enough_to_vortex_tower(),
            metrics.close_enough_to_solar_tower(),
            monolith(0), // MonolithVortex
            monolith(1), // MonolithNebula
            monolith(2), // MonolithStardust
            monolith(3), // MonolithSolar
            monolith(4), // MonolithMoonLord (`MoonLordSky(forPlayer: true)`)
        ];
        for (i, &in_zone) in zones.iter().enumerate() {
            let is_active = self.cloud_active[i] || self.cloud_fade[i] > 0.001;
            if in_zone != is_active {
                if in_zone {
                    self.cloud_active[i] = true;
                    self.cloud_fade[i] = 0.002;
                } else {
                    self.cloud_active[i] = false;
                }
            }
        }
        // `SceneState.cs:109`: `ClosestNPCPosition[398] != Vector2.Zero`.
        self.boss_moon_lord_active = metrics
            .closest_npc_position
            .get(398)
            .is_some_and(|p| *p != [0.0, 0.0]);
        // `MoonLordSky.cs:49-54`: the non-for-player intensity is
        // `SceneMetrics.MoonLordSkyIntensity ?? 0f`. Cache it from the same
        // scan for the draw band, which receives no `SceneMetrics`.
        self.boss_moon_lord_intensity = metrics.moon_lord_sky_intensity().unwrap_or(0.0);
    }

    /// `SkyManager.Update` (`SkyManager.cs:24-46`)'s per-iteration walk over
    /// the cloud-alpha fades: `_fadeOpacity` moves +-0.01 toward the active
    /// state, only while the sky is in `_activeSkies` (active, or fade still
    /// above 0.001) (`SolarSky.cs:40-48`, `MoonLordSky.cs:28-41`).
    pub(crate) fn update_cloud_skies(&mut self) {
        for i in 0..self.cloud_fade.len() {
            if self.cloud_active[i] || self.cloud_fade[i] > 0.001 {
                if self.cloud_active[i] {
                    self.cloud_fade[i] = (self.cloud_fade[i] + 0.01).min(1.0);
                } else {
                    self.cloud_fade[i] = (self.cloud_fade[i] - 0.01).max(0.0);
                }
            }
        }
    }

    /// `SkyManager.ProcessCloudAlpha` (`SkyManager.cs:101-108`): the product
    /// of every active sky's `GetCloudAlpha()`, clamped to `[0,1]`. Every
    /// other ported sky keeps the base 1 (`CustomSky.cs:21-24`); the pillar
    /// skies return `(1 - fade) * 0.3 + 0.7` (`SolarSky.cs:119-121`), the
    /// for-player `MoonLordSky` `1 - fade` (`MoonLordSky.cs:72-75`), and the
    /// boss `MoonLordSky` is 0 while active (`_fadeOpacity = 1`, `:84-87`).
    pub(crate) fn process_cloud_alpha(&self) -> f32 {
        let mut num = 1.0f32;
        for i in 0..self.cloud_fade.len() {
            if self.cloud_active[i] || self.cloud_fade[i] > 0.001 {
                let fade = self.cloud_fade[i];
                if i < 8 {
                    num *= (1.0 - fade) * 0.3 + 0.7;
                } else {
                    num *= 1.0 - fade;
                }
            }
        }
        if self.boss_moon_lord_active {
            num *= 0.0;
        }
        num.clamp(0.0, 1.0)
    }

    /// `SkyManager.ProcessTileColor` (`SkyManager.cs:92-99`) snapshot for
    /// `Main.ApplyColorOfTheSkiesToTiles` (`Main.cs:64898`). The eight fading
    /// pillar / monolith-pillar skies (`_activeSkies` membership mirrors
    /// [`Self::process_cloud_alpha`]) contribute their `_fadeOpacity`; the
    /// for-player `MonolithMoonLord` (`cloud_fade[8]`) is its own intensity
    /// (`MoonLordSky.cs:43-48`) and the boss `MoonLord` takes
    /// `SceneMetrics.MoonLordSkyIntensity` (`MoonLordSky.cs:49-54`,
    /// `SceneMetrics.cs:299-310`, 0 when the metric is absent).
    pub(crate) fn tile_color_skies(
        &self,
        metrics: &tr_core::scene::SceneMetrics,
    ) -> tr_core::sky_color::TileColorSkies {
        let mut pillar_fades = [0.0f32; 8];
        for (i, fade) in pillar_fades.iter_mut().enumerate() {
            if self.cloud_active[i] || self.cloud_fade[i] > 0.001 {
                *fade = self.cloud_fade[i];
            }
        }
        let moon_lord_monolith =
            (self.cloud_active[8] || self.cloud_fade[8] > 0.001).then_some(self.cloud_fade[8]);
        let moon_lord_boss = self
            .boss_moon_lord_active
            .then(|| metrics.moon_lord_sky_intensity().unwrap_or(0.0));
        tr_core::sky_color::TileColorSkies {
            pillar_fades,
            moon_lord_monolith,
            moon_lord_boss,
        }
    }

    /// `MoonLordSky.GetIntensity` (`MoonLordSky.cs:43-55`) for the two Moon
    /// Lord sky instances at draw time, `(MonolithMoonLord, MoonLord)`. The
    /// for-player monolith arm is its `_fadeOpacity` (`cloud_fade[8]`); the
    /// boss arm is the `SceneMetrics.MoonLordSkyIntensity` cached by the latest
    /// [`Self::manage_cloud_skies`] scan (0 when the metric is absent). `None`
    /// while the instance is outside `_activeSkies` (`_isActive` false and fade
    /// <= 0.001, `MoonLordSky.cs:105-112`).
    pub(crate) fn moon_lord_draw_intensities(&self) -> (Option<f32>, Option<f32>) {
        let monolith =
            (self.cloud_active[8] || self.cloud_fade[8] > 0.001).then_some(self.cloud_fade[8]);
        let boss = self
            .boss_moon_lord_active
            .then_some(self.boss_moon_lord_intensity);
        (monolith, boss)
    }

    /// `AnActiveSkyConflictsWithAmbience` (`AmbientSky.cs:1362-1369`):
    /// `SkyManager.Instance["MonolithMoonLord"].IsActive() ||
    /// SkyManager.Instance["MoonLord"].IsActive()`. `MoonLordSky.IsActive`
    /// (`MoonLordSky.cs:105-112`) is `_isActive || _fadeOpacity > 0.001`, so
    /// the monolith arm includes its fade tail (`cloud_fade[8] > 0.001`) and
    /// the boss arm is the in-zone flag (`boss_moon_lord_active`; the boss
    /// sky zeroes its fade on `Deactivate`, `:93-96`) (A09-0039).
    pub(crate) fn conflicts_with_ambience(&self) -> bool {
        self.boss_moon_lord_active || self.cloud_active[8] || self.cloud_fade[8] > 0.001
    }

    /// `PartySky.Draw`'s menu clear (`PartySky.cs:173-181`): on a front
    /// screen the sky drops `_active`/`_leaving` and every balloon's
    /// `Active` before the `:182` `Main.gameMenu` return. Called from the
    /// front branch of `app/frame/draw.rs` beside `lantern_sky.menu_clear()`;
    /// with every balloon inactive the band's `b.active` walk draws nothing.
    pub(crate) fn menu_clear(&mut self) {
        if self.party_active {
            self.party_active = false;
            self.party_leaving = false;
            for b in &mut self.balloons {
                b.active = false;
            }
        }
    }
}

/// The per-tick inputs the skies read off `Main` (`screenPosition`,
/// `screenWidth/Height`, `maxTilesX/Y`, `worldSurface`, `windSpeedCurrent`).
#[derive(Clone, Copy)]
pub(crate) struct SkyCtx {
    pub screen_position_y: f32,
    pub screen_height: f32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub world_surface: f64,
}

/// The lantern body tint (`LanternSky.cs:224` + `DrawLantern` `:253`):
/// the `(250,120,60,120)` base × the depth tier, each channel truncated
/// to a BYTE (`(int)(color.R * num3)`), then × `_opacity` in a second XNA
/// `Color * float` byte truncation (`opacity * _opacity`, `:253`). W4-c39
/// exec (research/114 §1b): the earlier form applied the tier to rgb
/// twice plus an extra 120/255 factor — a colour bug; f40's
/// byte-truncation form is canonical.
#[allow(dead_code)] // the c39 witness pins this form (test-only after the fold)
fn lantern_body_tint(tier: f32, opacity: f32) -> [f32; 4] {
    let b = [
        (250.0 * tier) as u8,
        (120.0 * tier) as u8,
        (60.0 * tier) as u8,
        (120.0 * tier) as u8,
    ];
    b.map(|c| ((c as f32 * opacity) as u8) as f32 / 255.0)
}

/// The lantern glow tint (`DrawLantern`, `LanternSky.cs:243`):
/// `Color(255,255,255,0) * _opacity * num3 * (y*0.2+0.8) * 0.4` — the
/// alpha-0 byte multiply lands the amount in rgb with alpha 0; the port's
/// premultiplied-source convention carries it as `[a,a,a,0]` (the
/// tile-flame note, `sprite.wgsl` — AlphaBlend's rgb factor One adds it).
#[allow(dead_code)] // the c39 witness pins this form (test-only after the fold)
fn lantern_glow_tint(opacity: f32, tier: f32, y: f32) -> [f32; 4] {
    // `:247`: `new Color(255, 255, 255, 0) * _opacity * alpha * num * 0.4f`
    // — every `Color * float` truncates each channel to a byte (XNA).
    let num = y * 0.2 + 0.8;
    let mut c = [255u8, 255, 255, 0];
    for s in [opacity, tier, num, 0.4] {
        c = c.map(|v| (v as f32 * s) as u8);
    }
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 0.0]
}

/// `PartySky.Draw`'s depth-band index walk (`PartySky.cs:185-198`): the
/// balloons are sorted near-first (depth ascending). `num` = the first
/// index with `depth < maxDepth`; `num2` = the last index with
/// `depth > minDepth` (the loop breaks at the first `depth <= minDepth`).
/// The draw iterates `num..num2` (the C# `for (k = num; k < num2; k++)`).
/// `None` when no balloon is shallower than `maxDepth` (`num == -1`).
fn balloon_band_indices(balloons: &[Balloon], min_depth: f32, max_depth: f32) -> Option<(i32, i32)> {
    let mut num: i32 = -1;
    let mut num2: i32 = 0;
    for (j, b) in balloons.iter().enumerate() {
        if num == -1 && b.depth < max_depth {
            num = j as i32;
        }
        if b.depth <= min_depth {
            break;
        }
        num2 = j as i32;
    }
    if num == -1 {
        None
    } else {
        Some((num, num2))
    }
}

/// The party balloon tint (`PartySky.cs:211`, `:212-230`, `:242`):
/// `new Color(ColorOfTheSkies.ToVector4()*0.9 + 0.1)` — the `Color(Vector4)`
/// byte round-trip — then `* 0.8f` (a second XNA byte multiply), then the
/// depth tier (`num3 *= 0.9f`) truncated per channel
/// (`(int)((int)color.R * num3)`), then the Draw's `color * Opacity` — three
/// byte truncations, alpha included. This is the `slime_tint` ladder shape
/// (and this module's `lantern_body_tint` convention), NOT a raw-f32 build.
fn party_tint(sky: [f32; 3], depth: f32, opacity: f32) -> [f32; 4] {
    // `Color(Vector4)` clamps each channel and truncates `v * 255`.
    let base = [
        sky[0] * 0.9 + 0.1,
        sky[1] * 0.9 + 0.1,
        sky[2] * 0.9 + 0.1,
        1.0 * 0.9 + 0.1,
    ];
    let b: [u8; 4] = base.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
    // `:211` `* 0.8f` — the XNA `Color * float` byte truncation.
    let b: [u8; 4] = b.map(|c| (c as f32 * 0.8) as u8);
    // `:212-229`: the depth tier, then `num3 *= 0.9f`.
    let tier = if depth > 3.0 {
        0.6
    } else if depth > 2.5 {
        0.7
    } else if depth > 2.0 {
        0.8
    } else if depth > 1.5 {
        0.9
    } else {
        1.0
    } * 0.9;
    // `:230`: `new Color((int)((float)(int)color.R * num3), ...)`.
    let b: [u8; 4] = b.map(|c| (c as f32 * tier) as u8);
    // `:242`: `color * Opacity` — the last byte truncation.
    b.map(|c| ((c as f32 * opacity) as u8) as f32 / 255.0)
}

/// `PartySky.Draw`'s position maths (`PartySky.cs:231-239`) in the bg pass'
/// LOGICAL px: the depth parallax about `vector`, minus `origin`
/// (`Main.screenPosition` after `BackgroundViewMatrix.Translation`), then the
/// 4000-px X wrap (`(position.X + 500f) % 4000f`, negative wrap add, `- 500f`).
fn balloon_logical_pos(position: Vec2, depth: f32, vector: Vec2, origin: Vec2) -> Vec2 {
    let par = Vec2::new(1.0 / depth, 0.9 / depth);
    let mut pos = (position - vector) * par + vector - origin;
    pos.x = (pos.x + 500.0) % 4000.0;
    if pos.x < 0.0 {
        pos.x += 4000.0;
    }
    pos.x -= 500.0;
    pos
}

/// XNA `Rectangle(-1000, -1000, logical.x + 1000, logical.y + 1000)
/// .Contains((int)position.X, (int)position.Y)` (`PartySky.cs:206`, `:240`).
/// `Contains` tests `x < X + Width`, so the right/bottom edges close at the
/// LOGICAL `screenWidth`/`screenHeight`.
fn balloon_in_screen(pos: Vec2, logical: Vec2) -> bool {
    let (px, py) = (pos.x as i32, pos.y as i32);
    !(px < -1000
        || py < -1000
        || px >= -1000 + (logical.x as i32 + 1000)
        || py >= -1000 + (logical.y as i32 + 1000))
}

/// `MoonLordSky.Draw`'s depth-band gate (`MoonLordSky.cs:65`):
/// `if (maxDepth >= 0f && minDepth < 0f)`. Every `DrawToDepth` boundary the
/// sky pass emits is above depth 0, so in practice this is the
/// `DrawRemainingDepth` flush (`[float.MinValue, _lastDepth]`,
/// `SkyManager.cs:70-74`).
fn moon_lord_band_active(min_depth: f32, max_depth: f32) -> bool {
    max_depth >= 0.0 && min_depth < 0.0
}

/// `Color.Black * intensity` (`MoonLordSky.cs:68`): XNA's `Color * float`
/// truncates every channel to a byte (clamped) — rgb stay 0 and
/// `alpha = (int)(255 * intensity)`. `alpha == 0` is `Color.Transparent` and
/// draws nothing.
fn moon_lord_overlay_alpha(intensity: f32) -> u8 {
    (255.0 * intensity.clamp(0.0, 1.0)) as i32 as u8
}

/// `MoonLordSky.Draw` (`MoonLordSky.cs:63-70`): in the band spanning depth 0
/// draw `TextureAssets.BlackTile` over the logical screen with
/// `Color.Black * GetIntensity()` for each active Moon Lord sky — the boss
/// `MoonLord` (`SceneMetrics.MoonLordSkyIntensity`) and the for-player
/// `MonolithMoonLord` (`_fadeOpacity`). The overlay rides the `event_skies`
/// band dispatcher ([`draw_balloons_band`]), which the sky pass calls at
/// every `SkyManager.DrawToDepth` boundary and at the `DrawRemainingDepth`
/// flush (`render/sky.rs`, `render/bg.rs`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_moon_lord_band(
    r: &mut tr_render::SpriteRenderer,
    skies: &EventSkies,
    lookups: &crate::assets::Lookups,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    min_depth: f32,
    max_depth: f32,
) {
    if !moon_lord_band_active(min_depth, max_depth) {
        return;
    }
    let (monolith, boss) = skies.moon_lord_draw_intensities();
    // `SkyManager.DrawDepthRange` (`SkyManager.cs:62-68`) walks `_activeSkies`
    // in activation order (`SceneState.cs:109` boss, `:115` monolith); both
    // draw the same black `BlackTile` quad, so paint each active one.
    let uv = lookups.black_tile.as_ref().map_or_else(
        || r.white_uv(),
        |t| crate::assets::uv_rect(t, lookups.atlas_size, 0, 0, t.width, t.height),
    );
    for intensity in [boss, monolith].into_iter().flatten() {
        let alpha = moon_lord_overlay_alpha(intensity);
        if alpha == 0 {
            continue; // `Color.Transparent` draws nothing
        }
        // `new Rectangle(0, 0, Main.screenWidth, Main.screenHeight)` in the
        // background pass' logical px (`push_screen` lifts by zoom, the
        // `draw_change_overlay` full-screen form).
        crate::render::bg::push_screen(
            r,
            camera,
            zoom,
            screen,
            [0.0, 0.0],
            [screen.x, screen.y],
            uv,
            [0.0, 0.0, 0.0, alpha as f32 / 255.0],
        );
    }
}

/// The event skies' `SkyManager` band dispatcher: `MoonLordSky.Draw`
/// ([`draw_moon_lord_band`], C0023/C0024) plus `PartySky.Draw`
/// (`PartySky.cs:171-245`): the depth-parallax balloons, the sky-colour tint
/// and the 3x3 animated grid, drawn as ONE `DrawToDepth` band
/// `[min_depth, max_depth)`. W4-c39 exec (research/114 §1e follow-up
/// 1): the balloons ride the SAME `SkyManager` depth tracker as the
/// ambience (the f40 `lantern_sky` shape) — the `num`/`num2` index walk
/// (`:185-198`) culls to the band, so the near balloons draw in front of
/// the near trees instead of one flush batch over everything.
///
/// The C# runs under `PlayerInput.SetZoom_Background` + the
/// `BackgroundViewMatrix` (`Main.cs:63703`, `:63736-63737`): `origin` is the
/// logical view top-left (`Main.screenPosition` post-`Translation`), `logical`
/// the logical `screenWidth/Height`, `zoom` the matrix' `ForcedMinimumZoom`
/// (`RenderZoom`), and `screen` the physical framebuffer. The view maths, the
/// cull and the `vector` centre are in LOGICAL px; the final push lifts `pos`
/// and `size` by `zoom` (the `slime_sky::draw_band` shape).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_balloons_band(
    r: &mut tr_render::SpriteRenderer,
    skies: &EventSkies,
    lookups: &crate::assets::Lookups,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    origin: Vec2,
    logical: Vec2,
    game_menu: bool,
    sky_color: [f32; 3],
    surface_px: f32,
    min_depth: f32,
    max_depth: f32,
) {
    // C0023/C0024: `MoonLordSky.Draw` (`MoonLordSky.cs:63-70`) rides this same
    // `SkyManager.DrawDepthRange` band walk (called at every `DrawToDepth`
    // boundary and at the `DrawRemainingDepth` flush): the band spanning depth
    // 0 paints the full-screen black overlay. Runs before the party gate so
    // the Moon Lord fight darkens the background with no party skies active.
    draw_moon_lord_band(r, skies, lookups, camera, zoom, screen, min_depth, max_depth);
    // `:182`: the underground / menu / opacity gate. `Main.screenPosition.Y`
    // is the bg pass' logical view top-left (`origin.y`).
    if !skies.party_draw_visible(origin.y, surface_px, game_menu) {
        return;
    }
    // `:185-198`: the depth-band index walk (the balloons are sorted
    // near-first, depth ascending).
    let Some((num, num2)) = balloon_band_indices(&skies.balloons, min_depth, max_depth) else {
        return;
    };
    let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
    // `:205`: `vector = screenPosition + (screenWidth>>1, screenHeight>>1)`
    // — the LOGICAL screen width/height integer halves.
    let vector = origin
        + Vec2::new((logical.x as i32 >> 1) as f32, (logical.y as i32 >> 1) as f32);
    for k in num..num2 {
        let b = &skies.balloons[k as usize];
        if !b.active {
            continue;
        }
        let Some(rect) = lookups.extra_balloons[b.texture as usize].as_ref() else {
            continue;
        };
        // The depth colour ladder (`:211-230`) + the Draw's `* Opacity`
        // (`:242`): every step an XNA byte multiply (see `party_tint`).
        let color = party_tint(sky_color, b.depth, skies.party_opacity);
        // `:231-239`: the parallax about the view centre + the X wrap, in
        // LOGICAL screen pixels relative to the view top-left.
        let par = Vec2::new(1.0 / b.depth, 0.9 / b.depth);
        let pos = balloon_logical_pos(b.position, b.depth, vector, origin);
        // `:240`: `Rectangle.Contains((int)X, (int)Y)` in logical px.
        if !balloon_in_screen(pos, logical) {
            continue;
        }
        let (col, row) = b.frame_cell();
        let frame_w = rect.width / 3;
        let frame_h = rect.height / 3;
        let uv = [
            (rect.x + col * frame_w) as f32 / aw,
            (rect.y + row * frame_h) as f32 / ah,
            (rect.x + (col + 1) * frame_w) as f32 / aw,
            (rect.y + (row + 1) * frame_h) as f32 / ah,
        ];
        // `scale: vector2.X * 2`, `origin: Vector2.Zero` (top-left anchor). The
        // logical position/size are lifted to framebuffer px by the
        // `BackgroundViewMatrix` zoom (`Main.cs:63703`) at `push_screen`, which
        // cancels its own zoom divide (the `slime_sky::draw_band` shape).
        let scale = par.x * 2.0;
        let size = [
            frame_w as f32 * scale * zoom,
            frame_h as f32 * scale * zoom,
        ];
        crate::render::bg::push_screen(
            r,
            camera,
            zoom,
            screen,
            [pos.x * zoom, pos.y * zoom],
            size,
            uv,
            color,
        );
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> SkyCtx {
        SkyCtx {
            screen_position_y: 1000.0,
            screen_height: 720.0,
            max_tiles_x: 4200,
            max_tiles_y: 1200,
            world_surface: 300.0,
        }
    }

    // W4-c39 exec (research/114 §1b): the lantern depth-ladder and
    // opacity-ramp witnesses DROPPED — f40's `render/lantern_sky.rs`
    // witnesses are the supersets (same asserts, the depth-band rig), and
    // f40's module is the surviving LanternSky at the merge. The lantern
    // STATE fns stay here until that merge folds them; the party half
    // below is c39-UNIQUE and keeps its three witnesses.

    /// W4-c39 exec (research/114 §1b) — the colour-bug fix: the body tint
    /// is the C# `:224` BYTE-truncation ladder × opacity ONCE, not the
    /// earlier tier²·(120/255) rgb apply. Tier 1 at full opacity answers
    /// the raw (250,120,60,120) bytes; tier 0.5 truncates 125/60/30/60.
    #[test]
    fn w4_c39_the_lantern_tint_truncates_the_byte_ladder_once() {
        let full = lantern_body_tint(1.0, 1.0);
        assert_eq!(full, [250.0 / 255.0, 120.0 / 255.0, 60.0 / 255.0, 120.0 / 255.0]);
        let half = lantern_body_tint(0.5, 1.0);
        assert_eq!(half, [125.0 / 255.0, 60.0 / 255.0, 30.0 / 255.0, 60.0 / 255.0]);
        // `:253` `opacity * _opacity` is a second XNA byte truncation:
        // tier 0.5 → 125/60/30/60, then × 0.5 → 62/30/15/30 (125*0.5=62.5
        // truncates to 62, not 125/255*0.5).
        let faded = lantern_body_tint(0.5, 0.5);
        assert_eq!(
            faded,
            [62.0 / 255.0, 30.0 / 255.0, 15.0 / 255.0, 30.0 / 255.0]
        );
        // The glow is the premultiplied-source form: rgb = the XNA
        // byte-ladder amount (`:247`), alpha 0 (the tile-flame convention),
        // NOT white-with-alpha: 255 → 255 → (int)(255*0.8)=204 → 81.
        let glow = lantern_glow_tint(1.0, 1.0, 0.0);
        assert!((glow[0] - 81.0 / 255.0).abs() < 1e-6, "255 -> 204 -> 81 (0.8 * 0.4 byte ladder)");
        assert_eq!(glow[3], 0.0, "alpha 0 — the rgb carries the add");
        assert_eq!(glow[0], glow[1]);
        assert_eq!(glow[1], glow[2]);
    }

    /// a20-s27-4: the party balloon tint is the C# BYTE ladder
    /// (`PartySky.cs:211` base round-trip → `*0.8f` → `:230` tier ·0.9 →
    /// `:242` `* Opacity`), not a raw-f32 product. A white sky at full
    /// opacity: 255 → 204 → 183 bytes.
    #[test]
    fn a20_s27_4_the_party_tint_truncates_the_byte_ladder() {
        // Tier 1 (depth <= 1.5) × 0.9 = 0.9; opacity 1.
        let full = party_tint([1.0, 1.0, 1.0], 0.0, 1.0);
        assert_eq!(full, [183.0 / 255.0; 4]);
        // The byte truncation is visible: the raw f32 ladder answers
        // 0.8·0.9 = 0.72, the byte ladder 183/255 = 0.7176…
        assert!(full[0] < 0.72, "the (int) truncation is not skipped");
        // The deepest tier (0.6·0.9 = 0.54): 204 → 110 bytes.
        let far = party_tint([1.0, 1.0, 1.0], 3.5, 1.0);
        assert_eq!(far, [110.0 / 255.0; 4]);
        // The Draw's `color * Opacity` truncates all four channels once.
        let faded = party_tint([1.0, 1.0, 1.0], 3.5, 0.5);
        assert_eq!(faded, [55.0 / 255.0; 4]);
    }

    /// W4-c39 — `PartySky.ResetBalloon`'s depth ladder (`:115`): slot 0 the
    /// nearest (1.6), the last the farthest (3.35); the rare 1/30 third sheet.
    #[test]
    fn w4_c39_the_balloon_depth_ladder_runs_near_to_far() {
        let mut skies = EventSkies::new(7);
        skies.activate_party(&ctx());
        let n = skies.balloons.len();
        assert_eq!(n, 300);
        assert!((skies.balloons[0].depth - 1.6).abs() < 1e-4);
        assert!((skies.balloons[n - 1].depth - 3.35).abs() < 0.02);
        let mut rare = 0;
        for b in skies.balloons.iter() {
            assert!(b.active);
            assert!(b.texture < 3);
            assert!(b.variant < 3);
            if b.texture == 2 {
                rare += 1;
            }
        }
        // The 1/30 roll over 300 balloons lands a handful of rare sheets.
        assert!(rare > 0, "the 1/30 rare sheet fires");
    }

    /// W4-c39 exec (research/114 §1e) — the depth-band index walk
    /// (`PartySky.cs:185-198`): the near-first balloons split into the
    /// `[minDepth, maxDepth)` strata the `DrawToDepth` boundaries draw.
    #[test]
    fn w4_c39_the_balloon_band_walk_splits_the_depth_strata() {
        let mk = |depth: f32| Balloon {
            active: true,
            position: Vec2::ZERO,
            depth,
            speed: -2.0,
            texture: 0,
            variant: 0,
            frame_counter: 0,
        };
        // Near-first: 1.6, 2.0, 2.5, 3.0, 3.35.
        let bs = vec![mk(1.6), mk(2.0), mk(2.5), mk(3.0), mk(3.35)];
        // The full range: every balloon (num 0, num2 4 → 0..4 draws 0..3,
        // the C# `k < num2` excludes the last index — the deepest balloon
        // at exactly the boundary is the flush's, matching the C# walk).
        let full = balloon_band_indices(&bs, f32::NEG_INFINITY, f32::INFINITY).unwrap();
        assert_eq!(full, (0, 4));
        // A mid band [2.0, 3.0): num = first depth < 3.0 (index 0), then the
        // `depth <= minDepth` break at the 2.0 slot runs BEFORE `num2 = j`
        // (`PartySky.cs:195-200`), so num2 stays at the 1.6 slot's index 0.
        // For this ascending fixture the band draws the empty 0..0 range —
        // the source's own walk; the live balloon array order decides what
        // the range covers.
        let mid = balloon_band_indices(&bs, 2.0, 3.0).unwrap();
        assert_eq!(mid, (0, 0), "the break at depth <= minDepth precedes num2 = j");
        // A band shallower than every balloon (depths start at 1.6): no
        // first index < maxDepth → None.
        assert!(balloon_band_indices(&bs, 0.0, 1.0).is_none());
        // The shallow flush band (-inf, 1.6]: num = first depth < 1.6 →
        // none (1.6 is not < 1.6) → None; the nearest balloon rides the
        // boundary above it.
        assert!(balloon_band_indices(&bs, f32::NEG_INFINITY, 1.6).is_none());
    }

    /// W4-c39 — the balloon frame counter wraps at 42 (`:59`), the source row
    /// is `counter / 14` (3 rows).
    #[test]
    fn w4_c39_the_balloon_frame_wraps_at_forty_two() {
        let mut b = Balloon {
            active: true,
            position: Vec2::new(0.0, 1000.0),
            depth: 2.0,
            speed: -2.0,
            texture: 0,
            variant: 1,
            frame_counter: 41,
        };
        b.frame_counter = (b.frame_counter + 1) % 42;
        assert_eq!(b.frame_counter, 0, "42 wraps to 0");
        assert_eq!(b.frame_cell(), (1, 0));
        b.frame_counter = 27;
        assert_eq!(b.frame_cell(), (1, 1), "27 / 14 = row 1");
        b.frame_counter = 41;
        assert_eq!(b.frame_cell(), (1, 2), "41 / 14 = row 2");
    }

    /// W4-c39 — the party opacity ramp (`SceneState.cs:130-131`): toward 1 with a
    /// town NPC present, toward 0 without, 0.01/tick.
    #[test]
    fn w4_c39_the_party_opacity_ramps_with_the_town() {
        let mut skies = EventSkies::new(3);
        for _ in 0..120 {
            skies.ramp_party_opacity(true);
        }
        assert!((skies.party_opacity - 1.0).abs() < 1e-4);
        for _ in 0..120 {
            skies.ramp_party_opacity(false);
        }
        assert!(skies.party_opacity <= 1e-4);
    }

    /// c0633 — `Main.DoUpdate` sets `PartySky.MultipleSkyWorkaroundFix = true`
    /// every 60 Hz tick (`Main.cs:17116`) before `SkyManager.Update`
    /// (`Main.cs:17414`, `SkyManager.cs:24-46`). At `dayRate == 0` that loop
    /// runs one `PartySky.Update` per tick (`SkyManager.cs:26-31`), so every
    /// banked fixed step of one rendered frame must advance the sky
    /// (`PartySky.cs:127-131`). The old per-frame latch made the second step
    /// return early.
    #[test]
    fn c0633_every_banked_day_rate_zero_step_advances_the_party_sky() {
        let mut skies = EventSkies::new(7);
        skies.activate_party(&ctx());
        // One rendered frame arms the latch once (`world.rs:1198`), then two
        // 60 Hz steps run with dayRate == 0.
        skies.arm_party_workaround();
        for step in 0..2 {
            skies.update_party(0, 0.0, &ctx());
            for (i, b) in skies.balloons.iter().enumerate() {
                assert_eq!(
                    b.frame_counter,
                    (step + 1) as i32,
                    "balloon {i} must advance on banked step {step}"
                );
            }
        }
    }

    /// c0633 — the `PartySky.cs:127-129` early return still holds when
    /// `MultipleSkyWorkaroundFix` is false and `dayRate == 0`.
    #[test]
    fn c0633_an_unarmed_latch_still_skips_at_day_rate_zero() {
        let mut skies = EventSkies::new(7);
        skies.activate_party(&ctx());
        let before: Vec<i32> = skies.balloons.iter().map(|b| b.frame_counter).collect();
        skies.update_party(0, 0.0, &ctx());
        let after: Vec<i32> = skies.balloons.iter().map(|b| b.frame_counter).collect();
        assert_eq!(before, after, "latch false + dayRate 0 returns before the loop");
    }

    /// `PartySky.Draw`'s menu clear (`PartySky.cs:173-181`): an active sky on
    /// a front screen drops `_active`/`_leaving` and every balloon's `Active`
    /// before the `:182` `Main.gameMenu` return.
    #[test]
    fn party_menu_clear_drops_the_sky_and_every_balloon() {
        let mut skies = EventSkies::new(7);
        skies.activate_party(&ctx());
        skies.deactivate_party();
        assert!(skies.party_active && skies.party_leaving);
        assert!(skies.balloons.iter().all(|b| b.active));
        skies.menu_clear();
        assert!(!skies.party_active, "`_active = false` (`:175`)");
        assert!(!skies.party_leaving, "`_leaving = false` (`:176`)");
        assert!(
            skies.balloons.iter().all(|b| !b.active),
            "every balloon off (`:177-180`)"
        );
    }

    /// c5526/c5529 — `PartySky.cs:182`: `Main.gameMenu` is a term of the draw
    /// return gate alongside the underground and opacity checks.
    #[test]
    fn c5526_the_party_gate_returns_false_on_the_menu() {
        let mut skies = EventSkies::new(7);
        skies.ramp_party_opacity(true);
        assert!(skies.party_draw_visible(100.0, 4800.0, false));
        assert!(!skies.party_draw_visible(100.0, 4800.0, true), "Main.gameMenu returns (`:182`)");
        assert!(!skies.party_draw_visible(5000.0, 4800.0, false), "below the surface");
    }

    /// c5527/c5528 — the party draw maths runs in the background pass' LOGICAL
    /// px (`SetZoom_Background`, `Main.cs:63736-63737`): at a 2560x1440
    /// framebuffer with `RenderZoom = 171/128` the logical screen is 1916x1077.
    #[test]
    fn c5527_the_balloon_position_and_cull_use_the_logical_screen() {
        let q = 171.0_f32 / 128.0;
        let scale = 1.0 / q;
        let screen = Vec2::new(2560.0, 1440.0);
        let logical = Vec2::new(
            (screen.x * scale) as i32 as f32,
            (screen.y * scale) as i32 as f32,
        );
        assert_eq!(logical, Vec2::new(1916.0, 1077.0));
        let origin = Vec2::new(0.0, -100.0);
        let vector = origin + Vec2::new((logical.x as i32 >> 1) as f32, (logical.y as i32 >> 1) as f32);
        assert_eq!(vector, Vec2::new(958.0, 438.0));
        // A balloon at the view centre projects to half the logical screen.
        let pos = balloon_logical_pos(vector, 2.0, vector, origin);
        assert!((pos.x - 958.0).abs() < 1e-3 && (pos.y - 538.0).abs() < 1e-3);
        assert!(balloon_in_screen(pos, logical));
        // The cull closes at the LOGICAL edges, not the physical ones.
        assert!(!balloon_in_screen(Vec2::new(1916.0, 0.0), logical));
        assert!(balloon_in_screen(Vec2::new(1915.0, 1076.0), logical));
    }

    /// A05-0019 — `SceneState.cs:111-115`: the monolith cloud-alpha zones
    /// also activate from `perspectivePlayer.*MonolithShader`
    /// (`(!flag4 && ActiveMonolithType == n) || shader`), independent of the
    /// monolith tile, in [vortex, nebula, stardust, solar, moon_lord] order.
    #[test]
    fn a05_0019_monolith_skies_activate_from_worn_monolith_shader() {
        let mut m = tr_core::scene::SceneMetrics::new();
        let mut skies = EventSkies::new(7);
        skies.manage_cloud_skies(&m, [false; 5]);
        assert_eq!(skies.cloud_active, [false; 9], "no zone, no shader → all off");

        // Worn Vortex Monolith shader activates MonolithVortex (index 4) even
        // with ActiveMonolithType == -1; dropping it deactivates the sky.
        skies.manage_cloud_skies(&m, [true, false, false, false, false]);
        assert!(skies.cloud_active[4], "MonolithVortex from vortex_monolith_shader");
        assert_eq!(skies.cloud_fade[4], 0.002, "Activate reset");
        assert!(!skies.cloud_active[5]
            && !skies.cloud_active[6]
            && !skies.cloud_active[7]
            && !skies.cloud_active[8]);
        skies.manage_cloud_skies(&m, [false; 5]);
        assert!(!skies.cloud_active[4], "deactivates once the shader drops");

        // Each flag maps to its own monolith sky (indices 4..=8).
        for i in 0..5 {
            let mut flags = [false; 5];
            flags[i] = true;
            let mut s = EventSkies::new(7);
            s.manage_cloud_skies(&m, flags);
            for (j, &active) in s.cloud_active.iter().enumerate() {
                assert_eq!(active, j == 4 + i, "flag {i} activates only sky {}", 4 + i);
            }
            assert_eq!(s.cloud_fade[4 + i], 0.002);
        }

        // The monolith tile arm (`ActiveMonolithType == n`) still works.
        m.active_monolith_type = 2;
        skies.manage_cloud_skies(&m, [false; 5]);
        assert!(
            skies.cloud_active[6],
            "MonolithStardust from ActiveMonolithType == 2"
        );
    }

    /// A09-0039: `AnActiveSkyConflictsWithAmbience` (`AmbientSky.cs:1362-1369`)
    /// reads `SkyManager.Instance["MonolithMoonLord"].IsActive()` and
    /// `["MoonLord"].IsActive()`; `MoonLordSky.IsActive` (`MoonLordSky.cs:105-112`)
    /// is `_isActive || _fadeOpacity > 0.001`.
    #[test]
    fn a09_0039_ambience_conflict_tracks_moon_lord_and_monolith_moon_lord() {
        let mut skies = EventSkies::new(7);
        assert!(!skies.conflicts_with_ambience(), "no MoonLord sky: no conflict");
        // MonolithMoonLord active (index 8) conflicts.
        skies.cloud_active[8] = true;
        skies.cloud_fade[8] = 0.002;
        assert!(skies.conflicts_with_ambience(), "MonolithMoonLord IsActive conflicts");
        // Its fade tail keeps `IsActive` true while `_fadeOpacity > 0.001`.
        skies.cloud_active[8] = false;
        skies.cloud_fade[8] = 0.002;
        assert!(skies.conflicts_with_ambience(), "fade tail > 0.001 is still active");
        skies.cloud_fade[8] = 0.001;
        assert!(!skies.conflicts_with_ambience(), "fade at 0.001 is inactive (strict >)");
        // The other cloud skies (pillar / monolith pillar) never conflict.
        skies.cloud_active = [true; 9];
        skies.cloud_active[8] = false;
        skies.cloud_fade[8] = 0.0;
        assert!(!skies.conflicts_with_ambience(), "pillar skies do not conflict");
        // The boss MoonLord sky conflicts while ClosestNPCPosition[398] is set.
        let mut m = tr_core::scene::SceneMetrics::new();
        m.closest_npc_position[398] = [100.0, 200.0];
        skies.manage_cloud_skies(&m, [false; 5]);
        assert!(skies.conflicts_with_ambience(), "boss MoonLord active");
        m.closest_npc_position[398] = [0.0, 0.0];
        skies.manage_cloud_skies(&m, [false; 5]);
        assert!(!skies.conflicts_with_ambience(), "boss MoonLord cleared");
    }

    /// A06-0041 — the `SkyManager.ProcessTileColor` snapshot:
    /// `Main.cs:64898` feeds every active sky's `OnTileColor`; the port's
    /// `EventSkies` keeps the nine cloud-alpha skies' active flags/fades and
    /// the boss `MoonLord` flag, and the boss intensity is
    /// `SceneMetrics.MoonLordSkyIntensity` (`SceneMetrics.cs:299-310`).
    #[test]
    fn a06_0041_tile_color_skies_snapshot_mirrors_active_fades() {
        let mut m = tr_core::scene::SceneMetrics::new();
        m.center = [0.0, 0.0];
        let mut skies = EventSkies::new(7);
        let snap = skies.tile_color_skies(&m);
        assert_eq!(snap, tr_core::sky_color::TileColorSkies::default());

        // A monolith pillar sky (index 4 = MonolithVortex) enters with 0.002
        // and its fade grows 0.01 per Update (`SolarSky.cs:40-48`).
        skies.manage_cloud_skies(&m, [true, false, false, false, false]);
        skies.update_cloud_skies();
        let snap = skies.tile_color_skies(&m);
        assert_eq!(snap.pillar_fades[4], 0.012);
        assert_eq!(snap.pillar_fades[0], 0.0, "inactive slots stay zero");
        assert_eq!(snap.moon_lord_monolith, None);
        assert_eq!(snap.moon_lord_boss, None);

        // MonolithMoonLord (index 8) exposes its fade as the for-player intensity.
        skies.manage_cloud_skies(&m, [false, false, false, false, true]);
        skies.update_cloud_skies();
        let snap = skies.tile_color_skies(&m);
        assert_eq!(snap.moon_lord_monolith, Some(0.012));

        // Boss MoonLord: active while ClosestNPCPosition[398] is set; 4500 px
        // from the scan centre → MoonLordSkyIntensity = 1 - (4500-3000)/3000 = 0.5.
        m.closest_npc_position[398] = [4500.0, 0.0];
        skies.manage_cloud_skies(&m, [false; 5]);
        let snap = skies.tile_color_skies(&m);
        assert_eq!(snap.moon_lord_boss, Some(0.5));
        // Beyond 6000 px the intensity clamps to 0; within 3000 px it is 1.
        m.closest_npc_position[398] = [9000.0, 0.0];
        assert_eq!(skies.tile_color_skies(&m).moon_lord_boss, Some(0.0));
        m.closest_npc_position[398] = [100.0, 0.0];
        assert_eq!(skies.tile_color_skies(&m).moon_lord_boss, Some(1.0));

        // Fade tail: deactivated but fade > 0.001 stays in `_activeSkies`.
        m.closest_npc_position[398] = [0.0, 0.0];
        skies.manage_cloud_skies(&m, [false; 5]);
        let snap = skies.tile_color_skies(&m);
        assert_eq!(snap.moon_lord_boss, None);
        assert_eq!(snap.moon_lord_monolith, Some(0.012), "fade tail still active");
        assert!((snap.pillar_fades[4] - 0.002).abs() < 1e-6, "fade tail still active");
    }

    /// C0023 — `MoonLordSky.Draw` (`MoonLordSky.cs:63-70`) paints the black
    /// `BlackTile` quad only in the depth band `maxDepth >= 0f && minDepth < 0f`
    /// with `Color.Black * GetIntensity()`: the boss intensity is
    /// `SceneMetrics.MoonLordSkyIntensity` (`SceneMetrics.cs:299-310`), the
    /// for-player `MonolithMoonLord` intensity is its `_fadeOpacity`.
    #[test]
    fn a5_c0023_moon_lord_overlay_uses_the_depth_zero_band_and_get_intensity() {
        // Band gate `maxDepth >= 0f && minDepth < 0f` (strict on min, inclusive on max).
        assert!(moon_lord_band_active(f32::NEG_INFINITY, 3.0), "DrawRemainingDepth crosses 0");
        assert!(moon_lord_band_active(f32::NEG_INFINITY, f32::INFINITY), "full-range Draw");
        assert!(moon_lord_band_active(-0.5, 0.0), "maxDepth == 0 passes");
        assert!(!moon_lord_band_active(0.0, 3.0), "minDepth == 0 does not");
        assert!(!moon_lord_band_active(-2.0, -0.5), "maxDepth < 0 does not");
        assert!(!moon_lord_band_active(1.0, 3.0), "ordinary sky band does not");

        // `Color.Black * intensity`: `(int)(255 * intensity)` alpha, rgb 0.
        assert_eq!(moon_lord_overlay_alpha(1.0), 255);
        assert_eq!(moon_lord_overlay_alpha(0.5), 127, "255*0.5=127.5 truncates");
        assert_eq!(moon_lord_overlay_alpha(0.0), 0, "Color.Transparent draws nothing");
        assert_eq!(moon_lord_overlay_alpha(0.012), 3, "255*0.012=3.06 truncates");

        let mut m = tr_core::scene::SceneMetrics::new();
        m.center = [0.0, 0.0];
        let mut skies = EventSkies::new(7);
        skies.manage_cloud_skies(&m, [false; 5]);
        assert_eq!(skies.moon_lord_draw_intensities(), (None, None));

        // Boss: 4500 px from the scan centre → 1 - SmoothStep(3000, 6000, 4500) = 0.5.
        m.closest_npc_position[398] = [4500.0, 0.0];
        skies.manage_cloud_skies(&m, [false; 5]);
        let (monolith, boss) = skies.moon_lord_draw_intensities();
        assert_eq!(monolith, None);
        assert_eq!(boss, Some(0.5));
        // Within 3000 px → 1.0; beyond 6000 px → 0.0 (alpha 0 draws nothing).
        m.closest_npc_position[398] = [100.0, 0.0];
        skies.manage_cloud_skies(&m, [false; 5]);
        assert_eq!(skies.moon_lord_draw_intensities().1, Some(1.0));
        m.closest_npc_position[398] = [9000.0, 0.0];
        skies.manage_cloud_skies(&m, [false; 5]);
        assert_eq!(skies.moon_lord_draw_intensities().1, Some(0.0));
        assert_eq!(moon_lord_overlay_alpha(0.0), 0);

        // MonolithMoonLord (`cloud_fade[8]`): `_fadeOpacity` from Activate's 0.002.
        m.closest_npc_position[398] = [0.0, 0.0];
        skies.manage_cloud_skies(&m, [false; 5]);
        assert_eq!(skies.moon_lord_draw_intensities(), (None, None), "boss cleared");
        skies.manage_cloud_skies(&m, [false, false, false, false, true]);
        assert_eq!(skies.moon_lord_draw_intensities().0, Some(0.002), "Activate reset");
        skies.update_cloud_skies();
        let (monolith, boss) = skies.moon_lord_draw_intensities();
        assert_eq!(monolith, Some(0.012));
        assert_eq!(boss, None);
        // Deactivated: the fade tail stays in `_activeSkies` while > 0.001.
        skies.manage_cloud_skies(&m, [false; 5]);
        assert_eq!(skies.moon_lord_draw_intensities().0, Some(0.012));
        skies.cloud_fade[8] = 0.001;
        assert_eq!(skies.moon_lord_draw_intensities().0, None);
    }

    /// C0024 — the `MoonLordSky.Draw` black overlay is wired into the sky draw
    /// path: the event-skies band dispatcher (`draw_balloons_band`, called at
    /// every `SkyManager.DrawToDepth` boundary and at the `DrawRemainingDepth`
    /// flush in `render/sky.rs` / `render/bg.rs`) draws it before the party
    /// gate, over the logical screen, with `BlackTile` and the byte-truncated
    /// `Color.Black * intensity` alpha.
    #[test]
    fn a5_c0024_moon_lord_black_overlay_is_wired_into_the_sky_band_dispatcher() {
        let src = include_str!("event_skies.rs").replace("\r\n", "\n");
        let at = src.find("pub(crate) fn draw_balloons_band(").expect("dispatcher");
        let rest = &src[at..];
        let body = &rest[..rest.find("\n}\n").expect("end of dispatcher")];
        let overlay_call = [
            "draw_moon_lord_",
            "band(r, skies, lookups, camera, zoom, screen, min_depth, max_depth);",
        ]
        .concat();
        let call_at = body.find(&overlay_call).expect("MoonLordSky.Draw band call");
        let gate_at = body.find("skies.party_draw_visible(").expect("party gate");
        assert!(call_at < gate_at, "overlay draws before the party gate early-return");
        // `MoonLordSky.Draw` body: band gate, logical full screen, BlackTile, black alpha.
        let ml_at = src
            .find("pub(crate) fn draw_moon_lord_band(")
            .expect("MoonLordSky.Draw port");
        let rest = &src[ml_at..];
        let ml = &rest[..rest.find("\n}\n").expect("end of draw_moon_lord_band")];
        assert!(ml.contains("moon_lord_band_active(min_depth, max_depth)"));
        assert!(ml.contains("skies.moon_lord_draw_intensities()"));
        assert!(ml.contains("lookups.black_tile"));
        assert!(ml.contains("crate::render::bg::push_screen("));
        assert!(ml.contains("[0.0, 0.0, 0.0, alpha as f32 / 255.0]"));
        assert!(ml.contains("[screen.x, screen.y]"), "full logical screen rect");
        // Band gate mirrors `maxDepth >= 0f && minDepth < 0f` (`MoonLordSky.cs:65`).
        let gate = [
            "fn moon_lord_band_active(min_depth: f32, max_depth: f32) -> bool {\n",
            "    max_depth >= 0.0 && min_depth < 0.0\n",
            "}",
        ]
        .concat();
        assert!(src.contains(&gate), "Draw depth gate verbatim");
    }
}
