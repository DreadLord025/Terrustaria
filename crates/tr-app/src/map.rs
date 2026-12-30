//! Minimap and full map (`Main.DrawMap`, `Terraria.Map.WorldMap`): reveals
//! `MapTile`s from the light map (`WorldMap.UpdateLighting`,
//! `LightingEngine.ExportToMiniMap`) and draws them from a world-sized texture
//! (one texel per map tile) at `Main.DrawMap`'s geometry.

use glam::Vec2;
use tr_core::lighting::LightMap;
use tr_core::map::{
    MapTile, clear_edges, get_map_tile_color, queue_update, reveal_rect_with_scene, section_rect,
    unlock_map_section_with_scene, unlock_map_tile_pretty, update_map_lighting,
    update_type_with_scene,
};
use tr_core::{TILE_PX, World};
use tr_render::SpriteRenderer;

use crate::assets;
use crate::player::Player;

/// `Main.cs:42187-42190`: the scale the fullscreen map opens at.
pub const MAP_FULLSCREEN_SCALE_DEFAULT: f32 = 2.5;

/// `Main.cs:928`: `public static float mapFullscreenScale = 4f;` — the static's
/// initial value. Only `TryOpeningFullscreenMap` (`Player.cs:29355`) and the
/// inventory map button (`Main.cs:42187`) reset it to the 2.5 open scale, so a
/// session that never opened the map (e.g. `mapEnabled` off) keeps 4.0.
pub const MAP_FULLSCREEN_SCALE_INITIAL: f32 = 4.0;

/// `Main.DrawMap` scale clamp (`Main.cs:56894-56902`): floor
/// `screen_w / world_w * 0.599`, and anything above `31.2` becomes `31.18`.
pub fn map_scale_clamp(screen_w: f32, world_w: i32, proposed: f32) -> f32 {
    let min = screen_w / world_w as f32 * 0.599;
    let s = proposed.max(min);
    if s > 31.2 { 31.18 } else { s }
}

/// `Player.cs:25190-25197`: `scale * (1 + (delta_y / 120) * 0.3)`. The C#
/// divides the **int** `ScrollWheelDelta` by `120` (integer division), so a
/// sub-notch delta changes nothing; `delta_y` is the port's raw wheel delta.
pub fn map_wheel_scale(scale: f32, delta_y: f32) -> f32 {
    let notches = (delta_y as i32) / 120;
    scale * (1.0 + notches as f32 * 0.3)
}

/// `Player.cs:24898-24908`: `MapZoomIn` → `* 1.05`, `MapZoomOut` → `* 0.95`.
/// The same pair steps `Main.mapOverlayScale` in the style-2 arm
/// (`:24932-24939`).
pub fn map_key_scale(scale: f32, zoom_in: bool) -> f32 {
    if zoom_in { scale * 1.05 } else { scale * 0.95 }
}

/// `Player.cs:24921-24928` / `:24940-24947`: MapAlphaUp/Down step the map
/// alpha ±0.015 per update while held (style 1 → `mapMinimapAlpha`,
/// style 2 → `mapOverlayAlpha`). Unclamped here — the C# clamps on the
/// draw side (`map_alpha_clamp`). W4-g53 `a9774d2a` / W4-e18 `249a0c1b`.
/// `Player.cs:24913-24920`: the minimap's zoom keys use the frame buttons'
/// multipliers — `* 1.025` / `* 0.975` (`MinimapFrame.cs:61-63`), not the
/// fullscreen's 1.05/0.95.
pub fn minimap_key_scale(scale: f32, zoom_in: bool) -> f32 {
    if zoom_in {
        scale * crate::ui::minimap::ZOOM_IN_MULTIPLIER
    } else {
        scale * crate::ui::minimap::ZOOM_OUT_MULTIPLIER
    }
}

/// `Player.cs:24921-24928` / `:24940-24947`: MapAlphaUp/Down step the map
/// alpha ±0.015 per update while held.
pub fn map_key_alpha(alpha: f32, up: bool) -> f32 {
    if up { alpha + 0.015 } else { alpha - 0.015 }
}

/// `Main.cs:55523-55530` / `:55559-55566`: both map alphas clamp to
/// `[0.01, 1]` at draw.
pub fn map_alpha_clamp(alpha: f32) -> f32 {
    alpha.clamp(0.01, 1.0)
}

/// `Main.cs:55550-55558`: the overlay scale clamps to
/// `[screen_w / world_w, 16 * RenderZoom]`. `RenderZoom` is
/// `GameViewMatrix.ZoomMatrix.M11` (`SpriteViewMatrix.cs:98`/`:149-154`,
/// the zoom rounded to 1/128 steps) — `ForcedMinimumZoom * Clamp(
/// GameZoomTarget, 1, 2)` (`Main.cs:61999`); the caller passes the port's
/// `forced_minimum_zoom(screen) * zoom` product, not the bare settings
/// zoom (the g53 arm's simplification, corrected here — W4-f46 dup pass).
/// `world_w <= 0` cannot occur for a loaded world; the guard keeps the
/// headless 0-width fixtures from dividing by zero. The two ifs run in
/// the C# order (floor first, cap second — the cap wins if they invert;
/// `f32::clamp` would panic there).
pub fn overlay_scale_clamp(screen_w: f32, world_w: i32, render_zoom: f32, proposed: f32) -> f32 {
    let floor = if world_w > 0 { screen_w / world_w as f32 } else { 0.0 };
    let s = if proposed < floor { floor } else { proposed }; // `:55551-55554`
    let cap = 16.0 * render_zoom;
    if s > cap { cap } else { s } // `:55555-55558`
}

/// `Main.cs:57137-57142`: the style-2 overlay icon scale
/// `num37 = (mapOverlayScale*0.2*2+1)/3` capped at 1, then `*= Main.UIScale`.
/// In the port the `*S` is the scaled batch's job, so this returns the
/// **logical** base computed from the PHYSICAL `mapOverlayScale` (the review
/// confirm P3: computing it from the divided `num5` shrinks the icons ~8% at
/// S=1.2 / ~22% at S=1.8).
pub fn overlay_icon_scale(overlay_scale: f32) -> f32 {
    ((overlay_scale * 0.2 * 2.0 + 1.0) / 3.0).min(1.0)
}

/// `Main.cs:56905-56920`: X into `10..=maxTilesX-10`, Y into `10..=maxTilesY-19`.
/// The C# is the two sequential `if` assignments (lower first, then upper),
/// NOT `f32::clamp`: on a world under 20 tiles wide or 29 tall the bounds
/// invert and `clamp` panics (`min > max`) while the C# lands on the upper one.
pub fn map_clamp_pos(pos: [f32; 2], world: &World) -> [f32; 2] {
    let (min_x, min_y) = (10.0f32, 10.0f32);
    let (max_x, max_y) = ((world.width - 10) as f32, (world.height - 19) as f32);
    let mut x = pos[0];
    let mut y = pos[1];
    if x < min_x {
        x = min_x;
    }
    if x > max_x {
        x = max_x;
    }
    if y < min_y {
        y = min_y;
    }
    if y > max_y {
        y = max_y;
    }
    [x, y]
}

/// `Main.cs:55355-55358`: the left-button drag. `delta` is the cursor's pixel
/// delta since the previous frame; the map centre moves
/// `-(delta * 0.06255) * (16 / scale)` tiles. The C# associates left-to-right
/// (`num20 *= 0.06255f` FIRST, then `* (16f / mapFullscreenScale)`); keep that
/// order so the f32 product is bit-identical.
pub fn map_drag_delta(delta: [f32; 2], scale: f32) -> [f32; 2] {
    let inv = 16.0 / scale;
    let n0 = delta[0] * 0.06255;
    let n1 = delta[1] * 0.06255;
    [-(n0 * inv), -(n1 * inv)]
}

/// The pylon right-click's map view fit (`Player.cs:32482-32513`): start from
/// the clicked pylon's anchor as a zero-size rect, `Including` every revealed
/// pylon, `Inflate(20, 20)`, recentre on the rect's centre and clamp the scale
/// so the whole rect fits inside `screen - 40`. Returns `(pos, scale)`; the
/// caller also clears `PanTargetMapFullscreen`/`resetMapFull` (`:32500-32501`).
///
/// `Rectangle.Including` (`Utils.cs:957-963`) grows the rect to contain the
/// point; `Inflate(20, 20)` adds 20 to every side (XNA semantics: x -= 20,
/// width += 40). `rect.Center` is integer `(x + width/2, y + height/2)`.
pub fn pylon_view_fit(
    anchor: (i32, i32),
    revealed: &[(i32, i32)],
    screen: Vec2,
    scale: f32,
) -> ([f32; 2], f32) {
    // `new Rectangle(MapPylonTile.X, MapPylonTile.Y, 0, 0)`.
    let (mut left, mut top, mut right, mut bottom) =
        (anchor.0, anchor.1, anchor.0, anchor.1);
    for &(x, y) in revealed {
        left = left.min(x);
        right = right.max(x);
        top = top.min(y);
        bottom = bottom.max(y);
    }
    // `rect.Inflate(20, 20)`.
    left -= 20;
    top -= 20;
    right += 20;
    bottom += 20;
    let (w, h) = (right - left, bottom - top);
    // `rect.Center` — INTEGER division of the width/height.
    let pos = [(left + w / 2) as f32, (top + h / 2) as f32];
    let mut scale = scale;
    let fit_x = (screen.x - 40.0) / w as f32;
    let fit_y = (screen.y - 40.0) / h as f32;
    if scale > fit_x {
        scale = fit_x;
    }
    if scale > fit_y {
        scale = fit_y;
    }
    (pos, scale)
}

/// `Main.cs:56868-56892`'s pan-target step, pure: while
/// `PanTargetMapFullscreen` is armed, a left press cancels it; else the map
/// position lerps toward the target by 0.15 (or snaps when within 1 tile,
/// or when `dist*0.15 < 1` the amount is `1/dist`). Returns the new
/// position and whether the pan finished. The C# runs this once per frame
/// in `DrawMap`'s fullscreen branch, BEFORE the scale/pos clamps.
/// W4-f29 fix F6 (research/140 §3) — relocated from the retired
/// `map_pylons.rs`; `WorldMap::prepare`'s inline block delegates here.
pub fn pan_target_step(pos: [f32; 2], target: [f32; 2], left_press: bool) -> ([f32; 2], bool) {
    // `:56870-56873`: a press cancels the pan.
    if left_press {
        return (pos, true);
    }
    let dx = target[0] - pos[0];
    let dy = target[1] - pos[1];
    let dist = (dx * dx + dy * dy).sqrt();
    // `:55369-55374`: within 1 tile snaps.
    if dist < 1.0 {
        return (target, true);
    }
    // `:55377-55382`: the lerp amount, f32 like the C#'s `float amount`.
    let mut amount = 0.15f32;
    if dist * 0.15 < 1.0 {
        amount = 1.0 / dist;
    }
    // XNA `Vector2.Lerp`'s `a + (b - a) * t`, f32 throughout — NOT an f64
    // product (the old f64 form rounded the 15-tile step one ULP low).
    ([pos[0] + dx * amount, pos[1] + dy * amount], false)
}

/// One map quad: `dest` is a screen rect `[x, y, w, h]`, `uv` the texture subrect
/// `[u0, v0, u1, v1]` (normalised over the world-sized texture).
pub struct MapQuad {
    pub dest: [f32; 4],
    pub uv: [f32; 4],
}

/// The fullscreen map origin (`num`/`num2`, `Main.cs:56793-56937`): `pos` in tiles,
/// `scale` in px/tile, `screen` in px. The half-screen terms are the C#
/// **integer** `Main.screenWidth / 2` / `screenHeight / 2` division
/// (`:56934-56935`; the overlay repeats it at `:57093-57094`), not `screen * 0.5`.
pub fn map_origin(pos: [f32; 2], scale: f32, screen: Vec2) -> [f32; 2] {
    [
        ((screen.x as i32) / 2) as f32 - pos[0] * scale + 10.0 * scale,
        ((screen.y as i32) / 2) as f32 - pos[1] * scale + 10.0 * scale,
    ]
}

/// `Main.DrawMap`'s fullscreen head-icon position (`Main.cs:57467-57475`).
/// `center_px` is `Main.player[k].Center` (world px; `gfxOffY` already added to Y).
/// `pos`/`scale` are `Main.mapFullscreenPos`/`Main.mapFullscreenScale`; `screen` is
/// the screen size in px. `num12`/`num13` are 0 on the fullscreen map
/// (`Main.cs:56802-56803`).
/// Returns the icon centre in screen px (the 84x84 head target is drawn centred here).
pub fn head_icon_pos(center_px: [f32; 2], pos: [f32; 2], scale: f32, screen: Vec2) -> [f32; 2] {
    // `Main.cs:56793-56937`: `num`/`num2`.
    let origin = map_origin(pos, scale, screen);
    // `Main.cs:57467-57475`, keeping the C# left-to-right order (`a/16*scale`).
    let x = center_px[0] / TILE_PX * scale + origin[0] - 6.0 - 10.0 * scale;
    let y = center_px[1] / TILE_PX * scale + origin[1] - 2.0 - (2.0 - scale / 5.0 * 2.0)
        - 10.0 * scale;
    [x, y]
}

/// `Main.DrawMap` fullscreen geometry (`Main.cs:56793-56937`): the
/// drawn tile window is `[10, 10] ..= [maxTilesX-11, maxTilesY-20]`.
///
/// Documented single-quad simplification (AUDIT 3 c0728): the C# draws the
/// window as 2000x1800 `mapTarget` tiles through `MapRenderer.DrawMap`
/// (`MapRenderer.cs:393-461`). Horizontally the targets stay continuous
/// (`num6 = num4`, `:435`, fed by `:453-458`), but vertically each target row
/// starts at `num7 = Y + (float)(int)((float)j * num3)` (`:412`,
/// `num3 = 1800 * scale`, `:398`), then subtracts `minSizeY * scale` (`:433`).
/// For a world taller than 1800 tiles row `j >= 1` therefore starts
/// `frac(1800 * scale)` px above the continuous single quad (at `scale =
/// 1.05f`: `1800.0f32 * 1.05f = 1889.99988`, `(int) = 1889`, a ~0.99988 px
/// overlap with row 0) and the rows overlap by that fraction. This single quad
/// draws the same `[10, height - 20]` window continuously, so the `y >= 1800`
/// part sits `< 1 px` lower than vanilla - an accepted LOW visual deviation
/// recorded in `docs/ANALYSIS.md` ("Single-quad vertical 1800-row snap") and
/// pinned by `c0728_vertical_target_snap_is_an_accepted_single_quad_deviation`.
pub fn map_full_quad(pos: [f32; 2], scale: f32, screen: Vec2, world: &World) -> MapQuad {
    let origin = map_origin(pos, scale, screen);
    let x0 = 10.0;
    let y0 = 10.0;
    let x1 = (world.width - 11) as f32;
    let y1 = (world.height - 20) as f32;
    MapQuad {
        dest: [origin[0], origin[1], (x1 - x0) * scale, (y1 - y0) * scale],
        uv: [
            x0 / world.width as f32,
            y0 / world.height as f32,
            x1 / world.width as f32,
            y1 / world.height as f32,
        ],
    }
}

/// `Main.DrawMap`'s style-2 overlay geometry (`Main.cs:55567-55578` +
/// `:55591-55607`): screen-centred on the view centre (no int truncation —
/// `num34/35` stay fractional, unlike the minimap's `(int)num31`), the same
/// `[10,10] ..= [maxTilesX-11, maxTilesY-20]` tile window as the fullscreen
/// map (`num12/num13` stay 0: the `:55593-55608` window shifts only move on
/// the style-1 branch). `scale` is `Main.mapOverlayScale` (`:55567`), already
/// clamped by [`WorldMap::clamp_overlay_axes`]. No `MapScale` batch transform:
/// `transformMatrix = Matrix.Identity` for `mapStyle != 1` (`:55318-55321`).
/// Shares [`map_full_quad`]'s documented single-quad vertical 1800-row snap
/// simplification (c0728).
pub fn map_overlay_quad(center_tile: [f32; 2], scale: f32, screen: Vec2, world: &World) -> MapQuad {
    // `:55571-55576`: `num = -(viewCentre.x * scale) + screenWidth/2` (+ the
    // `num6 * num5` 10-tile inset at `:55577-55578`) - `map_origin`'s shape.
    let origin = map_origin(center_tile, scale, screen);
    let x0 = 10.0;
    let y0 = 10.0;
    let x1 = (world.width - 11) as f32;
    let y1 = (world.height - 20) as f32;
    MapQuad {
        dest: [origin[0], origin[1], (x1 - x0) * scale, (y1 - y0) * scale],
        uv: [
            x0 / world.width as f32,
            y0 / world.height as f32,
            x1 / world.width as f32,
            y1 / world.height as f32,
        ],
    }
}

/// The style-2 overlay quad in the port's **scaled logical** batch: the C#
/// quad is physical (`Matrix.Identity`, `Main.cs:55318-55321`), so the
/// logical one is the finished physical quad divided by `Main.UIScale`
/// (the renderer multiplies the whole map batch by it). Dividing the INPUTS
/// instead (`screen / S` fed into [`map_origin`]) re-truncates the C#
/// integer `screenWidth / 2` (`:55575-55576`) and drifts the origin by up
/// to `S / 2` px from the physical quad (W4-e18 P1 witness).
pub fn map_overlay_quad_scaled(
    center_tile: [f32; 2],
    scale: f32,
    screen: Vec2,
    ui_scale: f32,
    world: &World,
) -> MapQuad {
    let MapQuad { dest, uv } = map_overlay_quad(center_tile, scale, screen, world);
    let inv = 1.0 / ui_scale.max(1e-6);
    MapQuad {
        dest: [
            dest[0] * inv,
            dest[1] * inv,
            dest[2] * inv,
            dest[3] * inv,
        ],
        uv,
    }
}

/// `Images/Map` frame rect (`Main.cs:55431-55484`); the asset is 928x248. Returns
/// `[x, y, w, h]` in screen pixels.
pub fn map_frame_rect(pos: [f32; 2], scale: f32, screen: Vec2, world: &World) -> [f32; 4] {
    let origin = map_origin(pos, scale, screen);
    // `(float)(Main.maxTilesX / 840)`: integer division first.
    let mut n = (world.width / 840) as f32 * scale;
    let (mut x, mut y) = (origin[0], origin[1]);
    let mut fw = 928.0;
    let mut fh = 248.0;
    match world.width {
        8400 => {
            n *= 0.999;
            x -= 40.6 * n;
            y -= 5.0 * n;
            fw = (fw - 8.045) * n;
            fh = (fh + 0.12) * n;
            if n < 1.2 {
                fh += 1.0;
            }
        }
        6400 => {
            n *= 1.09;
            x -= 38.8 * n;
            y -= 3.85 * n;
            fw = (fw - 13.6) * n;
            fh = (fh - 6.92) * n;
            if n < 1.2 {
                fh += 2.0;
            }
        }
        6300 => {
            n *= 1.09;
            x -= 39.8 * n;
            y -= 4.08 * n;
            fw = (fw - 26.69) * n;
            fh = (fh - 6.92) * n;
            if n < 1.2 {
                fh += 2.0;
            }
        }
        4200 => {
            n *= 0.998;
            x -= 37.3 * n;
            y -= 1.7 * n;
            fw = (fw - 16.0) * n;
            fh = (fh - 8.31) * n;
        }
        _ => {}
    }
    [x, y, fw, fh]
}

/// Minimap geometry (`Main.cs:56767-57134`): a 240x240 panel anchored at
/// `minimap::minimap_origin_raw` (`Main.cs:56773-56776`, `:57024-57025`) showing `240 / scale`
/// tiles around the view centre. `scale` is `Main.mapMinimapScale` (the zoom
/// axis, clamped `0.2..3`, `Main.cs:57031-57038`) and `map_scale` is
/// `Main.MapScale` (clamped `[0.5,1]`, `Main.cs:4751`): the whole tile pass is
/// drawn inside `Matrix.CreateScale(Main.MapScale)` (`Main.cs:56815-56822,56833-56836`), so
/// the destination rect is the raw one multiplied by it. The full map is a
/// different scale (`Main.mapFullscreenScale`, `Main.cs:56808`) and does not
/// read `MapScale`. Shares [`map_full_quad`]'s documented single-quad vertical
/// 1800-row snap simplification (c0728).
pub fn map_minimap_quad(
    center_tile: [f32; 2],
    scale: f32,
    map_scale: f32,
    screen: Vec2,
    world: &World,
) -> MapQuad {
    let scale = scale.clamp(0.2, 3.0);
    // `Main.cs:56773-56776` / `:57024-57025`, consolidated onto `minimap::minimap_origin_raw`
    // (identical to the former hardcode `[screen.x - 292.0, 90.0]` at
    // `MapScale = 1` — pinned by `minimap_quad_matches_the_panel` below).
    let panel = crate::ui::minimap::minimap_origin_raw(screen, map_scale);
    let win = 240.0 / scale;
    // `num12`/`num13` (`:55543-55544`): `(int)centre - win / 2` — still
    // fractional because `win` is.
    let a = center_tile[0].floor() - win * 0.5;
    let b = center_tile[1].floor() - win * 0.5;
    let x0 = a.max(10.0);
    let y0 = b.max(10.0);
    let x1 = (a + win).min((world.width - 10) as f32);
    let y1 = (b + win).min((world.height - 19) as f32);
    // `MapRenderer.DrawMap:437`: the source rectangle is
    // `new Rectangle((int)num10, (int)num11, (int)num12 - (int)num10,
    // (int)num13 - (int)num11)` — the tile window truncates toward zero. The
    // only sub-tile term the C# keeps is the view-centre fraction (`num10`,
    // `:55539`), which rides the destination offset below.
    let (ix0, iy0, ix1, iy1) = (
        x0 as i32 as f32,
        y0 as i32 as f32,
        x1 as i32 as f32,
        y1 as i32 as f32,
    );
    // `num10`/`num11`: the sub-tile offset of the (fractional) view centre.
    let sub = [
        -(center_tile[0] - center_tile[0].floor()) * scale,
        -(center_tile[1] - center_tile[1].floor()) * scale,
    ];
    MapQuad {
        // The raw rect, then the `MapScale` batch transform (`Main.cs:55309-55329`).
        dest: crate::ui::minimap::scale_rect(
            [
                panel[0] + (x0 - a) * scale + sub[0],
                panel[1] + (y0 - b) * scale + sub[1],
                (ix1 - ix0) * scale,
                (iy1 - iy0) * scale,
            ],
            map_scale,
        ),
        uv: [
            ix0 / world.width as f32,
            iy0 / world.height as f32,
            ix1 / world.width as f32,
            iy1 / world.height as f32,
        ],
    }
}

/// `Main.DrawMapFullscreenBackground` (`Main.cs:56342-56444`). `index` is the
/// `TextureAssets.MapBGs` index (`0` = `MapBG1`); `sky_tint` is true when the
/// original tinted the backdrop with `Main.ColorOfTheSkies` (`Main.cs:56395`),
/// i.e. the surface branch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapBg {
    pub index: i32,
    pub sky_tint: bool,
    /// The C# surface arm's `color *= 2f` (`Main.cs:56431`): only the blood-moon
    /// night multiplies the sky tint, everything else keeps 1.0.
    pub color_scale: f32,
}

/// `Main.DrawMapFullscreenBackground` (`Main.cs:56342-56444`): which `MapBG`
/// backdrop the fullscreen map sits on.
///
/// `camera` is the view **centre** in px and `screen` the px size, so
/// `camera - screen/2` is vanilla's `Main.screenPosition` (the camera top-left).
/// `player_center_tile` is `Main.player[myPlayer].Center` in tiles; the caller
/// falls back to the view-centre tile when there is no player (`Main.player` is
/// never null in vanilla, but our engine has `TR_NOPLAYER`).
///
/// `metrics` is `Main.SceneMetrics`: the C# reads the `Player.Zone*` flags that
/// `Player.cs:16705-16713` copies from the scan (`ZoneSnow`/`ZoneDesert`/
/// `ZoneJungle`/`ZoneCorrupt`/`ZoneCrimson`/`ZoneHallow`/`ZoneGlowshroom`/
/// `ZoneDungeon`/`ZoneGraveyard`/`ZoneRockLayerHeight`/`ZoneSkyHeight`). The old
/// camera-centred five-probe heuristics (`biome.rs::is_snow_biome` /
/// `is_desert_biome`) are gone — the scan counts decide, exactly like the C#.
///
/// Returns `None` for the vanilla early return
/// (`!WorldGen.InWorld(playerTile, 10)`, `Main.cs:57894-57897`).
pub fn map_bg_index(
    world: &World,
    metrics: &tr_core::scene::SceneMetrics,
    camera: Vec2,
    screen: Vec2,
    player_center_tile: (i32, i32),
) -> Option<MapBg> {
    let (tx, ty) = player_center_tile;
    // `WorldGen.InWorld(x, y, 10)` (`WorldGen.cs`): `10 <= x < w - 10`,
    // `10 <= y < h - 10`.
    if !(tx >= 10 && tx < world.width - 10 && ty >= 10 && ty < world.height - 10) {
        return None;
    }
    // `Main.cs:57894`: a null tile also returns. `InWorld` already implies
    // in-bounds, but keep the explicit check for fidelity.
    let t = world.tile(tx, ty)?;
    let wall = t.wall;
    // `Main.screenPosition` is the camera top-left.
    let sp = camera - screen * 0.5;
    // `Main.player[myPlayer].Zone*` (copied from `Main.SceneMetrics`,
    // `Player.cs:16705-16713`). `ZoneSnow`/`ZoneDesert` are the scan-count
    // verdicts (`SceneMetrics.cs:675-676`), not a tile probe.
    let snow = metrics.zone_snow;
    let desert = metrics.zone_desert;
    // `SceneMetrics.cs:669`: `TileCenter.Y <= Main.UnderworldLayer &&
    // TileCenter.Y > Main.rockLayer`, `Main.UnderworldLayer = maxTilesY - 200`.
    let rock = metrics.zone_rock_layer_height;
    // `SceneMetrics.cs:665`: `TileCenter.Y <= Main.worldSurface * 0.3499999940395355`
    // (i.e. `(double)0.35f`).
    let sky = metrics.zone_sky_height;
    // `Main.cs:56396`: `(int)((screenPosition.X + (float)(screenWidth / 2)) / 16f)`.
    // `screenWidth / 2` is **integer** division in C#.
    let num2 = ((sp.x + (screen.x as i32 / 2) as f32) / TILE_PX as f32) as i32;
    // `Main.cs:56413`: `(screenPosition.Y / 16f) < worldSurface + 10` and near an
    // ocean edge. Note this is the camera/screen test, NOT `ZoneBeach`
    // (`SceneMetrics.cs:691` is a different, player-centred `oceanDepths` probe).
    let beach = (sp.y as f64 / TILE_PX as f64) < world.world_surface + 10.0
        && (num2 < 380 || num2 > world.width - 380);

    let mut index = -1;
    // `color` stays `Color.White` in every branch except the surface one.
    let mut sky_tint = false;
    // `color *= 2f` (`Main.cs:56431`, blood-moon surface arm).
    let mut color_scale = 1.0f32;
    if sp.y > ((world.height - 232) * 16) as f32 {
        // `Main.cs:56352-56354`.
        index = 2;
    } else if metrics.zone_dungeon {
        // `Main.cs:56356`: `Main.player[myPlayer].ZoneDungeon`.
        index = 4;
    } else if wall == 87 {
        // `Main.cs:56360-56362`.
        index = 13;
    } else if (sp.y as f64) > world.world_surface * TILE_PX as f64 {
        // `Main.cs:56364-56388`: the underground wall/biome chain.
        index = match wall {
            86 | 108 => 15,  // `Main.cs:56368-56371`
            180 | 184 => 16, // `Main.cs:56372-56375`
            178 | 183 => 17, // `Main.cs:56376-56379`
            62 | 263 => 18,  // `Main.cs:56380-56383`
            _ => {
                // `Main.cs:56385`: the nested ternary, in source priority:
                // Glowshroom > Corrupt > Crimson > Hallow > Snow > Jungle >
                // Desert > RockLayer(31) > cave default(1).
                if metrics.zone_glowshroom {
                    20
                } else if metrics.zone_corrupt {
                    if desert {
                        39
                    } else if snow {
                        33
                    } else {
                        22
                    }
                } else if metrics.zone_crimson {
                    if desert {
                        40
                    } else if snow {
                        34
                    } else {
                        23
                    }
                } else if metrics.zone_hallow {
                    if desert {
                        41
                    } else if snow {
                        35
                    } else {
                        21
                    }
                } else if snow {
                    3
                } else if metrics.zone_jungle {
                    12
                } else if desert {
                    14
                } else if rock {
                    31
                } else {
                    1
                }
            }
        };
    } else if metrics.zone_glowshroom {
        // `Main.cs:56389-56391`: `ZoneGlowshroom`.
        index = 19;
    } else {
        // `Main.cs:56393-56395`: the surface branch tints with
        // `Main.ColorOfTheSkies`.
        sky_tint = true;
        if sky {
            // `Main.cs:56397-56399`: ZoneSkyHeight.
            index = 32;
        } else if metrics.zone_corrupt {
            // `Main.cs:56401-56403`: corrupt, with the desert variant.
            index = if desert { 36 } else { 5 };
        } else if metrics.zone_crimson {
            // `Main.cs:56405-56407`: crimson, with the desert variant.
            index = if desert { 37 } else { 6 };
        } else if metrics.zone_hallow {
            // `Main.cs:56409-56411`: hallow, with the desert variant.
            index = if desert { 38 } else { 7 };
        } else if beach {
            // `Main.cs:56413-56415`.
            index = 10;
        } else if snow {
            // `Main.cs:56417-56419`.
            index = 11;
        } else if metrics.zone_jungle {
            // `Main.cs:56421-56423`.
            index = 8;
        } else if desert {
            // `Main.cs:56425-56427`.
            index = 9;
        } else if world.blood_moon {
            // `Main.cs:56429-56432`: `color *= 2f; num = 25`.
            color_scale = 2.0;
            index = 25;
        } else if metrics.zone_graveyard {
            // `Main.cs:56434-56436`.
            index = 26;
        }
    }
    // `Main.cs:56439-56442`: `num == -1` keeps the `MapBGs[0]` default.
    Some(MapBg {
        index: if index < 0 { 0 } else { index },
        sky_tint,
        color_scale,
    })
}

/// `MapBG{index+1}` without a per-frame `format!` heap allocation.
fn map_bg_sheet_name(index: i32, buf: &mut [u8; 16]) -> Option<&str> {
    use std::io::Write;
    let total = buf.len();
    let n = {
        let mut w = &mut buf[..];
        write!(w, "MapBG{}", index + 1).ok()?;
        total - w.len()
    };
    std::str::from_utf8(&buf[..n]).ok()
}

/// `Main.cs:56443`: stretches `MapBG{index+1}` (or the `sky`-tinted surface
/// variant) over the whole screen. `sky` is `[ColorOfTheSkies.r, .g, .b, 1.0]`;
/// unused unless `bg.sky_tint`.
pub fn draw_map_background(r: &mut SpriteRenderer, bg: MapBg, screen: Vec2, sky: [f32; 4]) {
    let mut buf = [0u8; 16];
    let Some(name) = map_bg_sheet_name(bg.index, &mut buf) else {
        return;
    };
    let Some(uv) = r.sheets.get(name).copied() else {
        return;
    };
    // `Main.cs:56431`'s `color *= 2f` (blood-moon surface arm) multiplies the
    // sky tint; XNA's `Color * float` saturates every channel at 255.
    let color = if bg.sky_tint {
        [
            (sky[0] * bg.color_scale).clamp(0.0, 1.0),
            (sky[1] * bg.color_scale).clamp(0.0, 1.0),
            (sky[2] * bg.color_scale).clamp(0.0, 1.0),
            sky[3],
        ]
    } else {
        [1.0; 4]
    };
    r.push_map_back_sprite([0.0, 0.0], [screen.x, screen.y], uv, color);
}

/// `Main.DrawMap`'s fullscreen tile-hover text (`Main.cs:57305-57380`): the
/// hovered map cell's name — the chest/dresser style rows with the stored
/// name suffix (`DrawMap_FindChestName`, `Main.cs:58236-58248`), else
/// `Lang.GetMapObjectName(type)`. `None` when the cursor is outside the
/// drawable window (`flag2`, `:57310-57325`), the map cell is dark
/// (`Light > 40`, `:57332`) or the row has no name. The icon layers' hover
/// text overrides this one (`:55922`'s `ref text`), so the caller reads it
/// as the fallback.
pub(crate) fn fullscreen_hover_name(
    world: &World,
    map: &WorldMap,
    chests: &[crate::chest::WorldChest],
    mouse: Vec2,
    screen: Vec2,
) -> Option<String> {
    // `:55784-55785`: `(int)((0 - num + mouseX) / num5 + num6)` — `num` is
    // the drawing origin (`map_origin`), `num6`/`num7` are 10.
    let origin = map_origin(map.pos, map.scale, screen);
    let x = ((mouse.x - origin[0]) / map.scale + 10.0) as i32;
    let y = ((mouse.y - origin[1]) / map.scale + 10.0) as i32;
    // `Main.cs:55295-55304,55601-55608,57310-57325`: the fullscreen draw
    // window is `[10, maxTilesX-11) x [10, maxTilesY-20)` — the post-`num14`
    // /`num15` bounds (`num14 = num8 - 1` then `num8 = min(num8, num14)`), not
    // the minimap's `width-10`/`height-19`.
    if x < 10 || x >= world.width - 11 || y < 10 || y >= world.height - 20 {
        return None;
    }
    let cell = map.tiles[world.index(x, y)];
    if cell.light <= 40 {
        return None;
    }
    let table = tr_core::map::color_table();
    let ty = cell.ty as usize;
    let lookup = |tile: usize| table.tile_lookup[tile] as usize;
    let options = |tile: usize| table.tile_option_counts[tile] as usize;
    // `:55820-55821`: the legacy style tables. `Lang.cs:503-506` aliases
    // `chestType[52..]` to `chestType[0]`.
    let chest_row = |style: i32| crate::lang::chest_type(if style >= 52 { 0 } else { style as usize });
    // `DrawMap_FindChestName` (`:58236-58248`): no chest -> row 0; a named
    // chest appends ": <name>".
    let find_name = |row: String, ax: i32, ay: i32| match crate::chest::find_chest(chests, ax, ay) {
        None => crate::lang::chest_type(0),
        Some(i) if !chests[i].name.is_empty() => format!("{row}: {}", chests[i].name),
        Some(_) => row,
    };
    let tile = world.tile(x, y)?;
    let (fx, fy) = (tile.frame_x as i32, tile.frame_y as i32);
    let text = if ty >= lookup(21) && ty < lookup(21) + options(21) {
        // `:55822-55839`: tile 21 (Containers) — the anchor cell shift.
        let ax = if fx % 36 != 0 { x - 1 } else { x };
        let ay = if fy % 36 != 0 { y - 1 } else { y };
        find_name(chest_row(fx / 36), ax, ay)
    } else if ty >= lookup(467) && ty < lookup(467) + options(467) {
        // `:55840-55857`: tile 467 (Containers2) — the same walk over
        // `chestType2`.
        let ax = if fx % 36 != 0 { x - 1 } else { x };
        let ay = if fy % 36 != 0 { y - 1 } else { y };
        match crate::chest::find_chest(chests, ax, ay) {
            None => crate::lang::chest_type2(0),
            Some(i) if !chests[i].name.is_empty() => {
                format!("{}: {}", crate::lang::chest_type2((fx / 36) as usize), chests[i].name)
            }
            Some(_) => crate::lang::chest_type2((fx / 36) as usize),
        }
    } else if ty >= lookup(441) && ty < lookup(441) + options(21) {
        // `:55858-55875`: tile 441 (FakeContainers) — the bare style row.
        chest_row(fx / 36)
    } else if ty >= lookup(468) && ty < lookup(468) + options(467) {
        // `:55876-55893`: tile 468 (FakeContainers2).
        crate::lang::chest_type2((fx / 36) as usize)
    } else if ty >= lookup(88) && ty < lookup(88) + options(88) {
        // `:55894-55908`: tile 88 (Dressers) — the 54-px anchor shift.
        let ay = if fy % 36 != 0 { y - 1 } else { y };
        let ax = x - fx % 54 / 18;
        match crate::chest::find_chest(chests, ax, ay) {
            None => crate::lang::dresser_type(0),
            Some(i) if !chests[i].name.is_empty() => {
                format!("{}: {}", crate::lang::dresser_type((fx / 54) as usize), chests[i].name)
            }
            Some(_) => crate::lang::dresser_type((fx / 54) as usize),
        }
    } else {
        // `:55911`: every other cell reads the map legend row.
        crate::lang::map_object_name(ty)
    };
    if text.is_empty() { None } else { Some(text) }
}

/// The C# process-lifetime map-axis statics (`Main.cs:911-920`):
/// `mapMinimapScale`/`mapMinimapAlpha`/`mapOverlayScale`/`mapOverlayAlpha`
/// are initialised once at type load and only mutated by the keys
/// (`Player.cs:25091-25125`) and the minimap frame buttons
/// (`MinimapFrame.cs:107-124`); `WorldGen.ClearWorld` never resets them, so
/// the user's zoom/alpha survives a world load/swap. The port keeps the four
/// values on `WorldMap`, which is rebuilt per world — [`WorldMap::new`] seeds
/// them from this store and `Drop` writes them back, preserving the
/// process-lifetime semantics (c6390). Thread-local so parallel unit tests
/// stay isolated; the game loop runs on one thread.
const MAP_AXIS_DEFAULTS: [f32; 4] = [1.05, 1.0, 2.5, 0.35];

std::thread_local! {
    static MAP_AXIS_STATICS: [std::cell::Cell<f32>; 4] = [
        std::cell::Cell::new(MAP_AXIS_DEFAULTS[0]),
        std::cell::Cell::new(MAP_AXIS_DEFAULTS[1]),
        std::cell::Cell::new(MAP_AXIS_DEFAULTS[2]),
        std::cell::Cell::new(MAP_AXIS_DEFAULTS[3]),
    ];
}

fn map_axis_statics() -> [f32; 4] {
    MAP_AXIS_STATICS.with(|s| [s[0].get(), s[1].get(), s[2].get(), s[3].get()])
}

fn store_map_axis_statics(values: [f32; 4]) {
    let _ = MAP_AXIS_STATICS.try_with(|s| {
        for (cell, v) in s.iter().zip(values) {
            cell.set(v);
        }
    });
}

pub struct WorldMap {
    /// Row-major `y * width + x`, matching `World::index`.
    pub tiles: Vec<MapTile>,
    /// The tile-grid dims (`tiles`' row-major shape); `WorldMap.QueueUpdate`
    /// bounds-checks against them (`WorldMap.cs:96`).
    tiles_w: usize,
    tiles_h: usize,
    pub open: bool,
    /// `Main.mapFullscreenScale` (px per tile) and `Main.mapFullscreenPos` (tiles).
    pub scale: f32,
    pub pos: [f32; 2],
    /// `Main.mapMinimapScale` (`Main.cs:914`, default 1.05): the minimap zoom
    /// axis — the frame buttons (`MinimapFrame.cs:107-136`) and the
    /// MapZoomIn/Out keys (`Player.cs:25087-25098`) multiply it; `DrawMap`
    /// writes the clamp `0.2..3` back into it every drawn frame
    /// (`Main.cs:57031-57038`; the port's `App::update_minimap_zoom_keys` does
    /// the same via `ui::minimap::clamp_minimap_scale`).
    pub minimap_scale: f32,
    /// `Main.mapMinimapAlpha` (`Main.cs:916`, default 1): the minimap's
    /// opacity — the MapAlphaUp/Down keys step it ±0.015
    /// (`Player.cs:25099-25106`), clamped 0.01..1 (`Main.cs:57039-57046`);
    /// it tints the backdrop AND the tile pass (`b = (byte)(255 * alpha)`,
    /// `:57048`). State ported from W4-e18 `249a0c1b` (final sweep P1).
    pub minimap_alpha: f32,
    /// `Main.mapOverlayScale` (`Main.cs:66754`, default 2.5): the overlay's
    /// zoom axis — keys ×1.05/×0.95 (`Player.cs:24932-24939`), clamped
    /// `screen_w/world_w .. 16*RenderZoom` (`Main.cs:55550-55558`) by
    /// [`WorldMap::clamp_overlay_axes`] on the draw half. The style-2
    /// overlay draw consumes it (`WorldMap::draw_overlay`).
    pub overlay_scale: f32,
    /// `Main.mapOverlayAlpha` (`Main.cs:66755`, default 0.35): keys ±0.015
    /// (`Player.cs:24940-24947`), clamped 0.01..1 (`Main.cs:55559-55566`).
    /// `b = (byte)(255 * alpha)` (`:55568`) tints the overlay tile pass and
    /// the icon block (`:55625`).
    pub overlay_alpha: f32,
    /// `Main.mapTime` (`Main.cs:886`) - the countdown that gates the
    /// _legacy_ lighting → map export (`LegacyLighting.cs:349`); the modern
    /// engine never reads it (`LightingEngine.cs:79-112`).
    map_time: i32,
    /// `Main.mapTimeMax` (`Main.cs:884`) - the refresh budget the countdown
    /// re-arms from; the gfx-quality loop writes it (`Main.cs:16995-17000`).
    pub map_time_max: i32,
    /// `Main.mapDelay` (`Main.cs:229`, static ctor `= 2` at `:66504`,
    /// re-armed on world load `WorldGen.cs:6947`) — the modern engine's
    /// first-frames skip (`LightingEngine.cs:82-89`): while > 0 the
    /// `MinimapUpdate` state decrements it instead of exporting. The legacy
    /// engine owns its own copy (`LegacyLighting.map_delay`, S1-E-19 wave B);
    /// this one gates the Color path's [`Self::update`].
    map_delay: i32,
    /// `LightingEngine._state` (`LightingEngine.cs:13-20`, `:79-112`): the
    /// 4-state `ProcessArea` cycle the modern engine advances every draw
    /// (`MinimapUpdate` → `ExportMetrics` → `Scan` → `Blur`).
    /// `ExportToMiniMap` runs only on `MinimapUpdate` (state 0) — once per 4
    /// draws — so the Color path never reads the legacy `mapTime` budget;
    /// `mapTime` stays for [`Self::legacy_light_export`]. Starts at 0
    /// (`LightingEngine.cs:241`).
    minimap_state: u8,
    /// Tiles revealed/changed since the last `take_dirty` (Task 6 uploads these).
    dirty: Vec<(i32, i32)>,
    /// The world-sized map texture exists (`ensure_map_texture` has run).
    uploaded: bool,
    /// A `.map` was loaded into `tiles`: upload the whole texture on the next
    /// `prepare` (`MapRenderer.CheckMapTargets` uploads every revealed tile on
    /// the first frame).
    needs_full_upload: bool,
    /// `Main.MapFileMetadata` (`Main.cs:374`, `FileMetadata.cs:6-43`): the
    /// `.map` sidecar's in-memory revision and favourite flag. `new` is
    /// `FromCurrentSettings` (0, false); `load` replaces them from the file
    /// header (`MapHelper.cs:3384`/`:3790`) and `save_map` increments the
    /// revision (`IncrementAndWrite`, `MapHelper.cs:3079`) without re-reading
    /// the file (A07-0182).
    map_file_revision: u32,
    map_file_favourite: bool,
    /// `Main.resetMapFull`: recentre on the next `prepare`.
    reset_pos: bool,
    /// `Main.PanTargetMapFullscreen` + `PanTargetMapFullscreenEnd`
    /// (`Main.cs:849-851`, seeds false / (-1,-1) `:66758-66759`): an
    /// offscreen pylon marker click pans the fullscreen map toward the
    /// target (`TeleportPylonsMapLayer.cs:105-107`, the 0.15 lerp
    /// `Main.cs:56868-56892`). `None` = the C# flag false. The step itself
    /// rides the overlay pick (f29 `map_pylons.rs::pan_target_step` / e17
    /// `prepare`); the union carries the state so the input-side cancels
    /// (`Player.cs:24776-24791` movement keys, `Main.cs:56925`
    /// resetMapFull, `Player.cs:32199` door close) have their seam —
    /// W4-f46 shared-gap close (research/84 §10).
    pub pan_target: Option<[f32; 2]>,
    /// `PingMapLayer`'s pool (`PingMapLayer.cs:13-24`): the ping positions
    /// in world tiles + their age in seconds (the C# stamps `DateTime.Now`,
    /// compares `TotalSeconds > 15` and draws the 10 Hz frame row from it).
    /// The age is refreshed from the wall-clock birth stamp at draw time
    /// (`ping_times`), not accumulated from frame `dt` (`c1872`).
    pub pings: Vec<([f32; 2], f32)>,
    /// Wall-clock birth stamps parallel to `pings` (`PingMapLayer.cs:17`
    /// `readonly DateTime Time = DateTime.Now`), same indices (`c1872`).
    ping_times: Vec<std::time::Instant>,
    /// `Main.TriggerPing`'s MP half (`Main.cs:56546-56549`): the markers added
    /// this frame that still need the `NetPingModule` relay.
    pub ping_outbox: Vec<[f32; 2]>,
    /// `Main.updateMap` (`Main.cs:799`, `Rectangle?`) — the area the last
    /// `ExportToMiniMap` revealed (`LightingEngine.cs:269`; the legacy
    /// engine's `:432` rect through the `MapLightExport` seam). The
    /// `Main.cs:63590-63598` consume arm reads it: `Some` + unpaused draws
    /// the area and nulls the slot; the `refreshMap` → `ClearMapDraw`
    /// consume rides INSIDE that arm (`:63592-63595`).
    pub update_map: Option<[i32; 4]>,
    /// `Main.refreshMap` (`Main.cs:789`): a full map redraw is requested —
    /// `MapRenderer.QueueChange`'s 2048-per-target threshold (`:307-311`)
    /// and the `/map` command (`ToolkitDebugCommands.cs:487`) arm it; the
    /// consume clears it and resets the section sweep (`:63594-63595`).
    pub refresh_map: bool,
    /// `MapRenderer.changeQueues` (`MapRenderer.cs:33`, `:70-77`): the
    /// per-target pending-change lists, `[x / 2000, y / 1800]` over the
    /// 5x2 target grid (`:62-65`). `QueueChange` (`:300-316`) appends
    /// while under the threshold; at `ChangeRefreshThreshold = 2048`
    /// (`:71`) it arms `refreshMap` instead (`:307-311`). The port's
    /// single world-sized texture uploads the tiles directly (the dirty
    /// list), so the lists' only live semantics are the threshold counter
    /// and the `DrawToMap` refresh-clear (`:148-160`).
    change_queues: Vec<Vec<(i32, i32)>>,
    /// `Main.loadMap` (`Main.cs:795`): the `.map` load's staged-upload gate
    /// (`WorldMap.cs:212`). The port's load uploads in one bulk write, so
    /// the flag is armed for the record and the `!Main.loadMap` gate
    /// (`Main.cs:63567`) reads it — cleared by the `DrawToMap` consume
    /// (`MapRenderer.cs:199`).
    pub load_map: bool,
    /// `Main.clearMap` (`Main.cs:805`): wipe the map targets on the next
    /// `DrawToMap` (`MapRenderer.cs:161-173`). Armed by the `.map` load
    /// (`WorldMap.cs:211`), `/map` + `/clearmap`
    /// (`ToolkitDebugCommands.cs:483`/`:499`) and the world clear
    /// (`WorldGen.cs:6982`); the port's single texture clears with one
    /// transparent bulk write.
    pub clear_map: bool,
    /// `Main.mapReady` (`Main.cs:797`): a `DrawToMap` has completed —
    /// `Main.DrawMap`'s second gate (`Main.cs:55283`,
    /// `!mapEnabled || !mapReady`). Set by the draw tail
    /// (`MapRenderer.cs:197`); the world clear drops it
    /// (`WorldGen.cs:6985`).
    pub map_ready: bool,
    /// `Main.loadMapLock` (`Main.cs:793`) + `Main.loadMapLastX`
    /// (`Main.cs:791`): the staged-upload progress pair — armed by the
    /// load (`WorldMap.cs:213`), read by the world-load wait loop
    /// (`WorldGen.cs:6823-6825`) and the netplay connect status
    /// (`Netplay.cs:506-508`), cleared by the draw tail
    /// (`MapRenderer.cs:198-200`). The port's bulk write completes in one
    /// frame, so `load_map_last_x` stays 0 (the tail's reset value).
    pub load_map_lock: bool,
    pub load_map_last_x: i32,
    /// `Main.MapPylonTile` (`Main.cs`, default `Point16(-1, -1)`): the pylon
    /// whose network lines the fullscreen map draws — set by the pylon tile
    /// right-click (`Player.cs:32479-32488`), cleared by `TryOpeningFullscreenMap`
    /// (`:29356`) and the inventory map icon (`Main.cs:42179-42190`).
    pub pylon_tile: (i32, i32),
    /// `Main.mouseLeft && Main.mouseLeftRelease` (`Main.cs:56870`): the press
    /// edge that cancels an in-progress pan, sampled by the frame before
    /// `prepare` (the C# reads the live input inside `DrawMap`). The pan
    /// state itself is the union's `pan_target: Option<[f32; 2]>` above
    /// (`None` = the C# flag false, `Some(end)` = armed + destination —
    /// research/84 §10.3 step 2's representation keep-one).
    pub pan_cancel_press: bool,
    /// `Main.cancelWormHole` (`Main.cs:2679`): the pylon marker hover sets it
    /// (`TeleportPylonsMapLayer.cs:81`) so a same-frame unity-potion hover
    /// cannot also claim the click; the fullscreen tail clears it
    /// (`Main.cs:57538`).
    pub cancel_wormhole: bool,
}

impl WorldMap {
    pub fn new(world: &World) -> Self {
        // `Main.cs:911-920`: the four axis statics are process-lifetime (the
        // keys and the frame buttons mutate them, `ClearWorld` never resets
        // them), so a new world's map inherits the previous tuning (c6390).
        let [minimap_scale, minimap_alpha, overlay_scale, overlay_alpha] = map_axis_statics();
        Self {
            tiles: vec![MapTile::default(); (world.width as usize) * (world.height as usize)],
            tiles_w: world.width as usize,
            tiles_h: world.height as usize,
            open: false,
            // `Main.cs:928` `mapFullscreenScale = 4f` (the static's initial
            // value; the 2.5 open scale is written only by `set_open`).
            scale: MAP_FULLSCREEN_SCALE_INITIAL,
            pos: [0.0, 0.0],
            minimap_scale, // `Main.cs:912` default 1.05
            minimap_alpha, // `Main.cs:914` default 1.0
            overlay_scale, // `Main.cs:916` default 2.5
            overlay_alpha, // `Main.cs:918` default 0.35
            // `WorldGen.cs:6983` (`ClearWorld`) resets `Main.mapTime = 0` on
            // every world load — this constructor is the port's world-load
            // seam. `Main.mapTimeMax` keeps the static ctor's 30
            // (`Main.cs:66746`; `ClearWorld` never resets it, so it survives
            // world entry until the gfx-quality loop recomputes it).
            map_time: 0,
            map_time_max: 30,
            map_delay: 2, // `Main.cs:66504` (static ctor), `WorldGen.cs:6947`
            minimap_state: 0, // `LightingEngine.cs:241`
            dirty: Vec::new(),
            uploaded: false,
            needs_full_upload: false,
            // `FileMetadata.FromCurrentSettings` (`FileMetadata.cs:35-43`):
            // revision 0, not favourite.
            map_file_revision: 0,
            map_file_favourite: false,
            // `Main.cs:926`: `Main.resetMapFull` defaults false and the
            // world clear never touches it; only the map-open paths arm it
            // (`Player.cs:29358`, `Main.cs:42190`), matching `set_open`.
            reset_pos: false,
            // `Main.cs:932-933`: `PanTargetMapFullscreen = false`,
            // `PanTargetMapFullscreenEnd = (-1, -1)` — no pan armed.
            pan_target: None,
            pings: Vec::new(),
            ping_times: Vec::new(),
            ping_outbox: Vec::new(),
            update_map: None,
            refresh_map: false,
            // `MapRenderer.cs:62-77`: 5x2 targets, one change list each.
            change_queues: vec![Vec::new(); 5 * 2],
            load_map: false,
            // `WorldGen.clearWorld` (`WorldGen.cs:6982`): every world load
            // arms `Main.clearMap = true` (the texture wipe the first
            // `DrawToMap` consumes). `WorldMap::new` is the port's
            // world-load construction (boot / swap / net install), so the
            // flag arms here (W4-f46 salvage, research/84 §6.6);
            // `mapTime = 0` / `updateMap = null` / `mapReady = false` /
            // `refreshMap = false` (`:6983-6986`) are the defaults above.
            clear_map: true,
            map_ready: false,
            load_map_lock: false,
            load_map_last_x: 0,
            pylon_tile: (-1, -1),
            pan_cancel_press: false,
            cancel_wormhole: false,
        }
    }

    /// `WorldMap.Clear` (`WorldMap.cs:249-258`): every tile's
    /// `MapTile.Clear` — type/light/extra zeroed. The callers are the world
    /// clear (`WorldGen.cs:6971`, gated on `mapReady`) and `/clearmap`
    /// (`ToolkitDebugCommands.cs:500`).
    pub fn clear(&mut self) {
        for t in self.tiles.iter_mut() {
            t.clear();
        }
    }

    /// `Main.cs:55550-55566`: the style-2 overlay's draw-side clamps —
    /// scale `screenWidth/maxTilesX .. 16*RenderZoom` (`:55550-55558`,
    /// [`overlay_scale_clamp`]'s two ifs in C# order), alpha `0.01..1`
    /// (`:55559-55566`). `render_zoom` is the caller's
    /// `forced_minimum_zoom(screen) * zoom` product (`Main.cs:61999`).
    /// Called on the draw half beside `prepare` (the same site as
    /// `clamp_minimap_axes` runs inside it) — the C# clamps inside the
    /// style-2 draw branch; the port's every-in-world-frame placement is
    /// the same idempotent projection (research/84 §10.7 row 7's
    /// equivalence argument).
    pub fn clamp_overlay_axes(&mut self, screen_w: f32, world_w: i32, render_zoom: f32) {
        self.overlay_scale =
            overlay_scale_clamp(screen_w, world_w, render_zoom, self.overlay_scale);
        self.overlay_alpha = map_alpha_clamp(self.overlay_alpha);
    }

    /// Reveals from `light` on the `ProcessArea` 4-state cadence (export on
    /// `MinimapUpdate`) — the
    /// `LightingEngine.ExportToMiniMap` rect (`LightingEngine.cs:246-270`):
    /// the engine's processed area shrunk 28 tiles on every side, intersected
    /// with the world bounds inset 40 and the scene area
    /// (`MapHelper.sceneArea`, `MapHelper.CaptureSceneState`,
    /// `MapHelper.cs:1818-1822`, the call at `:1820` = `Utils.CenteredRectangle(TileCenter,
    /// ZoneScanSize)` — the 169x124 box, `SceneMetrics.cs:917-919`'s
    /// 1920x1200 / 16 + the 25 px padding - 1). All three rects are
    /// HALF-OPEN (`Rectangle.Intersect`, XNA): the old inclusive walk
    /// revealed one extra column/row past every edge (W4-e18).
    /// `map_enabled` is `Main.mapEnabled`, the export's first gate (`:248`).
    pub fn update(
        &mut self,
        world: &World,
        player: Option<&Player>,
        light: &LightMap,
        map_enabled: bool,
        dt: f32,
    ) {
        self.update_with_scene(world, player, light, map_enabled, dt, None)
    }

    /// [`Self::update`] with `Main.SceneMetrics` — the live driver's
    /// `MapHelper.CaptureSceneState` (`MapHelper.cs:1817-1821`) feeds the
    /// scene-area/snowiness and zone-option arms. `scene == None` models the
    /// C# default `MapHelper.sceneArea = Rectangle.Empty` (`MapHelper.cs:199`):
    /// the intersect is empty and nothing reveals (A07-0180). The `player`
    /// argument is kept for API compatibility only — the box uses
    /// `scene.tile_center`, like `CaptureSceneState`.
    pub fn update_with_scene(
        &mut self,
        world: &World,
        player: Option<&Player>,
        light: &LightMap,
        map_enabled: bool,
        dt: f32,
        scene: Option<&tr_core::scene::SceneMetrics>,
    ) {
        let _ = dt;
        // `LightingEngine.cs:79-112`: `ProcessArea` advances a 4-state cycle
        // (`MinimapUpdate` → `ExportMetrics` → `Scan` → `Blur`) and calls
        // `ExportToMiniMap` only on the `MinimapUpdate` state — once per 4
        // draws. The modern engine never reads the legacy `mapTime` budget
        // (its only reader is `LegacyLighting.cs:349`). The old gate re-armed
        // `mapTime` from the gfx-quality budget (`Main.cs:17270-17277`), so it
        // stalled the reveal up to `mapTimeMax + 1` frames at quality < 0.8 and
        // ran 4× too often when `mapTimeMax == 0` (`Main.cs:63522-63525`).
        if self.minimap_state != 0 {
            self.minimap_state = (self.minimap_state + 1) % 4;
            return;
        }
        self.minimap_state = 1;
        // `LightingEngine.cs:81-89`: on the `MinimapUpdate` tick the engine
        // decrements `Main.mapDelay` INSTEAD of exporting (the static ctor
        // arms 2, `Main.cs:66504`; the world-load reset re-arms it,
        // `WorldGen.cs:6947`).
        if self.map_delay > 0 {
            self.map_delay -= 1;
            return;
        }
        // `LightingEngine.cs:248`: `!Main.mapEnabled || processed area empty`.
        if !map_enabled || light.w <= 0 || light.h <= 0 {
            return;
        }
        // `:256`: `MapHelper.sceneArea` is the scene-metrics scan's
        // player-centred box — its C# static defaults to `Rectangle.Empty`
        // (`MapHelper.cs:199`) and only `CaptureSceneState`
        // (`MapHelper.cs:1818-1822`, `SceneState.cs:64`) fills it, so without
        // a scan snapshot the intersect is empty and nothing reveals.
        // `LightingEngine.cs:269` still assigns `Main.updateMap = area`
        // (Rectangle.Empty) on that empty intersect, so the slot is armed
        // here too (c6391).
        // A07-0180: the box comes from the scan snapshot's `TileCenter`
        // (`metrics.TileCenter`, `MapHelper.cs:1820`), NOT the live player
        // centre — object-tracking cameras (golf/drone, spectating) move the
        // scan without moving `LocalPlayer.Center`, and a missing snapshot
        // (`scene == None`) is the C# default `Rectangle.Empty` sceneArea.
        // C# `ExportToMiniMap` reads no player state at all.
        let _ = player;
        let Some(scene) = scene else {
            self.update_map = Some([0, 0, 0, 0]);
            return;
        };
        // `LightingEngine.cs:252`: `Rectangle(_activeProcessedArea.X + 28,
        // .Y + 28, .Width - 56, .Height - 56)`. `_activeProcessedArea` is the
        // SCAN rect, which `ProcessScan` already inflated by 28 (`:117`), so
        // that rectangle reduces to EXACTLY the caller's visible rect — there
        // is no second inset. `visible_*` below already holds that rect's
        // INCLUSIVE origin + width (`x1 = ax + aw` is the exclusive end), so
        // it is exported as-is; the old `+28/-28` shrank an 80x60 window to
        // 24x4 (64x12 for a 120x68 screen) and has been removed.
        // `LightingEngine.cs:252-269` has NO fallback — an empty intersect
        // stays empty (see the arm below).
        let (ax, ay, aw, ah) = (
            light.visible_x0,
            light.visible_y0,
            light.visible_w,
            light.visible_h,
        );
        let mut x0 = ax;
        let mut y0 = ay;
        let mut x1 = ax + aw;
        let mut y1 = ay + ah;
        // `:253-255`: `Rectangle(0, 0, maxX, maxY).Inflate(-40, -40)` —
        // the half-open world rect [40, maxX - 40) x [40, maxY - 40).
        x0 = x0.max(40);
        y0 = y0.max(40);
        x1 = x1.min(world.width - 40);
        y1 = y1.min(world.height - 40);
        // `MapHelper.cs:1820`: `CenteredRectangle(metrics.TileCenter,
        // ZoneScanSize)` (`Utils.cs:966-969`, the Point overload — integer
        // halves, size kept whole). `TileCenter` is the scan centre's
        // `ToTileCoordinates().ClampedInWorld()` (`SceneMetrics.cs:333`):
        // `(int)v >> 4` (`Utils.cs:1807-1810`) of the player CENTRE
        // (`Main.cs:62534`), both axes clamped to `maxTilesX - 1` — the
        // vanilla Y clamp reads `maxTilesX` too (`Utils.cs:1855-1858`,
        // latent bug pinned in `scene_scan.rs`'s `scan_scene_full`).
        let (zw, zh) = tr_core::scene::ZONE_SCAN_SIZE;
        // A07-0180: `metrics.TileCenter` is the SCAN centre the snapshot was
        // captured with (`SceneMetrics.cs:333-334`,
        // `Center.ToTileCoordinates().ClampedInWorld()`), clamped the same way
        // here (both axes to `maxTilesX - 1`, the vanilla Y clamp bug).
        let (cx, cy) = scene.tile_center;
        let cx = cx.clamp(0, world.width - 1);
        let cy = cy.clamp(0, world.width - 1);
        x0 = x0.max(cx - zw / 2);
        y0 = y0.max(cy - zh / 2);
        x1 = x1.min(cx - zw / 2 + zw);
        y1 = y1.min(cy - zh / 2 + zh);
        // `Rectangle.Intersect`: an empty overlap has Left >= Right — XNA
        // returns `Rectangle.Empty` (0, 0, 0, 0), not the inverted rect
        // (W4-f46 salvage, research/84 §6.5). `LightingEngine.cs:269` arms
        // `Main.updateMap = area` even when the intersect came back empty —
        // the driver still runs its consumer (`Main.cs:63590-63598`).
        if x0 >= x1 || y0 >= y1 {
            self.update_map = Some([0, 0, 0, 0]);
            return;
        }
        let changed = reveal_rect_with_scene(world, &mut self.tiles, light, x0, y0, x1, y1, Some(scene));
        self.dirty.extend(changed);
        // `LightingEngine.cs:269`: `Main.updateMap = area` — the revealed
        // rect rides the `Main.cs:63590-63598` consume arm (the port's
        // texture sync already ran through `dirty`; the slot drives the
        // `refreshMap` → `ClearMapDraw` consume and the null-out).
        self.update_map = Some([x0, y0, x1 - x0, y1 - y0]);
    }

    /// `WorldMap.UpdateType` (`WorldMap.cs:65-93`) — see the tr-core free fn.
    /// `tile_loaded` is the C# `Main.sectionManager.TileLoaded(x, y)` gate
    /// (`:81-84`), fed from the app's `map_sections::MapSections`. `scene` is
    /// the per-frame `Main.SceneMetrics` snapshot the C# reads as live statics
    /// (`MapHelper.cs:2044-2068`, `:2111-2124`).
    pub fn update_type(
        &mut self,
        world: &World,
        x: i32,
        y: i32,
        tile_loaded: bool,
        scene: Option<&tr_core::scene::SceneMetrics>,
    ) -> bool {
        update_type_with_scene(world, &mut self.tiles, x, y, tile_loaded, scene)
    }

    /// `WorldMap.QueueUpdate` (`WorldMap.cs:95-105`) — see the tr-core free fn.
    pub fn queue_update(&mut self, x: i32, y: i32) -> bool {
        crate::map::queue_update(
            &mut self.tiles,
            x,
            y,
            self.tiles_w as i32,
            self.tiles_h as i32,
        )
    }

    /// `WorldMap.ClearEdges` (`WorldMap.cs:261-291`) — the map load's edge
    /// clear (`WorldMap.cs:211`).
    pub fn clear_edges(&mut self, world: &World) {
        let _ = crate::map::clear_edges(&mut self.tiles, world.width, world.height);
    }

    /// `WorldMap.UnlockMapSection` (`WorldMap.cs:109-138`) — the 200x150
    /// section clamped into the world inset 40. `pretty` is the C#'s
    /// `DebugOptions.unlockMap == 2` (`:120`, the `/map pretty` chat command,
    /// `ToolkitDebugCommands.cs:480-494`); the other mode is the full
    /// `UpdateLighting(255)` sweep. The section rect goes dirty: the C# queues
    /// each revealed tile through `MapRenderer.QueueChange`, and re-uploading
    /// the rect is the same pixels for one texture sync.
    ///
    /// Scene-less wrapper around [`Self::unlock_section_with_scene`]
    /// (`scene = None`). The C# `UpdateLighting` -> `CreateMapTile` reads the
    /// live `Main.SceneMetrics` (`MapHelper.cs:2045-2067`, `:2109-2122`); the
    /// reveal sweep (`app/frame/world.rs`) should route through the
    /// `_with_scene` form with the frame snapshot (AUDIT 3 c0729).
    pub fn unlock_section(&mut self, world: &World, sx: i32, sy: i32, pretty: bool) {
        self.unlock_section_with_scene(world, sx, sy, pretty, None);
    }

    /// [`Self::unlock_section`] with the per-frame `Main.SceneMetrics`
    /// snapshot threaded through the reveal walk
    /// (`tr_core::map::unlock_map_section_with_scene`): the zone-option tint
    /// (`MapHelper.cs:2109-2122`) and the `sceneArea`/`sceneSnowiness`
    /// background arm (`:2045-2067`). The dirty rect is unchanged: the C#
    /// queues each revealed tile through `MapRenderer.QueueChange`, and
    /// re-uploading the rect is the same pixels for one texture sync.
    pub fn unlock_section_with_scene(
        &mut self,
        world: &World,
        sx: i32,
        sy: i32,
        pretty: bool,
        scene: Option<&tr_core::scene::SceneMetrics>,
    ) {
        unlock_map_section_with_scene(world, &mut self.tiles, sx, sy, pretty, scene);
        // `:111-119` — the SAME clamped rect the reveal walk used
        // (`crate::map::section_rect`, the max-first `Utils.Clamp`): the
        // dirty push cannot drift from the walk (W4-e18; the old duplicate
        // min-first clamp folded differently on test-sized worlds).
        let (x0, y0, x1, y1) = section_rect(world, sx, sy);
        for y in y0..y1 {
            for x in x0..x1 {
                self.dirty.push((x, y));
            }
        }
    }

    /// The `/map` chat command (`ToolkitDebugCommands.cs:480-494`): the
    /// command only arms flags — `Main.clearMap = true`, then
    /// `DebugOptions.unlockMap = 1` (flat) or `2` (pretty) plus
    /// `Main.refreshMap = true` when off, or `unlockMap = 0` when already
    /// on. The reveal itself rides the section sweep
    /// (`App::map_reveal_sweep_core`, `Main.cs:63569-63589`): the `refreshMap`
    /// re-walk (`:63592-63595`) clears the drawn bits and the spiral
    /// re-visits every section, unlocking each as it draws.
    /// W4-f46 salvage (research/84 §4) replaces the old dead bulk ceil-loop
    /// sweep; the option is `App.debug_unlock_map` in the union (the C#
    /// `DebugOptions.unlockMap` static), so it rides in by `&mut i32`.
    pub fn unlock_map(&mut self, debug_unlock_map: &mut i32, pretty: bool) {
        self.clear_map = true; // `:483`, both arms
        if *debug_unlock_map == 0 {
            // `:484-488`.
            *debug_unlock_map = if pretty { 2 } else { 1 };
            self.refresh_map = true; // `:487`
        } else {
            // `:489-492`: a second `/map` turns the reveal off.
            *debug_unlock_map = 0;
        }
    }

    /// `MapRenderer.DrawToMap_Section` (`MapRenderer.cs:318-368`): paint
    /// one 200x150 section into the map texture. The C# walks the section
    /// row-major (`i` = y outer, `j` = x inner, `:340-348`) through
    /// `GetMapTileXnaColor` and blits the 200x150 cache at the target
    /// offset; the port writes the same pixels as one region upload. The
    /// section rect is NOT inset-clamped here (that clamp is
    /// `UnlockMapSection`'s, `WorldMap.cs:111-119`) — the C# draw walks the
    /// full 200x150 rect and indexes `Main.Map` unclamped (`:340-348`; the
    /// target grid covers every vanilla world size exactly,
    /// `MapRenderer.cs:93-102`). Clipping to the world bounds and returning
    /// `None` for an off-world section are port-only defensive guards.
    /// W4-f46 salvage, research/84 §6.2.
    pub fn draw_to_map_section(
        &mut self,
        r: &mut SpriteRenderer,
        gpu: &tr_render::Gpu,
        world: &World,
        sx: i32,
        sy: i32,
    ) {
        let Some((x0, y0, w, h, rgba)) = self.section_pixels(world, sx, sy) else {
            return;
        };
        r.write_map_region(gpu, x0 as u32, y0 as u32, w, h, &rgba);
    }

    /// The GPU-free pixel half of [`Self::draw_to_map_section`]
    /// (`MapRenderer.cs:318-348`): the section rect (clipped to the world as
    /// a port-only guard; the C# is unclamped) and its row-major colour
    /// cache. Returns `None` for an off-world section (also a port guard).
    /// The witnesses exercise this directly (no renderer needed).
    pub fn section_pixels(
        &self,
        world: &World,
        sx: i32,
        sy: i32,
    ) -> Option<(i32, i32, u32, u32, Vec<[u8; 4]>)> {
        let x0 = sx * 200;
        let y0 = sy * 150;
        let x1 = (x0 + 200).min(world.width);
        let y1 = (y0 + 150).min(world.height);
        if x0 >= x1 || y0 >= y1 {
            return None;
        }
        let w = (x1 - x0) as u32;
        let h = (y1 - y0) as u32;
        let mut rgba = vec![[0u8; 4]; (w * h) as usize];
        // `:340-348`: row-major over the section, `GetMapTileXnaColor` per
        // tile. The C# blits the colour unconditionally (`:363`) and the
        // alpha rides `colorLookup[Type].A`: only index 0 is
        // `Color.Transparent` (`MapHelper.cs:1714-1715`), every other entry
        // keeps A=255 (`GetMapTileXnaColor` scales only R,G,B,
        // `MapHelper.cs:1889-1892`) — so a tile is transparent exactly when
        // `ty == 0`, independent of `light` (c6397). Unrevealed tiles are
        // `ty == 0, light == 0` and stay transparent.
        for y in y0..y1 {
            for x in x0..x1 {
                let t = self.tiles[world.index(x, y)];
                if t.ty != 0 {
                    let [cr, cg, cb] = get_map_tile_color(t, x, y);
                    rgba[((y - y0) as u32 * w + (x - x0) as u32) as usize] = [cr, cg, cb, 255];
                }
            }
        }
        Some((x0, y0, w, h, rgba))
    }

    /// `MapRenderer.QueueChange` (`MapRenderer.cs:300-316`): the changed
    /// tile queues into its target's list (`[x / 2000, y / 1800]`,
    /// `textureMaxWidth/Height` `:62-63`) while the list holds fewer than
    /// `ChangeRefreshThreshold = 2048` (`:71`) entries; the first call that
    /// finds `Count == 2048` (the 2049th for one target) is NOT added and
    /// `Main.refreshMap` arms instead (`:307-310`). While `refreshMap` is
    /// already armed the whole call is a no-op (`:302`). The port's single
    /// texture uploads the
    /// changed tiles directly through the dirty list; the queues keep the
    /// threshold semantics — the only producer of `refreshMap` besides
    /// the `/map` command. Out-of-grid coords drop: the C# indexes
    /// `changeQueues[num, num2]` unguarded (`:306`) but every producer
    /// walks world-clamped rects, so the arm is unreachable there.
    pub fn queue_change(&mut self, x: i32, y: i32) {
        if self.refresh_map {
            return; // `:302`
        }
        let (tx, ty) = (x / 2000, y / 1800); // `:304-305`
        if !(0..5).contains(&tx) || !(0..2).contains(&ty) {
            return; // the 5x2 target grid (`:64-65`)
        }
        let q = &mut self.change_queues[(ty * 5 + tx) as usize];
        if q.len() >= 2048 {
            self.refresh_map = true; // `:307-311`
        } else {
            q.push((x, y)); // `:313`
        }
    }

    /// `MapRenderer.ChangesQueued` (`MapRenderer.cs:37-56`): any target's
    /// change list is non-empty.
    pub fn changes_queued(&self) -> bool {
        self.change_queues.iter().any(|q| !q.is_empty())
    }

    /// `MapRenderer.DrawToMap`'s queue half (`MapRenderer.cs:148-160`,
    /// `:230-246`): the `clearMap || refreshMap` head clears every change
    /// list (`:148-160`); otherwise each target's list drains through the
    /// draw and clears at its tail (`:246`). The port's texture writes
    /// already ran through the dirty list (`prepare`), so both paths end
    /// with empty lists. The `refreshMap` flag itself is consumed by the
    /// `Main.cs:63592-63595` arm, not here — the C# never clears it inside
    /// `DrawToMap`. The tail (`MapRenderer.cs:197-200`) sets `mapReady`,
    /// zeroes `loadMapLastX` and lifts `loadMap`/`loadMapLock`.
    pub fn draw_to_map_queues(&mut self) {
        for q in self.change_queues.iter_mut() {
            q.clear();
        }
        // `:197-200`: the draw completes the staged `.map` upload.
        self.map_ready = true; // `:197`
        self.load_map_last_x = 0; // `:198`
        self.load_map = false; // `:199`
        self.load_map_lock = false; // `:200`
    }

    /// The edit-queue drain's push (the `MapRenderer.QueueChange` analog —
    /// the frame routes `MapUpdateQueue::update`'s changed tiles here).
    pub(crate) fn push_dirty(&mut self, tiles: Vec<(i32, i32)>) {
        self.dirty.extend(tiles);
    }

    /// `PingMapLayer.Add` (`PingMapLayer.cs:49-56`): up to 100 pings; the
    /// position is world tiles and the birth stamp is wall-clock
    /// (`DateTime.Now`, `:17`). The C# caller is `Main.TriggerPing`
    /// (`Main.cs:56541-56551`), which adds locally and - in MP - also sends the
    /// `NetPingModule` packet.
    pub fn add_ping(&mut self, pos: [f32; 2]) {
        self.add_ping_at(pos, std::time::Instant::now());
    }

    /// [`Self::add_ping`] with an explicit wall-clock stamp (tests).
    pub(crate) fn add_ping_at(&mut self, pos: [f32; 2], at: std::time::Instant) {
        if self.pings.len() < 100 {
            self.pings.push((pos, 0.0));
            self.ping_times.push(at);
        }
    }

    /// `Main.TriggerPing` (`Main.cs:56541-56551`): add the marker and queue
    /// the relay, which the frame sends through `NetPingModule` when a
    /// connection is live (`Main.cs:56546-56549`).
    pub(crate) fn trigger_ping(&mut self, pos: [f32; 2]) {
        self.add_ping(pos);
        self.ping_outbox.push(pos);
    }

    /// `PingMapLayer.Draw`'s expiry against the wall clock
    /// (`PingMapLayer.cs:34-45`): `totalSeconds = (DateTime.Now - Time)
    /// .TotalSeconds`; the ping is DRAWN first (`context.Draw`, `:41`) and
    /// only then removed when `> 15.0` (`:42-45`), so it keeps one final
    /// drawn frame past the 15 s mark (c6399). `pings[i].1` carries the age
    /// of the previous drawn frame: once it is already `> 15.0` the ping was
    /// shown on that frame, and this call performs the removal.
    pub fn age_pings(&mut self) {
        self.age_pings_at(std::time::Instant::now());
    }

    /// [`Self::age_pings`] at an explicit wall-clock instant (tests).
    pub(crate) fn age_pings_at(&mut self, now: std::time::Instant) {
        let mut i = 0;
        while i < self.pings.len() {
            let elapsed = now.duration_since(self.ping_times[i]).as_secs_f64();
            if elapsed > 15.0 && self.pings[i].1 > 15.0 {
                self.pings.remove(i);
                self.ping_times.remove(i);
            } else {
                self.pings[i].1 = elapsed as f32;
                i += 1;
            }
        }
    }

    /// Tiles changed since the previous call (`prepare` uploads these).
    pub fn take_dirty(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.dirty)
    }

    /// `Main.mapTime` (`Main.cs:886`).
    pub fn map_time(&self) -> i32 {
        self.map_time
    }

    /// `Main.mapDelay` (`Main.cs:229`).
    pub fn map_delay(&self) -> i32 {
        self.map_delay
    }

    /// `Main.mapDelay = 2` on world entry (`WorldGen.cs:6947`, the static
    /// ctor `Main.cs:66504`) — the Color path's twin of
    /// `LegacyLighting::reset_map_delay`. The fresh `WorldMap` a world load
    /// builds already arms 2; this is the in-place re-arm seam.
    pub fn reset_map_delay(&mut self) {
        self.map_delay = 2;
    }

    /// `Main.cs:63522-63525`: the per-frame `mapTime` countdown. The legacy
    /// engine's export (`LegacyLighting.cs:349-373`) reads the counter and
    /// re-arms it from `mapTimeMax`; the modern `ExportToMiniMap` path uses
    /// the 4-state `ProcessArea` cycle ([`Self::update`]) instead and never
    /// reads `mapTime`. The frame calls this once per update while a legacy
    /// mode is active (S1-E-19 wave B).
    pub fn tick_map_time(&mut self) {
        if self.map_time > 0 {
            self.map_time -= 1;
        }
    }

    /// `Main.cs:63526-63529`: `if (gameMenu) mapTime = mapTimeMax;` — a
    /// front-end frame re-arms the legacy minimap countdown every drawn frame.
    pub fn reset_map_time(&mut self) {
        self.map_time = self.map_time_max;
    }

    /// `Main.mapTime = Math.Max(mapTime, floor)` (`Main.cs:64264-64267`,
    /// `BlackFadeCameraTeleport`): the teleport fade arms at least `floor`
    /// frames of legacy minimap refresh.
    pub fn raise_map_time(&mut self, floor: i32) {
        if self.map_time < floor {
            self.map_time = floor;
        }
    }

    /// `WorldGen.SectionTileFrame`'s head (`WorldGen.cs:81854`):
    /// `Main.mapTime = Main.mapTimeMax + 10` — the re-frame burst delays the
    /// next legacy minimap export by the quality budget plus 10 frames (the
    /// modern engine ignores `mapTime`).
    pub fn arm_map_time_burst(&mut self) {
        self.map_time = self.map_time_max + 10;
    }

    /// The `Main.Map` seam for the legacy engine's minimap light export
    /// (`TryUpdatingMapWithLight`, `LegacyLighting.cs:371-433`, S1-E-19 wave
    /// B): borrows the tile array and the `mapTime` counter so the engine can
    /// run `WorldMap.UpdateLighting` (`WorldMap.cs:49-63`) and re-arm the
    /// countdown. `map_enabled` is `Main.mapEnabled` (`Main.cs:813`), the
    /// export gate (`:349`). The changed tiles come back through the seam's
    /// `changed` list — the driver pushes them into the texture's dirty list.
    pub fn legacy_light_export(
        &mut self,
        map_enabled: bool,
    ) -> tr_core::lighting::legacy::MapLightExport<'_> {
        self.legacy_light_export_with_scene(map_enabled, None)
    }

    /// [`Self::legacy_light_export`] with the per-frame `Main.SceneMetrics`
    /// snapshot (`MapLightExport::scene`, F382 c3065): the legacy export's
    /// `UpdateLighting` -> `CreateMapTile` reads the live scene statics
    /// (`MapHelper.cs:2045-2067`, `:2109-2122`). The frame driver passes
    /// `Some(&self.scene_metrics)` beside its borrow (AUDIT 3 c0729; F382 /
    /// F568 follow-up — `app/frame/draw.rs` call site, outside this file).
    pub fn legacy_light_export_with_scene<'a>(
        &'a mut self,
        map_enabled: bool,
        scene: Option<&'a tr_core::scene::SceneMetrics>,
    ) -> tr_core::lighting::legacy::MapLightExport<'a> {
        let mut export = tr_core::lighting::legacy::MapLightExport::new(
            &mut self.tiles,
            &mut self.map_time,
            self.map_time_max,
            map_enabled,
        );
        export.scene = scene;
        export
    }

    /// `WorldMap.IsRevealed` (`WorldMap.cs:44-47`): the tile has been
    /// explored. The C# reads `_tiles[x, y].Light > 0`; the port's guard is on
    /// the bounds because its array is flat.
    pub fn tile_revealed(&self, world: &World, x: i32, y: i32) -> bool {
        world.in_bounds(x, y) && self.tiles[world.index(x, y)].light > 0
    }

    /// Loads the explored tiles from `<world>.map` (`MapHelper.LoadMap`, invoked
    /// at world load). Returns `false` when the file is absent, a release the
    /// C# ignores (`> 329`, `WorldMap.cs:197`), or does not match this world. The whole map
    /// texture is re-uploaded on the next `prepare`.
    /// `WorldMap.Load`'s `!Main.mapEnabled` early return (`WorldMap.cs:180-183`)
    /// is enforced by the live callers (`saveglue::load_map`,
    /// `saveglue.rs:1072-1074`); moving it behind this seam would need a new
    /// `map_enabled` parameter (a public signature change).
    pub fn load(&mut self, world: &World, path: &std::path::Path) -> bool {
        // `WorldMap.Load`'s `Lighting.Clear()` head (`WorldMap.cs:178`) is the
        // lighting engine's reset — the port's world-load path builds a fresh
        // engine, so there is nothing to clear here.
        let outcome = match load_map_file_outcome(world, &mut self.tiles, path) {
            Ok(outcome) => outcome,
            // `WorldMap.cs:190`: `FileUtilities.ReadAllBytes` runs BEFORE the
            // `try` (`:192`) — a read IO failure (locked/sharing/permission)
            // propagates out of `Load` and never enters the catch arm that
            // copies `.bad` and calls `Clear()` (c6401/c6402). An absent file
            // (`TryGetMapPath` false, `:185-189`) has no side effects except
            // resetting the metadata to `FromCurrentSettings` (`:187`,
            // A07-0182); an IO failure leaves it untouched.
            Err(_) => {
                if !path.exists() {
                    self.map_file_revision = 0;
                    self.map_file_favourite = false;
                }
                return false;
            }
        };
        // A07-0182 — `MapHelper.cs:3384`/`:3790` (`FileMetadata.Read`) and
        // `:3388`/`:3794` (`FromCurrentSettings` for a pre-135 release): the
        // load latches the header's revision/favourite into the in-memory
        // `Main.MapFileMetadata` twin before the world-id check. The silent
        // `UnsupportedVersion` arm never enters a loader, so it changes
        // nothing; a corrupt-but-present file still latches a valid header
        // (the C# assignment precedes the throw).
        if !matches!(outcome, MapLoadOutcome::UnsupportedVersion) {
            if let Some((revision, favourite)) = peek_map_metadata(path) {
                self.map_file_revision = revision;
                self.map_file_favourite = favourite;
            }
        }
        if !matches!(outcome, MapLoadOutcome::Loaded) {
            // `WorldMap.Load`'s catch arm (`WorldMap.cs:218-231`): a CORRUPT
            // file (read OK, but truncated/foreign/bad decode) appends to
            // `client-crashlog.txt`, is copied to `<path>.bad` and the map is
            // cleared. The absent-file arm (`TryGetMapPath` false, `:185-189`)
            // returns BEFORE the try — no `.bad` copy, no clear. A release the
            // C# ignores (`UnsupportedVersion`, `:197`) also skips all side
            // effects; `Rejected` is the only catch-equivalent outcome.
            if matches!(outcome, MapLoadOutcome::Rejected) && path.exists() {
                // `WorldMap.cs:220-225`: append `DateTime.Now`, the error and
                // a blank line to `client-crashlog.txt` (c6403).
                let msg = format!(
                    "WorldMap.Load: corrupt or foreign map file {}",
                    path.display()
                );
                let entry = crate::crash_log_entry(crate::crash_log_now_unix_secs(), &msg);
                let _ = crate::append_crash_log(
                    std::path::Path::new("client-crashlog.txt"),
                    &entry,
                );
                let bad = path.with_extension("map.bad");
                let _ = std::fs::copy(path, &bad); // `:228` (overwrite: true)
                self.clear(); // `:230` — `this.Clear()`
            }
            return false;
        }
        // `WorldMap.Load`'s edge clear (`WorldMap.cs:211`): the 40-tile
        // world border bands come back unrevealed. C# `ClearEdges` indexes the
        // literal 0..40 / MaxHeight-40..MaxHeight bands, so a world smaller
        // than the border throws `IndexOutOfRangeException` inside the
        // `WorldMap.Load` try (`:192-231`); the catch arm logs, copies the
        // map to `<path>.bad` (`:228`, `overwrite: true`) and calls `Clear()`
        // (`:230`), leaving the `clearMap/loadMap` flags unset.
        if crate::map::clear_edges(&mut self.tiles, world.width, world.height).is_err() {
            let msg = format!(
                "WorldMap.Load: ClearEdges out of range for {}x{} map {}",
                world.width,
                world.height,
                path.display()
            );
            let entry = crate::crash_log_entry(crate::crash_log_now_unix_secs(), &msg);
            let _ = crate::append_crash_log(
                std::path::Path::new("client-crashlog.txt"),
                &entry,
            );
            if path.exists() {
                let bad = path.with_extension("map.bad");
                let _ = std::fs::copy(path, &bad); // `:228` (overwrite: true)
            }
            self.clear(); // `:230` — `this.Clear()`
            return false;
        }
        // Drop any pending single-tile writes; the full upload replaces them.
        self.dirty.clear();
        self.needs_full_upload = true;
        // `WorldMap.cs:211-214`: `clearMap = true; loadMap = true;
        // loadMapLock = true; refreshMap = false`. The staged-upload gate
        // (`Main.cs:63567`'s `!Main.loadMap`) holds the reveal sweep until
        // the bulk upload completes (`MapRenderer.cs:199` clears it).
        self.clear_map = true; // `:211`
        self.load_map = true; // `:212`
        self.load_map_lock = true; // `:213`
        self.refresh_map = false; // `:214`
        true
    }

    /// `WorldMap.Save` -> `MapHelper.SaveMap` -> `InternalSaveMap`
    /// (`MapHelper.cs:3031-3079`): writes the `.map` sidecar with
    /// `Main.MapFileMetadata.IncrementAndWrite` — the in-memory
    /// `(map_file_revision, map_file_favourite)` pair, incremented into the
    /// header with NO read of the existing file (A07-0182). The in-memory
    /// revision only advances when the write succeeds.
    pub fn save_map(&mut self, world: &World, path: &std::path::Path) -> std::io::Result<()> {
        let revision = self.map_file_revision.saturating_add(1);
        write_map_file_with_metadata(world, &self.tiles, path, revision, self.map_file_favourite)?;
        self.map_file_revision = revision;
        Ok(())
    }

    /// `KeyM`: opening also arms the recentre (`Main.resetMapFull = true`) and
    /// resets the scale (`Main.mapFullscreenScale = 2.5`, `Main.cs:42187-42190`).
    /// `TryOpeningFullscreenMap` (`Player.cs:29346-29361`) also clears
    /// `Main.MapPylonTile` — the pylon network lines reset on every open.
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
        if open {
            self.reset_pos = true;
            self.scale = MAP_FULLSCREEN_SCALE_DEFAULT;
            self.pylon_tile = (-1, -1);
        }
    }

    /// `Main.cs:56923-56931`: the `resetMapFull` consume — clear the pan
    /// target FIRST (`:56925` `PanTargetMapFullscreen = false`, the gap
    /// f29's arm lacked — W4-f46 shared-gap close), then override the
    /// clamp with the unclamped view centre
    /// `(screenPosition + screenSize/2)/16f` and disarm the flag (`:56926`).
    pub fn recentre(&mut self, center_tile: [f32; 2]) {
        self.pan_target = None; // `:56925`
        self.pos = center_tile; // `:56927-56930`
        self.reset_pos = false; // `:56926`
    }

    /// Per-frame prep: clamp `scale`/`pos`, recentre on the view centre if armed,
    /// then upload the tiles in `take_dirty()` into the map texture.
    ///
    /// `center_tile` is the **view-centre** tile (`[camera.x / TILE_PX,
    /// camera.y / TILE_PX]`, i.e. `(screenPosition + screenSize/2)/16`); it is only
    /// read when a recentre is armed. `map_enabled` is `Main.mapEnabled` — the
    /// `DrawToMap` gate (`MapRenderer.cs:130-133`) the staged `.map` upload's
    /// consume rides (`Main.cs:63431-63435`).
    pub fn prepare(
        &mut self,
        r: &mut SpriteRenderer,
        gpu: &tr_render::Gpu,
        world: &World,
        screen: Vec2,
        center_tile: [f32; 2],
        map_enabled: bool,
    ) {
        // `Main.cs:56868-56892`: the offscreen-pylon pan runs BEFORE the
        // scale/position clamps. A held left press cancels it; otherwise the
        // position lerps toward the target at 0.15 (or `1/dist` when that
        // would overshoot), snapping when within 1 tile. The step itself is
        // the pure `pan_target_step` (W4-f29 fix F6, research/140 §3), on the
        // union's Option representation (`Some(end)` = flag armed +
        // destination — research/84 §10.3 step 2).
        if let Some(end) = self.pan_target {
            let (pos, done) = pan_target_step(self.pos, end, self.pan_cancel_press);
            self.pos = pos;
            if done {
                self.pan_target = None;
            }
        }
        // `Main.cs:56894-56902`.
        self.scale = map_scale_clamp(screen.x, world.width, self.scale);
        // `Main.cs:56905-56920`.
        self.pos = map_clamp_pos(self.pos, world);
        // `Main.cs:56923-56931`: `resetMapFull` overrides the clamp with the unclamped
        // view centre `(screenPosition + screenSize/2)/16f` — and clears the pan
        // target first (`:56925`, the `recentre` seam; the f29 tip's inline
        // pan-clear + pos/reset writes dedupe into `recentre`, research/84
        // §10.3 step 2).
        if self.reset_pos {
            self.recentre(center_tile);
        }

        // `MapRenderer.CheckMapTargets` (`MapRenderer.cs:357-378`).
        if !self.uploaded {
            r.ensure_map_texture(gpu, world.width as u32, world.height as u32);
            self.uploaded = true;
        }
        // `MapRenderer.DrawToMap`'s clear arm + full upload (`MapRenderer.cs:
        // 161-173`, `DrawChangesToMap`) and its `MapRenderer.cs:197-200` tail.
        self.upload_staged_map(r, gpu, world, map_enabled);
        // `MapRenderer.DrawChangesToMap` (`MapRenderer.cs:262-297`): coalesce
        // adjacent same-colour changed tiles into vertical/horizontal runs and
        // upload each run with ONE `write_texture` (A07-0181) instead of one
        // copy per texel.
        let dirty = self.take_dirty();
        if dirty.is_empty() {
            return;
        }
        let runs = coalesce_dirty_runs(world, &self.tiles, &dirty);
        let mut pixels: Vec<[u8; 4]> = Vec::new();
        for run in runs {
            pixels.clear();
            pixels.resize((run.w * run.h) as usize, run.rgba);
            r.write_map_region(gpu, run.x as u32, run.y as u32, run.w, run.h, &pixels);
        }
    }

    /// `MapRenderer.DrawToMap`'s clear arm (`MapRenderer.cs:161-173`), full
    /// upload (`DrawChangesToMap`) and tail (`MapRenderer.cs:197-200`), gated
    /// on `Main.mapEnabled` (`MapRenderer.cs:130-133`): `clearMap` wipes every
    /// target and clears itself (`:172`); the port's one texture takes the
    /// wipe as a full re-upload (revealed tiles rewrite their identical
    /// colour, unrevealed write transparent — pixel-identical to
    /// clear-then-redraw-changed). A loaded `.map` (`needs_full_upload`)
    /// bulk-uploads every revealed tile, then the tail clears
    /// `loadMap`/`loadMapLock`/`loadMapLastX` and sets `mapReady` (the
    /// `loadMap` head's `refreshMap = false` lives in `WorldMap::load` and
    /// `map_reveal_draw`, never here). With
    /// `map_enabled == false` the clear is skipped and `loadMap` stays armed.
    /// Shared by [`Self::prepare`] and the reveal driver's `if (loadMap)
    /// DrawToMap(default)` head (`c1874`).
    pub fn upload_staged_map(
        &mut self,
        r: &mut SpriteRenderer,
        gpu: &tr_render::Gpu,
        world: &World,
        map_enabled: bool,
    ) {
        if self.clear_map && map_enabled {
            self.clear_map = false; // `:172`
            self.needs_full_upload = true;
        }
        if self.needs_full_upload {
            self.needs_full_upload = false;
            let (w, h) = (world.width as u32, world.height as u32);
            let mut rgba = vec![[0u8; 4]; (w * h) as usize];
            for y in 0..world.height {
                for x in 0..world.width {
                    let t = self.tiles[world.index(x, y)];
                    if t.ty != 0 {
                        let [cr, cg, cb] = get_map_tile_color(t, x, y);
                        rgba[(y as u32 * w + x as u32) as usize] = [cr, cg, cb, 255];
                    }
                }
            }
            r.write_map_region(gpu, 0, 0, w, h, &rgba);
            // `Main.cs:63431-63435`: the `loadMap` head —
            // `if (loadMap) { refreshMap = false; DrawToMap(default); }` —
            // whose tail (`MapRenderer.cs:197-200`) clears
            // `loadMap`/`loadMapLock` once the staged upload draws. The port's
            // bulk write IS that draw, so the gate lifts here. `refresh_map`
            // is NOT cleared here: the C# clears it only in the `loadMap` head
            // (`:63433`, the reveal driver's `if (m.load_map)` arm and
            // `WorldMap::load` `:215`) and in the `updateMap` consume together
            // with `ClearMapDraw` (`:63592-63595`) — clearing it on every
            // full upload swallowed `/map`'s refresh before that consume
            // (`c6406`-`c6408`).
            if map_enabled {
                self.draw_to_map_queues();
            }
        }
    }

    /// `Main.DrawMap` style-2 branch (`Main.cs:55548-55578` + the shared
    /// `MapRenderer.DrawMap` blit `:55609`): the screen-centred overlay tile
    /// pass. The clamps ran on the draw half ([`Self::clamp_overlay_axes`],
    /// called beside `prepare`);
    /// `b = (byte)(255f * mapOverlayAlpha)` (`:55568`) tints the tile pass
    /// (`MapRenderer.cs:438` `Color(b,b,b,b)`). Returns the icon block's
    /// context (`Main.cs:55625`): the map offset `num - 10*num5` and the
    /// truncated byte alpha `b/255` the `:55615-55694` icon draws consume.
    pub fn draw_overlay(
        &self,
        r: &mut SpriteRenderer,
        world: &World,
        screen: Vec2,
        center_tile: [f32; 2],
        ui_scale: f32,
    ) -> ([f32; 2], f32, f32) {
        // The style-2 overlay is a physical (`Matrix.Identity` + `SetZoom_World`)
        // pass in C# (`Main.cs:55318-55321`, `:62228-62235`), but this branch
        // now draws inside the scaled logical `map` batch. `screen` is the
        // PHYSICAL screen: build the C# physical quad, then divide the
        // finished quad by `Main.UIScale` so the batch's `*S` reproduces it
        // exactly. (Dividing `screen` before `map_origin`'s integer
        // `screenWidth / 2` truncation would drift the origin up to `S/2` px.)
        let inv = 1.0 / ui_scale.max(1e-6);
        let q = map_overlay_quad_scaled(center_tile, self.overlay_scale, screen, ui_scale, world);
        let scale = self.overlay_scale * inv;
        // `:55568`: the `(byte)` cast truncates — the port's `as u32`
        // matches (post-clamp `0.01..1` keeps the product inside `2..255`).
        let b = (255.0 * self.overlay_alpha) as u32;
        let a = b as f32 / 255.0;
        r.push_map_sprite(
            [q.dest[0], q.dest[1]],
            [q.dest[2], q.dest[3]],
            q.uv,
            [a; 4],
        );
        // `:55625`: `new Vector2(num - 10f * num5, num2 - 10f * num5)` with
        // `mapPosition = Vector2.Zero`. `num` carries the `+num6*num5`
        // 10-tile inset (`:55577`, inside `map_origin`), so the icon offset
        // is the inset-free map origin: subtract the inset ONCE, in the same
        // physical-then-divide space as the quad.
        let origin = map_origin(center_tile, self.overlay_scale, screen);
        (
            [
                (origin[0] - 10.0 * self.overlay_scale) * inv,
                (origin[1] - 10.0 * self.overlay_scale) * inv,
            ],
            scale,
            a,
        )
    }

    /// `Main.cs:57031-57046`: `DrawMap`'s minimap-axis clamps with write-back
    /// (`if (mapMinimapScale < 0.2) = 0.2; if (> 3) = 3;` and the 0.01..1
    /// alpha pair). Only the draw path calls this (behind `mapEnabled &&
    /// mapReady`); the tick keys leave the statics raw like `Player.cs:25089-
    /// 25107`.
    pub fn clamp_minimap_axis(&mut self) {
        self.minimap_scale = crate::ui::minimap::clamp_minimap_scale(self.minimap_scale);
        self.minimap_alpha = map_alpha_clamp(self.minimap_alpha);
    }

    /// `Main.DrawMap` minimap branch (`Main.cs:55503-55546`): the minimap is centred
    /// on the **view centre** (`Main.cs:55537-55538`), so the caller passes that
    /// tile, and `MapRenderer.DrawMap` (`MapRenderer.cs:380`) draws the one tile
    /// quad from `map_minimap_quad`'s `MapScale`-scaled destination. `map_scale` is
    /// `Main.MapScale` (`Main.cs:2673`, clamped `0.5..1` at `:4751`) — the zoom
    /// axis `self.minimap_scale` is a separate multiplier (`Main.cs:57031-57038`).
    pub fn draw_minimap(
        &self,
        r: &mut SpriteRenderer,
        world: &World,
        screen: Vec2,
        center_tile: [f32; 2],
        map_scale: f32,
    ) {
        // `Main.cs:57031-57038`: `DrawMap` clamps `Main.mapMinimapScale` to
        // `0.2..3` AND writes the clamped value back into the field every
        // drawn frame (`WorldMap::clamp_minimap_axis`, called by the minimap
        // draw path before this); this local clamp keeps the draw bounded on
        // its own.
        let scale = crate::ui::minimap::clamp_minimap_scale(self.minimap_scale);
        let q = map_minimap_quad(center_tile, scale, map_scale, screen, world);
        // `b = (byte)(255f * Main.mapMinimapAlpha)` (`Main.cs:57048`) →
        // `MapRenderer.DrawMap(..., b)` tints the tile pass
        // `new Color(alpha, alpha, alpha, alpha)` (`MapRenderer.cs:438`).
        let a = (255.0 * self.minimap_alpha) as u8 as f32 / 255.0;
        r.push_map_sprite(
            [q.dest[0], q.dest[1]],
            [q.dest[2], q.dest[3]],
            q.uv,
            [a, a, a, a],
        );
    }

    /// `Main.DrawMap` fullscreen branch (`Main.cs:55425-55609`): the `Images/Map`
    /// frame behind the tiles (Task 7 inserts the `MapBG` backdrop before the frame).
    pub fn draw_full(
        &self,
        r: &mut SpriteRenderer,
        _lookups: &assets::Lookups,
        world: &World,
        screen: Vec2,
    ) -> ([f32; 2], f32) {
        // The callers need the overlay context's offset/scale
        // (`Main.cs:55996`'s `MapIcons.Draw` arguments) — return the pair.
        // `Main.cs:55431-55485`: the wooden scroll frame (928x248).
        if let Some(uv) = r.uv("Map", 0.0, 0.0, 928.0, 248.0) {
            let rect = map_frame_rect(self.pos, self.scale, screen, world);
            // `Main.cs:55484`: `new Rectangle((int)num27, (int)num28,
            // (int)num29, (int)num30)` — XNA truncates every component toward
            // zero; the sprite pos/size reach the GPU vertices raw, so the
            // truncation has to happen here.
            r.push_map_back_sprite(
                [rect[0] as i32 as f32, rect[1] as i32 as f32],
                [rect[2] as i32 as f32, rect[3] as i32 as f32],
                uv,
                [1.0; 4],
            );
        }
        // `Main.DrawMap`'s `MapRenderer.DrawMap` call (`Main.cs:55609`).
        let q = map_full_quad(self.pos, self.scale, screen, world);
        r.push_map_sprite(
            [q.dest[0], q.dest[1]],
            [q.dest[2], q.dest[3]],
            q.uv,
            [1.0; 4],
        );
        // `Main.cs:55996`: the overlay offset is the map's top-left px minus
        // the 10-px frame inset. The second value is the MAP scale
        // (`Main.mapFullscreenScale`). It is NOT the `MapIcons.Draw`
        // draw-scale: that is `num77 = Main.UIScale` (`Main.cs:55920-55921`),
        // which the caller must pass (`app/frame/draw.rs`).
        (
            [q.dest[0] - 10.0 * self.scale, q.dest[1] - 10.0 * self.scale],
            self.scale,
        )
    }
}

/// c6390: write the four map-axis values back into the process-lifetime store
/// (`Main.cs:911-920`) when the map is dropped/replaced on a world load/swap,
/// so the next `WorldMap::new` keeps the user's zoom/alpha.
impl Drop for WorldMap {
    fn drop(&mut self) {
        store_map_axis_statics([
            self.minimap_scale,
            self.minimap_alpha,
            self.overlay_scale,
            self.overlay_alpha,
        ]);
    }
}

/// One coalesced map-texture upload rect (A07-0181 /
/// `MapRenderer.DrawChangesToMap`, `MapRenderer.cs:262-297`): a vertical
/// (`w == 1`) or horizontal (`h == 1`) run of adjacent dirty tiles sharing one
/// colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MapRun {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    rgba: [u8; 4],
}

/// `GetMapTileXnaColor`'s texel (c6397: opacity is `colorLookup[Type].A`, i.e.
/// transparent iff `ty == 0`, not `light > 0`; RGB already scales by light).
fn map_tile_rgba(t: MapTile, x: i32, y: i32) -> [u8; 4] {
    if t.ty != 0 {
        let [r, g, b] = get_map_tile_color(t, x, y);
        [r, g, b, 255]
    } else {
        [0, 0, 0, 0]
    }
}

/// A07-0181 / `MapRenderer.DrawChangesToMap` (`MapRenderer.cs:262-297`):
/// coalesce dirty tiles into same-colour runs, the vertical arm first
/// (`:267-280`) and the horizontal arm only when no vertical run formed
/// (`:281-296`). The port's dirty list can hold duplicates and any order, so
/// dedupe + sort first; write order cannot change the result because every
/// run uses the tile's current colour.
fn coalesce_dirty_runs(world: &World, tiles: &[MapTile], dirty: &[(i32, i32)]) -> Vec<MapRun> {
    if dirty.is_empty() {
        return Vec::new();
    }
    let mut coords: Vec<(i32, i32)> = dirty
        .iter()
        .copied()
        .filter(|&(x, y)| world.in_bounds(x, y))
        .collect();
    coords.sort_unstable();
    coords.dedup();
    let mut pending: std::collections::HashSet<(i32, i32)> = coords.iter().copied().collect();
    let mut runs = Vec::new();
    for &(x, y) in &coords {
        if !pending.remove(&(x, y)) {
            continue;
        }
        let rgba = map_tile_rgba(tiles[world.index(x, y)], x, y);
        let same = |pending: &std::collections::HashSet<(i32, i32)>, nx: i32, ny: i32| {
            world.in_bounds(nx, ny)
                && pending.contains(&(nx, ny))
                && map_tile_rgba(tiles[world.index(nx, ny)], nx, ny) == rgba
        };
        let mut h = 1u32;
        loop {
            let ny = y + h as i32;
            if !world.in_bounds(x, ny) || !same(&pending, x, ny) {
                break;
            }
            pending.remove(&(x, ny));
            h += 1;
        }
        if h > 1 {
            runs.push(MapRun { x, y, w: 1, h, rgba });
            continue;
        }
        let mut w = 1u32;
        loop {
            let nx = x + w as i32;
            if !world.in_bounds(nx, y) || !same(&pending, nx, y) {
                break;
            }
            pending.remove(&(nx, y));
            w += 1;
        }
        runs.push(MapRun { x, y, w, h: 1, rgba });
    }
    runs
}

// ---------------------------------------------------------------------------
// `.map` persistence (`MapHelper.InternalSaveMap` / `LoadMapVersion2`). The
// byte layout lives in `tr-core`; this crate owns the raw-deflate wrapping and
// the file IO, since `flate2` is a `tr-app`-only dependency.
// ---------------------------------------------------------------------------

// `WorldMap.cs:196-197`: the C# reader accepts any `.map` release
// `num <= 329` (`if (num <= 329)`, read as a signed `int` at `:194`).
// `Map/MapHelper.cs:3078` writes 329 in 1.4.6.2 and
// [`tr_core::map::MAP_FORMAT_VERSION`] is that same 329 — the app-side loader
// gate is the writer constant itself (no duplicate bound).

/// Reads only the 24-byte `FileMetadata` header of an existing `.map`
/// (`A07-0182`): `MapHelper.cs:3079` writes `old + 1`, but the C# keeps
/// `Main.MapFileMetadata` in memory and never re-reads the file. The live
/// save path is [`WorldMap::save_map`] (pure in-memory); this header peek
/// keeps the stateless [`save_map_file`] helper's contract without pulling a
/// tens-of-MB file into memory. `None` for an absent/short/foreign header;
/// `(0, false)` for a pre-135 release (`FileMetadata.FromCurrentSettings`).
fn peek_map_metadata(path: &std::path::Path) -> Option<(u32, bool)> {
    use std::io::Read;
    let mut head = Vec::with_capacity(24);
    std::fs::File::open(path).ok()?.take(24).read_to_end(&mut head).ok()?;
    tr_core::map::read_map_metadata(&head)
}

/// Writes header + option tables + deflated body (`MapHelper.InternalSaveMap`)
/// with an explicit `FileMetadata` revision/favourite pair (`FileMetadata.cs:
/// 22-33`). Shared by [`WorldMap::save_map`] (in-memory metadata, no file
/// read) and [`save_map_file`].
///
/// A map loaded from one of the legacy shapes (Version1/compressed/raw
/// Version2) is rewritten here with the current `tr-core` writer header, so
/// the next save upgrades it in place (the C# never rewrites on load itself —
/// it marks `loadMap` and the normal world save does the same upgrade).
///
/// `MapHelper.SaveMap`'s `!Main.mapEnabled` gate (`Map/MapHelper.cs:3033`) is
/// enforced by the live caller (`saveglue::save_map`, its
/// `!self.settings.map_enabled` gate); moving it behind this seam would need a
/// new `map_enabled` parameter (a public signature change).
fn write_map_file_with_metadata(
    world: &World,
    map: &[MapTile],
    path: &std::path::Path,
    revision: u32,
    favourite: bool,
) -> std::io::Result<()> {
    use std::io::Write;
    // K5-7: the per-player map folder (`<Players>/<plr-stem>/`) may not exist
    // yet — `WorldMap.TryGetMapPath` builds the path under a folder the C#
    // character save already created. `create_dir_all` is idempotent.
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let header = tr_core::map::write_map_header_with_metadata(world, revision, favourite);
    let tables = tr_core::map::write_option_tables();
    let body = tr_core::map::encode_tiles(map, world.width as usize, world.height as usize);
    // The C# `DeflateStream` is raw deflate (no zlib/gzip wrapper); its
    // `CompressionMode.Compress` ctor default is `CompressionLevel.Optimal`
    // (zlib level 6) (`Map/MapHelper.cs:3073`).
    let mut encoder = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(6));
    encoder.write_all(&body)?;
    let deflated = encoder.finish()?;

    let mut out = Vec::with_capacity(header.len() + tables.len() + deflated.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(&tables);
    out.extend_from_slice(&deflated);
    // A09-0158 / `MapHelper.cs:3348` -> `FileUtilities.WriteAllBytes` ->
    // `RemoveReadOnlyAttribute` (`FileUtilities.cs:145`): clear the target's
    // ReadOnly bit before overwriting it.
    tr_core::save::remove_read_only(path);
    std::fs::write(path, out)
}

/// Writes header + option tables + deflated body (`MapHelper.InternalSaveMap`).
///
/// Stateless helper for direct callers (the live map save goes through
/// [`WorldMap::save_map`], which owns the in-memory metadata like
/// `Main.MapFileMetadata`, A07-0182). It keeps the D4-3 external contract:
/// read the existing file's revision (only the 24-byte header, `0` when
/// absent/pre-135) and write `old + 1`; the favourite bit rides along
/// (`FileMetadata.cs:22-33`).
pub fn save_map_file(
    world: &World,
    map: &[MapTile],
    path: &std::path::Path,
) -> std::io::Result<()> {
    // D4-3 — `MapHelper.cs:3079` `Main.MapFileMetadata.IncrementAndWrite`.
    let (revision, favourite) = peek_map_metadata(path).unwrap_or((0, false));
    write_map_file_with_metadata(world, map, path, revision.saturating_add(1), favourite)
}

/// The tri-state behind [`load_map_file`]. [`WorldMap::load`] must distinguish
/// a corrupt/foreign file (C#'s catch arm → `<path>.bad` + `Clear`) from a
/// release word the C# silently ignores (`WorldMap.cs:196-197` loads only
/// `num <= 329`; anything newer does nothing at all).
#[derive(Clone, Copy)]
enum MapLoadOutcome {
    Loaded,
    Rejected,
    UnsupportedVersion,
}

/// Loads a `.map` sidecar into `map`.
///
/// `Err` when the file cannot be read (absent or IO failure — `c6401`/`c6402`:
/// C#'s `ReadAllBytes` runs before the `try`), `Ok(false)` when the bytes were
/// read but the file is truncated, has a release word C# ignores, or its world
/// id/size do not match `world` (`MapHelper.cs:3395`/`:3627`/`:3800`).
pub fn load_map_file(
    world: &World,
    map: &mut [MapTile],
    path: &std::path::Path,
) -> std::io::Result<bool> {
    Ok(matches!(
        load_map_file_outcome(world, map, path)?,
        MapLoadOutcome::Loaded
    ))
}

fn load_map_file_outcome(
    world: &World,
    map: &mut [MapTile],
    path: &std::path::Path,
) -> std::io::Result<MapLoadOutcome> {
    use std::io::Read;
    // `WorldMap.cs:190`: `FileUtilities.ReadAllBytes` runs BEFORE the `try`
    // (`:192`), so an IO read failure is NOT a corrupt file (c6401/c6402): it
    // propagates as `Err` and `WorldMap::load` returns `false` without the
    // catch arm's `.bad` copy and `Clear`.
    let bytes = std::fs::read(path)?;
    // `WorldMap.cs:193-208`: mask the compressed bit, accept `release <= 329`,
    // `<= 91` -> LoadMapVersion1, compressed -> LoadMapVersionCompressed,
    // otherwise LoadMapVersion2. `release < 93` Version2 bodies are raw.
    let Some(first) = bytes.get(0..4) else {
        return Ok(MapLoadOutcome::Rejected);
    };
    // `WorldMap.cs:194-197`: the C# reads a SIGNED `int` (`ReadInt32`), masks
    // the compressed bit (`num &= -32769`) and gates on `num <= 329`. A version
    // word with bit 31 set is negative, so it passes the gate and reaches a
    // loader (a garbage body throws -> `.bad` + `Clear`); only a POSITIVE
    // release above 329 is the silent-ignore `UnsupportedVersion` arm. A
    // release 0 is `num <= 91` and falls into `LoadMapVersion1` (`:203`), it is
    // not "corrupt".
    let num = i32::from_le_bytes(first.try_into().unwrap());
    let compressed = (num & tr_core::map::MAP_VERSION_COMPRESSED_FLAG as i32) != 0;
    let release = num & !(tr_core::map::MAP_VERSION_COMPRESSED_FLAG as i32);
    if release > tr_core::map::MAP_FORMAT_VERSION as i32 {
        return Ok(MapLoadOutcome::UnsupportedVersion);
    }

    if compressed {
        let Some(prefix) = tr_core::map::read_map_prefix(&bytes)? else {
            return Ok(MapLoadOutcome::Rejected);
        };
        if !same_world(world, &prefix.header) {
            return Ok(MapLoadOutcome::Rejected);
        }
        let Some(body) = bytes.get(prefix.body_offset..) else {
            return Ok(MapLoadOutcome::Rejected);
        };
        // A07-0183 — `LoadMapVersionCompressed` (`MapHelper.cs:3406`,
        // `:3561-3618`): inflate and decode ONE 64×64 chunk at a time into
        // the ONE reusable 16 KB buffer instead of holding every inflated
        // chunk at once (`Vec<Vec<u8>>`, ~82 MB on a large world).
        let mut pos = 0usize;
        let tiles = match tr_core::map::decode_tiles_compressed_streaming(
            |_l, out| inflate_next_chunk(body, &mut pos, out),
            &prefix.header,
            &prefix.tile_options,
            &prefix.wall_options,
            world.width as usize,
            world.height as usize,
        ) {
            Ok(tiles) => tiles,
            // `Map/MapHelper.cs:3588`: `ptr2[n].Type = array7[ptr2[n].Type]` is
            // unguarded, so an out-of-table `Type` throws
            // `IndexOutOfRangeException` and `WorldMap.Load` takes the
            // `.bad` + `Clear` catch arm (`WorldMap.cs:218-231`). tr-core's
            // remap decode returns `Err` there; a truncated chunk stream is
            // also `Err`; both map to `Rejected` (AUDIT 3 c0731).
            Err(_) => return Ok(MapLoadOutcome::Rejected),
        };
        return Ok(outcome_of(finish_load(map, &tiles)?));
    }

    if release <= 91 {
        // `LoadMapVersion1` (`Map/MapHelper.cs:3621-3630`): no metadata/option
        // tables; the body reads its own name/id/size and rejects a mismatch
        // (`:3627`). The release is passed as its raw bits; `decode_tiles_v1`
        // compares it signed like the C# (`:3640`, `:3643`).
        let tiles = match tr_core::map::decode_tiles_v1(
            &bytes[4..],
            release as u32,
            &world.name,
            world.world_id,
            world.width,
            world.height,
            world.world_surface,
            world.rock_layer,
        ) {
            Ok(Some(tiles)) => tiles,
            _ => return Ok(MapLoadOutcome::Rejected),
        };
        return Ok(outcome_of(finish_load(map, &tiles)?));
    }

    let Some(prefix) = tr_core::map::read_map_prefix(&bytes)? else {
        return Ok(MapLoadOutcome::Rejected);
    };
    if !same_world(world, &prefix.header) {
        return Ok(MapLoadOutcome::Rejected);
    }
    let Some(raw_body) = bytes.get(prefix.body_offset..) else {
        return Ok(MapLoadOutcome::Rejected);
    };
    // `MapHelper.cs:3966`: release < 93 is the uncompressed body.
    let body = if release < 93 {
        raw_body.to_vec()
    } else {
        // `MapHelper.cs:3966,3973`: the C# `DeflateStream` is consumed row by
        // row, so vanilla never inflates past the tiles it is decoding. A
        // whole `read_to_end` would let a deflate bomb in a `.map` allocate
        // without bound, so stop at a generous upper bound of the row
        // encoding; `decode_tiles` then reports its own EOF error on a short
        // body and a body that fills the bound is rejected outright.
        let max_body = (world.width as usize)
            .saturating_mul(world.height as usize)
            .saturating_mul(MAX_MAP_BODY_BYTES_PER_TILE)
            .saturating_add(64);
        let mut decoder = flate2::read::DeflateDecoder::new(raw_body).take(max_body as u64);
        let mut body = Vec::new();
        if decoder.read_to_end(&mut body).is_err() {
            return Ok(MapLoadOutcome::Rejected);
        }
        if body.len() >= max_body {
            // No legal body reaches the cap: a bomb or a foreign stream.
            return Ok(MapLoadOutcome::Rejected);
        }
        body
    };
    let tiles = match tr_core::map::decode_tiles(
        &body,
        &prefix.header,
        &prefix.tile_options,
        &prefix.wall_options,
        world.width as usize,
        world.height as usize,
        world.world_surface,
        world.rock_layer,
    ) {
        Ok(tiles) => tiles,
        Err(_) => return Ok(MapLoadOutcome::Rejected),
    };
    Ok(outcome_of(finish_load(map, &tiles)?))
}

/// Folds [`finish_load`]'s bool into the tri-state.
fn outcome_of(loaded: bool) -> MapLoadOutcome {
    if loaded {
        MapLoadOutcome::Loaded
    } else {
        MapLoadOutcome::Rejected
    }
}

/// `MapHelper.cs:3395/3627/3800` compares `Main.worldID` (`ActiveWorldFileData.WorldId`),
/// not the worldgen seed (D4-1), plus the size pair.
fn same_world(world: &World, header: &tr_core::map::MapHeader) -> bool {
    header.world_id == world.world_id
        && header.width == world.width
        && header.height == world.height
}

fn finish_load(map: &mut [MapTile], tiles: &[MapTile]) -> std::io::Result<bool> {
    if map.len() != tiles.len() {
        return Ok(false);
    }
    map.copy_from_slice(tiles);
    Ok(true)
}

/// Upper bound on the inflated V2 body, in bytes per tile: `decode_tiles`
/// consumes at most 8 bytes for one tile (the `b3` header, an optional `b4`,
/// an optional legacy byte, a 16-bit type, a light byte and a 16-bit run), so a
/// body past `width*height*8` cannot be produced by the row encoding.
const MAX_MAP_BODY_BYTES_PER_TILE: usize = 8;

/// `Map/MapHelper.cs:3380-3619` (`LoadMapVersionCompressed`): the body is one
/// row-major `i32` chunk size per 64×64 chunk, each positive size followed by
/// a zlib-compressed (`ZlibCodec`) 64×64 `MapTile` array; size 0 is an
/// all-default chunk (`:3608-3617`). `DecompressChunk` (`:3358-3378`) inflates
/// into the fixed `sizeof(MapTile) * 64 * 64` buffer (`:3406`) and keeps the
/// output only on `Z_OK`/`Z_STREAM_END` with `TotalBytesOut > 0` (`:3370`);
/// otherwise the WHOLE chunk is zero-filled (`:3374-3377`). The chunk loop
/// keeps loading the remaining chunks (`:3561-3618`), so ONE corrupt chunk
/// must not reject the whole map — only a structurally truncated chunk stream
/// (the bounds checks below) is a load failure.
///
/// A07-0183: inflates ONE chunk into the caller's reusable `out` buffer
/// (`out.len() == sizeof(MapTile) * 64 * 64`); returns the valid byte count
/// (`out.len()` on success, tail zero-filled) or `0` when the chunk is size 0
/// or the inflate failed (all-default chunk).
fn inflate_next_chunk(
    body: &[u8],
    pos: &mut usize,
    out: &mut [u8],
) -> std::io::Result<usize> {
    let chunk_bytes = out.len(); // `sizeof(MapTile) * 64 * 64` (`Map/MapHelper.cs:3406`)
    let Some(size_bytes) = body.get(*pos..*pos + 4) else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "truncated .map chunk size",
        ));
    };
    let size = i32::from_le_bytes(size_bytes.try_into().unwrap());
    *pos += 4;
    if size <= 0 {
        return Ok(0); // `:3608-3617` — size 0 is an all-default chunk
    }
    let size = size as usize;
    let Some(src) = body.get(*pos..(*pos).saturating_add(size)) else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "truncated .map chunk",
        ));
    };
    *pos += size;
    out.fill(0);
    // `DecompressChunk` (`Map/MapHelper.cs:3358-3378`): one
    // `ZlibCodec.Inflate(FlushType.Finish)` into the fixed 16384-byte
    // `dstData` (`AvailableBytesOut = dstData.Length`, `:3368`), output kept
    // only on `Z_OK`/`Z_STREAM_END` with `TotalBytesOut > 0` (`:3370`,
    // `:3372`). A stream that overflows the buffer (`Z_BUF_ERROR`), stops
    // short, or fails its adler/header (`Z_DATA_ERROR`) leaves
    // `resultLength` 0 and the WHOLE 64×64 chunk is zero-filled
    // (`:3374-3377`) — any partial output is discarded. A clean stream
    // that ends early keeps its `TotalBytesOut` bytes and zero-fills the
    // tail (`:3374-3377`).
    let mut decoder = flate2::Decompress::new(true); // zlib wrapper (`ZlibCodec`)
    let ended = matches!(
        decoder.decompress(src, out, flate2::FlushDecompress::Finish),
        Ok(flate2::Status::Ok | flate2::Status::StreamEnd)
    );
    if !ended || decoder.total_out() == 0 {
        out.fill(0); // `:3374-3377` — the whole chunk is default tiles
        return Ok(0);
    }
    Ok(chunk_bytes)
}

/// Test-only batch wrapper around [`inflate_next_chunk`] for the c6421
/// `DecompressChunk` witnesses: zero-filled buffer per failed/empty chunk,
/// same shape the old loader helper returned. The loader itself no longer
/// materializes all chunks (A07-0183).
#[cfg(test)]
fn inflate_compressed_chunks(
    body: &[u8],
    width: usize,
    height: usize,
) -> std::io::Result<Vec<Vec<u8>>> {
    let chunk_bytes = 64 * 64 * 4;
    let total = width.div_ceil(64) * height.div_ceil(64);
    let mut chunks = Vec::with_capacity(total);
    let mut pos = 0usize;
    for _ in 0..total {
        let mut out = vec![0u8; chunk_bytes];
        inflate_next_chunk(body, &mut pos, &mut out)?;
        chunks.push(out);
    }
    Ok(chunks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::map::{color_table, read_map_prefix, MapTile};
    use tr_core::scene::SceneMetrics;

    fn test_world() -> World {
        let mut w = World::new("Terrustaria".into(), 40, 40);
        w.seed = 0x1234_5678_9abc_def0;
        w.world_surface = 10.0;
        w.rock_layer = 18.0;
        w
    }

    fn put(map: &mut [MapTile], width: usize, x: usize, y: usize, tile: MapTile) {
        map[y * width + x] = tile;
    }

    /// The same 40x40 map as the `tr-core` round-trip test.
    fn test_tiles(width: usize, height: usize) -> Vec<MapTile> {
        let t = color_table();
        let mut map = vec![MapTile::default(); width * height];
        for x in 4..=6 {
            put(&mut map, width, x, 0, MapTile::create(t.tile_position + 2, 255, 0));
        }
        for (x, light) in [(7usize, 30u8), (8, 60), (9, 90)] {
            put(&mut map, width, x, 0, MapTile::create(t.tile_position + 3, light, 0));
        }
        put(&mut map, width, 10, 0, MapTile::create(t.tile_position + 4, 100, 7));
        put(&mut map, width, 11, 0, MapTile::create(t.tile_position + 300, 255, 0));
        put(&mut map, width, 12, 0, MapTile::create(t.wall_position, 200, 0));
        put(&mut map, width, 13, 0, MapTile::create(t.liquid_position, 200, 0));
        put(&mut map, width, 14, 0, MapTile::create(t.liquid_position + 3, 200, 0));
        map
    }

    fn unique_dir(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("tr-map-test-{}-{name}", std::process::id()))
    }

    #[test]
    fn map_round_trips_through_a_file() {
        let world = test_world();
        let original = test_tiles(40, 40);
        let dir = unique_dir("roundtrip");
        std::fs::create_dir_all(&dir).unwrap();
        let path_a = dir.join("a.map");
        let path_b = dir.join("b.map");
        save_map_file(&world, &original, &path_a).unwrap();

        let mut loaded = vec![MapTile::default(); original.len()];
        assert!(load_map_file(&world, &mut loaded, &path_a).unwrap());
        assert_eq!(loaded, original);

        // Re-saving the loaded map must be byte-identical (deterministic header +
        // deflate).
        save_map_file(&world, &loaded, &path_b).unwrap();
        assert_eq!(
            std::fs::read(&path_a).unwrap(),
            std::fs::read(&path_b).unwrap()
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn truncated_file_is_rejected() {
        let world = test_world();
        let original = test_tiles(40, 40);
        let dir = unique_dir("truncated");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cut.map");
        save_map_file(&world, &original, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..10]).unwrap();

        let mut loaded = vec![MapTile::default(); original.len()];
        assert!(!load_map_file(&world, &mut loaded, &path).unwrap());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// `WorldMap.cs:194-197` (`if (num <= 329)`): releases 327..=329 are not
    /// the silent-ignore `UnsupportedVersion` arm; 330 is. A short file with
    /// only the release word is `Rejected` (corrupt), never
    /// `UnsupportedVersion` (which skips `.bad`/`Clear`).
    #[test]
    fn releases_through_329_are_not_unsupported_versions() {
        let world = test_world();
        let dir = unique_dir("release329");
        std::fs::create_dir_all(&dir).unwrap();
        let mut map = vec![MapTile::default(); 40 * 40];
        for release in 327u32..=329 {
            let path = dir.join(format!("r{release}.map"));
            std::fs::write(&path, release.to_le_bytes()).unwrap();
            let outcome = load_map_file_outcome(&world, &mut map, &path).unwrap();
            assert!(
                !matches!(outcome, MapLoadOutcome::UnsupportedVersion),
                "release {release} must pass the WorldMap.cs:197 gate"
            );
        }
        let path = dir.join("r330.map");
        std::fs::write(&path, 330u32.to_le_bytes()).unwrap();
        let outcome = load_map_file_outcome(&world, &mut map, &path).unwrap();
        assert!(matches!(outcome, MapLoadOutcome::UnsupportedVersion));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// c6414-c6418: `WorldMap.cs:194-197` reads the version word as a SIGNED
    /// `int` — a word with bit 31 set is negative, so `num <= 329` holds and
    /// it reaches a loader (a corrupt body is `Rejected` -> `.bad` + `Clear`),
    /// never the silent-ignore `UnsupportedVersion` arm.
    #[test]
    fn negative_version_words_are_rejected_not_unsupported() {
        let world = test_world();
        let dir = unique_dir("negativeword");
        std::fs::create_dir_all(&dir).unwrap();
        let mut map = vec![MapTile::default(); 40 * 40];
        for word in [0x8000_0000u32, 0xFFFF_FFFE] {
            let path = dir.join(format!("n{word:x}.map"));
            std::fs::write(&path, word.to_le_bytes()).unwrap();
            let outcome = load_map_file_outcome(&world, &mut map, &path).unwrap();
            assert!(
                matches!(outcome, MapLoadOutcome::Rejected),
                "word {word:#x}: C# num <= 329 routes a negative word to a loader (catch -> .bad + Clear)"
            );
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mismatched_world_is_rejected() {
        let world = test_world();
        let original = test_tiles(40, 40);
        let dir = unique_dir("mismatch");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("other.map");
        save_map_file(&world, &original, &path).unwrap();

        let mut other = World::new("Other".into(), 40, 40);
        // `MapHelper.cs:3800` compares `Main.worldID` (D4-1), not the seed.
        other.world_id = world.world_id ^ 0xff;
        let mut loaded = vec![MapTile::default(); original.len()];
        assert!(!load_map_file(&other, &mut loaded, &path).unwrap());
        std::fs::remove_dir_all(&dir).ok();
    }

    // ---- Task 9: `.map` persistence (`WorldMap::load` + `persist::map_path`) ----

    /// D4-3 — `MapHelper.cs:3079` `MapFileMetadata.IncrementAndWrite`: the
    /// first save writes revision 1, each re-save reads the old one and writes
    /// `old + 1`.
    #[test]
    fn re_saving_increments_the_map_revision() {
        let world = test_world();
        let tiles = test_tiles(40, 40);
        let dir = unique_dir("maprev");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rev.map");
        save_map_file(&world, &tiles, &path).unwrap();
        let first = std::fs::read(&path).unwrap();
        assert_eq!(tr_core::map::read_map_metadata(&first), Some((1, false)));
        save_map_file(&world, &tiles, &path).unwrap();
        let second = std::fs::read(&path).unwrap();
        assert_eq!(tr_core::map::read_map_metadata(&second), Some((2, false)));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A07-0182 — `Main.MapFileMetadata` is in-memory (`MapHelper.cs:3079`,
    /// `FileMetadata.cs:29-33`): the port keeps revision/favourite on
    /// `WorldMap`, latches them in `load` (`MapHelper.cs:3384`/`:3790`) and
    /// increments them on save WITHOUT re-reading the existing `.map`.
    #[test]
    fn a07_0182_world_map_keeps_map_file_metadata_in_memory() {
        let world = test_world();
        let tiles = test_tiles(40, 40);
        let dir = unique_dir("memmeta");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mem.map");

        // `FromCurrentSettings` (`FileMetadata.cs:35-43`).
        let mut m = WorldMap::new(&world);
        assert_eq!((m.map_file_revision, m.map_file_favourite), (0, false));
        m.tiles = tiles;
        m.save_map(&world, &path).unwrap();
        assert_eq!(
            tr_core::map::read_map_metadata(&std::fs::read(&path).unwrap()),
            Some((1, false))
        );
        assert_eq!(m.map_file_revision, 1);

        // Rewrite the on-disk metadata to (40, favourite): an implementation
        // that re-read the file would write 41/true; the in-memory pair writes
        // 2/false.
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[12..16].copy_from_slice(&40u32.to_le_bytes());
        bytes[16..24].copy_from_slice(&1u64.to_le_bytes());
        std::fs::write(&path, &bytes).unwrap();
        m.save_map(&world, &path).unwrap();
        assert_eq!(
            tr_core::map::read_map_metadata(&std::fs::read(&path).unwrap()),
            Some((2, false)),
            "no file re-read: the in-memory revision 1 increments to 2"
        );
        assert_eq!((m.map_file_revision, m.map_file_favourite), (2, false));

        // `WorldMap::load` latches the file's header metadata
        // (`MapHelper.cs:3384`/`:3790`).
        let mut loaded = WorldMap::new(&world);
        assert!(loaded.load(&world, &path));
        assert_eq!(
            (loaded.map_file_revision, loaded.map_file_favourite),
            (2, false)
        );

        // Favourite rides load -> save (`FileMetadata.cs:22-33`).
        bytes = std::fs::read(&path).unwrap();
        bytes[12..16].copy_from_slice(&7u32.to_le_bytes());
        bytes[16..24].copy_from_slice(&1u64.to_le_bytes());
        std::fs::write(&path, &bytes).unwrap();
        let mut fav = WorldMap::new(&world);
        assert!(fav.load(&world, &path));
        assert_eq!((fav.map_file_revision, fav.map_file_favourite), (7, true));
        fav.save_map(&world, &path).unwrap();
        assert_eq!(
            tr_core::map::read_map_metadata(&std::fs::read(&path).unwrap()),
            Some((8, true))
        );
        assert_eq!((fav.map_file_revision, fav.map_file_favourite), (8, true));

        // An absent file resets the metadata to FromCurrentSettings
        // (`WorldMap.cs:185-189`).
        let absent = dir.join("absent.map");
        assert!(!fav.load(&world, &absent));
        assert_eq!((fav.map_file_revision, fav.map_file_favourite), (0, false));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A successful load copies the tiles and arms the whole-texture upload; a
    /// missing file changes nothing.
    #[test]
    fn loading_a_saved_map_arms_the_full_upload() {
        let world = test_world();
        let saved = test_tiles(40, 40);
        let dir = unique_dir("wmload");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("w.map");
        save_map_file(&world, &saved, &path).unwrap();

        let mut wm = WorldMap::new(&world);
        assert!(!wm.needs_full_upload);
        assert!(wm.load(&world, &path));
        // `WorldMap.cs:211`: the load clears the 40-tile edge bands after
        // the file body — the interior compares, the bands are wiped.
        let mut expected = saved.clone();
        crate::map::clear_edges(&mut expected, world.width, world.height).unwrap();
        assert_eq!(wm.tiles, expected);
        assert!(wm.needs_full_upload);

        let mut fresh = WorldMap::new(&world);
        assert!(!fresh.load(&world, std::path::Path::new("does-not-exist.map")));
        assert!(!fresh.needs_full_upload);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// W4-e18 final sweep (written, not run - code-only): `WorldMap.Load`'s
    /// catch arm (`WorldMap.cs:218-231`) — a corrupt-but-present `.map` is
    /// copied to `<path>.bad` (`:228`) and the tiles are cleared (`:230`);
    /// an ABSENT file takes the `TryGetMapPath` early return (`:185-189`)
    /// with neither side effect.
    #[test]
    fn w4_e18_a_corrupt_map_is_copied_to_bad_and_cleared() {
        let world = test_world();
        let dir = unique_dir("badmap");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("w.map");
        // A truncated file: release 0 <= 91 routes to LoadMapVersion1, whose
        // body read (`decode_tiles_v1`) fails on the 2-byte remainder.
        std::fs::write(&path, [0u8; 6]).unwrap();
        let mut wm = WorldMap::new(&world);
        // Seed a revealed tile so the clear is observable.
        wm.tiles[0] = MapTile::create(1, 255, 0);
        assert!(!wm.load(&world, &path));
        assert!(dir.join("w.map.bad").exists(), "the .bad copy (:228)");
        assert_eq!(wm.tiles[0], MapTile::default(), "Clear() (:230)");
        assert!(!wm.needs_full_upload, "the catch arm does not arm the upload");
        // The absent file: no .bad copy, no clear.
        let mut fresh = WorldMap::new(&world);
        fresh.tiles[0] = MapTile::create(1, 255, 0);
        let absent = dir.join("absent.map");
        assert!(!fresh.load(&world, &absent));
        assert!(!dir.join("absent.map.bad").exists(), "no copy for an absent file");
        assert_eq!(fresh.tiles[0], MapTile::create(1, 255, 0), "no clear");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// `MapHelper.DecompressChunk` (`:3369-3377`) swallows a failed inflate:
    /// `resultLength` stays 0 and the whole 64×64 chunk is zero-filled, then
    /// the chunk loop continues (`:3568-3617`). A corrupt compressed chunk
    /// must therefore NOT reject the map (a15-map03-5).
    #[test]
    fn a_corrupt_compressed_chunk_loads_as_a_default_chunk() {
        let world = test_world();
        let original = test_tiles(40, 40);
        let dir = unique_dir("badchunk");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("c.map");
        save_map_file(&world, &original, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let prefix = read_map_prefix(&bytes)
            .unwrap()
            .expect("the saved prefix parses");
        // Flip the compressed flag on, then replace the raw body with ONE
        // garbage chunk: a 40x40 world is a single 64x64 chunk, the size word
        // says 4 bytes and the payload is not a zlib stream.
        let mut compressed = bytes[..prefix.body_offset].to_vec();
        compressed[..4].copy_from_slice(
            &(tr_core::map::MAP_FORMAT_VERSION | tr_core::map::MAP_VERSION_COMPRESSED_FLAG)
                .to_le_bytes(),
        );
        compressed.extend_from_slice(&4i32.to_le_bytes());
        compressed.extend_from_slice(&[0xff, 0xff, 0xff, 0xff]);
        std::fs::write(&path, &compressed).unwrap();

        // Seeded non-default so a rejection (the old `read_to_end(...)?`) is
        // distinguishable from the C# zero-fill.
        let mut loaded = vec![MapTile::create(1, 255, 0); original.len()];
        assert!(
            load_map_file(&world, &mut loaded, &path).unwrap(),
            "one corrupt chunk must not reject the map"
        );
        assert!(
            loaded.iter().all(|t| !tr_core::map::is_revealed(*t)),
            "the failed chunk stays the C# zero fill"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A07-0183 — `LoadMapVersionCompressed` (`MapHelper.cs:3406`,
    /// `:3561-3618`) inflates and decodes ONE 64×64 chunk at a time into a
    /// single reusable 16 KB buffer. A 100x80 world is a 2x2 chunk grid: the
    /// streaming loader must place every chunk in its own corner and still
    /// reject a structurally truncated chunk stream.
    #[test]
    fn a07_0183_compressed_map_streams_chunks_one_buffer_at_a_time() {
        use std::io::Write;
        let mut world = World::new("Terrustaria".into(), 100, 80);
        world.world_id = 77;
        let t = color_table();
        let mut bytes = tr_core::map::write_map_header_with_metadata(&world, 3, false);
        bytes[..4].copy_from_slice(
            &(tr_core::map::MAP_FORMAT_VERSION | tr_core::map::MAP_VERSION_COMPRESSED_FLAG)
                .to_le_bytes(),
        );
        bytes.extend_from_slice(&tr_core::map::write_option_tables());
        let mut seeds: Vec<(usize, usize, u16)> = Vec::new();
        // 2x2 chunks: chunk l holds one revealed tile at its own local cell.
        for l in 0..4usize {
            let (cx, cy) = (l % 2, l / 2);
            let (lx, ly) = (3 + l, 5 + l);
            let ty = t.tile_lookup[2 + l];
            let mut chunk = vec![0u8; 64 * 64 * 4];
            let n = ly * 64 + lx;
            chunk[n * 4..n * 4 + 2].copy_from_slice(&ty.to_le_bytes());
            chunk[n * 4 + 2] = 200;
            let (gx, gy) = (cx * 64 + lx, cy * 64 + ly);
            assert!(gx < 100 && gy < 80);
            seeds.push((gx, gy, ty));
            let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
            enc.write_all(&chunk).unwrap();
            let z = enc.finish().unwrap();
            bytes.extend_from_slice(&(z.len() as i32).to_le_bytes());
            bytes.extend_from_slice(&z);
        }
        let dir = unique_dir("streamchunks");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("s.map");
        std::fs::write(&path, &bytes).unwrap();
        let mut loaded = vec![MapTile::default(); 100 * 80];
        assert!(load_map_file(&world, &mut loaded, &path).unwrap());
        for &(gx, gy, ty) in &seeds {
            let got = loaded[gy * 100 + gx];
            assert_eq!(got.ty, ty, "chunk tile at ({gx},{gy})");
            assert_eq!(got.light, 200);
        }
        assert_eq!(
            loaded.iter().filter(|tile| tile.ty != 0).count(),
            4,
            "one revealed tile per chunk, nothing smeared"
        );

        // A truncated chunk stream (the size word promises 10 bytes, only 2
        // follow) is still `Rejected`, never a partial map.
        let prefix = read_map_prefix(&bytes).unwrap().unwrap();
        let mut cut = bytes[..prefix.body_offset].to_vec();
        cut.extend_from_slice(&10i32.to_le_bytes());
        cut.extend_from_slice(&[1, 2]);
        std::fs::write(&path, &cut).unwrap();
        let mut truncated = vec![MapTile::default(); 100 * 80];
        assert!(!load_map_file(&world, &mut truncated, &path).unwrap());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// c6421-c6423: `DecompressChunk` (`Map/MapHelper.cs:3369-3377`) keeps the
    /// inflate output only on `Z_OK`/`Z_STREAM_END` with `TotalBytesOut > 0` —
    /// a stream that overflows the 16384-byte chunk buffer (`Z_BUF_ERROR`),
    /// is truncated, or fails its adler (`Z_DATA_ERROR`) zero-fills the WHOLE
    /// chunk; only a clean stream that ends early keeps its prefix.
    #[test]
    fn c6421_oversized_truncated_and_clean_compressed_chunks() {
        use std::io::Write;
        let chunk_bytes = 64 * 64 * 4;
        let z = |data: &[u8]| {
            let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
            enc.write_all(data).unwrap();
            enc.finish().unwrap()
        };
        let with_chunk = |z: &[u8]| {
            let mut body = (z.len() as i32).to_le_bytes().to_vec();
            body.extend_from_slice(z);
            body
        };
        let nonzero = vec![0xABu8; chunk_bytes];

        // Overflow: 16384 bytes with more still to come -> Z_BUF_ERROR, the
        // whole chunk is zero-filled (the old `.take(16384)` kept the prefix).
        let mut oversized = nonzero.clone();
        oversized.push(0xCD);
        let chunks = inflate_compressed_chunks(&with_chunk(&z(&oversized)), 64, 64).unwrap();
        assert!(
            chunks[0].iter().all(|&b| b == 0),
            "an oversized stream zero-fills the chunk"
        );

        // Exactly 16384 bytes that end cleanly -> kept whole.
        let chunks = inflate_compressed_chunks(&with_chunk(&z(&nonzero)), 64, 64).unwrap();
        assert!(chunks[0] == nonzero, "a clean full chunk is kept");

        // Truncated at the cap (the adler trailer is missing): the old
        // `.take(chunk_bytes)` stopped at the cap and accepted the prefix; the
        // C# `Inflate(Z_FINISH)` reports Z_BUF_ERROR and zero-fills.
        let zfull = z(&nonzero);
        let cut = &zfull[..zfull.len() - 4];
        let chunks = inflate_compressed_chunks(&with_chunk(cut), 64, 64).unwrap();
        assert!(
            chunks[0].iter().all(|&b| b == 0),
            "a stream cut at the cap zero-fills the chunk"
        );

        // A clean stream that ends early keeps its `TotalBytesOut` bytes and
        // zero-fills the tail (`:3372`, `:3374-3377`).
        let short = [1u8, 2, 3, 4, 5, 6, 7];
        let chunks = inflate_compressed_chunks(&with_chunk(&z(&short)), 64, 64).unwrap();
        assert_eq!(&chunks[0][..7], short.as_slice());
        assert!(
            chunks[0][7..].iter().all(|&b| b == 0),
            "the tail past TotalBytesOut is zero-filled"
        );
    }

    /// c0731 — `MapHelper.LoadMapVersionCompressed` (`MapHelper.cs:3588`):
    /// `ptr2[n].Type = array7[ptr2[n].Type]` is unguarded, so a `Type` past the
    /// remap table throws `IndexOutOfRangeException`; `WorldMap.Load`'s catch
    /// (`WorldMap.cs:218-231`) copies `<path>.bad` and clears the map.
    /// `tr-core`'s `decode_tiles_compressed` (`crates/tr-core/src/map/file.rs`,
    /// F133) returns `Err` for that index; this pins the app seam: the error is
    /// `Rejected` -> `.bad` + `Clear`, never a silent raw index.
    #[test]
    fn c0731_compressed_chunk_out_of_remap_type_rejects_and_bad_copies() {
        use std::io::Write;
        let world = test_world(); // 40x40, name "Terrustaria"
        let dir = unique_dir("remap_oob");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("oob.map");
        // Prefix from the real writer, then shrink the file tile table to 10
        // entries (all count 1) and wall_count 0 so `flag = num13 != num12`
        // (`:3556`) is set and `array7` is small.
        let mut bytes = tr_core::map::write_map_header_with_metadata(&world, 1, false);
        assert_eq!(bytes.len(), 60, "internalSaveMap's fixed prefix");
        bytes[48..50].copy_from_slice(&10i16.to_le_bytes()); // tile_count
        bytes[50..52].copy_from_slice(&0i16.to_le_bytes()); // wall_count
        bytes.extend_from_slice(&[0u8, 0u8]); // 10-bit bitmap, every count = 1
        bytes[..4].copy_from_slice(
            &(tr_core::map::MAP_FORMAT_VERSION | tr_core::map::MAP_VERSION_COMPRESSED_FLAG)
                .to_le_bytes(),
        );
        // One 64x64 chunk with cell (2, 3)'s Type = 60_000, past array7.
        let mut chunk = vec![0u8; 64 * 64 * 4];
        let n = 3 * 64 + 2;
        chunk[n * 4..n * 4 + 2].copy_from_slice(&60_000u16.to_le_bytes());
        chunk[n * 4 + 2] = 200;
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
        enc.write_all(&chunk).unwrap();
        let z = enc.finish().unwrap();
        bytes.extend_from_slice(&(z.len() as i32).to_le_bytes());
        bytes.extend_from_slice(&z);
        std::fs::write(&path, &bytes).unwrap();

        // The decode itself rejects the out-of-range index.
        let mut loaded = vec![MapTile::create(1, 255, 0); 40 * 40];
        assert!(!load_map_file(&world, &mut loaded, &path).unwrap());

        // `WorldMap.Load`'s catch arm: `.bad` copy + Clear.
        let mut wm = WorldMap::new(&world);
        wm.tiles[0] = MapTile::create(1, 255, 0);
        assert!(!wm.load(&world, &path));
        assert!(dir.join("oob.map.bad").exists(), "the `.bad` copy (:228)");
        assert_eq!(wm.tiles[0], MapTile::default(), "Clear() (:230)");
        assert!(!wm.needs_full_upload, "the catch arm does not arm the upload");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[ignore]
    fn loads_a_real_vanilla_map() {
        let Some(path) = crate::env::var_raw("TR_VANILLA_MAP") else {
            return;
        };
        let bytes = std::fs::read(&path).expect("read map");
        let prefix = read_map_prefix(&bytes)
            .expect("no error")
            .expect("vanilla prefix must parse");
        let mut world = World::new(
            prefix.world_name.clone(),
            prefix.header.width,
            prefix.header.height,
        );
        world.world_id = prefix.header.world_id;
        // Only used for the sky/dirt/rock bands; irrelevant to the revealed count.
        world.world_surface = 300.0;
        world.rock_layer = 600.0;
        let mut map = vec![MapTile::default(); (world.width * world.height) as usize];
        assert!(load_map_file(&world, &mut map, std::path::Path::new(&path)).unwrap());
        assert!(
            map.iter().filter(|t| t.light > 0).count() > 0,
            "vanilla map decoded to no revealed tiles"
        );
    }

    // ---- Task 5: reveal from the light map ----

    use crate::player::Player;
    use tr_core::lighting::{LightMap, LightParams};
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    /// The `ground_world` from `player.rs`: a 200x128 world with a solid band
    /// `y in 60..128`, spawn at `(10, 40)`.
    fn ground_world() -> World {
        // The world is 200 wide so the reveal rect's world-bounds inset 40
        // (`LightingEngine.cs:253-255`) leaves a live window around the
        // spawn column.
        let mut w = World::new("t".into(), 200, 128);
        for x in 0..200 {
            for y in 60..128 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.spawn_x = 10;
        w.spawn_y = 40;
        w
    }

    /// A `SceneMetrics` snapshot whose `TileCenter` matches the live hitbox
    /// centre (`SceneMetrics.cs:333-334`) — the export's `sceneArea` source
    /// (`MapHelper.cs:1820`) for tests that drive `update_with_scene`.
    fn scene_at_player(p: &Player) -> SceneMetrics {
        let mut s = SceneMetrics::new();
        let (cx, cy) = p.center();
        s.tile_center = ((cx as i32) >> 4, (cy as i32) >> 4);
        s
    }

    #[test]
    fn w4_c21_fullscreen_hover_reads_the_map_legend_and_chest_names() {
        // `Main.cs:57305-57380` + `DrawMap_FindChestName` (`:58236-58248`):
        // the hovered cell answers the legend row, the chest style rows
        // carry the stored ": <name>" suffix, and a dark cell / a cursor
        // outside the drawable window answers nothing.
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut world = ground_world();
        let mut m = WorldMap::new(&world);
        m.pos = [100.0, 60.0];
        m.scale = 4.0;
        let screen = Vec2::new(800.0, 600.0);
        let table = color_table();
        // The mouse over tile (100, 60): origin + (tile - 10) * scale.
        let origin = map_origin(m.pos, m.scale, screen);
        let mouse_at = |tx: i32, ty: i32| {
            Vec2::new(
                origin[0] + (tx - 10) as f32 * m.scale + 1.0,
                origin[1] + (ty - 10) as f32 * m.scale + 1.0,
            )
        };
        // An iron-ore cell (tile 6, `MapObject.Iron`, `Lang.cs:575`).
        let i = world.index(100, 60);
        m.tiles[i] = MapTile::create(table.tile_lookup[6], 200, 0);
        assert_eq!(
            fullscreen_hover_name(&world, &m, &[], mouse_at(100, 60), screen).as_deref(),
            Some("Iron")
        );
        // A dark cell (`Light <= 40`, `:57332`) answers nothing.
        m.tiles[i] = MapTile::create(table.tile_lookup[6], 40, 0);
        assert_eq!(fullscreen_hover_name(&world, &m, &[], mouse_at(100, 60), screen), None);
        // Outside the drawable window (`flag2`, `:57310-57325`).
        assert_eq!(fullscreen_hover_name(&world, &m, &[], mouse_at(5, 60), screen), None);
        // A chest cell (tile 21 style 0) with a named chest at the anchor:
        // "<style row>: <name>" (`:58245`).
        m.tiles[i] = MapTile::create(table.tile_lookup[21], 200, 0);
        world.tiles[i] = Tile { kind: 21, ..Default::default() };
        world.tiles[i].flags |= FLAG_ACTIVE;
        let mut chest = crate::chest::WorldChest { tile: (100, 60), ..Default::default() };
        chest.name = "Loot".into();
        assert_eq!(
            fullscreen_hover_name(&world, &m, &[chest], mouse_at(100, 60), screen).as_deref(),
            Some("Chest: Loot")
        );
        // No chest at the anchor -> the bare row 0 (`:58239-58242`).
        assert_eq!(
            fullscreen_hover_name(&world, &m, &[], mouse_at(100, 60), screen).as_deref(),
            Some("Chest")
        );
    }

    /// W4-e17 — the pylon right-click's view fit (`Player.cs:32482-32513`):
    /// the rect spans the anchor + every revealed pylon, inflated 20 per
    /// side; the centre is the INTEGER rect centre; the scale clamps so the
    /// rect fits inside `screen - 40`.
    #[test]
    fn w4_e17_the_pylon_view_fit_centres_and_fits_the_network() {
        let screen = Vec2::new(800.0, 600.0);
        // A single pylon at (100, 100): the rect is (80, 80)..(120, 120)
        // after the inflate, 40x40; centre (100, 100). The fit scale is
        // min(760/40, 560/40) = 14 — a 2.5 start stays 2.5 (no clamp up).
        let (pos, scale) = pylon_view_fit((100, 100), &[(100, 100)], screen, 2.5);
        assert_eq!(pos, [100.0, 100.0]);
        assert_eq!(scale, 2.5);
        // A wide network forces the scale down: pylons at x 100 and 500 →
        // rect x 80..520 (440 wide), fit_x = 760/440 ≈ 1.727.
        let (pos, scale) = pylon_view_fit((100, 100), &[(100, 100), (500, 100)], screen, 2.5);
        assert_eq!(pos, [300.0, 100.0]); // centre x = 80 + 440/2 = 300
        assert!((scale - 760.0 / 440.0).abs() < 1e-4);
        // The integer centre: an odd-width rect truncates. Pylons at x 100
        // and 101 → rect 80..121 (41 wide), centre x = 80 + 41/2 = 100.
        let (pos, _) = pylon_view_fit((100, 100), &[(100, 100), (101, 100)], screen, 2.5);
        assert_eq!(pos[0], 100.0);
        // No revealed pylons: the rect is just the anchor inflated.
        let (pos, _) = pylon_view_fit((50, 60), &[], screen, 2.5);
        assert_eq!(pos, [50.0, 60.0]);
    }

    /// W4-f29 fix F6 — `Main.cs:56868-56892`: the pan step — a press
    /// cancels, within 1 tile snaps, far lerps by 0.15, and `dist*0.15 < 1`
    /// takes the `1/dist` amount (a 1-tile step).
    #[test]
    fn w4_f29_pan_target_step() {
        // A press cancels.
        let (pos, done) = pan_target_step([0.0, 0.0], [100.0, 0.0], true);
        assert_eq!(pos, [0.0, 0.0]);
        assert!(done);
        // Within 1 tile snaps.
        let (pos, done) = pan_target_step([99.5, 0.0], [100.0, 0.0], false);
        assert_eq!(pos, [100.0, 0.0]);
        assert!(done);
        // Far: lerp by 0.15 (f32, like `Vector2.Lerp` — 15 lands one ULP off).
        let (pos, done) = pan_target_step([0.0, 0.0], [100.0, 0.0], false);
        assert!((pos[0] - 15.0).abs() < 1e-4, "{pos:?}");
        assert_eq!(pos[1], 0.0);
        assert!(!done);
        // dist*0.15 < 1 -> amount = 1/dist (a 1-tile step).
        let (pos, done) = pan_target_step([0.0, 0.0], [5.0, 0.0], false);
        assert_eq!(pos, [1.0, 0.0]);
        assert!(!done);
    }

    /// W4-e17 — `set_open(true)` clears `Main.MapPylonTile`
    /// (`TryOpeningFullscreenMap`, `Player.cs:29346-29361`: scale 2.5 at
    /// `:29355`, pylon (-1,-1) at `:29356`, `resetMapFull = true` at
    /// `:29358`); the pan state survives a close (the C# only clears it on
    /// the reset/open paths).
    #[test]
    fn w4_e17_opening_the_map_clears_the_selected_pylon() {
        let world = ground_world();
        let mut m = WorldMap::new(&world);
        assert_eq!(m.pylon_tile, (-1, -1), "the default is no selection");
        m.pylon_tile = (40, 30);
        // Poison both fields the constructor already seeds (the C# statics:
        // `resetMapFull` starts false, `Main.cs:926`), so the assertions
        // below actually witness `set_open` writing them.
        m.reset_pos = false;
        m.scale = 9.0;
        m.set_open(true);
        assert_eq!(m.pylon_tile, (-1, -1), "the open clears the selection");
        assert!(m.reset_pos, "the open arms the recentre");
        assert_eq!(m.scale, MAP_FULLSCREEN_SCALE_DEFAULT);
    }

    #[test]
    fn update_type_refreshes_a_queued_tile_after_an_edit() {
        // `WorldMap.cs:65-93`: the queued flag arms a re-derive; the tile
        // keeps its light and picks the new world state.
        let mut world = ground_world();
        let px = 100usize;
        let py = 40usize;
        // A revealed water-free stone tile at (100, 40).
        let i = world.index(px as i32, py as i32);
        world.tiles[i] = Tile {
            kind: 1,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
        let mut m = WorldMap::new(&world);
        // The map tile derives from the world (the colour included) — a
        // hand-built create(1, 200, 0) would mismatch on the colour.
        assert!(crate::map::update_map_lighting(&world, &mut m.tiles, 100, 40, 200));
        // Queue + drain: nothing changed yet (the world matches).
        let mut q = MapUpdateQueue::default();
        q.add_tile(&mut m, px as i32, py as i32);
        assert!(q.update(&world, &mut m).is_empty(), "no change yet");
        // The tile becomes air: the queued refresh re-derives to the
        // background (the type flips, the light stays). The first drain
        // consumed the entry, so the edit re-queues.
        world.tiles[i] = Tile::default();
        q.add_tile(&mut m, 100, 40);
        let changed = q.update(&world, &mut m);
        assert_eq!(changed, vec![(px as i32, py as i32)]);
        assert_ne!(m.tiles[i].ty, 1, "the type re-derived");
        assert_eq!(m.tiles[i].light, 200, "the light kept");
    }

    #[test]
    fn queue_update_refuses_dark_and_already_queued_tiles() {
        // `WorldMap.cs:99-102`.
        let world = ground_world();
        let mut m = WorldMap::new(&world);
        let i = world.index(100, 40);
        m.tiles[i] = MapTile::create(1, 0, 0); // dark
        assert!(!m.queue_update(100, 40));
        m.tiles[i] = MapTile::create(1, 200, 0);
        assert!(m.queue_update(100, 40));
        assert!(!m.queue_update(100, 40), "the dedupe flag");
    }

    #[test]
    fn unlock_map_tile_pretty_falls_off_and_skips_solids_and_non_lava_liquids() {
        // `WorldMap.cs:135-174`: the 11x11 Manhattan falloff, the solid skip
        // (`:143-146`) and the non-lava-liquid skip (`:150-153`:
        // `if (tileSafely.liquid > 0 && !tileSafely.lava()) return;` — LAVA
        // passes the gate and reveals), the wall 0.8 / underground 0.7 tints.
        let mut world = ground_world();
        world.world_surface = 70.0; // the falloff rows sit above it
        let mut m = WorldMap::new(&world);
        // The air cell at (100, 60) reveals itself at 255 and its ring by
        // the Manhattan falloff — (100, 59) is one step out: 255*4/5 = 204.
        let (sx, sy) = (100, 60);
        let si = world.index(sx, sy);
        world.tiles[si] = Tile::default();
        unlock_map_tile_pretty(&world, &mut m.tiles, sx, sy);
        // The centre is a SKY-background air tile — `CreateMapTile`'s
        // sky arm forces the light to 255 (`MapHelper.cs`'s skyPosition
        // chain), so the falloff input 255 rides through. The ring reveals
        // (its sky tiles also clamp to 255); the exact per-tile number is
        // the sky override's, not the falloff's.
        assert_eq!(m.tiles[world.index(sx, sy)].light, 255, "the centre");
        assert!(
            m.tiles[world.index(100, 59)].light > 0,
            "the ring reveals"
        );
        assert!(m.tiles[world.index(100, 56)].light > 0, "the ring edge reveals");
        assert_eq!(m.tiles[world.index(100, 54)].light, 0, "beyond the radius stays dark");
        // The stone cell refuses the whole walk — itself and its ring stay
        // dark (`WorldGen.SolidTile`, `WorldMap.cs:136-139`).
        let (gx, gy) = (120, 60);
        unlock_map_tile_pretty(&world, &mut m.tiles, gx, gy);
        assert_eq!(m.tiles[world.index(gx, gy)].light, 0, "the solid skips");
        assert_eq!(m.tiles[world.index(gx, gy - 1)].light, 0, "the ring stays dark");
        // Water and honey both refuse (`:150-153`: `liquid > 0` and not
        // `lava()`). An inactive air cell holding liquid is not `SolidTile`,
        // so the liquid gate itself is what refuses the walk.
        for (flag, name) in [
            (0u8, "water"),
            (tr_core::tile::FLAG_LIQUID_HONEY, "honey"),
        ] {
            let i = world.index(150, 60);
            world.tiles[i] = Tile::default();
            world.tiles[i].liquid = 200;
            world.tiles[i].flags |= flag;
            unlock_map_tile_pretty(&world, &mut m.tiles, 150, 60);
            assert_eq!(m.tiles[i].light, 0, "{name} skips (:150-153)");
        }
        // Lava passes the liquid gate (`!tileSafely.lava()` is false) and
        // reveals its centre and the falloff ring (`:150-153`, `:162-174`).
        let si = world.index(140, 60);
        world.tiles[si] = Tile::default();
        world.tiles[si].liquid = 200;
        world.tiles[si].flags |= tr_core::tile::FLAG_LIQUID_LAVA;
        unlock_map_tile_pretty(&world, &mut m.tiles, 140, 60);
        assert!(m.tiles[si].light > 0, "lava reveals (:150-153)");
        assert!(
            m.tiles[world.index(140, 59)].light > 0,
            "the lava ring reveals (:162-174)"
        );
    }

    #[test]
    fn clear_edges_wipes_the_40_tile_bands() {
        // `WorldMap.cs:261-291`.
        let world = ground_world();
        let mut m = WorldMap::new(&world);
        for t in m.tiles.iter_mut() {
            *t = MapTile::create(1, 255, 0);
        }
        m.clear_edges(&world);
        assert_eq!(m.tiles[world.index(0, 0)].light, 0);
        assert_eq!(m.tiles[world.index(39, 100)].light, 0);
        assert_eq!(m.tiles[world.index(100, 10)].light, 0);
        assert_eq!(m.tiles[world.index(100, 60)].light, 255, "the interior keeps");
        assert_eq!(m.tiles[world.index(100, 39)].light, 0, "the top band");
        assert_eq!(m.tiles[world.index(100, 40)].light, 255, "the first interior row");
        assert_eq!(m.tiles[world.index(100, 88)].light, 0, "the bottom band");
        assert_eq!(m.tiles[world.index(20, 60)].light, 0, "the left band");
        assert_eq!(m.tiles[world.index(180, 60)].light, 0, "the right band");
        assert_eq!(m.tiles[world.index(40, 60)].light, 255, "the first interior column");
        assert_eq!(m.tiles[world.index(159, 60)].light, 255, "the last interior column");
    }

    /// S1-L-3 — `WorldMap.UnlockMapSection` (`WorldMap.cs:109-138`) drives a
    /// 200x150 section clamped into the 40 inset; the `/map` command
    /// (`ToolkitDebugCommands.cs:480-494`) walks every section. The debug
    /// reveal's two modes (`DebugOptions.unlockMap == 1` flat 255 vs `== 2`
    /// the pretty falloff) differ, and both mark the rect dirty for re-upload.
    #[test]
    fn s1_l_3_unlock_map_section_reveals_its_clamped_rect() {
        let world = ground_world();
        let mut m = WorldMap::new(&world);
        m.unlock_section(&world, 0, 0, false);
        // Section 0 clamps to [40, maxTilesX - 40) x [40, maxTilesY - 40) —
        // `:111-120` clamps BOTH edges (0 and 200 / 0 and 150) into
        // [40, max - 40], so on the 200x128 world the rect is
        // [40, 160) x [40, 88), not [40, 200+40).
        assert_eq!(m.tiles[world.index(100, 60)].light, 255, "inside the section");
        assert_eq!(m.tiles[world.index(30, 60)].light, 0, "before the 40 inset");
        assert_eq!(m.tiles[world.index(170, 60)].light, 0, "past the maxTilesX - 40 clamp");
        assert_eq!(m.tiles[world.index(100, 100)].light, 0, "past the maxTilesY - 40 clamp");
        assert_eq!(m.tiles[world.index(100, 87)].light, 255, "the last interior row");
        assert!(
            m.dirty.contains(&(100, 60)),
            "the revealed rect queues for re-upload"
        );
        // The pretty mode runs the 11x11 Manhattan falloff per tile instead of
        // the flat 255 (`:120-129`), so it reveals a different (darker) result
        // somewhere in the same rect.
        let mut p = WorldMap::new(&world);
        p.unlock_section(&world, 0, 0, true);
        assert!(
            p.tiles.iter().any(|t| t.light > 0),
            "the pretty walk reveals tiles too"
        );
        let pretty_darker = (0..p.tiles.len()).any(|i| p.tiles[i].light != m.tiles[i].light);
        assert!(pretty_darker, "the two unlock modes differ");
    }

    /// c0729 — `WorldMap.UnlockMapSection` -> `UpdateLighting` ->
    /// `MapHelper.CreateMapTile` reads the live `Main.SceneMetrics`
    /// (`MapHelper.cs:2045-2067`: inside `sceneArea` the background gradient is
    /// `(byte)(Clamp(sceneSnowiness, 0, 1) * 255)`; `:2109-2122`: zone
    /// options). `unlock_section_with_scene` forwards the snapshot; the
    /// scene-less wrapper keeps the map's own ±(36..30) scan.
    #[test]
    fn c0729_unlock_section_with_scene_forwards_the_scene_snapshot() {
        let mut world = World::new("scene_section".into(), 200, 400);
        world.world_surface = 100.0; // y=120 sits in the dirt band (rock 180)
        let table = color_table();
        let (x, y) = (100, 120);
        let mut scene = SceneMetrics::new();
        scene.tile_center = (x, y);
        scene.snow_tile_count = 3000; // 0.5 * SnowTileMax -> b = 127

        let mut with_scene = WorldMap::new(&world);
        with_scene.unlock_section_with_scene(&world, 0, 0, false, Some(&scene));
        assert_eq!(
            with_scene.tiles[world.index(x, y)].ty,
            table.dirt_position + 127,
            "sceneSnowiness rides the flat UpdateLighting(255) sweep"
        );
        assert!(
            with_scene.dirty.contains(&(x, y)),
            "the scene form keeps the dirty push of the same rect"
        );

        let mut without_scene = WorldMap::new(&world);
        without_scene.unlock_section(&world, 0, 0, false);
        assert_eq!(
            without_scene.tiles[world.index(x, y)].ty,
            table.dirt_position,
            "the scene-less wrapper keeps the map scan (no snow)"
        );

        // The pretty walk forwards the snapshot too (`:120-129`).
        let mut pretty = WorldMap::new(&world);
        pretty.unlock_section_with_scene(&world, 0, 0, true, Some(&scene));
        assert_eq!(
            pretty.tiles[world.index(x, y)].ty,
            table.dirt_position + 127,
            "sceneSnowiness rides the pretty falloff walk"
        );
    }

    /// c0729 — the `Main.SceneMetrics` snapshot rides the legacy export seam:
    /// `MapLightExport::scene` (F382 c3065) is `None` on the compat wrapper and
    /// `Some` through `legacy_light_export_with_scene` (the app call site
    /// `app/frame/draw.rs` passes `Some(&self.scene_metrics)`).
    #[test]
    fn c0729_legacy_light_export_with_scene_attaches_the_snapshot() {
        let world = ground_world();
        let mut m = WorldMap::new(&world);
        let scene = SceneMetrics::new();
        {
            let e = m.legacy_light_export(true);
            assert!(e.scene.is_none(), "the scene-less wrapper forwards None");
        }
        {
            let e = m.legacy_light_export_with_scene(true, Some(&scene));
            assert!(e.scene.is_some(), "the scene form forwards the snapshot");
        }
    }

    /// S1-L-3 - `mapTime`/`mapTimeMax` (`Main.cs:884-886`, `:63522-63525`):
    /// the LEGACY engine's export gate (`LegacyLighting.cs:349-373`). The
    /// modern `LightingEngine.ProcessArea` never reads or re-arms it (its
    /// `MinimapUpdate` state is the 4-state cadence below); `Main.mapTime`
    /// is only ticked by `Main.Update` (`:63522-63525`) and re-armed by
    /// `LegacyLighting.TryUpdatingMapWithLight` (`:373`), which the port
    /// drives through [`WorldMap::legacy_light_export`]/[`WorldMap::tick_map_time`].
    #[test]
    fn s1_l_3_the_map_time_countdown_gates_the_export() {
        let world = ground_world();
        let mut m = WorldMap::new(&world);
        let mut p = Player::spawn(&world);
        let (px, py) = ((p.x / 16.0) as i32, (p.y / 16.0) as i32);
        p.x = px as f32 * 16.0;
        p.y = py as f32 * 16.0;
        let light = LightMap::compute(
            &world,
            px - 40,
            py - 30,
            px + 40,
            py + 30,
            &LightParams::default(),
        );
        // The modern engine exports on its `MinimapUpdate` state regardless
        // of `mapTime`. `mapDelay` starts armed, so drain it first (`:82-89`,
        // its own witness below pins the skip). With `map_delay` forced to 0
        // the port exports on the FIRST tick; C# would still return at
        // `LightingEngine.cs:253` because `_activeProcessedArea` stays
        // `Rectangle.Empty` until `Present()` runs at the end of the `Blur`
        // state (`:138-142`, `Rebuild` `:241-247`), so its first effective
        // export with mapDelay=0 is call #5. The simplified cadence is a
        // deliberate deviation recorded in docs/ANALYSIS.md (c6437); under
        // the real `mapDelay = 2` both sides first export on call #9.
        let scene = scene_at_player(&p);
        m.map_time_max = 3;
        m.map_delay = 0;
        m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        assert!(
            m.tiles.iter().any(|t| t.light > 0),
            "the forced map_delay=0 tick exports (port cadence, docs/ANALYSIS.md)"
        );
        let _ = m.take_dirty();
        // The next three calls advance the 4-state cycle without exporting.
        for _ in 0..3 {
            m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        }
        assert!(m.take_dirty().is_empty(), "nothing exports mid-cycle");
        // The fifth call is the next `MinimapUpdate`: it exports again.
        m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        assert!(m.take_dirty().is_empty(), "the map is already fully revealed");
        assert_eq!(
            m.map_time(),
            0,
            "the modern export does not touch the legacy mapTime counter"
        );
        // The legacy counter itself rides its own seam: the countdown floors
        // at 0 and the engine re-arms it from `mapTimeMax` (`:373`).
        {
            let mut e = m.legacy_light_export(true);
            *e.map_time = 2;
        }
        m.tick_map_time();
        m.tick_map_time();
        m.tick_map_time();
        assert_eq!(m.map_time(), 0, "the countdown floors at 0");
        {
            let mut e = m.legacy_light_export(true);
            *e.map_time = e.map_time_max;
        }
        assert_eq!(
            m.map_time(),
            3,
            "the legacy export re-arms `mapTime` from `mapTimeMax` (`LegacyLighting.cs:373`)"
        );
    }

    /// S1-E-19 wave B (tests-as-code, code-only mode — written, not run):
    /// the `Main.Map` seam the legacy engine's minimap export borrows
    /// (`LegacyLighting.cs:341-358`/`:371-433`). The seam hands out the tile
    /// array + the `mapTime` counter; the engine re-arms the counter from
    /// `mapTimeMax` (`:373`) and reports the changed tiles back.
    #[test]
    fn s1_e_19b_the_legacy_light_export_seam_borrows_tiles_and_counter() {
        let world = ground_world();
        let mut m = WorldMap::new(&world);
        m.map_time_max = 5;
        // Arm the countdown through the seam (`Main.mapTime`, `Main.cs:886`),
        // then tick it per frame (`Main.cs:63522-63525`) — it floors at 0.
        {
            let mut e = m.legacy_light_export(true);
            *e.map_time = 2;
        }
        m.tick_map_time();
        m.tick_map_time();
        m.tick_map_time();
        assert_eq!(m.map_time(), 0, "the countdown floors at 0");
        {
            let mut e = m.legacy_light_export(true);
            assert!(e.map_enabled, "the `Main.mapEnabled` gate rides the seam");
            assert_eq!(e.map_time_max, 5);
            // The engine's re-arm (`:373`) writes through the borrow.
            *e.map_time = e.map_time_max;
            // A reveal through the seam's tile array is a real map write
            // (`WorldMap.UpdateLighting`, `WorldMap.cs:49-63`).
            assert!(crate::map::update_map_lighting(&world, e.tiles, 100, 70, 200));
            e.changed.push((100, 70));
        }
        assert_eq!(m.map_time(), 5, "the re-arm persists on the map");
        assert_eq!(m.tiles[world.index(100, 70)].light, 200, "the tile write persists");
        // The disabled seam carries the gate the engine checks (`:349`).
        let e = m.legacy_light_export(false);
        assert!(!e.map_enabled);
    }

    #[test]
    fn the_edit_queue_round_trips_into_the_map() {
        // `MapUpdateQueue.cs:41-70`: the per-tile add queues once (the
        // dedupe) and the drain reports the changed tiles once.
        let mut world = ground_world();
        let mut m = WorldMap::new(&world);
        let i = world.index(100, 40);
        m.tiles[i] = MapTile::create(1, 200, 0);
        let mut q = MapUpdateQueue::default();
        q.add_tile(&mut m, 100, 40);
        q.add_tile(&mut m, 100, 40);
        world.tiles[i] = Tile::default(); // the edit
        let changed = q.update(&world, &mut m);
        assert_eq!(changed.len(), 1, "the dedupe");
        assert_ne!(m.tiles[i].ty, 1);
    }

    /// W4-c35 - `MapUpdateQueue.Update` (`MapUpdateQueue.cs:61-70`): the
    /// drain order is deterministic — `UpdateTiles` first (`:66`, FIFO
    /// enqueue order), then `UpdateAreas` (`:67`, area enqueue order, each
    /// area walked column-major `i` outer / `j` inner, `:76-79`). A tile
    /// whose flag the tile pass consumed does not report twice.
    #[test]
    fn w4_c35_drain_order_is_tiles_fifo_then_areas_column_major() {
        let mut world = ground_world();
        let mut m = WorldMap::new(&world);
        let cells = [(100, 70), (101, 70), (100, 71), (101, 71)];
        for (x, y) in cells {
            assert!(update_map_lighting(&world, &mut m.tiles, x, y, 200));
        }
        for (x, y) in cells {
            let idx = world.index(x, y);
            world.tiles[idx] = Tile::default(); // the edit
        }
        let mut q = MapUpdateQueue::default();
        q.add_tile(&mut m, 101, 70); // FIFO: second column first
        q.add_tile(&mut m, 100, 71);
        q.add_area(&mut m, 100, 70, 2, 2); // arms (100,70) + (101,71)
        let changed = q.update(&world, &mut m);
        assert_eq!(
            changed,
            vec![(101, 70), (100, 71), (100, 70), (101, 71)],
            "tiles FIFO, then the area walk column-major, no duplicates"
        );
        assert!(q.update(&world, &mut m).is_empty(), "both queues cleared");
    }

    /// W4-c35 — `MapUpdateQueue.Add`'s budget (`MapUpdateQueue.cs:49-55`):
    /// at `MAX_QUEUED_UPDATES` the entry drops, but `QueueUpdate` armed the
    /// flag BEFORE the cap check (`:43`), so an area walk still refreshes
    /// the tile (`UpdateAreas` reads the flag, not the tile queue).
    #[test]
    fn w4_c35_at_the_budget_the_entry_drops_but_the_flag_stays_armed() {
        let mut world = ground_world();
        let mut m = WorldMap::new(&world);
        let i = world.index(100, 70);
        assert!(update_map_lighting(&world, &mut m.tiles, 100, 70, 200));
        world.tiles[i] = Tile::default(); // the edit
        let mut q = MapUpdateQueue::default();
        // Fill the tile queue to the cap with in-bounds dark dummies ((0, 0)
        // is dark and never armed, so the drain's `UpdateType` returns false
        // without changing the map). C# has NO bounds check at
        // `WorldMap.UpdateType` (`WorldMap.cs:65-68` indexes `_tiles[x, y]`
        // unchecked and would throw on (-1, -1)); the out-of-bounds refusal
        // is a port-only guard in tr-core
        // (`crates/tr-core/src/map/mod.rs:363-365`, `queue_update` at
        // `:395-397`).
        q.tiles = vec![(0, 0); MAX_QUEUED_UPDATES];
        q.add_tile(&mut m, 100, 70);
        assert_eq!(q.tiles.len(), MAX_QUEUED_UPDATES, "the entry dropped");
        assert!(m.tiles[i].update_queued(), "the flag armed before the cap");
        assert!(q.update(&world, &mut m).is_empty(), "no tile-queue entry");
        assert!(m.tiles[i].update_queued(), "the drain never saw the tile");
        // The area path recovers it (`:30-37` queues the rect regardless of
        // the per-tile budget; `:80` consumes the flag).
        q.add_area(&mut m, 100, 70, 1, 1);
        assert_eq!(q.update(&world, &mut m), vec![(100, 70)]);
        assert!(!m.tiles[i].update_queued());
    }

    /// W4-c35 — `WorldGen.RangeFrame` (`WorldGen.cs:81909-81922`): the
    /// vanilla rect width `startX - endX + 4` (`:81911`) is inverted for a
    /// range wider than 4, so the clamped area walk runs empty; the refresh
    /// rides the per-tile walk, which covers `[start-1, end+1]` inclusive
    /// (`:81912`'s `num = endX + 1` compared `< num + 1`, `:81914-81916`).
    #[test]
    fn w4_c35_range_frame_walks_start_minus_1_to_end_plus_1() {
        let mut world = ground_world();
        let mut m = WorldMap::new(&world);
        // The two extreme corners of the walk, plus a tile inside the
        // "fixed" (positive-width) rect [98, 112) x [68, 82) but OUTSIDE the
        // per-tile walk [99, 111] x [69, 81]: (98, 68) discriminates the
        // inverted rect from a corrected one.
        for (x, y) in [(99, 69), (111, 81), (98, 68)] {
            assert!(update_map_lighting(&world, &mut m.tiles, x, y, 200));
        }
        for (x, y) in [(99, 69), (111, 81)] {
            let idx = world.index(x, y);
            world.tiles[idx] = Tile::default();
        }
        let mut q = MapUpdateQueue::default();
        q.add_range_frame(&mut m, 100, 70, 110, 80);
        assert!(
            !m.tiles[world.index(98, 68)].update_queued(),
            "the inverted rect's area walk ran empty (a positive-width rect would arm (98, 68))"
        );
        assert_eq!(
            q.update(&world, &mut m),
            vec![(99, 69), (111, 81)],
            "both walk corners refresh, column-major"
        );
    }

    /// W4-c35 — `WorldGen.TileFrame`'s border gate (`WorldGen.cs:82839-82843`):
    /// the 5-tile world border skips BEFORE the `Add`, so a border tile
    /// never arms its flag even inside the range walk.
    #[test]
    fn w4_c35_range_frame_skips_the_5_tile_world_border() {
        let mut world = ground_world();
        let mut m = WorldMap::new(&world);
        for (x, y) in [(5, 6), (6, 6)] {
            let t = world.tile_mut(x, y).unwrap();
            t.kind = 1;
            t.flags |= FLAG_ACTIVE;
            assert!(update_map_lighting(&world, &mut m.tiles, x, y, 200));
            let idx = world.index(x, y);
            world.tiles[idx] = Tile::default();
        }
        let mut q = MapUpdateQueue::default();
        q.add_range_frame(&mut m, 4, 4, 6, 6);
        assert!(!m.tiles[world.index(5, 6)].update_queued(), "i <= 5 skips");
        assert_eq!(q.update(&world, &mut m), vec![(6, 6)], "the first interior tile");
    }

    /// W4-c35 — the reveal interaction: `UpdateLighting`'s rebuild goes
    /// through `MapTile.Create` (`MapTile.cs:98-101`), whose `_extraData`
    /// is `color | 0x80` — the `UpdateQueued` bit is CLEARED. A reveal that
    /// rebuilds a queued tile consumes the flag; the later drain finds
    /// nothing (`WorldMap.cs:71-74`) and does not report twice.
    #[test]
    fn w4_c35_a_reveal_rebuild_consumes_the_queued_flag() {
        let mut world = ground_world();
        let mut m = WorldMap::new(&world);
        let i = world.index(100, 70);
        assert!(update_map_lighting(&world, &mut m.tiles, 100, 70, 200));
        world.tiles[i] = Tile::default(); // the edit
        let mut q = MapUpdateQueue::default();
        q.add_tile(&mut m, 100, 70);
        assert!(m.tiles[i].update_queued());
        // The reveal window reaches the tile first: the rebuild derives the
        // CURRENT world state at the brighter light and clears the flag.
        assert!(update_map_lighting(&world, &mut m.tiles, 100, 70, 255));
        assert!(!m.tiles[i].update_queued(), "Create resets _extraData");
        assert_eq!(m.tiles[i].light, 255);
        assert!(
            q.update(&world, &mut m).is_empty(),
            "the drain's UpdateType refuses the consumed flag"
        );
    }

    /// W4-c35 — `.map` IO compat: the serializer writes only type/light/
    /// colour (`MapHelper.cs:3135-3226`), and the loader rebuilds through
    /// `MapTile.Create` (`:4004`) — a queued flag armed at save time never
    /// survives the round trip, and the loaded tile queues fresh.
    #[test]
    fn w4_c35_the_queued_flag_does_not_survive_a_map_round_trip() {
        let world = test_world();
        let mut original = test_tiles(40, 40);
        original[7].set_update_queued(true); // (7, 0), light 30
        original[10].set_update_queued(true); // (10, 0), painted
        let dir = unique_dir("c35flag");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("flag.map");
        save_map_file(&world, &original, &path).unwrap();
        let mut loaded = vec![MapTile::default(); original.len()];
        assert!(load_map_file(&world, &mut loaded, &path).unwrap());
        assert_eq!(loaded, test_tiles(40, 40), "the flags stripped, pixels kept");
        assert!(loaded[7].is_changed(), "Create always arms IsChanged");
        assert!(!loaded[7].update_queued());
        // The loaded tile enqueues fresh (the flag is free again).
        let mut m = WorldMap::new(&world);
        m.tiles = loaded;
        assert!(m.queue_update(7, 0));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn reveal_window_marks_tiles_around_the_player() {
        // A 260x200 world keeps the whole 120x68 visible rect inside the
        // 40-tile world inset (`LightingEngine.cs:253-255`), so the export
        // rect is exactly the visible rect. The previous `+28/-28` inset
        // shrank this same window to 64x12 (the review's measurement) while
        // this test only looked at the player cell, so it never noticed.
        let mut world = World::new("t".into(), 260, 200);
        world.world_surface = 160.0; // every cell seedable, all-air map
        let mut p = Player::spawn(&world);
        p.x = 130.0 * TILE_PX;
        p.y = 100.0 * TILE_PX;
        let px = (p.x / TILE_PX) as i32;
        let py = (p.y / TILE_PX) as i32;
        // INCLUSIVE tile bounds (`visible_w = x1 - x0 + 1`): the 120x68
        // window centred on the player spans px-60 ..= px+59.
        let (vx0, vy0, vx1, vy1) = (px - 60, py - 34, px + 59, py + 33);
        let light = LightMap::compute(
            &world,
            vx0,
            vy0,
            vx1,
            vy1,
            &LightParams::default(),
        );
        assert_eq!((light.visible_w, light.visible_h), (120, 68));
        let mut m = WorldMap::new(&world);
        m.map_delay = 0; // the mapTime witness, not the mapDelay one
        let scene = scene_at_player(&p);
        m.update_with_scene(&world, Some(&p), &light, true, 0.3, Some(&scene));
        // `LightingEngine.cs:252` exports the visible rect itself (the
        // `_activeProcessedArea ±28` collapses because the scan area is
        // already padded). Assert the whole window, not one cell.
        assert_eq!(
            m.update_map,
            Some([vx0, vy0, 120, 68]),
            "ExportToMiniMap must reveal the full visible rect"
        );
        // The far corners of the window are part of the reveal — the old
        // inset left them unread.
        assert!(m.tiles[world.index(px - 59, py - 33)].light > 0);
        assert!(m.tiles[world.index(px + 59, py + 33)].light > 0);
    }

    #[test]
    fn update_without_a_player_is_a_no_op() {
        let world = ground_world();
        let light = LightMap::compute(&world, 0, 0, 63, 127, &LightParams::default());
        let mut m = WorldMap::new(&world);
        // Default `map_delay` is 2, which short-circuits at the head of
        // `update_with_scene` before the `player == None` arm — drain it so
        // the no-player arm is actually reached (c6443/c6444).
        m.map_delay = 0;
        m.update(&world, None, &light, true, 1.0);
        assert!(m.tiles.iter().all(|t| t.light == 0));
        assert_eq!(
            m.update_map,
            Some([0, 0, 0, 0]),
            "the empty sceneArea intersect still arms updateMap (LightingEngine.cs:261/:275)"
        );
        assert!(m.take_dirty().is_empty(), "nothing revealed");
    }

    /// c6391: with no player `MapHelper.sceneArea` is `Rectangle.Empty`, the
    /// intersect is empty, and `LightingEngine.cs:269` still assigns
    /// `Main.updateMap = area` (Rectangle.Empty) — the port must arm the slot
    /// instead of returning without a write.
    #[test]
    fn c6391_no_player_still_arms_the_empty_update_map() {
        let world = ground_world();
        let light = LightMap::compute(&world, 0, 0, 63, 127, &LightParams::default());
        let mut m = WorldMap::new(&world);
        m.map_delay = 0;
        m.update(&world, None, &light, true, 1.0);
        assert_eq!(m.update_map, Some([0, 0, 0, 0]));
        assert!(m.tiles.iter().all(|t| t.light == 0));
    }

    /// c6393: `SceneMetrics.TileCenter` is `Center.ToTileCoordinates()` of the
    /// LIVE hitbox (`Entity.cs:50-55`) — a height-boosted mount (42 -> 76 px)
    /// moves the scene box down by a tile.
    #[test]
    fn c6393_export_centre_uses_the_live_hitbox() {
        let mut world = World::new("t".into(), 260, 200);
        world.world_surface = 160.0;
        let mut p = Player::spawn(&world);
        p.x = 100.0 * TILE_PX;
        p.y = 100.0 * TILE_PX;
        p.height = 76.0; // `grow_hitbox(HEIGHT + 34)` mount boost
        let light = LightMap::compute(&world, 100, 0, 219, 67, &LightParams::default());
        let mut m = WorldMap::new(&world);
        m.map_delay = 0;
        // A07-0180: the box uses the scan snapshot's TileCenter, which the
        // scan computes from this live hitbox centre (`SceneMetrics.cs:333`).
        let scene = scene_at_player(&p);
        assert_eq!(scene.tile_center, (100, 102));
        m.update_with_scene(&world, Some(&p), &light, true, 1.0, Some(&scene));
        // cy = ((1600 + 38) as i32) >> 4 = 102; cy - 124/2 = 40 (the fixed
        // 42-px centre gave 101 -> 39). cx = 100 -> the 169-wide scene box
        // ends at 16 + 169 = 185, the 124-tall box starts at 40 and the
        // 68-tall visible rect ends at 68.
        assert_eq!(m.update_map, Some([100, 40, 85, 28]));
    }

    /// W4-e18 witness (written, not run — code-only): the `Main.mapEnabled`
    /// gate (`LightingEngine.cs:248`) refuses the export even on the export
    /// frame. The modern engine does NOT touch the legacy `mapTime` counter
    /// (`LegacyLighting.cs:373` owns the re-arm); the counter stays 0.
    #[test]
    fn w4_e18_map_disabled_refuses_the_export() {
        let world = ground_world();
        let mut p = Player::spawn(&world);
        p.x = 100.0 * TILE_PX;
        let px = (p.x / TILE_PX) as i32;
        let py = (p.y / TILE_PX) as i32;
        let light = LightMap::compute(
            &world,
            px - 40,
            py - 30,
            px + 40,
            py + 30,
            &LightParams::default(),
        );
        let mut m = WorldMap::new(&world);
        m.map_time_max = 2;
        m.map_delay = 0; // the mapEnabled witness, not the mapDelay one
        let scene = scene_at_player(&p);
        m.update_with_scene(&world, Some(&p), &light, false, 0.016, Some(&scene));
        assert!(m.tiles.iter().all(|t| t.light == 0), "the gate refuses");
        assert!(m.take_dirty().is_empty());
        // The modern `ExportToMiniMap` path has no `mapTime` arm (the legacy
        // counter is `LegacyLighting.cs:373`, not `LightingEngine.cs`).
        assert_eq!(m.map_time(), 0, "the modern export leaves mapTime alone");
        // The next `MinimapUpdate` slot (4 calls later) with the gate open
        // reveals.
        m.update_with_scene(&world, Some(&p), &light, false, 0.016, Some(&scene));
        m.update_with_scene(&world, Some(&p), &light, false, 0.016, Some(&scene));
        m.update_with_scene(&world, Some(&p), &light, false, 0.016, Some(&scene));
        m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        assert!(m.tiles.iter().any(|t| t.light > 0), "enabled exports");
    }

    /// W4-e18 final sweep (written, not run - code-only): the modern
    /// engine's first-frames skip (`LightingEngine.cs:82-89`) — while
    /// `Main.mapDelay > 0` the `MinimapUpdate` state decrements it INSTEAD
    /// of exporting. `ProcessArea` runs once per state, so the decrement is
    /// once per FOUR calls, not every frame; the static ctor arms 2
    /// (`Main.cs:232`) and the world-load reset re-arms it
    /// (`WorldGen.cs:6895`). The port's `WorldMap::update` gates on the same
    /// counter at the same cadence.
    #[test]
    fn w4_e18_the_map_delay_skips_the_first_two_exports() {
        let mut world = ground_world();
        // Keep the player above the global surface (so the cell is sun-lit)
        // and above the reveal's 40-tile world inset.
        world.world_surface = 80.0;
        let mut p = Player::spawn(&world);
        p.x = 100.0 * TILE_PX;
        p.y = 50.0 * TILE_PX;
        let px = (p.x / TILE_PX) as i32;
        let py = (p.y / TILE_PX) as i32;
        let light = LightMap::compute(
            &world,
            px - 40,
            py - 30,
            px + 40,
            py + 30,
            &LightParams::default(),
        );
        let mut m = WorldMap::new(&world);
        assert_eq!(m.map_delay(), 2, "the Main.cs:232 ctor value");
        let scene = scene_at_player(&p);
        // The first `MinimapUpdate` (call 1) decrements to 1 and skips. The
        // calls between it and the next `MinimapUpdate` leave the counter
        // alone (`ProcessArea` switches on the state).
        m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        assert_eq!(m.map_delay(), 1);
        assert!(m.tiles.iter().all(|t| t.light == 0), "skip 1");
        assert!(m.update_map.is_none(), "no slot arming during the skip");
        for _ in 0..3 {
            m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        }
        assert_eq!(m.map_delay(), 1, "no decrement outside MinimapUpdate");
        assert!(m.tiles.iter().all(|t| t.light == 0), "still skipped");
        // The second `MinimapUpdate` (call 5) decrements to 0 and still skips.
        m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        assert_eq!(m.map_delay(), 0);
        assert!(m.tiles.iter().all(|t| t.light == 0), "skip 2");
        for _ in 0..3 {
            m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        }
        // The third `MinimapUpdate` (call 9) exports.
        m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        assert!(m.tiles[world.index(px, py)].light > 0, "the export runs");
        assert!(m.update_map.is_some(), "the slot arms");
        // The world-load re-arm (`WorldGen.cs:6895`) skips two again.
        let mut m = WorldMap::new(&world);
        m.reset_map_delay();
        m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        assert!(m.update_map.is_none(), "the re-armed delay skips");
        assert_eq!(m.map_delay(), 1);
    }

    /// W4-e18 witness (written, not run — code-only): the scene box is
    /// `CenteredRectangle(TileCenter, ZoneScanSize)` (`MapHelper.cs:1819`,
    /// `Utils.cs:952-955`) — the player CENTRE's tile (`Main.cs:62534`,
    /// `Utils.cs:1807-1810`), the 169x124 box's integer halves 84/62, the
    /// right/bottom edges exclusive. A player whose centre sits on tile
    /// (100, 41) reveals inside [16, 185) x [-21, 103) ∩ the 40-inset world
    /// ∩ the light rect — never at the exclusive edges even when lit.
    #[test]
    fn w4_e18_scene_box_is_the_centred_zone_scan_rect() {
        let world = ground_world();
        let mut p = Player::spawn(&world);
        // Centre exactly on tile (100, 41): x + 10 = 1608, y + 21 = 664.
        p.x = 100.0 * TILE_PX + 8.0 - crate::player::WIDTH * 0.5;
        p.y = 41.0 * TILE_PX + 8.0 - crate::player::HEIGHT * 0.5;
        // A light rect wider than the scene box on every side.
        let light = LightMap::compute(&world, 0, 0, 199, 127, &LightParams::default());
        let mut m = WorldMap::new(&world);
        m.map_delay = 0; // the scene-box witness, not the mapDelay one
        let scene = scene_at_player(&p);
        assert_eq!(scene.tile_center, (100, 41));
        m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        // Scene box: cx=100, cy=41 → x [16, 185), y [-21, 103); the world
        // inset 40 trims to x [40, 160), y [40, 88). The processed-area
        // shrink is [28, 172) x [28, 100) — the intersection is
        // [40, 160) x [40, 88).
        assert!(
            m.tiles[world.index(100, 41)].light > 0,
            "the centre reveals"
        );
        assert_eq!(m.tiles[world.index(39, 41)].light, 0, "the 40 inset");
        assert_eq!(m.tiles[world.index(160, 41)].light, 0, "the world inset x1");
        assert_eq!(m.tiles[world.index(100, 88)].light, 0, "the world inset y1");
        // The dirty list stays inside the half-open intersection.
        let dirty = m.take_dirty();
        assert!(!dirty.is_empty());
        for (x, y) in dirty {
            assert!((40..160).contains(&x), "dirty x {x} outside the window");
            assert!((40..88).contains(&y), "dirty y {y} outside the window");
        }
    }

    /// W4-e18 witness (written, not run — code-only): the dirty-rect push
    /// shares `section_rect` with the reveal walk (`WorldMap.cs:111-119`,
    /// the max-first `Utils.Clamp`, `Utils.cs:223-234`) — on a world smaller
    /// than the 40 inset the max-first clamp inverts the range
    /// (x0 = 40 > x1 = max - 40), so the section walks and pushes nothing.
    #[test]
    fn w4_e18_unlock_section_dirty_rect_shares_the_fold() {
        // 60x60 < 80: x0 clamps to 40 (min), x1 to 20 (max) → inverted, empty.
        let world = World::new("tiny".into(), 60, 60);
        let mut m = WorldMap::new(&world);
        m.unlock_section(&world, 0, 0, false);
        assert!(m.tiles.iter().all(|t| t.light == 0), "the folded rect is empty");
        assert!(m.take_dirty().is_empty(), "nothing pushed");
        // A normal-sized section: the push covers exactly the clamped rect.
        let world = ground_world(); // 200x128
        let mut m = WorldMap::new(&world);
        m.unlock_section(&world, 0, 0, false);
        // x: [40, 160), y: [40, 88) — the same fold the reveal walk used.
        let dirty = m.take_dirty();
        assert_eq!(dirty.len(), 120 * 48);
        for (x, y) in &dirty {
            assert!((40..160).contains(x));
            assert!((40..88).contains(y));
        }
        assert!(dirty.contains(&(40, 40)));
        assert!(dirty.contains(&(159, 87)));
        assert!(!dirty.contains(&(160, 87)), "x1 exclusive");
        assert!(!dirty.contains(&(159, 88)), "y1 exclusive");
    }

    /// W4-e18 first half (written, not run — code-only): `ExportToMiniMap`
    /// arms `Main.updateMap = area` (`LightingEngine.cs:269`) on every
    /// completed export — the revealed rect, half-open extents as [x, y,
    /// w, h]. The consume arm (`Main.cs:63590-63598`) nulls it after the
    /// draw; a second export re-arms it.
    #[test]
    fn w4_e18_the_export_arms_update_map_with_the_revealed_rect() {
        let world = ground_world();
        let mut p = Player::spawn(&world);
        p.x = 100.0 * TILE_PX;
        let px = (p.x / TILE_PX) as i32;
        let py = (p.y / TILE_PX) as i32;
        let light = LightMap::compute(
            &world,
            px - 40,
            py - 30,
            // INCLUSIVE last tile (`visible_w = x1 - x0 + 1`): 80x60 tiles,
            // i.e. the half-open [px-40, px+40) box the fold below pins.
            px + 39,
            py + 29,
            &LightParams::default(),
        );
        let mut m = WorldMap::new(&world);
        m.map_delay = 0; // the updateMap witness, not the mapDelay one
        assert!(m.update_map.is_none(), "Main.cs:882 starts null");
        let scene = scene_at_player(&p);
        m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        let rect = m.update_map.expect("`LightingEngine.cs:269` arms the slot");
        // The scene box ∩ the light rect ∩ the 40-inset world — the same
        // fold `w4_e18_scene_box_is_the_centred_zone_scan_rect` pins.
        // `LightingEngine.cs:252` insets `_activeProcessedArea` by 28; the
        // port's `visible_*` already IS the un-inflated scan rect (the
        // engine inflated only its own compute rect by 28), so no second
        // `+28/-28` applies here.
        let (zw, zh) = tr_core::scene::ZONE_SCAN_SIZE;
        // `SceneMetrics.TileCenter` is `Center.ToTileCoordinates()` — the LIVE
        // hitbox centre (`Entity.cs:50-55`, mounts resize width/height;
        // `Player::center()`), not the fixed 20x42 constants (c6393).
        let (pcx, pcy) = p.center();
        let cx = (pcx as i32) >> 4;
        let cy = (pcy as i32) >> 4;
        let cx = cx.clamp(0, world.width - 1);
        let cy = cy.clamp(0, world.height - 1);
        let x0 = (px - 40).max(40).max(cx - zw / 2);
        let y0 = (py - 30).max(40).max(cy - zh / 2);
        let x1 = (px + 40).min(world.width - 40).min(cx - zw / 2 + zw);
        let y1 = (py + 30).min(world.height - 40).min(cy - zh / 2 + zh);
        assert_eq!(rect, [x0, y0, x1 - x0, y1 - y0]);
        // The consume nulls the slot; the next `MinimapUpdate` (4 calls:
        // states 1, 2, 3, then the export state 0) re-arms.
        m.update_map = None;
        m.map_time = 0;
        for _ in 0..4 {
            m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        }
        assert!(m.update_map.is_some(), "the next export re-arms");
    }

    /// W4-e18 first half (written, not run — code-only): `QueueChange`
    /// (`MapRenderer.cs:300-316`) queues while the target's list holds fewer
    /// than 2048 entries (`:307-313`), so the 2048th entry IS added; the
    /// first call that finds `Count == 2048` (the 2049th for one target) is
    /// not added and arms `refreshMap` instead (`:307-310`), and while
    /// `refreshMap` is armed every further call is a no-op (`:302`). Targets
    /// split at 2000x1800 (`:62-63`, `ChangeRefreshThreshold` `:71`).
    #[test]
    fn w4_e18_queue_change_arms_refresh_at_the_2048_threshold() {
        let world = World::new("q".into(), 4200, 1200);
        let mut m = WorldMap::new(&world);
        // Target (0,0): x < 2000, y < 1800. Fill to the threshold.
        for i in 0..2048 {
            m.queue_change(i % 2000, i / 2000);
        }
        assert!(!m.refresh_map, "2048 entries fit under the cap");
        assert!(m.changes_queued());
        // The 2049th call arms the refresh instead of adding.
        m.queue_change(5, 5);
        assert!(m.refresh_map, "`:307-310`");
        // While armed, further calls are no-ops (`:302`).
        m.queue_change(6, 6);
        // The DrawToMap refresh-clear empties every list (`:148-160`).
        m.draw_to_map_queues();
        assert!(!m.changes_queued());
        assert!(!m.load_map, "`:199` completes the staged upload");
        // The flag itself is consumed by the Main.cs:63598 arm, not here.
        assert!(m.refresh_map);
        m.refresh_map = false;
        // A second target's list counts independently.
        for i in 0..2048 {
            m.queue_change(2000 + i % 2000, i / 2000);
        }
        assert!(!m.refresh_map, "target (1,0) has its own budget");
        m.queue_change(2001, 1);
        assert!(m.refresh_map);
    }

    /// W4-e18 first half (written, not run — code-only): the `.map` load
    /// arms the staged-upload gate (`WorldMap.cs:211-214`: `loadMap = true`,
    /// `refreshMap = false`); the bulk upload's `DrawToMap` tail
    /// (`MapRenderer.cs:197-200`) clears it. While armed, the reveal driver
    /// (`Main.cs:63567`'s `!Main.loadMap`) must not walk.
    #[test]
    fn w4_e18_the_map_load_arms_the_staged_upload_gate() {
        let world = test_world();
        let tiles = test_tiles(40, 40);
        let dir = unique_dir("e18load");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("load.map");
        save_map_file(&world, &tiles, &path).unwrap();
        let mut m = WorldMap::new(&world);
        assert!(!m.load_map);
        assert!(m.load(&world, &path));
        assert!(m.load_map, "`WorldMap.cs:212`");
        assert!(!m.refresh_map, "`:214` clears any pending refresh");
        assert!(m.needs_full_upload);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// W4-e18 residual census (written, not run — code-only): the
    /// `DrawToMap` tail (`MapRenderer.cs:197-200`) — `mapReady = true`,
    /// `loadMapLastX = 0`, `loadMap = false`, `loadMapLock = false` — and
    /// the load arms all three (`WorldMap.cs:211-213`).
    #[test]
    fn w4_e18_the_draw_tail_sets_ready_and_lifts_the_load_lock() {
        let world = test_world();
        let mut m = WorldMap::new(&world);
        assert!(!m.map_ready, "Main.cs:880 starts false");
        assert!(!m.load_map_lock);
        m.load_map = true;
        m.load_map_lock = true;
        m.load_map_last_x = 17;
        m.draw_to_map_queues();
        assert!(m.map_ready, "`:197`");
        assert_eq!(m.load_map_last_x, 0, "`:198`");
        assert!(!m.load_map, "`:199`");
        assert!(!m.load_map_lock, "`:200`");
    }

    /// W4-e18 residual census (written, not run — code-only): the `.map`
    /// load arms `clearMap` + `loadMapLock` (`WorldMap.cs:211`/`:213`) on
    /// top of the staged-upload gate.
    #[test]
    fn w4_e18_the_load_arms_clear_map_and_the_lock() {
        let world = test_world();
        let tiles = test_tiles(40, 40);
        let dir = unique_dir("e18lock");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("lock.map");
        save_map_file(&world, &tiles, &path).unwrap();
        let mut m = WorldMap::new(&world);
        assert!(m.load(&world, &path));
        assert!(m.clear_map, "`WorldMap.cs:211`");
        assert!(m.load_map_lock, "`:213`");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// W4-e18 residual census (written, not run — code-only):
    /// `WorldMap.Clear` (`WorldMap.cs:249-258`) zeroes every tile — the
    /// `/clearmap` command's `Main.Map.Clear()` (`ToolkitDebugCommands.cs:500`).
    #[test]
    fn w4_e18_clear_zeroes_every_tile() {
        let world = test_world();
        let mut m = WorldMap::new(&world);
        m.tiles = test_tiles(40, 40);
        assert!(m.tiles.iter().any(|t| t.light > 0));
        m.clear();
        assert!(m.tiles.iter().all(|t| {
            t.ty == 0 && t.light == 0 && !t.is_changed() && !t.update_queued() && t.color() == 0
        }));
    }

    /// W4-f46 witness (written, not run — code-only), adapted to the union
    /// (research/84 §7): the `/map` command (`ToolkitDebugCommands.cs:480-494`)
    /// only arms flags — `clearMap`, `DebugOptions.unlockMap` (1 flat /
    /// 2 pretty) and `refreshMap` when off, or `unlockMap = 0` when already
    /// on. The union's option home is `App.debug_unlock_map` (the C#
    /// static), so the fn takes it by `&mut i32`.
    #[test]
    fn w4_f46_map_command_arms_the_flags_and_toggles_off() {
        let world = ground_world();
        let mut m = WorldMap::new(&world);
        let mut unlock = 0;
        m.clear_map = false; // isolate the command's own arming
        m.unlock_map(&mut unlock, true); // `/map pretty`
        assert!(m.clear_map, "`:483`");
        assert_eq!(unlock, 2, "`:486` pretty");
        assert!(m.refresh_map, "`:487`");
        // A second `/map` turns the reveal off (`:489-492`).
        m.unlock_map(&mut unlock, true);
        assert_eq!(unlock, 0, "the toggle off");
        assert!(m.clear_map, "`:483` runs on both arms");
        // The flat mode arms 1 (`:486`'s non-pretty arm).
        m.unlock_map(&mut unlock, false);
        assert_eq!(unlock, 1, "flat");
    }

    /// W4-f46 witness (written, not run — code-only): `DrawToMap_Section`
    /// (`MapRenderer.cs:318-348`) paints the full 200x150 section row-major,
    /// revealed tiles opaque and unrevealed transparent. The C# indexes
    /// `Main.Map` unclamped; the port's world clip / `None` off-world guard
    /// is a defensive deviation (vanilla worlds cover whole sections).
    #[test]
    fn w4_f46_section_pixels_paint_revealed_opaque_and_dark_transparent() {
        // 200x300 holds one full 200x150 section (the 200x128 ground_world
        // would clip it, which is the port guard, not C# behaviour).
        let mut world = World::new("t".into(), 200, 300);
        let i = world.index(100, 70);
        world.tiles[i] = Tile {
            kind: 1,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
        let mut m = WorldMap::new(&world);
        // Reveal one interior tile; the rest stay dark.
        assert!(update_map_lighting(&world, &mut m.tiles, 100, 70, 200));
        let (x0, y0, w, h, rgba) = m.section_pixels(&world, 0, 0).unwrap();
        assert_eq!((x0, y0, w, h), (0, 0, 200, 150), "a full 200x150 section");
        assert_eq!(rgba.len(), 200 * 150);
        // The revealed tile is opaque; a dark tile is transparent.
        let lit = rgba[70 * 200 + 100];
        assert_eq!(lit[3], 255, "the revealed tile is opaque");
        assert_ne!(&lit[..3], &[0, 0, 0], "the revealed tile carries colour");
        assert_eq!(rgba[0], [0, 0, 0, 0], "a dark tile is transparent");
        // An off-world section paints nothing (port-only guard: C# throws).
        assert!(m.section_pixels(&world, 5, 5).is_none());
    }

    /// W4-f46 witness (written, not run — code-only): the light export arms
    /// `Main.updateMap` (`LightingEngine.cs:269`) on every export — even an
    /// empty intersect (`Rectangle.Empty`, XNA returns (0,0,0,0)) — so the
    /// driver's consumer always has a rect to consume.
    #[test]
    fn w4_f46_the_export_arms_update_map_even_on_an_empty_intersect() {
        // The processed area sits right of the player's scene box: the
        // compute pads 60 per side (AREA_PADDING 28 + CACHE_MARGIN 32),
        // the export shrinks 28 (`LightingEngine.cs:252`), so the rect
        // lands at x [268, 360) after the world inset — while the scene
        // box around tile x 100 ends at 185. Left >= Right: empty.
        let world = World::new("empty".into(), 400, 120);
        let mut p = Player::spawn(&world);
        p.x = 100.0 * TILE_PX;
        p.y = 40.0 * TILE_PX;
        let light = LightMap::compute(
            &world,
            300,
            40,
            340,
            70,
            &LightParams::default(),
        );
        let mut m = WorldMap::new(&world);
        m.map_delay = 0; // the empty-intersect witness, not the mapDelay one
        let scene = scene_at_player(&p);
        m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        assert_eq!(
            m.update_map,
            Some([0, 0, 0, 0]),
            "`Rectangle.Empty`, not the inverted rect"
        );
    }

    /// A07-0180 — `LightingEngine.ExportToMiniMap` intersects the processed
    /// area with `MapHelper.sceneArea` (`LightingEngine.cs:261`), which
    /// `CaptureSceneState` builds from `metrics.TileCenter`
    /// (`MapHelper.cs:1818-1822`) — the SCAN centre, not
    /// `LocalPlayer.Center`. With an object-tracking camera the scan centre
    /// moves away from the player; with no snapshot at all the C# static is
    /// `Rectangle.Empty` (`MapHelper.cs:199`) and nothing reveals.
    #[test]
    fn a07_0180_scene_box_uses_scene_tile_center_and_none_is_empty() {
        let mut world = World::new("t".into(), 400, 200);
        world.world_surface = 160.0;
        let mut p = Player::spawn(&world);
        p.x = 100.0 * TILE_PX;
        p.y = 100.0 * TILE_PX;
        // The visible rect sits far right of the player (an object-tracking
        // camera pan), over tiles the scan snapshot centres on (330, 80).
        let light = LightMap::compute(&world, 300, 60, 359, 99, &LightParams::default());
        let mut scene = SceneMetrics::new();
        scene.tile_center = (330, 80);

        let mut m = WorldMap::new(&world);
        m.map_delay = 0;
        m.update_with_scene(&world, Some(&p), &light, true, 0.016, Some(&scene));
        // Scene box (330, 80): x [246, 415), y [18, 142) — the full visible
        // rect [300, 360) x [60, 100) inside the world inset [40, 360) x
        // [40, 160). The old player-centre box (100, 101: x [16, 185)) could
        // not intersect x [300, 360) at all and revealed nothing.
        assert_eq!(m.update_map, Some([300, 60, 60, 40]));
        assert!(m.tiles[world.index(330, 80)].light > 0, "scan centre reveals");
        assert!(m.tiles[world.index(300, 60)].light > 0, "far corner reveals");

        // `scene == None` is the C# default `sceneArea = Rectangle.Empty`:
        // the intersect is empty, the slot arms Rectangle.Empty and no tile
        // reveals even though a player and a light rect are present.
        let light_at_player = LightMap::compute(&world, 60, 70, 139, 129, &LightParams::default());
        let mut none = WorldMap::new(&world);
        none.map_delay = 0;
        none.update_with_scene(&world, Some(&p), &light_at_player, true, 0.016, None);
        assert_eq!(none.update_map, Some([0, 0, 0, 0]));
        assert!(none.tiles.iter().all(|t| t.light == 0), "scene=None reveals nothing");
        // The public scene-less wrapper behaves the same way.
        let mut wrapper = WorldMap::new(&world);
        wrapper.map_delay = 0;
        wrapper.update(&world, Some(&p), &light_at_player, true, 0.016);
        assert_eq!(wrapper.update_map, Some([0, 0, 0, 0]));
        assert!(wrapper.tiles.iter().all(|t| t.light == 0));
    }

    /// A07-0181 — `MapRenderer.DrawChangesToMap` (`MapRenderer.cs:262-297`)
    /// coalesces adjacent same-colour changed tiles: a vertical run first, then
    /// a horizontal run when no vertical one formed; duplicates and
    /// out-of-bounds dirty entries are ignored.
    #[test]
    fn a07_0181_dirty_tiles_coalesce_into_vertical_and_horizontal_runs() {
        let world = World::new("runs".into(), 8, 8);
        let table = color_table();
        let mut tiles = vec![MapTile::default(); 8 * 8];
        let brick = MapTile::create(table.tile_position + 2, 255, 0);
        let dirt = MapTile::create(table.dirt_position + 1, 255, 0);
        let stone = MapTile::create(table.rock_position + 1, 255, 0);
        assert_ne!(map_tile_rgba(brick, 1, 1), map_tile_rgba(dirt, 2, 2));
        // Vertical run: (1,1), (1,2), (1,3) same colour.
        for y in 1..=3 {
            tiles[world.index(1, y)] = brick;
        }
        // Horizontal run: (2,2), (3,2) dirt; their upper neighbours stone.
        tiles[world.index(2, 2)] = dirt;
        tiles[world.index(3, 2)] = dirt;
        tiles[world.index(2, 1)] = stone;
        tiles[world.index(3, 1)] = stone;
        // Different colour directly below (1,3): stops the vertical run.
        tiles[world.index(1, 4)] = stone;
        // Transparent (ty == 0) neighbours coalesce too (c6397 opacity).
        tiles[world.index(5, 5)] = MapTile::default();
        tiles[world.index(6, 5)] = MapTile::default();
        let dirty = vec![
            (1, 1), (1, 2), (1, 3), (1, 2), // duplicate
            (1, 4), (2, 2), (3, 2), (2, 1), (3, 1),
            (5, 5), (6, 5), (99, 99), // out of bounds ignored
        ];
        let runs = coalesce_dirty_runs(&world, &tiles, &dirty);
        let rgba = |x: i32, y: i32| map_tile_rgba(tiles[world.index(x, y)], x, y);
        let has = |x: i32, y: i32, w: u32, h: u32| {
            runs.contains(&MapRun { x, y, w, h, rgba: rgba(x, y) })
        };
        assert!(has(1, 1, 1, 3), "vertical run: {runs:?}");
        assert!(has(1, 4, 1, 1), "colour change stops the vertical run");
        assert!(has(2, 1, 2, 1), "horizontal run of stone: {runs:?}");
        assert!(has(2, 2, 2, 1), "horizontal run of dirt: {runs:?}");
        assert!(has(5, 5, 2, 1), "transparent run: {runs:?}");
        // Every in-bounds dirty tile is covered exactly once, and the number
        // of uploads is far below the number of dirty entries.
        let mut seen = std::collections::HashSet::new();
        for run in &runs {
            assert!(run.w == 1 || run.h == 1, "runs are 1-wide or 1-tall");
            for dy in 0..run.h as i32 {
                for dx in 0..run.w as i32 {
                    assert!(seen.insert((run.x + dx, run.y + dy)));
                }
            }
        }
        assert_eq!(seen.len(), 10, "11 entries minus duplicate and OOB");
        assert_eq!(runs.len(), 5, "runs: {runs:?}");
    }

    /// W4-f46 witness (written, not run — code-only): the world-load
    /// construction arms `Main.clearMap = true` (`WorldGen.cs:6930`); the
    /// rest of the `clearWorld` map reset (`:6931-6934`) is the defaults.
    #[test]
    fn w4_f46_the_constructor_arms_clear_map_like_the_world_clear() {
        let world = test_world();
        let m = WorldMap::new(&world);
        assert!(m.clear_map, "`WorldGen.cs:6930`");
        assert_eq!(m.map_time(), 0, "`:6931`");
        assert!(m.update_map.is_none(), "`:6932`");
        assert!(!m.map_ready, "`:6933`");
        assert!(!m.refresh_map, "`:6934`");
    }

    // ---- Task 6b: fullscreen zoom / pan / minimap geometry ----

    /// The size the vanilla map-frame branches key on (`Main.maxTilesX == 4200`).
    fn map_world() -> World {
        World::new("t".into(), 4200, 1200)
    }

    fn assert_close(a: f32, b: f32, eps: f32) {
        assert!((a - b).abs() < eps, "{a} != {b} (eps {eps})");
    }

    #[test]
    fn scale_clamp_matches_vanilla() {
        // `Main.cs:56894-56902`.
        assert_eq!(
            map_scale_clamp(1600.0, 4200, 0.1),
            1600.0 / 4200.0 * 0.599
        );
        assert_eq!(map_scale_clamp(1600.0, 4200, 100.0), 31.18);
    }

    #[test]
    fn wheel_zoom_matches_vanilla() {
        // `Player.cs:25371-25376`.
        assert_eq!(map_wheel_scale(2.0, 120.0), 2.0 * 1.3);
        assert_eq!(map_wheel_scale(2.0, -120.0), 2.0 * 0.7);
        assert_eq!(map_wheel_scale(2.0, 0.0), 2.0);
    }

    #[test]
    fn key_zoom_matches_vanilla() {
        // `Player.cs:25078-25084`.
        assert_eq!(map_key_scale(2.0, true), 2.1);
        assert_eq!(map_key_scale(2.0, false), 1.9);
    }

    /// W4-f46 dup fold (written, not run - code-only): the g53/e18 alpha
    /// helpers — `map_key_alpha` steps ±0.015 (`Player.cs:25099-25105`/
    /// `:25118-25124`), `map_alpha_clamp` is the draw-side 0.01..1
    /// (`Main.cs:57077-57086`), `overlay_scale_clamp` is
    /// `[screen_w/world_w, 16*RenderZoom]` (`Main.cs:57068-57076`) with the two
    /// ifs in C# order (cap wins on an inverted range).
    #[test]
    fn w4_f46_alpha_and_overlay_clamps_match_the_draw_side() {
        assert_eq!(map_key_alpha(0.5, true), 0.5 + 0.015);
        assert_eq!(map_key_alpha(0.5, false), 0.5 - 0.015);
        assert_eq!(map_alpha_clamp(0.0), 0.01);
        assert_eq!(map_alpha_clamp(2.0), 1.0);
        assert_eq!(map_alpha_clamp(0.35), 0.35);
        // 1600/4200 floor ≈ 0.381, 16*1.0 = 16 cap.
        assert_eq!(overlay_scale_clamp(1600.0, 4200, 1.0, 0.1), 1600.0 / 4200.0);
        assert_eq!(overlay_scale_clamp(1600.0, 4200, 1.0, 100.0), 16.0);
        assert_eq!(overlay_scale_clamp(1600.0, 4200, 2.0, 2.5), 2.5);
        // Inverted range (tiny zoom): the cap if runs LAST (`Main.cs:57073-57076`).
        assert_eq!(overlay_scale_clamp(1600.0, 100, 0.01, 2.5), 0.16);
    }

    /// Confirm P1 witness: the style-2 overlay is a physical `Matrix.Identity`
    /// pass in C# (`Main.cs:55318-55321`) but the port draws it in the scaled
    /// logical `map` batch. The logical quad must be the FINISHED physical
    /// quad divided by `S`, so `*S` reproduces it exactly. Dividing the
    /// inputs instead re-truncates `map_origin`'s integer `screenWidth / 2`
    /// and drifts the origin by up to `S/2` px (the old bug this pins).
    #[test]
    fn w4_e18_the_scaled_style2_quad_reproduces_the_physical_quad() {
        let w = test_world();
        let center = [w.width as f32 * 0.5, w.height as f32 * 0.5];
        let screen = Vec2::new(1280.0, 720.0);
        let (scale, s) = (2.5f32, 1.2f32);
        let physical = map_overlay_quad(center, scale, screen, &w);
        let logical = map_overlay_quad_scaled(center, scale, screen, s, &w);
        for i in 0..4 {
            assert!(
                (logical.dest[i] * s - physical.dest[i]).abs() < 1e-3,
                "dest[{i}] logical={} physical={}",
                logical.dest[i],
                physical.dest[i]
            );
        }
        assert_eq!(logical.uv, physical.uv);
        // The old input-dividing spelling is what must NOT be used: it is
        // the same map_overlay_quad with a divided screen/scale.
        let divided = map_overlay_quad(center, scale / s, screen / s, &w);
        assert!(
            (divided.dest[0] * s - physical.dest[0]).abs() > 1e-3,
            "input division must drift on the integer screen half"
        );
        // Logo scale: C# takes the PHYSICAL `mapOverlayScale` then `*S`. The
        // port's logical base must be `base(physical)`; using the divided
        // `num5=scale/S` would shrink the icons (~8% at 1.2, ~22% at 1.8).
        let fixed = overlay_icon_scale(scale);
        let shrunk = overlay_icon_scale(scale / s);
        assert!(fixed > shrunk, "the physical base must win");
        assert!(
            (shrunk * s - fixed * s).abs() > 0.05,
            "the old num5 base changes the physical icon size"
        );
    }

    /// W4-e18 D18 draw arm (written, not run - code-only): the style-2
    /// overlay's draw-side clamps (`Main.cs:57068-57086`) — scale floor
    /// `screenWidth/maxTilesX` (`:57068-57072`), cap `16*RenderZoom`
    /// (`:57073-57076`, the cap wins on an inverted range), alpha `0.01..1`
    /// (`:57077-57086`); the state seeds are 2.5/0.35 (`Main.cs:918`/`:920`).
    #[test]
    fn w4_e18_the_overlay_clamps_match_the_draw_side() {
        let w = test_world();
        let mut m = WorldMap::new(&w);
        assert_eq!(m.overlay_scale, 2.5, "the Main.cs:918 default");
        assert_eq!(m.overlay_alpha, 0.35, "the Main.cs:920 default");
        // 1600/4200 floor ~ 0.381, cap 16*1.0; 2.5 rides between them.
        m.clamp_overlay_axes(1600.0, 4200, 1.0);
        assert_eq!(m.overlay_scale, 2.5);
        assert_eq!(m.overlay_alpha, 0.35);
        m.overlay_scale = 0.1;
        m.clamp_overlay_axes(1600.0, 4200, 1.0);
        assert_eq!(m.overlay_scale, 1600.0 / 4200.0, "the `:57068-57072` floor");
        m.overlay_scale = 100.0;
        m.clamp_overlay_axes(1600.0, 4200, 1.0);
        assert_eq!(m.overlay_scale, 16.0, "the `:57073-57076` cap");
        // Inverted range (tiny zoom): floor first, cap LAST (`:57073-57076`).
        m.overlay_scale = 2.5;
        m.clamp_overlay_axes(1600.0, 4200, 0.01);
        assert_eq!(m.overlay_scale, 16.0 * 0.01, "the cap wins the inversion");
        // The alpha clamps ride the same pass (`:57077-57086`).
        m.overlay_alpha = 0.0;
        m.clamp_overlay_axes(1600.0, 4200, 1.0);
        assert_eq!(m.overlay_alpha, 0.01);
        m.overlay_alpha = 2.0;
        m.clamp_overlay_axes(1600.0, 4200, 1.0);
        assert_eq!(m.overlay_alpha, 1.0);
        // The key helpers the input rows use (`Player.cs:25099-25124`).
        assert_eq!(map_key_scale(2.5, true), 2.5 * 1.05);
        assert_eq!(map_key_scale(2.5, false), 2.5 * 0.95);
        assert_eq!(map_key_alpha(0.35, true), 0.35 + 0.015);
        assert_eq!(map_key_alpha(0.35, false), 0.35 - 0.015);
        assert_eq!(map_alpha_clamp(0.005), 0.01);
        assert_eq!(map_alpha_clamp(1.5), 1.0);
    }

    /// c6390: the four map axes are C# process-lifetime statics
    /// (`Main.cs:911-920`): the keys / frame buttons mutate them, `ClearWorld`
    /// never resets them, so a world reload (a fresh `WorldMap`) keeps the
    /// user's zoom/alpha.
    #[test]
    fn c6390_map_axes_survive_a_world_reload() {
        let w = test_world();
        {
            let mut m = WorldMap::new(&w);
            m.minimap_scale = 1.7;
            m.minimap_alpha = 0.6;
            m.overlay_scale = 4.25;
            m.overlay_alpha = 0.8;
        }
        let fresh = WorldMap::new(&w);
        assert_eq!(fresh.minimap_scale, 1.7, "mapMinimapScale kept");
        assert_eq!(fresh.minimap_alpha, 0.6, "mapMinimapAlpha kept");
        assert_eq!(fresh.overlay_scale, 4.25, "mapOverlayScale kept");
        assert_eq!(fresh.overlay_alpha, 0.8, "mapOverlayAlpha kept");
    }

    /// W4-e18 D18 draw arm (written, not run - code-only): the overlay quad
    /// is SCREEN-centred on the fractional view centre (`Main.cs:55571-55576`
    /// — no `(int)` truncation, unlike the minimap's `:55543-55544`) with the
    /// `+10*scale` inset (`:55577-55578`), and the tile window is the
    /// fullscreen's `[10,10]..=[w-11,h-20]` (`num12/num13` stay 0 — the
    /// `:55593-55608` shifts are style-1 only). No `MapScale` transform
    /// (`transformMatrix = Identity`, `:55318-55321`).
    #[test]
    fn w4_e18_the_overlay_quad_is_screen_centred_and_unscaled() {
        let w = test_world(); // 40x40
        let screen = Vec2::new(1600.0, 900.0);
        let q = map_overlay_quad([20.5, 10.25], 4.0, screen, &w);
        // num = -(20.5*4) + 800 + 10*4 = 758; num2 = -(10.25*4) + 450 + 40 = 449.
        assert_eq!(q.dest[0], 758.0);
        assert_eq!(q.dest[1], 449.0);
        // Window [10,10]..=[29,20]: 19x10 tiles at 4 px.
        assert_eq!(q.dest[2], 19.0 * 4.0);
        assert_eq!(q.dest[3], 10.0 * 4.0);
        assert_eq!(q.uv, [10.0 / 40.0, 10.0 / 40.0, 29.0 / 40.0, 20.0 / 40.0]);
        // The fractional centre shifts sub-pixel — no floor on num34/35
        // (a larger centre tile moves the origin LEFT/UP).
        let q2 = map_overlay_quad([20.0, 10.0], 4.0, screen, &w);
        assert_eq!(q2.dest[0] - q.dest[0], 2.0, "0.5 tile * 4 px");
        assert_eq!(q2.dest[1] - q.dest[1], 1.0, "0.25 tile * 4 px");
    }

    /// W4-f46 shared-gap close (written, not run - code-only): the
    /// `resetMapFull` consume (`Main.cs:56923-56931`) clears the pan target
    /// FIRST (`:56925` `PanTargetMapFullscreen = false` — the clear f29's
    /// arm lacked), then recentres on the unclamped view centre
    /// (`:56927-56930`) and disarms the flag (`:56926`). The ctor seeds no
    /// pan (`Main.cs:932-933`) and `resetMapFull` false (`Main.cs:926`,
    /// armed only on open: `Player.cs:29358`, `Main.cs:42190`).
    #[test]
    fn w4_f46_the_reset_clears_the_pan_target_and_recentres() {
        let world = test_world();
        let mut m = WorldMap::new(&world);
        assert_eq!(m.pan_target, None, "`Main.cs:932` starts false");
        assert!(!m.reset_pos, "the ctor keeps `Main.cs:926` false");
        m.pan_target = Some([30.0, 30.0]);
        m.pos = [15.0, 15.0];
        m.recentre([22.5, 17.25]);
        assert_eq!(m.pan_target, None, "`:56925` cancels the armed pan");
        assert_eq!(m.pos, [22.5, 17.25], "`:56927-56930` the view centre");
        assert!(!m.reset_pos, "`:56926` disarms");
        // The open arm re-arms the reset (`set_open`), so the next
        // recentre clears a pan armed while the map was closed.
        m.set_open(true);
        assert!(m.reset_pos);
        m.pan_target = Some([10.0, 10.0]);
        m.recentre([20.0, 20.0]);
        assert_eq!(m.pan_target, None);
    }

    #[test]
    fn pan_clamps_to_the_world() {
        // `Main.cs:56795-56796` + `56905-56920`.
        let w = map_world();
        assert_eq!(map_clamp_pos([0.0, 0.0], &w), [10.0, 10.0]);
        assert_eq!(
            map_clamp_pos([1e6, 1e6], &w),
            [(w.width - 10) as f32, (w.height - 19) as f32]
        );
    }

    /// A09-0054 — `Main.cs:56905-56920` is the sequential lower/upper `if`
    /// pair: a sub-20-tile world inverts the bounds and the upper assignment
    /// wins (the old `f32::clamp` panicked on `min > max`).
    #[test]
    fn a09_0054_map_clamp_pos_survives_a_tiny_world() {
        let tiny = World::new("tiny".into(), 8, 8);
        // X: 0 -> 10 -> upper (8 - 10 = -2) wins; Y: 0 -> 10 -> (8 - 19 = -11) wins.
        assert_eq!(map_clamp_pos([0.0, 0.0], &tiny), [-2.0, -11.0]);
        assert_eq!(map_clamp_pos([1e6, 1e6], &tiny), [-2.0, -11.0]);
        // Only the height inverts (29 is the floor): X clamps normally, Y
        // lands on `20 - 19 = 1`.
        let flat = World::new("flat".into(), 260, 20);
        assert_eq!(map_clamp_pos([-5.0, 15.0], &flat), [10.0, 1.0]);
    }

    #[test]
    fn drag_pan_is_cursor_pixels_over_scale() {
        // `Main.cs:55355-55358`: `0.06255 * 16` ≈ 1, so 100 px at scale 2.5 ≈ 40
        // tiles. The map moves opposite to the cursor.
        let d = map_drag_delta([100.0, 0.0], 2.5);
        assert!((d[0] + 40.032).abs() < 1e-3, "{d:?}");
        assert_eq!(d[1], 0.0);
    }

    #[test]
    fn full_quad_matches_drawmap() {
        // `Main.cs:55425-55430` + `55591-55607`.
        let w = map_world();
        let q = map_full_quad([2100.0, 355.0], 2.5, Vec2::new(1600.0, 900.0), &w);
        assert_eq!(
            q.dest,
            [
                800.0 - 2090.0 * 2.5,
                450.0 - 345.0 * 2.5,
                4179.0 * 2.5,
                1170.0 * 2.5
            ]
        );
        assert_eq!(
            q.uv,
            [10.0 / 4200.0, 10.0 / 1200.0, 4189.0 / 4200.0, 1180.0 / 1200.0]
        );
    }

    /// c0728 - the accepted single-quad vertical 1800-row snap deviation
    /// (recorded in `docs/ANALYSIS.md`): `MapRenderer.cs:412` places row
    /// `j = 1` at `Y + (int)(1800 * scale) - 10 * scale` (`:398`/`:433`),
    /// while the port's continuous single quad puts it at
    /// `origin + (1800 - 10) * scale`. At `scale = 1.05f` the f32 product is
    /// 1889.99988 -> `(int)` 1889, so the discrepancy is
    /// `frac(1800 * scale)` ~ 0.99988 px (< 1 px).
    #[test]
    fn c0728_vertical_target_snap_is_an_accepted_single_quad_deviation() {
        let scale = 1.05f32;
        let num3 = 1800.0f32 * scale; // `MapRenderer.cs:398`
        assert_eq!(num3 as i32, 1889, "the C# `(int)(1800 * 1.05f)` truncation");
        let cs_row1 = (1.0f32 * num3) as i32 as f32 - 10.0 * scale; // `:412`/`:433`
        let port_row1 = (1800.0 - 10.0) * scale; // the single quad's row start
        let overshoot = port_row1 - cs_row1;
        assert!(
            (overshoot - (num3 - 1889.0)).abs() < 1e-2,
            "the single quad sits below the snapped row by frac(1800 * scale)"
        );
        assert!(overshoot > 0.99 && overshoot < 1.0, "< 1 px: {overshoot}");
    }

    /// A07-0179 — the single-quad vertical 1800-row snap stays the documented,
    /// accepted LOW deviation c0728 (`docs/ANALYSIS.md`, "Single-quad vertical
    /// 1800-row snap"): reproducing the C# per-1800-row `(int)(j * 1800 *
    /// scale)` bands would split every quad. The geometry functions keep the
    /// c0728 pointers and the `c0728` witness stays above.
    #[test]
    fn a07_0179_vertical_1800_row_snap_stays_documented_c0728() {
        let analysis_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/ANALYSIS.md");
        let analysis = std::fs::read_to_string(&analysis_path)
            .expect("docs/ANALYSIS.md is part of the repo");
        assert!(analysis.contains("Single-quad vertical 1800-row snap (c0728"));
        let source = include_str!("map.rs");
        assert!(source.contains("c0728_vertical_target_snap_is_an_accepted_single_quad_deviation"));
        assert!(source.contains("Documented single-quad simplification (AUDIT 3 c0728)"));
    }

    #[test]
    fn frame_rect_matches_the_4200_branch() {
        // `Main.cs:55431-55484`.
        let w = map_world();
        let rect = map_frame_rect([2100.0, 355.0], 2.5, Vec2::new(1600.0, 900.0), &w);
        let n = (4200 / 840) as f32 * 2.5 * 0.998;
        assert_eq!(
            rect,
            [
                800.0 - 2090.0 * 2.5 - 37.3 * n,
                450.0 - 345.0 * 2.5 - 1.7 * n,
                (928.0 - 16.0) * n,
                (248.0 - 8.31) * n
            ]
        );
    }

    #[test]
    fn minimap_clamps_to_the_world_edge() {
        // Main.cs:56795-56796 + 57019-57065: the minimap caps at maxTilesX-10 / maxTilesY-19.
        let w = map_world();
        let q = map_minimap_quad([4190.0, 1180.0], 1.05, 1.0, Vec2::new(1600.0, 900.0), &w);
        // The source rect truncates both edges (`MapRenderer.DrawMap:437`):
        // a = (int)(4190 - 240/1.05/2) = 4075, b = (int)(1180 - .../2) = 1065.
        let a = 4075.0;
        let b = 1065.0;

        let eps = 1e-3;
        for (got, want) in q.dest.iter().zip([
            1308.0,
            90.0,
            (4190.0 - a) * 1.05,
            (1181.0 - b) * 1.05,
        ]) {
            assert_close(*got, want, eps);
        }
        for (got, want) in q.uv.iter().zip([
            a / 4200.0,
            b / 1200.0,
            4190.0 / 4200.0,
            1181.0 / 1200.0,
        ]) {
            assert_close(*got, want, eps);
        }
    }

    #[test]
    fn minimap_quad_matches_the_panel() {
        // `Main.cs:55503-55546`.
        let w = map_world();
        let q = map_minimap_quad([500.0, 300.0], 1.05, 1.0, Vec2::new(1600.0, 900.0), &w);
        let eps = 1e-3;
        // The source rectangle truncates to whole tiles (`DrawMap:437`):
        // 385..614 (229 tiles) x 185..414, so the drawn panel is 229 * 1.05.
        for (got, want) in q.dest.iter().zip([1308.0, 90.0, 229.0 * 1.05, 229.0 * 1.05]) {
            assert_close(*got, want, eps);
        }
        for (got, want) in q.uv.iter().zip([
            385.0 / 4200.0,
            185.0 / 1200.0,
            614.0 / 4200.0,
            414.0 / 1200.0,
        ]) {
            assert_close(*got, want, eps);
        }
    }

    /// The panel top-left is exactly `minimap::minimap_origin_raw(screen,
    /// map_scale)` scaled back onto the screen at every interior view centre —
    /// the consolidation of the old hardcode `(screen.x - 292, 90)` onto the
    /// shared anchor (`Main.cs:56773-56776`, `:57024-57025`).
    #[test]
    fn minimap_panel_uses_the_shared_anchor() {
        let w = map_world();
        for width in [1280.0f32, 1600.0, 1920.0] {
            let screen = Vec2::new(width, 900.0);
            let q = map_minimap_quad([2100.0, 355.0], 1.05, 1.0, screen, &w);
            let origin = crate::ui::minimap::minimap_origin_raw(screen, 1.0);
            assert_close(q.dest[0], origin[0], 1e-3);
            assert_close(q.dest[1], origin[1], 1e-3);
        }
    }

    /// DW-4.2: `Main.cs:56815-56822,56833-56836` — the tile pass is drawn inside
    /// `Matrix.CreateScale(Main.MapScale)`, so the destination rect is the raw
    /// one multiplied by the scale: the panel's visible left edge is
    /// `screenWidth - anchorLeft(MapScale)` (`Main.cs:57024-57025`, `:56773-56775`)
    /// and the drawn tile size and shown window both shrink with the scale.
    /// The zoom axis (`Main.mapMinimapScale`, clamped `0.2..3`,
    /// `Main.cs:57031-57038`) is a separate multiplier and is NOT scaled.
    #[test]
    fn minimap_quad_scales_the_tile_pass_by_map_scale() {
        let w = map_world();
        let screen = Vec2::new(1600.0, 900.0);
        let eps = 1e-3;
        // The clamp bounds (`Main.cs:4751`): `InitialMapScale = 1f` (`:2671`)
        // and the 0.5 floor.
        for map_scale in [1.0f32, 0.5] {
            let q = map_minimap_quad([500.0, 300.0], 1.05, map_scale, screen, &w);
            let raw = map_minimap_quad([500.0, 300.0], 1.05, 1.0, screen, &w);
            // The visible anchor moves with `MapScale` (`Main.cs:57024-57025`):
            // the raw origin divided by the scale times the scale back is exactly
            // `screenWidth - anchorLeft` (`Main.cs:56773-56775`).
            let anchor = crate::ui::minimap::minimap_anchor(map_scale);
            assert_close(q.dest[0], screen.x - anchor.0 as f32, eps);
            assert_close(q.dest[1], anchor.1 as f32, eps);
            // The tile size and the shown window follow the transform: the
            // truncated 229-tile window covers `229 * 1.05 * map_scale` px.
            assert_close(q.dest[2], 229.0 * 1.05 * map_scale, eps);
            assert_close(q.dest[3], 229.0 * 1.05 * map_scale, eps);
            // The zoom axis is untouched: the same tiles are in view either way,
            // so the UV rect does not move with `MapScale`.
            assert_close(q.uv[0], raw.uv[0], eps);
            assert_close(q.uv[1], raw.uv[1], eps);
            assert_close(q.uv[2], raw.uv[2], eps);
            assert_close(q.uv[3], raw.uv[3], eps);
        }
        // The clamp bounds (`Main.cs:4751`): the 0.5 floor halves the panel.
        let half = map_minimap_quad([500.0, 300.0], 1.05, 0.5, screen, &w);
        assert_close(half.dest[2], 229.0 * 1.05 * 0.5, eps);
        // The zoom axis clamps at 0.2..3 on its own (`Main.cs:57031-57038`)
        // and is never scaled by `MapScale`: the shown tile window (the UV rect)
        // is identical at either scale, and only the drawn size follows the
        // transform. Zoomed all the way out the window hits the world edge, so
        // the quad's own clamp shifts the left edge — the invariant is the size.
        for zoom in [3.0f32, 0.1] {
            let wide = map_minimap_quad([500.0, 300.0], zoom, 1.0, screen, &w);
            let scaled = map_minimap_quad([500.0, 300.0], zoom, 0.5, screen, &w);
            for (a, b) in wide.uv.iter().zip(scaled.uv) {
                assert_close(*a, b, eps);
            }
            assert_close(scaled.dest[2], wide.dest[2] * 0.5, eps);
            assert_close(scaled.dest[3], wide.dest[3] * 0.5, eps);
        }
        // An interior view centre keeps the anchor assertion at every scale: the
        // panel's visible top-left is `screenWidth - anchorLeft(MapScale)`.
        for map_scale in [1.0f32, 0.5] {
            let q = map_minimap_quad([2100.0, 355.0], 3.0, map_scale, screen, &w);
            let anchor = crate::ui::minimap::minimap_anchor(map_scale);
            assert_close(q.dest[0], screen.x - anchor.0 as f32, eps);
            assert_close(q.dest[1], anchor.1 as f32, eps);
        }
    }

    /// DW-4.2's "full map unchanged": the fullscreen map is drawn at
    /// `Main.mapFullscreenScale` (default 4f, `Main.cs:928`, read at
    /// `Main.cs:56808`) — a different axis from `Main.MapScale` (`Main.cs:2673`), which
    /// only enters the minimap branch (`:55309-55329`). The full-map geometry at
    /// the vanilla default therefore keeps the source oracle and is untouched by
    /// the minimap anchor change.
    #[test]
    fn full_map_scale_is_its_own_axis() {
        let w = map_world();
        let q = map_full_quad([2100.0, 355.0], 4.0, Vec2::new(1600.0, 900.0), &w);
        assert_eq!(
            q.dest,
            [
                800.0 - 2090.0 * 4.0,
                450.0 - 345.0 * 4.0,
                4179.0 * 4.0,
                1170.0 * 4.0
            ]
        );
        assert_eq!(
            q.uv,
            [10.0 / 4200.0, 10.0 / 1200.0, 4189.0 / 4200.0, 1180.0 / 1200.0]
        );
    }

    // ---- Task 7: biome `MapBG` backdrop (`Main.DrawMapFullscreenBackground`) ----

    /// A fresh all-false scan snapshot (every `Player.Zone*` false).
    fn no_zone() -> SceneMetrics {
        SceneMetrics::new()
    }

    /// `Main.DrawMapFullscreenBackground` (`Main.cs:57894-57897`): the early return.
    #[test]
    fn bg_none_out_of_world() {
        // 4200x1200 -> `InWorld(..., 10)` needs 10 <= x < 4190, 10 <= y < 1190.
        let w = map_world();
        let m = no_zone();
        let screen = Vec2::new(1600.0, 900.0);
        assert!(map_bg_index(&w, &m, Vec2::new(33600.0, 6000.0), screen, (5, 5)).is_none());
        assert!(map_bg_index(&w, &m, Vec2::new(33600.0, 6000.0), screen, (2100, 5)).is_none());
    }

    /// `Main.cs:57899-57902`: `screenPosition.Y > (maxTilesY - 232) * 16`.
    #[test]
    fn bg_deepest_is_mapbg3() {
        let w = map_world();
        let m = no_zone();
        let screen = Vec2::new(1600.0, 900.0);
        // sp.y = 15939 - 450 = 15489 > (1200 - 232) * 16 = 15488.
        let bg = map_bg_index(&w, &m, Vec2::new(33600.0, 15939.0), screen, (2100, 355)).unwrap();
        assert_eq!(bg.index, 2);
        assert!(!bg.sky_tint);
    }

    /// `Main.cs:57907-57910`: the Lihzahrd brick wall (WallID 87) forces `MapBG14`.
    #[test]
    fn bg_lihzahrd_wall_is_mapbg14() {
        let mut w = map_world();
        w.tile_mut(2100, 355).unwrap().wall = 87;
        let m = no_zone();
        let screen = Vec2::new(1600.0, 900.0);
        // sp.y = 2050 - 450 = 1600, above the deepest branch.
        let bg = map_bg_index(&w, &m, Vec2::new(33600.0, 2050.0), screen, (2100, 355)).unwrap();
        assert_eq!(bg.index, 13);
        assert!(!bg.sky_tint);
    }

    /// `Main.cs:57911-57983`: the underground wall / biome chain. The zone
    /// flags mirror `Player.Zone*` (`Player.cs:16705-16713`), copied from the
    /// `SceneMetrics` scan — not a camera tile probe.
    #[test]
    fn bg_underground_chain() {
        let screen = Vec2::new(1600.0, 900.0);
        // sp.y = 5251 - 450 = 4801 > worldSurface * 16 = 4800.
        let cam = Vec2::new(33600.0, 5251.0);
        let mut w = map_world();

        // No biome, tile y 355 <= rockLayer 540 -> cave default (num 1).
        let bg = map_bg_index(&w, &no_zone(), cam, screen, (2100, 355)).unwrap();
        assert_eq!(bg.index, 1);
        assert!(!bg.sky_tint);

        for (wall, want) in [(86u16, 15), (180, 16), (178, 17), (62, 18)] {
            w.tile_mut(2100, 355).unwrap().wall = wall;
            let bg = map_bg_index(&w, &no_zone(), cam, screen, (2100, 355)).unwrap();
            assert_eq!(bg.index, want, "wall {wall}");
        }
        w.tile_mut(2100, 355).unwrap().wall = 0;

        // `ZoneRockLayerHeight` -> 31 (`Main.cs:57969-57980`).
        let mut m = no_zone();
        m.zone_rock_layer_height = true;
        let bg = map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap();
        assert_eq!(bg.index, 31);
        assert!(!bg.sky_tint);

        // `ZoneSnow` -> 3, `ZoneDesert` -> 14, `ZoneJungle` -> 12.
        let mut m = no_zone();
        m.zone_snow = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 3);
        let mut m = no_zone();
        m.zone_desert = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 14);
        let mut m = no_zone();
        m.zone_jungle = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 12);

        // `ZoneGlowshroom` is the top biome arm -> 20. The map reads the
        // scan's zone flag (`Player.ZoneGlowshroom`), not the raw mushroom
        // counter (`Main.cs:57969-57980`); the dual-dungeon override can clear it.
        let mut m = no_zone();
        m.mushroom_tile_count = 100; // `MushroomTileThreshold` (`SceneMetrics.cs:52`)
        m.zone_glowshroom = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 20);
        // c6389: the raw count alone (zone flag cleared by the override) is
        // NOT the C# gate — the cave default wins.
        m.zone_glowshroom = false;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 1);

        // Corrupt: plain 22, snow 33, desert 39 (`Main.cs:57969-57980`).
        let mut m = no_zone();
        m.zone_corrupt = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 22);
        m.zone_snow = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 33);
        m.zone_desert = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 39);

        // Crimson: plain 23, snow 34, desert 40.
        let mut m = no_zone();
        m.zone_crimson = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 23);
        m.zone_snow = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 34);
        m.zone_desert = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 40);

        // Hallow: plain 21, snow 35, desert 41.
        let mut m = no_zone();
        m.zone_hallow = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 21);
        m.zone_snow = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 35);
        m.zone_desert = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 41);

        // `ZoneDungeon` outranks the whole chain (`Main.cs:57903-57906`).
        let mut m = no_zone();
        m.zone_dungeon = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 4);

        // The unprojected `Shape` branch is gone: no `false` arms remain.
    }

    /// `Main.cs:57984-58033`: the surface chain, all tinted with
    /// `Main.ColorOfTheSkies` (`sky_tint = true`).
    #[test]
    fn bg_surface_chain() {
        let screen = Vec2::new(1600.0, 900.0);
        // sp.y = 4850 - 450 = 4400 <= worldSurface * 16 = 4800.
        let cam = Vec2::new(33600.0, 4850.0);
        let w = map_world();

        // Plain forest falls through every branch: the `MapBGs[0]` default.
        let bg = map_bg_index(&w, &no_zone(), cam, screen, (2100, 355)).unwrap();
        assert_eq!(bg.index, 0);
        assert!(bg.sky_tint);

        // `ZoneDesert` -> 9 (`Main.cs:58020-58023`).
        let mut m = no_zone();
        m.zone_desert = true;
        let bg = map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap();
        assert_eq!(bg.index, 9);
        assert!(bg.sky_tint);

        // `ZoneSnow` -> 11 (`Main.cs:58012-58015`).
        let mut m = no_zone();
        m.zone_snow = true;
        let bg = map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap();
        assert_eq!(bg.index, 11);
        assert!(bg.sky_tint);

        // `ZoneJungle` -> 8 (`Main.cs:58016-58019`).
        let mut m = no_zone();
        m.zone_jungle = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 8);

        // Beach: sp.x = 4800 - 800 = 4000, num2 = (4000 + 800) / 16 = 300 < 380.
        // This is the C# `screenPosition`/`num2` test (`Main.cs:58008`), not
        // `ZoneBeach` (a player-centred `oceanDepths` probe).
        let bg = map_bg_index(&w, &no_zone(), Vec2::new(4800.0, 4850.0), screen, (2100, 355))
            .unwrap();
        assert_eq!(bg.index, 10);
        assert!(bg.sky_tint);
        // The right edge: num2 = (61600 + 800) / 16 = 3900 > 4200 - 380 = 3820.
        let bg = map_bg_index(&w, &no_zone(), Vec2::new(62400.0, 4850.0), screen, (2100, 355))
            .unwrap();
        assert_eq!(bg.index, 10);

        // `ZoneSkyHeight` -> 32 (`Main.cs:57992-57995`).
        let mut m = no_zone();
        m.zone_sky_height = true;
        let bg = map_bg_index(&w, &m, cam, screen, (2100, 50)).unwrap();
        assert_eq!(bg.index, 32);
        assert!(bg.sky_tint);

        // Corrupt/Crimson/Hallow surface arms (desert variants 36/37/38).
        for (corrupt, crimson, hallow, plain, desert) in [
            (true, false, false, 5, 36),
            (false, true, false, 6, 37),
            (false, false, true, 7, 38),
        ] {
            let mut m = no_zone();
            m.zone_corrupt = corrupt;
            m.zone_crimson = crimson;
            m.zone_hallow = hallow;
            assert_eq!(
                map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index,
                plain
            );
            m.zone_desert = true;
            assert_eq!(
                map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index,
                desert
            );
        }

        // `ZoneGlowshroom` before the surface chain -> 19 (`Main.cs:57984-57986`).
        let mut m = no_zone();
        m.zone_glowshroom = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 19);
        // c6389: the raw mushroom count does not arm the surface backdrop.
        let mut m = no_zone();
        m.mushroom_tile_count = 100;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 0);

        // `Main.bloodMoon` -> 25 with `color *= 2f` (`Main.cs:58024-58028`).
        let mut bm = map_world();
        bm.blood_moon = true;
        let bg = map_bg_index(&bm, &no_zone(), cam, screen, (2100, 355)).unwrap();
        assert_eq!(bg.index, 25);
        assert!(bg.sky_tint);
        assert_eq!(bg.color_scale, 2.0);

        // `ZoneGraveyard` is the last surface arm -> 26 (`Main.cs:58029-58032`).
        let mut m = no_zone();
        m.zone_graveyard = true;
        assert_eq!(map_bg_index(&w, &m, cam, screen, (2100, 355)).unwrap().index, 26);
    }

    /// E6-4/E6-5 numeric: the `SceneMetrics` scan counts — not a camera
    /// probe — decide the snow/desert bands. Snow needs
    /// `SnowTileCount >= 1500` (300 on skyblock); the C# set is
    /// `147+148+161+162+164+163+200` (`SceneMetrics.cs:604`), so tile 148
    /// (Snow Brick) MUST count (the old `is_snow_biome` list omitted it).
    /// Desert needs `max(0, SandTileCount - OceanSandTileCount) >= 1500`
    /// (`SceneMetrics.cs:620`/`:665`, thresholds `:154`/`:166`).
    #[test]
    fn bg_snow_and_desert_bands_read_the_scan_counts() {
        let w = map_world(); // worldSurface 300, rockLayer 540.
        let screen = Vec2::new(1600.0, 900.0);
        // sp.y = 4400 (surface) / 4801 (underground, > 4800).
        let surface_cam = Vec2::new(33600.0, 4850.0);
        let under_cam = Vec2::new(33600.0, 5251.0);
        let at = |m: &SceneMetrics, cam: Vec2| {
            map_bg_index(&w, m, cam, screen, (2100, 355)).unwrap().index
        };

        // 1500 Snow Brick tiles (kind 148) -> ZoneSnow.
        let mut m = SceneMetrics::new();
        m.tile_center = (2100, 355);
        m.tile_counts[148] = 1500;
        m.aggregate_tile_counts();
        m.calculate_zones(300.0, 1000, 540.0, 4200, 1200, false, false);
        assert_eq!(m.snow_tile_count, 1500, "tile 148 is in SnowTileCount");
        assert!(m.zone_snow);
        assert_eq!(at(&m, surface_cam), 11, "surface snow");
        assert_eq!(at(&m, under_cam), 3, "underground snow");

        // 1499 -> no snow band; the forest default returns.
        let mut m = SceneMetrics::new();
        m.tile_center = (2100, 355);
        m.tile_counts[148] = 1499;
        m.aggregate_tile_counts();
        m.calculate_zones(300.0, 1000, 540.0, 4200, 1200, false, false);
        assert!(!m.zone_snow);
        assert_eq!(at(&m, surface_cam), 0);
        assert_eq!(at(&m, under_cam), 1);

        // 1500 sand tiles (kind 53) -> ZoneDesert (inland centre).
        let mut m = SceneMetrics::new();
        m.tile_center = (2100, 355);
        m.tile_counts[53] = 1500;
        m.aggregate_tile_counts();
        m.calculate_zones(300.0, 1000, 540.0, 4200, 1200, false, false);
        assert_eq!(m.desert_sand_tile_count, 1500);
        assert!(m.zone_desert);
        assert_eq!(at(&m, surface_cam), 9, "surface desert");
        assert_eq!(at(&m, under_cam), 14, "underground desert");

        // 1499 -> no desert band.
        let mut m = SceneMetrics::new();
        m.tile_center = (2100, 355);
        m.tile_counts[53] = 1499;
        m.aggregate_tile_counts();
        m.calculate_zones(300.0, 1000, 540.0, 4200, 1200, false, false);
        assert!(!m.zone_desert);
        assert_eq!(at(&m, surface_cam), 0);
    }

    /// C0764 — the map backdrop sheet name is formatted without a heap
    /// allocation and the empty dirty queue is a no-op.
    #[test]
    fn a5_c0764_map_bg_name_and_empty_dirty_fast_path() {
        let mut buf = [0u8; 16];
        assert_eq!(map_bg_sheet_name(0, &mut buf), Some("MapBG1"));
        assert_eq!(map_bg_sheet_name(26, &mut buf), Some("MapBG27"));
        assert_eq!(map_bg_sheet_name(41, &mut buf), Some("MapBG42"));
        let w = test_world();
        let tiles = test_tiles(40, 40);
        assert!(coalesce_dirty_runs(&w, &tiles, &[]).is_empty());
        // A non-empty queue still coalesces into runs.
        assert!(!coalesce_dirty_runs(&w, &tiles, &[(4, 0)]).is_empty());
    }

    // ---- Task 8: fullscreen player head icon (`Main.cs:57467-57475`) ----

    /// `Main.DrawMap`'s fullscreen head-icon position (`Main.cs:57467-57475`).
    #[test]
    fn head_icon_pos_matches_vanilla() {
        // Hand-computed from `Main.cs:56793-56937` (origin) + `57467-57475`.
        //
        // origin = [800 - 2100*scale + 10*scale, 450 - 355*scale + 10*scale]
        // scale 2.5 -> origin = [800 - 5250 + 25, 450 - 887.5 + 25] = [-4425, -412.5]
        //   x = (33608/16)*2.5 + (-4425) - 6  - 10*2.5
        //     = 2100.5*2.5 - 4425 - 6 - 25 = 5251.25 - 4456 = 795.25
        //   y = (5688/16)*2.5 + (-412.5) - 2 - (2 - 2.5/5*2) - 25
        //     = 355.5*2.5 - 412.5 - 2 - 1 - 25 = 888.75 - 440.5 = 448.25
        // scale 4.0 -> origin = [800 - 8400 + 40, 450 - 1420 + 40] = [-7560, -930]
        //   x = 2100.5*4 - 7560 - 6 - 40 = 8402 - 7606 = 796
        //   y = 355.5*4 - 930 - 2 - (2 - 4/5*2) - 40 = 1422 - 930 - 2 - 0.4 - 40 = 449.6
        let screen = Vec2::new(1600.0, 900.0);
        let pos = [2100.0, 355.0];
        let center_px = [33608.0, 5688.0];
        let got = head_icon_pos(center_px, pos, 2.5, screen);
        assert_close(got[0], 795.25, 1e-3);
        assert_close(got[1], 448.25, 1e-3);
        let got = head_icon_pos(center_px, pos, 4.0, screen);
        assert_close(got[0], 796.0, 1e-3);
        assert_close(got[1], 449.6, 1e-3);
    }

    // ---- S1-L-5: the `.map` deflate parity (`MapHelper.InternalSaveMap`) ----
    //
    // The compressed layer is NOT byte-identical to vanilla: the vanilla
    // runtime's `clrcompression.dll` (.NET FW 4.8.1) embeds a Microsoft-patched
    // zlib whose output no stock zlib reproduces at any parameter combination
    // (the evidence and the parameter probe live in ANALYSIS.md, "The `.map`
    // deflate stream"). What IS 1:1 here: the uncompressed prefix and the
    // wrapper semantics (raw deflate at the `CompressionMode.Compress` ctor
    // default = `CompressionLevel.Optimal`). The pre-deflate row body is the
    // PORT's encoder snapshot, verified line-by-line against
    // `MapHelper.InternalSaveMap` (`MapHelper.cs:3054-3356`) EXCEPT the
    // documented row-end light-run deviation (c3098, `file.rs:341-353`): a
    // variable-light run that reaches the last column carries `run` extra
    // light bytes so the C#-faithful reader (`MapHelper.cs:4054-4060`) stays in
    // sync, while the C# writer leaves `num6 = 0` (`MapHelper.cs:3171`) and
    // emits none (`:3330-3334`). So the fixture proves port stability and
    // DeflateStream interoperability, NOT vanilla byte parity (see the
    // fixture's provenance note).

    /// The frozen pre-deflate row body for the synthetic map below — the
    /// PORT's own encoder snapshot (`S1_L5_DUMP_BODY=<path>` regenerates it),
    /// verified line-by-line against `MapHelper.InternalSaveMap`
    /// (`MapHelper.cs:3054-3356`) except the documented row-end light-run
    /// compensation (c3098: `file.rs:341-353`). It is a port regression pin,
    /// NOT vanilla `InternalSaveMap` bytes. PROVENANCE (a15-map02-3): no C#
    /// producer emits these bytes — `tools/MapDeflateHarness` takes the body
    /// as INPUT
    /// (`Program.cs:31`) and only compresses it, so neither this fixture nor
    /// `fw48-reference.deflate` proves what vanilla writes into a `.map`; the
    /// pair only proves a real .NET-FW `DeflateStream` compresses THESE bytes.
    const S1_L5_BODY: &[u8] = include_bytes!("../../../tools/MapDeflateHarness/map-body.bin");
    /// The vanilla FW 4.8.1 `DeflateStream` bytes for that body — the
    /// reproducible divergence evidence, produced by `tools/MapDeflateHarness/fw48`.
    const S1_L5_FW_REFERENCE: &[u8] =
        include_bytes!("../../../tools/MapDeflateHarness/fw48-reference.deflate");
    /// Our own zlib-rs level-6 output for that body — the regression pin for
    /// the compressor choice. Dump with `S1_L5_DUMP_FLATE2=<path>`.
    const S1_L5_OUR_DEFLATE: &[u8] =
        include_bytes!("../../../tools/MapDeflateHarness/rust-deflate.bin");

    /// The S1-L-5 synthetic map: 320x64, `world_surface` 20, `rock_layer` 32.
    ///
    /// The rows walk every `encode_tiles` category and every run shape: dark
    /// skip-runs (single, mid-row and `> 255`), `light == 255` exact runs
    /// (`Equals`), variable-light runs (`EqualsWithoutLight`) including one
    /// that spans the full row (the row-end case), painted tiles/walls,
    /// 16-bit tile and wall types, all four liquid slots (the shimmer rides
    /// slot 0's `0x40` bit), the sky-gradient band, the dirt/rock depth bands
    /// and the hell band. The reader resolves the depth-bound slots by row:
    /// a dirt/rock colour is picked by `l < rockLayer` (`LoadMapVersion2:4039`)
    /// and the sky/hell slot by `l < worldSurface` (`:4036`), so sky rows sit
    /// above the surface, hell below it, dirt above `rock_layer`, rock below.
    fn s1_l5_synthetic_map() -> (Vec<MapTile>, usize, usize, f64, f64) {
        let t = color_table();
        let w = 320usize;
        let h = 64usize;
        let surface = 20.0f64;
        let rock = 32.0f64;
        assert!(
            t.wall_position as usize > t.tile_position as usize + 300,
            "the tile band must span a relative type > 255"
        );
        assert!(
            t.liquid_position as usize > t.wall_position as usize + 300,
            "the wall band must span a relative type > 255"
        );
        let mut map = vec![MapTile::default(); w * h];
        let mut rng = 0x5EED_1C55u32;
        let mut nxt = move || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            rng
        };
        let put = |map: &mut Vec<MapTile>, x: usize, y: usize, tile: MapTile| {
            map[y * w + x] = tile;
        };

        // l=0: one dark skip-run across the whole row (run 319 > 255).
        // l=1: alternating dark tiles and lit tiles whose types vary.
        for x in (0..w).step_by(2) {
            let ty = t.tile_position + ((x / 2) % 7) as u16 + 1;
            put(&mut map, x + 1, 1, MapTile::create(ty, 25 + (nxt() % 60) as u8, 0));
        }
        // l=2: one variable-light run spanning the full row — the row-end case
        // with a two-byte run length and a light byte per run tile.
        for x in 0..w {
            put(&mut map, x, 2, MapTile::create(t.tile_position + 5, 20 + (x % 9) as u8, 0));
        }
        // l=3: two tile types in blocks of 5, one colour per block.
        for x in 0..w {
            let ty = if (x / 5) % 2 == 0 {
                t.tile_position + 1
            } else {
                t.tile_position + 2
            };
            put(&mut map, x, 3, MapTile::create(ty, 30 + (nxt() % 200) as u8, ((x / 5) % 6) as u8));
        }
        // l=4: a 16-bit tile type (relative 300): a 40-tile `light == 255`
        // exact run, then variable-light singles.
        for x in 0..40 {
            put(&mut map, x, 4, MapTile::create(t.tile_position + 300, 255, 0));
        }
        for x in 40..w {
            put(&mut map, x, 4, MapTile::create(t.tile_position + 300, 60 + (nxt() % 120) as u8, (x % 3) as u8));
        }
        // l=5: painted walls in blocks.
        for x in 0..w {
            let ty = t.wall_position + ((x / 8) % 4) as u16 * 2;
            put(&mut map, x, 5, MapTile::create(ty, 55 + (nxt() % 90) as u8, ((x / 8) % 6) as u8));
        }
        // l=6: a 16-bit wall type (relative 300).
        for x in 0..w {
            put(&mut map, x, 6, MapTile::create(t.wall_position + 300, 90, (x % 4) as u8));
        }
        // l=7: all four liquid slots; the shimmer rides slot 0's `0x40` bit.
        for x in 0..w {
            put(&mut map, x, 7, MapTile::create(t.liquid_position + (x % 4) as u16, 45 + (nxt() % 50) as u8, 0));
        }
        // l=8..12: sky rows (above the surface): no type or light is stored;
        // the reader rebuilds the gradient from the row (`:4036`).
        for l in 8..13usize {
            let gradient = ((255.0 * (l as f64 / surface)) as u8) as u16;
            for x in 0..w {
                put(&mut map, x, l, MapTile::create(t.sky_position + gradient, 255, (l % 4) as u8));
            }
        }
        // l=13: a long dark skip-run broken by a single lit tile mid-row.
        put(&mut map, 137, 13, MapTile::create(t.tile_position + 9, 40, 2));
        // l=14: dark.
        // l=15..19: dirt rows (above rock_layer; the dirt band is 256 wide, so
        // every relative type stays one byte).
        for l in 15..20usize {
            for x in 0..w {
                let ty = t.dirt_position + ((x / 3 + l) % 220) as u16;
                put(&mut map, x, l, MapTile::create(ty, 35 + (nxt() % 150) as u8, ((x + l) % 7) as u8));
            }
        }
        // l=20..23: between the surface and rock_layer — tiles, walls and
        // liquids only (the depth-bound slots would decode differently here).
        for l in 20..24usize {
            for x in 0..w {
                let ty = match x % 3 {
                    0 => t.tile_position + ((x / 3 + l) % 250) as u16 + 1,
                    1 => t.wall_position + ((x / 5 + l) % 40) as u16 * 3,
                    _ => t.liquid_position + (x % 3) as u16,
                };
                put(&mut map, x, l, MapTile::create(ty, 40 + (nxt() % 180) as u8, (x % 5) as u8));
            }
        }
        // l=24..25: `light == 255` whole-row exact runs.
        for l in 24..26usize {
            for x in 0..w {
                put(&mut map, x, l, MapTile::create(t.tile_position + 11, 255, 0));
            }
        }
        // l=26..27: walls whose type+colour repeat every 9 tiles with varying
        // lights (variable-light runs of 8 plus a mismatch).
        for l in 26..28usize {
            for x in 0..w {
                put(&mut map, x, l, MapTile::create(t.wall_position + (x % 9) as u16, 70 + (nxt() % 100) as u8, (x % 9) as u8));
            }
        }
        // l=28..31: walls and liquids, painted.
        for l in 28..32usize {
            for x in 0..w {
                let ty = if x % 2 == 0 {
                    t.wall_position + (x / 2 % 30) as u16
                } else {
                    t.liquid_position + (l % 3) as u16
                };
                put(&mut map, x, l, MapTile::create(ty, 50 + (nxt() % 140) as u8, (l % 9) as u8));
            }
        }
        // l=32..40: rock rows (at/below rock_layer).
        for l in 32..41usize {
            for x in 0..w {
                let ty = t.rock_position + ((x / 4 + l) % 200) as u16;
                put(&mut map, x, l, MapTile::create(ty, 45 + (nxt() % 120) as u8, ((x + l) % 8) as u8));
            }
        }
        // l=41..63: hell rows (below the surface): category 6, no type stored;
        // the reader maps them to the single hell entry by depth.
        for l in 41..64usize {
            for x in 0..w {
                put(&mut map, x, l, MapTile::create(t.hell_position, 60 + (nxt() % 130) as u8, (x % 9) as u8));
            }
        }
        (map, w, h, surface, rock)
    }

    #[test]
    fn s1_l_5_body_pins_the_port_snapshot_and_the_wrapper_is_faithful() {
        let (map, w, h, surface, rock) = s1_l5_synthetic_map();
        let body = tr_core::map::encode_tiles(&map, w, h);

        // The encoder is pinned byte-for-byte to the regression fixture — the
        // PORT's snapshot of the row encoding (`MapHelper.cs:3054-3356` plus
        // the documented c3098 row-end light-run compensation), NOT vanilla
        // `InternalSaveMap` bytes and not a body recovered from a vanilla
        // `.map` (see the fixture note).
        assert_eq!(
            body,
            S1_L5_BODY.to_vec(),
            "encode_tiles drifted from the frozen port body fixture"
        );

        // The vanilla FW 4.8.1 `DeflateStream` bytes inflate back onto exactly
        // our body: the compressed layer interoperates, its bytes do not match
        // any stock zlib (see ANALYSIS.md, "The `.map` deflate stream").
        use std::io::Read;
        let mut decoder = flate2::read::DeflateDecoder::new(S1_L5_FW_REFERENCE);
        let mut inflated = Vec::new();
        decoder.read_to_end(&mut inflated).unwrap();
        assert_eq!(
            inflated,
            body,
            "the vanilla reference stream inflates to a different body"
        );

        // Our encoder: raw deflate at the C# ctor default (Optimal, level 6),
        // pinned so the compressor choice cannot drift silently.
        use std::io::Write;
        let mut encoder =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(6));
        encoder.write_all(&body).unwrap();
        let deflated = encoder.finish().unwrap();
        assert_eq!(
            deflated,
            S1_L5_OUR_DEFLATE.to_vec(),
            "our deflate encoder drifted"
        );

        // And the body still round-trips through the reader.
        let t = color_table();
        let header = tr_core::map::MapHeader {
            version: tr_core::map::MAP_FORMAT_VERSION,
            world_id: 0,
            height: h as i32,
            width: w as i32,
            tile_count: tr_core::mapdata::TILE_COUNT as i16,
            wall_count: tr_core::mapdata::WALL_COUNT as i16,
            liquid_count: 4,
            sky_count: 256,
            dirt_count: 256,
            rock_count: 256,
        };
        let decoded = tr_core::map::decode_tiles(
            &body,
            &header,
            &t.tile_option_counts,
            &t.wall_option_counts,
            w,
            h,
            surface,
            rock,
        )
        .expect("the S1-L-5 body must decode");
        assert_eq!(decoded, map);
    }

    /// WITNESS for the deliberate row-end variable-light deviation (c3098,
    /// `file.rs:341-353`; c6463/c6466). A full-row `EqualsWithoutLight` run
    /// encodes as `run = 319` plus one light byte per run tile so the
    /// C#-faithful reader (`MapHelper.cs:4054-4060`) stays in sync. The C#
    /// writer leaves `num6 = 0` (`MapHelper.cs:3171`) when a run reaches the
    /// last column (`:3236-3253`), so its light flush (`:3330-3334`) writes
    /// ZERO light bytes there. `S1_L5_BODY` therefore carries 319 bytes no C#
    /// writer emits — this pins that difference as intentional.
    #[test]
    fn s1_l_5_row_end_variable_light_run_documents_the_port_deviation() {
        let t = color_table();
        let w = 320usize;
        let map: Vec<MapTile> = (0..w)
            .map(|x| MapTile::create(t.tile_position + 5, 20 + (x % 9) as u8, 0))
            .collect();
        let body = tr_core::map::encode_tiles(&map, w, 1);
        // b3 = category 1 (`0x02`) | light byte (`0x20`) | two-byte run
        // (`0x80`); no colour means no second header byte (`b4 == 0`).
        assert_eq!(body[0], 0xA2);
        assert_eq!(body[1], 5, "relative tile type");
        assert_eq!(body[2], 20, "the first tile's light");
        assert_eq!(&body[3..5], &[0x3F, 0x01], "run length 319 (> 255)");
        // The 319 compensating light bytes (C# writer: `num6 = 0`, none).
        assert_eq!(body.len(), 5 + 319);
        for k in 1..w {
            assert_eq!(body[5 + k - 1], 20 + (k % 9) as u8, "light byte {k}");
        }
    }

    #[test]
    fn s1_l_5_dump_body() {
        let Ok(path) = std::env::var("S1_L5_DUMP_BODY") else {
            return;
        };
        let (map, w, h, ..) = s1_l5_synthetic_map();
        std::fs::write(path, tr_core::map::encode_tiles(&map, w, h)).unwrap();
    }

    #[test]
    fn s1_l_5_dump_flate2() {
        let Ok(path) = std::env::var("S1_L5_DUMP_FLATE2") else {
            return;
        };
        use std::io::Write;
        let mut encoder =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(6));
        encoder.write_all(S1_L5_BODY).unwrap();
        let deflated = encoder.finish().unwrap();
        std::fs::write(path, &deflated).unwrap();
    }

    /// A09-0158 / `MapHelper.InternalSaveMap` -> `FileUtilities.WriteAllBytes`
    /// -> `RemoveReadOnlyAttribute` (`FileUtilities.cs:145`): saving the map
    /// over a read-only target clears the attribute and succeeds.
    #[test]
    fn a09_0158_map_save_clears_read_only_on_the_target() {
        let dir = unique_dir("readonly-map");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("42.map");
        std::fs::write(&path, b"stale").unwrap();
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&path, perms).unwrap();
        let world = test_world();
        let tiles = test_tiles(40, 40);
        save_map_file(&world, &tiles, &path).expect("map save replaces a read-only target");
        assert!(
            !std::fs::metadata(&path).unwrap().permissions().readonly(),
            "the replaced .map is writable again"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }
}

/// `Terraria.Map.MapUpdateQueue` (`MapUpdateQueue.cs:21-102`): the edit-side
/// map refresh queues — the per-tile queue (`MapUpdateQueue.Add(int, int)`,
/// the `Main.Map.QueueUpdate` dedupe) and the area queue
/// (`MapUpdateQueue.Add(Rectangle)`). The `Main.dedServ`/`generatingWorld`/
/// `!mapEnabled` gates ride the callers (every caller in `app/mod.rs`,
/// `world_sim/editing.rs`, and the net-11 `TileFrameSection` arm in
/// `app/netglue.rs` gates on `settings.map_enabled`, c6469). `Update()` (`Main.cs:63566`) drains
/// both through `WorldMap.UpdateType` and reports the changed tiles (the
/// C# feeds `MapRenderer.QueueChange`; the port re-uploads via `dirty`).
#[derive(Default)]
pub struct MapUpdateQueue {
    areas: Vec<[i32; 4]>,
    tiles: Vec<(i32, i32)>,
}

/// `MapUpdateQueue.MAX_QUEUED_UPDATES` (`MapUpdateQueue.cs:11`): the per-tile
/// queue's hard budget. The C# grows a `Point16[1024]` by doubling (`:55`)
/// until this cap; the port's `Vec` growth is the same semantics without the
/// array resizes.
const MAX_QUEUED_UPDATES: usize = 262_144;

impl MapUpdateQueue {
    /// `MapUpdateQueue.Add(Rectangle)` (`MapUpdateQueue.cs:21-39`): the
    /// world-clamped rect queues every tile it covers. The clamp is
    /// `WorldUtils.ClampToWorld(area)` at `fluff = 0` (`WorldUtils.cs:9-14`):
    /// each edge clamps independently, so an inverted rect keeps a negative
    /// extent and both walks run empty (vanilla's `RangeFrame` rect relies on
    /// this — see [`Self::add_range_frame`]).
    pub fn add_area(&mut self, map: &mut WorldMap, x: i32, y: i32, w: i32, h: i32) {
        let (mw, mh) = (map.tiles_w as i32, map.tiles_h as i32);
        let x0 = x.clamp(0, mw);
        let y0 = y.clamp(0, mh);
        let x1 = (x + w).clamp(0, mw);
        let y1 = (y + h).clamp(0, mh);
        self.areas.push([x0, y0, x1 - x0, y1 - y0]);
        for i in x0..x1 {
            for j in y0..y1 {
                map.queue_update(i, j);
            }
        }
    }

    /// `MapUpdateQueue.Add(int, int)` (`MapUpdateQueue.cs:41-59`): the
    /// per-tile queue behind `Main.Map.QueueUpdate`'s dedupe.
    pub fn add_tile(&mut self, map: &mut WorldMap, x: i32, y: i32) {
        if !map.queue_update(x, y) {
            return; // `:43`: the gate skips the enqueue
        }
        // `:49-55`: at the budget the entry drops — but the `UpdateQueued`
        // flag stays armed (the C# sets it inside `QueueUpdate` BEFORE the
        // cap check), so the tile refreshes only when an area walk, a reveal
        // rebuild or a later `UpdateType` consumes the flag.
        if self.tiles.len() >= MAX_QUEUED_UPDATES {
            return;
        }
        self.tiles.push((x, y));
    }

    /// `WorldGen.RangeFrame`'s map enqueue (`WorldGen.cs:81909-81922`, the
    /// `MessageBuffer.cs:1490` net-`20` tail): the area add plus the
    /// `TileFrame` walk's per-tile adds. The vanilla rect width is
    /// `startX - endX + 4` (`:81911`) — inverted for a normal range, so the
    /// clamped area walk runs empty and the refresh rides the per-tile adds
    /// alone; the expression is kept verbatim. The walk covers
    /// `[start-1, end+1]` inclusive — `:81912` sets `num = endX + 1` and the
    /// loops compare `i < num + 1` (`:81914-81916`) — and each `TileFrame`
    /// gates the 5-tile world border BEFORE its `Add`
    /// (`WorldGen.cs:82839-82843`).
    pub fn add_range_frame(
        &mut self,
        map: &mut WorldMap,
        start_x: i32,
        start_y: i32,
        end_x: i32,
        end_y: i32,
    ) {
        self.add_area(
            map,
            start_x - 2,
            start_y - 2,
            start_x - end_x + 4,
            start_y - end_y + 4,
        );
        let (mw, mh) = (map.tiles_w as i32, map.tiles_h as i32);
        for i in (start_x - 1)..(end_x + 2) {
            for j in (start_y - 1)..(end_y + 2) {
                if i <= 5 || j <= 5 || i >= mw - 5 || j >= mh - 5 {
                    continue; // `WorldGen.cs:82839-82842`
                }
                self.add_tile(map, i, j);
            }
        }
    }

    /// `MapUpdateQueue.Update` (`MapUpdateQueue.cs:61-70`): both queues drain
    /// through `WorldMap.UpdateType`; the changed tiles return (the C#'s
    /// `MapRenderer.QueueChange`). The drain order is deterministic and the
    /// C#'s: `UpdateTiles` first (`:66`, FIFO enqueue order), then
    /// `UpdateAreas` (`:67`, area enqueue order, each area walked
    /// column-major `i` outer / `j` inner — `:76-79`), both cleared after.
    ///
    /// The no-grid form: every tile answers `TileLoaded == true` (the
    /// caller that owns `Main.sectionManager` uses [`Self::update_with_sections`]).
    /// Test-only: production always drains with the section grid.
    #[cfg(test)]
    pub fn update(&mut self, world: &World, map: &mut WorldMap) -> Vec<(i32, i32)> {
        self.update_with_loaded(world, map, |_, _| true, None)
    }

    /// `update_with_sections` — the C# `Main.sectionManager.TileLoaded(x, y)`
    /// gate (`WorldMap.cs:81-84`) read from the app's section grid. This is
    /// the production drain; the plain `update` is the test-only no-grid form.
    /// `scene` is the live `Main.SceneMetrics` the `WorldMap.UpdateType` →
    /// `MapHelper.CreateMapTile` call reads (`MapHelper.cs:2044-2068`,
    /// `:2111-2124`) — `SceneState.Update` refreshed it earlier in
    /// `Main.Update` (`Main.cs:18096`) than this drain (`Main.cs:63566`).
    pub fn update_with_sections(
        &mut self,
        world: &World,
        map: &mut WorldMap,
        sections: &crate::map_sections::MapSections,
        scene: Option<&tr_core::scene::SceneMetrics>,
    ) -> Vec<(i32, i32)> {
        self.update_with_loaded(world, map, |x, y| sections.tile_loaded(x, y), scene)
    }

    fn update_with_loaded(
        &mut self,
        world: &World,
        map: &mut WorldMap,
        tile_loaded: impl Fn(i32, i32) -> bool,
        scene: Option<&tr_core::scene::SceneMetrics>,
    ) -> Vec<(i32, i32)> {
        let mut changed = Vec::new();
        for (x, y) in std::mem::take(&mut self.tiles) {
            if map.update_type(world, x, y, tile_loaded(x, y), scene) {
                changed.push((x, y));
            }
        }
        for [x, y, w, h] in std::mem::take(&mut self.areas) {
            for i in x..x + w {
                for j in y..y + h {
                    if map.update_type(world, i, j, tile_loaded(i, j), scene) {
                        changed.push((i, j));
                    }
                }
            }
        }
        changed
    }
}
