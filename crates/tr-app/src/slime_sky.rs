//! The Slime Rain sky — `SlimeSky : CustomSky`
//! (`GameContent/Skies/SlimeSky.cs`), the falling-slime background the
//! `SkyManager` activates/deactivates on `StartSlimeRain`/`StopSlimeRain`
//! (`Main.cs:66609`/`:66649`, the single-player arms; `StartSlimeRain`
//! `66578-66621`, `StopSlimeRain` `66623-66656`) and updates
//! `max(1, dayRate)` times per tick (`SkyManager.cs:24-46`). W4-f39
//! closeout: the g67 census pinned that the sky overlay never touches
//! `Main.rain` — this module is the event's own visual, disjoint from the
//! rain field (`rain.rs`).
//!
//! The C# owns a `new UnifiedRandom()` (`SlimeSky.cs:69`) — the
//! parameterless ctor is clock-seeded (`UnifiedRandom.cs:18-21`); the port
//! seeds it deterministically from the world seed (the c39 `event_skies`
//! deviation: the visual scatter is reproducible, the stream shape is the
//! exact C# one).
//!
//! Activation edges: the C# calls `SkyManager.Activate("Slime")` inside
//! `StartSlimeRain` and `Deactivate` inside `StopSlimeRain`; the port
//! edge-detects `World.slime_rain` at the update seam instead (the five
//! start/stop call sites stay world-only). Same-tick behaviour: the sky
//! generates on the first update after the flag rises and drains
//! (`_isLeaving`) after it falls. The load path (`WorldFile.cs:783-786`'s
//! `StartSlimeRain(announce: false)` when `slimeRainTime > 0`) is covered
//! by the same edge — the `.trwld` v6 block restores the flag.
//!
//! Load-path activation (a17-slm-01-7, landed): the C# calls
//! `Activate("Slime")` — `GenerateSlimes` — at the tail of the load
//! sequence (`WorldFile.cs:783-786` → `Main.cs:66609`), i.e. before the
//! first in-world `DoUpdate` recomputes `Main.screenPosition`, so its
//! scatter uses the pre-load (menu-time) camera. The port mirrors that
//! with the load-path `activate_from_load(ctx)` below, called from the
//! world-install glue in `app/mod.rs` right after
//! `start_slime_rain_announce` returns `true`. `was_up = true` consumes the
//! `World.slime_rain` edge, so the first `update` does not re-generate with
//! the live camera. Residual: the C# menu-time `Main.screenPosition` is not
//! retained in `App::new`, so the install-time camera stands in for it and
//! the restored scatter's Y band (`num`, `SlimeSky.cs:92-93`) can differ by
//! the camera delta. The RNG stream shape and every draw are the same.
//!
//! The draw is a depth-sandwich member (`SkyManager.DrawToDepth`): slimes
//! span depths 1.6..3.35 (+0.5 on the 1/60 rare variant), drawn far-first
//! in index order at the sky pass's per-depth boundaries (the c39
//! `draw_balloons_band` shape, threaded through `draw_sky`/`AmbiencePass`).
//! The C# index walk (`:168-186`) BREAKS on the first slime at/below the
//! band's min — with ascending depths that empties every band whose min
//! is >= 1.6, so the visible slimes draw at the 1.0 front-row close and
//! the flush, and the loop's `j < num2` excludes the LAST (nearest)
//! slime. Both quirks are kept verbatim (the PartySky twin has them too).

use glam::Vec2;
use tr_core::UnifiedRandom;

#[cfg(test)]
#[path = "slime_sky_w4_f39.rs"]
mod slime_sky_w4_f39;

/// One falling sky slime (`SlimeSky.Slime`, `SlimeSky.cs:11-63`).
#[derive(Clone, Debug)]
pub(crate) struct SkySlime {
    pub active: bool,
    pub position: Vec2,
    pub depth: f32,
    pub speed: f32,
    /// The sheet index 0..3 (`Sky_Slime_1..4`); 3 is the rare 1/60 variant,
    /// 2 the 1/30 one.
    pub texture: u32,
    /// `_frame` — the `Frame` setter wraps at 24 (`:55`, MAX_FRAMES 4 ×
    /// FRAME_RATE 6).
    pub frame: i32,
}

impl SkySlime {
    /// `GetSourceRectangle` (`:59-62`): row `_frame / 6` of the 4-row
    /// sheet, full width.
    pub fn frame_row(&self) -> u32 {
        (self.frame / 6) as u32
    }
}

/// The per-tick inputs the sky reads off `Main` (`screenPosition.Y`,
/// `screenHeight`, `maxTilesX/Y`, `worldSurface`).
#[derive(Clone, Copy)]
pub(crate) struct SlimeSkyCtx {
    pub screen_position_y: f32,
    pub screen_height: f32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub world_surface: f64,
}

/// `SlimeSky`'s live state.
pub(crate) struct SlimeSky {
    /// `_isActive` (`:73`).
    active: bool,
    /// `_isLeaving` (`:75`) — `Deactivate` sets it; the update drains.
    leaving: bool,
    slimes: Vec<SkySlime>,
    /// `_slimesRemaining` (`:71`).
    remaining: i32,
    rng: UnifiedRandom,
    /// The previous tick's `Main.slimeRain` — the activation edge detector
    /// (the port's stand-in for the `SkyManager.Activate/Deactivate` calls
    /// inside `StartSlimeRain`/`StopSlimeRain`).
    was_up: bool,
    /// The 60 Hz accumulator (the `Ambience::update` cadence precedent).
    accumulator: f32,
}

impl SlimeSky {
    /// Seed the private stream from the world seed (the C# parameterless
    /// `UnifiedRandom()` is clock-seeded; the port pins it — the c39
    /// `EventSkies::new` deviation).
    pub(crate) fn new(world_seed: u64) -> Self {
        Self {
            active: false,
            leaving: false,
            slimes: Vec::new(),
            remaining: 0,
            rng: UnifiedRandom::new((world_seed ^ 0x5117_5EED) as i32),
            was_up: false,
            accumulator: 0.0,
        }
    }

    /// `SkyManager.Reset` → `SlimeSky.Reset` (`SlimeSky.cs:242-245`): the
    /// world-load/menu-return clear. `_isActive = false` only; the next
    /// activation regenerates. No caller in 1.4.6.2 (dead in C# too:
    /// `SkyManager.Instance` only ever calls `ResetDepthTracker`/`Activate`/
    /// `Deactivate`, never `Reset`), so the port keeps the body 1:1 and the
    /// tests pin it.
    pub(crate) fn reset(&mut self) {
        self.active = false;
        self.leaving = false;
        self.was_up = false;
        self.accumulator = 0.0;
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    /// The load-path `Activate("Slime")` (`SlimeSky.cs:230-235`, reached from
    /// `WorldFile.cs:783-786`'s `StartSlimeRain(announce: false)` while the
    /// `.wld` is still loading): `GenerateSlimes` with the PRE-LOAD context —
    /// the C# reads `Main.screenPosition.Y`/`Main.screenHeight` before the
    /// first in-world `DoUpdate` recomputes them from the camera
    /// (`SlimeSky.cs:92`), so the caller snapshots the (menu-time) view top
    /// around the world install. `was_up = true` consumes the
    /// `World.slime_rain` edge, so the first `update` does not re-generate
    /// with the live camera. Called from the world-install glue in
    /// `app/mod.rs` right after `StartSlimeRain(announce: false)` (a17-slm-01-7).
    /// c2306: the caller invokes it only when `start_slime_rain_announce`
    /// returned `true` — `StartSlimeRain`'s early returns (`Main.cs:66580-66583`,
    /// `:66597-66600`) skip `SkyManager.Instance.Activate("Slime")`, which sits
    /// only in the `netMode == 0` success arm (`:66607-66609`); the
    /// `app/mod.rs` load tail branches on the bool (c0228).
    pub(crate) fn activate_from_load(&mut self, ctx: &SlimeSkyCtx) {
        self.generate(ctx);
        self.active = true;
        self.leaving = false;
        self.was_up = true;
    }

    /// The `World.slime_rain` activation edges (`Main.cs:66609`/`:66649`),
    /// split from the per-frame walk so the world tick can consume them at
    /// the C# `Activate`/`Deactivate` point (A10-0069): `StartSlimeRain` /
    /// `StopSlimeRain` run in `UpdateTime` (`Main.cs:18367`/`:20277`, called
    /// at `:18077`) AFTER `SkyManager.Update` (`:17414`) of the same
    /// `DoUpdate`, so the generated slime field is drawn on THAT frame
    /// (frame 0, no fall tick yet) and its first update is the next frame's.
    /// `StartSlimeRain`'s `Activate("Slime")` (`Main.cs:66609`):
    /// `GenerateSlimes` + `_isActive = true` + `_isLeaving = false`
    /// (`SlimeSky.cs:230-235`); a re-activate while active regenerates
    /// wholesale (unlike LanternSky's fill-missing arm). `StopSlimeRain`'s
    /// `Deactivate("Slime")` (`Main.cs:66649`): `_isLeaving = true`
    /// (`SlimeSky.cs:237-240`) — the slimes drain past the surface line
    /// instead of resetting.
    pub(crate) fn sync_edge(&mut self, slime_rain: bool, ctx: &SlimeSkyCtx) {
        if slime_rain && !self.was_up {
            self.generate(ctx);
            self.active = true;
            self.leaving = false;
        } else if !slime_rain && self.was_up {
            self.leaving = true;
        }
        self.was_up = slime_rain;
    }

    /// The per-frame entry: the `Main.slimeRain` activation edges, then
    /// the fixed-step 60 Hz update ×`max(1, dayRate)` per step
    /// (`SkyManager.Update`, `SkyManager.cs:24-46`).
    pub(crate) fn update(&mut self, dt: f32, slime_rain: bool, day_rate: i32, ctx: &SlimeSkyCtx) {
        self.sync_edge(slime_rain, ctx);
        if !self.active {
            return;
        }
        self.accumulator += dt;
        const STEP: f32 = 1.0 / 60.0;
        while self.accumulator >= STEP {
            self.accumulator -= STEP;
            for _ in 0..day_rate.max(1) {
                self.update_once(ctx);
            }
        }
    }

    /// `GenerateSlimes` (`SlimeSky.cs:87-112`): `maxTilesY / 6` slots
    /// scattered across the world width and the band above the view.
    /// Draw order per slime: `Next(0, maxTilesX)`, `Next(minValue, num)`,
    /// `NextDouble` (speed), `Next(2)` (texture), `Next(60)` (the rare
    /// roll), then the conditional `NextDouble`/`Next(30)` pair.
    fn generate(&mut self, ctx: &SlimeSkyCtx) {
        let count = (ctx.max_tiles_y / 6) as usize;
        self.slimes = vec![
            SkySlime {
                active: false,
                position: Vec2::ZERO,
                depth: 0.0,
                speed: 0.0,
                texture: 0,
                frame: 0,
            };
            count
        ];
        // `num = (int)(screenPosition.Y * 0.7 - screenHeight)` (`:92`),
        // `minValue = (int)(num - worldSurface * 16.0)` (`:93`) — the
        // f64 subtraction truncates AFTER the product.
        let num = (ctx.screen_position_y as f64 * 0.7 - ctx.screen_height as f64) as i32;
        let min_value = (num as f64 - ctx.world_surface * 16.0) as i32;
        let len = self.slimes.len() as f32;
        for i in 0..self.slimes.len() {
            let x = self.rng.next_range(0, ctx.max_tiles_x) * 16;
            let y = self.rng.next_range(min_value, num);
            self.slimes[i].position = Vec2::new(x as f32, y as f32);
            self.slimes[i].speed = 5.0 + 3.0 * self.rng.next_double() as f32;
            self.slimes[i].depth = i as f32 / len * 1.75 + 1.6;
            self.slimes[i].texture = self.rng.next_range(0, 2) as u32;
            if self.rng.next_range(0, 60) == 0 {
                self.slimes[i].texture = 3;
                self.slimes[i].speed = 6.0 + 3.0 * self.rng.next_double() as f32;
                self.slimes[i].depth += 0.5;
            } else if self.rng.next_range(0, 30) == 0 {
                self.slimes[i].texture = 2;
                self.slimes[i].speed = 6.0 + 2.0 * self.rng.next_double() as f32;
            }
            self.slimes[i].active = true;
        }
        self.remaining = self.slimes.len() as i32;
    }

    /// `SlimeSky.Update` (`SlimeSky.cs:114-160`), one `SkyManager`
    /// iteration. The `FocusHelper.PauseSkies` gate (`:116`) folds into
    /// the port's pause-gated ambience phase (the caller never runs while
    /// paused). Each active slime advances its frame and falls; past the
    /// surface line it resets (draw order: `Next(0, maxTilesX)` for X,
    /// `Next(2)`, `NextDouble`, `Next(60)`, then the conditional pair —
    /// the texture draw precedes the speed draw here, unlike generate)
    /// or deactivates while leaving.
    fn update_once(&mut self, ctx: &SlimeSkyCtx) {
        let len = self.slimes.len() as f32;
        for i in 0..self.slimes.len() {
            if !self.slimes[i].active {
                continue;
            }
            self.slimes[i].frame = (self.slimes[i].frame + 1) % 24;
            self.slimes[i].position.y += self.slimes[i].speed;
            if !((self.slimes[i].position.y as f64) > ctx.world_surface * 16.0) {
                continue;
            }
            if !self.leaving {
                self.slimes[i].depth = i as f32 / len * 1.75 + 1.6;
                let x = self.rng.next_range(0, ctx.max_tiles_x) * 16;
                self.slimes[i].position = Vec2::new(x as f32, -100.0);
                self.slimes[i].texture = self.rng.next_range(0, 2) as u32;
                self.slimes[i].speed = 5.0 + 3.0 * self.rng.next_double() as f32;
                if self.rng.next_range(0, 60) == 0 {
                    self.slimes[i].texture = 3;
                    self.slimes[i].speed = 6.0 + 3.0 * self.rng.next_double() as f32;
                    self.slimes[i].depth += 0.5;
                } else if self.rng.next_range(0, 30) == 0 {
                    self.slimes[i].texture = 2;
                    self.slimes[i].speed = 6.0 + 2.0 * self.rng.next_double() as f32;
                }
            } else {
                self.slimes[i].active = false;
                self.remaining -= 1;
            }
        }
        if self.remaining == 0 {
            self.active = false;
        }
    }

    /// `SlimeSky.Draw`'s index walk (`:168-182`): `num` = the first slime
    /// whose depth is below `max_depth`; the walk BREAKS on the first
    /// depth at/below `min_depth` — with the ascending depth ladder that
    /// is index 0 whenever `min_depth >= 1.6`, leaving `num2 = 0` and the
    /// `j < num2` loop empty (the C# quirk, kept — the visible bands are
    /// the ones below the whole ladder). Otherwise `num2` = the last
    /// index and the loop EXCLUDES it. `None` when no slime is below
    /// `max_depth` (`num == -1`, `:183`).
    fn band_indices(&self, min_depth: f32, max_depth: f32) -> Option<(usize, usize)> {
        let mut num: i32 = -1;
        let mut num2 = 0usize;
        for (i, s) in self.slimes.iter().enumerate() {
            if num == -1 && s.depth < max_depth {
                num = i as i32;
            }
            if s.depth <= min_depth {
                break;
            }
            num2 = i;
        }
        (num != -1).then_some((num as usize, num2))
    }

    /// `SlimeSky.Draw` (`SlimeSky.cs:162-228`) over one `DrawDepthRange`
    /// band. `origin` is the unscaled view top-left (`Main.screenPosition`
    /// post-`BackgroundViewMatrix.Translation`, the bg pass' logical world
    /// space); `zoom` is `BackgroundViewMatrix.Zoom` (`ForcedMinimumZoom`);
    /// `screen` is the physical framebuffer. The index walk (`:168-182`) finds
    /// the first slime below `max_depth` and the last above `min_depth`; the
    /// draw loop is `j < num2` — the LAST in-range slime is excluded (the
    /// C# quirk, kept).
    ///
    /// The C# reads `Main.screenPosition.Y > 10000 || Main.gameMenu` (`:164`)
    /// and draws in the background pass' LOGICAL px under the
    /// `BackgroundViewMatrix` (`PlayerInput.SetZoom_Background`,
    /// `PlayerInput.cs:2542-2545`/`:2579-2587`; `Main.cs:63703`, `:63738`).
    /// Both halves of the `:164-167` early return ride here: `origin.y` is
    /// `Main.screenPosition.Y` and `game_menu` is `Main.gameMenu`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_band(
        &self,
        r: &mut tr_render::SpriteRenderer,
        sheets: &[Option<crate::render::BgTex>; 4],
        camera: Vec2,
        zoom: f32,
        screen: Vec2,
        origin: Vec2,
        sky_color: [f32; 3],
        min_depth: f32,
        max_depth: f32,
        game_menu: bool,
    ) {
        if origin.y > 10000.0 || game_menu || max_depth <= min_depth {
            return;
        }
        let Some((num, num2)) = self.band_indices(min_depth, max_depth) else {
            return;
        };
        let (logical, half) = logical_screen(screen, zoom);
        // `vector = screenPosition + (screenWidth >> 1, screenHeight >> 1)`
        // (`:187`) — the LOGICAL screen width/height integer halves.
        let vector = origin + half;
        for j in num..num2 {
            let s = &self.slimes[j];
            if !s.active {
                continue;
            }
            let Some(tex) = sheets[s.texture as usize] else {
                continue;
            };
            let color = slime_tint(sky_color, s.depth);
            let par = Vec2::new(1.0 / s.depth, 0.9 / s.depth);
            let pos = slime_logical_pos(s, vector, origin);
            // `rectangle.Contains((int)position.X, (int)position.Y)`
            // (`:188`, `:222`): the (-1000, -1000, logical + 1000) cull.
            if !slime_in_screen(pos, logical) {
                continue;
            }
            // `GetSourceRectangle`: row `frame / 6` of the 4-row sheet
            // (`FrameHeight = Height / 4`, integer).
            let frame_h = (tex.h / 4.0).floor();
            let dv = tex.uv[3] - tex.uv[1];
            let row = s.frame_row() as f32;
            let uv = [
                tex.uv[0],
                tex.uv[1] + dv * (row * frame_h / tex.h),
                tex.uv[2],
                tex.uv[1] + dv * ((row + 1.0) * frame_h / tex.h),
            ];
            // `scale: vector2.X * 2f` (`:224`), origin Zero (top-left). The
            // logical position/size are lifted to framebuffer px by the
            // `BackgroundViewMatrix` zoom (`Main.cs:63703`) at `push_screen`.
            let scale = par.x * 2.0;
            let size = [
                tex.w * scale * zoom,
                frame_h * scale * zoom,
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
}

/// `PlayerInput.SetZoom_Background` (`PlayerInput.cs:2542-2545`, `:2579-2587`):
/// `Main.screenWidth/Height = (int)(_originalScreenWidth * (1 / RenderZoom))`
/// — the background pass' LOGICAL viewport in `BackgroundViewMatrix` px, and
/// its integer halves (`Main.screenWidth >> 1`, `SlimeSky.cs:187`). `zoom` is
/// that matrix' `ForcedMinimumZoom` (`Main.cs:63703`), `screen` the physical
/// framebuffer.
fn logical_screen(screen: Vec2, zoom: f32) -> (Vec2, Vec2) {
    let inv = 1.0 / zoom;
    let w = (screen.x * inv) as i32;
    let h = (screen.y * inv) as i32;
    (
        Vec2::new(w as f32, h as f32),
        Vec2::new((w >> 1) as f32, (h >> 1) as f32),
    )
}

/// `SlimeSky.Draw`'s position maths (`SlimeSky.cs:213-221`) in logical px:
/// the depth parallax about `vector`, minus `origin` (`Main.screenPosition`),
/// then the 4000-px X wrap (`(position.X + 500f) % 4000f`, negative wrap add,
/// `- 500f`).
fn slime_logical_pos(s: &SkySlime, vector: Vec2, origin: Vec2) -> Vec2 {
    let par = Vec2::new(1.0 / s.depth, 0.9 / s.depth);
    let mut pos = (s.position - vector) * par + vector - origin;
    pos.x = (pos.x + 500.0) % 4000.0;
    if pos.x < 0.0 {
        pos.x += 4000.0;
    }
    pos.x -= 500.0;
    pos
}

/// XNA `Rectangle(-1000, -1000, logical.x + 1000, logical.y + 1000)
/// .Contains((int)position.X, (int)position.Y)` (`SlimeSky.cs:188`, `:222`).
/// `Contains` tests `x < X + Width`, so the right/bottom edges close at
/// `logical.x`/`logical.y`.
fn slime_in_screen(pos: Vec2, logical: Vec2) -> bool {
    let px = pos.x as i32;
    let py = pos.y as i32;
    !(px < -1000
        || py < -1000
        || px >= -1000 + (logical.x as i32 + 1000)
        || py >= -1000 + (logical.y as i32 + 1000))
}

/// The slime draw colour (`SlimeSky.cs:193-212`):
/// `Color(ColorOfTheSkies.ToVector4() * 0.9 + Vector4(0.1)) * 0.8`, then
/// the depth tier (1 / 0.9 / 0.8 / 0.7 / 0.6) × 0.8, every step an XNA
/// byte multiply (`(int)(channel * factor)` truncation).
pub(crate) fn slime_tint(sky: [f32; 3], depth: f32) -> [f32; 4] {
    // `Color(Vector4)` clamps each channel and truncates `v * 255`.
    let base = [
        sky[0] * 0.9 + 0.1,
        sky[1] * 0.9 + 0.1,
        sky[2] * 0.9 + 0.1,
        1.0 * 0.9 + 0.1,
    ];
    let b: [u8; 4] = base.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
    // `* 0.8f` — the XNA `Color.Multiply` byte truncation.
    let b: [u8; 4] = b.map(|c| (c as f32 * 0.8) as u8);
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
    };
    let t = tier * 0.8;
    b.map(|c| ((c as f32 * t) as u8) as f32 / 255.0)
}

#[cfg(test)]
mod slime_sky_draw_tests {
    use super::*;

    /// c2307: `SlimeSky.Draw` runs in the background pass' LOGICAL px
    /// (`PlayerInput.SetZoom_Background`, `PlayerInput.cs:2542-2545`/`:2579-2587`:
    /// `screenWidth = (int)(original / RenderZoom)`) and the
    /// `BackgroundViewMatrix` (`Zoom = ForcedMinimumZoom`, `Main.cs:63703`)
    /// scales the final draw to framebuffer px.
    #[test]
    fn the_logical_screen_and_halves_follow_the_background_zoom() {
        // 4K / ForcedMinimumZoom 2: logical 1920x1080, halves 960x540 — not
        // the physical 3840x2160 / 1920x1080.
        assert_eq!(
            logical_screen(Vec2::new(3840.0, 2160.0), 2.0),
            (Vec2::new(1920.0, 1080.0), Vec2::new(960.0, 540.0))
        );
        // Zoom 1 leaves the screen as-is.
        assert_eq!(
            logical_screen(Vec2::new(1920.0, 1080.0), 1.0),
            (Vec2::new(1920.0, 1080.0), Vec2::new(960.0, 540.0))
        );
        // 2560x1440 snaps `ForcedMinimumZoom` to 171/128 (`SpriteViewMatrix.cs:149`):
        // `(int)(2560 * (128/171)) = 1916`, half 958 (`>> 1`).
        let q = 171.0f32 / 128.0;
        assert_eq!(
            logical_screen(Vec2::new(2560.0, 1440.0), q),
            (Vec2::new(1916.0, 1077.0), Vec2::new(958.0, 538.0))
        );
    }

    fn slime(position: Vec2, depth: f32) -> SkySlime {
        SkySlime {
            active: true,
            position,
            depth,
            speed: 5.0,
            texture: 0,
            frame: 0,
        }
    }

    /// c2307: the draw position stays in logical px (wrap/Contains) and the
    /// final `push_screen` rect is `pos * zoom` / `size * zoom` (the
    /// `BackgroundViewMatrix` scale, `Main.cs:63703`).
    #[test]
    fn the_slime_draw_position_and_cull_use_logical_px_then_scale_by_zoom() {
        let zoom = 2.0f32;
        let screen = Vec2::new(3840.0, 2160.0);
        let origin = Vec2::ZERO;
        let (logical, half) = logical_screen(screen, zoom);
        let vector = origin + half; // (960, 540)
        // depth 2 → par (0.5, 0.45). Position chosen so the logical pos is
        // (2000, 0): `(s.x - 960) * 0.5 + 960 = 2000` → s.x = 3040;
        // `(s.y - 540) * 0.45 + 540 = 0` → s.y = -660.
        let s = slime(Vec2::new(3040.0, -660.0), 2.0);
        let pos = slime_logical_pos(&s, vector, origin);
        assert!((pos.x - 2000.0).abs() < 1e-3, "logical x {}", pos.x);
        assert!(pos.y.abs() < 1e-3, "logical y {}", pos.y);
        // XNA Rectangle.Contains: logical x 2000 is past logical 1920 →
        // culled (it would pass against the physical 3840).
        assert!(!slime_in_screen(pos, logical));
        // The final framebuffer rect is logical * zoom (C# matrix).
        assert_eq!([pos.x * zoom, pos.y * zoom], [4000.0, 0.0]);
        // A logical x of 1500 is inside the 1920 logical width; its device
        // anchor is 3000.
        let inside = slime(Vec2::new(2040.0, -660.0), 2.0);
        let pos_in = slime_logical_pos(&inside, vector, origin);
        assert!((pos_in.x - 1500.0).abs() < 1e-3, "logical x {}", pos_in.x);
        assert!(slime_in_screen(pos_in, logical));
        assert_eq!(pos_in.x * zoom, 3000.0);
    }
}
