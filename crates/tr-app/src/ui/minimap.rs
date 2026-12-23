//! The minimap frame chrome: the `MinimapFrame` / `MinimapFrameManager` port
//! (`GameContent/UI/Minimap/`) — the geometry table of the nine vanilla frame
//! styles, the zoom-button hitboxes, the anchor / `Main.mH` maths around them
//! and the two draw passes (`DrawBackground` under the tile pass, the frame +
//! hover-sheet foreground above it).
//!
//! Sheet sizes are never hard-coded — the port reads `SheetRect::width/height`
//! from the decoded sheets exactly like `Button.Size` reads the texture
//! (`MinimapFrame.cs:24`); the only pixel literals here are C# ones.

use crate::assets;
use super::color;
use tr_render::SpriteRenderer;

/// One entry of `MinimapFrameManager.PopulateOptionsAndLoadContent`
/// (`MinimapFrameManager.cs:32-42`), in dictionary insertion order (= the
/// `CycleSelection` cycle order — `CycleSelection` picks the entry *preceding*
/// the active one, wrapping to `.Last()`, `SelectionHolder.cs:49-66`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameStyle {
    /// `CreateAndAdd`'s 1st arg; also the `MinimapFrame` config-key value.
    pub name: &'static str,
    /// 2nd arg -> `MinimapFrame._frameOffset`.
    pub frame_offset: [f32; 2],
    /// 3rd arg: the reset button, raw frame-relative px.
    pub reset: [f32; 2],
    /// 4th arg: the zoom-in button.
    pub zoom_in: [f32; 2],
    /// 5th arg: the zoom-out button.
    pub zoom_out: [f32; 2],
}

/// The nine styles in `CreateAndAdd` order (`MinimapFrameManager.cs:34-42`).
/// `Default`'s raw button positions are the source's `(148f + num, 234f + num2)`
/// forms with `num = 2f`, `num2 = 6f` (`:32-33`), evaluated.
pub static FRAME_STYLES: [FrameStyle; 9] = [
    FrameStyle {
        name: "Default",
        frame_offset: [-8.0, -15.0],
        reset: [150.0, 240.0],
        zoom_in: [202.0, 240.0],
        zoom_out: [176.0, 240.0],
    }, // `MinimapFrameManager.cs:34` (148+2, 234+6)
    FrameStyle {
        name: "Golden",
        frame_offset: [-10.0, -10.0],
        reset: [136.0, 248.0],
        zoom_in: [96.0, 248.0],
        zoom_out: [116.0, 248.0],
    }, // `:35`
    FrameStyle {
        name: "Remix",
        frame_offset: [-10.0, -10.0],
        reset: [200.0, 234.0],
        zoom_in: [148.0, 234.0],
        zoom_out: [174.0, 234.0],
    }, // `:36`
    FrameStyle {
        name: "Sticks",
        frame_offset: [-10.0, -10.0],
        reset: [148.0, 234.0],
        zoom_in: [200.0, 234.0],
        zoom_out: [174.0, 234.0],
    }, // `:37`
    FrameStyle {
        name: "StoneGold",
        frame_offset: [-15.0, -15.0],
        reset: [220.0, 244.0],
        zoom_in: [244.0, 188.0],
        zoom_out: [244.0, 216.0],
    }, // `:38`
    FrameStyle {
        name: "TwigLeaf",
        frame_offset: [-20.0, -20.0],
        reset: [206.0, 242.0],
        zoom_in: [162.0, 242.0],
        zoom_out: [184.0, 242.0],
    }, // `:39`
    FrameStyle {
        name: "Leaf",
        frame_offset: [-20.0, -20.0],
        reset: [212.0, 244.0],
        zoom_in: [168.0, 246.0],
        zoom_out: [190.0, 246.0],
    }, // `:40`
    FrameStyle {
        name: "Retro",
        frame_offset: [-10.0, -10.0],
        reset: [150.0, 236.0],
        zoom_in: [202.0, 236.0],
        zoom_out: [176.0, 236.0],
    }, // `:41`
    FrameStyle {
        name: "Valkyrie",
        frame_offset: [-10.0, -10.0],
        reset: [154.0, 242.0],
        zoom_in: [206.0, 240.0],
        zoom_out: [180.0, 244.0],
    }, // `:42`
];

/// Button list index order = the source's draw/hit-test order
/// (`MinimapFrame.cs:189-191,197-208`): zoom-in, zoom-out, reset.
pub const BUTTON_ZOOM_IN: usize = 0;
/// `MinimapFrame.cs:190,201`.
pub const BUTTON_ZOOM_OUT: usize = 1;
/// `MinimapFrame.cs:191,205`.
pub const BUTTON_RESET: usize = 2;

/// One of the three frame buttons, resolved by `button_under_mouse`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinimapButton {
    ZoomIn,
    ZoomOut,
    Reset,
}

/// `MinimapFrameManager.Configuration_OnLoad` (`:13`): config key with fallback
/// `"Default"`; unknown names fall back to index 0 (`SetActiveFrame(string)`
/// misses -> `Options.Values.First()`, `SelectionHolder.cs:73-81`).
pub fn style_index(name: &str) -> usize {
    FRAME_STYLES
        .iter()
        .position(|s| s.name == name)
        .unwrap_or(0)
}

/// `Main.UpdateMinimapAnchors` (`Main.cs:56767-56777`, assignments `:56775-56776`):
/// `(52 + (int)(240f * MapScale), 90)`. (`:56771-56774` are dead overwrites.)
pub fn minimap_anchor(map_scale: f32) -> (i32, i32) {
    (
        // `Main._minimapTopRightAnchorOffsetTowardsLeft = 52 + (int)(240f * Main.MapScale);`
        52 + (240.0f32 * map_scale) as i32,
        // `Main._minimapTopRightAnchorOffsetTowardsBottom = 90;`
        90,
    )
}

/// `Main.cs:57024-57027`: the panel origin in the minimap's **transform space** —
/// `miniMapX = screenWidth - anchorLeft` / `miniMapY = anchorBottom` (`:57024-57025`,
/// the anchor from [`minimap_anchor`]) divided by `1 / MapScale` (`:57026-57027`),
/// because the whole pass draws inside `Matrix.CreateScale(Main.MapScale)`
/// (`Main.cs:56815-56822,56833-56836`). The port has no transform matrix, so the callers
/// multiply the raw positions and sizes by `map_scale` on the way to the screen:
/// divide here, scale there. Both `(int)` truncations happen in this space, before
/// the multiply, exactly as the source's.
pub fn minimap_origin_raw(screen: glam::Vec2, map_scale: f32) -> [f32; 2] {
    let (left, bottom) = minimap_anchor(map_scale);
    // `Main.miniMapX = (int)((float)Main.miniMapX * num16);` / `miniMapY` (`:57026-57027`).
    [
        ((screen.x - left as f32) * (1.0 / map_scale)) as i32 as f32,
        (bottom as f32 * (1.0 / map_scale)) as i32 as f32,
    ]
}

/// `Main.cs:57062-57064`: `DrawTo` position = origin + (-6 + 10, -6 + 10) — this is
/// what `MinimapFrameManager.MinimapPosition` is set to (`MinimapFrameManager.cs:54`).
/// Transform space, like [`minimap_origin_raw`]; the draw passes scale it.
pub fn draw_to_position(origin: [f32; 2]) -> [f32; 2] {
    [
        origin[0] - 6.0 + 10.0, // `num3 - 6f + 10f`
        origin[1] - 6.0 + 10.0, // `num4 - 6f + 10f`
    ]
}

/// `Main.cs:56815-56822,56833-56836`: the minimap batch transform
/// `Matrix.CreateScale(Main.MapScale)` — every position and size the minimap
/// passes draw (the backdrop rect, the frame sheet, the button sheets) is
/// multiplied by it. The port has no transform matrix, so the two draw passes
/// apply it here, once, with one citation.
pub fn scale_rect(rect: [f32; 4], map_scale: f32) -> [f32; 4] {
    [
        rect[0] * map_scale,
        rect[1] * map_scale,
        rect[2] * map_scale,
        rect[3] * map_scale,
    ]
}

/// `MinimapFrame.cs:81-91`: `MinimapPosition + _frameOffset`.
pub fn frame_position(minimap_pos: [f32; 2], style: &FrameStyle) -> [f32; 2] {
    [
        minimap_pos[0] + style.frame_offset[0],
        minimap_pos[1] + style.frame_offset[1],
    ]
}

/// `MinimapFrame.cs:182`:
/// `[(int)MinimapPosition.X - 6, (int)MinimapPosition.Y - 6, 244, 244]`.
pub fn backdrop_rect(minimap_pos: [f32; 2]) -> [f32; 4] {
    [
        (minimap_pos[0] as i32 - 6) as f32, // `(int)this.MinimapPosition.X - 6`
        (minimap_pos[1] as i32 - 6) as f32, // `(int)this.MinimapPosition.Y - 6`
        244.0,                              // the C# literal (the 240 panel + 2 * 4)
        244.0,
    ]
}

/// `MinimapFrame.cs:46-56`: `(center, half_extent)` of one button whose
/// top-left is `button_pos + frame_pos` and whose sheet size is `size`.
/// `half_extent = Max(size, (22, 22)) * 0.5` (the 22 is the C# literal).
pub fn button_hitbox(
    button_pos: [f32; 2],
    frame_pos: [f32; 2],
    size: [f32; 2],
) -> ([f32; 2], [f32; 2]) {
    let center = [
        // `this._position + parentPosition + this.Size * 0.5f` (`:48`)
        button_pos[0] + frame_pos[0] + size[0] * 0.5,
        button_pos[1] + frame_pos[1] + size[1] * 0.5,
    ];
    let half_extent = [
        // `Vector2.Max(this.Size, new Vector2(22f, 22f)) * 0.5f` (`:49`)
        size[0].max(22.0) * 0.5,
        size[1].max(22.0) * 0.5,
    ];
    (center, half_extent)
}

/// `MinimapFrame.GetButtonUnderMouse` (`:194-210`): the pointer against each
/// hitbox in the source's order (zoom-in, zoom-out, reset); `None` outside.
/// `sizes` is indexed by `BUTTON_*`; `[0, 0]` = sheet missing (the 22 px floor
/// of `:49` still applies, and nothing draws).
pub fn button_under_mouse(
    mouse: glam::Vec2,
    frame_pos: [f32; 2],
    style: &FrameStyle,
    sizes: [[f32; 2]; 3], // indexed by BUTTON_*; `[0,0]` = sheet missing
) -> Option<MinimapButton> {
    for (index, button, pos) in [
        (BUTTON_ZOOM_IN, MinimapButton::ZoomIn, style.zoom_in),
        (BUTTON_ZOOM_OUT, MinimapButton::ZoomOut, style.zoom_out),
        (BUTTON_RESET, MinimapButton::Reset, style.reset),
    ] {
        let (center, half) = button_hitbox(pos, frame_pos, sizes[index]);
        // `Math.Abs(vector3.X) < vector2.X && Math.Abs(vector3.Y) < vector2.Y`
        // (`:50-55`, strict on both axes).
        if (mouse.x - center[0]).abs() < half[0] && (mouse.y - center[1]).abs() < half[1] {
            return Some(button);
        }
    }
    None
}

/// `MinimapFrame.cs:59`.
pub const DEFAULT_ZOOM: f32 = 1.05;
/// `MinimapFrame.cs:61`.
pub const ZOOM_OUT_MULTIPLIER: f32 = 0.975;
/// `MinimapFrame.cs:63`.
pub const ZOOM_IN_MULTIPLIER: f32 = 1.025;

/// `Main.cs:57031-57038`: `DrawMap` clamps `mapMinimapScale` into `0.2..3` and
/// writes the clamped value back into the field every drawn frame.
pub fn clamp_minimap_scale(scale: f32) -> f32 {
    scale.clamp(0.2, 3.0)
}

// ---------------------------------------------------------------------------
// The input side — `MinimapFrame.Update` (`MinimapFrame.cs:138-177`)
// ---------------------------------------------------------------------------

/// `MinimapFrame.Update` (`MinimapFrame.cs:138-177`) minus the draw: which
/// button `mouse` is over (already pure in `button_under_mouse`) and what a
/// click does. `Hover(b)` mirrors the highlight (`buttonUnderMouse.IsHighlighted
/// = true`, `:163`); `Click(b)` implies it too (`:163` runs before `:171`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MinimapAction {
    None,
    Hover(MinimapButton),
    Click(MinimapButton),
}

/// `mouse_down` is the *held* state (`Main.mouseLeft`): `Update` runs every
/// frame and `if (Main.mouseLeft) buttonUnderMouse.Click()` re-fires while the
/// button is down (`MinimapFrame.cs:169-171`), so holding zoom-in multiplies the
/// scale per frame until the `0.2..3` clamp catches it. The source's early-out
/// `buttonUnderMouse == null || PlayerInput.IgnoreMouseInterface ||
/// Main.LocalPlayer.controlTorch` (`:158-161`) runs before `IsHighlighted`/
/// `mouseInterface`/`Click`: `handle_minimap_clicks` applies the
/// `IgnoreMouseInterface`/`controlTorch` arm before calling here
/// (`app/clicks.rs:2309-2342`), and [`update_suppressed`] folds the same gate
/// into this pure pass.
pub fn update(
    mouse: glam::Vec2,
    frame_pos: [f32; 2],
    style: &FrameStyle,
    sizes: [[f32; 2]; 3],
    mouse_down: bool,
) -> MinimapAction {
    update_suppressed(mouse, frame_pos, style, sizes, mouse_down, false)
}

/// [`update`] with the `MinimapFrame.cs:158-161` early-out exposed:
/// `suppressed` is `PlayerInput.IgnoreMouseInterface || Main.LocalPlayer.controlTorch`
/// (`MinimapFrame.cs:158`; `PlayerInput.cs:406-420`). When it holds, `Update`
/// returns before `buttonUnderMouse.IsHighlighted`/`mouseInterface`/`Click`
/// (`:163-171`) — no hover, cue or zoom fires; the caller clears the highlight
/// latch as `:154-156` does.
pub fn update_suppressed(
    mouse: glam::Vec2,
    frame_pos: [f32; 2],
    style: &FrameStyle,
    sizes: [[f32; 2]; 3],
    mouse_down: bool,
    suppressed: bool,
) -> MinimapAction {
    if suppressed {
        return MinimapAction::None; // `:158-161` early return
    }
    // `GetButtonUnderMouse` (`:157,194-210`); no button -> return (`:158-161`).
    match button_under_mouse(mouse, frame_pos, style, sizes) {
        None => MinimapAction::None,
        // `buttonUnderMouse.IsHighlighted = true` (`:163`); the click fires for
        // as long as the button is held (`:169-171`).
        Some(button) if mouse_down => MinimapAction::Click(button),
        Some(button) => MinimapAction::Hover(button),
    }
}

/// The zoom handlers (`MinimapFrame.cs:107-136`) applied to the minimap scale
/// (`Main.mapMinimapScale`): `ResetZoom` pins `1.05` (`:109`), `ZoomInButton`
/// multiplies by `1.025` (`:122`), `ZoomOutButton` by `0.975` (`:135`). These
/// pure handlers return the raw product; C# `Main.DrawMap` then writes the
/// `0.2..3` clamp back into `mapMinimapScale` on every drawn frame
/// (`Main.cs:57031-57038`) — the port mirrors that in
/// `App::update_minimap_zoom_keys` (`app/mod.rs`). `Hover`/`None` are no-ops.
pub fn apply(action: MinimapAction, scale: &mut f32) {
    match action {
        MinimapAction::None | MinimapAction::Hover(_) => {}
        MinimapAction::Click(MinimapButton::Reset) => {
            *scale = DEFAULT_ZOOM;
        }
        MinimapAction::Click(MinimapButton::ZoomIn) => {
            *scale *= ZOOM_IN_MULTIPLIER;
        }
        MinimapAction::Click(MinimapButton::ZoomOut) => {
            *scale *= ZOOM_OUT_MULTIPLIER;
        }
    }
}

/// The keyboard zoom rows (`Player.cs:25076-25098`, minimap branch
/// `:25087-25098`): while the map is NOT fullscreen and `Main.mapStyle == 1`,
/// held `MapZoomIn` (`Main.cMapZoomIn`, default `Add`) multiplies
/// `Main.mapMinimapScale` by `1.025` (`:25093`) and held `MapZoomOut`
/// (`Subtract`) by `0.975` (`:25097`), once per update — the same constants
/// as the frame buttons (`MinimapFrame.cs:61-63`). This pure helper returns
/// the raw product; `Main.DrawMap` writes the `0.2..3` clamp back into
/// `mapMinimapScale` every drawn frame (`Main.cs:57031-57038`), mirrored in
/// `App::update_minimap_zoom_keys`. Both held in one frame multiply in the
/// C#'s order (in, then out).
pub fn apply_key_zoom(zoom_in: bool, zoom_out: bool, scale: &mut f32) {
    if zoom_in {
        *scale *= ZOOM_IN_MULTIPLIER;
    }
    if zoom_out {
        *scale *= ZOOM_OUT_MULTIPLIER;
    }
}

/// `Main.RecommendedEquipmentAreaPushUp` (`Main.cs:3179-3189`): `610` when the
/// Demon Heart / master-mode accessory row can show (the port's
/// `ExtraAccessoryShow`) plus `PushEquipmentAreaUp * 30`, else `600` — the
/// `+30` row is unmodelled, so the setting stays off. K10-22.
///
/// `Main.DrawInterface_16_MapOrMinimap` (`Main.cs:46998-47026`): `mH = 0`,
/// then `if (!mapEnabled) return;` (`:47000-47004`) — a disabled map never
/// reaches the clamp; `mH = 256` only for the live minimap
/// (`!mapFullscreen && mapStyle == 1`, `:47005-47007`); then the
/// **unconditional** `PlayerInput.SetZoom_UI(); if (mH +
/// RecommendedEquipmentAreaPushUp > screenHeight) mH = screenHeight -
/// RecommendedEquipmentAreaPushUp;` (`:47021-47025`). Because it is
/// unconditional, the `mH == 0` branch (fullscreen map, or `mapStyle != 1`)
/// is clamped too: at the 600 pt logical floor with the 610 push-up that is
/// `mH = -10`, exactly as the C#.
pub fn main_m_h_with_map_enabled(
    map_enabled: bool,
    minimap_live: bool,
    screen_h: f32,
    extra_row: bool,
) -> f32 {
    if !map_enabled {
        return 0.0; // `Main.mH = 0; if (!mapEnabled) { return; }` (`Main.cs:47000-47004`)
    }
    let m_h = if minimap_live { 256.0 } else { 0.0 }; // `Main.mH = 256` (`Main.cs:47005-47007`)
    let push_up = if extra_row { 610.0 } else { 600.0 };
    // `if (mH + RecommendedEquipmentAreaPushUp > screenHeight) mH =
    // screenHeight - RecommendedEquipmentAreaPushUp;` (`Main.cs:47021-47025`).
    if m_h + push_up > screen_h {
        return screen_h - push_up;
    }
    m_h
}

// ---------------------------------------------------------------------------
// The two draw passes (`MinimapFrameManager.cs:52-62`)
// ---------------------------------------------------------------------------

/// Per-button sheet sizes for `button_under_mouse`/drawing, indexed by
/// `BUTTON_*`; `[0, 0]` where the sheet is missing (`Button.Size` reads the
/// hover texture's `Width()/Height()`, `MinimapFrame.cs:24` — so does this).
pub fn button_sizes(lookups: &assets::Lookups, style_index: usize) -> [[f32; 2]; 3] {
    let mut sizes = [[0.0f32; 2]; 3];
    if let Some(row) = lookups.minimap_buttons.get(style_index) {
        for (slot, sheet) in sizes.iter_mut().zip(row) {
            if let Some(rect) = sheet {
                *slot = [rect.width as f32, rect.height as f32];
            }
        }
    }
    sizes
}

/// `MinimapFrameManager.DrawTo` + `MinimapFrame.DrawBackground`
/// (`MinimapFrameManager.cs:52-57`, `MinimapFrame.cs:179-183`): the black
/// backdrop `Rectangle((int)MinimapPosition - 6, 244, 244)` tinted
/// `Color.Black * Main.mapMinimapAlpha`, drawn over `white_uv` (the port's
/// `TextureAssets.MagicPixel` stand-in) through `push_map_back_sprite` so it
/// lands **under** the tile pass (`push_map_sprite`): the renderer's fixed
/// order is `back → world → map_back → map → ui`. A backdrop pushed as a ui
/// sprite would paint over the tiles.
///
/// `map_scale` is `Main.MapScale`: the backdrop is drawn inside
/// `Matrix.CreateScale(Main.MapScale)` (`Main.cs:56815-56822,56833-56836`), so the port
/// scales the raw rect (position and size) by it on the way to the screen.
///
/// `lookups` is carried for signature parity with the other passes; the
/// backdrop itself needs no sheet (`MagicPixel` is built into the renderer).
pub fn draw_background(
    r: &mut SpriteRenderer,
    _lookups: &assets::Lookups,
    minimap_pos: [f32; 2],
    map_minimap_alpha: f32, // 1.0 (`Main.cs:916`); clamp `Main.cs:57039-57046`
    map_scale: f32,
) {
    let rect = backdrop_rect(minimap_pos); // `MinimapFrame.cs:181-182`
    let rect = scale_rect(rect, map_scale);
    // `Color.Black * Main.mapMinimapAlpha` (`:182`); `Color.Black` = (0,0,0,255).
    let black = color::tint(color::mul([0, 0, 0, 255], map_minimap_alpha));
    r.push_map_back_sprite([rect[0], rect[1]], [rect[2], rect[3]], r.white_uv(), black);
}

/// `MinimapFrame.DrawForeground` (`MinimapFrame.cs:185-192`): the frame sheet
/// whole (no 9-slice) at `FramePosition` = `MinimapPosition + _frameOffset`
/// (`:81-91`) in `Color.White`, then the one hovered button's hover sheet at
/// `this._position + parentPosition` (`Button.Draw`, `:38-44`) — at most one
/// is highlighted (`GetButtonUnderMouse` returns the first hit, `:194-210`).
/// Missing sheets draw nothing (`Lookups::default()`), like every other UI pass.
///
/// `map_scale` is `Main.MapScale`: like the backdrop, the foreground batch runs
/// inside `Matrix.CreateScale(Main.MapScale)` (`Main.cs:56815-56822,56833-56836`), so every
/// position and size below is scaled by it on the way to the screen.
pub fn draw_foreground(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    style_index: usize,
    minimap_pos: [f32; 2],
    hover: Option<MinimapButton>,
    map_scale: f32,
) {
    let Some(style) = FRAME_STYLES.get(style_index) else {
        return;
    };
    let frame_pos = frame_position(minimap_pos, style);
    // `spriteBatch.Draw(this._frameTexture.Value, this.FramePosition, Color.White)`
    // (`MinimapFrame.cs:187`).
    let frame = lookups
        .minimap_frames
        .get(style_index)
        .and_then(|f| f.as_ref());
    if let Some(rect) = frame {
        if let Some(uv) = lookups.hud_uv(Some(rect)) {
            let scaled = scale_rect(
                [frame_pos[0], frame_pos[1], rect.width as f32, rect.height as f32],
                map_scale,
            );
            r.push_ui_sprite([scaled[0], scaled[1]], [scaled[2], scaled[3]], uv, [1.0; 4]);
        }
    }
    // `Button.Draw` (`MinimapFrame.cs:38-44`): the hover sheet only while
    // `IsHighlighted`, top-left `_position + parentPosition` (`:40`).
    let Some(button) = hover else {
        return;
    };
    let (index, raw_pos) = match button {
        MinimapButton::ZoomIn => (BUTTON_ZOOM_IN, style.zoom_in),
        MinimapButton::ZoomOut => (BUTTON_ZOOM_OUT, style.zoom_out),
        MinimapButton::Reset => (BUTTON_RESET, style.reset),
    };
    let sheet = lookups
        .minimap_buttons
        .get(style_index)
        .and_then(|row| row.get(index))
        .and_then(|s| s.as_ref());
    if let Some(rect) = sheet {
        if let Some(uv) = lookups.hud_uv(Some(rect)) {
            let scaled = scale_rect(
                [
                    raw_pos[0] + frame_pos[0],
                    raw_pos[1] + frame_pos[1],
                    rect.width as f32,
                    rect.height as f32,
                ],
                map_scale,
            );
            r.push_ui_sprite([scaled[0], scaled[1]], [scaled[2], scaled[3]], uv, [1.0; 4]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    // Oracles from `MinimapFrameManager.cs:32-42`, `MinimapFrame.cs:24-210`,
    // `Main.cs:45771-45798`, `Main.cs:56767-56777`, `Main.cs:57019-57065` and
    // the whole-UI P4 plan's Task 1 test table — never from this code.

    #[test]
    fn frame_styles_match_the_source_table() {
        let expected: [(&str, [f32; 2], [f32; 2], [f32; 2], [f32; 2]); 9] = [
            // (name, frame_offset, reset, zoom_in, zoom_out).
            ("Default", [-8.0, -15.0], [150.0, 240.0], [202.0, 240.0], [176.0, 240.0]), // :25
            ("Golden", [-10.0, -10.0], [136.0, 248.0], [96.0, 248.0], [116.0, 248.0]), // :26
            ("Remix", [-10.0, -10.0], [200.0, 234.0], [148.0, 234.0], [174.0, 234.0]), // :27
            ("Sticks", [-10.0, -10.0], [148.0, 234.0], [200.0, 234.0], [174.0, 234.0]), // :28
            ("StoneGold", [-15.0, -15.0], [220.0, 244.0], [244.0, 188.0], [244.0, 216.0]), // :29
            ("TwigLeaf", [-20.0, -20.0], [206.0, 242.0], [162.0, 242.0], [184.0, 242.0]), // :30
            ("Leaf", [-20.0, -20.0], [212.0, 244.0], [168.0, 246.0], [190.0, 246.0]), // :31
            ("Retro", [-10.0, -10.0], [150.0, 236.0], [202.0, 236.0], [176.0, 236.0]), // :32
            ("Valkyrie", [-10.0, -10.0], [154.0, 242.0], [206.0, 240.0], [180.0, 244.0]), // :33
        ];
        assert_eq!(FRAME_STYLES.len(), expected.len());
        for (style, (name, frame_offset, reset, zoom_in, zoom_out)) in
            FRAME_STYLES.iter().zip(expected)
        {
            assert_eq!(style.name, name);
            assert_eq!(style.frame_offset, frame_offset, "{name}: frame_offset");
            assert_eq!(style.reset, reset, "{name}: reset");
            assert_eq!(style.zoom_in, zoom_in, "{name}: zoom_in");
            assert_eq!(style.zoom_out, zoom_out, "{name}: zoom_out");
        }
    }

    #[test]
    fn anchors_origin_and_draw_to_match_the_reference_frame() {
        // `Main.cs:56775-56776` at MapScale = 1 and the slider floor 0.5.
        assert_eq!(minimap_anchor(1.0), (292, 90));
        assert_eq!(minimap_anchor(0.5).0, 172);
        // `Main.cs:57024-57025` at 1600x900, MapScale = 1 (the divide by
        // `1 / MapScale` of `:57026-57027` is the identity here).
        let origin = minimap_origin_raw(Vec2::new(1600.0, 900.0), 1.0);
        assert_eq!(origin, [1308.0, 90.0]);
        // `Main.cs:57062-57064`: `num3 - 6f + 10f` / `num4 - 6f + 10f`.
        assert_eq!(draw_to_position(origin), [1312.0, 94.0]);
    }

    /// DW-4.2: `Main.cs:57026-57027` — the origin lives in the transform space
    /// of `Matrix.CreateScale(Main.MapScale)` (`Main.cs:56815-56822,56833-56836`), so it is
    /// the screen anchor divided by the scale; the two clamp bounds
    /// (`Main.cs:4751`) and a wide screen agree with the source's arithmetic.
    #[test]
    fn minimap_origin_raw_divides_by_map_scale() {
        // `1600 - 292 = 1308` / 1 and `90 / 1`.
        assert_eq!(minimap_origin_raw(Vec2::new(1600.0, 900.0), 1.0), [1308.0, 90.0]);
        // Scale 0.5: anchor 172 -> `(1600 - 172) * 2`, `90 * 2`; both `(int)`-truncated.
        assert_eq!(minimap_origin_raw(Vec2::new(1600.0, 900.0), 0.5), [2856.0, 180.0]);
        // The visible panel edge is `raw * map_scale` = the screen anchor.
        let raw = minimap_origin_raw(Vec2::new(1920.0, 1080.0), 0.5);
        assert_eq!(raw[0] * 0.5, 1920.0 - 172.0);
        assert_eq!(raw[1] * 0.5, 90.0);
        // A 1280 screen at the default scale stays the old hardcode's value.
        assert_eq!(minimap_origin_raw(Vec2::new(1280.0, 720.0), 1.0), [988.0, 90.0]);
    }

    /// DW-4.2: `Main.cs:56815-56822,56833-56836` — the backdrop, the frame sheet and the
    /// button hitboxes are all drawn inside the `Matrix.CreateScale(Main.MapScale)`
    /// batch, so their sizes and offsets scale by it while their raw geometry (and
    /// therefore the hit test, fed the pointer divided by the scale,
    /// `Main.cs:57028-57029`) stays where the source puts it.
    #[test]
    fn minimap_panel_scale_applies_to_every_size() {
        let screen = Vec2::new(1600.0, 900.0);
        let style = &FRAME_STYLES[style_index("Default")];
        for map_scale in [1.0f32, 0.5] {
            let raw = draw_to_position(minimap_origin_raw(screen, map_scale));
            // `MinimapFrame.cs:181-183`: the 244x244 backdrop, raw then scaled.
            let raw_bg = backdrop_rect(raw);
            let bg = scale_rect(raw_bg, map_scale);
            assert_eq!(bg[2], 244.0 * map_scale);
            assert_eq!(bg[3], 244.0 * map_scale);
            // The position rides the same transform: the raw top-left, scaled.
            assert_eq!(bg[0], raw_bg[0] * map_scale);
            assert_eq!(bg[1], raw_bg[1] * map_scale);
            // The frame sheet and the hovered button sheets scale the same way
            // (`MinimapFrame.cs:187`, `:38-44`): a 244x244 sheet is 122x122 at the
            // floor, and the `_frameOffset` (-8, -15) rides the transform too.
            let frame_pos = frame_position(raw, style);
            let frame = scale_rect([frame_pos[0], frame_pos[1], 244.0, 244.0], map_scale);
            assert_eq!(frame[2], 244.0 * map_scale);
            assert_eq!(frame[0], frame_pos[0] * map_scale);
            assert_eq!(frame[1], frame_pos[1] * map_scale);
            // The hit test stays in raw space: a pointer on the *visible* button
            // centre resolves once it is divided by the scale.
            let sizes = [[18.0, 18.0]; 3];
            let (center, _half) = button_hitbox(style.zoom_in, frame_pos, sizes[BUTTON_ZOOM_IN]);
            let visible = [center[0] * map_scale, center[1] * map_scale];
            let pointer = Vec2::new(visible[0] / map_scale, visible[1] / map_scale);
            assert_eq!(
                button_under_mouse(pointer, frame_pos, style, sizes),
                Some(MinimapButton::ZoomIn)
            );
        }
    }

    #[test]
    fn default_frame_position_and_backdrop() {
        let style = &FRAME_STYLES[style_index("Default")];
        // `(1312, 94) + (-8, -15)` (`MinimapFrame.cs:81-91`).
        assert_eq!(frame_position([1312.0, 94.0], style), [1304.0, 79.0]);
        // `MinimapFrame.cs:182`.
        assert_eq!(backdrop_rect([1312.0, 94.0]), [1306.0, 88.0, 244.0, 244.0]);
    }

    #[test]
    fn default_buttons_abs_top_lefts_and_hitboxes() {
        let style = &FRAME_STYLES[0];
        let frame_pos = frame_position([1312.0, 94.0], style);
        assert_eq!(frame_pos, [1304.0, 79.0]);
        let sizes = [[18.0, 18.0]; 3]; // the decoded Default button sheets
        // Raw + FramePosition (`MinimapFrameManager.cs:34`).
        let abs = |p: [f32; 2]| [p[0] + frame_pos[0], p[1] + frame_pos[1]];
        assert_eq!(abs(style.reset), [1454.0, 319.0]);
        assert_eq!(abs(style.zoom_in), [1506.0, 319.0]);
        assert_eq!(abs(style.zoom_out), [1480.0, 319.0]);
        // `Max((18,18),(22,22)) * 0.5 = (11, 11)` (`MinimapFrame.cs:49`).
        for (button, pos, center) in [
            (MinimapButton::Reset, style.reset, [1463.0, 328.0]),
            (MinimapButton::ZoomIn, style.zoom_in, [1515.0, 328.0]),
            (MinimapButton::ZoomOut, style.zoom_out, [1489.0, 328.0]),
        ] {
            let (c, half) = button_hitbox(pos, frame_pos, sizes[BUTTON_ZOOM_IN]);
            assert_eq!(c, center);
            assert_eq!(half, [11.0, 11.0]);
            // The point resolves to the button; centre - (10, 10) is the last
            // inside corner; centre + 11 px on an axis is outside (strict `<`).
            assert_eq!(
                button_under_mouse(Vec2::from(center), frame_pos, style, sizes),
                Some(button)
            );
            assert_eq!(
                button_under_mouse(
                    Vec2::new(center[0] - 10.0, center[1] - 10.0),
                    frame_pos,
                    style,
                    sizes
                ),
                Some(button)
            );
            assert_eq!(
                button_under_mouse(
                    Vec2::new(center[0] + 11.0, center[1]),
                    frame_pos,
                    style,
                    sizes
                ),
                None
            );
        }
        // The plan's explicit bounds — nominal rectangles Reset
        // (1452,317)-(1474,339), ZoomIn (1504,317)-(1526,339),
        // ZoomOut (1478,317)-(1500,339). The source's test is strict `<`
        // (`:51-53`), so the edges themselves are outside; interior points
        // resolve to their button.
        assert_eq!(
            button_under_mouse(Vec2::new(1452.5, 317.5), frame_pos, style, sizes),
            Some(MinimapButton::Reset)
        );
        assert_eq!(
            button_under_mouse(Vec2::new(1473.5, 338.5), frame_pos, style, sizes),
            Some(MinimapButton::Reset)
        );
        assert_eq!(
            button_under_mouse(Vec2::new(1504.5, 317.5), frame_pos, style, sizes),
            Some(MinimapButton::ZoomIn)
        );
        assert_eq!(
            button_under_mouse(Vec2::new(1478.5, 317.5), frame_pos, style, sizes),
            Some(MinimapButton::ZoomOut)
        );
    }

    #[test]
    fn hitbox_floor_22px_applies_below_it() {
        // A Valkyrie-like synthetic size under the floor still yields the
        // (11, 11) half-extent (`MinimapFrame.cs:49`).
        let (center, half) = button_hitbox([0.0, 0.0], [0.0, 0.0], [12.0, 4.0]);
        assert_eq!(half, [11.0, 11.0]);
        assert_eq!(center, [6.0, 2.0]);
        let style = FrameStyle {
            name: "Synthetic",
            frame_offset: [0.0; 2],
            reset: [500.0, 500.0],
            zoom_in: [0.0; 2],
            zoom_out: [500.0, 500.0],
        };
        let sizes = [[12.0, 4.0]; 3];
        // 23 px right of the centre is outside (`MinimapFrame.cs:50-55`).
        assert_eq!(
            button_under_mouse(Vec2::new(6.0 + 23.0, 2.0), [0.0; 2], &style, sizes),
            None
        );
        // ... while 10.9 px right of it is inside.
        assert_eq!(
            button_under_mouse(Vec2::new(6.0 + 10.9, 2.0), [0.0; 2], &style, sizes),
            Some(MinimapButton::ZoomIn)
        );
    }

    #[test]
    fn button_under_mouse_resolves_in_the_source_order() {
        let sizes = [[22.0, 22.0]; 3];
        // A synthetic layout where the zoom-in and zoom-out hitboxes coincide:
        // the source checks zoom-in first (`MinimapFrame.cs:197-208`).
        let overlap = FrameStyle {
            name: "Synthetic",
            frame_offset: [0.0; 2],
            reset: [500.0, 500.0],
            zoom_in: [0.0; 2],
            zoom_out: [0.0; 2],
        };
        assert_eq!(
            button_under_mouse(Vec2::new(11.0, 11.0), [0.0; 2], &overlap, sizes),
            Some(MinimapButton::ZoomIn)
        );
        // A point inside only zoom-out resolves zoom-out.
        let spread = FrameStyle {
            name: "Synthetic",
            frame_offset: [0.0; 2],
            reset: [500.0, 500.0],
            zoom_in: [0.0; 2],
            zoom_out: [100.0, 0.0],
        };
        assert_eq!(
            button_under_mouse(Vec2::new(111.0, 11.0), [0.0; 2], &spread, sizes),
            Some(MinimapButton::ZoomOut)
        );
        assert_eq!(
            button_under_mouse(Vec2::new(50.0, 50.0), [0.0; 2], &spread, sizes),
            None
        );
    }

    #[test]
    fn missing_sheets_keep_the_floor_hitbox_without_panicking() {
        // `[0, 0]` sizes (a missing sheet, `Lookups::default()`): the C#
        // formula still yields the 22 px floor around the button's top-left
        // (`MinimapFrame.cs:48-49`) — no panic, and nothing would draw.
        let style = &FRAME_STYLES[0];
        let sizes = [[0.0, 0.0]; 3];
        assert_eq!(
            button_under_mouse(
                Vec2::new(1454.0 + 9.0, 319.0 + 9.0),
                [1304.0, 79.0],
                style,
                sizes
            ),
            Some(MinimapButton::Reset)
        );
    }

    #[test]
    fn zoom_maths_match_the_source_constants() {
        assert_eq!(DEFAULT_ZOOM, 1.05); // `MinimapFrame.cs:59`
        assert_eq!(ZOOM_OUT_MULTIPLIER, 0.975); // `:61`
        assert_eq!(ZOOM_IN_MULTIPLIER, 1.025); // `:63`
        // `ResetZoom` (`:107-110`), `ZoomInButton` (`:120-123`),
        // `ZoomOutButton` (`:133-136`). The products are f32 maths, so the
        // decimal oracles compare with a tolerance.
        let zoom_in = |scale: f32| scale * ZOOM_IN_MULTIPLIER;
        let zoom_out = |scale: f32| scale * ZOOM_OUT_MULTIPLIER;
        let zoom_reset = || DEFAULT_ZOOM;
        assert!((zoom_in(1.05) - 1.07625).abs() < 1e-6);
        assert!((zoom_out(1.05) - 1.02375).abs() < 1e-6);
        assert_eq!(zoom_reset(), 1.05);
        // `Main.cs:57031-57038`.
        assert_eq!(clamp_minimap_scale(0.1), 0.2);
        assert_eq!(clamp_minimap_scale(5.0), 3.0);
        assert_eq!(clamp_minimap_scale(1.05), 1.05);
    }

    #[test]
    fn style_index_resolves_config_keys_with_the_default_fallback() {
        assert_eq!(style_index("Default"), 0);
        assert_eq!(style_index("Valkyrie"), 8);
        assert_eq!(style_index("Nope"), 0); // unknown -> `Options.Values.First()`
    }

    #[test]
    fn main_m_h_truth_table() {
        // 856 <= 900: no clamp (`Main.cs:47021-47025`).
        assert_eq!(main_m_h_with_map_enabled(true, true, 900.0, false), 256.0);
        assert_eq!(main_m_h_with_map_enabled(false, false, 900.0, false), 0.0);
        // 256 + 600 > 800: `Main.mH = 800 - 600`.
        assert_eq!(main_m_h_with_map_enabled(true, true, 800.0, false), 200.0);
        // K10-22: the Demon Heart / master-mode row pushes up 610.
        assert_eq!(main_m_h_with_map_enabled(true, true, 900.0, true), 256.0);
        assert_eq!(main_m_h_with_map_enabled(true, true, 800.0, true), 190.0);
    }

    #[test]
    fn main_m_h_clamps_the_zero_branch_when_the_map_is_enabled() {
        // `mH = 0` + `if (!mapEnabled) { return; }` (`Main.cs:47000-47004`):
        // a disabled map never reaches the clamp, whatever the push-up.
        assert_eq!(main_m_h_with_map_enabled(false, false, 600.0, true), 0.0);
        // `if (!mapFullscreen && mapStyle == 1) { mH = 256; }`
        // (`Main.cs:47005-47007`): the fullscreen map / `mapStyle != 1`
        // leaves `mH` at 0, yet the clamp at `:47021-47025` is unconditional
        // — at the 600 pt logical floor with the 610 push-up C# yields -10.
        assert_eq!(main_m_h_with_map_enabled(true, false, 600.0, true), -10.0);
        // 0 + 600 <= 900 / 600: no clamp, `mH` stays 0.
        assert_eq!(main_m_h_with_map_enabled(true, false, 900.0, false), 0.0);
        assert_eq!(main_m_h_with_map_enabled(true, false, 600.0, false), 0.0);
        // The live-minimap rows keep their values through the new entry.
        assert_eq!(main_m_h_with_map_enabled(true, true, 900.0, false), 256.0);
        assert_eq!(main_m_h_with_map_enabled(true, true, 800.0, false), 200.0);
        assert_eq!(main_m_h_with_map_enabled(true, true, 800.0, true), 190.0);
    }

    #[test]
    fn button_sizes_read_the_sheet_dimensions_or_zero() {
        // `Button.Size` (`MinimapFrame.cs:24`) reads the hover texture's
        // `Width()/Height()`; the port reads the same decoded sheets. With
        // every sheet missing (`Lookups::default()`) the sentinel is `[0, 0]`
        // — the 22 px hitbox floor still applies there and nothing draws.
        assert_eq!(button_sizes(&assets::Lookups::default(), 0), [[0.0; 2]; 3]);
        assert_eq!(button_sizes(&assets::Lookups::default(), 8), [[0.0; 2]; 3]);
    }

    #[test]
    fn update_yields_none_outside_the_buttons_even_when_held() {
        // `MinimapFrame.cs:157-161`: no button under the mouse -> return before
        // any click, `Main.mouseLeft` notwithstanding.
        let style = &FRAME_STYLES[0];
        let frame_pos = frame_position([1312.0, 94.0], style);
        let sizes = [[18.0, 18.0]; 3];
        assert_eq!(
            update(
                Vec2::new(100.0, 100.0),
                frame_pos,
                style,
                sizes,
                true, // held
            ),
            MinimapAction::None
        );
    }

    #[test]
    fn update_hover_without_a_press_and_click_repeat_while_held() {
        // The Default geometry: zoom-in's centre is (1515, 328)
        // (`MinimapFrameManager.cs:34` + FramePosition (1304, 79)).
        let style = &FRAME_STYLES[0];
        let frame_pos = frame_position([1312.0, 94.0], style);
        let sizes = [[18.0, 18.0]; 3];
        let zoom_in = Vec2::new(1515.0, 328.0);
        // `buttonUnderMouse.IsHighlighted = true` (`MinimapFrame.cs:163`).
        assert_eq!(
            update(zoom_in, frame_pos, style, sizes, false),
            MinimapAction::Hover(MinimapButton::ZoomIn)
        );
        // `if (Main.mouseLeft) buttonUnderMouse.Click()` (`:169-171`) re-fires
        // every frame while held.
        assert_eq!(
            update(zoom_in, frame_pos, style, sizes, true),
            MinimapAction::Click(MinimapButton::ZoomIn)
        );
        assert_eq!(
            update(zoom_in, frame_pos, style, sizes, true),
            MinimapAction::Click(MinimapButton::ZoomIn)
        );
    }

    #[test]
    fn update_suppressed_returns_none_for_ignore_mouse_interface_and_control_torch() {
        // `MinimapFrame.cs:158-161`: `buttonUnderMouse == null ||
        // PlayerInput.IgnoreMouseInterface || Main.LocalPlayer.controlTorch`
        // returns before `IsHighlighted`/`mouseInterface`/`Click` (`:163-171`).
        let style = &FRAME_STYLES[0];
        let frame_pos = frame_position([1312.0, 94.0], style);
        let sizes = [[18.0, 18.0]; 3];
        let zoom_in = Vec2::new(1515.0, 328.0);
        // Suppressed: no hover and no click even with the button held.
        assert_eq!(
            update_suppressed(zoom_in, frame_pos, style, sizes, false, true),
            MinimapAction::None
        );
        assert_eq!(
            update_suppressed(zoom_in, frame_pos, style, sizes, true, true),
            MinimapAction::None
        );
        // Unsuppressed: the same pointer still hovers and clicks.
        assert_eq!(
            update_suppressed(zoom_in, frame_pos, style, sizes, false, false),
            MinimapAction::Hover(MinimapButton::ZoomIn)
        );
        assert_eq!(
            update_suppressed(zoom_in, frame_pos, style, sizes, true, false),
            MinimapAction::Click(MinimapButton::ZoomIn)
        );
    }

    #[test]
    fn apply_matches_the_zoom_handlers_and_clamp() {
        // `ResetZoom` (`MinimapFrame.cs:107-110`).
        let mut scale = 2.0;
        apply(MinimapAction::Click(MinimapButton::Reset), &mut scale);
        assert_eq!(scale, 1.05);
        // `ZoomInButton` (`:120-123`) returns the raw product; `Main.DrawMap`
        // writes the `Main.cs:57031-57038` clamp back into `mapMinimapScale`
        // every drawn frame (the port does this in
        // `App::update_minimap_zoom_keys`), so the stored value saturates at 3.
        let mut scale = 3.0;
        apply(MinimapAction::Click(MinimapButton::ZoomIn), &mut scale);
        assert!((scale - 3.0 * ZOOM_IN_MULTIPLIER).abs() < 1e-6);
        assert_eq!(clamp_minimap_scale(scale), 3.0);
        // `ZoomOutButton` (`:133-136`) likewise: the raw product clamps to 0.2.
        let mut scale = 0.2;
        apply(MinimapAction::Click(MinimapButton::ZoomOut), &mut scale);
        assert!((scale - 0.2 * ZOOM_OUT_MULTIPLIER).abs() < 1e-6);
        assert_eq!(clamp_minimap_scale(scale), 0.2);
        // `Hover`/`None` never touch the scale.
        let mut scale = 1.5;
        apply(MinimapAction::Hover(MinimapButton::Reset), &mut scale);
        apply(MinimapAction::None, &mut scale);
        assert_eq!(scale, 1.5);
    }

    #[test]
    fn held_zoom_in_stops_at_the_clamp() {
        // Holding zoom-in multiplies by 1.025 per frame
        // (`MinimapFrame.cs:169-171,120-123`). The handler stores the raw
        // product, then `Main.DrawMap` writes the `0.2..3` clamp back into
        // `Main.mapMinimapScale` on every drawn frame (`Main.cs:57031-57038`);
        // the port's `App::update_minimap_zoom_keys` runs the same
        // `apply` + `clamp_minimap_scale` pair each tick, so the stored scale
        // saturates instead of growing past 3.0. 40 frames from 1.05 land at
        // `1.05 * 1.025^40 = 2.8193`; the next 20 pin it at 3.0.
        let mut scale = DEFAULT_ZOOM;
        for _ in 0..40 {
            apply(MinimapAction::Click(MinimapButton::ZoomIn), &mut scale);
            scale = clamp_minimap_scale(scale);
        }
        assert!((scale - 2.8193).abs() < 1e-3);
        assert!(scale < 3.0);
        // Holding longer pins the stored value at the ceiling.
        for _ in 0..20 {
            apply(MinimapAction::Click(MinimapButton::ZoomIn), &mut scale);
            scale = clamp_minimap_scale(scale);
        }
        assert_eq!(scale, 3.0);
        // Without the write-back the raw product would reach 4.6198.
        let mut raw = 2.8193f32;
        for _ in 0..20 {
            apply(MinimapAction::Click(MinimapButton::ZoomIn), &mut raw);
        }
        assert!((raw - 4.6198).abs() < 1e-2);
        assert_eq!(clamp_minimap_scale(raw), 3.0);
        // Symmetric floor: held zoom-out saturates at 0.2.
        let mut low = DEFAULT_ZOOM;
        for _ in 0..200 {
            apply(MinimapAction::Click(MinimapButton::ZoomOut), &mut low);
            low = clamp_minimap_scale(low);
        }
        assert_eq!(low, 0.2);
    }

    /// W4-f46 closeout census (written, not run - code-only): the keyboard
    /// zoom rows (`Player.cs:25076-25098`, minimap branch `:25087-25098`)
    /// share the buttons' constants (`MinimapFrame.cs:61-63`) — held `Add`
    /// multiplies by 1.025 (`:25093`), held `Subtract` by 0.975 (`:25097`),
    /// both-held applies in the C#'s order (in, then out), and neither held
    /// is a no-op. Like `apply`, this handler returns the raw product;
    /// `Main.DrawMap` writes the `0.2..3` clamp back each drawn frame
    /// (`Main.cs:57031-57038`), mirrored by `App::update_minimap_zoom_keys`.
    #[test]
    fn w4_f46_key_zoom_matches_the_button_constants_and_order() {
        let mut scale = 1.0;
        apply_key_zoom(true, false, &mut scale);
        assert_eq!(scale, ZOOM_IN_MULTIPLIER);
        apply_key_zoom(false, true, &mut scale);
        assert_eq!(scale, ZOOM_IN_MULTIPLIER * ZOOM_OUT_MULTIPLIER);
        // Neither held: untouched.
        let before = scale;
        apply_key_zoom(false, false, &mut scale);
        assert_eq!(scale, before);
        // Both held: in first, then out (`:25091-25097`'s statement order).
        let mut both = 2.0;
        apply_key_zoom(true, true, &mut both);
        assert_eq!(both, 2.0 * ZOOM_IN_MULTIPLIER * ZOOM_OUT_MULTIPLIER);
        // The stored value saturates at the `Main.cs:57031-57038` bounds once
        // the per-frame write-back (`App::update_minimap_zoom_keys`) applies.
        let mut hi = 3.0;
        apply_key_zoom(true, false, &mut hi);
        assert!((hi - 3.0 * ZOOM_IN_MULTIPLIER).abs() < 1e-6);
        assert_eq!(clamp_minimap_scale(hi), 3.0);
        let mut lo = 0.2;
        apply_key_zoom(false, true, &mut lo);
        assert!((lo - 0.2 * ZOOM_OUT_MULTIPLIER).abs() < 1e-6);
        assert_eq!(clamp_minimap_scale(lo), 0.2);
    }
}
