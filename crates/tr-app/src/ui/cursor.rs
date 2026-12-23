//! Vanilla mouse cursor (`Main.DrawCursor`, `Main.cs:49320-49390`). In the non-gamepad
//! branch the cursor is `Images/UI/Cursor_0` (`Cursor_1` when smart-selecting),
//! drawn as a shadow plus the sprite itself in `Main.cursorColor`.

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;

/// One `Main.DoUpdate` tick: the C# game runs the update loop at a fixed
/// 60 Hz, and `Main.DoUpdate_AnimateCursorColors` (`Main.cs:17419`) advances
/// the pulse inside it (`Main.CursorColor`, `Main.cs:53927-53947`).
const ONE_TICK: f32 = 1.0 / 60.0;

/// `Main.cursorAlpha` / `Main.cursorColorDirection` (`Main.cs:2255-2257`,
/// stepped by `Main.CursorColor` `Main.cs:53927-53947`).
pub struct CursorState {
    /// `Main.mouseColor` (`Main.cs:2251`): the stored cursor colour, edited by
    /// the cursor-colour screen (menuMode 25, `Main.cs:51688-51716`). `CursorColor`
    /// reads only R/G/B (`Main.cs:53941-53943`), so the stored alpha byte is
    /// unused here.
    pub mouse_color: [u8; 4],
    /// Oscillates in `0.6..=1.0` (starts at the static `0`; the first
    /// `CursorColor` tick clamps it to `0.6`, `Main.cs:53929-53938`;
    /// `Main.cs:2255-2257` seeds the direction to `+1`).
    pub alpha: f32,
    /// `+1` while fading in, `-1` while fading out.
    pub direction: f32,
    /// Sub-tick remainder (seconds) since the last whole 60 Hz update. The
    /// C# advances the pulse once per `DoUpdate` tick; the port's draw loop
    /// runs every rendered frame (500+ FPS under no vsync), so stepping per
    /// frame made the pulse many times too fast.
    accum: f32,
}

impl Default for CursorState {
    fn default() -> Self {
        // `Main.mouseColor`'s static default (`Main.cs:2251`) — the persisted
        // value arrives through [`CursorState::with_mouse_color`], because
        // `config.json` is read once at startup (`Settings::load` in `main`),
        // never per consumer.
        Self::with_mouse_color([255, 50, 95, 255])
    }
}

impl CursorState {
    /// The idle pulse seeded from a stored `MouseColor` ("MouseColor" config
    /// key, `Main.cs:4436-4441` / `:4704-4717`; the value's default is `Main.cs:2251`).
    pub fn with_mouse_color(mouse_color: [u8; 4]) -> Self {
        Self {
            mouse_color,
            // `Main.cursorAlpha` is a zero-initialised static (`Main.cs:2257`):
            // the first `CursorColor()` tick (0.015 -> clamped to 0.6,
            // `Main.cs:53929-53938`) produces the 0.6 floor, so the seed is 0.
            alpha: 0.0,
            direction: 1.0,
            accum: 0.0,
        }
    }

    /// One accepted fixed-step frame's cursor pulse: `Main.DoUpdate_AnimateCursorColors`
    /// → `Main.CursorColor` (`Main.cs:17419`, `:53927-53947`) runs once per
    /// fixed 60 Hz `Main.Update` and is skipped by the focus-pause early
    /// return (`Main.cs:17402-17413`). `dt` is the accepted frame step, zeroed
    /// while unfocused/paused (the same `anim_dt` the neighbouring global
    /// oscillators read); there is no wall-clock sample and no backlog replay
    /// (AUDIT-3 c2467).
    pub fn tick(&mut self, dt: f32) {
        self.advance(dt);
    }

    /// Legacy one-1/60-tick entry kept for tests only: the live draw call site
    /// (`app/frame/draw.rs`) now calls [`Self::tick`] with the frame's gated
    /// `cursor_dt` (AUDIT-3 c2467).
    #[cfg(test)]
    pub(crate) fn update(&mut self) {
        self.advance(ONE_TICK);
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

    /// One `Main.CursorColor` tick (`Main.cs:53927-53947`, step `:53929-53939`):
    /// `+0.015`, clamp to `[0.6, 1.0]`, flip the direction at each rail.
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

    /// `Main.cursorScale` (`Main.cs:53946`): `cursorAlpha * 0.3 + 0.7 + 0.1`.
    pub fn scale(&self) -> f32 {
        self.alpha * 0.3 + 0.7 + 0.1
    }

    /// `Main.cursorColor` (`Main.cs:53940-53945`), built from `mouseColor * alpha` with
    /// the pulse-written alpha `cursorAlpha * 0.3 + 0.7`.
    pub fn color(&self) -> [f32; 4] {
        // `Main.cs:53940-53945` builds a XNA `Color`, so every channel and the pulse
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

/// `Main.hslToRgb` (`Main.cs:49226-49253` / `hue2rgb` `:49255-49278`). K10-29.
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
        // `Math.Round` (`Main.cs:49233-49235`) is midpoint-to-even.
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
            // `r = (byte)Math.Round(c * 255.0);` (`Main.cs:49248-49250`).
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

/// The normal cursor's two passes (`Main.cs:49385-49386`): the shadow at
/// `mouse + bonus + (1, 1)` scaled `cursorScale * 1.1`, then the sprite at
/// `mouse + bonus` scaled `cursorScale`. Pure so the geometry is pinned by the
/// inline tests without a GPU renderer.
fn cursor_sprite_geometry(
    mouse: Vec2,
    size: [f32; 2],
    scale: f32,
    bonus: Vec2,
) -> ([f32; 2], [f32; 2], [f32; 2], [f32; 2]) {
    (
        [mouse.x + bonus.x + 1.0, mouse.y + bonus.y + 1.0],
        [size[0] * scale * 1.1, size[1] * scale * 1.1],
        [mouse.x + bonus.x, mouse.y + bonus.y],
        [size[0] * scale, size[1] * scale],
    )
}

/// The shadow tint (`Main.cs:49385`): `new Color((int)((float)(int)color.R * 0.2f),
/// (int)((float)(int)color.G * 0.2f), (int)((float)(int)color.B * 0.2f),
/// (int)((float)(int)color.A * 0.5f))` — the source operands are the XNA
/// `Color` bytes and each `(int)` cast truncates the product. The port carries
/// unit floats, so recover each byte first (`c * 255` rounded, the inverse of
/// [`CursorState::color`]'s `quantise`), scale, truncate to a byte and return
/// the byte's unit float.
fn shadow_tint(color: [f32; 4]) -> [f32; 4] {
    let quantised = |c: f32, factor: f32| -> f32 {
        let byte = (c * 255.0).round() as u8;
        ((byte as f32 * factor) as u8) as f32 / 255.0
    };
    [
        quantised(color[0], 0.2),
        quantised(color[1], 0.2),
        quantised(color[2], 0.2),
        quantised(color[3], 0.5),
    ]
}

/// `TextureAssets.Cursors[smart.ToInt()]` (`Main.cs:49384-49386`): the normal
/// cursor is `Cursor_0` (`cursor[0]`), the smart-select cursor `Cursor_1`
/// (`cursor[1]`).
fn cursor_sheet(lookups: &assets::Lookups, smart: bool) -> Option<tr_render::SheetRect> {
    lookups.cursor[if smart { 1 } else { 0 }]
}

/// `Main.DrawCursor`'s non-gamepad branch (`Main.cs:49382-49387`): a shadow at
/// `mouse + bonus + (1, 1)` scaled `cursorScale * 1.1` with byte-truncated
/// `rgb * 0.2` / `alpha * 0.5` (`:49385`), then `Cursors[smart]` at
/// `mouse + bonus` scaled `cursorScale` in `color` (`:49386`).
///
/// `rainbow` is `Main.LocalPlayer.hasRainbowCursor` (item 5075, `Player.cs:
/// 36993-36996`); it replaces the cursor colour with
/// `hslToRgb(GlobalTimeWrappedHourly*0.25 % 1, 1, 0.5)` (`Main.cs:49332-49335`).
#[allow(clippy::too_many_arguments)]
fn draw_cursor_pair(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CursorState,
    mouse: Vec2,
    bonus: Vec2,
    rainbow: bool,
    global_time: f32,
    smart: bool,
    ui_scale: f32,
) {
    let rect = match cursor_sheet(lookups, smart) {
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
    // `Main.cs:49385-49386`. `ui_scale` is `Main.UIScale`: the `UIScaleMatrix`
    // batch scales every position and size by it; the fullscreen-map tail pins
    // the renderer to 1.0 (`draw.rs`), so it passes the scale here.
    let (shadow_pos, shadow_size, main_pos, main_size) =
        cursor_sprite_geometry(mouse, size, scale, bonus);
    let s = ui_scale;
    r.push_ui_sprite(
        [shadow_pos[0] * s, shadow_pos[1] * s],
        [shadow_size[0] * s, shadow_size[1] * s],
        uv,
        shadow_tint(color),
    );
    r.push_ui_sprite(
        [main_pos[0] * s, main_pos[1] * s],
        [main_size[0] * s, main_size[1] * s],
        uv,
        color,
    );
}

/// `Main.DrawCursor`'s non-gamepad branch without the thick-cursor bonus
/// (`Main.cs:49382-49387`): the plain `Cursor_0` arm (`smart = false`).
#[allow(dead_code)] // kept as the plain entry; the play paths use `draw_thick_cursor`
pub fn draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CursorState,
    mouse: Vec2,
    rainbow: bool,
    global_time: f32,
) {
    draw_cursor_pair(
        r,
        lookups,
        state,
        mouse,
        Vec2::ZERO,
        rainbow,
        global_time,
        false,
        1.0,
    );
}

/// `Main.cs:46444-46467`: id 2 draws at `cursorScale * 0.7` with the
/// `(0.1, 0.1) * Size()` origin (already multiplied by the scale — XNA's
/// origin is in texture pixels); every other id keeps the plain scale and a
/// zero origin.
fn override_geometry(override_id: i32, size: [f32; 2], scale: f32) -> (f32, [f32; 2]) {
    if override_id == 2 {
        let scale = scale * 0.7;
        (scale, [0.1 * size[0] * scale, 0.1 * size[1] * scale])
    } else {
        (scale, [0.0, 0.0])
    }
}

/// The cursor-override draw (`Main.cs:46435-46477`): while
/// `Main.cursorOverride != -1` the override sheet replaces the normal cursor.
/// Ids 3/6/7/8/9/10 (favourite/trash/unequip/from-chest/to-chest/sell —
/// `ItemSlot.cs:213-218`) draw NO shadow (`flag = false`) in plain white at
/// `cursorScale`; id 2 (the chat-share grab, `ItemSlot.cs:583-586`) keeps the
/// 0.7 scale + the (0.1, 0.1) origin offset and also skips the shadow
/// (`Main.cs:46453-46458`). W4-e19 — the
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
    // `Main.cs:46444-46467`: id 2 switches the origin to `(0.1, 0.1) * Size()`
    // and the scale to `cursorScale * 0.7`; 3/6/7/8/9/10 keep the default
    // origin and `cursorScale`. Both arms are white and draw no shadow.
    let (scale, origin) = override_geometry(override_id, size, state.scale());
    r.push_ui_sprite(
        [mouse.x - origin[0], mouse.y - origin[1]],
        [size[0] * scale, size[1] * scale],
        uv,
        [1.0, 1.0, 1.0, 1.0],
    );
    true
}

/// `Main.DrawThickCursor`'s non-gamepad half (`Main.cs:49402-49473`): while
/// `Main.ThickMouse` (`MouseBorderColor != Color.Transparent`, `Main.cs:2798`)
/// four `Cursors[11 + smart]` ring sprites sit at the cursor plus the offsets
/// `(0,1), (1,0), (0,-1), (-1,0)` each `+ Vector2.One * 2` (`:49427-49446`),
/// origin `(2, 2)` (`:49447`), scale `cursorScale * 1.1` (`:49449`), tinted
/// `MouseBorderColor`. Returns the bonus `(2, 2)` the caller adds to the
/// cursor sprite (`:49470`); a transparent border colour returns zero and
/// draws nothing (`:49472`). The gamepad branches (`ShowGamepadCursor`,
/// `UILinkPointNavigator`) have no port counterpart — keyboard/mouse only.
pub fn draw_thick(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CursorState,
    mouse: Vec2,
    border_color: [u8; 4],
    ui_scale: f32,
) -> Vec2 {
    draw_thick_smart(r, lookups, state, mouse, border_color, false, ui_scale)
}

/// `TextureAssets.Cursors[11 + smart.ToInt()]` (`Main.cs:49425-49426`): the
/// plain thick ring is `Cursor_11` (`cursor_thick`), the smart-select ring
/// `Cursor_12` (`cursor_thick_smart`).
fn thick_sheet(
    lookups: &assets::Lookups,
    smart: bool,
) -> Option<tr_render::SheetRect> {
    if smart {
        lookups.cursor_thick_smart
    } else {
        lookups.cursor_thick
    }
}

/// [`draw_thick`] with the smart-select arm (`Main.cs:49425-49426`):
/// `Cursors[12]` (`UI/Cursor_12`) replaces `Cursors[11]` when `smart`.
pub fn draw_thick_smart(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CursorState,
    mouse: Vec2,
    border_color: [u8; 4],
    smart: bool,
    ui_scale: f32,
) -> Vec2 {
    let bonus = thick_cursor_bonus(border_color);
    if bonus == Vec2::ZERO {
        return bonus;
    }
    let Some(rect) = thick_sheet(lookups, smart) else {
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
        // `vector += Vector2.One * 2f` (`:49446`).
        let pos = [
            mouse.x + off[0] + 2.0 - origin[0],
            mouse.y + off[1] + 2.0 - origin[1],
        ];
        r.push_ui_sprite(
            [pos[0] * ui_scale, pos[1] * ui_scale],
            [size[0] * scale * ui_scale, size[1] * scale * ui_scale],
            uv,
            tint,
        );
    }
    bonus
}

/// `Main.DrawThickCursor`'s return value (`Main.cs:49404,49470,49472`): the
/// `Main.ThickMouse` gate (`MouseBorderColor != Color.Transparent`,
/// `Main.cs:2798` — XNA `Color !=` compares the packed RGBA, so any non-zero
/// byte keeps it on) picks the `(2, 2)` bonus or zero.
pub fn thick_cursor_bonus(border_color: [u8; 4]) -> Vec2 {
    if border_color == [0, 0, 0, 0] {
        Vec2::ZERO
    } else {
        Vec2::new(2.0, 2.0)
    }
}

/// `Main.ThickMouse` itself (`MouseBorderColor != Color.Transparent`,
/// `Main.cs:2798`): the boolean `MouseTextInner`'s plain arm reads for its
/// `+6/+6` offset (`:20489-20493`, K8-4).
pub fn is_thick_mouse(border_color: [u8; 4]) -> bool {
    border_color != [0, 0, 0, 0]
}

/// `Main.DrawCursor`'s non-gamepad branch with the thick-cursor bonus
/// (`Main.cs:49320-49387` + the `DrawThickCursor` call at `:57571`): the same
/// shadow + sprite as [`draw`], both shifted by the bonus the border pass
/// returned, with the same `hasRainbowCursor` recolour (`:49332-49335`). The
/// fullscreen map draws through this (`Main.cs:57569-57572`, `:63867`).
#[allow(clippy::too_many_arguments)]
pub fn draw_with_bonus(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CursorState,
    mouse: Vec2,
    bonus: Vec2,
    rainbow: bool,
    global_time: f32,
    ui_scale: f32,
) {
    draw_with_bonus_smart(
        r,
        lookups,
        state,
        mouse,
        bonus,
        rainbow,
        global_time,
        false,
        ui_scale,
    );
}

/// [`draw_with_bonus`] with `Main.SmartCursorIsUsed` (`Main.cs:46478-46480`:
/// `DrawCursor(DrawThickCursor(smart: true), smart: true)`): `smart` picks
/// `Cursors[1]` (`Cursor_1`, `:49384-49386`) instead of `Cursor_0`.
///
/// The live call sites (`draw.rs` / `ui/mod.rs`) pass
/// `world_sim::smart_cursor::enabled(app)` (`Main.SmartCursorIsUsed`).
#[allow(clippy::too_many_arguments)]
pub fn draw_with_bonus_smart(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CursorState,
    mouse: Vec2,
    bonus: Vec2,
    rainbow: bool,
    global_time: f32,
    smart: bool,
    ui_scale: f32,
) {
    draw_cursor_pair(
        r,
        lookups,
        state,
        mouse,
        bonus,
        rainbow,
        global_time,
        smart,
        ui_scale,
    );
}

/// The in-world play arm: `Main.DrawCursor(DrawThickCursor())`
/// (`Main.cs:46484`, and the menu/map callers `:53273`/`:63843`). The border
/// ring (`Main.cs:49402-49473`) draws first and returns the `(2, 2)` bonus,
/// which then shifts the same shadow + sprite pair (`Main.cs:49385-49386`).
/// This is the single entry a play-path call site needs — [`draw_with_bonus`]
/// remains the already-split map pair.
pub fn draw_thick_cursor(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CursorState,
    mouse: Vec2,
    rainbow: bool,
    global_time: f32,
    border_color: [u8; 4],
) {
    draw_thick_cursor_smart(
        r,
        lookups,
        state,
        mouse,
        rainbow,
        global_time,
        border_color,
        false,
    );
}

/// [`draw_thick_cursor`] with the smart-select arm (`Main.cs:46478-46480`):
/// `smart` switches the sprite to `Cursor_1` (`:49384-49386`) and the ring to
/// `Cursors[12]` (`num = 11 + smart.ToInt()`, `:49425-49426`).
///
/// The live call sites (`ui::draw_hud` / `draw.rs`) pass
/// `world_sim::smart_cursor::enabled(app)` (`Main.SmartCursorIsUsed`).
#[allow(clippy::too_many_arguments)]
pub fn draw_thick_cursor_smart(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    state: &CursorState,
    mouse: Vec2,
    rainbow: bool,
    global_time: f32,
    border_color: [u8; 4],
    smart: bool,
) {
    let bonus = draw_thick_smart(r, lookups, state, mouse, border_color, smart, 1.0);
    draw_cursor_pair(
        r,
        lookups,
        state,
        mouse,
        bonus,
        rainbow,
        global_time,
        smart,
        1.0,
    );
}

/// `TextureAssets.Cursors[15]` — the gamepad cursor sheet
/// (`Main.DrawCursor`, `Main.cs:49378-49379`; `DrawThickCursor`,
/// `Main.cs:49450-49468`).
pub(crate) fn gamepad_cursor_rect(lookups: &assets::Lookups) -> Option<tr_render::SheetRect> {
    lookups.cursor_gamepad
}

/// The gamepad cursor's two geometry pieces, all top-left positions for the
/// renderer's no-origin sprite API:
///
/// * `ring` — the four `DrawThickCursor` copies at `mouse + (1, 1)`
///   (`Main.cs:49450-49468`: the gamepad arm sets `vector = Vector2.One`,
///   origin `Cursors[15].Size()/2`, scale `cursorScale * 1.1`).
/// * `main` — the `DrawCursor` sprite at `mouse + bonus` (`Main.cs:49379`),
///   where `DrawThickCursor` returns `(2, 2)` under `ThickMouse`
///   (`Main.cs:49470`) and `Vector2.Zero` otherwise (`Main.cs:49472`), origin
///   `Size()/2`, scale `cursorScale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GamepadCursorGeometry {
    pub ring: [f32; 2],
    pub main: [f32; 2],
    pub size: [f32; 2],
}

/// `Main.DrawCursor`'s gamepad branch (`Main.cs:49337-49380`) plus the
/// gamepad `DrawThickCursor` ring (`Main.cs:49402-49473`).
///
/// The C# statics the draw reads arrive as arguments:
/// * `smart` — `DrawCursor`'s `smart` parameter (`Main.SmartCursorIsUsed`);
/// * `flag` — `UILinkPointNavigator.Available && !PlayerInput.InBuildingMode`
///   (`:49336`/`:49423`); while it is set the smart arms fall back to the
///   plain `Cursors[15]` shapes;
/// * `gamepad_cursor_alpha` — `Main.GamepadCursorAlpha` (`Main.cs:2647`,
///   `PlayerInput.cs:1708`); dims the smart arms only;
/// * `smart_pointer` — `PlayerInput.smartSelectPointer.GetPointerPosition()`
///   (`:49349`), the moving pointer the `Cursors[17]` arrow rides;
/// * `global_time` — `Main.GlobalTimeWrappedHourly`, the `Cursors[17]`
///   rotation clock (`:49366`).
///
/// When `ThickMouse` (`MouseBorderColor != Color.Transparent`, `:2798`/`:49404`)
/// the ring pass draws four copies at `mouse + (1, 1)` (`:49450-49469`):
/// `Cursors[15]` tinted `Main.MouseBorderColor` (`:49461-49466`), or under
/// `smart && !flag` `Cursors[13].Frame(2, 1, 0)` with origin `frame.Size()/2`
/// (its own size) and `mouseBorderColor *= GamepadCursorAlpha` — inside the
/// loop in the C#, so each copy is dimmed one more time (`:49452-49460`). A
/// transparent border skips the ring and its `(2, 2)` bonus (`:49472`
/// returns `Vector2.Zero`).
///
/// The main pass (`:49359-49380`) draws the rotated `Cursors[17]` pointer at
/// `t2 + bonus` (`Color.White * GamepadCursorAlpha`, `PI/2 * global_time`)
/// when the smart-select pointer is away from the mouse, then
/// `Cursors[13].Frame(2, 1, 0)` at `t + bonus` under `smart && !flag`
/// (`Color.White * GamepadCursorAlpha * num`, `num` = 0.3 while the pointer
/// rides, else 1), or the white `Cursors[15]` at the raw mouse + bonus
/// otherwise.
#[allow(clippy::too_many_arguments)]
pub fn draw_gamepad(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    pos: Vec2,
    scale: f32,
    border_color: [u8; 4],
    smart: bool,
    flag: bool,
    gamepad_cursor_alpha: f32,
    smart_pointer: Vec2,
    global_time: f32,
) -> bool {
    let sprites = gamepad_cursor_sprites(
        lookups,
        pos,
        scale,
        border_color,
        smart,
        flag,
        gamepad_cursor_alpha,
        smart_pointer,
        global_time,
    );
    let drawn = !sprites.is_empty();
    for s in sprites {
        if s.rot == 0.0 {
            r.push_ui_sprite(s.pos, s.size, s.uv, s.tint);
        } else {
            r.push_ui_sprite_rot(s.pos, s.size, s.uv, s.tint, s.rot);
        }
    }
    drawn
}

/// One gamepad-cursor sprite: the renderer's no-origin top-left `pos`/`size`,
/// the source `uv`, the `tint` and the `rot` (only the `Cursors[17]` pointer
/// rotates; every other copy is axis-aligned, `rot = 0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GamepadSprite {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub uv: [f32; 4],
    pub tint: [f32; 4],
    pub rot: f32,
}

/// XNA `Color * float`: each channel is `(byte)(c * f)`, truncated per channel.
fn scale_color_bytes(color: [u8; 4], f: f32) -> [u8; 4] {
    let ch = |b: u8| -> u8 { (b as f32 * f) as u8 };
    [ch(color[0]), ch(color[1]), ch(color[2]), ch(color[3])]
}

/// The unit-float tint (`[f32; 4]`) of an RGBA byte colour.
fn byte_tint(color: [u8; 4]) -> [f32; 4] {
    [
        color[0] as f32 / 255.0,
        color[1] as f32 / 255.0,
        color[2] as f32 / 255.0,
        color[3] as f32 / 255.0,
    ]
}

/// `TextureAssets.Cursors[i].Frame(columns, 1, 0)` (`Utils.cs:1381-1386`):
/// `W / columns` wide, the full sheet height, frame 0 at the left edge
/// (`Utils.Frame` adds no padding). Returns the frame's source uv and size.
fn gamepad_frame(
    lookups: &assets::Lookups,
    rect: &tr_render::SheetRect,
    columns: u32,
) -> Option<([f32; 4], [f32; 2])> {
    if columns == 0 || rect.height == 0 {
        return None;
    }
    let fw = rect.width / columns;
    if fw == 0 {
        return None;
    }
    let fh = rect.height;
    let uv = assets::uv_rect(rect, lookups.atlas_size, 0, 0, fw, fh);
    Some((uv, [fw as f32, fh as f32]))
}

/// The smart-select pointer swap of the gamepad arm (`Main.cs:49343-49358`):
/// `t` starts at the mouse and `t2` at the pointer; with `smart` on, a
/// pointer more than 1 px away swaps them — the rotating `Cursors[17]` rides
/// the mouse (`t2`) and the `Cursors[13]` arrow the smart-select target
/// (`t`). Returns `(t, t2, flag2)`; `flag2` is false while the pointer is
/// within 1 px of the mouse (no pointer draw, `num = 1`).
pub(crate) fn gamepad_smart_pointer(pos: Vec2, smart: bool, pointer: Vec2) -> (Vec2, Vec2, bool) {
    let mut t = pos;
    let mut t2 = Vec2::ZERO;
    let mut flag2 = smart;
    if flag2 {
        t2 = pointer;
        if t2.distance(t) < 1.0 {
            flag2 = false;
        } else {
            std::mem::swap(&mut t, &mut t2);
        }
    }
    (t, t2, flag2)
}

/// The sprite list `Main.DrawCursor`'s gamepad branch and the gamepad
/// `DrawThickCursor` ring emit, in C# draw order (`Main.cs:49450-49469` ring
/// first, then `:49359-49380`). Pure so the smart-select frames, geometry and
/// tints are pinned by the inline tests without a GPU renderer.
#[allow(clippy::too_many_arguments)]
pub(crate) fn gamepad_cursor_sprites(
    lookups: &assets::Lookups,
    pos: Vec2,
    scale: f32,
    border_color: [u8; 4],
    smart: bool,
    flag: bool,
    gamepad_cursor_alpha: f32,
    smart_pointer: Vec2,
    global_time: f32,
) -> Vec<GamepadSprite> {
    let mut out = Vec::new();
    // `Main.DrawThickCursor`'s `ThickMouse` gate (`Main.cs:2798`, `:49404`).
    let bonus = thick_cursor_bonus(border_color);
    let smart_arm = smart && !flag;

    // `DrawThickCursor`'s gamepad ring (`Main.cs:49450-49469`).
    if bonus != Vec2::ZERO {
        let (rect, columns) = if smart_arm {
            (lookups.cursor_gamepad_smart, 2)
        } else {
            (gamepad_cursor_rect(lookups), 1)
        };
        if let Some(rect) = rect {
            if let Some((uv, size)) = gamepad_frame(lookups, &rect, columns) {
                let ring_scale = scale * 1.1;
                // `vector = Vector2.One`; origin `Frame.Size()/2` scaled by
                // `cursorScale * 1.1`, i.e. the centre-origin top-left of the
                // chosen frame (`Cursors[13]`'s frame size under the smart arm).
                let top_left =
                    gamepad_cursor_geometry([pos.x, pos.y], size, scale, [bonus.x, bonus.y]).ring;
                let mut tint_bytes = border_color;
                for _ in 0..4 {
                    // `mouseBorderColor *= GamepadCursorAlpha` sits inside the
                    // C# loop (`:49459`), so the copies compound it.
                    if smart_arm {
                        tint_bytes = scale_color_bytes(tint_bytes, gamepad_cursor_alpha);
                    }
                    out.push(GamepadSprite {
                        pos: top_left,
                        size: [size[0] * ring_scale, size[1] * ring_scale],
                        uv,
                        tint: byte_tint(tint_bytes),
                        rot: 0.0,
                    });
                }
            }
        }
    }

    // `Main.DrawCursor`'s gamepad branch (`Main.cs:49359-49380`).
    let (t, t2, flag2) = gamepad_smart_pointer(pos, smart, smart_pointer);
    let num = if flag2 { 0.3 } else { 1.0 };
    if flag2 {
        // `:49360-49366`: `Cursors[17].Frame(1, 1, 0)` at `t2 + bonus`,
        // `Color.White * GamepadCursorAlpha`, rotated `PI/2 *
        // GlobalTimeWrappedHourly` about the frame's centre; `num = 0.3` only
        // dims the arrow's tint, not this pointer's scale or tint.
        if let Some(rect) = lookups.cursor_gamepad_smart_select {
            if let Some((uv, size)) = gamepad_frame(lookups, &rect, 1) {
                let rot = std::f32::consts::FRAC_PI_2 * global_time;
                let (s, c) = rot.sin_cos();
                let anchor = [t2.x + bonus.x, t2.y + bonus.y];
                let ox = size[0] * scale / 2.0;
                let oy = size[1] * scale / 2.0;
                out.push(GamepadSprite {
                    // `origin = Frame.Size()/2` is in texture pixels, so the
                    // scaled pivot is `size * scale / 2`; `pos` is the
                    // pre-rotation top-left `anchor - R(rot) * origin`.
                    pos: [anchor[0] - (ox * c - oy * s), anchor[1] - (ox * s + oy * c)],
                    size: [size[0] * scale, size[1] * scale],
                    uv,
                    tint: byte_tint(scale_color_bytes([255; 4], gamepad_cursor_alpha)),
                    rot,
                });
            }
        }
    }
    if smart_arm {
        // `:49368-49373`: `Cursors[13].Frame(2, 1, 0)` at `t + bonus`,
        // `Color.White * GamepadCursorAlpha * num`.
        if let Some(rect) = lookups.cursor_gamepad_smart {
            if let Some((uv, size)) = gamepad_frame(lookups, &rect, 2) {
                let anchor = [t.x + bonus.x, t.y + bonus.y];
                let origin = [size[0] * scale / 2.0, size[1] * scale / 2.0];
                out.push(GamepadSprite {
                    pos: [anchor[0] - origin[0], anchor[1] - origin[1]],
                    size: [size[0] * scale, size[1] * scale],
                    uv,
                    tint: byte_tint(scale_color_bytes(
                        scale_color_bytes([255; 4], gamepad_cursor_alpha),
                        num,
                    )),
                    rot: 0.0,
                });
            }
        }
    } else {
        // `:49375-49379`: the plain white `Cursors[15]` at the raw mouse +
        // bonus (not `t`), whole sheet, centre origin.
        if let Some(rect) = gamepad_cursor_rect(lookups) {
            if let Some((uv, size)) = gamepad_frame(lookups, &rect, 1) {
                let geometry =
                    gamepad_cursor_geometry([pos.x, pos.y], size, scale, [bonus.x, bonus.y]);
                out.push(GamepadSprite {
                    pos: geometry.main,
                    size: [
                        geometry.size[0] * scale,
                        geometry.size[1] * scale,
                    ],
                    uv,
                    tint: [1.0, 1.0, 1.0, 1.0],
                    rot: 0.0,
                });
            }
        }
    }
    out
}

/// The ring/main top-left positions after the centre origin
/// (`Main.cs:49379`/`:49468`): `pos - size*scale/2`; `bonus` is
/// `DrawThickCursor`'s return — `(2, 2)` under `ThickMouse` (`:49470`) or
/// zero (`:49472`), so the main sprite sits at `pos + bonus`.
pub(crate) fn gamepad_cursor_geometry(
    pos: [f32; 2],
    size: [f32; 2],
    scale: f32,
    bonus: [f32; 2],
) -> GamepadCursorGeometry {
    let centre = |p: [f32; 2], s: f32| {
        [
            p[0] - size[0] * s / 2.0,
            p[1] - size[1] * s / 2.0,
        ]
    };
    GamepadCursorGeometry {
        ring: centre([pos[0] + 1.0, pos[1] + 1.0], scale * 1.1),
        main: centre([pos[0] + bonus[0], pos[1] + bonus[1]], scale),
        size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values derived from `Main.cs:53927-53947` / `:2251-2257` — never
    // from this code. The states are built explicitly so no test touches the
    // `Default` config.json read.

    #[test]
    fn the_stored_mouse_color_seeds_the_idle_pulse() {
        // `Main.cs:2251-2257`: `Main.mouseColor = new Color(255, 50, 95)`,
        // `cursorColorDirection = 1` and `cursorAlpha` at the C# static `0` —
        // the first `CursorColor` tick clamps `0.015` to the `0.6` floor
        // (`Main.cs:53929-53938`). The constructor seeds the tint, `Default`
        // carries the vanilla default and neither reads `config.json` (the app
        // passes the startup-read value).
        let seeded = CursorState::with_mouse_color([10, 20, 30, 255]);
        assert_eq!(seeded.mouse_color, [10, 20, 30, 255]);
        assert_eq!(seeded.alpha, 0.0);
        assert_eq!(seeded.direction, 1.0);
        let default = CursorState::default();
        assert_eq!(default.mouse_color, [255, 50, 95, 255]);
        assert_eq!(default.alpha, 0.0);
        assert_eq!(default.direction, 1.0);
    }

    #[test]
    fn cursor_oscillates_between_0_6_and_1() {
        let mut c = CursorState::with_mouse_color([255, 50, 95, 255]);
        // Tick 1 clamps the zero seed to 0.6 (`Main.cs:53929-53938`); from
        // there 27 ticks up (0.6 -> 1.0) + 27 down (1.0 -> 0.6) = 54, so
        // tick 109 = 1 + 2*54 lands exactly on the 0.6 extreme.
        for _ in 0..109 {
            c.advance(ONE_TICK);
            assert!((0.6..=1.0).contains(&c.alpha));
        }
        assert!((c.alpha - 0.6).abs() < 1e-3);
    }

    /// `Main.DoUpdate_AnimateCursorColors` (`Main.cs:17419`) is called once per
    /// fixed 60 Hz `Main.Update` and skipped by the focus-pause early return
    /// (`Main.cs:17402-17413`), so a zero step (unfocused/paused) leaves the
    /// pulse untouched and there is no wall-clock backlog to replay
    /// (AUDIT-3 c2467).
    #[test]
    fn cursor_pulse_advances_at_the_csharp_60hz_tick_rate() {
        let mut c = CursorState::with_mouse_color([255, 50, 95, 255]);
        // Half a tick twice: only the second call completes one tick.
        c.advance(ONE_TICK * 0.5);
        assert_eq!(c.alpha, 0.0, "a sub-tick frame must not pulse");
        c.advance(ONE_TICK * 0.5);
        assert!(
            (c.alpha - 0.6).abs() < 1e-5,
            "first tick: 0.015 clamps to the 0.6 floor (got {})",
            c.alpha
        );
        // A three-tick interval applies three steps in one call.
        c.advance(ONE_TICK * 3.0);
        assert!(
            (c.alpha - 0.645).abs() < 1e-5,
            "three ticks = +0.045 (got {})",
            c.alpha
        );
        // AUDIT-3 c2467: a focused step advances one tick; a focus-paused /
        // unfocused frame (`dt = 0`) does not pulse and banks no backlog, and
        // the legacy no-arg entry is one accepted 1/60 step, never a
        // wall-clock replay of a long gap.
        let before = c.alpha;
        c.tick(0.0);
        assert_eq!(c.alpha, before, "a paused frame (dt = 0) must not pulse");
        c.tick(ONE_TICK);
        assert!(
            (c.alpha - (before + 0.015)).abs() < 1e-5,
            "one focused 1/60 step = +0.015 (got {})",
            c.alpha
        );
        let before = c.alpha;
        c.update();
        assert!(
            (c.alpha - (before + 0.015)).abs() < 1e-5,
            "the no-arg entry is one 1/60 tick, not a wall-clock replay (got {})",
            c.alpha
        );
    }

    #[test]
    fn cursor_scale_matches_cursor_alpha_formula() {
        let c = CursorState {
            mouse_color: [255, 50, 95, 255],
            alpha: 1.0,
            direction: 1.0,
            accum: 0.0,
        };
        assert!((c.scale() - 1.1).abs() < 1e-6); // 1.0*0.3+0.7+0.1
    }

    #[test]
    fn cursor_color_uses_default_mouse_color_at_full_alpha() {
        // `Main.mouseColor = new Color(255, 50, 95)` (`Main.cs:2251`).
        let c = CursorState {
            mouse_color: [255, 50, 95, 255],
            alpha: 1.0,
            direction: -1.0,
            accum: 0.0,
        };
        assert_eq!(c.color(), [1.0, 50.0 / 255.0, 95.0 / 255.0, 1.0]);
    }

    #[test]
    fn cursor_color_tints_from_the_stored_mouse_color() {
        // `Main.cs:53940-53945`: every channel is `(int)mouseColor.* * cursorAlpha`
        // (rendered as the unit-float ratio here); the stored alpha byte is
        // never read, and the pulse alpha drives the output alpha.
        let c = CursorState {
            mouse_color: [10, 20, 30, 255],
            alpha: 0.8,
            direction: 1.0,
            accum: 0.0,
        };
        // `Main.cs:53940-53945` builds an XNA `Color` with `(byte)` casts on every
        // channel: 10*0.8=8, 20*0.8=16, 30*0.8=24 and
        // 255*(0.8*0.3+0.7)=239.7 -> 239 (c0401/w4-11 quantisation).
        assert_eq!(
            c.color(),
            [8.0 / 255.0, 16.0 / 255.0, 24.0 / 255.0, 239.0 / 255.0]
        );
    }

    /// W4-e19 — the cursor-override id table (`Main.cs:46444-46467`,
    /// `ItemSlot.cs:213-218`): 3/6/7/8/9/10 resolve their sheets, and id 2 is
    /// the chat-share grab (`ItemSlot.cs:583-586`) resolving `cursor[2]`; the
    /// non-override ids (-1 none, 0/1/4/5/11) answer None.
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
        for id in [-1, 0, 1, 4, 5, 11] {
            assert!(lk.cursor_override(id).is_none(), "id {id} is not an override");
        }
        // Id 2 answers `Cursors[2]` (`Main.cs:46453-46457`), not the override
        // array: the default Lookups leaves the slot empty.
        assert!(lk.cursor_override(2).is_none(), "no cursor[2] sheet loaded");
        lk.cursor[2] = Some(rect);
        let got = lk.cursor_override(2).expect("id 2 resolves cursor[2]");
        assert_eq!(
            (got.x, got.y, got.width, got.height, got.plain_frame),
            (rect.x, rect.y, rect.width, rect.height, rect.plain_frame),
            "id 2 resolves cursor[2]"
        );
        // A missing sheet answers None (the draw falls back to the normal
        // cursor — the `draw_override` false arm).
        lk.cursor_overrides[5] = None;
        assert!(lk.cursor_override(10).is_none(), "the sell sheet absent");
    }

    /// W4-e18 residual census (written, not run - code-only): the thick
    /// cursor's gate and bonus (`Main.cs:2798`, `:49404-49472`). A fully
    /// transparent `MouseBorderColor` draws nothing and returns zero; any
    /// other colour returns the `(2, 2)` bonus — the C# returns it regardless
    /// of the ring asset's load state. The vanilla default border is
    /// `Color(64, 64, 64, 64)` (`Main.cs:278`), so the border is ON.
    #[test]
    fn w4_e18_thick_cursor_gate_and_bonus() {
        // Transparent: no bonus, no sprites.
        assert_eq!(thick_cursor_bonus([0, 0, 0, 0]), Vec2::ZERO);
        // The vanilla default border (`Main.cs:278`).
        assert_eq!(thick_cursor_bonus([64, 64, 64, 64]), Vec2::new(2.0, 2.0));
        // A single non-zero byte keeps ThickMouse true (XNA packed compare).
        assert_eq!(thick_cursor_bonus([0, 0, 0, 1]), Vec2::new(2.0, 2.0));
        assert_eq!(thick_cursor_bonus([1, 0, 0, 0]), Vec2::new(2.0, 2.0));
    }

    /// `TextureAssets.Cursors[15]` + `Main.cs:49379`/`:49468-49470`: the
    /// gamepad cursor comes from the `UI/Cursor_15` slot, and under `ThickMouse`
    /// (`bonus = DrawThickCursor() = (2, 2)`, `:49470`) the ring sits at
    /// `mouse + (1, 1)` scaled `cursorScale * 1.1` and the main cursor at
    /// `mouse + (2, 2)` scaled `cursorScale`, both with the sheet's centre as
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
        // `ThickMouse` on (`Main.cs:49470`): `DrawThickCursor` returns (2, 2).
        let thick = thick_cursor_bonus([64, 64, 64, 64]);
        assert_eq!([thick.x, thick.y], [2.0, 2.0]);
        // scale 2: ring = 2.2, main = 2.0, both centred on the 20x10 sheet.
        assert_eq!(
            gamepad_cursor_geometry([100.0, 50.0], [20.0, 10.0], 2.0, [2.0, 2.0]),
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
            gamepad_cursor_geometry([100.0, 50.0], [20.0, 10.0], 1.0, [2.0, 2.0]),
            GamepadCursorGeometry {
                // (101, 51) - (11, 5.5) = (90, 45.5).
                ring: [90.0, 45.5],
                // (102, 52) - (10, 5) = (92, 47).
                main: [92.0, 47.0],
                size: [20.0, 10.0],
            }
        );
        // `ThickMouse` off (`MouseBorderColor == Transparent`, `:49472`):
        // `DrawThickCursor` returns `Vector2.Zero`, so the main cursor sits at
        // `mouse` (no (2, 2) bonus) and the ring pass is skipped.
        let none = thick_cursor_bonus([0, 0, 0, 0]);
        assert_eq!([none.x, none.y], [0.0, 0.0]);
        assert_eq!(
            gamepad_cursor_geometry([100.0, 50.0], [20.0, 10.0], 1.0, [0.0, 0.0]),
            GamepadCursorGeometry {
                // ring position is unused when the gate is off.
                ring: [90.0, 45.5],
                // (100, 50) - (10, 5) = (90, 45).
                main: [90.0, 45.0],
                size: [20.0, 10.0],
            }
        );
    }

    /// `Main.hslToRgb` (`Main.cs:49226-49278`): the primaries at
    /// `s = 1, l = 0.5`, and the `s = 0` grey midpoint (`Math.Round`).
    #[test]
    fn hsl_to_rgb_pins_the_primaries_and_the_grey_midpoint() {
        assert_eq!(hsl_to_rgb(0.0, 1.0, 0.5), [1.0, 0.0, 0.0, 1.0], "hue 0");
        assert_eq!(
            hsl_to_rgb(1.0 / 3.0, 1.0, 0.5),
            [0.0, 1.0, 0.0, 1.0],
            "hue 1/3"
        );
        assert_eq!(
            hsl_to_rgb(2.0 / 3.0, 1.0, 0.5),
            [0.0, 0.0, 1.0, 1.0],
            "hue 2/3"
        );
        // `s == 0`: every channel is `Math.Round(l * 255)`
        // (midpoint-to-even: 127.5 -> 128, 63.75 -> 64).
        assert_eq!(
            hsl_to_rgb(0.0, 0.0, 0.5),
            [128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 1.0]
        );
        assert_eq!(
            hsl_to_rgb(0.0, 0.0, 0.25),
            [64.0 / 255.0, 64.0 / 255.0, 64.0 / 255.0, 1.0]
        );
    }

    /// The normal cursor's shadow/sprite geometry (`Main.cs:49385-49386`): the
    /// shadow at `mouse + bonus + (1, 1)` scaled `cursorScale * 1.1`, the
    /// sprite at `mouse + bonus` scaled `cursorScale`.
    #[test]
    fn cursor_geometry_pins_the_shadow_scale_and_the_bonus() {
        let (s_pos, s_size, m_pos, m_size) = cursor_sprite_geometry(
            Vec2::new(100.0, 50.0),
            [20.0, 10.0],
            1.0,
            Vec2::new(2.0, 2.0),
        );
        assert_eq!(s_pos, [103.0, 53.0], "shadow at mouse + bonus + (1, 1)");
        assert_eq!(s_size, [22.0, 11.0], "shadow scale cursorScale * 1.1");
        assert_eq!(m_pos, [102.0, 52.0], "sprite at mouse + bonus");
        assert_eq!(m_size, [20.0, 10.0], "sprite scale cursorScale");
        let (s_pos, _, m_pos, _) =
            cursor_sprite_geometry(Vec2::new(100.0, 50.0), [20.0, 10.0], 1.0, Vec2::ZERO);
        assert_eq!(s_pos, [101.0, 51.0]);
        assert_eq!(m_pos, [100.0, 50.0]);
    }

    /// The shadow tint (`Main.cs:49385`): each channel is the XNA byte scaled
    /// by 0.2 (RGB) or 0.5 (alpha) and truncated to a byte by the `(int)`
    /// cast — `(int)(128 * 0.2f) = 25`, `(int)(255 * 0.5f) = 127` — not the
    /// raw float products.
    #[test]
    fn shadow_tint_darkens_the_rgb_and_halves_the_alpha() {
        assert_eq!(
            shadow_tint([1.0, 0.5, 0.25, 0.8]),
            [
                51.0 / 255.0,  // (int)(255 * 0.2f) = 51
                25.0 / 255.0,  // (int)(128 * 0.2f) = 25 (25.6 truncated)
                12.0 / 255.0,  // (int)(64 * 0.2f) = 12 (12.8 truncated)
                102.0 / 255.0, // (int)(204 * 0.5f) = 102
            ]
        );
        // `Main.cursorColor` at full alpha: R=255 -> 51, G=50 -> 10, B=95 -> 19,
        // A=255 -> 127 (127.5 truncated by the `(int)` cast).
        let cursor = [1.0, 50.0 / 255.0, 95.0 / 255.0, 1.0];
        assert_eq!(
            shadow_tint(cursor),
            [
                51.0 / 255.0,
                10.0 / 255.0,
                19.0 / 255.0,
                127.0 / 255.0,
            ]
        );
    }

    /// `TextureAssets.Cursors[smart.ToInt()]` (`Main.cs:49384-49386`): the
    /// smart-select arm picks `cursor[1]` (`Cursor_1`), the plain arm
    /// `cursor[0]` (`Cursor_0`); a missing slot draws nothing.
    #[test]
    fn the_smart_arm_selects_cursor_1_and_the_plain_arm_cursor_0() {
        let mut lk = assets::Lookups::default();
        lk.cursor[0] = Some(tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 20,
            height: 20,
            plain_frame: (0, 0),
        });
        lk.cursor[1] = Some(tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 14,
            height: 14,
            plain_frame: (0, 0),
        });
        assert_eq!(cursor_sheet(&lk, false).map(|r| r.width), Some(20));
        assert_eq!(cursor_sheet(&lk, true).map(|r| r.width), Some(14));
        lk.cursor[1] = None;
        assert!(cursor_sheet(&lk, true).is_none());
        assert!(cursor_sheet(&lk, false).is_some());
    }

    /// The cursor-override geometry (`Main.cs:46444-46467`): id 2 at
    /// `cursorScale * 0.7` with the `(0.1, 0.1) * size * scale` origin; every
    /// other id keeps the plain scale and a zero origin.
    #[test]
    fn override_geometry_pins_the_chat_share_grab_arm() {
        assert_eq!(override_geometry(3, [20.0, 10.0], 1.0), (1.0, [0.0, 0.0]));
        let (scale, origin) = override_geometry(2, [20.0, 10.0], 1.0);
        assert!((scale - 0.7).abs() < 1e-6, "id 2 scale {scale}");
        assert!((origin[0] - 1.4).abs() < 1e-6, "id 2 origin x {}", origin[0]);
        assert!((origin[1] - 0.7).abs() < 1e-6, "id 2 origin y {}", origin[1]);
    }

    /// `TextureAssets.Cursors[11 + smart.ToInt()]` (`Main.cs:49425-49426`):
    /// the thick ring is `Cursor_11` (`cursor_thick`) for the plain cursor and
    /// `Cursor_12` (`cursor_thick_smart`) for the smart cursor.
    #[test]
    fn the_thick_ring_selects_cursor_11_plain_and_cursor_12_smart() {
        let mut lk = assets::Lookups::default();
        let rect = tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 20,
            height: 20,
            plain_frame: (0, 0),
        };
        lk.cursor_thick = Some(rect);
        lk.cursor_thick_smart = Some(tr_render::SheetRect {
            width: 14,
            ..rect
        });
        assert_eq!(thick_sheet(&lk, false).map(|r| r.width), Some(20));
        assert_eq!(thick_sheet(&lk, true).map(|r| r.width), Some(14));
        lk.cursor_thick_smart = None;
        assert!(thick_sheet(&lk, true).is_none());
        assert!(thick_sheet(&lk, false).is_some());
    }

    /// The three cursor sheets the gamepad arms read on a 100x100 atlas:
    /// `Cursor_15` (0,0,40,20), `Cursor_13` (0,30,40,20) and `Cursor_17`
    /// (0,60,20,20) — `TextureAssets.Cursors[15]/[13]/[17]`.
    fn gamepad_lookups() -> assets::Lookups {
        let mut lk = assets::Lookups::default();
        lk.atlas_size = (100, 100);
        lk.cursor_gamepad = Some(tr_render::SheetRect {
            x: 0,
            y: 0,
            width: 40,
            height: 20,
            plain_frame: (0, 0),
        });
        lk.cursor_gamepad_smart = Some(tr_render::SheetRect {
            x: 0,
            y: 30,
            width: 40,
            height: 20,
            plain_frame: (0, 0),
        });
        lk.cursor_gamepad_smart_select = Some(tr_render::SheetRect {
            x: 0,
            y: 60,
            width: 20,
            height: 20,
            plain_frame: (0, 0),
        });
        lk
    }

    /// `Main.DrawCursor`'s non-smart gamepad arm (`Main.cs:49375-49379`) plus
    /// the gamepad `DrawThickCursor` ring (`:49461-49466`): four `Cursors[15]`
    /// copies at `mouse + (1, 1)` tinted `MouseBorderColor`, then the white
    /// `Cursors[15]` at `mouse + (2, 2)`.
    #[test]
    fn the_gamepad_non_smart_arm_draws_four_cursor_15_rings_and_the_white_main() {
        let lk = gamepad_lookups();
        let s = gamepad_cursor_sprites(
            &lk,
            Vec2::new(50.0, 20.0),
            1.0,
            [64, 64, 64, 64],
            false,
            false,
            1.0,
            Vec2::ZERO,
            0.0,
        );
        assert_eq!(s.len(), 5, "four ring copies + the main cursor");
        for (i, ring) in s[..4].iter().enumerate() {
            // Cursors[15] whole sheet (0,0,40,20): uv [0,0,0.4,0.2]; at
            // mouse + (1, 1) with origin Size()/2 scaled 1.1 -> top-left
            // (51 - 22, 21 - 11) = (29, 10), size (44, 22).
            assert_eq!(ring.pos, [29.0, 10.0], "ring {i} top-left");
            assert_eq!(ring.size, [44.0, 22.0], "ring {i} size");
            assert_eq!(ring.uv, [0.0, 0.0, 0.4, 0.2], "ring {i} sheet");
            assert_eq!(ring.tint, [64.0 / 255.0; 4], "ring {i} MouseBorderColor");
            assert_eq!(ring.rot, 0.0);
        }
        let main = s[4];
        // Cursors[15] at mouse + (2, 2) = (52, 22), origin (20, 10) -> (32, 12).
        assert_eq!(main.pos, [32.0, 12.0]);
        assert_eq!(main.size, [40.0, 20.0]);
        assert_eq!(main.uv, [0.0, 0.0, 0.4, 0.2]);
        assert_eq!(main.tint, [1.0, 1.0, 1.0, 1.0], "pure White, no alpha dimming");
        assert_eq!(main.rot, 0.0);
    }

    /// `Main.DrawCursor`'s smart gamepad arms (`Main.cs:49359-49380`) plus the
    /// gamepad `DrawThickCursor` ring (`:49450-49469`): `Cursors[13].Frame(2,
    /// 1, 0)` for the four ring copies and the arrow, the rotated `Cursors[17]`
    /// pointer at the mouse, and `GamepadCursorAlpha` dimming.
    #[test]
    fn the_gamepad_smart_arm_draws_cursor_13_ring_and_arrow_and_the_rotated_cursor_17_pointer() {
        let lk = gamepad_lookups();
        // `smart = true`, `flag = false`, GamepadCursorAlpha = 0.5, the
        // smart-select pointer at (60, 30) — far from the mouse (50, 20), so
        // `Main.cs:49346-49358` swaps: t = pointer, t2 = mouse, flag2 on.
        let s = gamepad_cursor_sprites(
            &lk,
            Vec2::new(50.0, 20.0),
            1.0,
            [64, 64, 64, 64],
            true,
            false,
            0.5,
            Vec2::new(60.0, 30.0),
            1.0,
        );
        assert_eq!(
            s.len(),
            6,
            "4 Cursor_13 rings + the Cursor_17 pointer + the Cursor_13 arrow"
        );
        // Ring (`Main.cs:49452-49460`): Cursors[13].Frame(2, 1, 0) = the left
        // half of the 40x20 sheet (0,30) -> (0, 30, 20, 20), uv
        // [0, 0.3, 0.2, 0.5] (`Utils.cs:1381-1386`, no padding); origin
        // Frame.Size()/2 = (10, 10) scaled 1.1 -> top-left (51 - 11, 21 - 11)
        // = (40, 10), size (22, 22). `mouseBorderColor *= GamepadCursorAlpha`
        // sits inside the C# loop (`:49459`), so each copy truncates the
        // previous bytes again: 64 -> 32 -> 16 -> 8 -> 4.
        for (i, ring) in s[..4].iter().enumerate() {
            assert_eq!(ring.uv, [0.0, 0.3, 0.2, 0.5], "ring {i} frame");
            assert_eq!(ring.pos, [40.0, 10.0], "ring {i} top-left");
            assert_eq!(ring.size, [22.0, 22.0], "ring {i} size");
            let byte = 64u8 >> (i + 1);
            assert_eq!(ring.tint, [byte as f32 / 255.0; 4], "ring {i} tint");
            assert_eq!(ring.rot, 0.0);
        }
        // Pointer (`Main.cs:49360-49366`): Cursors[17] whole sheet (0,60,20,20)
        // uv [0, 0.6, 0.2, 0.8], at t2 + bonus = mouse + (2, 2) = (52, 22),
        // origin Size()/2 = (10, 10), rotation PI/2 * 1.0, tint
        // White * 0.5 -> byte (byte)(255 * 0.5) = 127.
        let ptr = s[4];
        assert_eq!(ptr.uv, [0.0, 0.6, 0.2, 0.8]);
        assert_eq!(ptr.size, [20.0, 20.0]);
        assert_eq!(ptr.tint, [127.0 / 255.0; 4]);
        assert!((ptr.rot - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        // top-left = anchor - R(rot) * origin; at rot = PI/2 the pivot
        // (10, 10) rotates onto the anchor (52, 22) from (62, 12).
        assert!((ptr.pos[0] - 62.0).abs() < 1e-4, "pointer x {}", ptr.pos[0]);
        assert!((ptr.pos[1] - 12.0).abs() < 1e-4, "pointer y {}", ptr.pos[1]);
        // Arrow (`Main.cs:49368-49373`): Cursors[13].Frame(2, 1, 0) at
        // t + bonus = pointer (60, 30) + (2, 2) = (62, 32), origin (10, 10),
        // top-left (52, 22); tint White * 0.5 * num 0.3: byte 127 then
        // (byte)(127 * 0.3 = 38.1) = 38.
        let arrow = s[5];
        assert_eq!(arrow.uv, [0.0, 0.3, 0.2, 0.5]);
        assert_eq!(arrow.pos, [52.0, 22.0]);
        assert_eq!(arrow.size, [20.0, 20.0]);
        assert_eq!(arrow.tint, [38.0 / 255.0; 4]);
        assert_eq!(arrow.rot, 0.0);
    }

    /// `Main.DrawCursor`'s gamepad fallbacks: a smart-select pointer within
    /// 1 px of the mouse (`:49350-49353`) turns the pointer off and keeps
    /// `num = 1`; `flag` (`UILinkPointNavigator.Available && !InBuildingMode`,
    /// `:49336`) makes both smart arms fall back to `Cursors[15]` (`:49368`,
    /// `:49452`) while the pointer still draws (`flag2 = smart`, `:49345`).
    #[test]
    fn the_gamepad_smart_arms_stand_down_for_a_ui_link_point_or_a_pointer_on_the_mouse() {
        let lk = gamepad_lookups();
        // Transparent border: no ring (`:49472` returns Vector2.Zero).
        let s = gamepad_cursor_sprites(
            &lk,
            Vec2::new(50.0, 20.0),
            1.0,
            [0, 0, 0, 0],
            true,
            false,
            0.5,
            Vec2::new(50.5, 20.0),
            3.0,
        );
        assert_eq!(s.len(), 1, "no ring, no pointer");
        assert_eq!(s[0].uv, [0.0, 0.3, 0.2, 0.5]);
        assert_eq!(s[0].pos, [40.0, 10.0], "mouse + 0, origin (10, 10)");
        assert_eq!(s[0].size, [20.0, 20.0]);
        assert_eq!(s[0].tint, [127.0 / 255.0; 4], "num = 1 without the pointer");
        assert_eq!(s[0].rot, 0.0);

        let s = gamepad_cursor_sprites(
            &lk,
            Vec2::new(50.0, 20.0),
            1.0,
            [64, 64, 64, 64],
            true,
            true,
            0.5,
            Vec2::new(60.0, 30.0),
            2.0,
        );
        assert_eq!(
            s.len(),
            6,
            "4 Cursor_15 rings + the pointer + the white Cursor_15"
        );
        for ring in &s[..4] {
            assert_eq!(ring.uv, [0.0, 0.0, 0.4, 0.2]);
            assert_eq!(ring.pos, [29.0, 10.0]);
            assert_eq!(
                ring.tint,
                [64.0 / 255.0; 4],
                "the plain ring is not dimmed by GamepadCursorAlpha"
            );
        }
        assert_eq!(
            s[4].uv,
            [0.0, 0.6, 0.2, 0.8],
            "the Cursors[17] pointer still draws under flag"
        );
        assert!((s[4].rot - std::f32::consts::PI).abs() < 1e-5, "PI/2 * 2.0");
        assert_eq!(s[5].uv, [0.0, 0.0, 0.4, 0.2], "fallback main is Cursors[15]");
        assert_eq!(s[5].pos, [32.0, 12.0], "at the raw mouse + (2, 2)");
        assert_eq!(s[5].tint, [1.0, 1.0, 1.0, 1.0]);
    }

    /// `Main.cs:49343-49358`: `t` starts at the mouse and `t2` at the pointer.
    /// Without `smart` neither moves; a pointer within 1 px of the mouse turns
    /// `flag2` off without a swap; beyond 1 px they swap so `t` is the pointer.
    #[test]
    fn gamepad_smart_pointer_swaps_the_pointer_and_mouse_beyond_one_pixel() {
        let mouse = Vec2::new(5.0, 6.0);
        assert_eq!(
            gamepad_smart_pointer(mouse, false, Vec2::new(9.0, 9.0)),
            (mouse, Vec2::ZERO, false)
        );
        assert_eq!(
            gamepad_smart_pointer(
                Vec2::new(5.0, 5.0),
                true,
                Vec2::new(5.0, 5.5)
            ),
            (Vec2::new(5.0, 5.0), Vec2::new(5.0, 5.5), false)
        );
        assert_eq!(
            gamepad_smart_pointer(mouse, true, Vec2::new(8.0, 9.0)),
            (Vec2::new(8.0, 9.0), mouse, true)
        );
    }
}
