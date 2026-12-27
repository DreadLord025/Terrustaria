//! A07-0031 — the layer-9 golf HUD pair:
//! `Main.DrawInterface_Resources_GolfPower` (`Main.cs:44660-44691`) and
//! `Main.DrawInterface_GolfBallIndicator` (`Main.cs:44693-44729`), called from
//! `DrawInterface_9_WireSelection` (`:47429-47437`) inside `if (!hideUI)`
//! before `WiresUI.HandleWiresUI`.
//!
//! Layer 9 rides the UI-scaled batch (`InterfaceScaleType.UI`), so every world
//! position is the C# `(world - Camera.ScaledPosition) * RenderZoom / UIScale`.
//! The port's `draw_cam`/`world_zoom` produce physical pixels
//! (`(p - draw_cam) * world_zoom + screen/2`), which is divided by `UIScale`
//! here to reach the logical UI coordinates the `ui` range draws in.
//!
//! Deviations: none in geometry. `FancyGolfPredictionLine` is a separate
//! pass and not part of this finding.

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::assets;

/// `(world - Camera.ScaledPosition) * GameViewMatrix.RenderZoom / UIScale`
/// (`Main.cs:44682-44684`, `:44702-44704`) in the port's physical-pixel
/// transform, divided by `ui_scale`.
pub(crate) fn ui_point_from_world(
    p: Vec2,
    draw_cam: Vec2,
    world_zoom: f32,
    screen: Vec2,
    ui_scale: f32,
) -> Vec2 {
    let inv = if ui_scale > 0.0 { 1.0 / ui_scale } else { 1.0 };
    ((p - draw_cam) * world_zoom + screen * 0.5) * inv
}

/// `Main.cs:44682-44686`: `position = LocalPlayer.Bottom - ScaledPosition`,
/// `*= RenderZoom`, `/= UIScale`, `X -= 27`, `Y += 14`.
pub(crate) fn golf_power_bar_pos(
    player_bottom: Vec2,
    draw_cam: Vec2,
    world_zoom: f32,
    screen: Vec2,
    ui_scale: f32,
) -> [f32; 2] {
    let p = ui_point_from_world(player_bottom, draw_cam, world_zoom, screen, ui_scale);
    [p.x - 27.0, p.y + 14.0]
}

/// `Main.cs:44688`: the fill's source width `(int)(54f * relativeStrength)`.
pub(crate) fn golf_fill_width(relative_strength: f32) -> i32 {
    (54.0 * relative_strength) as i32
}

/// `MathHelper.Clamp` (two comparisons: never panics on min > max / NaN).
fn xna_clamp(v: f32, min: f32, max: f32) -> f32 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// XNA `Vector2.ToRotation` (`Math.Atan2(Y, X)` in double, cast to float).
fn xna_to_rotation(v: Vec2) -> f32 {
    (v.y as f64).atan2(v.x as f64) as f32
}

/// XNA `Vector2.ToRotationVector2`: `(cos, sin)` in double, cast to float.
fn xna_rotation_vector2(r: f32) -> Vec2 {
    let r = r as f64;
    Vec2::new(r.cos() as f32, r.sin() as f32)
}

/// `Main.cs:44702-44712`: the resting-ball arrow's anchor, rotation and fade.
///
/// `ball_top` is `Projectile.Top`, `player_pos`/`ball_pos` are
/// `Player.position`/`Projectile.position` (the distance fade), and
/// `unscaled_size` is `Camera.UnscaledSize` = the logical screen (`ui_screen`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn golf_ball_indicator_pose(
    ball_top: Vec2,
    player_pos: Vec2,
    ball_pos: Vec2,
    draw_cam: Vec2,
    world_zoom: f32,
    screen: Vec2,
    ui_scale: f32,
    unscaled_size: Vec2,
    anim_time: f32,
) -> ([f32; 2], f32, f32) {
    let vector = ui_point_from_world(ball_top, draw_cam, world_zoom, screen, ui_scale);
    let num = xna_clamp(((player_pos - ball_pos).length() - 150.0) / 50.0, 0.0, 1.0);
    let lo = 20.0f32;
    let max_x = unscaled_size.x - 20.0;
    let max_y = unscaled_size.y - 20.0;
    let mut v2 = Vec2::new(
        xna_clamp(vector.x, lo, max_x),
        xna_clamp(vector.y, lo, max_y),
    );
    let mut num2 = 0.0f32;
    if v2 != vector {
        num2 = xna_to_rotation(v2 - vector) + std::f32::consts::FRAC_PI_2;
    }
    let amount = (anim_time * 4.0).sin() * 0.5 + 0.5;
    let dir = xna_rotation_vector2(num2 + std::f32::consts::FRAC_PI_2);
    v2 -= dir * (amount * 5.0 + 14.0);
    ([v2.x, v2.y], num2, num)
}

/// `Main.cs:44687-44688`: the swing bar panel + the strength fill.
pub(crate) fn draw_golf_power(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    pos: [f32; 2],
    relative_strength: f32,
) {
    let white = [1.0; 4];
    if let Some(panel) = lookups.golf_swing_bar_panel.as_ref() {
        crate::ui::push_whole(
            r,
            lookups,
            panel,
            [pos[0], pos[1], panel.width as f32, panel.height as f32],
            white,
        );
    }
    if let Some(fill) = lookups.golf_swing_bar_fill.as_ref() {
        let w = golf_fill_width(relative_strength).min(fill.width as i32);
        let h = 14i32.min(fill.height as i32);
        if w > 0 && h > 0 {
            let (aw, ah) = (lookups.atlas_size.0 as f32, lookups.atlas_size.1 as f32);
            let uv = [
                fill.x as f32 / aw,
                fill.y as f32 / ah,
                (fill.x + w as u32) as f32 / aw,
                (fill.y + h as u32) as f32 / ah,
            ];
            r.push_ui_sprite(pos, [w as f32, h as f32], uv, white);
        }
    }
}

/// One XNA `spriteBatch.Draw(sheet, position, srcRect, color, rot, origin,
/// scale, None, 0)` in the `ui` range: `src` is `(x, y, w, h)` in atlas
/// pixels, `origin_px` is in source pixels (XNA convention), so the pre-rotation
/// top-left is `anchor - R(rot) * (origin_px * scale)`.
#[allow(clippy::too_many_arguments)]
fn push_sheet_origin_rot(
    r: &mut SpriteRenderer,
    atlas: (u32, u32),
    src: (u32, u32, u32, u32),
    anchor: [f32; 2],
    origin_px: [f32; 2],
    scale: f32,
    rot: f32,
    color: [f32; 4],
) {
    let (aw, ah) = (atlas.0 as f32, atlas.1 as f32);
    let (sx, sy, sw, sh) = (src.0 as f32, src.1 as f32, src.2 as f32, src.3 as f32);
    let uv = [
        sx / aw,
        sy / ah,
        (sx + sw) / aw,
        (sy + sh) / ah,
    ];
    let ox = origin_px[0] * scale;
    let oy = origin_px[1] * scale;
    let (s, c) = rot.sin_cos();
    let tl = [
        anchor[0] - (ox * c - oy * s),
        anchor[1] - (ox * s + oy * c),
    ];
    r.push_ui_sprite_rot(tl, [sw * scale, sh * scale], uv, color, rot);
}

/// XNA `Color * float` (truncating every channel) of a byte colour, as a float
/// tint: `mul_bytes` = `crate::ui::color::mul`.
fn xna_color_mul_bytes(c: [u8; 4], f: f32) -> [u8; 4] {
    crate::ui::color::mul(c, f)
}

fn xna_color_bytes_tint(c: [u8; 4]) -> [f32; 4] {
    crate::ui::color::tint(c)
}

/// `Main.cs:44713-44727`: the resting-ball arrow — shadow, 4 black glyphs on a
/// radius-2 ring, 4 white glyphs at the anchor, then the `mouseColor` arrow
/// (`value.Frame(2)` = 2 horizontal frames: frame 0 main/shadow, frame 1 glyph).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_golf_ball_indicator(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    pos: [f32; 2],
    rotation: f32,
    alpha: f32,
    mouse_color: [u8; 4],
    anim_time: f32,
) {
    let Some(arrow) = lookups.golf_ball_arrow.as_ref() else {
        return;
    };
    let atlas = lookups.atlas_size;
    let fw = arrow.width / 2;
    let fh = arrow.height;
    if fw == 0 || fh == 0 {
        return;
    }
    let frame0 = (arrow.x, arrow.y, fw, fh);
    let frame1 = (arrow.x + fw, arrow.y, fw, fh);
    // `rectangle.Size() * (0.5, 1)` (`:44715`) — origin in frame pixels.
    let origin = [fw as f32 * 0.5, fh as f32];
    const SCALE: f32 = 1.5;
    let white = xna_color_bytes_tint(xna_color_mul_bytes([255; 4], alpha));
    // `Color.White * num` then `* 0.8f` (two XNA byte truncations).
    let white08 = xna_color_bytes_tint(xna_color_mul_bytes(
        xna_color_mul_bytes([255; 4], alpha),
        0.8,
    ));
    let black = xna_color_bytes_tint(xna_color_mul_bytes([0, 0, 0, 255], alpha));
    let mouse = xna_color_bytes_tint(xna_color_mul_bytes(mouse_color, alpha));

    // 1. Shadow: `vector2 + (-4, 4) * 1.5`, the `rectangle` (frame 0) source
    //    on `GolfBallArrowShadow`, `White * num`.
    if let Some(shadow) = lookups.golf_ball_arrow_shadow.as_ref() {
        let sw = fw.min(shadow.width);
        let sh = fh.min(shadow.height);
        if sw > 0 && sh > 0 {
            push_sheet_origin_rot(
                r,
                atlas,
                (shadow.x, shadow.y, sw, sh),
                [pos[0] - 4.0 * 1.5, pos[1] + 4.0 * 1.5],
                origin,
                SCALE,
                rotation,
                white,
            );
        }
    }
    // 2. Four black glyphs (`value2` = frame 1) on a radius-2 ring:
    //    `vector2 + ToRotationVector2(2*PI*num3 + num2) * Lerp(2, 2, amount)`.
    let _ = anim_time; // the C# Lerp(2,2)/Lerp(1,1)/Lerp(0,0) are constant
    for i in 0..4 {
        let num3 = i as f32 * 0.25;
        let off = xna_rotation_vector2(std::f32::consts::TAU * num3 + rotation) * 2.0;
        push_sheet_origin_rot(
            r,
            atlas,
            frame1,
            [pos[0] + off.x, pos[1] + off.y],
            origin,
            SCALE,
            rotation,
            black,
        );
    }
    // 3. Four white glyphs (`frame 1`) at the anchor: `Lerp(0, 0, amount)` = 0,
    //    `White * num * 0.8f`.
    for _ in 0..4 {
        push_sheet_origin_rot(r, atlas, frame1, pos, origin, SCALE, rotation, white08);
    }
    // 4. The arrow itself (`rectangle` = frame 0), `mouseColor * num`.
    push_sheet_origin_rot(r, atlas, frame0, pos, origin, SCALE, rotation, mouse);
}

/// Everything the layer-9 pair reads, snapshotted from `App` by the caller so
/// no GPU/App borrow is held across the call.
pub(crate) struct GolfLayer9Inputs<'a> {
    pub player: Option<&'a crate::player::Player>,
    pub held_kind: u16,
    pub held_count: u32,
    pub projectiles: &'a [crate::projectile::Projectile],
    pub local_id: i32,
    pub golf_state: &'a tr_core::golf_state::GolfState,
    pub draw_cam: Vec2,
    pub world_zoom: f32,
    pub screen: Vec2,
    pub ui_scale: f32,
    pub ui_screen: Vec2,
    pub anim_time: f32,
    pub mouse_color: [u8; 4],
}

/// `DrawInterface_Resources_GolfPower` + `DrawInterface_GolfBallIndicator`
/// (`Main.cs:47431-47435`, bodies `:44660-44729`).
pub(crate) fn draw_layer9(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    inp: &GolfLayer9Inputs<'_>,
) {
    // `Item.IsAir`: a zero stack is air (type 0), whatever the stale kind.
    let held_kind = if inp.held_count > 0 { inp.held_kind } else { 0 };
    // --- DrawInterface_Resources_GolfPower (`:44660-44691`) ---
    let helper = inp
        .projectiles
        .iter()
        .find(|q| q.active && q.owner as i32 == inp.local_id && q.kind == 722);
    if let (Some(helper), Some(player)) = (helper, inp.player) {
        let (hcx, hcy) = helper.center();
        let helper_center = Vec2::new(hcx, hcy);
        let (pbx, pby) = player.bottom();
        let player_bottom = Vec2::new(pbx, pby);
        // `GolfHelper.FindGolfBallForHelper` (`GolfHelper.cs:386-398`):
        // active golf ball of the helper's owner passing `ValidateShot`.
        let ball_center = inp.projectiles.iter().find_map(|q| {
            if !(q.active
                && tr_core::golf_state::is_a_golf_ball(q.kind as i32)
                && q.owner == helper.owner)
            {
                return None;
            }
            let (cx, cy) = q.center();
            let c = Vec2::new(cx, cy);
            let (valid, _) = tr_core::golf::validate_shot(
                c,
                player_bottom,
                player.facing,
                helper_center - c,
            );
            valid.then_some(c)
        });
        if let Some(ball_center) = ball_center {
            let club = tr_core::golf::get_club_properties(held_kind as i32);
            let relative = tr_core::golf::calculate_shot_strength_from_helper(
                helper.ai[0],
                helper_center,
                ball_center,
                club,
            )
            .relative_strength;
            // `if (!(relativeStrength < 0.001f))` (`Main.cs:44680`).
            if !(relative < 0.001) {
                let pos = golf_power_bar_pos(
                    player_bottom,
                    inp.draw_cam,
                    inp.world_zoom,
                    inp.screen,
                    inp.ui_scale,
                );
                draw_golf_power(r, lookups, pos, relative);
            }
        }
    }

    // --- DrawInterface_GolfBallIndicator (`:44693-44729`) ---
    // `Item.IsAGolfingItem(LocalPlayer.HeldItem)` (`Item.cs:40171-40183`).
    let held_shoot = crate::registry::get(held_kind)
        .and_then(|d| d.projectile)
        .unwrap_or(0) as i32;
    let golfing = tr_core::golf_state::is_a_golfing_item(held_kind as i32, held_shoot);
    if golfing {
        if let Some(player) = inp.player {
            let ball = inp.golf_state.last_hit_golf_ball().and_then(|stored| {
                let q = inp.projectiles.get(stored.who_am_i)?;
                let (cx, cy) = q.center();
                let live = tr_core::golf_state::GolfBall {
                    who_am_i: stored.who_am_i,
                    kind: q.kind as i32,
                    owner: q.owner as i32,
                    active: q.active,
                    position: q.pos,
                    center: Vec2::new(cx, cy),
                    ai1: q.ai[1],
                    local_ai1: q.local_ai[1],
                };
                let ball = inp.golf_state.last_hit_ball_for_draw(Some(&live), inp.local_id)?;
                let oldest = q
                    .old_pos
                    .get(q.trail_len.saturating_sub(1).min(q.old_pos.len() - 1))
                    .copied()
                    .unwrap_or(ball.position);
                Some((q, ball, oldest))
            });
            if let Some((q, ball, oldest)) = ball {
                // `GolfHelper.IsGolfBallResting(lastHitBall)` (`:400-407`).
                if tr_core::golf::is_golf_ball_resting(ball.local_ai1, ball.position, oldest) {
                    let ball_top = Vec2::new(q.pos.x + q.w * 0.5, q.pos.y);
                    let (pos, rot, alpha) = golf_ball_indicator_pose(
                        ball_top,
                        Vec2::new(player.x, player.y),
                        ball.position,
                        inp.draw_cam,
                        inp.world_zoom,
                        inp.screen,
                        inp.ui_scale,
                        inp.ui_screen,
                        inp.anim_time,
                    );
                    draw_golf_ball_indicator(
                        r,
                        lookups,
                        pos,
                        rot,
                        alpha,
                        inp.mouse_color,
                        inp.anim_time,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A07-0031 — `Main.cs:44682-44686`: the swing bar sits 27 px left and
    /// 14 px below `LocalPlayer.Bottom`, in `UIScale`-logical space
    /// (`physical / UIScale`), independent of the camera position.
    #[test]
    fn a07_0031_golf_power_bar_anchors_below_player_bottom() {
        let cam = Vec2::new(500.0, 400.0);
        let screen = Vec2::new(1920.0, 1080.0);
        let zoom = 1.0;
        // Camera centre maps to the screen centre; bottom 60 px below it.
        let bottom = cam + Vec2::new(0.0, 60.0);
        let p1 = golf_power_bar_pos(bottom, cam, zoom, screen, 1.0);
        assert!((p1[0] - (960.0 - 27.0)).abs() < 1e-3, "x {p1:?}");
        assert!((p1[1] - (540.0 + 60.0 + 14.0)).abs() < 1e-3, "y {p1:?}");
        // At UIScale 2 the physical pixel position is halved (logical space).
        let p2 = golf_power_bar_pos(bottom, cam, zoom, screen, 2.0);
        let inv = 1.0 / 2.0;
        assert!(
            (p2[0] - ((960.0 + 0.0) * inv - 27.0)).abs() < 1e-3,
            "ui-scaled x {p2:?}"
        );
        assert!(
            (p2[1] - ((540.0 + 60.0) * inv + 14.0)).abs() < 1e-3,
            "ui-scaled y {p2:?}"
        );
        // Zoom scales the world offset: 2x zoom pushes the 60 px offset to 120.
        let p3 = golf_power_bar_pos(bottom, cam, 2.0, screen, 1.0);
        assert!((p3[1] - (540.0 + 120.0 + 14.0)).abs() < 1e-3, "zoom y {p3:?}");
    }

    /// `Main.cs:44688`: the fill source width is `(int)(54f * relativeStrength)`
    /// (truncating), never wider than the sheet.
    #[test]
    fn a07_0031_golf_fill_width_truncates_54_scale() {
        assert_eq!(golf_fill_width(0.5), 27);
        assert_eq!(golf_fill_width(0.999), 53);
        assert_eq!(golf_fill_width(1.0), 54);
        assert_eq!(golf_fill_width(0.0), 0);
    }

    /// A07-0031 — `Main.cs:44702-44727`: the resting-ball indicator clamps its
    /// arrow inside the logical screen (`[20, UnscaledSize - 20]`), rotates a
    /// clamped arrow toward the ball, fades with distance `(d-150)/50`
    /// clamped 0..1, and pulses its retraction with `sin(GlobalTime*4)`.
    #[test]
    fn a07_0031_golf_ball_indicator_pose_clamps_rotates_and_fades() {
        let cam = Vec2::new(1000.0, 1000.0);
        let screen = Vec2::new(1600.0, 900.0);
        let unscaled = Vec2::new(1600.0, 900.0);
        // Ball at screen centre, player 170 px away -> alpha (170-150)/50 = 0.4.
        let ball_top = cam;
        let (pos, rot, alpha) = golf_ball_indicator_pose(
            ball_top,
            cam + Vec2::new(170.0, 0.0),
            cam,
            cam,
            1.0,
            screen,
            1.0,
            unscaled,
            0.0,
        );
        // sin(0) = 0 -> amount 0.5 -> retraction 16.5 px straight up.
        assert!((pos[0] - 800.0).abs() < 1e-3, "x {pos:?}");
        assert!((pos[1] - (450.0 - 16.5)).abs() < 1e-3, "y {pos:?}");
        assert_eq!(rot, 0.0, "on-screen ball needs no rotation");
        assert!((alpha - 0.4).abs() < 1e-4, "alpha {alpha}");

        // alpha 0 when the ball is within 100 px of the player, 1 beyond 200.
        let (_, _, a0) = golf_ball_indicator_pose(
            ball_top,
            cam + Vec2::new(100.0, 0.0),
            cam,
            cam,
            1.0,
            screen,
            1.0,
            unscaled,
            0.0,
        );
        let (_, _, a1) = golf_ball_indicator_pose(
            ball_top,
            cam + Vec2::new(0.0, 300.0),
            cam,
            cam,
            1.0,
            screen,
            1.0,
            unscaled,
            0.0,
        );
        assert_eq!(a0, 0.0);
        assert_eq!(a1, 1.0);

        // Ball far off-screen top-left: the arrow clamps to (20, 20) and aims
        // at the off-screen ball: atan2(1570, 1220) + PI/2 (`:44708-44711`).
        let off_top = cam + Vec2::new(-2000.0, -2000.0);
        let (pos2, rot2, alpha2) = golf_ball_indicator_pose(
            off_top,
            cam,
            off_top,
            cam,
            1.0,
            screen,
            1.0,
            unscaled,
            0.0,
        );
        let expected = (1570.0f64).atan2(1220.0) as f32 + std::f32::consts::FRAC_PI_2;
        assert!(
            (rot2 - expected).abs() < 1e-4,
            "rot {rot2} vs {expected} at pos {pos2:?}"
        );
        let dir = xna_rotation_vector2(rot2 + std::f32::consts::FRAC_PI_2);
        assert!(
            (pos2[0] - (20.0 - dir.x * 16.5)).abs() < 1e-3
                && (pos2[1] - (20.0 - dir.y * 16.5)).abs() < 1e-3,
            "clamped arrow offset {pos2:?}"
        );
        assert_eq!(alpha2, 1.0, "2000 px away -> fully opaque");

        // Pulse: sin(PI/2) = 1 at anim_time = PI/8 -> amount 1 -> 19 px up.
        let pi = std::f32::consts::PI;
        let (pos3, _, _) = golf_ball_indicator_pose(
            ball_top,
            cam + Vec2::new(0.0, 200.0),
            cam,
            cam,
            1.0,
            screen,
            1.0,
            unscaled,
            pi / 8.0,
        );
        assert!((pos3[1] - (450.0 - 19.0)).abs() < 1e-3, "pulse y {pos3:?}");
    }

    /// A07-0031 — the layer-9 wiring: `DrawInterface_9_WireSelection` calls
    /// the golf pair before `WiresUI.HandleWiresUI` inside the `!hideUI`
    /// block, and the four sheets are packed.
    #[test]
    fn a07_0031_golf_layer9_is_wired_and_sheets_are_packed() {
        let draw_src = include_str!("app/frame/draw.rs");
        let golf_at = draw_src
            .find("golf_ui::draw_layer9(")
            .expect("layer-9 golf draw call");
        let wire_at = draw_src
            .find("let tool_mode_ui =")
            .expect("layer-9 wire block");
        assert!(
            golf_at < wire_at,
            "layer 9 must draw the golf pair before the wire radial"
        );
        let gate = draw_src[..golf_at]
            .rfind("if menu.is_none()")
            .expect("layer-9 gate");
        assert!(
            draw_src[gate..golf_at].contains("&& !self.hide_ui"),
            "the golf pair sits inside the layer-9 !hideUI gate (Main.cs:47431)"
        );
        let assets_src = include_str!("assets.rs");
        for name in [
            "UI/GolfSwingBarPanel",
            "UI/GolfSwingBarFill",
            "UI/GolfBall_Arrow",
            "UI/GolfBall_Arrow_Shadow",
        ] {
            assert!(
                assets_src.contains(&format!("\"{name}\"")),
                "{name} must be packed in STATIC_SHEET_NAMES"
            );
            assert!(
                assets_src.contains(&format!("atlas.sheet(\"{name}\")")),
                "{name} must resolve into Lookups"
            );
        }
    }
}
