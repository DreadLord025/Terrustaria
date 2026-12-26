//! The map icon overlay layers (`Terraria.Map.MapIconOverlay` + the
//! `Terraria.Map/*Layer*.cs` files, registered at `Main.cs:66551` in the
//! order Digtoise → BossBag → Spawn → TeamBasedSpawn → TeleportPylons →
//! Pings). The context is `MapOverlayDrawContext` (`MapOverlayDrawContext.cs`),
//! the layer walk is `Main.MapIcons.Draw` (`MapIconOverlay.cs:17-27`).

use glam::Vec2;
use tr_core::World;
use tr_core::pylons::PylonInfo;
use tr_render::SpriteRenderer;

use crate::assets;
use crate::item::ItemDrop;
use crate::map::WorldMap;
use crate::player::Player;

/// The two `Alignment` multipliers the layers use (`Terraria.UI.Alignment`).
const ALIGN_BOTTOM: [f32; 2] = [0.5, 1.0];
const ALIGN_CENTER: [f32; 2] = [0.5, 0.5];

/// `Terraria.Map.MapOverlayDrawContext` (`MapOverlayDrawContext.cs:8-70`):
/// the map-space → screen-space transform, the optional clip rect and the
/// hover hit-test. [`Self::draw`] pushes the icon quad and returns
/// `DrawResult.IsMouseOver`.
pub(crate) struct MapOverlayContext<'a> {
    r: &'a mut SpriteRenderer,
    /// `Main.MouseScreen`.
    mouse: Vec2,
    /// `Main.DrawMap`'s `mapPosition` — `Vector2.Zero` on the fullscreen map
    /// (the layer positions are world tiles).
    map_position: [f32; 2],
    /// The map's top-left on screen (`num - 10f * num5`, `Main.cs:55625`).
    map_offset: [f32; 2],
    /// The minimap's screen rect (`Main.cs:57223`, `miniMapX, miniMapY,
    /// miniMapWidth, miniMapHeight`) as an XNA `Rectangle` `[x, y, width,
    /// height]` (`mm_panel`); `None` on the fullscreen.
    clip: Option<[f32; 4]>,
    /// `num5`: the px-per-tile scale.
    map_scale: f32,
    /// `num37`/`num46`/`num77`: the icon draw scale.
    draw_scale: f32,
    /// `b / 255`: the map alpha.
    opacity: f32,
}

impl MapOverlayContext<'_> {
    /// `Draw` (`MapOverlayDrawContext.cs:33-58`): the transform, the clip,
    /// the aligned quad and the mouse-over rect.
    pub fn draw(
        &mut self,
        uv: [f32; 4],
        size: [f32; 2],
        position: [f32; 2],
        alignment: [f32; 2],
    ) -> bool {
        if self.opacity == 0.0 {
            return false; // `:36-39`
        }
        let pos = overlay_screen_pos(position, self.map_position, self.map_offset, self.map_scale);
        if let Some(c) = self.clip {
            // `MapOverlayDrawContext.cs:41`: `_clippingRect.Contains(position.ToPoint())`
            // — a HALF-OPEN integer test, not a float compare: `position.ToPoint()`
            // truncates toward zero and the far edge `x+w`/`y+h` is excluded.
            // Same `Rectangle.Contains(Point)` as the hover rects
            // (`rect_contains_int`). A07-0006: `clip` is `[x, y, w, h]`.
            if !clip_contains_int(c, pos) {
                return false; // `:41-44`: `DrawResult.Culled`
            }
        }
        let (drawn_pos, drawn_size) =
            overlay_aligned_quad(pos, size, alignment, self.draw_scale);
        self.r
            .push_ui_sprite(drawn_pos, drawn_size, uv, [self.opacity; 4]);
        // `:57-58`: the hover rect is the draw box shifted by the aligned
        // origin, sized by the draw scale — `new Rectangle((int)…, (int)…)`
        // then `.Contains(MouseScreen.ToPoint())`, the half-open integer
        // test (W4-f29 fix F2, research/140 §3).
        let hx = drawn_pos[0] as i32;
        let hy = drawn_pos[1] as i32;
        let hw = drawn_size[0] as i32;
        let hh = drawn_size[1] as i32;
        rect_contains_int(self.mouse.x as i32, self.mouse.y as i32, hx, hy, hw, hh)
    }

    /// `Draw` over `Main.ItemMapIconRenderer`'s
    /// `OutlinedDrawRenderTargetContent` (`BossBagMapLayer.cs:16-17`,
    /// `OutlinedDrawRenderTargetContent.cs:16-23`,
    /// `AnOutlinedDrawRenderTargetContent.cs:22-66`): the render target is
    /// `(W+8) x (H+8)` with the `W x H` item at `(4, 4)` (so it stays centred
    /// on the anchor), the 8 black Manhattan-4 copies then the 4 radius-2
    /// border copies surround the body (`:38-60`), and the hover rect is the
    /// full padded target (`MapOverlayDrawContext.cs:48-49`).
    ///
    /// The black copies are exact: `ColorOnly` with `Color.Black` is rgb 0
    /// with the texture alpha, the same product as the `[0, 0, 0, opacity]`
    /// tint. The radius-2 `_borderColor = Color.White` copies ride the same
    /// `ColorOnly` pass (`:25/:37/:57`) — a flat white silhouette from the
    /// icon alpha only, so they go through
    /// [`SpriteRenderer::push_ui_sprite_silhouette`] with `[opacity; 4]`
    /// (white premultiplied by the map alpha).
    pub fn draw_outlined_icon(
        &mut self,
        uv: [f32; 4],
        icon_size: [f32; 2],
        position: [f32; 2],
    ) -> bool {
        if self.opacity == 0.0 {
            return false; // `MapOverlayDrawContext.cs:36-39`
        }
        let pos = [
            (position[0] - self.map_position[0]) * self.map_scale + self.map_offset[0],
            (position[1] - self.map_position[1]) * self.map_scale + self.map_offset[1],
        ];
        if let Some(c) = self.clip {
            if !clip_contains_int(c, pos) {
                return false; // `MapOverlayDrawContext.cs:41-44`
            }
        }
        let (target, _) = outlined_icon_layout(icon_size);
        let scale = self.draw_scale;
        // The target is centred on `pos`; the 4-px pad puts the `W x H`
        // content at the same centre (`OutlinedDrawRenderTargetContent.cs:23`).
        let content_tl = [
            pos[0] - icon_size[0] * 0.5 * scale,
            pos[1] - icon_size[1] * 0.5 * scale,
        ];
        let content_sz = [icon_size[0] * scale, icon_size[1] * scale];
        let a = self.opacity;
        // `:38-49`: the black ring — `num2 = 4`, step `num = 2`.
        for [dx, dy] in OUTLINE_BLACK_OFFSETS {
            self.r.push_ui_sprite(
                [content_tl[0] + dx * scale, content_tl[1] + dy * scale],
                content_sz,
                uv,
                [0.0, 0.0, 0.0, a],
            );
        }
        // `:50-60`: the border ring — `num2 = 2`, `_borderColor = White`
        // under the still-active `ColorOnly` pass (`:37`): flat white from
        // the icon alpha only (the icon's rgb is ignored).
        for [dx, dy] in OUTLINE_BORDER_OFFSETS {
            self.r.push_ui_sprite_silhouette(
                [content_tl[0] + dx * scale, content_tl[1] + dy * scale],
                content_sz,
                uv,
                [a, a, a, a],
                0.0,
            );
        }
        // `:62`: the body.
        self.r.push_ui_sprite(content_tl, content_sz, uv, [a, a, a, a]);
        // `:48-49`: the hover rect is the full padded target — `(int)` of the
        // aligned top-left and the draw-scale size, half-open (`rect_contains_int`).
        let hx = (pos[0] - target[0] * 0.5 * scale) as i32;
        let hy = (pos[1] - target[1] * 0.5 * scale) as i32;
        let hw = (target[0] * scale) as i32;
        let hh = (target[1] * scale) as i32;
        rect_contains_int(self.mouse.x as i32, self.mouse.y as i32, hx, hy, hw, hh)
    }

    /// `GetUnclampedDrawRegion`'s centre (`MapOverlayDrawContext.cs:60-70`) —
    /// the pylon line's endpoints. The rect ctor TRUNCATES the top-left AND
    /// the size to int (`:64` `new Rectangle((int)vector2.X, …)`), so the
    /// `Center` read is integer halves — W4-f29 fix F1 (research/140 §3).
    pub fn unclamped_center(
        &self,
        size: [f32; 2],
        position: [f32; 2],
        scale: f32,
        alignment: [f32; 2],
    ) -> [f32; 2] {
        unclamped_center_int(
            position,
            size,
            self.map_position,
            self.map_offset,
            self.map_scale,
            self.draw_scale * scale,
            alignment,
        )
    }

    /// `Draw`'s scaled form (`MapOverlayDrawContext.cs:218-242`): the pylon
    /// markers' `scaleIfNotSelected`/`scaleIfSelected` pair. The hover rect
    /// is sized by `drawScale * scaleIfNotSelected` (`:232-234`) and the
    /// draw scale jumps to `drawScale * scaleIfSelected` while hovered
    /// (`:236-239`); the tint is `color * opacity`, XNA multiplying all four
    /// channels independently (`:240`). Returns `IsMouseOver`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_scaled(
        &mut self,
        uv: [f32; 4],
        size: [f32; 2],
        position: [f32; 2],
        alignment: [f32; 2],
        tint: [f32; 4],
        scale_if_not_selected: f32,
        scale_if_selected: f32,
    ) -> bool {
        if self.opacity == 0.0 {
            return false; // `:220-223`
        }
        let pos = [
            (position[0] - self.map_position[0]) * self.map_scale + self.map_offset[0],
            (position[1] - self.map_position[1]) * self.map_scale + self.map_offset[1],
        ];
        if let Some(c) = self.clip {
            // `:220`: same `Rectangle.Contains(position.ToPoint())` half-open
            // integer clip as the plain `Draw` (`:41`) — truncate, far edge out.
            if !clip_contains_int(c, pos) {
                return false; // `:220-223`
            }
        }
        let origin = [size[0] * alignment[0], size[1] * alignment[1]];
        let num = self.draw_scale * scale_if_not_selected;
        let top_left = [pos[0] - origin[0] * num, pos[1] - origin[1] * num];
        // `:234`: the hover rect is the C# `new Rectangle((int)…)` +
        // `.Contains(MouseScreen.ToPoint())` — half-open integer (W4-f29
        // fix F2, research/140 §3).
        let hover = rect_contains_int(
            self.mouse.x as i32,
            self.mouse.y as i32,
            top_left[0] as i32,
            top_left[1] as i32,
            (size[0] * num) as i32,
            (size[1] * num) as i32,
        );
        let scale = if hover {
            self.draw_scale * scale_if_selected
        } else {
            num
        };
        // `:240`: `color * this._opacity` multiplies XNA's four colour
        // channels independently — the dim pylon tint is `Color.Gray * 0.5f`
        // (RGB 64/255, alpha 127/255), so alpha must NOT inherit the RGB 0.25.
        let color = [
            self.opacity * tint[0],
            self.opacity * tint[1],
            self.opacity * tint[2],
            self.opacity * tint[3],
        ];
        self.r.push_ui_sprite(
            [pos[0] - origin[0] * scale, pos[1] - origin[1] * scale],
            [size[0] * scale, size[1] * scale],
            uv,
            color,
        );
        hover
    }

    /// `DrawClamped` (`MapOverlayDrawContext.cs:118-216`): the fullscreen
    /// pylon markers. The unclamped rect is pulled back inside the
    /// `screenBorderRegion`-inset screen along the ray from the screen
    /// centre; an offscreen marker draws at `scaleIfOffscreen` (×
    /// `scaleIfSelected` when hovered) plus the offscreen arrow
    /// (`Extra_299` frame (2,1) of 3x3) pointing back at the true position.
    /// Returns `(IsMouseOver, onScreen)`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_clamped(
        &mut self,
        uv: [f32; 4],
        size: [f32; 2],
        offscreen_uv: [f32; 4],
        offscreen_size: [f32; 2],
        position: [f32; 2],
        alignment: [f32; 2],
        tint: [f32; 4],
        scale_if_not_selected: f32,
        scale_if_selected: f32,
        scale_if_offscreen: f32,
        screen_border_region: i32,
        screen: [f32; 2],
    ) -> (bool, bool) {
        if self.opacity == 0.0 {
            return (false, true); // `:121-124`
        }
        let pos = [
            (position[0] - self.map_position[0]) * self.map_scale + self.map_offset[0],
            (position[1] - self.map_position[1]) * self.map_scale + self.map_offset[1],
        ];
        let origin = [size[0] * alignment[0], size[1] * alignment[1]];
        let num = self.draw_scale * scale_if_not_selected;
        let num2 = self.draw_scale * scale_if_offscreen;
        // The unclamped rect, INTEGER-truncated like the C# `Rectangle`.
        let rx = (pos[0] - origin[0] * num) as i32;
        let ry = (pos[1] - origin[1] * num) as i32;
        let rw = (size[0] * num) as i32;
        let rh = (size[1] * num) as i32;
        let (rx, ry, draw_pos, on_screen) =
            clamp_draw_region(rx, ry, rw, rh, pos, screen_border_region, screen);
        // `:185`: the hover test is the CLAMPED rect vs the mouse —
        // `rectangle.Contains(Main.MouseScreen.ToPoint())`, the HALF-OPEN
        // integer test `[rx, rx+rw) × [ry, ry+rh)` with the mouse truncated
        // to int first. W4-f29 fix F2 (research/140 §3): the float-inclusive
        // compare claimed the far edge row/column the C# excludes.
        let mx = self.mouse.x as i32;
        let my = self.mouse.y as i32;
        let hover = rect_contains_int(mx, my, rx, ry, rw, rh);
        // `:186-198`: the draw scale.
        let mut num23 = num;
        if !on_screen {
            num23 = num2;
            if hover {
                num23 *= scale_if_selected;
            }
        } else if hover {
            num23 = self.draw_scale * scale_if_selected;
        }
        // `:199-213`: the offscreen arrow, only when offscreen AND unhovered.
        if !on_screen && !hover {
            let mut dir = [pos[0] - draw_pos[0], pos[1] - draw_pos[1]];
            let rotation = dir[1].atan2(dir[0]);
            let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
            if len > 0.0 {
                dir = [dir[0] / len, dir[1] / len];
            }
            // `rectangle.Center` — integer centre of the clamped rect.
            let center = [(rx + rw / 2) as f32, (ry + rh / 2) as f32];
            // `(float)(sourceRectangle.Height / 4)` — INTEGER division.
            let reach = (size[1] as i32 / 4) as f32 * num2;
            let arrow_pos = [
                center[0] + dir[0] * reach,
                center[1] + dir[1] * reach,
            ];
            // Origin `(0, height/2)`; XNA scales the origin by `num2`, so the
            // anchor offset is `(height/2) * num2`, not the raw half height.
            let (s, c) = rotation.sin_cos();
            let oy = offscreen_size[1] * 0.5 * num2;
            let tl = [arrow_pos[0] + oy * s, arrow_pos[1] - oy * c];
            let a = self.opacity;
            self.r.push_ui_sprite_rot(
                tl,
                [offscreen_size[0] * num2, offscreen_size[1] * num2],
                offscreen_uv,
                [a, a, a, a],
                rotation,
            );
        }
        // `:214`: the marker itself at the clamped position, tinted
        // `color * this._opacity` channel by channel (same four-channel
        // multiply as the plain scaled `Draw`).
        let color = [
            self.opacity * tint[0],
            self.opacity * tint[1],
            self.opacity * tint[2],
            self.opacity * tint[3],
        ];
        self.r.push_ui_sprite(
            [draw_pos[0] - origin[0] * num23, draw_pos[1] - origin[1] * num23],
            [size[0] * num23, size[1] * num23],
            uv,
            color,
        );
        (hover, on_screen)
    }
}

/// XNA `Rectangle.Contains(Point)` — the HALF-OPEN integer test
/// `[rx, rx+rw) × [ry, ry+rh)`; the point arrives already truncated
/// (`MouseScreen.ToPoint()`). All three `MapOverlayDrawContext` hover rects
/// ride it (`MapOverlayDrawContext.cs:58`/`:185`/`:234`). W4-f29 fix F2
/// (research/140 §3).
fn rect_contains_int(px: i32, py: i32, rx: i32, ry: i32, rw: i32, rh: i32) -> bool {
    px >= rx && px < rx + rw && py >= ry && py < ry + rh
}

/// `MapOverlayDrawContext`'s `_clippingRect.Contains(position.ToPoint())`
/// (`MapOverlayDrawContext.cs:41`/`:220`): `clip` is an XNA `Rectangle`
/// `[x, y, width, height]` (the minimap caller's `mm_panel`), tested
/// half-open against the truncated screen position. A07-0006: the far edge
/// is `x + width` / `y + height`, NOT `clip[2]`/`clip[3]` as coordinates.
fn clip_contains_int(clip: [f32; 4], pos: [f32; 2]) -> bool {
    rect_contains_int(
        pos[0] as i32,
        pos[1] as i32,
        clip[0] as i32,
        clip[1] as i32,
        clip[2] as i32,
        clip[3] as i32,
    )
}

/// `MapOverlayDrawContext.Draw`'s position transform
/// (`MapOverlayDrawContext.cs:40`): `(position - mapPosition) * mapScale +
/// mapOffset`. Pure so the overlay transform can be checked without a
/// renderer (c0737).
pub(crate) fn overlay_screen_pos(
    position: [f32; 2],
    map_position: [f32; 2],
    map_offset: [f32; 2],
    map_scale: f32,
) -> [f32; 2] {
    [
        (position[0] - map_position[0]) * map_scale + map_offset[0],
        (position[1] - map_position[1]) * map_scale + map_offset[1],
    ]
}

/// `MapOverlayDrawContext.Draw`'s aligned quad (`MapOverlayDrawContext.cs:45-49`),
/// pure: the `Alignment` origin (`sourceRectangle.Size() * alignment`) at
/// `drawScale` gives `(top_left, size)` from the transformed screen position:
/// `position -= vector * _drawScale` then `size * _drawScale`.
pub(crate) fn overlay_aligned_quad(
    pos: [f32; 2],
    size: [f32; 2],
    alignment: [f32; 2],
    draw_scale: f32,
) -> ([f32; 2], [f32; 2]) {
    let origin = [size[0] * alignment[0], size[1] * alignment[1]];
    (
        [
            pos[0] - origin[0] * draw_scale,
            pos[1] - origin[1] * draw_scale,
        ],
        [size[0] * draw_scale, size[1] * draw_scale],
    )
}

/// `GetUnclampedDrawRegion` (`MapOverlayDrawContext.cs:60-70`), pure — the
/// rect ctor truncates the top-left AND the size to int (`:64`) BEFORE the
/// `Rectangle.Center` read (`X + Width/2`, integer halves). `num` is
/// `drawScale * scale`. The pylon line endpoints ride this centre
/// (`TeleportPylonsMapLayer.cs:47-59`). W4-f29 fix F1 (research/140 §3):
/// the float centre drifts up to 1 px per endpoint at fractional scales.
pub(crate) fn unclamped_center_int(
    position: [f32; 2],
    size: [f32; 2],
    map_position: [f32; 2],
    map_offset: [f32; 2],
    map_scale: f32,
    num: f32,
    alignment: [f32; 2],
) -> [f32; 2] {
    let pos = [
        (position[0] - map_position[0]) * map_scale + map_offset[0],
        (position[1] - map_position[1]) * map_scale + map_offset[1],
    ];
    let origin = [size[0] * alignment[0], size[1] * alignment[1]];
    let top_left = [pos[0] - origin[0] * num, pos[1] - origin[1] * num];
    let w = (size[0] * num) as i32;
    let h = (size[1] * num) as i32;
    [
        (top_left[0] as i32 + w / 2) as f32,
        (top_left[1] as i32 + h / 2) as f32,
    ]
}

/// `DrawClamped`'s rect pull-back (`MapOverlayDrawContext.cs:132-184`), pure:
/// the unclamped integer rect `(rx, ry, rw, rh)` is pulled inside the
/// `border`-inset screen along the ray from the screen centre to the rect's
/// top-left. The X pass runs first (left edge, else right edge), then the Y
/// pass reads the ALREADY-shifted rect. Returns the clamped `(rx, ry)`, the
/// shifted draw position and `onScreen`. The shifts are the C#'s integer
/// `(int)((float)over / d * other)` truncations.
fn clamp_draw_region(
    mut rx: i32,
    mut ry: i32,
    rw: i32,
    rh: i32,
    pos: [f32; 2],
    border: i32,
    screen: [f32; 2],
) -> (i32, i32, [f32; 2], bool) {
    let mut on_screen = true;
    let mut draw_pos = pos;
    let max_x = screen[0] as i32 - border;
    let max_y = screen[1] as i32 - border;
    let mid_x = (border + max_x) / 2;
    let mid_y = (border + max_y) / 2;
    // `:137-160`: the X pull-back.
    if rx < border {
        let dx = rx - mid_x;
        let dy = ry - mid_y;
        let over = rx - border;
        let shift_y = (over as f32 / dx as f32 * dy as f32) as i32;
        draw_pos[0] -= over as f32;
        rx -= over;
        draw_pos[1] -= shift_y as f32;
        ry -= shift_y;
        on_screen = false;
    } else if rx + rw > max_x {
        on_screen = false;
        let dx = rx - mid_x;
        let dy = ry - mid_y;
        let over = rx + rw - max_x;
        let shift_y = (over as f32 / dx as f32 * dy as f32) as i32;
        draw_pos[0] -= over as f32;
        rx -= over;
        draw_pos[1] -= shift_y as f32;
        ry -= shift_y;
    }
    // `:161-184`: the Y pull-back reads the ALREADY-shifted rect.
    if ry < border {
        on_screen = false;
        let dx = rx - mid_x;
        let dy = ry - mid_y;
        let over = ry - border;
        let shift_x = (over as f32 / dy as f32 * dx as f32) as i32;
        draw_pos[0] -= shift_x as f32;
        rx -= shift_x;
        draw_pos[1] -= over as f32;
        ry -= over;
    } else if ry + rh > max_y {
        on_screen = false;
        let dx = rx - mid_x;
        let dy = ry - mid_y;
        let over = ry + rh - max_y;
        let shift_x = (over as f32 / dy as f32 * dx as f32) as i32;
        draw_pos[0] -= shift_x as f32;
        rx -= shift_x;
        draw_pos[1] -= over as f32;
        ry -= over;
    }
    (rx, ry, draw_pos, on_screen)
}

/// `TeleportPylonsMapLayer.DrawLine`'s segment geometry
/// (`TeleportPylonsMapLayer.cs:18-28`), pure: `(segment_count, rotation,
/// scale_x, scale_y)` for a line of `width` thickness. `num2 = Min(5,
/// (int)Distance)`; a sub-1-px line draws nothing (`num2 == 0`). The scale is
/// `(num/num2/16, width/16)` — the BlackTile is 16x16, so each segment is
/// `num/num2` px long and `width` px thick.
pub(crate) fn pylon_line_segments(start: [f32; 2], end: [f32; 2], width: f32) -> (i32, f32, f32, f32) {
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let num = (dx * dx + dy * dy).sqrt();
    let rotation = dy.atan2(dx);
    let num2 = 5.min(num as i32);
    if num2 <= 0 {
        return (0, rotation, 0.0, 0.0);
    }
    (num2, rotation, num / num2 as f32 / 16.0, width / 16.0)
}

/// `TeleportPylonsMapLayer.DrawLine` (`TeleportPylonsMapLayer.cs:18-28`):
/// `num = Distance(start, end)`, `rotation = (end - start).ToRotation()`,
/// `num2 = Min(5, (int)num)`; `num2` BlackTile quads lerped along the line,
/// each rotated by `rotation`, origin `(0, width/2)`, scale
/// `(num/num2/16, width/16)`. `width` is the line thickness (6 black, 2
/// white). A zero-length line (`num2 == 0`) draws nothing.
pub(crate) fn pylon_line(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    start: [f32; 2],
    end: [f32; 2],
    tint: [f32; 4],
    width: f32,
) {
    let Some(tex) = lookups.black_tile else {
        return;
    };
    let Some(uv) = lookups.hud_uv(Some(&tex)) else {
        return;
    };
    let (num2, rotation, sx, sy) = pylon_line_segments(start, end, width);
    if num2 <= 0 {
        return;
    }
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let fw = tex.width as f32;
    let fh = tex.height as f32;
    // Origin `(0, value.Width * 0.5)` — the rotation anchor. XNA scales the
    // origin by the sprite scale, so the perpendicular offset is
    // `(width/2) * sy` (`value.Width*0.5 * width/16`), not the raw width/2.
    let oy = fw * 0.5 * sy;
    let (s, c) = rotation.sin_cos();
    for i in 0..num2 {
        let t = i as f32 / num2 as f32;
        let p = [start[0] + dx * t, start[1] + dy * t];
        // top-left = position + origin - R(rot)*origin, origin = (0, oy).
        let tl = [p[0] + oy * s, p[1] - oy * c];
        r.push_ui_sprite_rot(tl, [fw * sx, fh * sy], uv, tint, rotation);
    }
}

/// `ItemID.Sets.BossBag` (`ItemID.cs:1213`) — the map layer's boss-bag drops.
const BOSS_BAGS: [u16; 21] = [
    3318, 3319, 3320, 3321, 3322, 3323, 3324, 3325, 3326, 3327, 3328, 3329,
    3330, 3331, 3332, 3860, 3861, 3862, 4782, 4957, 5111,
];

fn is_boss_bag(kind: u16) -> bool {
    BOSS_BAGS.contains(&kind)
}

/// `OutlinedDrawRenderTargetContent.SetTexture` (`OutlinedDrawRenderTargetContent.cs:16-17`)
/// + `DrawTheContent` (`:23`): the render target is the item texture padded by
/// 4 px on every side (`(W+8, H+8)`), the `W x H` content blitted at `(4, 4)`.
/// Returns `(target_size, content_top_left_in_target)`.
pub(crate) fn outlined_icon_layout(icon: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    ([icon[0] + 8.0, icon[1] + 8.0], [4.0, 4.0])
}

/// `AnOutlinedDrawRenderTargetContent.HandleUseRequest` (`:38-49`): `num = 2`,
/// `num2 = 4`; `i, j in -4..=4` step 2 with `|i| + |j| == 4` — the 8 black
/// silhouette copies, in the C# loop order.
const OUTLINE_BLACK_OFFSETS: [[f32; 2]; 8] = [
    [-4.0, 0.0],
    [-2.0, -2.0],
    [-2.0, 2.0],
    [0.0, -4.0],
    [0.0, 4.0],
    [2.0, -2.0],
    [2.0, 2.0],
    [4.0, 0.0],
];

/// `AnOutlinedDrawRenderTargetContent.HandleUseRequest` (`:50-60`): `num2 = 2`;
/// `k, l in -2..=2` step 2 with `|k| + |l| == 2` — the 4 border copies, in
/// the C# loop order.
const OUTLINE_BORDER_OFFSETS: [[f32; 2]; 4] = [
    [-2.0, 0.0],
    [0.0, -2.0],
    [0.0, 2.0],
    [2.0, 0.0],
];

/// `ExtraSpawnPointManager.TryGetExtraSpawnPointForTeam`
/// (`ExtraSpawnPointManager.cs:18-38`): the seed gate, then the team bounds
/// check against the `extraSpawnPoints` ledger (`:25-27`), then
/// `extraSpawnPoints[team]` (`:31`). Returns the point as map-space
/// `(x, y)` — `Point.ToVector2()` (`TeamBasedSpawnMapLayer.cs:17`).
pub(crate) fn extra_spawn_point_for_team(
    team_based_spawns: bool,
    team: i32,
    extra_spawn_points: &[(i16, i16)],
) -> Option<[f32; 2]> {
    if !team_based_spawns {
        return None; // `:21-24`
    }
    let idx = usize::try_from(team).ok()?; // `:25`: `team < 0` rejects
    let &(x, y) = extra_spawn_points.get(idx)?; // `:25`: `team >= Length` rejects
    Some([x as f32, y as f32])
}

/// `SpriteFrame(6, 1, (byte)team, 0)` (`TeamBasedSpawnMapLayer.cs:17`,
/// `SpriteFrame.cs:72-77`) for `TextureAssets.Extra[282]`: cell width is
/// `W/6 - PaddingX(2)` (integer `W/6` first), height the full sheet
/// (`RowCount 1` drops `PaddingY`), column step the raw `W/6`.
fn team_spawn_frame(
    tex_w: u32,
    tex_h: u32,
    base_uv: [f32; 4],
    team: u8,
) -> ([f32; 4], [f32; 2]) {
    let num = (tex_w / 6) as f32;
    let fw = num - 2.0;
    let fh = tex_h as f32;
    let du = (base_uv[2] - base_uv[0]) / tex_w as f32;
    let col = team as f32;
    (
        [
            base_uv[0] + col * num * du,
            base_uv[1],
            base_uv[0] + (col * num + fw) * du,
            base_uv[3],
        ],
        [fw, fh],
    )
}

/// The layer inputs — the C# reads the `Main.*` globals; the port threads
/// them through one struct.
pub(crate) struct MapIconInputs<'a> {
    pub world: &'a World,
    /// `Main.LocalPlayer` — the bed spawn's `SpawnX/Y` and the team.
    pub player: Option<&'a Player>,
    /// `Main.item[400]` — the BossBag drop scan (`BossBagMapLayer.cs:10-24`).
    pub item_drops: &'a [ItemDrop],
    /// `Main.projectile`'s Digtoise trackers (1098/1123) — `(bottom_px,
    /// sprite_direction)` of the first active one the local player owns, the
    /// scan breaking on it (`DigtoiseMapLayer.cs:14-25`).
    pub digtoise: Option<([f32; 2], i32)>,
    /// `PingMapLayer`'s pool.
    pub pings: &'a [([f32; 2], f32)],
    /// `Main.PylonSystem.Pylons` (`TeleportPylonsMapLayer.cs:32`) — the live
    /// network, from `tr_core::pylons::scan_pylons`.
    pub pylons: &'a [PylonInfo],
    /// `TeleportPylonsSystem.IsPlayerNearAPylon(Main.LocalPlayer)`
    /// (`TeleportPylonsMapLayer.cs:39-42`): away from a pylon the markers dim
    /// to `Color.Gray * 0.5f`.
    pub near_pylon: bool,
    /// The map tiles, for `TeleportPylonsMapLayer.IsRevealed` (`:112-119`) —
    /// only read with the team-based-spawns seed on.
    pub map: Option<&'a WorldMap>,
    /// The team-based-spawns seed gate (`TeamBasedSpawnMapLayer.cs:10`).
    pub team_based_spawns: bool,
    pub mouse: Vec2,
    /// `Main.mapFullscreen` (`TeleportPylonsMapLayer.cs:45`/`:73-79`): the
    /// network lines and the clamped offscreen markers are fullscreen-only.
    pub map_fullscreen: bool,
    /// `Main.MapPylonTile` (`TeleportPylonsMapLayer.cs:45`): the pylon whose
    /// network lines draw; `(-1, -1)` = none.
    pub pylon_tile: (i32, i32),
    /// The screen size in px — `DrawClamped`'s border region math
    /// (`MapOverlayDrawContext.cs:133-136`).
    pub screen: Vec2,
    /// `Main.mouseLeft && Main.mouseLeftRelease` — the press edge the pylon
    /// marker click reads (`TeleportPylonsMapLayer.cs:83`/`:90`).
    pub left_press: bool,
}

/// The pylon marker click's outcome (`TeleportPylonsMapLayer.cs:90-109`):
/// an onscreen marker teleports (the caller runs the gate ladder + the
/// teleport), an offscreen one pans the map to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PylonClick {
    Teleport(PylonInfo),
    PanTo(PylonInfo),
}

/// `Main.MapIcons.Draw`'s layer walk (`MapIconOverlay.cs:17-27`) in the
/// registration order. Returns the hovered layer's localized text (the C#
/// `ref text` feeds `Main.DrawMap`'s hover line), the pylon marker click
/// (`TeleportPylonsMapLayer.cs:90-109` — the caller drains it) and whether a
/// pylon marker was hovered (`Main.cancelWormHole = true`, `:81`).
pub(crate) fn map_layers_draw(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    inputs: &MapIconInputs,
    map_position: [f32; 2],
    map_offset: [f32; 2],
    clip: Option<[f32; 4]>,
    map_scale: f32,
    draw_scale: f32,
    opacity: f32,
) -> (Option<String>, Option<PylonClick>, bool) {
    let mut ctx = MapOverlayContext {
        r,
        mouse: inputs.mouse,
        map_position,
        map_offset,
        clip,
        map_scale,
        draw_scale,
        opacity,
    };
    let mut text: Option<String> = None;

    // `DigtoiseMapLayer` (`DigtoiseMapLayer.cs:13-26`): the player's Digtoise
    // tracker (1098/1123) draws Extra_305's 2-frame row, bottom-aligned at
    // `Bottom / 16 + (0.5, 0)`; column 1 faces left (`spriteDirection <= 0`).
    if let Some((bottom, dir)) = inputs.digtoise {
        if let Some(tex) = lookups.extra_305 {
            if let Some(uv) = lookups.hud_uv(Some(&tex)) {
                // `SpriteFrame(2, 1, col, 0)` (`SpriteFrame.cs:76`): cell
                // width is `W/2 - PaddingX(2)`, height is the full `H`
                // (RowCount 1 → no Y padding); the column step is the raw `W/2`.
                let num = (tex.width / 2) as f32;
                let fw = num - 2.0;
                let fh = tex.height as f32;
                let col = if dir <= 0 { 1.0 } else { 0.0 };
                let du = (uv[2] - uv[0]) / tex.width as f32;
                let uv = [
                    uv[0] + col * num * du,
                    uv[1],
                    uv[0] + (col * num + fw) * du,
                    uv[3],
                ];
                let pos = [bottom[0] / 16.0 + 0.5, bottom[1] / 16.0];
                if ctx.draw(uv, [fw, fh], pos, ALIGN_BOTTOM) {
                    text = Some(crate::lang::text("UI.Digtoise"));
                }
            }
        }
    }

    // `BossBagMapLayer` (`BossBagMapLayer.cs:10-24`): every active boss-bag
    // drop draws its item icon centred on the drop's tile, through
    // `Main.ItemMapIconRenderer` (`:16` — the `(W+8) x (H+8)` outlined target
    // of `OutlinedDrawRenderTargetContent.cs:16-23`).
    for drop in inputs.item_drops {
        if !is_boss_bag(drop.kind) {
            continue;
        }
        if let Some(rect) = lookups.item_icons.get(&drop.kind) {
            let Some(uv) = lookups.hud_uv(Some(rect)) else {
                continue;
            };
            let size = [rect.width as f32, rect.height as f32];
            // `BossBagMapLayer.cs:17`: the anchor is
            // `worldItem.Center.ToTileCoordinates() + (0.5, 0.5)` — the item
            // centre (pos + 8 px), floored to the tile, NOT the raw top-left.
            let pos = [
                ((drop.pos.x + 8.0) / 16.0).floor() + 0.5,
                ((drop.pos.y + 8.0) / 16.0).floor() + 0.5,
            ];
            if ctx.draw_outlined_icon(uv, size, pos) {
                text = Some(crate::lang::item_name(drop.kind));
            }
        }
    }

    // `SpawnMapLayer` (`SpawnMapLayer.cs:9-27`): the world spawn and the bed
    // spawn markers, bottom-aligned.
    // `SpawnMapLayer.cs:15`: the ordinary spawn marker is drawn only when
    // `!Main.teamBasedSpawnsSeed`; the bed marker (`:19`) is ungated.
    if !inputs.team_based_spawns {
        if let Some(tex) = lookups.map_spawn {
            if let Some(uv) = lookups.hud_uv(Some(&tex)) {
                let size = [tex.width as f32, tex.height as f32];
                let pos = [inputs.world.spawn_x as f32 + 0.5, inputs.world.spawn_y as f32];
                if ctx.draw(uv, size, pos, ALIGN_BOTTOM) {
                    text = Some(crate::lang::text("UI.SpawnPoint"));
                }
            }
        }
    }
    // `localPlayer.SpawnX/SpawnY` — the port keeps the bed spawn on the
    // World (`World.bed_spawn`), which `Player.Spawn`'s re-validation
    // (`Player.cs:37571-37575`) already consumes.
    if let Some((bx, by)) = inputs.world.bed_spawn {
        if let Some(tex) = lookups.map_spawn_bed {
            if let Some(uv) = lookups.hud_uv(Some(&tex)) {
                let size = [tex.width as f32, tex.height as f32];
                let pos = [bx as f32 + 0.5, by as f32];
                if ctx.draw(uv, size, pos, ALIGN_BOTTOM) {
                    text = Some(crate::lang::text("UI.SpawnBed"));
                }
            }
        }
    }

    // `TeamBasedSpawnMapLayer` (`TeamBasedSpawnMapLayer.cs:10-21`): with the
    // seed on, the local player's team looks up
    // `ExtraSpawnPointManager.TryGetExtraSpawnPointForTeam`
    // (`ExtraSpawnPointManager.cs:18-38`) in the world's `extraSpawnPoints`
    // ledger (`World.extra_spawn_points`), and `Extra_282` draws frame
    // `(6, 1, (byte)team, 0)` bottom-aligned at that point (`:17`).
    if let Some(team) = inputs.player.map(|p| p.team) {
        if let Some(point) = extra_spawn_point_for_team(
            inputs.team_based_spawns,
            team,
            &inputs.world.extra_spawn_points,
        ) {
            if let Some(tex) = lookups.extra_282 {
                if let Some(base_uv) = lookups.hud_uv(Some(&tex)) {
                    let (uv, size) = team_spawn_frame(tex.width, tex.height, base_uv, team as u8);
                    if ctx.draw(uv, size, point, ALIGN_BOTTOM) {
                        text = Some(crate::lang::text("UI.TeamSpawnPoint"));
                    }
                }
            }
        }
    }

    // `TeleportPylonsMapLayer` (`TeleportPylonsMapLayer.cs:30-110`): the
    // network lines, then the markers. `:39-42` dims them to
    // `Color.Gray * 0.5f` when the player is not near a pylon; `:112-119`
    // hides the ones the fog covers once the team-based-spawns seed is on.
    // `TeleportPylonsMapLayer.cs:38-41`: `Color.White`, else
    // `Color.Gray * 0.5f` — XNA scales all four channels, so Gray's 128
    // becomes 64 (RGB 0.251) while its 255 alpha becomes 127 (0.498).
    // The dim marker is 0.25 RGB with ~0.5 alpha, not 0.25 across the board.
    let pylon_color = if inputs.near_pylon {
        [1.0, 1.0, 1.0, 1.0]
    } else {
        [64.0 / 255.0, 64.0 / 255.0, 64.0 / 255.0, 127.0 / 255.0]
    };
    let revealed = |p: &PylonInfo| {
        !inputs.team_based_spawns
            || inputs
                .map
                .is_some_and(|m| m.tile_revealed(inputs.world, p.x as i32, p.y as i32))
    };
    let mut pylon_click: Option<PylonClick> = None;
    let mut pylon_hovered = false;
    if let Some(tex) = lookups.extra_182 {
        if let Some(base_uv) = lookups.hud_uv(Some(&tex)) {
            // `SpriteFrame(11, 1, col, 0) { PaddingY = 0 }`
            // (`SpriteFrame.cs:72-77`): cell width = width/11 - PaddingX(2),
            // cell height = height (RowCount 1 → no Y padding).
            let cell_w = (tex.width / 11 - 2) as f32;
            let cell_h = tex.height as f32;
            let step = (tex.width / 11) as f32;
            let du = (base_uv[2] - base_uv[0]) / tex.width as f32;
            let frame_uv = |col: u8| {
                // `SpriteFrame.GetSourceRectangle` (`SpriteFrame.cs:72-77`) is
                // unclamped: a column past the sheet (e.g. `Unknown(raw)` with
                // `col >= 11`, `col * step >= tex.width`) gives a source rect
                // outside the per-sheet `PointClamp` texture, where XNA
                // repeats the last texel column. The port's shared atlas would
                // read the neighbouring sprite instead, so clamp to the last
                // texel column of `Extra_182`.
                let sx = col as f32 * step;
                if sx >= tex.width as f32 {
                    let last = base_uv[0] + (tex.width as f32 - 1.0) * du;
                    return [last, base_uv[1], base_uv[2], base_uv[3]];
                }
                let w = cell_w.min(tex.width as f32 - sx);
                [
                    base_uv[0] + sx * du,
                    base_uv[1],
                    base_uv[0] + (sx + w) * du,
                    base_uv[3],
                ]
            };
            // `:45-64`: the network lines — fullscreen + a selected pylon.
            // One black 6px + one white 2px line from the selected pylon's
            // unclamped centre to every OTHER revealed pylon's.
            if inputs.map_fullscreen && inputs.pylon_tile != (-1, -1) {
                let anchor = [
                    inputs.pylon_tile.0 as f32 + 1.5,
                    inputs.pylon_tile.1 as f32 + 2.0,
                ];
                let from = ctx.unclamped_center([cell_w, cell_h], anchor, 1.0, ALIGN_CENTER);
                for p in inputs.pylons {
                    if revealed(p) && (p.x as i32, p.y as i32) != inputs.pylon_tile {
                        let to = ctx.unclamped_center(
                            [cell_w, cell_h],
                            [p.x as f32 + 1.5, p.y as f32 + 2.0],
                            1.0,
                            ALIGN_CENTER,
                        );
                        pylon_line(ctx.r, lookups, from, to, [0.0, 0.0, 0.0, 1.0], 6.0);
                        pylon_line(ctx.r, lookups, from, to, [1.0, 1.0, 1.0, 1.0], 2.0);
                    }
                }
            }
            // `:65-89`: the markers. `scaleIfSelected = 2`, `scaleIfOffscreen
            // = 0.5` (`:33-35`); the fullscreen uses `DrawClamped` (border
            // 10), the minimap the plain scaled `Draw`.
            let offscreen = lookups
                .extra_299
                .and_then(|t| lookups.hud_uv(Some(&t)).map(|uv| (t, uv)));
            for p in inputs.pylons {
                if !revealed(p) {
                    continue;
                }
                // `TeleportPylonsMapLayer.cs:73-79`: `new SpriteFrame(11, 1,
                // (byte)info2.TypeOfPylon, 0)` — the column is the raw tile
                // style byte (`(TeleportPylonType)pylonStyle` is an unchecked
                // byte cast, `TETeleportationPylon.cs:177-180`).
                // `PylonType::Unknown(u8)` keeps that byte-truncated style
                // (`crates/tr-core/src/pylons.rs:55,92-95`) and `style()`
                // returns it (`:100-115`), matching the C# unchecked cast;
                // `item_id()` falls to 4876 like `GetPylonItemTypeFromTileStyle`.
                // The frame UV is clamped to the sheet for columns >= 11.
                let uv = frame_uv(p.pylon_type.style());
                let pos = [p.x as f32 + 1.5, p.y as f32 + 2.0];
                let (hover, on_screen) = if inputs.map_fullscreen {
                    if let Some((otex, ouv)) = offscreen {
                        // `Extra_299.Frame(3, 3, 2, 1)` — the right-middle
                        // arrow cell (`:201-210`).
                        let ow = (otex.width / 3) as f32;
                        let oh = (otex.height / 3) as f32;
                        let odu = (ouv[2] - ouv[0]) / otex.width as f32;
                        let odv = (ouv[3] - ouv[1]) / otex.height as f32;
                        let arrow_uv = [
                            ouv[0] + 2.0 * ow * odu,
                            ouv[1] + oh * odv,
                            ouv[0] + 3.0 * ow * odu,
                            ouv[1] + 2.0 * oh * odv,
                        ];
                        ctx.draw_clamped(
                            uv,
                            [cell_w, cell_h],
                            arrow_uv,
                            [ow, oh],
                            pos,
                            ALIGN_CENTER,
                            pylon_color,
                            1.0,
                            2.0,
                            0.5,
                            10,
                            [inputs.screen.x, inputs.screen.y],
                        )
                    } else {
                        // No arrow sheet: the marker still clamps, the arrow
                        // simply does not draw (the C# would throw on the
                        // missing asset; the port degrades to the marker).
                        ctx.draw_clamped(
                            uv,
                            [cell_w, cell_h],
                            [0.0; 4],
                            [0.0, 0.0],
                            pos,
                            ALIGN_CENTER,
                            pylon_color,
                            1.0,
                            2.0,
                            0.5,
                            10,
                            [inputs.screen.x, inputs.screen.y],
                        )
                    }
                } else {
                    (
                        ctx.draw_scaled(uv, [cell_w, cell_h], pos, ALIGN_CENTER, pylon_color, 1.0, 2.0),
                        true,
                    )
                };
                if hover {
                    // `:81-87`: the hover claims the wormhole-cancel flag and
                    // the item-name text; a press latches the click.
                    pylon_hovered = true;
                    text = Some(crate::lang::item_name(p.pylon_type.item_id()));
                    if inputs.left_press {
                        pylon_click = Some(if on_screen {
                            PylonClick::Teleport(*p)
                        } else {
                            PylonClick::PanTo(*p)
                        });
                    }
                }
            }
        }
    }

    // `PingMapLayer` (`PingMapLayer.cs:24-42`): the 1x5 ping animation
    // cycles `CurrentRow = seconds * 10 % 5` over the pool.
    if let Some(tex) = lookups.map_ping {
        if let Some(full_uv) = lookups.hud_uv(Some(&tex)) {
            // `SpriteFrame(1, 5)` (`SpriteFrame.cs:76`): cell height is
            // `H/5 - PaddingY(2)`, width is the full `W` (ColumnCount 1 → no
            // X padding); the row step is the raw `H/5`.
            let fw = tex.width as f32;
            let num2 = (tex.height / 5) as f32;
            let fh = num2 - 2.0;
            let dv = (full_uv[3] - full_uv[1]) / tex.height as f32;
            for (pos, age) in inputs.pings {
                let row = ((age * 10.0) as usize) % 5;
                let uv = [
                    full_uv[0],
                    full_uv[1] + row as f32 * num2 * dv,
                    full_uv[2],
                    full_uv[1] + (row as f32 * num2 + fh) * dv,
                ];
                ctx.draw(uv, [fw, fh], *pos, ALIGN_CENTER);
            }
        }
    }
    (text, pylon_click, pylon_hovered)
}

/// `TeleportPylonsMapLayer`'s fullscreen marker hit WITHOUT drawing — the
/// same hover math as the `map_layers_draw` pylon arm (`:73-92` over
/// `MapOverlayDrawContext.DrawClamped`: `scaleIfNotSelected` 1,
/// `scaleIfOffscreen` 0.5, `screenBorderRegion` 10). Returns the LAST hovered
/// revealed marker's click (the draw loop overwrites `num2` per marker).
/// `handle_fullmap_close` probes it first: in `DrawMap` `MapIcons.Draw`
/// (`Main.cs:57528`) runs before the close button (`:57556`) and consumes
/// the press (`Main.mouseLeftRelease = false`, `TeleportPylonsMapLayer.cs:96`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn fullscreen_pylon_click_at(
    lookups: &assets::Lookups,
    world: &World,
    map: &WorldMap,
    pylons: &[PylonInfo],
    screen: Vec2,
    mouse: Vec2,
    map_offset: [f32; 2],
    map_scale: f32,
    draw_scale: f32,
    team_based_spawns: bool,
) -> Option<PylonClick> {
    let tex = lookups.extra_182?;
    lookups.hud_uv(Some(&tex))?;
    // `SpriteFrame(11, 1, col, 0) { PaddingY = 0 }` (`:73-79`).
    let cell_w = (tex.width / 11 - 2) as f32;
    let cell_h = tex.height as f32;
    let screen_arr = [screen.x, screen.y];
    let mx = mouse.x as i32;
    let my = mouse.y as i32;
    let origin = [cell_w * ALIGN_CENTER[0], cell_h * ALIGN_CENTER[1]];
    let num = draw_scale; // `drawScale * scaleIfNotSelected` (1.0)
    let mut click: Option<PylonClick> = None;
    for p in pylons {
        if team_based_spawns && !map.tile_revealed(world, p.x as i32, p.y as i32) {
            continue;
        }
        let pos = overlay_screen_pos(
            [p.x as f32 + 1.5, p.y as f32 + 2.0],
            [0.0, 0.0],
            map_offset,
            map_scale,
        );
        let rx = (pos[0] - origin[0] * num) as i32;
        let ry = (pos[1] - origin[1] * num) as i32;
        let rw = (cell_w * num) as i32;
        let rh = (cell_h * num) as i32;
        let (rx, ry, _draw_pos, on_screen) =
            clamp_draw_region(rx, ry, rw, rh, pos, 10, screen_arr);
        if rect_contains_int(mx, my, rx, ry, rw, rh) {
            click = Some(if on_screen {
                PylonClick::Teleport(*p)
            } else {
                PylonClick::PanTo(*p)
            });
        }
    }
    click
}

/// `Main.MapIcons`' accessor over the world map's ping pool — the C# holds
/// the pool on the static `Main.Pings`; the port keeps it beside the map
/// tiles it draws over.
pub(crate) fn map_pings(map: &WorldMap) -> &[([f32; 2], f32)] {
    &map.pings
}

/// `DigtoiseMapLayer`'s scan (`DigtoiseMapLayer.cs:13-25`): the first active
/// projectile of kind 1098/1123 owned by the local player (`projectile.owner ==
/// localPlayer.whoAmI`, the port's `local_id` from the server's PlayerId).
/// Returns `(Bottom / 16 px, spriteDirection)`; the C# `break`s on the first
/// match, so the scan stops there too.
pub(crate) fn digtoise_marker(
    player: Option<&Player>,
    pool: &crate::projectile::ProjectilePool,
    local_id: u8,
) -> Option<([f32; 2], i32)> {
    player?;
    pool.slots()
        .iter()
        .find(|p| p.active && p.owner == local_id && (p.kind == 1098 || p.kind == 1123))
        .map(|p| ([p.pos.x + p.w * 0.5, p.pos.y + p.h], p.sprite_direction))
}

#[cfg(test)]
mod tests {
    use super::*;

    // c0737 — `MapOverlayDrawContext.Draw` (`MapOverlayDrawContext.cs:40-49`):
    // the spawn marker goes through the production transform + aligned-quad
    // helpers (`(position - mapPosition) * mapScale + mapOffset`, the
    // `Alignment` origin at `drawScale`), and the hover rect is the half-open
    // integer box compared with the truncated mouse.
    #[test]
    fn overlay_context_transform_maps_tiles_to_screen() {
        let mut world = World::new("t".into(), 200, 128);
        world.spawn_x = 100;
        world.spawn_y = 60;
        world.bed_spawn = Some((42, 30));
        // `SpawnMapLayer.cs:14-15`: the world spawn is bottom-aligned at
        // `(spawnTileX + 0.5, spawnTileY)` through `context.Draw`.
        let map_offset = [300.0, 200.0];
        let map_scale = 4.0;
        let size = [24.0, 32.0];
        let pos = [world.spawn_x as f32 + 0.5, world.spawn_y as f32];
        let screen = overlay_screen_pos(pos, [0.0, 0.0], map_offset, map_scale);
        assert_eq!(screen, [702.0, 440.0]);
        let (tl, quad) = overlay_aligned_quad(screen, size, ALIGN_BOTTOM, 1.0);
        assert_eq!(tl, [690.0, 408.0], "pos - (size.x/2, size.y)");
        assert_eq!(quad, [24.0, 32.0]);
        // `:49`: `new Rectangle((int)tl.x, (int)tl.y, (int)(w*s), (int)(h*s))`
        // tested half-open against `MouseScreen.ToPoint()`.
        let (hx, hy) = (tl[0] as i32, tl[1] as i32);
        let (hw, hh) = (quad[0] as i32, quad[1] as i32);
        assert!(rect_contains_int(701, 439, hx, hy, hw, hh), "inside");
        assert!(!rect_contains_int(702, 440, hx, hy, hw, hh), "far corner excluded");
        assert!(!rect_contains_int(689, 420, hx, hy, hw, hh), "left of the box");
        // `drawScale` scales the quad about the aligned origin.
        let (tl2, quad2) = overlay_aligned_quad(screen, size, ALIGN_BOTTOM, 2.0);
        assert_eq!(tl2, [678.0, 376.0]);
        assert_eq!(quad2, [48.0, 64.0]);
        assert!(rect_contains_int(
            700,
            430,
            tl2[0] as i32,
            tl2[1] as i32,
            quad2[0] as i32,
            quad2[1] as i32
        ));
        assert!(!rect_contains_int(
            726,
            440,
            tl2[0] as i32,
            tl2[1] as i32,
            quad2[0] as i32,
            quad2[1] as i32
        ));
        // The bed spawn rides the same transform with `mapPosition` subtracted:
        // ((42.5 - 10) * 4 + 300, (30 - 20) * 4 + 200) = (430, 240).
        let (bx, by) = world.bed_spawn.unwrap();
        let bed =
            overlay_screen_pos([bx as f32 + 0.5, by as f32], [10.0, 20.0], map_offset, map_scale);
        assert_eq!(bed, [430.0, 240.0]);
    }

    #[test]
    fn boss_bag_set_matches_itemid_1383() {
        // `ItemID.cs:1213`: the 21 boss-bag kinds.
        for kind in [3318, 3325, 3332, 3860, 4782, 4957, 5111] {
            assert!(is_boss_bag(kind));
        }
        for kind in [8, 9, 23, 3317, 5112] {
            assert!(!is_boss_bag(kind));
        }
    }

    #[test]
    fn ping_pool_expiry_and_cap() {
        // `PingMapLayer.cs:49-56` (the 100 cap) + `:34-45` (wall-clock
        // `DateTime.Now - Time`, dropped only once `> 15.0`); the 5-frame
        // cycle rows at 10 Hz (`c1872`).
        let mut m = WorldMap::new(&World::new("t".into(), 64, 128));
        let t0 = std::time::Instant::now();
        for i in 0..100 {
            m.add_ping_at([i as f32, i as f32], t0);
        }
        assert_eq!(m.pings.len(), 100);
        m.add_ping([50.0, 50.0]);
        assert_eq!(m.pings.len(), 100, "the cap");
        // Exactly 15.0 s is still drawn/kept (C# removes only `> 15.0`).
        m.age_pings_at(t0 + std::time::Duration::from_millis(15_000));
        assert_eq!(m.pings.len(), 100);
        m.age_pings_at(t0 + std::time::Duration::from_millis(14_900));
        let rows: Vec<usize> = m
            .pings
            .iter()
            .map(|(_, age)| ((age * 10.0) as usize) % 5)
            .collect();
        assert_eq!(rows[0], 4, "14.9 s -> row 4");
        // c6399: `PingMapLayer.cs:41-45` draws the ping first and removes it
        // only AFTER the draw when `totalSeconds > 15.0` — one final drawn frame.
        m.age_pings_at(t0 + std::time::Duration::from_millis(15_100));
        assert_eq!(m.pings.len(), 100, "the >15 s frame is still drawn once");
        m.age_pings_at(t0 + std::time::Duration::from_millis(15_100));
        assert!(m.pings.is_empty(), "the 15 s expiry after that frame");
    }

    /// S1-L-4 — `TeleportPylonsMapLayer.cs:73-79`: the marker anchor is
    /// `PositionInTiles.ToVector2() + (1.5, 2)`, centre-aligned, through the
    /// context transform (`MapOverlayDrawContext.cs:44-46`).
    #[test]
    fn s1_l_4_the_pylon_marker_anchor_is_the_csharp_offset() {
        let (map_pos, map_off, map_scale) = ([0.0f32, 0.0], [100.0f32, 50.0], 2.0f32);
        let pylon = (40i16, 30i16);
        let anchor = [pylon.0 as f32 + 1.5, pylon.1 as f32 + 2.0];
        let screen = [
            (anchor[0] - map_pos[0]) * map_scale + map_off[0],
            (anchor[1] - map_pos[1]) * map_scale + map_off[1],
        ];
        assert_eq!(screen, [183.0, 114.0]);
    }

    /// S1-L-4 — `TeleportPylonsMapLayer.IsRevealed` (`:112-119`) + the port's
    /// bounds guard: with the team seed on, the fog hides an unexplored pylon;
    /// without it the answer is a flat true; out-of-bounds never panics.
    #[test]
    fn s1_l_4_the_pylon_reveal_gate_follows_the_team_seed() {
        let world = World::new("t".into(), 200, 200);
        let mut m = WorldMap::new(&world);
        assert!(!m.tile_revealed(&world, 40, 30), "nothing explored yet");
        let i = world.index(40, 30);
        m.tiles[i].light = 1;
        assert!(m.tile_revealed(&world, 40, 30), "light > 0 reveals");
        assert!(!m.tile_revealed(&world, -1, -1), "out of bounds is unrevealed");
        assert!(!m.tile_revealed(&world, 5000, 5000), "and never panics");
    }

    /// S1-L-4 — `DigtoiseMapLayer.cs:13-25`: the scan takes the first active
    /// 1098/1123 owned by the local player (`owner == localPlayer.whoAmI`,
    /// the port's `local_id`), yields `Bottom` and the `spriteDirection`.
    #[test]
    fn s1_l_4_the_digtoise_marker_is_the_local_players_first_tracker() {
        let world = World::new("t".into(), 200, 200);
        let player = Player::spawn(&world);
        let local_id = 2u8;
        let mut pool = crate::projectile::ProjectilePool::new();
        assert!(digtoise_marker(Some(&player), &pool, local_id).is_none(), "none spawned");
        // Foreign-owned Digtoise stay invisible to the local map — including
        // slot 0, which is not the local player's whoAmI here (c6487/c6489).
        pool.spawn(1098, 3, Vec2::ZERO, Vec2::ZERO, 0, 0.0, false);
        pool.spawn(1098, 0, Vec2::ZERO, Vec2::ZERO, 0, 0.0, false);
        // A non-Digtoise local projectile does not qualify either.
        pool.spawn(1, local_id, Vec2::ZERO, Vec2::ZERO, 0, 0.0, false);
        assert!(digtoise_marker(Some(&player), &pool, local_id).is_none());
        // The local Digtoise does: `Bottom = pos + (w/2, h)`. Its width and
        // direction come from the spawn's data defaults, so the test pins the
        // formula rather than the projectile's own fields.
        let idx = pool
            .spawn(1098, local_id, Vec2::new(160.0, 320.0), Vec2::ZERO, 0, 0.0, false)
            .unwrap();
        let p = &pool.slots()[idx];
        let (bottom, _dir) = digtoise_marker(Some(&player), &pool, local_id).unwrap();
        assert_eq!(
            bottom,
            [p.pos.x + p.w * 0.5, p.pos.y + p.h],
            "Bottom = pos + (w/2, h)"
        );
        // No local player, no marker (`Main.LocalPlayer` gates the scan).
        assert!(digtoise_marker(None, &pool, local_id).is_none());
    }

    /// W4-e17 — `TeleportPylonsMapLayer.DrawLine` (`:18-28`): the segment
    /// count is `Min(5, (int)Distance)`, the scale `(num/num2/16, width/16)`,
    /// the rotation `(end-start).ToRotation()`; a sub-1-px line draws nothing.
    #[test]
    fn w4_e17_the_pylon_line_segments_follow_drawline() {
        // A 100-px horizontal line: 5 segments, each 20 px long (scale_x
        // 20/16), 6 px thick (scale_y 6/16), rotation 0.
        let (n, rot, sx, sy) = pylon_line_segments([0.0, 0.0], [100.0, 0.0], 6.0);
        assert_eq!(n, 5);
        assert_eq!(rot, 0.0);
        assert_eq!(sx, 20.0 / 16.0);
        assert_eq!(sy, 6.0 / 16.0);
        // A 3-px line: only 3 segments (the (int)num truncation).
        let (n, _, sx, _) = pylon_line_segments([0.0, 0.0], [3.9, 0.0], 2.0);
        assert_eq!(n, 3);
        assert_eq!(sx, 3.9 / 3.0 / 16.0);
        // A sub-1-px line draws nothing.
        let (n, _, _, _) = pylon_line_segments([0.0, 0.0], [0.5, 0.0], 6.0);
        assert_eq!(n, 0);
        // A vertical line rotates +pi/2 (ToRotation = atan2(dy, dx)).
        let (_, rot, _, _) = pylon_line_segments([0.0, 0.0], [0.0, 50.0], 2.0);
        assert!((rot - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        // The white pass is 2 px thick.
        let (_, _, _, sy) = pylon_line_segments([0.0, 0.0], [100.0, 0.0], 2.0);
        assert_eq!(sy, 2.0 / 16.0);
    }

    /// W4-f29 fix F1 — `MapOverlayDrawContext.cs:57-65`: the line endpoint is
    /// the rect centre of the aligned, scaled marker, with the rect ctor's
    /// `(int)` truncations on the top-left AND the size, then integer halves.
    #[test]
    fn w4_f29_pylon_line_endpoint_is_the_rect_centre() {
        // pylon (40, 30): position = (41.5, 32); map_position 0, offset
        // (100,50), scale 2, num = 1, frame (22, 40).
        // pos = (83, 64) + (100,50) = (183, 114); origin = (11, 20);
        // top_left = (172, 94); w = 22, h = 40; centre = (183, 114).
        let got = unclamped_center_int(
            [41.5, 32.0],
            [22.0, 40.0],
            [0.0, 0.0],
            [100.0, 50.0],
            2.0,
            1.0,
            ALIGN_CENTER,
        );
        assert_eq!(got, [183.0, 114.0]);
        // The fractional case the float centre got wrong: pylon (40.2,
        // 30.4) -> position (41.7, 32.4); offset (100.7, 50.9), scale 2 ->
        // pos = (184.1, 115.7); frame (28, 38), num = draw_scale 0.7 * 1.5
        // = 1.05; origin = (14, 19); top_left = (169.4, 95.75) truncates to
        // (169, 95); w = (28*1.05) = 29 (int), h = (38*1.05) = 39 (int);
        // centre = (169 + 14, 95 + 19) = (183, 114). The float centre would
        // answer (184.1, 115.65) — up to 1 px of drift per endpoint.
        let got = unclamped_center_int(
            [41.7, 32.4],
            [28.0, 38.0],
            [0.0, 0.0],
            [100.7, 50.9],
            2.0,
            1.05,
            ALIGN_CENTER,
        );
        assert_eq!(got, [183.0, 114.0]);
    }

    /// W4-e17 — `DrawClamped`'s rect pull-back
    /// (`MapOverlayDrawContext.cs:132-184`): an onscreen rect stays put; an
    /// off-left rect snaps its x to the border and shifts y along the ray
    /// from the screen centre; the Y pass reads the already-shifted rect.
    #[test]
    fn w4_e17_the_clamped_region_pulls_back_to_the_border() {
        let screen = [800.0f32, 600.0];
        let border = 10;
        // An onscreen rect: unchanged, onScreen true.
        let (rx, ry, dp, on) =
            clamp_draw_region(100, 100, 28, 38, [114.0, 119.0], border, screen);
        assert_eq!((rx, ry), (100, 100));
        assert_eq!(dp, [114.0, 119.0]);
        assert!(on);
        // An off-left rect: x snaps to 10, y shifts by the ray's slope.
        // mid = ((10 + 790)/2, (10 + 590)/2) = (400, 300). The rect top-left
        // (-50, 200): dx = -450, dy = -100, over = -60 → shift_y =
        // (int)(-60 / -450 * -100) = (int)(-13.33) = -13. x -= -60 → 10,
        // y -= -13 → 213. draw_pos = (-50+14, 200+19) + (60, 13).
        let pos = [-36.0, 219.0]; // top-left + origin (14, 19)
        let (rx, ry, dp, on) = clamp_draw_region(-50, 200, 28, 38, pos, border, screen);
        assert_eq!((rx, ry), (10, 213));
        assert_eq!(dp, [pos[0] + 60.0, pos[1] + 13.0]);
        assert!(!on);
        // An off-right rect: x snaps so rx + rw == max_x (790).
        let (rx, _, _, on) = clamp_draw_region(900, 100, 28, 38, [914.0, 119.0], border, screen);
        assert_eq!(rx + 28, 790);
        assert!(!on);
        // An off-bottom rect: y snaps so ry + rh == max_y (590).
        let (_, ry, _, on) = clamp_draw_region(100, 700, 28, 38, [114.0, 719.0], border, screen);
        assert_eq!(ry + 38, 590);
        assert!(!on);
        // W4-f29 fix F2 — `:185` `rectangle.Contains(MouseScreen.ToPoint())`
        // is HALF-OPEN: the clamped rect (10, 213, 28, 38) hovers at the
        // near edges but NOT at x+w / y+h; the mouse truncates to int first.
        assert!(rect_contains_int(10, 213, 10, 213, 28, 38), "near corner");
        assert!(rect_contains_int(37, 250, 10, 213, 28, 38), "last column/row");
        assert!(!rect_contains_int(38, 213, 10, 213, 28, 38), "x+w excluded");
        assert!(!rect_contains_int(10, 251, 10, 213, 28, 38), "y+h excluded");
        assert!(!rect_contains_int(9, 213, 10, 213, 28, 38), "x-1 excluded");
        // The float mouse (37.9, 250.9) truncates to (37, 250) — inside.
        assert!(rect_contains_int(37.9f32 as i32, 250.9f32 as i32, 10, 213, 28, 38));
    }

    /// W4-f29 — `MapOverlayDrawContext.cs:67-116`: an on-screen rect is
    /// unchanged (the pure pull-back's identity case, folded beside the
    /// e17 witness above).
    #[test]
    fn w4_f29_clamped_region_on_screen_unchanged() {
        let (rx, ry, dp, on) =
            clamp_draw_region(189, 130, 22, 40, [200.0, 150.0], 10, [800.0, 600.0]);
        assert_eq!((rx, ry), (189, 130));
        assert_eq!(dp, [200.0, 150.0]);
        assert!(on);
    }

    /// W4-f29 — `MapOverlayDrawContext.cs:79-87`: a left-overflow rect
    /// clamps to the border and projects Y toward the centre with the
    /// integer `(int)(over/d*other)` truncation.
    #[test]
    fn w4_f29_clamped_region_left_overflow() {
        // top-left (-6, 280), w 22 h 40, screen 800x600, border 10:
        // mid = (400, 300); dx = -6-400 = -406, dy = 280-300 = -20,
        // over = -6-10 = -16, shift_y = (int)(-16/-406*-20) = (int)(-0.788)
        // = 0 (truncation toward zero). x -= -16 -> 10; y -= 0 -> 280.
        let (rx, ry, _, on) =
            clamp_draw_region(-6, 280, 22, 40, [5.0, 300.0], 10, [800.0, 600.0]);
        assert_eq!(rx, 10, "clamped to the left border");
        assert_eq!(ry, 280);
        assert!(!on);
    }

    /// W4-e17 — the pylon marker frame is `SpriteFrame(11, 1, col, 0)` with
    /// the default PaddingX 2 (`SpriteFrame.cs:72-77`): the 330-px sheet's
    /// cell is 28 px wide (330/11 - 2), NOT 30; the height is the full 38
    /// (RowCount 1 → no Y padding). The column step is 30 px.
    #[test]
    fn w4_e17_the_pylon_marker_frame_is_28_wide() {
        let (sheet_w, sheet_h) = (330u32, 38u32);
        let cell_w = (sheet_w / 11 - 2) as f32;
        let cell_h = sheet_h as f32;
        let step = (sheet_w / 11) as f32;
        assert_eq!(cell_w, 28.0);
        assert_eq!(cell_h, 38.0);
        assert_eq!(step, 30.0);
        // Column 6 (the snow pylon) starts at 180 px, spans 180..208.
        assert_eq!(6.0 * step, 180.0);
        assert_eq!(6.0 * step + cell_w, 208.0);
    }

    /// c0734 — `OutlinedDrawRenderTargetContent.cs:16-23` +
    /// `AnOutlinedDrawRenderTargetContent.cs:38-62`: the boss-bag icon draws
    /// through a `(W+8) x (H+8)` target with the content at `(4, 4)`, 8 black
    /// Manhattan-4 copies and 4 radius-2 border copies (hover box = target).
    #[test]
    fn c0734_boss_bag_icon_uses_the_8px_outlined_target() {
        let (target, content) = outlined_icon_layout([20.0, 18.0]);
        assert_eq!(target, [28.0, 26.0], "W+8 x H+8");
        assert_eq!(content, [4.0, 4.0], "DrawTheContent at (4, 4)");
        assert_eq!(OUTLINE_BLACK_OFFSETS.len(), 8, "8 black copies");
        assert_eq!(OUTLINE_BORDER_OFFSETS.len(), 4, "4 border copies");
        for [dx, dy] in OUTLINE_BLACK_OFFSETS {
            assert_eq!(dx.abs() + dy.abs(), 4.0, "Manhattan radius 4");
        }
        for [dx, dy] in OUTLINE_BORDER_OFFSETS {
            assert_eq!(dx.abs() + dy.abs(), 2.0, "Manhattan radius 2");
        }
    }

    /// c0735 — `TeamBasedSpawnMapLayer.cs:10-21` +
    /// `ExtraSpawnPointManager.TryGetExtraSpawnPointForTeam`
    /// (`ExtraSpawnPointManager.cs:18-38`): the local player's team looks up
    /// `extraSpawnPoints[team]`, and `Extra_282` draws frame
    /// `(6, 1, (byte)team, 0)` (`SpriteFrame.cs:72-77`): cell `W/6 - 2` wide,
    /// full height, column step `W/6`.
    #[test]
    fn c0735_team_spawn_layer_reads_the_team_point_and_frame() {
        let ledger = [(10i16, 20i16), (30, 40), (50, 60)];
        assert_eq!(
            extra_spawn_point_for_team(false, 1, &ledger),
            None,
            "seed gate off"
        );
        assert_eq!(
            extra_spawn_point_for_team(true, -1, &ledger),
            None,
            "team < 0"
        );
        assert_eq!(
            extra_spawn_point_for_team(true, 3, &ledger),
            None,
            "team >= extraSpawnPoints.Length"
        );
        assert_eq!(
            extra_spawn_point_for_team(true, 2, &ledger),
            Some([50.0, 60.0]),
            "extraSpawnPoints[team]"
        );
        // 600x20 sheet, 6 columns -> num = 100, cell 98 x 20, step 100.
        let (uv0, size0) = team_spawn_frame(600, 20, [0.0, 0.0, 1.0, 1.0], 0);
        assert_eq!(size0, [98.0, 20.0]);
        assert!(uv0[0].abs() < 1e-6);
        assert!((uv0[2] - 98.0 / 600.0).abs() < 1e-6);
        let (uv5, _) = team_spawn_frame(600, 20, [0.0, 0.0, 1.0, 1.0], 5);
        assert!((uv5[0] - 500.0 / 600.0).abs() < 1e-6, "col 5 starts at 500");
        assert!((uv5[2] - 598.0 / 600.0).abs() < 1e-6, "598 = 500 + 98");
    }

    /// A07-0006 — `MapOverlayDrawContext.cs:41`/`:220` + `Main.cs:57223`:
    /// the minimap clip is the XNA `Rectangle(miniMapX, miniMapY, miniMapWidth,
    /// miniMapHeight)` that the caller builds as `mm_panel` =
    /// `scale_rect([origin_raw.x, origin_raw.y, 240, 240], map_scale)`, i.e.
    /// `[x, y, w, h]`. The old `c[2] - c[0]` reading treated the width as an
    /// x-coordinate (negative on any normal screen) and culled every layer.
    #[test]
    fn a07_0006_minimap_clip_rect_is_xywh_rectangle() {
        // 1920x1080 screen, MapScale 0.75: origin_raw = (1628, 0) -> mm_panel
        // = (1221, 0, 180, 180) (the same `scale_rect` the draw caller uses).
        let panel = crate::ui::minimap::scale_rect([1628.0, 0.0, 240.0, 240.0], 0.75);
        assert_eq!(panel, [1221.0, 0.0, 180.0, 180.0]);
        // Inside the panel: near corner, middle, last truncated column/row.
        assert!(clip_contains_int(panel, [1221.0, 0.0]), "panel origin");
        assert!(clip_contains_int(panel, [1300.0, 90.0]), "panel centre");
        assert!(clip_contains_int(panel, [1400.9, 179.9]), "last px column/row");
        // Half-open `Rectangle.Contains`: far edge x+w / y+h and beyond culled.
        assert!(!clip_contains_int(panel, [1401.0, 90.0]), "x+w excluded");
        assert!(!clip_contains_int(panel, [1300.0, 180.0]), "y+h excluded");
        assert!(!clip_contains_int(panel, [1220.0, 90.0]), "left of panel");
        assert!(!clip_contains_int(panel, [1300.0, -1.0]), "above panel");
        assert!(!clip_contains_int(panel, [1500.0, 90.0]), "right of panel");
        // The regression: reading `panel[2]` (= 180) as x1 computed width
        // 180 - 1221 = -1041, so `rect_contains_int` rejected even the origin.
        assert!(!rect_contains_int(
            1221,
            0,
            1221,
            0,
            180 - 1221,
            180 - 0
        ));
        // A panel not touching the origin (second monitor / shifted origin):
        // still cuts on its own [x, x+w) x [y, y+h) box, not on x1/y1.
        let shifted = [2000.0f32, 300.0, 180.0, 180.0];
        assert!(clip_contains_int(shifted, [2000.0, 300.0]), "near corner");
        assert!(clip_contains_int(shifted, [2179.9, 479.9]), "last px column/row");
        assert!(!clip_contains_int(shifted, [2180.0, 300.0]), "far x");
        assert!(!clip_contains_int(shifted, [2000.0, 480.0]), "far y");
    }
}

