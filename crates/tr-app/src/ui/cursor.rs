//! Vanilla mouse cursor (`Main.DrawCursor`, `Main.cs:47982`). In the non-gamepad
//! branch the cursor is `Images/UI/Cursor_0` (`Cursor_1` when smart-selecting),
//! drawn as a shadow plus the sprite itself in `Main.cursorColor`.

use std::time::Instant;

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;

/// One `Main.DoUpdate` tick: the C# game runs the update loop at a fixed
/// 60 Hz, and `DoUpdate_AnimateCursorColors` (`Main.cs:17144`) advances the
/// pulse inside it.
const ONE_TICK: f32 = 1.0 / 60.0;

/// `Main.cursorAlpha` / `Main.cursorColorDirection` (`Main.cs:52479-52491`).
pub struct CursorState {
    /// `Main.mouseColor` (`Main.cs:67199`): the stored cursor colour, edited by
    /// the cursor-colour screen (menuMode 25, `Main.cs:50324`). `CursorColor`
    /// reads only R/G/B (`Main.cs:52490`), so the stored alpha byte is unused
    /// here.
    pub mouse_color: [u8; 4],
    /// Oscillates in `0.6..=1.0` (starts at `0.6`; `Main.cs:67201` sets the
    /// direction to `+1`).
    pub alpha: f32,
    /// `+1` while fading in, `-1` while fading out.
    pub direction: f32,
    /// Sub-tick remainder (seconds) since the last whole 60 Hz update. The
    /// C# advances the pulse once per `DoUpdate` tick; the port's draw loop
    /// runs every rendered frame (500+ FPS under no vsync), so stepping per
    /// frame made the pulse many times too fast.
    accum: f32,
    /// The wall-clock stamp of the previous [`Self::update`] sample.
    last_sample: Option<Instant>,
}

impl Default for CursorState {
    fn default() -> Self {
        // `Main.mouseColor`'s static default (`Main.cs:67199`) — the persisted
        // value arrives through [`CursorState::with_mouse_color`], because
        // `config.json` is read once at startup (`Settings::load` in `main`),
        // never per consumer.
        Self::with_mouse_color([255, 50, 95, 255])
    }
}

impl CursorState {
    /// The idle pulse seeded from a stored `MouseColor` ("MouseColor" config
    /// key, `Main.cs:4164-4176`; the value's default is `Main.cs:67199`).
    pub fn with_mouse_color(mouse_color: [u8; 4]) -> Self {
        Self {
            mouse_color,
            alpha: 0.6,
            direction: 1.0,
            accum: 0.0,
            last_sample: None,
        }
    }

    /// The per-frame entry the draw loop calls. `Main.CursorColor`
    /// (`Main.cs:52477`) runs once per 60 Hz `DoUpdate` tick
    /// (`Main.cs:17144`), so the port accumulates the frame step and
    /// advances only the whole 60 Hz ticks it covers.
    ///
    /// `TR_SHOT` pins the frame step to `1/60` (`app/frame.rs::frame_head`),
    /// so a capture advances exactly one tick per frame - the same
    /// deterministic clock the sky/atmosphere passes read.
    pub fn update(&mut self) {
        let dt = if crate::env::shot_set() {
            ONE_TICK
        } else {
            let now = Instant::now();
            match self.last_sample.replace(now) {
                Some(prev) => now.duration_since(prev).as_secs_f32().clamp(0.0, 0.1),
                None => 0.0,
            }
        };
        self.advance(dt);
    }

    /// Advance by `dt` seconds, applying the C# `0.015` step for each whole
    /// 60 Hz tick the interval covers. The remainder rides to the next call,
    /// so a 144 Hz / 500 Hz render loop produces the vanilla 60 Hz cadence.
    pub(crate) fn advance(&mut self, dt: f32) {
        self.accum += dt;
        while self.accum >= ONE_TICK {
            self.accum -= ONE_TICK;
            self.step();
        }
    }

    /// One `Main.CursorColor` tick (`Main.cs:52479-52488`): `+0.015`, clamp
    /// to `[0.6, 1.0]`, flip the direction at each rail.
    fn step(&mut self) {
        self.alpha += self.direction * 0.015;
        if self.alpha >= 1.0 {
            self.alpha = 1.0;
            self.direction = -1.0;
        }
        if self.alpha <= 0.6 {
            self.alpha = 0.6;
            self.direction = 1.0;
        }
    }

    /// `Main.cursorScale` (`Main.cs:52491`): `cursorAlpha * 0.3 + 0.7 + 0.1`.
    pub fn scale(&self) -> f32 {
        self.alpha * 0.3 + 0.7 + 0.1
    }

    /// `Main.cursorColor` (`Main.cs:52490`), built from `mouseColor * alpha` with
    /// the pulse-written alpha `cursorAlpha * 0.3 + 0.7`.
    pub fn color(&self) -> [f32; 4] {
        // `Main.cs:52490` builds a XNA `Color`, so every channel and the pulse
        // alpha are truncated to a byte each tick before the renderer sees them.
        let quantise = |v: f32| -> f32 { (v as u8) as f32 / 255.0 };
        [
            quantise(self.mouse_color[0] as f32 * self.alpha),
            quantise(self.mouse_color[1] as f32 * self.alpha),
            quantise(self.mouse_color[2] as f32 * self.alpha),
            quantise(255.0_f32 * (self.alpha * 0.3 + 0.7)),
        ]
    }
}

/// `Main.hslToRgb` (`Main.cs:47890-47917` / `hue2rgb` `:47919-47936`). K10-29.
pub fn hsl_to_rgb(hue: f32, saturation: f32, luminosity: f32) -> [f32; 4] {
    let hue2rgb = |mut c: f64, t1: f64, t2: f64| -> f64 {
        if c < 0.0 {
            c += 1.0;
        }
        if c > 1.0 {
            c -= 1.0;
        }
        if 6.0 * c < 1.0 {
            return t1 + (t2 - t1) * 6.0 * c;
        }
        if 2.0 * c < 1.0 {
            return t2;
        }
        if 3.0 * c < 2.0 {
            return t1 + (t2 - t1) * (2.0 / 3.0 - c) * 6.0;
        }
        t1
    };
    let (r, g, b) = if saturation == 0.0 {
        // `Math.Round` (`Main.cs:47897-47899`) is midpoint-to-even.
        let v = (luminosity as f64 * 255.0).round_ties_even() as u8;
        (v, v, v)
    } else {
        let h = hue as f64;
        let s = saturation as f64;
        let l = luminosity as f64;
        let t2 = if l < 0.5 {
            l * (1.0 + s)
        } else {
            l + s - l * s
        };
        let t1 = 2.0 * l - t2;
        let r = hue2rgb(h + 1.0 / 3.0, t1, t2);
        let g = hue2rgb(h, t1, t2);
        let b = hue2rgb(h - 1.0 / 3.0, t1, t2);
        (
            // `r = (byte)Math.Round(c * 255.0);` (`Main.cs:47912-47914`).
            (r * 255.0).round_ties_even() as u8,
            (g * 255.0).round_ties_even() as u8,
            (b * 255.0).round_ties_even() as u8,
        )
    };
    [
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        1.0,
    ]
}

/// `Main.DrawCursor` non-gamepad branch (`Main.cs:48046-48048`): a shadow at
/// `mouse + (1, 1)` scaled by `cursorScale * 1.1` with `rgb * 0.2` / `alpha * 0.5`,
/// then the cursor itself at `cursorScale` in `cursorColor`.
///
/// `rainbow` is `Main.LocalPlayer.hasRainbowCursor` (item 5075, `Player.cs:
/// 36993-36996`); it replaces the cursor colour with
/// `hslToRgb(GlobalTimeWrappedHourly*0.25 % 1, 1, 0.5)` (`Main.cs:47993-47997`).
/// `lookups.cursor[0]` is `Cursor_0`; `[1]` (`Cursor_1`, smart select) is unused
/// this phase.
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CursorState,
    mouse: Vec2,
    rainbow: bool,
    global_time: f32,
) {
    let rect = match lookups.cursor[0] {
        Some(rect) => rect,
        None => return,
    };
    let uv = match lookups.hud_uv(Some(&rect)) {
        Some(uv) => uv,
        None => return,
    };
    let size = [rect.width as f32, rect.height as f32];
    let scale = state.scale();
    let color = if rainbow {
        hsl_to_rgb((global_time * 0.25) % 1.0, 1.0, 0.5)
    } else {
        state.color()
    };
    // `Main.cs:48047`
    r.push_ui_sprite(
        [mouse.x + 1.0, mouse.y + 1.0],
        [size[0] * scale * 1.1, size[1] * scale * 1.1],
        uv,
        [
            color[0] * 0.2,
            color[1] * 0.2,
            color[2] * 0.2,
            color[3] * 0.5,
        ],
    );
    // `Main.cs:48048`
    r.push_ui_sprite(mouse.into(), [size[0] * scale, size[1] * scale], uv, color);
}

/// The cursor-override draw (`Main.cs:45269-45310`): while
/// `Main.cursorOverride != -1` the override sheet replaces the normal cursor.
/// Ids 3/6/7/8/9/10 (favourite/trash/unequip/from-chest/to-chest/sell —
/// `ItemSlot.cs:213-218`) draw NO shadow (`flag = false`) in plain white at
/// `cursorScale`; id 2 (the smart-interact grab) keeps the 0.7 scale + the
/// (0.1, 0.1) origin offset and also skips the shadow. W4-e19 — the
/// shift-quicksell SELL cursor (10) is the lane's hint: the C# has no text
/// tooltip for the mouse path, the cursor icon IS the hint (the
/// `gamepadHintText` Lang.misc[75] "Sell" string rides the gamepad-only
/// `BuildCommand` chain, `ItemSlot.cs:4446`, unported).
pub fn draw_override(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CursorState,
    mouse: Vec2,
    override_id: i32,
) -> bool {
    let Some(rect) = lookups.cursor_override(override_id) else {
        return false;
    };
    let Some(uv) = lookups.hud_uv(Some(&rect)) else {
        return false;
    };
    let size = [rect.width as f32, rect.height as f32];
    // `Main.cs:45293-45301`: the 3/6/7/8/9/10 arm — white, no shadow,
    // scale 1, origin default. (Id 2's 0.7/origin arm is the smart-interact
    // grab, not an AlternateClickAction id — it stays with that lane.)
    let scale = state.scale();
    r.push_ui_sprite(
        mouse.into(),
        [size[0] * scale, size[1] * scale],
        uv,
        [1.0, 1.0, 1.0, 1.0],
    );
    true
}

/// `Main.DrawThickCursor`'s non-gamepad half (`Main.cs:48064-48134`): while
/// `Main.ThickMouse` (`MouseBorderColor != Color.Transparent`, `Main.cs:2599`)
/// four `Cursors[11]` ring sprites sit at the cursor plus the offsets
/// `(0,1), (1,0), (0,-1), (-1,0)` each `+ Vector2.One * 2` (`:48094-48107`),
/// origin `(2, 2)` (`:48108`), scale `cursorScale * 1.1` (`:48110`), tinted
/// `MouseBorderColor`. Returns the bonus `(2, 2)` the caller adds to the
/// cursor sprite (`:48131`); a transparent border colour returns zero and
/// draws nothing (`:48133`). The gamepad branches (`ShowGamepadCursor`,
/// `UILinkPointNavigator`) have no port counterpart — keyboard/mouse only.
pub fn draw_thick(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CursorState,
    mouse: Vec2,
    border_color: [u8; 4],
) -> Vec2 {
    let bonus = thick_cursor_bonus(border_color);
    if bonus == Vec2::ZERO {
        return bonus;
    }
    let Some(rect) = lookups.cursor_thick else {
        // The ring sheet is missing but the bonus still applies — the C#
        // returns `(2, 2)` regardless of the asset's load state.
        return bonus;
    };
    let Some(uv) = lookups.hud_uv(Some(&rect)) else {
        return bonus;
    };
    let size = [rect.width as f32, rect.height as f32];
    let scale = state.scale() * 1.1;
    let tint = [
        border_color[0] as f32 / 255.0,
        border_color[1] as f32 / 255.0,
        border_color[2] as f32 / 255.0,
        border_color[3] as f32 / 255.0,
    ];
    // The origin `(2, 2)` shifts the top-left by `-2 * scale` per axis.
    let origin = [2.0 * scale, 2.0 * scale];
    for off in [[0.0, 1.0], [1.0, 0.0], [0.0, -1.0], [-1.0, 0.0]] {
        // `vector += Vector2.One * 2f` (`:48107`).
        let pos = [
            mouse.x + off[0] + 2.0 - origin[0],
            mouse.y + off[1] + 2.0 - origin[1],
        ];
        r.push_ui_sprite(pos, [size[0] * scale, size[1] * scale], uv, tint);
    }
    bonus
}

/// `Main.DrawThickCursor`'s return value (`Main.cs:48066,48131,48133`): the
/// `Main.ThickMouse` gate (`MouseBorderColor != Color.Transparent`,
/// `Main.cs:2599` — XNA `Color !=` compares the packed RGBA, so any non-zero
/// byte keeps it on) picks the `(2, 2)` bonus or zero.
pub fn thick_cursor_bonus(border_color: [u8; 4]) -> Vec2 {
    if border_color == [0, 0, 0, 0] {
        Vec2::ZERO
    } else {
        Vec2::new(2.0, 2.0)
    }
}

/// `Main.ThickMouse` itself (`MouseBorderColor != Color.Transparent`,
/// `Main.cs:2599`): the boolean `MouseTextInner`'s plain arm reads for its
/// `+6/+6` offset (`:20203-20207`, K8-4).
pub fn is_thick_mouse(border_color: [u8; 4]) -> bool {
    border_color != [0, 0, 0, 0]
}

/// `Main.DrawCursor`'s non-gamepad branch with the thick-cursor bonus
/// (`Main.cs:48046-48048` + the `DrawThickCursor` call at `:56039`): the same
/// shadow + sprite as [`draw`], both shifted by the bonus the border pass
/// returned. The fullscreen map draws through this (`Main.cs:56037-56040`).
pub fn draw_with_bonus(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CursorState,
    mouse: Vec2,
    bonus: Vec2,
) {
    let rect = match lookups.cursor[0] {
        Some(rect) => rect,
        None => return,
    };
    let uv = match lookups.hud_uv(Some(&rect)) {
        Some(uv) => uv,
        None => return,
    };
    let size = [rect.width as f32, rect.height as f32];
    let scale = state.scale();
    let color = state.color();
    // `Main.cs:48047`: `mouse + bonus + Vector2.One`.
    r.push_ui_sprite(
        [mouse.x + bonus.x + 1.0, mouse.y + bonus.y + 1.0],
        [size[0] * scale * 1.1, size[1] * scale * 1.1],
        uv,
        [
            color[0] * 0.2,
            color[1] * 0.2,
            color[2] * 0.2,
            color[3] * 0.5,
        ],
    );
    // `Main.cs:48048`: `mouse + bonus`.
    r.push_ui_sprite(
        [mouse.x + bonus.x, mouse.y + bonus.y],
        [size[0] * scale, size[1] * scale],
        uv,
        color,
    );
}

/// `TextureAssets.Cursors[15]` — the gamepad cursor sheet
/// (`Main.DrawCursor`, `Main.cs:48039-48041`; `DrawThickCursor`,
/// `Main.cs:48111-48129`).
pub(crate) fn gamepad_cursor_rect(lookups: &assets::Lookups) -> Option<tr_render::SheetRect> {
    lookups.cursor_gamepad
}

/// The gamepad cursor's two geometry pieces, all top-left positions for the
/// renderer's no-origin sprite API:
///
/// * `ring` — the four `DrawThickCursor` copies at `mouse + Vector2.One`
///   (`Main.cs:48124-48129`: `vector = Vector2.One`, origin
///   `Cursors[15].Size()/2`, scale `cursorScale * 1.1`).
/// * `main` — the `DrawCursor` sprite at `mouse + bonus` where the thick pass
///   returns `(2, 2)` (`Main.cs:48131`, consumed at `:48041`), origin
///   `Size()/2`, scale `cursorScale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GamepadCursorGeometry {
    pub ring: [f32; 2],
    pub main: [f32; 2],
    pub size: [f32; 2],
}

/// `Main.DrawCursor`'s gamepad branch (`Main.cs:48039-48041`) plus the
/// gamepad `DrawThickCursor` ring (`Main.cs:48111-48129`): four `Cursors[15]`
/// copies at `mouse + (1, 1)` tinted `Main.MouseBorderColor`
/// (`:48126-48129`), then the white main cursor at `mouse + (2, 2)`.
pub fn draw_gamepad(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    pos: Vec2,
    scale: f32,
    border_color: [u8; 4],
) -> bool {
    let Some(rect) = gamepad_cursor_rect(lookups) else {
        return false;
    };
    let Some(uv) = lookups.hud_uv(Some(&rect)) else {
        return false;
    };
    let geometry = gamepad_cursor_geometry([pos.x, pos.y], [rect.width as f32, rect.height as f32], scale);
    let ring_scale = scale * 1.1;
    let ring_size = [
        geometry.size[0] * ring_scale,
        geometry.size[1] * ring_scale,
    ];
    let ring_tint = [
        border_color[0] as f32 / 255.0,
        border_color[1] as f32 / 255.0,
        border_color[2] as f32 / 255.0,
        border_color[3] as f32 / 255.0,
    ];
    // `Main.cs:48111-48129`: four identical copies in gamepad non-smart mode.
    for _ in 0..4 {
        r.push_ui_sprite(geometry.ring, ring_size, uv, ring_tint);
    }
    // `Main.cs:48039-48041`: white, centre origin, `cursorScale`.
    r.push_ui_sprite(
        geometry.main,
        [
            geometry.size[0] * scale,
            geometry.size[1] * scale,
        ],
        uv,
        [1.0, 1.0, 1.0, 1.0],
    );
    true
}

/// The ring/main top-left positions after the centre origin
/// (`Main.cs:48041`/`:48126`): `pos - size*scale/2`.
pub(crate) fn gamepad_cursor_geometry(
    pos: [f32; 2],
    size: [f32; 2],
    scale: f32,
) -> GamepadCursorGeometry {
    let centre = |p: [f32; 2], s: f32| {
        [
            p[0] - size[0] * s / 2.0,
            p[1] - size[1] * s / 2.0,
        ]
    };
    GamepadCursorGeometry {
        ring: centre([pos[0] + 1.0, pos[1] + 1.0], scale * 1.1),
        main: centre([pos[0] + 2.0, pos[1] + 2.0], scale),
        size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values derived from `Main.cs:52477-52491` / `:67199` — never
    // from this code. The states are built explicitly so no test touches the
    // `Default` config.json read.

    #[test]
    fn the_stored_mouse_color_seeds_the_idle_pulse() {
        // `Main.cs:67199`: `Main.mouseColor = new Color(255, 50, 95)` and
        // `cursorColorDirection = 1` with `cursorAlpha` at its 0.6 floor — the
        // constructor seeds the tint, `Default` carries the vanilla default and
        // neither reads `config.json` (the app passes the startup-read value).
        let seeded = CursorState::with_mouse_color([10, 20, 30, 255]);
        assert_eq!(seeded.mouse_color, [10, 20, 30, 255]);
        assert_eq!(seeded.alpha, 0.6);
        assert_eq!(seeded.direction, 1.0);
        let default = CursorState::default();
        assert_eq!(default.mouse_color, [255, 50, 95, 255]);
        assert_eq!(default.alpha, 0.6);
        assert_eq!(default.direction, 1.0);
    }

    #[test]
    fn cursor_oscillates_between_0_6_and_1() {
        let mut c = CursorState::with_mouse_color([255, 50, 95, 255]);
        // 108 ticks = 2 full periods: 27 ticks up (0.6 -> 1.0) + 27 down
        // (1.0 -> 0.6) = 54, so 108 lands exactly on the 0.6 extreme.
        for _ in 0..108 {
            c.advance(ONE_TICK);
            assert!((0.6..=1.0).contains(&c.alpha));
        }
        assert!((c.alpha - 1.0).abs() < 1e-3 || (c.alpha - 0.6).abs() < 1e-3);
    }

    /// `Main.CursorColor` is called from `DoUpdate_AnimateCursorColors`
    /// (`Main.cs:17144`) once per fixed 60 Hz update, not once per rendered
    /// frame. A sub-tick frame step must not advance the pulse, and a
    /// multi-tick step must apply exactly one `0.015` per tick.
    #[test]
    fn cursor_pulse_advances_at_the_csharp_60hz_tick_rate() {
        let mut c = CursorState::with_mouse_color([255, 50, 95, 255]);
        // Half a tick twice: only the second call completes one tick.
        c.advance(ONE_TICK * 0.5);
        assert_eq!(c.alpha, 0.6, "a sub-tick frame must not pulse");
        c.advance(ONE_TICK * 0.5);
        assert!(
            (c.alpha - 0.615).abs() < 1e-5,
            "two half steps = one 0.015 tick (got {})",
            c.alpha
        );
        // A three-tick interval applies three steps in one call.
        c.advance(ONE_TICK * 3.0);
        assert!(
            (c.alpha - 0.66).abs() < 1e-5,
            "three ticks = +0.045 (got {})",
            c.alpha
        );
        // The wall-clock entry is still the same 60 Hz clock: 200 ms of
        // stall (clamped to 0.1 s) can never fast-forward the pulse by more
        // than six ticks.
        c.last_sample = Some(Instant::now() - std::time::Duration::from_millis(200));
        let before = c.alpha;
        c.update();
        let advanced = (c.alpha - before).abs();
        assert!(
            advanced <= 6.0 * 0.015 + 1e-4,
            "one frame advances at most six 60 Hz ticks (got {advanced})"
        );
    }

    #[test]
    fn cursor_scale_matches_cursor_alpha_formula() {
        let c = CursorState {
            mouse_color: [255, 50, 95, 255],
            alpha: 1.0,
            direction: 1.0,
            accum: 0.0,
            last_sample: None,
        };
        assert!((c.scale() - 1.1).abs() < 1e-6); // 1.0*0.3+0.7+0.1
    }

    #[test]
    fn cursor_color_uses_default_mouse_color_at_full_alpha() {
        // `Main.mouseColor = new Color(255, 50, 95)` (`Main.cs:67199`).
        let c = CursorState {
            mouse_color: [255, 50, 95, 255],
            alpha: 1.0,
            direction: -1.0,
            accum: 0.0,
            last_sample: None,
        };
        assert_eq!(c.color(), [1.0, 50.0 / 255.0, 95.0 / 255.0, 1.0]);
    }

    #[test]
    fn cursor_color_tints_from_the_stored_mouse_color() {
        // `Main.cs:52490`: every channel is `(int)mouseColor.* * cursorAlpha`
        // (rendered as the unit-float ratio here); the stored alpha byte is
        // never read, and the pulse alpha drives the output alpha.
        let c = CursorState {
            mouse_color: [10, 20, 30, 255],
            alpha: 0.8,
            direction: 1.0,
            accum: 0.0,
            last_sample: None,
        };
        // `Main.cs:52490` builds an XNA `Color` with `(byte)` casts on every
        // channel: 10*0.8=8, 20*0.8=16, 30*0.8=24 and
        // 255*(0.8*0.3+0.7)=239.7 -> 239 (c0401/w4-11 quantisation).
        assert_eq!(
            c.color(),
            [8.0 / 255.0, 16.0 / 255.0, 24.0 / 255.0, 239.0 / 255.0]
        );
    }

    /// W4-e19 — the cursor-override id table (`Main.cs:45285-45309`,
    /// `ItemSlot.cs:213-218`): 3/6/7/8/9/10 resolve their sheets, the
    /// non-override ids (-1 none, 2 the smart grab, 4/5 unused) answer None.
    #[test]
    fn w4_e19_the_cursor_override_ids_resolve_their_sheets() {
        let mut lk = assets::Lookups::default();
        let rect = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 20,
            height: 20,
            plain_frame: (0, 0),
        };
        lk.cursor_overrides = [Some(rect); 6];
        for id in [3, 6, 7, 8, 9, 10] {
            assert!(lk.cursor_override(id).is_some(), "id {id} resolves");
        }
        for id in [-1, 0, 1, 2, 4, 5, 11] {
            assert!(lk.cursor_override(id).is_none(), "id {id} is not an override");
        }
        // A missing sheet answers None (the draw falls back to the normal
        // cursor — the `draw_override` false arm).
        lk.cursor_overrides[5] = None;
        assert!(lk.cursor_override(10).is_none(), "the sell sheet absent");
    }

    /// W4-e18 residual census (written, not run - code-only): the thick
    /// cursor's gate and bonus (`Main.cs:2599`, `:48066-48133`). A fully
    /// transparent `MouseBorderColor` draws nothing and returns zero; any
    /// other colour returns the `(2, 2)` bonus — the C# returns it regardless
    /// of the ring asset's load state. The vanilla default border is
    /// `Color(64, 64, 64, 64)` (`Main.cs:66514`), so the border is ON.
    #[test]
    fn w4_e18_thick_cursor_gate_and_bonus() {
        // Transparent: no bonus, no sprites.
        assert_eq!(thick_cursor_bonus([0, 0, 0, 0]), Vec2::ZERO);
        // The vanilla default border (`Main.cs:66514`).
        assert_eq!(thick_cursor_bonus([64, 64, 64, 64]), Vec2::new(2.0, 2.0));
        // A single non-zero byte keeps ThickMouse true (XNA packed compare).
        assert_eq!(thick_cursor_bonus([0, 0, 0, 1]), Vec2::new(2.0, 2.0));
        assert_eq!(thick_cursor_bonus([1, 0, 0, 0]), Vec2::new(2.0, 2.0));
    }

    /// `TextureAssets.Cursors[15]` + `Main.cs:48041`/`:48126`: the gamepad
    /// cursor comes from the `UI/Cursor_15` slot, the ring sits at
    /// `mouse + (1,1)` scaled `cursorScale * 1.1`, and the main cursor at
    /// `mouse + (2,2)` scaled `cursorScale`, both with the sheet's centre as
    /// origin (`pos - size*scale/2`).
    #[test]
    fn the_gamepad_cursor_uses_cursor_15_centred_and_scaled() {
        let rect = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 20,
            height: 10,
            plain_frame: (0, 0),
        };
        // The sheet slot is `cursor_gamepad` (`UI/Cursor_15`); a default
        // Lookups has none.
        assert!(gamepad_cursor_rect(&assets::Lookups::default()).is_none());
        let mut lk = assets::Lookups::default();
        lk.cursor_gamepad = Some(rect);
        let got = gamepad_cursor_rect(&lk).expect("the gamepad sheet resolves");
        assert_eq!(
            (got.x, got.y, got.width, got.height),
            (0, 0, 20, 10)
        );
        // scale 2: ring = 2.2, main = 2.0, both centred on the 20x10 sheet.
        assert_eq!(
            gamepad_cursor_geometry([100.0, 50.0], [20.0, 10.0], 2.0),
            GamepadCursorGeometry {
                // (101, 51) - (20*2.2/2, 10*2.2/2) = (79, 40).
                ring: [79.0, 40.0],
                // (102, 52) - (20*2.0/2, 10*2.0/2) = (82, 42).
                main: [82.0, 42.0],
                size: [20.0, 10.0],
            }
        );
        // scale 1: ring = 1.1, main = 1.0.
        assert_eq!(
            gamepad_cursor_geometry([100.0, 50.0], [20.0, 10.0], 1.0),
            GamepadCursorGeometry {
                // (101, 51) - (11, 5.5) = (90, 45.5).
                ring: [90.0, 45.5],
                // (102, 52) - (10, 5) = (92, 47).
                main: [92.0, 47.0],
                size: [20.0, 10.0],
            }
        );
    }
}
