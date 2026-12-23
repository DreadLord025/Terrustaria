//! W4-f40 — the lantern night's background lantern field (`LanternSky :
//! CustomSky`, `GameContent/Skies/LanternSky.cs`). The `SkyManager`'s
//! "Lantern" sky (`ScreenEffectInitializer.cs:74`) activates on the
//! lanterns-up edge (`LanternNight.UpdateTime`, `LanternNight.cs:137-144`)
//! and deactivates on the down-edge; the port drives the same edges off
//! `world_events::update_time_lanterns`' `Option<bool>` return.
//!
//! C# sources read WHOLE (the golden rule):
//! - the `Lantern` struct (`:13-59`): variant/time-until-float/position/
//!   depth/rotation/speed/active + `FloatAdjustedSpeed` (`:53`) and the
//!   3-variant source rect (`:55-58`, `FrameWidth = texture.Width / 3`).
//! - `GenerateLanterns` (`:83-101`): the `maxTilesY / 4` array, the
//!   `screenPosition.Y * 0.7 - screenHeight` band and the
//!   `Next(0, maxTilesX) * 16` / `Next(minValue, num)` position draws.
//! - `ResetLantern` (`:103-111`): the depth ladder `(1 - i/len) * 4.4 +
//!   1.6`, the `-1.5 - 2.5 * NextDouble()` speed, the `Next(3)` variant and
//!   the `(2000 + Next(1200)) * 2` float timer.
//! - `Update` (`:113-152`): the `±0.01` opacity walk toward `LanternsUp`,
//!   the per-lantern sine bob + float + wind drift + rotation, the
//!   `TimeUntilFloat` decay and the `Position.Y < 300` reset/leave.
//! - `Draw` (`:154-241`) + `DrawLantern` (`:243-254`): the depth-band cull,
//!   the `(250, 120, 60, 120)` tint with the depth ladder, the
//!   `(1/Depth, 0.9/Depth) * 1.2` parallax about the view centre, the
//!   4000-px X wrap, the 1000-px cull rect and the 3-copy glow + body.
//!
//! RNG contract: the sky owns a PRIVATE `UnifiedRandom` (`_random`,
//! `LanternSky.cs:71`, `new UnifiedRandom()` = the time-seeded ctor). It is
//! NOT `Main.rand` and draws on no named port stream — the port mirrors it
//! as a dedicated `UnifiedRandom` seeded once (the `Ambience` scheduler's
//! own-stream precedent, but fully private here). The draw ORDER is the
//! C#'s: per lantern X then Y (`GenerateLanterns`), then speed/variant/
//! float-timer (`ResetLantern`); a reset draws speed/variant/timer then the
//! new X (`Update`'s `:141-142`). The seed is the WORLD seed xored with
//! `0x1A2B_3C4D` (c39's `event_skies.rs` form, grafted per research/114
//! §1b's KEEP verdict — per-world variety, still deterministic; the C#'s
//! time seed is unobservable in a deterministic port, recorded).
//!
//! LANTERN-FAMILY declaration (W4-f40 RETIRE, research/105 §9.4 — the
//! unified merger order over 105 §8 + c39 research/114 §7/§11):
//! 1. d17's projectile machine (851/855 rows + `ai_dove` family + c39's
//!    entity-light graft) — the spawn seam goes live;
//! 2. f40's use-side keep-one (§9.1: the grafted d17-form doves arm + the
//!    generic tail's `release_spawn` override + both witness sets);
//! 3. c39's gates + triggers (the weather `LanternGates` line, ONE wind
//!    flag name, ONE trigger call-site set on f40's id-helper, the five
//!    moon-boss arms + the v18 9-way 106-byte union tail);
//! 4. THIS module wholesale (the seed graft included) — c39's
//!    `event_skies.rs` lantern half DROPS, `Extra_134` dedupes, the
//!    PartySky reset extends f40's clear seam;
//! 5. f41's shop `case 13` superset (§9.2: the 4702 row + the 11 gift
//!    rows; f40's `LanternNight` variant renames to `LanternsUp`);
//! 6. f45's persistence last (the `.wld` quad sites + the c43≡f45
//!    identity keep-ONE; f40's clear-then-restore order is the contract).
//!
//! Deliberate folds (ANALYSIS "The lantern-night sky (W4-f40)"):
//! - `FocusHelper.PauseSkies` (`:115`) — the port's update rides the same
//!   step-gated ambience phase, so the pause is the phase gate itself.
//! - the `gameMenu` draw-clear (`:156-164`) — the port's sky pass only runs
//!   in-world; the front branch of `app/frame/draw.rs` calls
//!   [`LanternSky::menu_clear`] instead.
//! - `SpriteEffects.None` / the centred origin — `push_screen_rot` rotates
//!   about the centre, the C#'s `origin = sourceRect.Size() / 2`.
//!
//! `_activeSkies` lifecycle (c2132): in C# the single `LanternSky` instance
//! (created once at `ScreenEffectInitializer.cs:74`) enters the manager's
//! `_activeSkies` on the first `Activate` (`SkyManager.cs:86-90`) and
//! `Update` has NO `_active` gate — it runs every `SkyManager.Update` tick
//! and re-arms `_active = true` at the tail (`LanternSky.cs:151`);
//! `SkyManager.Update` only drops a sky whose `IsActive()` is false AFTER
//! `Update` (`SkyManager.cs:33-44`), so after the first Activate the sky
//! never leaves the list. The next `Activate` therefore takes
//! `if (_active) GenerateLanterns(onlyMissing: true)` (`:258-262`) and does
//! NOT reallocate `_lanterns` (`:85-87`). The port keeps the same
//! `listed`/`active` split inside this module (see [`LanternSky::listed`]):
//! an unactivated sky is not ticked, while a sky already in the list keeps
//! ticking (and re-arms `active`) after the menu clear, and its next
//! `activate` fills only the missing lanterns into the SAME vec.
//!
//! Process-lifetime instance (c20072/c20073/c20074/c20075/c20077): the C#
//! object is created once at `ScreenEffectInitializer.cs:74` and `LoadWorld`
//! never calls `SkyManager.Reset` on it, so the first lantern night's
//! `_lanterns`, `_random` stream and `_opacity` survive world changes. The
//! single `LanternSky` rides `App::swap_world`'s rebuild (carried with
//! `mem::replace`, like `tile_anim`), so world loads reuse the same instance
//! instead of reconstructing it.

use glam::Vec2;
use tr_core::UnifiedRandom;
use tr_render::SpriteRenderer;

use crate::assets::Lookups;
use crate::render::bg::push_screen_rot;
use crate::render::special_tiles::xna_scale_color;

/// One background lantern (`LanternSky.Lantern`, `LanternSky.cs:13-59`).
#[derive(Clone, Copy, Debug)]
struct Lantern {
    /// `Variant` — the 3-across source column (`:17`).
    variant: i32,
    /// `TimeUntilFloat` / `TimeUntilFloatMax` (`:19-21`).
    time_until_float: i32,
    time_until_float_max: i32,
    /// `Position` in world pixels (`:25`).
    position: Vec2,
    /// `Depth` — the parallax stratum (`:27`).
    depth: f32,
    /// `Rotation` (`:29`).
    rotation: f32,
    /// `Speed` (`:35`).
    speed: f32,
    /// `Active` (`:37`).
    active: bool,
}

impl Lantern {
    /// `FloatAdjustedSpeed` (`LanternSky.cs:53`).
    fn float_adjusted_speed(&self) -> f32 {
        self.speed * (self.time_until_float as f32 / self.time_until_float_max as f32)
    }
}

/// `LanternSky : CustomSky` (`LanternSky.cs:11-282`).
pub(crate) struct LanternSky {
    /// `_active` (`:61`) — set true by `Update` (`:151`) and the fresh
    /// `Activate` arm (`:266`), cleared by the menu clear (`:158`) and
    /// `Reset` (`:283`).
    active: bool,
    /// `SkyManager._activeSkies` membership (`SkyManager.cs:13,86-90`): the
    /// sky joins the list on its first `Activate` and stays there (its
    /// `Update` always re-arms `_active = true`, `LanternSky.cs:151`), so
    /// the manager ticks it even after the menu clear. Cleared only by
    /// [`LanternSky::reset`] (`SkyManager.Reset` clears the list).
    listed: bool,
    /// `_leaving` (`:63`) — the deactivate latch: lanterns that rise past
    /// 300 fade out instead of resetting.
    leaving: bool,
    /// `_opacity` (`:65`) — the 0..1 fade toward `LanternsUp`.
    opacity: f32,
    /// `_lanterns` (`:69`) — the `maxTilesY / 4` array.
    lanterns: Vec<Lantern>,
    /// `_random` (`:71`) — the sky's PRIVATE stream (module docs).
    random: UnifiedRandom,
    /// `_lanternsDrawing` (`:73`) — the live count (the leaving decrement).
    lanterns_drawing: i32,
}

impl LanternSky {
    /// The sky's private stream seeds from the world seed (c39 research/114
    /// §1b's preferred form: `world_seed ^ 0x1A2B_3C4D`, the
    /// `event_skies.rs:105` graft). The C#'s `new UnifiedRandom()` is
    /// time-seeded; the port pins it per world — deterministic, with
    /// per-world scatter variety (module docs).
    pub(crate) fn new(world_seed: u64) -> Self {
        Self {
            active: false,
            listed: false,
            leaving: false,
            opacity: 0.0,
            lanterns: Vec::new(),
            random: UnifiedRandom::new((world_seed ^ 0x1A2B_3C4D) as i32),
            lanterns_drawing: 0,
        }
    }

    /// `Activate` (`LanternSky.cs:256-269`): a re-activate while active
    /// fills only the missing lanterns; a fresh activate regenerates all.
    pub(crate) fn activate(&mut self, max_tiles_x: i32, max_tiles_y: i32, screen_y: f32, screen_h: f32, world_surface: f64) {
        if self.active {
            self.leaving = false;
            self.generate_lanterns(true, max_tiles_x, max_tiles_y, screen_y, screen_h, world_surface);
        } else {
            self.generate_lanterns(false, max_tiles_x, max_tiles_y, screen_y, screen_h, world_surface);
            self.active = true;
            self.leaving = false;
        }
        // `SkyManager.OnActivate` (`SkyManager.cs:86-90`): the sky enters
        // `_activeSkies` (and stays there — see `listed`).
        self.listed = true;
    }

    /// `Deactivate` (`LanternSky.cs:271-274`): the leaving latch.
    pub(crate) fn deactivate(&mut self) {
        self.leaving = true;
    }

    /// `Reset` (`LanternSky.cs:281-284`) + `SkyManager.Reset`
    /// (`SkyManager.cs:15-22`): `_active = false` and the sky leaves
    /// `_activeSkies`.
    pub(crate) fn reset(&mut self) {
        self.active = false;
        self.listed = false;
    }

    /// `Draw`'s menu clear (`LanternSky.cs:156-164`): on a front screen the
    /// sky drops its latch and every lantern before the draw gate returns
    /// (`:165`'s `Main.gameMenu`). Called from the front branch of
    /// `app/frame/draw.rs` (once, before the sky pass) — with the state cleared
    /// the band's `l.active` walk draws nothing, so the `:165` return needs no
    /// extra `draw` argument (a17-lan-01-3).
    pub(crate) fn menu_clear(&mut self) {
        if self.active {
            self.active = false;
            self.leaving = false;
            for l in &mut self.lanterns {
                l.active = false;
            }
        }
    }

    /// `GenerateLanterns` (`LanternSky.cs:83-101`).
    fn generate_lanterns(&mut self, only_missing: bool, max_tiles_x: i32, max_tiles_y: i32, screen_y: f32, screen_h: f32, world_surface: f64) {
        if !only_missing {
            self.lanterns = vec![
                Lantern {
                    variant: 0,
                    time_until_float: 0,
                    time_until_float_max: 1,
                    position: Vec2::ZERO,
                    depth: 0.0,
                    rotation: 0.0,
                    speed: 0.0,
                    active: false,
                };
                (max_tiles_y / 4).max(0) as usize
            ];
        }
        let len = self.lanterns.len();
        for i in 0..len {
            if !only_missing || !self.lanterns[i].active {
                // `:93-94`: the band's two truncating casts.
                let num = (screen_y as f64 * 0.7 - screen_h as f64) as i32;
                let min_value = (num as f64 - world_surface * 16.0) as i32;
                // `:95`: X then Y, the C#'s draw order.
                let x = self.random.next_range(0, max_tiles_x) * 16;
                let y = self.random.next_range(min_value, num);
                self.lanterns[i].position = Vec2::new(x as f32, y as f32);
                self.reset_lantern(i, len);
                self.lanterns[i].active = true;
            }
        }
        self.lanterns_drawing = len as i32;
    }

    /// `ResetLantern` (`LanternSky.cs:103-111`): the depth ladder + the
    /// speed/variant/float-timer draws (the C#'s order).
    fn reset_lantern(&mut self, i: usize, len: usize) {
        let l = &mut self.lanterns[i];
        l.depth = (1.0 - i as f32 / len as f32) * 4.4 + 1.6;
        l.speed = -1.5 - 2.5 * self.random.next_double() as f32;
        l.variant = self.random.next_max(3);
        l.time_until_float = ((2000 + self.random.next_max(1200)) as f32 * 2.0) as i32;
        l.time_until_float_max = l.time_until_float;
    }

    /// `Update` (`LanternSky.cs:113-152`), one `SkyManager.Update` iteration
    /// (`max(1, dayRate)` per tick — the caller loops). `lanterns_up` is
    /// `LanternNight.LanternsUp`, `wind` is `Main.windSpeedCurrent`.
    pub(crate) fn update(&mut self, lanterns_up: bool, wind: f32, max_tiles_x: i32, world_surface: f64) {
        // `SkyManager.Update` walks `_activeSkies` only (`SkyManager.cs:33-44`):
        // an unactivated sky is never in the list and not ticked, so the FIRST
        // `Activate` sees `_active == false` (`LanternSky.cs:258`) and allocates
        // the array (`:87`) (a17-lan-01-1). Once listed, `Update` has NO
        // `_active` gate (`LanternSky.cs:113-152`) and its `:151` tail always
        // re-arms `_active = true`, so the sky never leaves `_activeSkies`
        // (c2132: the manager removes only when `IsActive()` is false AFTER
        // `Update`, `SkyManager.cs:39-41`).
        if !self.listed {
            return;
        }
        // `:119`: the opacity walks ±0.01 toward the lanterns-up direction.
        let dir = if lanterns_up { 1.0 } else { -1.0 };
        self.opacity = (self.opacity + dir * 0.01).clamp(0.0, 1.0);
        let len = self.lanterns.len();
        for i in 0..len {
            if !self.lanterns[i].active {
                continue;
            }
            // `:126-130`: the wind stand-in (0 → 0.1).
            let mut num = wind;
            if num == 0.0 {
                num = 0.1;
            }
            // `:131-135`: the sine bob, the float, the wind drift, rotation.
            // `:131`: `(float)Math.Sin(Position.X / 120f) * 0.5f` — f32
            // division, double sin, narrowing cast (c20079).
            let num2 = ((self.lanterns[i].position.x / 120.0) as f64).sin() as f32 * 0.5;
            self.lanterns[i].position.y += num2 * 0.5;
            self.lanterns[i].position.y += self.lanterns[i].float_adjusted_speed() * 0.5;
            self.lanterns[i].position.x += (0.1 + num)
                * (3.0 - self.lanterns[i].speed)
                * 0.5
                * (i as f32 / len as f32 + 1.5)
                / 2.5;
            self.lanterns[i].rotation = num2 * if num >= 0.0 { 1.0 } else { -1.0 } * 0.5;
            // `:136`: the float timer decays to 0.
            self.lanterns[i].time_until_float = (self.lanterns[i].time_until_float - 1).max(0);
            // `:137-149`: past the 300-px ceiling, reset (or leave).
            if self.lanterns[i].position.y < 300.0 {
                if !self.leaving {
                    self.reset_lantern(i, len);
                    let x = self.random.next_range(0, max_tiles_x) * 16;
                    self.lanterns[i].position =
                        Vec2::new(x as f32, world_surface as f32 * 16.0 + 1600.0);
                } else {
                    self.lanterns[i].active = false;
                    self.lanterns_drawing -= 1;
                }
            }
        }
        // `:151`: the sky stays active while it updates.
        self.active = true;
    }

    /// `Draw` (`LanternSky.cs:154-241`) + `DrawLantern` (`:243-254`), one
    /// `DrawToDepth` band. `global_time` is `Main.GlobalTimeWrappedHourly`.
    pub(crate) fn draw(
        &self,
        r: &mut SpriteRenderer,
        lookups: &Lookups,
        camera: Vec2,
        zoom: f32,
        screen: Vec2,
        origin: Vec2,
        logical: Vec2,
        world_surface: f64,
        global_time: f32,
        min_depth: f32,
        max_depth: f32,
    ) {
        // `:165`: the underground / opacity gate (the menu gate is the
        // phase's own — module docs). The background pass runs under
        // `PlayerInput.SetZoom_Background` + the `BackgroundViewMatrix` zoom
        // (`Main.cs:63703`, `:63736`): `origin` is the LOGICAL view top-left
        // (`Main.screenPosition` post-Translation) and `logical` the logical
        // `screenWidth/Height` (`(int)(screen / zoom)`) (c20080).
        let logical_w = logical.x as i32;
        let logical_h = logical.y as i32;
        let screen_position = origin;
        if screen_position.y as f64 > world_surface * 16.0 || self.opacity <= 0.0 {
            return;
        }
        let Some(sheet) = lookups.lantern_sky else {
            return;
        };
        // `:169-187`: the depth-band index walk. `num` = the first lantern
        // with `depth < maxDepth`; `num2` = the last with `depth > minDepth`.
        let mut num: i32 = -1;
        let mut num2: i32 = 0;
        for (j, l) in self.lanterns.iter().enumerate() {
            if num == -1 && l.depth < max_depth {
                num = j as i32;
            }
            if l.depth <= min_depth {
                break;
            }
            num2 = j as i32;
        }
        if num == -1 {
            return;
        }
        // `:188-189`: the view centre + the 1000-px cull rect, in LOGICAL px
        // (`screenPosition + (screenWidth>>1, screenHeight>>1)`).
        let vector = screen_position + Vec2::new((logical_w >> 1) as f32, (logical_h >> 1) as f32);
        let frame_w = sheet.width / 3;
        let frame_h = sheet.height;
        // `:244-245`: the hourly bob phase (the glow's vertical wobble):
        // `((GlobalTimeWrappedHourly % 6f / 6f) * ((float)PI * 2f))
        // .ToRotationVector2().Y` = `(float)Math.Sin(f32 angle)` (c20079).
        let y = (((global_time % 6.0) / 6.0 * std::f32::consts::TAU) as f64).sin() as f32;
        for k in num..num2 {
            let l = &self.lanterns[k as usize];
            if !l.active {
                continue;
            }
            // `:194-224`: the (250, 120, 60, 120) tint × the depth ladder.
            let num3 = if l.depth > 5.0 {
                0.3
            } else if l.depth > 4.5 {
                0.4
            } else if l.depth > 4.0 {
                0.5
            } else if l.depth > 3.5 {
                0.6
            } else if l.depth > 3.0 {
                0.7
            } else if l.depth > 2.5 {
                0.8
            } else if l.depth > 2.0 {
                0.9
            } else {
                1.0
            };
            // `:224`: `new Color((int)(250f * num3), ...)` — the depth tier's
            // RAW bytes (the truncation happens here, once); the fade below
            // multiplies these bytes, not an f32 product.
            let body = [
                (250.0 * num3) as u8,
                (120.0 * num3) as u8,
                (60.0 * num3) as u8,
                (120.0 * num3) as u8,
            ];
            // `:225-233`: the parallax about the view centre + the X wrap.
            // `position = (Position - vector) * vector2 + vector -
            // screenPosition` — screen pixels relative to the view top-left.
            let depth_scale = Vec2::new(1.0 / l.depth, 0.9 / l.depth) * 1.2;
            let mut position = (l.position - vector) * depth_scale + vector - screen_position;
            position.x = (position.x + 500.0) % 4000.0;
            if position.x < 0.0 {
                position.x += 4000.0;
            }
            position.x -= 500.0;
            // `:234`: `Rectangle(-1000, -1000, screenW + 1000, screenH + 1000)`
            // has Right/Bottom == `screenW`/`screenH`, and `Contains` takes the
            // FLOAT position through `(int)` truncation first (J5-14). The port
            // must not draw the extra 1000 px past the edge.
            let px = position.x as i32;
            let py = position.y as i32;
            if px < -1000 || py < -1000 || px >= logical_w || py >= logical_h {
                continue;
            }
            // The source rect: variant column `FrameWidth * Variant`.
            let sx = sheet.x + frame_w * l.variant as u32;
            let uv = [
                sx as f32 / lookups.atlas_size.0 as f32,
                sheet.y as f32 / lookups.atlas_size.1 as f32,
                (sx + frame_w) as f32 / lookups.atlas_size.0 as f32,
                (sheet.y + frame_h) as f32 / lookups.atlas_size.1 as f32,
            ];
            let scale = depth_scale.x * 2.0;
            let size = [frame_w as f32 * scale * zoom, frame_h as f32 * scale * zoom];
            // `DrawLantern` (`:242-251`): the 3 glow copies then the body.
            // The glow is `Color(255,255,255,0) * opacity * num3 * (y*0.2+
            // 0.8) * 0.4` — alpha 0 ADDS the rgb (the premultiplied-source
            // convention, `sprite.wgsl`'s tile-flame note). Each
            // `Color * float` truncates every channel to a byte before the
            // next multiply, so the product is NOT fused (`xna_scale_color`
            // per step, the C# order).
            let mut glow_c = xna_scale_color([255, 255, 255, 0], self.opacity);
            glow_c = xna_scale_color(glow_c, num3);
            glow_c = xna_scale_color(glow_c, y * 0.2 + 0.8);
            glow_c = xna_scale_color(glow_c, 0.4);
            let glow = [
                glow_c[0] as f32 / 255.0,
                glow_c[1] as f32 / 255.0,
                glow_c[2] as f32 / 255.0,
                0.0,
            ];
            for n in 0..3 {
                let frac = n as f32 / 3.0;
                let ang = std::f32::consts::TAU * frac + l.rotation;
                // `:250`: `new Vector2(0f, 2f).RotatedBy(ang)` — double
                // `Math.Cos/Sin` narrowed to f32 (c20079): `(-2*sin, 2*cos)`.
                let sin_a = (ang as f64).sin() as f32;
                let cos_a = (ang as f64).cos() as f32;
                let off = Vec2::new(-2.0 * sin_a, 2.0 * cos_a) * y;
                // Logical position lifted to device px by the background
                // matrix zoom (`Main.cs:63703`), the `push_screen_rot` divide
                // cancels it back (the `draw_balloons_band` shape).
                let draw_pos = position + off;
                push_screen_rot(
                    r,
                    camera,
                    zoom,
                    screen,
                    [draw_pos.x * zoom, draw_pos.y * zoom],
                    size,
                    uv,
                    glow,
                    l.rotation,
                );
            }
            // The body: `opacity * this._opacity` (`:253`) — the `opacity`
            // argument is the depth-tier Color (bytes), and XNA's
            // `Color * float` truncates every channel to a byte before the
            // write (`xna_scale_color`, the same second truncation step the
            // glow chain above uses). The raw f32 product would round in the
            // WGSL instead (a17-lan-01-4).
            let body_c = xna_scale_color(body, self.opacity);
            let body_tint = [
                body_c[0] as f32 / 255.0,
                body_c[1] as f32 / 255.0,
                body_c[2] as f32 / 255.0,
                body_c[3] as f32 / 255.0,
            ];
            push_screen_rot(r, camera, zoom, screen, [position.x * zoom, position.y * zoom], size, uv, body_tint, l.rotation);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W4-f40 — `GenerateLanterns` (`LanternSky.cs:83-101`): the array is
    /// `maxTilesY / 4`, every lantern activates, and the depth ladder runs
    /// `(1 - i/len) * 4.4 + 1.6` (6.0 at i=0 down toward 1.6). The private
    /// stream is deterministic (the pinned seed).
    #[test]
    fn w4_f40_generate_lanterns_fills_the_depth_ladder() {
        let mut sky = LanternSky::new(0);
        sky.activate(800, 1200, 5000.0, 720.0, 400.0);
        assert_eq!(sky.lanterns.len(), 300, "maxTilesY / 4 = 1200 / 4");
        assert_eq!(sky.lanterns_drawing, 300);
        assert!(sky.active);
        assert!(sky.lanterns.iter().all(|l| l.active));
        // The depth ladder's endpoints (`:105`).
        assert!((sky.lanterns[0].depth - 6.0).abs() < 1e-4, "i=0 → 6.0");
        let last = sky.lanterns[299].depth;
        assert!((last - ((1.0 - 299.0 / 300.0) * 4.4 + 1.6)).abs() < 1e-4);
        // The float timer is `(2000 + Next(1200)) * 2` ∈ [4000, 6398].
        for l in &sky.lanterns {
            assert!((4000..=6398).contains(&l.time_until_float), "{}", l.time_until_float);
            assert_eq!(l.time_until_float, l.time_until_float_max);
            assert!((0..3).contains(&l.variant));
            // The speed is `-1.5 - 2.5 * NextDouble()` ∈ [-4.0, -1.5).
            assert!(l.speed >= -4.0 && l.speed < -1.5, "{}", l.speed);
        }
        // Determinism: a second sky with the same seed regenerates identically.
        let mut twin = LanternSky::new(0);
        twin.activate(800, 1200, 5000.0, 720.0, 400.0);
        for (a, b) in sky.lanterns.iter().zip(twin.lanterns.iter()) {
            assert_eq!(a.position, b.position);
            assert_eq!(a.depth, b.depth);
            assert_eq!(a.speed, b.speed);
            assert_eq!(a.variant, b.variant);
        }
    }

    /// W4-f40 — `Update` (`LanternSky.cs:113-152`): the opacity walks +0.01
    /// toward lanterns-up and −0.01 toward down, clamped 0..1; the float
    /// timer decays; a lantern rising past 300 resets (or leaves).
    #[test]
    fn w4_f40_update_walks_the_opacity_and_decays_the_float_timer() {
        let mut sky = LanternSky::new(0);
        sky.activate(800, 1200, 5000.0, 720.0, 400.0);
        // Park every lantern well below the 300-px ceiling: a spawn above it
        // hits the reset branch on the first tick (`LanternSky.cs:137-149`)
        // and would re-roll its timer, which is not what this witness pins.
        for l in &mut sky.lanterns {
            l.position.y = 1000.0;
        }
        // 100 up-ticks reach full opacity.
        for _ in 0..100 {
            sky.update(true, 0.0, 800, 400.0);
        }
        assert!((sky.opacity - 1.0).abs() < 1e-4, "opacity 1 after 100 up-ticks");
        // The float timers decayed by 100 (clamped at 0).
        assert!(sky.lanterns.iter().all(|l| l.time_until_float <= l.time_until_float_max - 100));
        // 100 down-ticks return to 0.
        for _ in 0..100 {
            sky.update(false, 0.0, 800, 400.0);
        }
        assert!(sky.opacity.abs() < 1e-4, "opacity 0 after 100 down-ticks");
        // The leaving latch: a lantern past the ceiling deactivates.
        sky.deactivate();
        sky.lanterns[0].position.y = 200.0;
        let before = sky.lanterns_drawing;
        sky.update(false, 0.0, 800, 400.0);
        assert!(!sky.lanterns[0].active, "the leaving lantern deactivates");
        assert_eq!(sky.lanterns_drawing, before - 1);
    }

    /// W4-f40 — the reset/leave branch (`LanternSky.cs:137-149`): a lantern
    /// rising past 300 while NOT leaving resets to the surface band
    /// (`worldSurface * 16 + 1600`) with a fresh float timer.
    #[test]
    fn w4_f40_a_rising_lantern_resets_to_the_surface_band() {
        let mut sky = LanternSky::new(0);
        sky.activate(800, 1200, 5000.0, 720.0, 400.0);
        sky.lanterns[0].position.y = 250.0;
        sky.lanterns[0].time_until_float = 0;
        // Zero the speed so the float term is exactly 0 (the reset Y is then
        // the pure surface band + the sine bob).
        sky.lanterns[0].speed = 0.0;
        sky.update(true, 0.0, 800, 400.0);
        assert!(sky.lanterns[0].active, "the non-leaving lantern stays active");
        // The reset Y is `worldSurface * 16 + 1600` = 400*16+1600 = 8000,
        // then the same tick's bob/float nudges it slightly.
        assert!(sky.lanterns[0].position.y > 7000.0, "reset to the surface band");
        assert!(sky.lanterns[0].time_until_float > 0, "a fresh float timer");
    }

    /// W4-f40 DOC-SWEEP — the wind drift (`LanternSky.cs:126-135`): the sky
    /// consumes `Main.windSpeedCurrent` live (the d130 `lanterns_up` freeze
    /// only skips the wind TARGET walk — the current speed still eases, so
    /// the drift survives a lantern night). The X drift is
    /// `(0.1 + wind) * (3 - speed) * 0.5 * (i/len + 1.5) / 2.5`; a zero wind
    /// falls back to 0.1 (`:127-130`); the rotation takes the wind's sign
    /// (`:135`). The port reads `app.wind.speed_current` at the update seam
    /// (`app/frame/world.rs`), NOT a frozen snapshot.
    #[test]
    fn w4_f40_the_lantern_drift_consumes_the_live_wind() {
        // One lantern, i=0 of len=1, so the depth factor is (0/1+1.5)/2.5.
        // Pin speed and the float timer so the Y terms are exactly known.
        let mut sky = LanternSky::new(0);
        sky.lanterns = vec![Lantern {
            variant: 0,
            time_until_float: 0,
            time_until_float_max: 1,
            position: Vec2::new(0.0, 5000.0), // sin(0)=0 → no bob
            depth: 3.0,
            rotation: 0.0,
            speed: 1.0, // (3 - speed) = 2
            active: true,
        }];
        sky.lanterns_drawing = 1;
        // `Update` ticks ACTIVE skies only (the manager's `_activeSkies`, the
        // port's `listed` latch): arm the list membership by hand, since this
        // witness builds the array without `activate`.
        sky.listed = true;
        sky.active = true;
        // wind = 0.4: X drift = (0.1+0.4)*2*0.5*(1.5)/2.5 = 0.5*2*0.5*0.6 = 0.3.
        sky.update(true, 0.4, 800, 400.0);
        assert!(
            (sky.lanterns[0].position.x - 0.3).abs() < 1e-5,
            "the +0.4 wind drifts X by 0.3: {}",
            sky.lanterns[0].position.x
        );
        // The rotation sign follows the wind (sin(0)=0 → num2=0, so rotation
        // is 0 here; use a nonzero X to expose the sign instead).
        sky.lanterns[0].position = Vec2::new(60.0, 5000.0); // sin(0.5)≈0.479
        sky.update(true, -0.4, 800, 400.0);
        assert!(sky.lanterns[0].rotation < 0.0, "negative wind flips the rotation");
        // The zero-wind fallback: wind 0 → 0.1, X drift = (0.1+0.1)*2*0.5*0.6
        // = 0.12 (NOT zero — the lanterns still drift on a calm night).
        let mut calm = LanternSky::new(0);
        calm.lanterns = vec![Lantern {
            variant: 0,
            time_until_float: 0,
            time_until_float_max: 1,
            position: Vec2::new(0.0, 5000.0),
            depth: 3.0,
            rotation: 0.0,
            speed: 1.0,
            active: true,
        }];
        calm.lanterns_drawing = 1;
        calm.listed = true; // the `_activeSkies` gate (see the arm above)
        calm.active = true;
        calm.update(true, 0.0, 800, 400.0);
        assert!(
            (calm.lanterns[0].position.x - 0.12).abs() < 1e-5,
            "the 0→0.1 fallback still drifts: {}",
            calm.lanterns[0].position.x
        );
    }

    /// W4-f40 FINAL — the world-seed graft (c39 research/114 §1b's preferred
    /// RNG form, `event_skies.rs:105`'s `world_seed ^ 0x1A2B_3C4D`): the
    /// private stream seeds PER WORLD — two same-seed skies regenerate
    /// identically, two different-seed skies scatter differently. The C#'s
    /// time seed is unobservable; the port's per-world seed keeps both
    /// determinism and variety (the module docs' recorded deviation).
    #[test]
    fn w4_f40_the_private_stream_seeds_from_the_world_seed() {
        let mut a = LanternSky::new(7);
        a.activate(800, 1200, 5000.0, 720.0, 400.0);
        let mut twin = LanternSky::new(7);
        twin.activate(800, 1200, 5000.0, 720.0, 400.0);
        for (x, y) in a.lanterns.iter().zip(twin.lanterns.iter()) {
            assert_eq!(x.position, y.position, "same seed, same scatter");
            assert_eq!(x.speed, y.speed);
            assert_eq!(x.variant, y.variant);
            assert_eq!(x.time_until_float, y.time_until_float);
        }
        let mut b = LanternSky::new(8);
        b.activate(800, 1200, 5000.0, 720.0, 400.0);
        assert!(
            a.lanterns.iter().zip(b.lanterns.iter()).any(|(x, y)| x.position != y.position),
            "a different world seed scatters differently"
        );
        // The xor constant is c39's: seed 0's stream equals a bare
        // `UnifiedRandom::new(0x1A2B_3C4D)` (the graft's exact form).
        let mut probe = tr_core::UnifiedRandom::new(0x1A2B_3C4D);
        let mut zero = LanternSky::new(0);
        zero.activate(800, 1200, 5000.0, 720.0, 400.0);
        // The first Generate draw is `Next(0, maxTilesX)` per lantern.
        assert_eq!(
            zero.lanterns[0].position.x as i32,
            probe.next_range(0, 800) * 16,
            "seed 0 rides the 0x1A2B_3C4D xor"
        );
    }

    /// a17-lan-01-1 — `SkyManager.Update` walks `_activeSkies` only
    /// (`SkyManager.cs:33-44`): an unactivated sky is not ticked, so the
    /// `:151` `_active = true` tail cannot pre-arm the latch before the first
    /// `Activate` (`:258`). The fresh activate therefore ALLOCATES the
    /// `maxTilesY / 4` array instead of filling an empty vec.
    #[test]
    fn a17_lan_01_1_update_does_not_arm_an_inactive_sky() {
        let mut sky = LanternSky::new(0);
        assert!(!sky.active);
        for _ in 0..10 {
            sky.update(true, 0.0, 800, 400.0);
        }
        assert!(!sky.active, "an unactivated sky is not ticked (`_activeSkies`)");
        assert!(sky.lanterns.is_empty(), "no array yet");
        assert!(sky.opacity.abs() < 1e-6, "the opacity walk waits for activation");
        // The first activate takes the fresh branch: it allocates the array.
        sky.activate(800, 1200, 5000.0, 720.0, 400.0);
        assert_eq!(sky.lanterns.len(), 300, "the fresh path allocates `:87`");
        assert_eq!(sky.lanterns_drawing, 300);
        assert!(sky.active);
        // Once armed, the tick runs (`:151` keeps the latch).
        sky.update(true, 0.0, 800, 400.0);
        assert!((sky.opacity - 0.01).abs() < 1e-6, "the walk resumes when active");
    }

    /// a17-lan-01-3 + c2132 — `Draw`'s menu clear (`LanternSky.cs:156-164`):
    /// on a front screen the sky clears `_active`/`_leaving` and every
    /// lantern's `Active`. In C# that does NOT leave `_activeSkies`:
    /// `Update` has no `_active` gate and its `:151` tail re-arms
    /// `_active = true`, so the next `Activate` takes the `if (_active)`
    /// branch (`:258-262`) and calls `GenerateLanterns(onlyMissing: true)`
    /// (`:85-87`) — the existing `_lanterns` vec is kept, never reallocated,
    /// and `_opacity`/`_random` carry over.
    #[test]
    fn a17_lan_01_3_menu_clear_drops_the_sky_and_its_lanterns() {
        let mut sky = LanternSky::new(0);
        sky.activate(800, 1200, 5000.0, 720.0, 400.0);
        sky.deactivate();
        assert!(sky.active && sky.leaving && sky.listed);
        sky.menu_clear();
        assert!(!sky.active, "`_active = false` (`:158`)");
        assert!(!sky.leaving, "`_leaving = false` (`:159`)");
        assert!(sky.lanterns.iter().all(|l| !l.active), "every lantern off (`:160-163`)");
        // Still in `_activeSkies` (`listed`): the next tick runs (no `_active`
        // gate in `Update`, `:113-152`), walks the opacity and re-arms
        // `_active = true` at `:151`.
        let opacity = sky.opacity;
        sky.update(true, 0.0, 800, 400.0);
        assert!((sky.opacity - (opacity + 0.01).min(1.0)).abs() < 1e-6, "Update still ticks");
        assert!(sky.active, "the `:151` tail re-arms `_active`");
        // Re-activation takes `GenerateLanterns(onlyMissing: true)` (`:261`):
        // no reallocation even when the new world height differs (400 ≠ 300),
        // every missing lantern is refilled into the SAME vec.
        sky.menu_clear();
        sky.update(true, 0.0, 800, 400.0);
        assert_eq!(sky.lanterns.len(), 300, "onlyMissing does not reallocate (`:85-87`)");
        // An already-active lantern is skipped by the onlyMissing fill
        // (`:91`): pin one active lantern and check its position survives.
        sky.lanterns[1].active = true;
        sky.lanterns[1].position = Vec2::new(123.0, 456.0);
        sky.activate(800, 1600, 5000.0, 720.0, 400.0);
        assert_eq!(sky.lanterns.len(), 300, "a 1600-tall world would be 400 fresh");
        assert!(sky.active && !sky.leaving);
        assert!(sky.lanterns.iter().all(|l| l.active), "the missing lanterns refilled");
        assert_eq!(sky.lanterns[1].position, Vec2::new(123.0, 456.0), "the active lantern was kept");
        // Idempotent while already down (`:156`'s `_active` guard).
        sky.menu_clear();
        sky.menu_clear();
        assert!(!sky.active);
        assert!(sky.lanterns.iter().all(|l| !l.active));
        // `Reset` (`:281` + `SkyManager.Reset` `:15-22`) drops the list
        // membership: an update no longer ticks until the next activate,
        // which then takes the fresh allocating branch (`:265`).
        sky.reset();
        assert!(!sky.active && !sky.listed);
        sky.update(true, 0.0, 800, 400.0);
        assert!(!sky.active, "a reset sky is out of `_activeSkies`");
        sky.activate(800, 1600, 5000.0, 720.0, 400.0);
        assert_eq!(sky.lanterns.len(), 400, "fresh activate reallocates `:87`");
    }
}
